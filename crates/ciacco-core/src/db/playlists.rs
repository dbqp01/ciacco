//! `.m3u` / `.m3u8` playlist management under the configured `AppPaths.playlists` directory.

use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use icu_normalizer::ComposingNormalizerBorrowed;
use walkdir::WalkDir;

use crate::db::indexer::is_link_or_reparse;
use crate::db::schema::{
    canonicalize_clean, is_path_under_folder, safe_path, trim_trailing_path_separators,
};
use crate::db::{DbError, DbResult};
use crate::models::{CustomPlaylist, Playlist};

const PLAYLIST_EXTENSIONS: &[&str] = &["m3u", "m3u8"];
/// App-managed playlists live in their own subfolder so scanned library playlists stay read-only.
const CUSTOM_PLAYLIST_DIR: &str = "Ciacco";
/// The atomic rewrite swaps in a new file, so the creation time must live in the content.
const CREATED_MARKER: &str = "#CIACCO-CREATED:";
const STALE_OCCURRENCE: &str =
    "La canción ya no está en la lista. Vuelve a abrirla antes de editarla.";
static TMP_FILE_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Resolves the fallback playlists directory when callers use `Database::open_at`.
/// Prefer passing `AppPaths.playlists` via `Database::open_with_paths`.
pub fn default_playlists_dir(app_data_dir: &Path) -> PathBuf {
    #[cfg(target_os = "android")]
    {
        app_data_dir.join("Playlists")
    }
    #[cfg(not(target_os = "android"))]
    {
        if let Some(music_dir) = dirs::audio_dir() {
            music_dir.join("Ciacco").join("Playlists")
        } else {
            app_data_dir.join("Playlists")
        }
    }
}

/// Resolves the folder where the app writes its own editable playlists.
pub fn custom_playlists_dir(playlists_dir: &Path) -> PathBuf {
    playlists_dir.join(CUSTOM_PLAYLIST_DIR)
}

/// Creates the managed folder when missing and verifies it is a real directory
/// directly under `playlists_dir`, returning its canonical path. Refuses links
/// and reparse points before any caller creates or opens files inside it.
pub(crate) fn ensure_managed_custom_dir(playlists_dir: &Path) -> DbResult<PathBuf> {
    let dir = custom_playlists_dir(playlists_dir);
    let not_managed = || DbError::Message("Custom playlists folder is not managed".into());
    match fs::symlink_metadata(&dir) {
        Ok(_) => {}
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => fs::create_dir_all(&dir)?,
        Err(err) => return Err(err.into()),
    }
    let meta = fs::symlink_metadata(&dir)?;
    if is_link_or_reparse(&meta) || !meta.file_type().is_dir() {
        return Err(not_managed());
    }
    let managed = canonicalize_clean(&dir)?;
    let root = canonicalize_clean(playlists_dir)?;
    if managed.parent() != Some(root.as_path())
        || !managed
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.eq_ignore_ascii_case(CUSTOM_PLAYLIST_DIR))
    {
        return Err(not_managed());
    }
    Ok(managed)
}

/// Scans `playlists_dir` for `.m3u` / `.m3u8` files (including nested playlist folders).
/// The app-managed subfolder is excluded: those playlists are edited, not scanned.
pub fn list_playlists(playlists_dir: &Path) -> DbResult<Vec<Playlist>> {
    if !playlists_dir.exists() {
        return Ok(Vec::new());
    }
    let Ok(walk_root) = canonicalize_clean(playlists_dir) else {
        return Ok(Vec::new());
    };

    let custom_dir = custom_playlists_dir(playlists_dir);
    let custom_dir_str = custom_dir.to_string_lossy().to_string();
    let mut playlists = Vec::new();
    for entry in WalkDir::new(&walk_root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|entry| {
            entry.depth() == 0
                || fs::symlink_metadata(entry.path()).is_ok_and(|meta| !is_link_or_reparse(&meta))
        })
        .filter_map(Result::ok)
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let Ok(relative) = entry.path().strip_prefix(&walk_root) else {
            continue;
        };
        let path = playlists_dir.join(relative);
        if !is_playlist_file(&path)
            || is_path_under_folder(&path.to_string_lossy(), &custom_dir_str)
        {
            continue;
        }
        let Ok(validated) = existing_playlist_for_read(playlists_dir, &path.to_string_lossy())
        else {
            continue;
        };

        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Untitled")
            .to_string();

        let folder_name = path
            .parent()
            .and_then(|parent| parent.strip_prefix(playlists_dir).ok())
            .map(|rel| rel.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default();

        let track_paths = read_playlist_entries(&validated).unwrap_or_default();

        playlists.push(Playlist {
            name,
            path: path.to_string_lossy().to_string(),
            folder_name,
            track_count: track_paths.len() as u32,
        });
    }

    playlists.sort_by_cached_key(|p| (p.folder_name.to_lowercase(), p.name.to_lowercase()));

    Ok(playlists)
}

