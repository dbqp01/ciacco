use std::collections::HashMap;

use crate::models::CustomPlaylist;

use super::catalog::LibraryCatalog;
use super::ordering::normalize_nfc;
use super::selection::TrackList;

/// Matches Qt `PlaylistsView.pathKey`: provider URIs are opaque and
/// case-sensitive, local paths use `/`, NFC, resolved dot segments and
/// lowercase comparison.
pub fn playlist_path_key(value: &str) -> String {
    if value.starts_with("plugin://") {
        return value.to_owned();
    }
    let normalized = normalize_nfc(&value.replace('\\', "/"));
    let mut parts: Vec<&str> = Vec::new();
    for part in normalized.split('/') {
        match part {
            "" | "." => {}
            ".." if !parts.is_empty() && parts.last().copied() != Some("..") => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/").to_lowercase()
}

fn same_native_path(left: &str, right: &str) -> bool {
    left == right || playlist_path_key(left) == playlist_path_key(right)
}

/// Editable native `.m3u8` list snapshot and active selection.
///
/// Apply the record returned by the database after create/rename so the
/// snapshot and selection update together, and reconcile on a full reload.
#[derive(Clone, Debug, Default)]
pub struct CustomPlaylistSnapshot {
    pub playlists: Vec<CustomPlaylist>,
    pub selected_path: Option<String>,
}

impl CustomPlaylistSnapshot {
    pub fn from_loaded(playlists: Vec<CustomPlaylist>, selected_path: Option<String>) -> Self {
        let mut snapshot = Self {
            playlists,
            selected_path,
        };
        snapshot.reconcile_selection();
        snapshot.sort();
        snapshot
    }

    pub fn replace_loaded(&mut self, playlists: Vec<CustomPlaylist>) {
        self.playlists = playlists;
        self.reconcile_selection();
        self.sort();
    }

    pub fn record(&self, path: &str) -> Option<&CustomPlaylist> {
        self.playlists
            .iter()
            .find(|playlist| same_native_path(&playlist.path, path))
    }

    pub fn selected(&self) -> Option<&CustomPlaylist> {
        self.selected_path
            .as_deref()
            .and_then(|path| self.record(path))
    }

    /// Selects an existing native list and canonicalizes its stored path.
    /// Returns false without changing the selection when the list vanished.
    pub fn select(&mut self, path: &str) -> bool {
        let Some(canonical) = self.record(path).map(|playlist| playlist.path.clone()) else {
            return false;
        };
        self.selected_path = Some(canonical);
        true
    }

    pub fn clear_selection(&mut self) {
        self.selected_path = None;
    }

    pub fn apply_create(&mut self, playlist: CustomPlaylist, select: bool) {
        let target_key = playlist_path_key(&playlist.path);
        self.playlists
            .retain(|current| playlist_path_key(&current.path) != target_key);
        self.playlists.push(playlist.clone());
        if select {
            self.selected_path = Some(playlist.path);
        } else {
            self.reconcile_selection();
        }
        self.sort();
    }

    /// Replaces the record using the path returned by the database and moves
    /// the selection atomically, including for case-only renames.
    pub fn apply_rename(&mut self, previous_path: &str, renamed: CustomPlaylist) {
        let selection_moved = self
            .selected_path
            .as_deref()
            .is_some_and(|selected| same_native_path(selected, previous_path));
        let previous_index = self
            .playlists
            .iter()
            .position(|playlist| same_native_path(&playlist.path, previous_path));
        if let Some(index) = previous_index {
            self.playlists.remove(index);
        }
        let target_key = playlist_path_key(&renamed.path);
        self.playlists
            .retain(|current| playlist_path_key(&current.path) != target_key);
        self.playlists.push(renamed.clone());
        if selection_moved
            || self
                .selected_path
                .as_deref()
                .is_some_and(|selected| same_native_path(selected, &renamed.path))
        {
            self.selected_path = Some(renamed.path);
        } else {
            self.reconcile_selection();
        }
        self.sort();
    }

    /// Deletes matching records and clears their selection; idempotent.
    pub fn apply_delete(&mut self, path: &str) {
        self.playlists
            .retain(|current| !same_native_path(&current.path, path));
        if self
            .selected_path
            .as_deref()
            .is_some_and(|selected| same_native_path(selected, path))
        {
            self.selected_path = None;
        } else {
            self.reconcile_selection();
        }
        self.sort();
    }

    fn reconcile_selection(&mut self) {
        let canonical = self
            .selected_path
            .as_deref()
            .filter(|path| !path.is_empty())
            .and_then(|selected| {
                self.playlists
                    .iter()
                    .find(|playlist| same_native_path(&playlist.path, selected))
                    .map(|playlist| playlist.path.clone())
            });
        self.selected_path = canonical;
    }

    fn sort(&mut self) {
        self.playlists.sort_by(|left, right| {
            right
                .created_at
                .cmp(&left.created_at)
                .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
                .then_with(|| left.path.cmp(&right.path))
        });
    }
}

impl LibraryCatalog {
    /// Resolves raw playlist entries to snapshot indices, preserving entry
    /// order and returning `None` for unavailable tracks.
    pub fn playlist_track_lookup(&self, entries: &[String]) -> Vec<Option<usize>> {
        let mut by_path: HashMap<String, usize> = HashMap::new();
        for (index, row) in self.tracks.iter().enumerate() {
            by_path
                .entry(playlist_path_key(&row.track.path))
                .or_insert(index);
        }
        entries
            .iter()
            .map(|entry| by_path.get(&playlist_path_key(entry)).copied())
            .collect()
    }

    /// Available playlist entries as a stable [`TrackList`], keeping playlist
    /// order and duplicate occurrences.
    pub fn resolve_playlist_tracks(&self, entries: &[String]) -> TrackList {
        let indices: Vec<usize> = self
            .playlist_track_lookup(entries)
            .into_iter()
            .flatten()
            .collect();
        self.track_list(&indices)
    }
}
