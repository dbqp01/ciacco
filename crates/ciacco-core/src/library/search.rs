use std::cmp::Reverse;

use super::catalog::{search_haystack, LibraryCatalog};
use super::identity::TrackIdentity;
use super::ordering::fold_text;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchTrackHit {
    pub index: usize,
    pub identity: TrackIdentity,
    pub score: u8,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LibrarySearchResults {
    pub normalized_query: String,
    pub tracks: Vec<SearchTrackHit>,
    pub albums: Vec<usize>,
    pub artists: Vec<usize>,
    pub playlists: Vec<usize>,
}

impl LibrarySearchResults {
    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty()
            && self.albums.is_empty()
            && self.artists.is_empty()
            && self.playlists.is_empty()
    }

    pub fn track_indices(&self) -> Vec<usize> {
        self.tracks.iter().map(|hit| hit.index).collect()
    }

    pub fn track_selection(&self) -> Vec<TrackIdentity> {
        self.tracks.iter().map(|hit| hit.identity.clone()).collect()
    }
}

fn score_part(value: &str, needle: &str) -> u8 {
    let value = fold_text(value.trim());
    if value.is_empty() || needle.is_empty() {
        0
    } else if value == needle {
        4
    } else if value.starts_with(needle) {
        3
    } else if value.contains(needle) {
        2
    } else {
        0
    }
}

pub fn search_match_score(title: &str, artist: &str, album: &str, query: &str) -> u8 {
    let needle = fold_text(query.trim());
    if needle.is_empty() {
        return 0;
    }
    let title = score_part(title, &needle);
    let artist = score_part(artist, &needle);
    let album = score_part(album, &needle);
    let primary = (title * 3).max(artist * 2).max(album * 2);
    let secondary = title.max(artist).max(album);
    primary.saturating_add(secondary)
}

fn contains_folded(value: &str, needle: &str) -> bool {
    fold_text(value).contains(needle)
}

impl LibraryCatalog {
    /// Ranked results are deliberately separate from collection/grid order.
    pub fn search_results(&self, query: &str) -> LibrarySearchResults {
        let needle = fold_text(query.trim());
        let mut tracks: Vec<SearchTrackHit> = self
            .tracks
            .iter()
            .enumerate()
            .filter_map(|(index, row)| {
                if needle.is_empty() || search_haystack(row).contains(&needle) {
                    let score = if needle.is_empty() {
                        0
                    } else {
                        search_match_score(
                            &row.track.title,
                            &row.artist_label,
                            &row.track.album_title,
                            &needle,
                        )
                    };
                    Some(SearchTrackHit {
                        index,
                        identity: row.identity.clone(),
                        score,
                    })
                } else {
                    None
                }
            })
            .collect();
        tracks.sort_by_key(|hit| Reverse(hit.score));

        let albums = self
            .albums
            .iter()
            .enumerate()
            .filter_map(|(index, album)| {
                (needle.is_empty()
                    || contains_folded(&album.title, &needle)
                    || contains_folded(&album.artist, &needle))
                .then_some(index)
            })
            .collect();
        let artists = self
            .artists
            .iter()
            .enumerate()
            .filter_map(|(index, artist)| {
                (needle.is_empty() || contains_folded(&artist.name, &needle)).then_some(index)
            })
            .collect();
        let playlists = self
            .playlists
            .iter()
            .enumerate()
            .filter_map(|(index, playlist)| {
                (needle.is_empty()
                    || contains_folded(&playlist.name, &needle)
                    || contains_folded(&playlist.folder_name, &needle))
                .then_some(index)
            })
            .collect();

        LibrarySearchResults {
            normalized_query: needle,
            tracks,
            albums,
            artists,
            playlists,
        }
    }
}