fn is_plugin_uri(line: &str) -> bool {
    line.starts_with("plugin://")
}

fn resolve_playlist_track(parent_dir: &Path, line: &str) -> String {
    if is_plugin_uri(line) {
        return line.to_string();
    }
    let candidate = Path::new(line);
    if candidate.is_absolute() {
        candidate.to_string_lossy().to_string()
    } else {
        parent_dir.join(candidate).to_string_lossy().to_string()
    }
}

/// Decodes playlist bytes: UTF-8 (BOM optional) first, else Windows-1252 — the
/// encoding legacy Winamp/foobar `.m3u` files on Spanish Windows use. Lossy UTF-8
/// would turn every accented byte into U+FFFD and no path would match a real file.
pub(crate) fn decode_playlist_content(bytes: &[u8]) -> std::borrow::Cow<'_, str> {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(text) => std::borrow::Cow::Borrowed(text),
        Err(_) => std::borrow::Cow::Owned(bytes.iter().map(|&b| decode_cp1252(b)).collect()),
    }
}

fn decode_cp1252(byte: u8) -> char {
    const HIGH: [char; 32] = [
        '\u{20AC}', '\u{0081}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}',
        '\u{2021}', '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{008D}',
        '\u{017D}', '\u{008F}', '\u{0090}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}',
        '\u{2022}', '\u{2013}', '\u{2014}', '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}',
        '\u{0153}', '\u{009D}', '\u{017E}', '\u{0178}',
    ];
    match byte {
        0x80..=0x9F => HIGH[usize::from(byte - 0x80)],
        _ => char::from(byte),
    }
}

/// Reads all track file paths from an `.m3u` or `.m3u8` file, resolving relative paths
/// against the playlist file's parent directory.
pub fn read_playlist_entries(playlist_path: &Path) -> DbResult<Vec<String>> {
    if !playlist_path.exists() {
        return Err(DbError::Message(format!(
            "Playlist not found: {}",
            playlist_path.display()
        )));
    }

    let bytes = fs::read(playlist_path)?;
    let content = decode_playlist_content(&bytes);
    let parent_dir = playlist_path.parent().unwrap_or_else(|| Path::new("."));
    let mut tracks = Vec::new();

    for raw_line in content.lines() {
        let line = raw_line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        tracks.push(resolve_playlist_track(parent_dir, line));
    }

    Ok(tracks)
}

pub(crate) fn is_playlist_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| {
            let lower = ext.to_lowercase();
            PLAYLIST_EXTENSIONS.contains(&lower.as_str())
        })
        .unwrap_or(false)
}

// --- App-managed custom playlists ---

