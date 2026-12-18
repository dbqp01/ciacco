//! Experimental, on-machine lobby. No extra listener, DNS, or persistence.
//! The host opts in explicitly, then issues scoped credentials to guests.
use super::*;
use crate::listening_room::{GuestId, ListeningRoom, OfferId, ProposalId, RoomError};
use sha2::{Digest, Sha256};
use std::time::{Duration, Instant};

const ROOM_TTL: Duration = Duration::from_secs(60 * 60);
const MAX_LIVE_GUESTS: usize = 8;
const INVITE_TTL: Duration = Duration::from_secs(120);

#[derive(Default)]
pub(crate) struct Lobby(Option<OpenRoom>);

struct OpenRoom {
    board: ListeningRoom,
    deadline: Instant,
    guests: Vec<(GuestId, String)>,
    invitation: Option<PendingInvitation>,
}

struct PendingInvitation {
    code_hash: [u8; 32],
    deadline: Instant,
}

impl PendingInvitation {
    fn matches(&self, code: &str, now: Instant) -> bool {
        if now >= self.deadline || code.len() != 64 || !code.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return false;
        }
        let got = Sha256::digest(code.as_bytes());
        constant_time_eq(&got, &self.code_hash)
    }
}

impl OpenRoom {
    fn admit(&mut self) -> Result<Value, ApiError> {
        if self.guests.len() >= MAX_LIVE_GUESTS {
            return Err(invalid_room(RoomError::Capacity));
        }
        let token = generate_guest_token()?;
        let id = self.board.admit_guest().map_err(invalid_room)?;
        self.guests.push((id, token.clone()));
        Ok(json!({"id": id.0, "token": token}))
    }

    fn issue_invite(&mut self, now: Instant) -> Result<Value, ApiError> {
        if self.guests.len() >= MAX_LIVE_GUESTS {
            return Err(invalid_room(RoomError::Capacity));
        }
        let code = generate_guest_token()?;
        let deadline = (now + INVITE_TTL).min(self.deadline);
        if deadline <= now {
            return Err(invalid_room(RoomError::Closed));
        }
        self.invitation = Some(PendingInvitation {
            code_hash: Sha256::digest(code.as_bytes()).into(),
            deadline,
        });
        Ok(json!({"code":code,"expires_in_seconds":deadline.duration_since(now).as_secs()}))
    }

    fn redeem_invite(&mut self, code: &str, now: Instant) -> Result<Value, ApiError> {
        if !self
            .invitation
            .as_ref()
            .is_some_and(|invite| invite.matches(code, now))
        {
            return Err(ApiError::new(401, "Invalid or expired Jam invitation"));
        }
        let grant = self.admit()?;
        self.invitation = None;
        Ok(grant)
    }
}

impl Lobby {
    fn expire(&mut self) {
        if self
            .0
            .as_ref()
            .is_some_and(|room| Instant::now() >= room.deadline)
        {
            self.0 = None;
        }
    }
}

fn invalid_room(err: RoomError) -> ApiError {
    let status = match err {
        RoomError::Closed | RoomError::Duplicate | RoomError::Capacity => 409,
        RoomError::UnknownGuest | RoomError::UnknownOffer | RoomError::UnknownProposal => 404,
        RoomError::InvalidLocalTrack | RoomError::InvalidLabel => 400,
        RoomError::IdExhausted => 500,
    };
    ApiError::new(status, format!("Jam: {err:?}"))
}

