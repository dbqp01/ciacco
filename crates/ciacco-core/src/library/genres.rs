use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::models::Track;

use super::catalog::{album_identity_key, GenreGroup, LibraryCatalog};
use super::identity::CatalogTrack;
use super::ordering::{fold_text, natural_cmp};
use super::selection::TrackList;

pub const ALL_GENRES_LABEL: &str = "Todos los géneros";
pub const UNTAGGED_GENRE_LABEL: &str = "Sin género";

/// Grouping key shared with Qt: Unicode lowercase without trimming or
/// accent folding. Whitespace-only labels never form a visible group.
pub fn genre_key(name: &str) -> String {
    name.to_lowercase()
}

pub(super) fn track_has_genre(track: &Track) -> bool {
    track.genres.iter().any(|genre| !genre.trim().is_empty())
}

fn untagged_label_matches(needle: &str) -> bool {
    !needle.is_empty() && fold_text(UNTAGGED_GENRE_LABEL).contains(needle)
}

/// Three-state genre selection matching Qt's `store.selectedGenre`.
///
/// `All` is the synthetic "Todos los géneros" entry, `Untagged` is the
/// synthetic "Sin género" entry, and `Tagged` refers to a metadata label.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum GenreSelection {
    #[default]
    All,
    Untagged,
    Tagged(String),
}

impl GenreSelection {
    pub fn tagged(name: impl Into<String>) -> Self {
        Self::Tagged(name.into())
    }

    pub fn is_all(&self) -> bool {
        matches!(self, Self::All)
    }

    pub fn is_untagged(&self) -> bool {
        matches!(self, Self::Untagged)
    }

    pub fn tagged_name(&self) -> Option<&str> {
        match self {
            Self::Tagged(name) => Some(name.as_str()),
            Self::All | Self::Untagged => None,
        }
    }

    /// Qt `matchesSelection`: case-insensitive tag equality, no accent folding
    /// and no trimming, so `"Música"` and `"Música "` remain distinct groups.
    pub fn matches_track(&self, track: &Track) -> bool {
        match self {
            Self::All => true,
            Self::Untagged => !track_has_genre(track),
            Self::Tagged(name) => {
                if name.trim().is_empty() {
                    return false;
                }
                let key = genre_key(name);
                track
                    .genres
                    .iter()
                    .any(|genre| !genre.trim().is_empty() && genre_key(genre) == key)
            }
        }
    }
}

/// One visible entry of the genre browser index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GenreChoice {
    pub selection: GenreSelection,
    pub label: String,
    pub track_count: usize,
    pub artwork_path: Option<String>,
}

fn record_order_cmp(left: &CatalogTrack, right: &CatalogTrack, single_album: bool) -> Ordering {
    let album_order = if single_album {
        Ordering::Equal
    } else {
        natural_cmp(&left.track.album_title, &right.track.album_title)
    };
    album_order
        .then_with(|| left.track.disc_number.cmp(&right.track.disc_number))
        .then_with(|| left.track.track_number.cmp(&right.track.track_number))
        .then_with(|| natural_cmp(&left.track.title, &right.track.title))
        .then_with(|| left.identity.cmp(&right.identity))
}

fn track_matches_query(row: &CatalogTrack, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    if !track_has_genre(&row.track) && untagged_label_matches(needle) {
        return true;
    }
    let haystack = fold_text(&format!(
        "{} {} {} {} {}",
        row.track.title,
        row.track.album_title,
        row.track.file_name,
        row.track.artists.join(" "),
        row.track.genres.join(" ")
    ));
    haystack.contains(needle)
}