pub fn list_custom_playlists(playlists_dir: &Path) -> DbResult<Vec<CustomPlaylist>> {
    let dir = custom_playlists_dir(playlists_dir);
    let meta = match fs::symlink_metadata(&dir) {
        Ok(meta) => meta,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(err.into()),
    };
    if is_link_or_reparse(&meta) || !meta.file_type().is_dir() {
        return Ok(Vec::new());
    }

    let mut playlists = Vec::new();
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let path = entry.path();
        if !entry.file_type()?.is_file() || !is_playlist_file(&path) {
            continue;
        }
        if existing_playlist_for_read(playlists_dir, &path.to_string_lossy()).is_err() {
            continue;
        }
        playlists.push(custom_playlist_from_file(&path));
    }

    // Newest first, matching the order the UI prepends newly created lists in.
    playlists.sort_by(|a, b| {
        b.created_at
            .cmp(&a.created_at)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(playlists)
}

pub fn create_custom_playlist(
    playlists_dir: &Path,
    name: &str,
    track_paths: &[String],
    created_at: Option<i64>,
) -> DbResult<CustomPlaylist> {
    let clean = sanitize_playlist_name(name)
        .ok_or_else(|| DbError::Message("Invalid playlist name".to_string()))?;
    ensure_managed_custom_dir(playlists_dir)?;
    let dir = custom_playlists_dir(playlists_dir);
    let path = unique_playlist_path(&dir, &clean);
    write_playlist_file(&path, track_paths, created_at, PlaylistStructure::default())?;
    Ok(custom_playlist_from_file(&path))
}

/// Append to the actual file, not the subset currently visible in the library.
/// The caller holds the playlist write lock across this read and replacement.
/// Matching Qt's picker/add contract, an equivalent existing entry makes this a
/// no-op (`Ok(false)`); duplicate occurrences already present in a file are
/// still preserved byte-for-byte and can be edited by occurrence.
pub(crate) fn add_custom_playlist_track(
    playlists_dir: &Path,
    path: &str,
    track: &str,
) -> DbResult<bool> {
    let file = validate_custom_playlist_path(playlists_dir, path)?;
    add_track_to_validated_playlist(&file, track)
}

/// Writes only to a path already validated by its caller.
pub(super) fn add_track_to_validated_playlist(file: &Path, track: &str) -> DbResult<bool> {
    let track = track.trim();
    if track.is_empty() || track.starts_with('#') || track.contains(['\n', '\r', '\0']) {
        return Err(DbError::Message("Invalid playlist track".into()));
    }
    // Do not recreate a deleted list, or overwrite a list we failed to read.
    let bytes = fs::read(file)?;
    let content = decode_playlist_content(&bytes);
    let parent = file.parent().unwrap_or_else(|| Path::new("."));
    let key = track_key(parent, track);
    if content
        .lines()
        .map(str::trim)
        .any(|line| !line.is_empty() && !line.starts_with('#') && track_key(parent, line) == key)
    {
        return Ok(false);
    }

    // Append raw bytes so existing comments, encoding, BOM, EXTINF blocks,
    // relative paths, duplicates and line endings stay byte-for-byte intact.
    let newline: &[u8] = if bytes.windows(2).any(|pair| pair.starts_with(b"\r\n")) {
        b"\r\n"
    } else {
        b"\n"
    };
    let mut updated = Vec::with_capacity(bytes.len() + track.len() + 8);
    updated.extend_from_slice(&bytes);
    if !bytes.is_empty() && !bytes.ends_with(b"\n") {
        updated.extend_from_slice(newline);
    }
    updated.extend_from_slice(track.as_bytes());
    updated.extend_from_slice(newline);
    write_playlist_atomic(file, &updated)?;
    Ok(true)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaylistMoveDirection {
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PlaylistLineKind {
    Empty,
    Comment,
    Extinf,
    Track,
}

struct PlaylistOccurrenceLines {
    annotations: Vec<usize>,
    track: usize,
}

impl PlaylistOccurrenceLines {
    fn block_start(&self) -> usize {
        self.annotations.first().copied().unwrap_or(self.track)
    }
}

fn playlist_line_body(line: &[u8]) -> &[u8] {
    let body = line.strip_suffix(b"\n").unwrap_or(line);
    body.strip_suffix(b"\r").unwrap_or(body)
}

fn playlist_line_kind(line: &[u8]) -> PlaylistLineKind {
    let decoded = decode_playlist_content(playlist_line_body(line));
    let trimmed = decoded.trim().trim_start_matches('\u{feff}');
    if trimmed.is_empty() {
        return PlaylistLineKind::Empty;
    }
    match trimmed.strip_prefix('#') {
        Some(comment) if comment.to_ascii_uppercase().starts_with("EXTINF") => {
            PlaylistLineKind::Extinf
        }
        Some(_) => PlaylistLineKind::Comment,
        None => PlaylistLineKind::Track,
    }
}

fn playlist_raw_lines(body: &[u8]) -> Vec<&[u8]> {
    body.split_inclusive(|byte| *byte == b'\n').collect()
}

/// Mirrors `read_playlist_structure`: a track occurrence owns every pending
/// `#EXTINF` line since the previous track, even with unrelated comments or
/// blank lines in between.
fn playlist_occurrence_lines(lines: &[&[u8]]) -> Vec<PlaylistOccurrenceLines> {
    let mut out = Vec::new();
    let mut pending = Vec::new();
    for (index, line) in lines.iter().copied().enumerate() {
        match playlist_line_kind(line) {
            PlaylistLineKind::Empty | PlaylistLineKind::Comment => {}
            PlaylistLineKind::Extinf => pending.push(index),
            PlaylistLineKind::Track => {
                out.push(PlaylistOccurrenceLines {
                    annotations: std::mem::take(&mut pending),
                    track: index,
                });
            }
        }
    }
    out
}

fn without_playlist_occurrence(bytes: &[u8], occurrence: usize) -> Option<Vec<u8>> {
    const BOM: &[u8] = &[0xEF, 0xBB, 0xBF];
    let body = bytes.strip_prefix(BOM).unwrap_or(bytes);
    let lines = playlist_raw_lines(body);
    let occurrences = playlist_occurrence_lines(&lines);
    let target = occurrences.get(occurrence)?;
    let mut skip = vec![false; lines.len()];
    for &line in &target.annotations {
        skip[line] = true;
    }
    skip[target.track] = true;

    let mut updated = Vec::with_capacity(bytes.len());
    if bytes.starts_with(BOM) {
        updated.extend_from_slice(BOM);
    }
    for (line, skip) in lines.iter().copied().zip(skip) {
        if !skip {
            updated.extend_from_slice(line);
        }
    }
    Some(updated)
}

fn reassemble_playlist_lines(original: &[u8], ordered: &[&[u8]]) -> Vec<u8> {
    const BOM: &[u8] = &[0xEF, 0xBB, 0xBF];
    let body = original.strip_prefix(BOM).unwrap_or(original);
    let had_bom = original.starts_with(BOM);
    let had_final_newline = body.ends_with(b"\n");
    let newline: &[u8] = if body.windows(2).any(|pair| pair.starts_with(b"\r\n")) {
        b"\r\n"
    } else {
        b"\n"
    };
    let mut updated = Vec::with_capacity(original.len());
    if had_bom {
        updated.extend_from_slice(BOM);
    }
    for (index, line) in ordered.iter().copied().enumerate() {
        updated.extend_from_slice(line);
        if index + 1 < ordered.len() && !line.ends_with(b"\n") {
            updated.extend_from_slice(newline);
        }
    }
    if !had_final_newline {
        if updated.ends_with(b"\r\n") {
            updated.truncate(updated.len() - 2);
        } else if updated.ends_with(b"\n") {
            updated.pop();
        }
    }
    updated
}

/// Remove exactly one occurrence (0-based in file order), keeping every other
/// copy and its annotation. Raw surviving lines, encoding, BOM, comments and
/// line endings stay untouched. The caller holds the playlist write lock.
pub(crate) fn remove_custom_playlist_occurrence(
    playlists_dir: &Path,
    path: &str,
    occurrence: usize,
) -> DbResult<()> {
    let file = existing_custom_playlist_for_removal(playlists_dir, path)?;
    let bytes = fs::read(&file)?;
    let Some(updated) = without_playlist_occurrence(&bytes, occurrence) else {
        return Err(DbError::Message(STALE_OCCURRENCE.into()));
    };
    write_playlist_atomic(&file, &updated)
}

/// Swap one occurrence with its immediate neighbour while carrying its
/// `#EXTINF` block. Moving past either edge is a no-op (`Ok(false)`) and does
/// not rewrite the file. The caller holds the playlist write lock.
pub(crate) fn move_custom_playlist_occurrence(
    playlists_dir: &Path,
    path: &str,
    occurrence: usize,
    direction: PlaylistMoveDirection,
) -> DbResult<bool> {
    let file = existing_custom_playlist_for_removal(playlists_dir, path)?;
    let bytes = fs::read(&file)?;
    const BOM: &[u8] = &[0xEF, 0xBB, 0xBF];
    let body = bytes.strip_prefix(BOM).unwrap_or(bytes.as_slice());
    let lines = playlist_raw_lines(body);
    let occurrences = playlist_occurrence_lines(&lines);
    if occurrence >= occurrences.len() {
        return Err(DbError::Message(STALE_OCCURRENCE.into()));
    }
    let neighbour = match direction {
        PlaylistMoveDirection::Up if occurrence == 0 => return Ok(false),
        PlaylistMoveDirection::Up => occurrence - 1,
        PlaylistMoveDirection::Down if occurrence + 1 >= occurrences.len() => return Ok(false),
        PlaylistMoveDirection::Down => occurrence + 1,
    };
    let (left, right) = if neighbour < occurrence {
        (neighbour, occurrence)
    } else {
        (occurrence, neighbour)
    };
    let left_start = occurrences[left].block_start();
    let left_end = occurrences[left].track;
    let right_start = occurrences[right].block_start();
    let right_end = occurrences[right].track;
    if left_end >= right_start {
        return Err(DbError::Message("Invalid playlist occurrence order".into()));
    }

    let mut ordered: Vec<&[u8]> = Vec::with_capacity(lines.len());
    ordered.extend_from_slice(&lines[..left_start]);
    ordered.extend_from_slice(&lines[right_start..=right_end]);
    ordered.extend_from_slice(&lines[left_end + 1..right_start]);
    ordered.extend_from_slice(&lines[left_start..=left_end]);
    ordered.extend_from_slice(&lines[right_end + 1..]);
    let updated = reassemble_playlist_lines(bytes.as_slice(), &ordered);
    write_playlist_atomic(&file, &updated)?;
    Ok(true)
}

/// Removes every matching occurrence without reparsing and rewriting the
/// surviving entries. The caller holds the per-profile playlist write lock.
pub(crate) fn remove_custom_playlist_track(
    playlists_dir: &Path,
    path: &str,
    track: &str,
) -> DbResult<bool> {
    let file = existing_custom_playlist_for_removal(playlists_dir, path)?;
    if track.trim().is_empty() || track.starts_with('#') || track.contains(['\n', '\r', '\0']) {
        return Err(DbError::Message("Invalid playlist track".into()));
    }
    let bytes = fs::read(&file)?;
    // Resolve relative entries as the library reader does, against the
    // playlist's declared parent, not the verbatim path used for the write.
    let parent = Path::new(path).parent().unwrap_or_else(|| Path::new("."));
    let Some(updated) = without_playlist_track(&bytes, parent, track) else {
        return Ok(false);
    };
    write_playlist_atomic(&file, &updated)?;
    Ok(true)
}

fn without_playlist_track(bytes: &[u8], parent: &Path, track: &str) -> Option<Vec<u8>> {
    let body = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    let utf8 = std::str::from_utf8(body).is_ok();
    let nfc = ComposingNormalizerBorrowed::new_nfc();
    let target = resolve_playlist_track(parent, track);
    let target_key = safe_path(&nfc.normalize(&target));
    let target_spelling = lexical_path(Path::new(&target));
    let mut canonical_target = None;

    let mut offset = bytes.len() - body.len();
    let mut pending_extinf = Vec::new();
    let mut remove = Vec::new();
    for raw in body.split_inclusive(|byte| *byte == b'\n') {
        let end = offset + raw.len();
        let span = offset..end;
        offset = end;
        let decoded = if utf8 {
            decode_playlist_content(raw)
        } else {
            // Match the reader's whole-file encoding decision. Write the raw
            // bytes back, not re-encoded text, for every line that stays.
            std::borrow::Cow::Owned(raw.iter().map(|&b| decode_cp1252(b)).collect())
        };
        let line = decoded.trim().trim_start_matches('\u{feff}');
        if line
            .get(..8)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("#EXTINF:"))
        {
            pending_extinf.push(span);
        } else if !line.is_empty() && !line.starts_with('#') {
            let resolved = resolve_playlist_track(parent, line);
            let matches = if resolved == target {
                true
            } else if is_plugin_uri(line)
                || is_plugin_uri(track)
                || safe_path(&nfc.normalize(&resolved)) != target_key
            {
                false
            } else {
                let candidate = Path::new(&resolved);
                // v4 folded case and NFC unconditionally. Be conservative:
                // different spellings on a sensitive volume can name different
                // songs. Only remove those aliases if the filesystem agrees.
                match (
                    canonical_target
                        .get_or_insert_with(|| fs::canonicalize(&target).ok())
                        .as_ref(),
                    fs::canonicalize(candidate).ok(),
                ) {
                    (Some(expected), Some(actual)) => expected == &actual,
                    _ => lexical_path(candidate) == target_spelling,
                }
            };
            if matches {
                remove.append(&mut pending_extinf);
                remove.push(span);
            } else {
                pending_extinf.clear();
            }
        }
    }
    if remove.is_empty() {
        return None;
    }
    let mut updated =
        Vec::with_capacity(bytes.len() - remove.iter().map(|range| range.len()).sum::<usize>());
    let mut offset = 0;
    for range in remove {
        updated.extend_from_slice(&bytes[offset..range.start]);
        offset = range.end;
    }
    updated.extend_from_slice(&bytes[offset..]);
    Some(updated)
}

/// Lexical comparison for offline tracks retains case, Unicode spelling and
/// the drive/root. Only separators and dot segments can be aliases here.
fn lexical_path(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir
                if matches!(
                    normalized.components().next_back(),
                    Some(Component::Normal(_))
                ) =>
            {
                normalized.pop();
            }
            part => normalized.push(part.as_os_str()),
        }
    }
    normalized
}

