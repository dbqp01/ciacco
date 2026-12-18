//! In-memory proposal board for a host-led listening room.
//!
//! Host actions are called only by the local host controller. Guest IDs are
//! database-free handles for a transport that has already authenticated a
//! participant; an ID is never a credential. This module opens no sockets and
//! shares neither audio, files, library IDs nor existing sync permissions.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_HANDLE: AtomicU64 = AtomicU64::new(0);

const MAX_GUESTS: usize = 8;
const MAX_OFFERS: usize = 32;
const MAX_LABEL_BYTES: usize = 240;
const MAX_PENDING: usize = 24;
const MAX_PENDING_PER_GUEST: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct GuestId(pub(crate) u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct OfferId(pub(crate) u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ProposalId(pub(crate) u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Proposal {
    pub guest: GuestId,
    pub offer: OfferId,
}

/// Deliberately small guest projection of an explicitly published offer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuestOffer {
    pub id: OfferId,
    pub title: String,
    pub artist: String,
}

struct PublishedTrack {
    id: i64,
    metadata: GuestOffer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoomError {
    Closed,
    UnknownGuest,
    UnknownOffer,
    UnknownProposal,
    InvalidLocalTrack,
    InvalidLabel,
    Capacity,
    Duplicate,
    IdExhausted,
}

/// The owner may publish an explicit shortlist and accept proposals. Nothing
/// changes the actual player queue until a caller consumes an approved track.
pub struct ListeningRoom {
    open: bool,
    guests: BTreeSet<GuestId>,
    offers: BTreeMap<OfferId, PublishedTrack>,
    pending: BTreeMap<ProposalId, Proposal>,
}

impl Default for ListeningRoom {
    fn default() -> Self {
        Self::new()
    }
}

impl ListeningRoom {
    pub fn new() -> Self {
        Self {
            open: true,
            guests: BTreeSet::new(),
            offers: BTreeMap::new(),
            pending: BTreeMap::new(),
        }
    }

    fn check_open(&self) -> Result<(), RoomError> {
        if self.open {
            Ok(())
        } else {
            Err(RoomError::Closed)
        }
    }

    fn allocate() -> Result<u64, RoomError> {
        let mut previous = NEXT_HANDLE.load(Ordering::Relaxed);
        loop {
            let next = previous.checked_add(1).ok_or(RoomError::IdExhausted)?;
            match NEXT_HANDLE.compare_exchange_weak(
                previous,
                next,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => return Ok(next),
                Err(actual) => previous = actual,
            }
        }
    }

    pub fn admit_guest(&mut self) -> Result<GuestId, RoomError> {
        self.check_open()?;
        if self.guests.len() >= MAX_GUESTS {
            return Err(RoomError::Capacity);
        }
        let guest = GuestId(Self::allocate()?);
        self.guests.insert(guest);
        Ok(guest)
    }

    pub fn publish_track(
        &mut self,
        local_track_id: i64,
        title: &str,
        artist: &str,
    ) -> Result<OfferId, RoomError> {
        self.check_open()?;
        if local_track_id <= 0 {
            return Err(RoomError::InvalidLocalTrack);
        }
        let title = title.trim();
        let artist = artist.trim();
        if title.is_empty() || !Self::check_label(title) || !Self::check_label(artist) {
            return Err(RoomError::InvalidLabel);
        }
        if let Some((offer, _)) = self
            .offers
            .iter()
            .find(|(_, track)| track.id == local_track_id)
        {
            return Ok(*offer);
        }
        if self.offers.len() >= MAX_OFFERS {
            return Err(RoomError::Capacity);
        }
        let offer = OfferId(Self::allocate()?);
        self.offers.insert(
            offer,
            PublishedTrack {
                id: local_track_id,
                metadata: GuestOffer {
                    id: offer,
                    title: title.into(),
                    artist: artist.into(),
                },
            },
        );
        Ok(offer)
    }

    fn check_label(label: &str) -> bool {
        label.len() <= MAX_LABEL_BYTES && !label.chars().any(char::is_control)
    }

    /// Only admitted guests receive the explicitly published title and artist.
    /// This data has no path, local track identifier, controls, or credentials.
    pub fn shortlist(&self, guest: GuestId) -> Result<Vec<GuestOffer>, RoomError> {
        self.check_open()?;
        if !self.guests.contains(&guest) {
            return Err(RoomError::UnknownGuest);
        }
        Ok(self
            .offers
            .values()
            .map(|track| track.metadata.clone())
            .collect())
    }

    pub fn propose(&mut self, guest: GuestId, offer: OfferId) -> Result<ProposalId, RoomError> {
        self.check_open()?;
        if !self.guests.contains(&guest) {
            return Err(RoomError::UnknownGuest);
        }
        if !self.offers.contains_key(&offer) {
            return Err(RoomError::UnknownOffer);
        }
        let candidate = Proposal { guest, offer };
        if self.pending.values().any(|proposal| *proposal == candidate) {
            return Err(RoomError::Duplicate);
        }
        if self.pending.len() >= MAX_PENDING
            || self
                .pending
                .values()
                .filter(|proposal| proposal.guest == guest)
                .count()
                >= MAX_PENDING_PER_GUEST
        {
            return Err(RoomError::Capacity);
        }
        let id = ProposalId(Self::allocate()?);
        self.pending.insert(id, candidate);
        Ok(id)
    }

    /// Host-only FIFO review; this does not reveal real library identifiers.
    pub fn pending(&self) -> impl Iterator<Item = (ProposalId, Proposal)> + '_ {
        self.pending.iter().map(|(id, proposal)| (*id, *proposal))
    }

    #[cfg(feature = "jam-loopback")]
    pub(crate) fn host_offers(&self) -> impl Iterator<Item = &GuestOffer> {
        self.offers.values().map(|entry| &entry.metadata)
    }

    #[cfg(feature = "jam-loopback")]
    pub(crate) fn approval_track(&self, id: ProposalId) -> Result<i64, RoomError> {
        self.check_open()?;
        let proposal = self.pending.get(&id).ok_or(RoomError::UnknownProposal)?;
        self.offers
            .get(&proposal.offer)
            .map(|track| track.id)
            .ok_or(RoomError::UnknownOffer)
    }

    pub fn approve(&mut self, id: ProposalId) -> Result<i64, RoomError> {
        self.check_open()?;
        let proposal = self.pending.remove(&id).ok_or(RoomError::UnknownProposal)?;
        let track = self
            .offers
            .get(&proposal.offer)
            .map(|track| track.id)
            .ok_or(RoomError::UnknownOffer)?;
        // A shared request can enter the actual queue only once per approval.
        self.pending
            .retain(|_, other| other.offer != proposal.offer);
        Ok(track)
    }

    pub fn reject(&mut self, id: ProposalId) -> Result<(), RoomError> {
        self.check_open()?;
        self.pending
            .remove(&id)
            .map(|_| ())
            .ok_or(RoomError::UnknownProposal)
    }

    pub fn revoke_guest(&mut self, id: GuestId) {
        self.guests.remove(&id);
        self.pending.retain(|_, proposal| proposal.guest != id);
    }

    pub fn withdraw_offer(&mut self, id: OfferId) {
        self.offers.remove(&id);
        self.pending.retain(|_, proposal| proposal.offer != id);
    }

    pub fn close(&mut self) {
        self.open = false;
        self.pending.clear();
        self.offers.clear();
        self.guests.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approved_track_is_only_returned_once_even_with_two_requests() {
        let mut room = ListeningRoom::new();
        let a = room.admit_guest().unwrap();
        let b = room.admit_guest().unwrap();
        let selection = room.publish_track(55, "Selection", "Artist").unwrap();
        assert_eq!(
            room.publish_track(55, "Selection", "Artist").unwrap(),
            selection
        );
        let first = room.propose(a, selection).unwrap();
        assert_eq!(room.propose(a, selection), Err(RoomError::Duplicate));
        let second = room.propose(b, selection).unwrap();
        assert_eq!(
            room.pending().map(|(id, _)| id).collect::<Vec<_>>(),
            [first, second]
        );
        assert_eq!(room.approve(first), Ok(55));
        assert_eq!(room.approve(second), Err(RoomError::UnknownProposal));
        assert_eq!(room.pending().count(), 0);
    }

    #[test]
    fn revocation_and_close_invalidate_pending_work() {
        let mut room = ListeningRoom::new();
        let a = room.admit_guest().unwrap();
        let b = room.admit_guest().unwrap();
        let offer = room.publish_track(100, "Selection", "Artist").unwrap();
        let id = room.propose(a, offer).unwrap();
        let another = room.propose(b, offer).unwrap();
        room.revoke_guest(a);
        assert_eq!(room.propose(a, offer), Err(RoomError::UnknownGuest));
        assert_eq!(room.approve(id), Err(RoomError::UnknownProposal));
        room.withdraw_offer(offer);
        assert_eq!(room.propose(b, offer), Err(RoomError::UnknownOffer));
        assert_eq!(room.approve(another), Err(RoomError::UnknownProposal));
        room.close();
        assert_eq!(room.pending().count(), 0);
        assert_eq!(room.admit_guest(), Err(RoomError::Closed));
        assert_eq!(
            room.publish_track(100, "Selection", "Artist"),
            Err(RoomError::Closed)
        );
    }

    #[test]
    fn old_room_handles_do_not_belong_to_a_new_room() {
        let mut first = ListeningRoom::new();
        let old_guest = first.admit_guest().unwrap();
        let old_offer = first.publish_track(1, "Selection", "Artist").unwrap();
        first.close();
        let mut reopened = ListeningRoom::new();
        let guest = reopened.admit_guest().unwrap();
        let offer = reopened.publish_track(2, "Selection", "Artist").unwrap();
        assert_eq!(
            reopened.propose(old_guest, offer),
            Err(RoomError::UnknownGuest)
        );
        assert_eq!(
            reopened.propose(guest, old_offer),
            Err(RoomError::UnknownOffer)
        );
        assert!(reopened.propose(guest, offer).is_ok());
    }

    #[test]
    fn guest_shortlist_only_exposes_explicit_bounded_metadata() {
        let mut room = ListeningRoom::new();
        let guest = room.admit_guest().unwrap();
        assert_eq!(room.shortlist(guest), Ok(vec![]));
        assert_eq!(
            room.publish_track(1, "", "Artist"),
            Err(RoomError::InvalidLabel)
        );
        assert_eq!(
            room.publish_track(1, "A", "X\nY"),
            Err(RoomError::InvalidLabel)
        );
        assert_eq!(
            room.publish_track(1, &"ñ".repeat(MAX_LABEL_BYTES / 2 + 1), ""),
            Err(RoomError::InvalidLabel)
        );
        let id = room.publish_track(84325649, "  Melodía  ", "Voz").unwrap();
        assert_eq!(
            room.shortlist(guest),
            Ok(vec![GuestOffer {
                id,
                title: "Melodía".into(),
                artist: "Voz".into()
            }])
        );
        room.withdraw_offer(id);
        assert_eq!(room.shortlist(guest), Ok(vec![]));
        room.revoke_guest(guest);
        assert_eq!(room.shortlist(guest), Err(RoomError::UnknownGuest));
        room.close();
        assert_eq!(room.shortlist(guest), Err(RoomError::Closed));
    }

    #[test]
    fn caps_preserve_space_for_other_guests() {
        let mut room = ListeningRoom::new();
        let guests: Vec<_> = (0..MAX_GUESTS)
            .map(|_| room.admit_guest().unwrap())
            .collect();
        assert_eq!(room.admit_guest(), Err(RoomError::Capacity));
        assert_eq!(
            room.publish_track(-1, "Selection", "Artist"),
            Err(RoomError::InvalidLocalTrack)
        );
        let offers: Vec<_> = (1..=MAX_OFFERS)
            .map(|x| room.publish_track(x as i64, "Selection", "Artist").unwrap())
            .collect();
        assert_eq!(
            room.publish_track(100, "Selection", "Artist"),
            Err(RoomError::Capacity)
        );
        for guest in guests.iter().take(MAX_PENDING / MAX_PENDING_PER_GUEST) {
            for offer in offers.iter().take(MAX_PENDING_PER_GUEST) {
                assert!(room.propose(*guest, *offer).is_ok());
            }
            assert_eq!(
                room.propose(*guest, offers[MAX_PENDING_PER_GUEST]),
                Err(RoomError::Capacity)
            );
        }
        assert_eq!(room.pending().count(), MAX_PENDING);
        assert_eq!(
            room.propose(guests[MAX_GUESTS - 1], offers[8]),
            Err(RoomError::Capacity)
        );
        let id = room.pending().next().unwrap().0;
        room.reject(id).unwrap();
        assert!(room.propose(guests[MAX_GUESTS - 1], offers[8]).is_ok());
    }
}
