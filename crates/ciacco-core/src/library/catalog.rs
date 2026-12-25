use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::models::{Folder, Playlist, Track};

use super::folders::{build_legacy_folders, build_root_folders};
use super::genres::build_genre_groups;
use super::identity::{CatalogTrack, TrackIdentity};
use super::ordering::natural_cmp;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AlbumGroup {
    pub key: String,
    pub title: String,
    pub artist: String,
    pub year: u32,
    pub track_indices: Vec<usize>,
    pub artwork_path: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ArtistGroup {
    pub key: String,
    pub name: String,
    pub album_count: usize,
    pub track_indices: Vec<usize>,
    pub artwork_path: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GenreGroup {
    pub name: String,
    pub track_indices: Vec<usize>,
    pub artwork_path: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FolderGroup {
    pub name: String,
    pub path: String,
    pub track_indices: Vec<usize>,
    pub artwork_path: Option<String>,
}

/// Immutable catalogue projection used by shells to draw and select tracks.
///
/// Track indices point into this snapshot for rendering and scrolling. Use
/// [`TrackList::identities`](super::TrackList) or [`Self::resolve_playback`]
/// for actions that survive a reload, and an album `key` for selection.
#[derive(Clone, Debug, Default)]
pub struct LibraryCatalog {
    pub tracks: Vec<CatalogTrack>,
    pub albums: Vec<AlbumGroup>,
    pub album_order: Vec<usize>,
    pub song_order: Vec<usize>,
    pub artists: Vec<ArtistGroup>,
    pub genres: Vec<GenreGroup>,
    pub folders: Vec<FolderGroup>,
    pub folder_roots: Vec<Folder>,
    pub playlists: Vec<Playlist>,
    pub recent_indices: Vec<usize>,
    pub recent_identities: Vec<TrackIdentity>,
    pub home_artist_indices: Vec<usize>,
    pub has_listening_history: bool,
}

impl LibraryCatalog {
    pub fn from_library(rows: Vec<CatalogTrack>, playlists: Vec<Playlist>) -> Self {
        Self::build_catalog(rows, playlists, None)
    }

    pub fn from_library_with_roots(
        rows: Vec<CatalogTrack>,
        playlists: Vec<Playlist>,
        roots: Vec<Folder>,
    ) -> Self {
        Self::build_catalog(rows, playlists, Some(roots))
    }

    fn build_catalog(
        rows: Vec<CatalogTrack>,
        playlists: Vec<Playlist>,
        roots: Option<Vec<Folder>>,
    ) -> Self {
        let mut rows = rows;
        let mut occurrences: HashMap<(i64, String), u32> = HashMap::new();
        for row in &mut rows {
            let key = (row.track.id, row.track.path.clone());
            let occurrence = occurrences.entry(key).or_insert(0);
            row.identity = TrackIdentity::with_occurrence(&row.track, *occurrence);
            *occurrence = occurrence.saturating_add(1);
            row.artist_label = row.track.artists.join(", ");
        }

        let mut albums: BTreeMap<String, AlbumGroup> = BTreeMap::new();
        let mut artists: BTreeMap<String, ArtistGroup> = BTreeMap::new();

        for (index, row) in rows.iter().enumerate() {
            let album_key = album_identity_key(&row.track);
            let album_title = if row.track.album_title.is_empty() {
                "Álbum desconocido".to_owned()
            } else {
                row.track.album_title.clone()
            };
            let album = albums
                .entry(album_key.clone())
                .or_insert_with(|| AlbumGroup {
                    key: album_key,
                    title: album_title,
                    artist: row.artist_label.clone(),
                    year: row.track.year,
                    track_indices: Vec::new(),
                    artwork_path: row.artwork_path.clone(),
                });
            album.track_indices.push(index);
            if album.artwork_path.is_none() {
                album.artwork_path = row.artwork_path.clone();
            }

            let mut seen_artists: Vec<String> = Vec::new();
            for artist_name in row
                .track
                .artists
                .iter()
                .chain(row.track.album_artists.iter())
            {
                let key = artist_key(artist_name);
                if key.is_empty() || seen_artists.contains(&key) {
                    continue;
                }
                seen_artists.push(key.clone());
                let artist = artists.entry(key.clone()).or_insert_with(|| ArtistGroup {
                    key,
                    name: artist_name.trim().to_owned(),
                    album_count: 0,
                    track_indices: Vec::new(),
                    artwork_path: row.artwork_path.clone(),
                });
                artist.track_indices.push(index);
                if artist.artwork_path.is_none() {
                    artist.artwork_path = row.artwork_path.clone();
                }
            }
        }

        let genres = build_genre_groups(&rows);
        let (folder_roots, folders) = match roots {
            Some(roots) => {
                let folders = build_root_folders(&rows, &roots);
                (roots, folders)
            }
            None => (Vec::new(), build_legacy_folders(&rows)),
        };

        for artist in artists.values_mut() {
            let mut keys = BTreeSet::new();
            for &index in &artist.track_indices {
                if let Some(row) = rows.get(index) {
                    keys.insert(album_identity_key(&row.track));
                }
            }
            artist.album_count = keys.len();
        }

        let mut albums: Vec<_> = albums.into_values().collect();
        albums.sort_by(|left, right| {
            left.title
                .to_lowercase()
                .cmp(&right.title.to_lowercase())
                .then_with(|| left.key.cmp(&right.key))
        });

        let mut album_order: Vec<_> = (0..albums.len()).collect();
        album_order.sort_by(|&left, &right| {
            natural_cmp(&albums[left].title, &albums[right].title)
                .then_with(|| albums[left].key.cmp(&albums[right].key))
        });
        let mut song_order: Vec<_> = (0..rows.len()).collect();
        song_order.sort_by(|&left, &right| {
            natural_cmp(&rows[left].track.title, &rows[right].track.title)
        });

        let mut catalog = Self {
            tracks: rows,
            albums,
            album_order,
            song_order,
            artists: artists.into_values().collect(),
            genres,
            folders,
            folder_roots,
            playlists,
            recent_indices: Vec::new(),
            recent_identities: Vec::new(),
            home_artist_indices: Vec::new(),
            has_listening_history: false,
        };
        catalog.refresh_home_shelves();
        catalog
    }

    pub fn from_tracks(tracks: impl IntoIterator<Item = Track>, playlists: Vec<Playlist>) -> Self {
        Self::from_library(
            tracks.into_iter().map(CatalogTrack::from_track).collect(),
            playlists,
        )
    }

    pub fn from_tracks_with_roots(
        tracks: impl IntoIterator<Item = Track>,
        playlists: Vec<Playlist>,
        roots: Vec<Folder>,
    ) -> Self {
        Self::from_library_with_roots(
            tracks.into_iter().map(CatalogTrack::from_track).collect(),
            playlists,
            roots,
        )
    }

    /// Recomputes only the bounded Home projections after history changes.
    pub fn refresh_home_shelves(&mut self) {
        let mut recent = ranked_tracks(&self.tracks, 8, |track| track.date_last_played, true);
        let has_history = !recent.is_empty();
        if has_history && recent.len() < 6 {
            for index in ranked_tracks(&self.tracks, 8, |track| i64::from(track.play_count), true) {
                if !recent.contains(&index) {
                    recent.push(index);
                }
            }
        }
        if recent.len() < 6 {
            for index in ranked_tracks(&self.tracks, 12, |track| track.date_added, false) {
                if !recent.contains(&index) {
                    recent.push(index);
                }
            }
        }

        let mut artists: Vec<usize> = (0..self.artists.len()).collect();
        artists.sort_by_key(|&index| std::cmp::Reverse(self.artists[index].track_indices.len()));
        artists.truncate(8);

        let recent_identities = recent
            .iter()
            .filter_map(|&index| self.tracks.get(index).map(|row| row.identity.clone()))
            .collect();
        self.has_listening_history = has_history;
        self.recent_indices = recent;
        self.recent_identities = recent_identities;
        self.home_artist_indices = artists;
    }

    pub fn track_count(&self) -> usize {
        self.tracks.len()
    }

    pub fn album_count(&self) -> usize {
        self.albums.len()
    }

    pub fn artist_count(&self) -> usize {
        self.artists.len()
    }

    pub fn favorite_indices(&self) -> Vec<usize> {
        self.tracks
            .iter()
            .enumerate()
            .filter_map(|(index, row)| (row.track.love > 0).then_some(index))
            .collect()
    }

    /// Compatibility filter: source order, folded query over title, artist,
    /// album and genres. Ranking belongs to [`Self::search_results`].
    pub fn search(&self, query: &str) -> Vec<usize> {
        let needle = super::fold_text(query.trim());
        if needle.is_empty() {
            return (0..self.tracks.len()).collect();
        }
        self.tracks
            .iter()
            .enumerate()
            .filter_map(|(index, row)| search_haystack(row).contains(&needle).then_some(index))
            .collect()
    }

    pub fn playlist_identity(&self, index: usize) -> Option<&str> {
        self.playlists.get(index).map(|playlist| {
            if playlist.path.is_empty() {
                playlist.name.as_str()
            } else {
                playlist.path.as_str()
            }
        })
    }
}

pub(super) fn album_identity_key(track: &Track) -> String {
    if track.album_key.is_empty() {
        track.album_title.clone()
    } else {
        track.album_key.clone()
    }
}

/// Stable grouping key for a credited artist name.
///
/// Track metadata carries no artist identifier, so the shared contract with Qt
/// is case-insensitive name equality. Homonymous credits therefore resolve to
/// the same group; the display spelling from the first credit is preserved.
pub fn artist_key(name: &str) -> String {
    name.trim().to_lowercase()
}

pub(super) fn search_haystack(row: &CatalogTrack) -> String {
    super::fold_text(&format!(
        "{} {} {} {}",
        row.track.title,
        row.artist_label,
        row.track.album_title,
        row.track.genres.join(" ")
    ))
}

fn ranked_tracks(
    tracks: &[CatalogTrack],
    limit: usize,
    score: fn(&Track) -> i64,
    positive: bool,
) -> Vec<usize> {
    let mut best: Vec<(i64, usize)> = Vec::with_capacity(limit.saturating_add(1));
    for (index, row) in tracks.iter().enumerate() {
        let value = score(&row.track);
        if positive && value <= 0 {
            continue;
        }
        let position = best.partition_point(|&(previous, _)| previous >= value);
        if position < limit {
            best.insert(position, (value, index));
            best.truncate(limit);
        }
    }
    best.into_iter().map(|(_, index)| index).collect()
}