pub fn set_custom_playlist_tracks(
    playlists_dir: &Path,
    path: &str,
    track_paths: &[String],
) -> DbResult<()> {
    let file = validate_custom_playlist_path(playlists_dir, path)?;
    // Only creation may start from an empty file. A stale editor must not
    // resurrect a deleted list or replace a list we couldn't read.
    let existing = read_playlist_structure(&file)?;
    write_playlist_file(&file, track_paths, None, existing)
}

pub fn rename_custom_playlist(
    playlists_dir: &Path,
    path: &str,
    name: &str,
) -> DbResult<CustomPlaylist> {
    let file = validate_custom_playlist_path(playlists_dir, path)?;
    let clean = sanitize_playlist_name(name)
        .ok_or_else(|| DbError::Message("Invalid playlist name".to_string()))?;
    let dir = custom_playlists_dir(playlists_dir);
    let direct = dir.join(format!("{clean}.m3u8"));
    // A case-only rename resolves to the file itself; that is not a name collision.
    let target = if is_same_file(&direct, &file) {
        direct
    } else {
        unique_playlist_path(&dir, &clean)
    };
    if target != file {
        fs::rename(&file, &target)?;
    }
    Ok(custom_playlist_from_file(&target))
}

pub fn delete_custom_playlist(playlists_dir: &Path, path: &str) -> DbResult<()> {
    let file = match validate_custom_playlist_path(playlists_dir, path) {
        Ok(file) => file,
        // Deleting an already-missing playlist stays idempotent.
        Err(DbError::Io(err)) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(err),
    };
    match fs::remove_file(&file) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err.into()),
    }
}

