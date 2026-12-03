//! `.m3u` / `.m3u8` playlist management in `<Music>/Dopamine/Playlists`.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use walkdir::WalkDir;

use crate::db::schema::safe_path;
use crate::db::{DbError, DbResult};
use crate::models::Playlist;

const PLAYLIST_EXTENSIONS: &[&str] = &["m3u", "m3u8"];
const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "webp"];

/// Resolves the default legacy-compatible playlists directory (`<Music>/Dopamine/Playlists`).
pub fn default_playlists_dir(app_data_dir: &Path) -> PathBuf {
    if let Some(music_dir) = dirs::audio_dir() {
        music_dir.join("Dopamine").join("Playlists")
    } else {
        app_data_dir.join("Playlists")
    }
}

/// Scans `playlists_dir` for `.m3u` / `.m3u8` files (including nested playlist folders).
pub fn list_playlists(playlists_dir: &Path) -> DbResult<Vec<Playlist>> {
    if !playlists_dir.exists() {
        return Ok(Vec::new());
    }

    let mut playlists = Vec::new();
    for entry in WalkDir::new(playlists_dir)
        .follow_links(true)
        .into_iter()
        .filter_map(Result::ok)
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        if !is_playlist_file(path) {
            continue;
        }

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

        let track_paths = read_playlist_entries(path).unwrap_or_default();
        let image_path = find_playlist_image(path);

        playlists.push(Playlist {
            name,
            path: path.to_string_lossy().to_string(),
            folder_name,
            track_count: track_paths.len() as u32,
            image_path,
        });
    }

    playlists.sort_by(|a, b| {
        a.folder_name
            .to_lowercase()
            .cmp(&b.folder_name.to_lowercase())
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    Ok(playlists)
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

    let content = fs::read_to_string(playlist_path)?;
    let parent_dir = playlist_path.parent().unwrap_or_else(|| Path::new("."));
    let mut tracks = Vec::new();

    for raw_line in content.lines() {
        let line = raw_line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        let candidate = Path::new(line);
        let resolved = if candidate.is_absolute() {
            candidate.to_path_buf()
        } else {
            parent_dir.join(candidate)
        };
        tracks.push(resolved.to_string_lossy().to_string());
    }

    Ok(tracks)
}

/// Creates a new `.m3u8` playlist inside `playlists_dir` (or an optional subfolder).
pub fn create_playlist(
    playlists_dir: &Path,
    name: &str,
    folder_name: Option<&str>,
) -> DbResult<Playlist> {
    let sanitized_name = sanitize_file_name(name);
    if sanitized_name.is_empty() {
        return Err(DbError::Message(
            "Playlist name cannot be empty".to_string(),
        ));
    }

    let clean_folder = folder_name
        .map(sanitize_folder_name)
        .filter(|s| !s.is_empty());

    let target_dir = match &clean_folder {
        Some(folder) => playlists_dir.join(folder),
        None => playlists_dir.to_path_buf(),
    };
    fs::create_dir_all(&target_dir)?;

    let file_path = target_dir.join(format!("{sanitized_name}.m3u8"));
    if !file_path.exists() {
        fs::write(&file_path, "#EXTM3U\n")?;
    }

    Ok(Playlist {
        name: sanitized_name,
        path: file_path.to_string_lossy().to_string(),
        folder_name: clean_folder.unwrap_or_default(),
        track_count: read_playlist_entries(&file_path)?.len() as u32,
        image_path: find_playlist_image(&file_path),
    })
}

/// Appends track paths to an existing playlist file and returns the updated track count.
pub fn add_tracks_to_playlist(playlist_path: &Path, track_paths: &[String]) -> DbResult<u32> {
    let mut entries = if playlist_path.exists() {
        read_playlist_entries(playlist_path)?
    } else {
        if let Some(parent) = playlist_path.parent() {
            fs::create_dir_all(parent)?;
        }
        Vec::new()
    };

    for track in track_paths {
        let trimmed = track.trim();
        if !trimmed.is_empty() {
            entries.push(trimmed.to_string());
        }
    }

    write_playlist_entries(playlist_path, &entries)?;
    Ok(entries.len() as u32)
}

/// Removes matching track paths (case-insensitive) from a playlist file and returns the updated count.
pub fn remove_tracks_from_playlist(playlist_path: &Path, track_paths: &[String]) -> DbResult<u32> {
    let existing = read_playlist_entries(playlist_path)?;
    let to_remove: HashSet<String> = track_paths.iter().map(|p| safe_path(p.trim())).collect();

    let remaining: Vec<String> = existing
        .into_iter()
        .filter(|entry| !to_remove.contains(&safe_path(entry)))
        .collect();

    write_playlist_entries(playlist_path, &remaining)?;
    Ok(remaining.len() as u32)
}

/// Deletes a playlist file (and any adjacent playlist image).
pub fn delete_playlist(playlist_path: &Path) -> DbResult<()> {
    if playlist_path.exists() {
        fs::remove_file(playlist_path)?;
    }
    if let Some(img) = find_playlist_image(playlist_path) {
        let _ = fs::remove_file(img);
    }
    Ok(())
}

fn write_playlist_entries(playlist_path: &Path, entries: &[String]) -> DbResult<()> {
    let mut out = String::from("#EXTM3U\n");
    for entry in entries {
        out.push_str(entry);
        out.push('\n');
    }
    let mut tmp_path = playlist_path.as_os_str().to_owned();
    tmp_path.push(".tmp");
    fs::write(&tmp_path, out)?;
    fs::rename(&tmp_path, playlist_path)?;
    Ok(())
}

fn is_playlist_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| {
            let lower = ext.to_lowercase();
            PLAYLIST_EXTENSIONS.contains(&lower.as_str())
        })
        .unwrap_or(false)
}

fn find_playlist_image(playlist_path: &Path) -> Option<String> {
    let parent = playlist_path.parent()?;
    let stem = playlist_path.file_stem()?.to_str()?;
    for ext in IMAGE_EXTENSIONS {
        let candidate = parent.join(format!("{stem}.{ext}"));
        if candidate.exists() {
            return Some(candidate.to_string_lossy().to_string());
        }
    }
    None
}

fn sanitize_file_name(name: &str) -> String {
    name.trim()
        .chars()
        .filter(|c| !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'))
        .collect::<String>()
        .trim()
        .to_string()
}

fn sanitize_folder_name(folder: &str) -> String {
    folder
        .split(['/', '\\'])
        .map(sanitize_file_name)
        .filter(|seg| !seg.is_empty() && seg != "." && seg != "..")
        .collect::<Vec<_>>()
        .join("/")
}
