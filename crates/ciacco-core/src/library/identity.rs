use serde::{Deserialize, Serialize};

use crate::models::Track;

/// Stable identity for one occurrence of a track in the library snapshot.
///
/// `track_id` alone is not enough for provider tracks that use id zero, and a
/// duplicated row needs its occurrence count so playback does not silently
/// select the other copy. The path disambiguates reused numeric ids.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackIdentity {
    pub track_id: i64,
    pub path: String,
    pub occurrence: u32,
}

impl TrackIdentity {
    pub fn from_track(track: &Track) -> Self {
        Self {
            track_id: track.id,
            path: track.path.clone(),
            occurrence: 0,
        }
    }

    pub fn with_occurrence(track: &Track, occurrence: u32) -> Self {
        Self {
            track_id: track.id,
            path: track.path.clone(),
            occurrence,
        }
    }
}

/// A track row plus the display metadata derived for collection projections.
///
/// `artwork_path` is an opaque resource key supplied by the adapter; this
/// module never opens it.
#[derive(Debug, Clone, Default)]
pub struct CatalogTrack {
    pub track: Track,
    pub identity: TrackIdentity,
    pub artist_label: String,
    pub artwork_path: Option<String>,
}

impl CatalogTrack {
    pub fn new(track: Track, artwork_path: Option<String>) -> Self {
        let identity = TrackIdentity::from_track(&track);
        let artist_label = track.artists.join(", ");
        Self {
            track,
            identity,
            artist_label,
            artwork_path,
        }
    }

    pub fn from_track(track: Track) -> Self {
        Self::new(track, None)
    }
}