fn custom_playlist_from_file(path: &Path) -> CustomPlaylist {
    let name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Playlist")
        .to_string();
    let structure = read_playlist_structure(path).unwrap_or_default();
    let created_at = header_created_at(&structure.header)
        .or_else(|| file_created_at(path))
        .unwrap_or(0);
    CustomPlaylist {
        name,
        path: path.to_string_lossy().to_string(),
        track_paths: structure
            .entries
            .into_iter()
            .map(|(track, _)| track)
            .collect(),
        created_at,
    }
}

/// Resolves an existing regular file below `root`, rejecting symlink/reparse
/// components and `..` traversal above `root`.
fn regular_file_under(
    root: &Path,
    path: &Path,
    not_allowed: impl Fn() -> DbError,
) -> DbResult<PathBuf> {
    let relative = path.strip_prefix(root).map_err(|_| not_allowed())?;
    let mut cur = fs::canonicalize(root)?;
    let root_real = cur.clone();
    let mut parts = relative.components().peekable();
    while let Some(part) = parts.next() {
        match part {
            Component::CurDir => continue,
            Component::ParentDir => {
                if cur == root_real || !cur.pop() || !cur.starts_with(&root_real) {
                    return Err(not_allowed());
                }
            }
            Component::Normal(segment) => {
                cur.push(segment);
                let meta = fs::symlink_metadata(&cur)?;
                if is_link_or_reparse(&meta) {
                    return Err(not_allowed());
                }
                if parts.peek().is_some() {
                    if !meta.file_type().is_dir() {
                        return Err(not_allowed());
                    }
                } else if !meta.file_type().is_file() {
                    return Err(not_allowed());
                }
            }
            _ => return Err(not_allowed()),
        }
    }
    Ok(cur)
}

