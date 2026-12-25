use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::models::{Folder, Track};

use super::catalog::{FolderGroup, LibraryCatalog};
use super::identity::CatalogTrack;
use super::ordering::{fold_text, normalize_nfc};
use super::selection::TrackList;

/// Normalizes separators and Unicode composition, and removes trailing
/// separators while preserving filesystem roots such as `/` and `C:/`.
pub fn normalized_folder_path(path: &str) -> String {
    let mut normalized = normalize_nfc(&path.replace('\\', "/"));
    while normalized.len() > 1 && normalized.ends_with('/') {
        if normalized.len() == 3
            && normalized.as_bytes().get(1) == Some(&b':')
            && normalized.as_bytes()[0].is_ascii_alphabetic()
        {
            break;
        }
        normalized.pop();
    }
    normalized
}

/// Case-insensitive comparison key for Windows drive/UNC paths, preserving
/// case on POSIX volumes.
pub fn folder_path_key(path: &str) -> String {
    let normalized = normalized_folder_path(path);
    let bytes = normalized.as_bytes();
    let windows_drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    if windows_drive || normalized.starts_with("//") {
        normalized.to_lowercase()
    } else {
        normalized
    }
}

pub fn folder_paths_equal(left: &str, right: &str) -> bool {
    folder_path_key(left) == folder_path_key(right)
}

pub fn folder_path_is_within(path: &str, root: &str) -> bool {
    let path = folder_path_key(path);
    let root = folder_path_key(root);
    if root.is_empty() {
        return false;
    }
    if path == root {
        return true;
    }
    let prefix = if root.ends_with('/') {
        root
    } else {
        format!("{root}/")
    };
    path.starts_with(&prefix)
}

pub fn folder_display_name(path: &str) -> String {
    let normalized = normalized_folder_path(path);
    let trimmed = normalized.trim_end_matches('/');
    let name = trimmed.rsplit('/').next().unwrap_or("");
    if name.is_empty() {
        if normalized.is_empty() {
            "Carpeta".to_owned()
        } else {
            normalized
        }
    } else {
        name.to_owned()
    }
}

/// Relative path from `root` to `path`, or `None` when `path` is outside it.
/// The returned path keeps the spelling of `path` and uses `/` separators.
pub fn folder_relative_path(path: &str, root: &str) -> Option<String> {
    let path = normalized_folder_path(path);
    let root = normalized_folder_path(root);
    if root.is_empty() {
        return None;
    }
    if folder_paths_equal(&path, &root) {
        return Some(String::new());
    }
    if !folder_path_is_within(&path, &root) {
        return None;
    }
    let trimmed_root = root.trim_end_matches('/');
    if path.len() < trimmed_root.len() || !path.is_char_boundary(trimmed_root.len()) {
        return None;
    }
    let (prefix, rest) = path.split_at(trimmed_root.len());
    if !folder_paths_equal(prefix, trimmed_root) {
        return None;
    }
    let relative = rest.trim_start_matches('/');
    if relative.is_empty() {
        None
    } else {
        Some(relative.to_owned())
    }
}