fn generate_guest_token() -> Result<String, ApiError> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes)
        .map_err(|_| ApiError::internal("Could not generate a Jam credential"))?;
    use std::fmt::Write as _;
    let mut hex = String::with_capacity(64);
    for b in bytes {
        let _ = write!(&mut hex, "{b:02x}");
    }
    Ok(hex)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Id {
    id: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TrackId {
    track_id: i64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InvitationCode {
    code: String,
}

pub(super) fn host(
    method: &str,
    action: &str,
    body: &[u8],
    ctx: &AgentApiContext,
) -> Result<Value, ApiError> {
    let mut lobby = ctx
        .jam
        .lock()
        .map_err(|_| ApiError::internal("Jam unavailable"))?;
    lobby.expire();
    match (method, action) {
        ("GET", "status") => {
            let Some(room) = &lobby.0 else {
                return Ok(json!({"open": false, "scope": "loopback"}));
            };
            return Ok(json!({
                "open": true, "scope": "loopback",
                "guests": room.guests.iter().map(|(id, _)| id.0).collect::<Vec<_>>(),
                "offers": room.board.host_offers().map(|offer|json!({"id":offer.id.0,"title":offer.title,"artist":offer.artist})).collect::<Vec<_>>(),
                "proposals": room.board.pending().map(|(id,p)|json!({"id":id.0,"guest":p.guest.0,"offer":p.offer.0})).collect::<Vec<_>>(),
            }));
        }
        ("POST", "open") => {
            if lobby.0.is_some() {
                return Err(ApiError::new(409, "Jam already open"));
            }
            lobby.0 = Some(OpenRoom {
                board: ListeningRoom::new(),
                deadline: Instant::now() + ROOM_TTL,
                guests: Vec::new(),
                invitation: None,
            });
            return Ok(json!({"open": true, "scope": "loopback"}));
        }
        ("POST", "close") => {
            if let Some(mut room) = lobby.0.take() {
                room.board.close();
            }
            return Ok(json!({"open": false}));
        }
        _ => {}
    }
    let room = lobby
        .0
        .as_mut()
        .ok_or_else(|| ApiError::new(409, "Jam closed"))?;
    match (method, action) {
        ("POST", "admit") => room.admit(), // Existing same-machine lab flow.
        ("POST", "invite") => room.issue_invite(Instant::now()),
        ("POST", "cancel-invite") => {
            room.invitation = None;
            Ok(json!({"cancelled":true}))
        }
        ("POST", "revoke") => {
            let id = GuestId(parse_json::<Id>(body)?.id);
            room.board.revoke_guest(id);
            room.guests.retain(|(old, _)| *old != id);
            Ok(json!({"revoked":true}))
        }
        ("POST", "publish") => {
            let track = track_by_id(&ctx.db, parse_json::<TrackId>(body)?.track_id)?;
            let id = room
                .board
                .publish_track(track.id, &track.title, &track.artists.join(", "))
                .map_err(invalid_room)?;
            Ok(json!({ "id": id.0 }))
        }
        ("POST", "withdraw") => {
            room.board
                .withdraw_offer(OfferId(parse_json::<Id>(body)?.id));
            Ok(json!({"withdrawn":true}))
        }
        ("GET", "pending") => Ok(
            json!({"proposals":room.board.pending().map(|(id,p)|json!({"id":id.0,"guest":p.guest.0,"offer":p.offer.0})).collect::<Vec<_>>() }),
        ),
        ("POST", "reject") => {
            room.board
                .reject(ProposalId(parse_json::<Id>(body)?.id))
                .map_err(invalid_room)?;
            Ok(json!({"rejected":true}))
        }
        ("POST", "approve") => {
            let id = ProposalId(parse_json::<Id>(body)?.id);
            let local = room.board.approval_track(id).map_err(invalid_room)?;
            let track = track_by_id(&ctx.db, local)?;
            ctx.player
                .enqueue_jam_offer(track)
                .map_err(ApiError::from_core)?;
            room.board.approve(id).map_err(invalid_room)?;
            Ok(json!({"queued":true}))
        }
        _ => Err(ApiError::not_found("Unknown Jam host action")),
    }
}

pub(super) fn guest(
    method: &str,
    action: &str,
    headers: &HashMap<String, String>,
    body: &[u8],
    ctx: &AgentApiContext,
) -> Result<Value, ApiError> {
    let unauthorized = || ApiError::new(401, "Missing or invalid Jam credential");
    let mut lobby = ctx
        .jam
        .lock()
        .map_err(|_| ApiError::internal("Jam unavailable"))?;
    lobby.expire();
    let room = lobby.0.as_mut().ok_or_else(unauthorized)?;
    if (method, action) == ("POST", "redeem") {
        let request = parse_json::<InvitationCode>(body)?;
        return room.redeem_invite(&request.code, Instant::now());
    }
    let mut guest = None;
    for (id, token) in &room.guests {
        if bearer_matches(headers, token) {
            guest = Some(*id);
        }
    }
    let guest = guest.ok_or_else(unauthorized)?;
    match (method, action) {
        ("GET", "shortlist") => {
            let entries = room.board.shortlist(guest).map_err(invalid_room)?;
            Ok(json!({"offers": entries.iter().map(|offer| json!({
                "id":offer.id.0, "title":offer.title, "artist":offer.artist
            })).collect::<Vec<_>>() }))
        }
        ("POST", "propose") => {
            let offer = OfferId(parse_json::<Id>(body)?.id);
            let id = room.board.propose(guest, offer).map_err(invalid_room)?;
            Ok(json!({"id":id.0}))
        }
        _ => Err(ApiError::not_found("Unknown Jam guest action")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invitation_is_single_use_and_replacement_revokes_previous_code() {
        let now = Instant::now();
        let mut room = OpenRoom {
            board: ListeningRoom::new(),
            deadline: now + ROOM_TTL,
            guests: Vec::new(),
            invitation: None,
        };
        let first = room.issue_invite(now).unwrap();
        let second = room.issue_invite(now).unwrap();
        let first = first["code"].as_str().unwrap();
        let second = second["code"].as_str().unwrap();
        assert_ne!(first, second);
        assert_eq!(room.redeem_invite(first, now).unwrap_err().status, 401);
        assert!(room.guests.is_empty());
        let accepted = room.redeem_invite(second, now).unwrap();
        assert_ne!(accepted["token"], second);
        assert_eq!(room.guests.len(), 1);
        assert_eq!(room.redeem_invite(second, now).unwrap_err().status, 401);
        let fresh = room.issue_invite(now).unwrap();
        let fresh = fresh["code"].as_str().unwrap();
        assert_eq!(
            room.redeem_invite(fresh, now + INVITE_TTL)
                .unwrap_err()
                .status,
            401
        );
        assert_eq!(room.guests.len(), 1);
    }
}