/// Only files directly inside the app-managed subfolder may be rewritten or deleted.
/// The lexical check also has to hold on disk: do not follow a linked playlist or a
/// redirected managed directory.
fn validate_custom_playlist_path(playlists_dir: &Path, path: &str) -> DbResult<PathBuf> {
    let file = PathBuf::from(trim_trailing_path_separators(path));
    let dir = custom_playlists_dir(playlists_dir);
    let not_managed = || DbError::Message(format!("Not a custom playlist: {path}"));
    let direct_child = file
        .parent()
        .map(|parent| safe_path(&parent.to_string_lossy()))
        == Some(safe_path(&dir.to_string_lossy()));
    if !direct_child || !is_playlist_file(&file) {
        return Err(not_managed());
    }
    let resolved = regular_file_under(playlists_dir, &file, not_managed)?;
    let canonical = canonicalize_clean(&resolved)?;
    let root = canonicalize_clean(playlists_dir)?;
    let managed = canonicalize_clean(&dir)?;
    if canonical.parent() != Some(managed.as_path())
        || managed.parent() != Some(root.as_path())
        || !managed
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.eq_ignore_ascii_case(CUSTOM_PLAYLIST_DIR))
    {
        return Err(not_managed());
    }
    // Keep the declared lexical path so relative entries resolve against the
    // same parent the readers use, even when a parent folder is linked.
    Ok(file)
}