fn normalized_relative_subpath(path: &str) -> String {
    let normalized = normalize_nfc(&path.replace('\\', "/"));
    let mut parts: Vec<&str> = Vec::new();
    for part in normalized.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

fn join_folder_path(base: &str, relative: &str) -> String {
    let base = normalized_folder_path(base);
    let relative = normalized_relative_subpath(relative);
    if relative.is_empty() {
        base
    } else if base.is_empty() {
        relative
    } else if base.ends_with('/') {
        format!("{base}{relative}")
    } else {
        format!("{base}/{relative}")
    }
}

fn parent_relative_path(relative: &str) -> Option<String> {
    if relative.is_empty() {
        return None;
    }
    Some(
        relative
            .rsplit_once('/')
            .map(|(parent, _)| parent.to_owned())
            .unwrap_or_default(),
    )
}

fn folder_filter_matches(track: &Track, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    fold_text(&format!(
        "{} {} {} {} {}",
        track.title,
        track.album_title,
        track.file_name,
        track.artists.join(" "),
        track.genres.join(" ")
    ))
    .contains(needle)
}

fn folder_track_path_cmp(left: &CatalogTrack, right: &CatalogTrack) -> Ordering {
    let left_path = normalized_folder_path(&left.track.path);
    let right_path = normalized_folder_path(&right.track.path);
    left_path
        .to_lowercase()
        .cmp(&right_path.to_lowercase())
        .then_with(|| left_path.cmp(&right_path))
        .then_with(|| left.identity.cmp(&right.identity))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FolderCrumb {
    pub name: String,
    pub relative_path: String,
    pub path: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FolderEntry {
    pub name: String,
    pub relative_path: String,
    pub path: String,
    pub track_count: usize,
}

/// One visible entry of the configured folder browser index.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FolderChoice {
    pub index: usize,
    pub name: String,
    pub path: String,
    pub track_count: usize,
    pub artwork_path: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FolderBrowser {
    pub root_index: usize,
    pub root_path: String,
    pub current_relative_path: String,
    pub current_path: String,
    pub include_subfolders: bool,
    pub crumbs: Vec<FolderCrumb>,
    pub up: Option<FolderCrumb>,
    pub subfolders: Vec<FolderEntry>,
    pub tracks: TrackList,
}

impl LibraryCatalog {
    /// Index shown by the root-folder grid, filtered by display name or path.
    ///
    /// `index` points into [`Self::folders`] so actions stay stable if the
    /// view later redraws with a different filter.
    pub fn folder_choices(&self, filter: &str) -> Vec<FolderChoice> {
        let needle = fold_text(filter.trim());
        self.folders
            .iter()
            .enumerate()
            .filter_map(|(index, folder)| {
                if !needle.is_empty()
                    && !fold_text(&folder.name).contains(&needle)
                    && !fold_text(&folder.path).contains(&needle)
                {
                    return None;
                }
                Some(FolderChoice {
                    index,
                    name: folder.name.clone(),
                    path: folder.path.clone(),
                    track_count: folder.track_indices.len(),
                    artwork_path: folder.artwork_path.clone(),
                })
            })
            .collect()
    }

    /// Navigable folder state for one configured root and relative subpath.
    ///
    /// When `selected_root_path` is absent or no longer exists, the first root
    /// is used, matching Qt. `include_subfolders = false` keeps only files
    /// directly inside the current directory; subfolder entries always count
    /// matching descendants so navigation stays available.
    pub fn folder_browser(
        &self,
        selected_root_path: Option<&str>,
        relative_path: &str,
        include_subfolders: bool,
        filter: &str,
    ) -> Option<FolderBrowser> {
        if self.folders.is_empty() {
            return None;
        }
        let root_index = selected_root_path
            .and_then(|selected| {
                self.folders
                    .iter()
                    .position(|folder| folder_paths_equal(&folder.path, selected))
            })
            .unwrap_or(0);
        let root = self.folders.get(root_index)?;
        let root_path = normalized_folder_path(&root.path);
        let relative = normalized_relative_subpath(relative_path);
        let current_path = join_folder_path(&root_path, &relative);
        let needle = fold_text(filter.trim());

        let mut matched: Vec<(usize, String)> = Vec::new();
        for (index, row) in self.tracks.iter().enumerate() {
            if !folder_path_is_within(&row.track.path, &current_path) {
                continue;
            }
            let Some(row_relative) = folder_relative_path(&row.track.path, &current_path) else {
                continue;
            };
            if row_relative.is_empty() || !folder_filter_matches(&row.track, &needle) {
                continue;
            }
            matched.push((index, row_relative));
        }

        let mut children: BTreeMap<String, FolderEntry> = BTreeMap::new();
        for (_, row_relative) in &matched {
            let Some((child_name, _)) = row_relative.split_once('/') else {
                continue;
            };
            let key = child_name.to_lowercase();
            let child_relative = if relative.is_empty() {
                child_name.to_owned()
            } else {
                format!("{relative}/{child_name}")
            };
            let entry = children.entry(key).or_insert_with(|| FolderEntry {
                name: child_name.to_owned(),
                relative_path: child_relative.clone(),
                path: join_folder_path(&root_path, &child_relative),
                track_count: 0,
            });
            entry.track_count += 1;
        }
        let mut subfolders: Vec<FolderEntry> = children.into_values().collect();
        subfolders.sort_by(|left, right| {
            left.name
                .to_lowercase()
                .cmp(&right.name.to_lowercase())
                .then_with(|| left.name.cmp(&right.name))
        });

        let mut song_indices: Vec<usize> = matched
            .iter()
            .filter_map(|(index, row_relative)| {
                (include_subfolders || !row_relative.contains('/')).then_some(*index)
            })
            .collect();
        song_indices.sort_by(|&left, &right| {
            folder_track_path_cmp(&self.tracks[left], &self.tracks[right])
        });
        let tracks = self.track_list(&song_indices);

        let mut crumbs = vec![FolderCrumb {
            name: folder_display_name(&root_path),
            relative_path: String::new(),
            path: root_path.clone(),
        }];
        let mut accumulated = String::new();
        for segment in relative.split('/').filter(|segment| !segment.is_empty()) {
            if accumulated.is_empty() {
                accumulated.push_str(segment);
            } else {
                accumulated.push('/');
                accumulated.push_str(segment);
            }
            crumbs.push(FolderCrumb {
                name: segment.to_owned(),
                relative_path: accumulated.clone(),
                path: join_folder_path(&root_path, &accumulated),
            });
        }

        let up = parent_relative_path(&relative).map(|parent_relative| {
            let name = if parent_relative.is_empty() {
                folder_display_name(&root_path)
            } else {
                parent_relative.rsplit('/').next().unwrap_or("").to_owned()
            };
            FolderCrumb {
                name,
                path: join_folder_path(&root_path, &parent_relative),
                relative_path: parent_relative,
            }
        });

        Some(FolderBrowser {
            root_index,
            root_path,
            current_relative_path: relative,
            current_path,
            include_subfolders,
            crumbs,
            up,
            subfolders,
            tracks,
        })
    }

    /// Navigates using an absolute folder path, selecting the most specific
    /// configured root that contains it.
    pub fn folder_browser_at(
        &self,
        folder_path: &str,
        include_subfolders: bool,
        filter: &str,
    ) -> Option<FolderBrowser> {
        let mut best: Option<(usize, usize)> = None;
        for (index, root) in self.folders.iter().enumerate() {
            if !folder_path_is_within(folder_path, &root.path) {
                continue;
            }
            let len = normalized_folder_path(&root.path).len();
            if best.is_none_or(|(_, best_len)| len > best_len) {
                best = Some((index, len));
            }
        }
        let (root_index, _) = best?;
        let root_path = &self.folders[root_index].path;
        let relative = folder_relative_path(folder_path, root_path)?;
        self.folder_browser(Some(root_path), &relative, include_subfolders, filter)
    }

    pub fn folder_track_list_in(
        &self,
        folder_path: &str,
        include_subfolders: bool,
        filter: &str,
    ) -> Option<TrackList> {
        self.folder_browser_at(folder_path, include_subfolders, filter)
            .map(|browser| browser.tracks)
    }

    /// Compatibility lookup for a configured folder/root or legacy parent
    /// group. Returns that group's tracks in snapshot order.
    pub fn folder_track_list(&self, path: &str) -> Option<TrackList> {
        if let Some(folder) = self
            .folders
            .iter()
            .find(|folder| folder_paths_equal(&folder.path, path))
        {
            return Some(self.track_list(&folder.track_indices));
        }
        if self.folder_roots.is_empty()
            || !self
                .folder_roots
                .iter()
                .any(|root| folder_path_is_within(path, &root.path))
        {
            return None;
        }
        let indices: Vec<usize> = self
            .tracks
            .iter()
            .enumerate()
            .filter_map(|(index, row)| {
                folder_path_is_within(&row.track.path, path).then_some(index)
            })
            .collect();
        Some(self.track_list(&indices))
    }

    pub fn set_folder_roots(&mut self, roots: Vec<Folder>) {
        let folders = build_root_folders(&self.tracks, &roots);
        self.folder_roots = roots;
        self.folders = folders;
    }
}

pub(super) fn build_legacy_folders(rows: &[CatalogTrack]) -> Vec<FolderGroup> {
    let mut groups: BTreeMap<String, FolderGroup> = BTreeMap::new();
    for (index, row) in rows.iter().enumerate() {
        let path = normalized_folder_path(&row.track.path);
        let Some((parent, _)) = path.rsplit_once('/') else {
            continue;
        };
        let parent = if parent.is_empty() {
            "/".to_owned()
        } else if parent.len() == 2
            && parent.as_bytes()[0].is_ascii_alphabetic()
            && parent.as_bytes()[1] == b':'
        {
            format!("{parent}/")
        } else {
            parent.to_owned()
        };
        let key = folder_path_key(&parent);
        let folder = groups.entry(key).or_insert_with(|| FolderGroup {
            name: folder_display_name(&parent),
            path: parent,
            track_indices: Vec::new(),
            artwork_path: row.artwork_path.clone(),
        });
        folder.track_indices.push(index);
        if folder.artwork_path.is_none() {
            folder.artwork_path = row.artwork_path.clone();
        }
    }
    let mut folders: Vec<FolderGroup> = groups.into_values().collect();
    folders.sort_by(|left, right| {
        folder_path_key(&left.path)
            .cmp(&folder_path_key(&right.path))
            .then_with(|| left.path.cmp(&right.path))
    });
    folders
}

pub(super) fn build_root_folders(rows: &[CatalogTrack], roots: &[Folder]) -> Vec<FolderGroup> {
    roots
        .iter()
        .map(|root| {
            let mut track_indices = Vec::new();
            let mut artwork_path = None;
            for (index, row) in rows.iter().enumerate() {
                if folder_path_is_within(&row.track.path, &root.path) {
                    track_indices.push(index);
                    if artwork_path.is_none() {
                        artwork_path = row.artwork_path.clone();
                    }
                }
            }
            FolderGroup {
                name: folder_display_name(&root.path),
                path: root.path.clone(),
                track_indices,
                artwork_path,
            }
        })
        .collect()
}