impl LibraryCatalog {
    /// Index shown by the genre browser, already filtered by text.
    ///
    /// Mirrors Qt: "Todos los géneros" precedes visible groups, whitespace-only
    /// labels are omitted, and a literal `"Sin género"` tag is distinguished
    /// from the synthetic untagged category with the `(etiqueta)` suffix.
    pub fn genre_choices(&self, filter: &str) -> Vec<GenreChoice> {
        let needle = fold_text(filter.trim());
        let mut choices = Vec::new();

        for group in &self.genres {
            if group.name.trim().is_empty() {
                continue;
            }
            if !needle.is_empty() && !fold_text(&group.name).contains(&needle) {
                continue;
            }
            let label = if fold_text(&group.name) == fold_text(UNTAGGED_GENRE_LABEL) {
                format!("{UNTAGGED_GENRE_LABEL} (etiqueta)")
            } else {
                group.name.clone()
            };
            choices.push(GenreChoice {
                selection: GenreSelection::Tagged(group.name.clone()),
                label,
                track_count: group.track_indices.len(),
                artwork_path: group.artwork_path.clone(),
            });
        }

        let untagged_indices: Vec<usize> = self
            .tracks
            .iter()
            .enumerate()
            .filter_map(|(index, row)| (!track_has_genre(&row.track)).then_some(index))
            .collect();
        if !untagged_indices.is_empty() && (needle.is_empty() || untagged_label_matches(&needle)) {
            choices.push(GenreChoice {
                selection: GenreSelection::Untagged,
                label: UNTAGGED_GENRE_LABEL.to_owned(),
                track_count: untagged_indices.len(),
                artwork_path: untagged_indices
                    .iter()
                    .find_map(|&index| self.tracks[index].artwork_path.clone()),
            });
        }

        if choices.is_empty() {
            return choices;
        }

        let all = GenreChoice {
            selection: GenreSelection::All,
            label: ALL_GENRES_LABEL.to_owned(),
            track_count: self.tracks.len(),
            artwork_path: self.tracks.iter().find_map(|row| row.artwork_path.clone()),
        };
        choices.insert(0, all);
        choices
    }

    /// Canonicalizes a selection against the current library snapshot.
    ///
    /// A vanished genre or untagged category returns `None`, letting the shell
    /// clear a stale detail selection after a reload without inventing data.
    pub fn normalize_genre_selection(&self, selection: &GenreSelection) -> Option<GenreSelection> {
        match selection {
            GenreSelection::All => (!self.tracks.is_empty()).then_some(GenreSelection::All),
            GenreSelection::Untagged => self
                .tracks
                .iter()
                .any(|row| !track_has_genre(&row.track))
                .then_some(GenreSelection::Untagged),
            GenreSelection::Tagged(name) => {
                if name.trim().is_empty() {
                    return None;
                }
                let key = genre_key(name);
                self.genres
                    .iter()
                    .find(|group| !group.name.trim().is_empty() && genre_key(&group.name) == key)
                    .map(|group| GenreSelection::Tagged(group.name.clone()))
            }
        }
    }

    /// Album indices in record (album title natural) order for a genre.
    ///
    /// Each returned index points into [`Self::albums`]. Filtering follows Qt's
    /// genre browser: first the selection, then the text query over album title,
    /// artists, album artists and genres, plus the untagged-label alias.
    pub fn genre_album_indices(&self, selection: &GenreSelection, filter: &str) -> Vec<usize> {
        let needle = fold_text(filter.trim());
        let mut ordered: Vec<usize> = if self.album_order.is_empty() {
            (0..self.albums.len()).collect()
        } else {
            self.album_order
                .iter()
                .copied()
                .filter(|&index| index < self.albums.len())
                .collect()
        };
        ordered.sort_by(|&left, &right| {
            natural_cmp(&self.albums[left].title, &self.albums[right].title)
                .then_with(|| self.albums[left].key.cmp(&self.albums[right].key))
        });
        ordered.dedup();
        if ordered.len() != self.albums.len() {
            let mut seen = ordered.clone();
            seen.sort_unstable();
            seen.dedup();
            for (index, _) in self.albums.iter().enumerate() {
                if !seen.contains(&index) {
                    ordered.push(index);
                }
            }
        }

        ordered
            .into_iter()
            .filter(|&album_index| {
                let album = &self.albums[album_index];
                let rows: Vec<&CatalogTrack> = album
                    .track_indices
                    .iter()
                    .filter_map(|&index| self.tracks.get(index))
                    .collect();
                let selected = rows.iter().any(|row| selection.matches_track(&row.track));
                if !selected {
                    return false;
                }
                if needle.is_empty() {
                    return true;
                }
                let has_untagged = rows.iter().any(|row| !track_has_genre(&row.track));
                if has_untagged && untagged_label_matches(&needle) {
                    return true;
                }
                if fold_text(&album.title).contains(&needle)
                    || fold_text(&album.artist).contains(&needle)
                {
                    return true;
                }
                rows.iter().any(|row| {
                    row.track
                        .artists
                        .iter()
                        .chain(row.track.album_artists.iter())
                        .chain(row.track.genres.iter())
                        .any(|text| fold_text(text).contains(&needle))
                })
            })
            .collect()
    }