pub(crate) fn existing_custom_playlist_for_removal(
    playlists_dir: &Path,
    path: &str,
) -> DbResult<PathBuf> {
    validate_custom_playlist_path(playlists_dir, path)
}

/// Resolves an existing playlist file under `playlists_dir`, rejecting links/reparse
/// points and lexical or on-disk escapes.
pub(crate) fn existing_playlist_for_read(playlists_dir: &Path, path: &str) -> DbResult<PathBuf> {
    let candidate = Path::new(trim_trailing_path_separators(path));
    let not_allowed =
        || DbError::Message(format!("Not a playlist in the playlists folder: {path}"));
    if !is_path_under_folder(path, &playlists_dir.to_string_lossy()) || !is_playlist_file(candidate)
    {
        return Err(not_allowed());
    }
    let _ = regular_file_under(playlists_dir, candidate, not_allowed)?;
    Ok(candidate.to_path_buf())
}

/// Keeps names usable as file names on Windows and Android, falling back to `None`
/// when nothing safe is left.
fn sanitize_playlist_name(name: &str) -> Option<String> {
    let mut clean: String = name
        .trim()
        .chars()
        .map(|ch| {
            if ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
            {
                '-'
            } else {
                ch
            }
        })
        .collect();
    while clean.ends_with('.') || clean.ends_with(' ') {
        clean.pop();
    }
    let clean = clean.trim();
    if clean.is_empty() || clean == "." || clean == ".." {
        return None;
    }

    const RESERVED: &[&str] = &[
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
        "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    if RESERVED
        .iter()
        .any(|reserved| clean.eq_ignore_ascii_case(reserved))
    {
        Some(format!("_{clean}"))
    } else {
        Some(clean.to_string())
    }
}

fn unique_playlist_path(dir: &Path, name: &str) -> PathBuf {
    let mut candidate = dir.join(format!("{name}.m3u8"));
    let mut counter = 2;
    while candidate.exists() {
        candidate = dir.join(format!("{name} ({counter}).m3u8"));
        counter += 1;
    }
    candidate
}

/// Atomic `.m3u8` write. Header comments, the creation stamp and each track's
/// `#EXTINF` line survive a rewrite; comments placed between tracks are dropped.
fn write_playlist_file(
    path: &Path,
    track_paths: &[String],
    created_at: Option<i64>,
    structure: PlaylistStructure,
) -> DbResult<()> {
    let created_at = header_created_at(&structure.header)
        .or(created_at)
        .or_else(|| file_created_at(path))
        .unwrap_or_else(now_ms);
    let mut content = String::from("#EXTM3U\n");
    content.push_str(&format!("{CREATED_MARKER}{created_at}\n"));
    for comment in structure.header {
        if comment.eq_ignore_ascii_case("#EXTM3U") || comment.starts_with(CREATED_MARKER) {
            continue;
        }
        content.push_str(&comment);
        content.push('\n');
    }
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    // Annotations belong to occurrences, not just track IDs. A new occurrence
    // after all original occurrences must not inherit an earlier annotation.
    let mut annotations = structure
        .entries
        .iter()
        .any(|(_, lines)| !lines.is_empty())
        .then(|| {
            let mut map: HashMap<String, VecDeque<Vec<String>>> = HashMap::new();
            for (resolved, lines) in structure.entries {
                map.entry(resolved_track_key(resolved))
                    .or_default()
                    .push_back(lines);
            }
            map
        });
    for track in track_paths
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty() && !s.contains(['\n', '\r']))
    {
        if let Some(lines) = annotations
            .as_mut()
            .and_then(|map| map.get_mut(&track_key(parent, track)))
            .and_then(VecDeque::pop_front)
        {
            for line in lines {
                content.push_str(&line);
                content.push('\n');
            }
        }
        content.push_str(track);
        content.push('\n');
    }

    write_playlist_atomic(path, content.as_bytes())
}

