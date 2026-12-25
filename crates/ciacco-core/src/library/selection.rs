use std::collections::BTreeSet;

use crate::contracts::{CoreError, CoreResult};
use crate::models::Track;

use super::catalog::{album_identity_key, artist_key, LibraryCatalog};
use super::identity::TrackIdentity;
use super::ordering::fold_text;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TrackListScope {
    Songs,
    Favorites,
}

/// Visible track order paired with stable identities for playback.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrackList {
    pub indices: Vec<usize>,
    pub identities: Vec<TrackIdentity>,
}

impl TrackList {
    pub fn len(&self) -> usize {
        self.identities.len()
    }

    pub fn is_empty(&self) -> bool {
        self.identities.is_empty()
    }

    pub fn position_of(&self, identity: &TrackIdentity) -> Option<usize> {
        self.identities
            .iter()
            .position(|candidate| candidate == identity)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlbumDetail {
    pub identity: String,
    pub title: String,
    pub artist: String,
    pub year: u32,
    pub artwork_path: Option<String>,
    pub tracks: TrackList,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtistDetail {
    pub key: String,
    pub name: String,
    pub album_count: usize,
    pub album_keys: Vec<String>,
    pub artwork_path: Option<String>,
    pub tracks: TrackList,
}

impl LibraryCatalog {
    pub fn track_list(&self, indices: &[usize]) -> TrackList {
        let mut visible_indices = Vec::with_capacity(indices.len());
        let mut identities = Vec::with_capacity(indices.len());
        for &index in indices {
            let Some(row) = self.tracks.get(index) else {
                continue;
            };
            visible_indices.push(index);
            identities.push(row.identity.clone());
        }
        TrackList {
            indices: visible_indices,
            identities,
        }
    }

    /// Filtered Songs/Favorites list in visible natural-title order.
    pub fn visible_tracks(&self, scope: TrackListScope, filter: &str) -> TrackList {
        let ordered: Vec<usize> = if self.song_order.is_empty() {
            (0..self.tracks.len()).collect()
        } else {
            self.song_order
                .iter()
                .copied()
                .filter(|index| *index < self.tracks.len())
                .collect()
        };
        let needle = fold_text(filter.trim());
        let filtered: Vec<usize> = ordered
            .into_iter()
            .filter(|&index| {
                let Some(row) = self.tracks.get(index) else {
                    return false;
                };
                if scope == TrackListScope::Favorites && row.track.love <= 0 {
                    return false;
                }
                if needle.is_empty() {
                    return true;
                }
                let haystack = fold_text(&format!(
                    "{} {} {} {} {}",
                    row.track.title,
                    row.track.album_title,
                    row.track.file_name,
                    row.artist_label,
                    row.track.genres.join(" ")
                ));
                haystack.contains(&needle)
            })
            .collect();
        self.track_list(&filtered)
    }

    pub fn album_detail(&self, key: &str) -> Option<AlbumDetail> {
        let album = self.albums.iter().find(|album| album.key == key)?;
        Some(AlbumDetail {
            identity: album.key.clone(),
            title: album.title.clone(),
            artist: album.artist.clone(),
            year: album.year,
            artwork_path: album.artwork_path.clone(),
            tracks: self.track_list(&album.track_indices),
        })
    }

    pub fn album_track_list(&self, key: &str) -> Option<TrackList> {
        self.albums
            .iter()
            .find(|album| album.key == key)
            .map(|album| self.track_list(&album.track_indices))
    }

    pub fn artist_detail(&self, name: &str) -> Option<ArtistDetail> {
        self.artist_detail_by_key(&artist_key(name))
    }

    pub fn artist_detail_by_key(&self, key: &str) -> Option<ArtistDetail> {
        let artist = self.artists.iter().find(|artist| artist.key == key)?;
        let mut album_keys = BTreeSet::new();
        for &index in &artist.track_indices {
            if let Some(row) = self.tracks.get(index) {
                album_keys.insert(album_identity_key(&row.track));
            }
        }
        Some(ArtistDetail {
            key: artist.key.clone(),
            name: artist.name.clone(),
            album_count: artist.album_count,
            album_keys: album_keys.into_iter().collect(),
            artwork_path: artist.artwork_path.clone(),
            tracks: self.track_list(&artist.track_indices),
        })
    }

    pub fn artist_track_list(&self, name: &str) -> Option<TrackList> {
        self.artist_track_list_by_key(&artist_key(name))
    }

    pub fn artist_track_list_by_key(&self, key: &str) -> Option<TrackList> {
        self.artists
            .iter()
            .find(|artist| artist.key == key)
            .map(|artist| self.track_list(&artist.track_indices))
    }

    pub fn track_index_by_identity(&self, identity: &TrackIdentity) -> Option<usize> {
        self.tracks.iter().position(|row| &row.identity == identity)
    }

    /// Resolves stable identities to current track rows in the requested order.
    ///
    /// A stale selection rejects the whole action instead of playing a partial
    /// queue or silently selecting a different occurrence.
    pub fn resolve_playback(&self, selection: &[TrackIdentity]) -> CoreResult<Vec<Track>> {
        if selection.is_empty() {
            return Ok(Vec::new());
        }
        let mut indexed: Vec<(&TrackIdentity, usize)> = self
            .tracks
            .iter()
            .enumerate()
            .map(|(index, row)| (&row.identity, index))
            .collect();
        indexed.sort_by(|left, right| left.0.cmp(right.0));

        let mut tracks = Vec::with_capacity(selection.len());
        for identity in selection {
            match indexed.binary_search_by(|(candidate, _)| (*candidate).cmp(identity)) {
                Ok(position) => tracks.push(self.tracks[indexed[position].1].track.clone()),
                Err(_) => {
                    return Err(CoreError::Conflict(
                        "La selección de biblioteca contiene una pista que ya no existe".into(),
                    ))
                }
            }
        }
        Ok(tracks)
    }
}