    /// Record-ordered tracks for a genre (or all genres) with optional album
    /// filter and text filter.
    ///
    /// Ordering follows Qt `inRecordOrder`: album title natural, disc number,
    /// track number, title natural, then stable identity as the final tie-break.
    /// When an album is selected without a text query, its stray per-track album
    /// titles are ignored so the album's disc sequence is not split.
    pub fn genre_track_list_for(
        &self,
        selection: &GenreSelection,
        album_key: Option<&str>,
        filter: &str,
    ) -> TrackList {
        let needle = fold_text(filter.trim());
        let single_album = album_key.is_some() && needle.is_empty();
        let mut indices: Vec<usize> = self
            .tracks
            .iter()
            .enumerate()
            .filter_map(|(index, row)| {
                if let Some(key) = album_key {
                    if album_identity_key(&row.track) != key {
                        return None;
                    }
                }
                if !selection.matches_track(&row.track) {
                    return None;
                }
                track_matches_query(row, &needle).then_some(index)
            })
            .collect();
        indices.sort_by(|&left, &right| {
            record_order_cmp(&self.tracks[left], &self.tracks[right], single_album)
        });
        self.track_list(&indices)
    }

    /// Tracks for one `(genre, album)` pair, or `None` when the album identity
    /// no longer exists in the snapshot.
    pub fn genre_album_track_list(
        &self,
        selection: &GenreSelection,
        album_key: &str,
        filter: &str,
    ) -> Option<TrackList> {
        if self.albums.iter().any(|album| album.key == album_key) {
            Some(self.genre_track_list_for(selection, Some(album_key), filter))
        } else {
            None
        }
    }

    pub fn all_genres_track_list(&self) -> TrackList {
        self.genre_track_list_for(&GenreSelection::All, None, "")
    }

    pub fn untagged_genre_track_list(&self) -> TrackList {
        self.genre_track_list_for(&GenreSelection::Untagged, None, "")
    }

    /// Compatibility lookup by displayed genre name. Literal labels stay
    /// distinct from the synthetic untagged category; use [`GenreSelection`] to
    /// select "Todos los géneros" or "Sin género".
    pub fn genre_track_list(&self, name: &str) -> Option<TrackList> {
        if name.trim().is_empty() {
            return None;
        }
        let requested = genre_key(name);
        let group = self
            .genres
            .iter()
            .find(|group| !group.name.trim().is_empty() && genre_key(&group.name) == requested)?;
        Some(self.genre_track_list_for(&GenreSelection::Tagged(group.name.clone()), None, ""))
    }
}

/// Builds genre groups keyed case-insensitively, preserving the first spelling
/// observed for display and de-duplicating labels within one track.
pub(super) fn build_genre_groups(rows: &[CatalogTrack]) -> Vec<GenreGroup> {
    let mut groups: BTreeMap<String, GenreGroup> = BTreeMap::new();
    for (index, row) in rows.iter().enumerate() {
        let mut seen: Vec<String> = Vec::new();
        for genre_name in &row.track.genres {
            if genre_name.trim().is_empty() {
                continue;
            }
            let key = genre_key(genre_name);
            if key.is_empty() || seen.contains(&key) {
                continue;
            }
            seen.push(key.clone());
            let group = groups.entry(key).or_insert_with(|| GenreGroup {
                name: genre_name.clone(),
                track_indices: Vec::new(),
                artwork_path: row.artwork_path.clone(),
            });
            group.track_indices.push(index);
            if group.artwork_path.is_none() {
                group.artwork_path = row.artwork_path.clone();
            }
        }
    }
    groups.into_values().collect()
}