/// Same-directory replacement shared by full rewrites and targeted edits.
fn write_playlist_atomic(path: &Path, content: &[u8]) -> DbResult<()> {
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("playlist.m3u8");
    let tmp = path.with_file_name(format!(
        "{file_name}.{}.{}.tmp",
        std::process::id(),
        TMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    if let Err(err) = fs::write(&tmp, content).and_then(|()| fs::rename(&tmp, path)) {
        let _ = fs::remove_file(&tmp);
        return Err(err.into());
    }
    Ok(())
}

#[derive(Default)]
struct PlaylistStructure {
    header: Vec<String>,
    entries: Vec<(String, Vec<String>)>,
}

/// Returns the header comments, per-track `#EXTINF` blocks, and resolved track paths in one read.
fn read_playlist_structure(path: &Path) -> DbResult<PlaylistStructure> {
    let mut out = PlaylistStructure::default();
    let bytes = fs::read(path)?;
    let content = decode_playlist_content(&bytes);
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let mut pending_extinf: Vec<String> = Vec::new();
    let mut seen_track = false;

    for raw_line in content.lines() {
        let line = raw_line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() {
            continue;
        }
        if let Some(comment) = line.strip_prefix('#') {
            if comment.to_ascii_uppercase().starts_with("EXTINF") {
                pending_extinf.push(line.to_string());
            } else if !seen_track {
                out.header.push(line.to_string());
            }
            continue;
        }
        seen_track = true;
        out.entries.push((
            resolve_playlist_track(parent, line),
            std::mem::take(&mut pending_extinf),
        ));
    }

    Ok(out)
}

fn track_key(parent: &Path, track: &str) -> String {
    resolved_track_key(resolve_playlist_track(parent, track))
}

fn resolved_track_key(resolved: String) -> String {
    if is_plugin_uri(&resolved) {
        // The provider track ID is opaque, unlike a local file path.
        resolved
    } else {
        safe_path(&resolved)
    }
}

/// `canonicalize` resolves NTFS case folding, so a case-only rename maps to the same file.
fn is_same_file(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

fn header_created_at(header: &[String]) -> Option<i64> {
    header.iter().find_map(|line| {
        line.strip_prefix(CREATED_MARKER)
            .and_then(|value| value.trim().parse::<i64>().ok())
    })
}

fn file_created_at(path: &Path) -> Option<i64> {
    fs::metadata(path)
        .and_then(|meta| meta.created().or_else(|_| meta.modified()))
        .ok()
        .and_then(|time| time.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map(|age| age.as_millis() as i64)
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .ok()
        .map(|age| age.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_write_failure_leaves_target_and_cleans_temp_file() {
        let suffix = TMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "ciacco_playlist_atomic_{}_{}",
            std::process::id(),
            suffix
        ));
        fs::create_dir_all(&root).unwrap();
        let target = root.join("Blocked.m3u8");
        fs::create_dir(&target).unwrap();

        assert!(write_playlist_atomic(&target, b"replacement").is_err());
        assert!(target.is_dir());
        let entries: Vec<_> = fs::read_dir(&root)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(entries.len(), 1);
        assert!(!entries
            .iter()
            .any(|name| name.to_string_lossy().ends_with(".tmp")));
        let _ = fs::remove_dir_all(&root);
    }
}
