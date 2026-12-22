//! Manifest builder and fast partial SHA-256 hashing for LAN Sync.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use walkdir::WalkDir;

use crate::db::indexer::is_supported_audio_file;
use crate::db::schema::safe_path;
use crate::db::Database;
use crate::integrations::lyrics::MAX_LRC_BYTES;
use crate::models::{SyncProfile, SyncTrackStats};
use crate::sync::is_safe_rel_path;
use crate::sync::transcode::{cached_opus_path, profile_kbps, transcode_cache_key};

pub const PARTIAL_HASH_CHUNK_BYTES: usize = 64 * 1024;
pub const MANIFEST_VERSION: u32 = crate::sync::SYNC_PROTOCOL_VERSION;

/// Deliberate allowlist: output devices, volume, account and pairing data stay local.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SharedSettings {
    pub theme: String,
    pub accent_color: String,
    pub controls_layout: Vec<String>,
    pub gapless_playback: bool,
    pub crossfade_seconds: u32,
}

impl SharedSettings {
    pub fn patch(self) -> crate::SettingsPatch {
        crate::SettingsPatch {
            theme: matches!(self.theme.as_str(), "dark" | "light" | "system").then_some(self.theme),
            accent_color: (self.accent_color.len() == 7
                && self.accent_color.starts_with('#')
                && self.accent_color[1..]
                    .bytes()
                    .all(|c| c.is_ascii_hexdigit()))
            .then_some(self.accent_color),
            controls_layout: Some(self.controls_layout),
            gapless_playback: Some(self.gapless_playback),
            crossfade_ms: Some(self.crossfade_seconds.saturating_mul(1000)),
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SyncManifest {
    pub version: u32,
    pub profile: SyncProfile,
    pub generated_at: i64,
    pub tracks: Vec<SyncTrackEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lyrics: Vec<SyncLyricsEntry>,
    pub playlists: Vec<SyncPlaylistEntry>,
    pub stats: HashMap<String, SyncTrackStats>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<SharedSettings>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SyncTrackEntry {
    pub rel_path: String,
    pub serve_rel_path: String,
    pub size: u64,
    pub mtime: i64,
    pub sha256_partial: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub served_size: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub served_sha256_partial: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SyncLyricsEntry {
    pub track_serve_rel_path: String,
    pub serve_rel_path: String,
    pub size: u64,
    pub mtime: i64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SyncPlaylistEntry {
    pub name: String,
    pub file_name: String,
    pub content: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManifestServeKind {
    Audio,
    Lyrics,
}

#[derive(Debug, Clone)]
pub struct ManifestServeItem {
    pub source_path: PathBuf,
    pub rel_path: String,
    pub serve_rel_path: String,
    /// Full SHA-256 for lyrics sidecars (<= 2 MiB); partial hash for audio.
    pub sha256_partial: String,
    pub mime_type: String,
    pub kind: ManifestServeKind,
}

/// Computes a fast partial SHA-256 over the first 64 KiB, last 64 KiB, and `u64` file size.
/// Files `<= 128 KiB` are hashed in full without double-reading overlapping bytes.
pub fn compute_partial_sha256(path: &Path) -> Result<String, String> {
    let mut file = File::open(path)
        .map_err(|e| format!("Failed to open {} for hashing: {e}", path.display()))?;
    let file_len = file
        .metadata()
        .map_err(|e| format!("Failed to stat {} for hashing: {e}", path.display()))?
        .len();

    let mut hasher = Sha256::new();
    let chunk = PARTIAL_HASH_CHUNK_BYTES as u64;

    if file_len > 0 {
        let head_len = file_len.min(chunk) as usize;
        let mut head_buf = vec![0u8; head_len];
        file.read_exact(&mut head_buf)
            .map_err(|e| format!("Failed reading head of {}: {e}", path.display()))?;
        hasher.update(&head_buf);

        if file_len > chunk {
            let tail_len = (file_len - chunk).min(chunk) as usize;
            let tail_offset = file_len - tail_len as u64;
            file.seek(SeekFrom::Start(tail_offset))
                .map_err(|e| format!("Failed seeking tail of {}: {e}", path.display()))?;
            let mut tail_buf = vec![0u8; tail_len];
            file.read_exact(&mut tail_buf)
                .map_err(|e| format!("Failed reading tail of {}: {e}", path.display()))?;
            hasher.update(&tail_buf);
        }
    }

    hasher.update(file_len.to_le_bytes());
    let digest = hasher.finalize();
    Ok(format_hex_lower(&digest))
}

/// Full SHA-256 of a small file (lyrics sidecars, <= 2 MiB).
pub fn compute_full_sha256(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path)
        .map_err(|e| format!("Failed reading {} for hashing: {e}", path.display()))?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    Ok(format_hex_lower(&hasher.finalize()))
}

fn format_hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// Builds a `SyncManifest` and its server allowlist map from the configured DB library folders,
/// custom `.m3u8` playlists, and track stats snapshot.
pub fn build_sync_manifest(
    db: &Database,
    profile: SyncProfile,
    transcode_cache_dir: Option<&Path>,
) -> Result<(SyncManifest, HashMap<String, ManifestServeItem>), String> {
    let folders = db.get_folders().map_err(|e| e.to_string())?;
    let active_folders: Vec<_> = folders
        .into_iter()
        .filter(|f| f.show_in_collection)
        .collect();

    let folder_prefixes = compute_folder_prefixes(&active_folders);

    let mut tracks = Vec::new();
    let mut lyrics = Vec::new();
    let mut used_lyric_paths: HashSet<String> = HashSet::new();
    let mut serve_map: HashMap<String, ManifestServeItem> = HashMap::new();
    let mut seen_safe_paths: HashSet<String> = HashSet::new();
    let mut seen_rel_paths: HashSet<String> = HashSet::new();
    let mut used_serve_paths: HashSet<String> = HashSet::new();
    let mut safe_to_rel: HashMap<String, String> = HashMap::new();
    let mut safe_to_serve_rel: HashMap<String, String> = HashMap::new();

    for (folder, prefix) in active_folders.iter().zip(folder_prefixes.iter()) {
        let folder_path = Path::new(&folder.path);
        if !folder_path.is_dir() {
            return Err(format!(
                "Library folder '{}' is unavailable; refusing to build a partial sync manifest",
                folder.path
            ));
        }

        for entry in WalkDir::new(folder_path).follow_links(false).into_iter() {
            let entry = entry.map_err(|e| {
                format!(
                    "Failed scanning library folder '{}' for sync: {e}",
                    folder.path
                )
            })?;
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            if !is_supported_audio_file(path) {
                continue;
            }
            let Some(path_str) = path.to_str() else {
                continue;
            };
            let sp = safe_path(path_str);
            if sp.is_empty() || !seen_safe_paths.insert(sp.clone()) {
                continue;
            }

            let Ok(stripped) = path.strip_prefix(folder_path) else {
                continue;
            };
            let Some(rel_path) = normalize_rel_path(prefix, stripped) else {
                continue;
            };
            if !seen_rel_paths.insert(rel_path.clone()) {
                continue;
            }

            // Absence from a published manifest authorizes deletion on the mirror.
            let metadata = fs::metadata(path)
                .map_err(|e| format!("Failed inspecting sync track {}: {e}", path.display()))?;
            let size = metadata.len();
            let mtime = metadata
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);
            let sha256_partial = compute_partial_sha256(path)?;

            let serve_rel_path = match profile {
                SyncProfile::Original => {
                    used_serve_paths.insert(rel_path.clone());
                    rel_path.clone()
                }
                SyncProfile::Compact192 | SyncProfile::Compact256 => {
                    make_unique_opus_rel_path(&rel_path, &mut used_serve_paths)
                }
            };

            let (served_size, served_sha256_partial) =
                match (profile_kbps(profile), transcode_cache_dir) {
                    (Some(kbps), Some(cache_dir)) => {
                        let cached = cached_opus_path(
                            cache_dir,
                            &transcode_cache_key(path, &sha256_partial),
                            kbps,
                        );
                        if let Ok(meta) = fs::metadata(&cached) {
                            if meta.is_file() && meta.len() > 0 {
                                (Some(meta.len()), compute_partial_sha256(&cached).ok())
                            } else {
                                (None, None)
                            }
                        } else {
                            (None, None)
                        }
                    }
                    _ => (None, None),
                };

            let mime_type = mime_for_serve_path(&serve_rel_path, profile);

            safe_to_rel.insert(sp.clone(), rel_path.clone());
            safe_to_serve_rel.insert(sp, serve_rel_path.clone());

            serve_map.insert(
                serve_rel_path.clone(),
                ManifestServeItem {
                    source_path: path.to_path_buf(),
                    rel_path: rel_path.clone(),
                    serve_rel_path: serve_rel_path.clone(),
                    sha256_partial: sha256_partial.clone(),
                    mime_type,
                    kind: ManifestServeKind::Audio,
                },
            );

            if let Some((lyric_entry, lyric_item)) =
                lyrics_entry_for_track(path, &serve_rel_path, &mut used_lyric_paths)?
            {
                serve_map.insert(lyric_item.serve_rel_path.clone(), lyric_item);
                lyrics.push(lyric_entry);
            }

            tracks.push(SyncTrackEntry {
                rel_path,
                serve_rel_path,
                size,
                mtime,
                sha256_partial,
                served_size,
                served_sha256_partial,
            });
        }
    }

    tracks.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    lyrics.sort_by(|a, b| a.serve_rel_path.cmp(&b.serve_rel_path));

    let playlists = collect_normalized_playlists(&db.custom_playlists_dir(), &safe_to_serve_rel)?;

    let raw_stats = db.get_sync_track_stats().map_err(|e| e.to_string())?;
    let mut stats = HashMap::new();
    for (sp, stat) in raw_stats {
        if let Some(rel_path) = safe_to_rel.get(&sp) {
            stats.insert(rel_path.clone(), stat);
        }
    }

    let generated_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);

    Ok((
        SyncManifest {
            version: MANIFEST_VERSION,
            profile,
            generated_at,
            tracks,
            lyrics,
            playlists,
            stats,
            settings: db.load_settings().ok().map(|cfg| SharedSettings {
                theme: cfg.theme,
                accent_color: cfg.accent_color,
                controls_layout: cfg.controls_layout,
                gapless_playback: cfg.gapless_playback,
                crossfade_seconds: cfg.crossfade_seconds,
            }),
        },
        serve_map,
    ))
}

/// Sidecar lyrics for a track, as long as it is a small regular file (never a symlink).
fn lyrics_entry_for_track(
    audio_path: &Path,
    track_serve_rel_path: &str,
    used: &mut HashSet<String>,
) -> Result<Option<(SyncLyricsEntry, ManifestServeItem)>, String> {
    let lrc_path = audio_path.with_extension("lrc");
    let meta = match fs::symlink_metadata(&lrc_path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => {
            return Err(format!(
                "Failed inspecting lyrics {}: {e}",
                lrc_path.display()
            ))
        }
    };
    if !meta.file_type().is_file() {
        return Ok(None);
    }
    let size = meta.len();
    if size == 0 || size > MAX_LRC_BYTES {
        return Ok(None);
    }
    let Some(serve_rel_path) = lyric_serve_rel_path(track_serve_rel_path) else {
        return Ok(None);
    };
    if !used.insert(serve_rel_path.clone()) {
        return Ok(None);
    }
    let sha256 = compute_full_sha256(&lrc_path)?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    Ok(Some((
        SyncLyricsEntry {
            track_serve_rel_path: track_serve_rel_path.to_string(),
            serve_rel_path: serve_rel_path.clone(),
            size,
            mtime,
            sha256: sha256.clone(),
        },
        ManifestServeItem {
            source_path: lrc_path,
            rel_path: track_serve_rel_path.to_string(),
            serve_rel_path,
            sha256_partial: sha256,
            mime_type: "text/plain; charset=utf-8".to_string(),
            kind: ManifestServeKind::Lyrics,
        },
    )))
}

/// `<dir>/<stem>.<audio ext>` -> `<dir>/<stem>.lrc` on the wire (`/` separators).
fn lyric_serve_rel_path(track_serve_rel_path: &str) -> Option<String> {
    let slash = track_serve_rel_path.rfind('/').map_or(0, |i| i + 1);
    let dot = track_serve_rel_path[slash..].rfind('.').map(|i| slash + i);
    let stem = match dot {
        Some(dot) => &track_serve_rel_path[..dot],
        None => track_serve_rel_path,
    };
    let candidate = format!("{stem}.lrc");
    is_safe_rel_path(&candidate).then_some(candidate)
}

fn compute_folder_prefixes(folders: &[crate::models::Folder]) -> Vec<String> {
    if folders.len() <= 1 {
        return vec![String::new(); folders.len()];
    }
    let mut used = HashSet::new();
    folders
        .iter()
        .enumerate()
        .map(|(idx, f)| {
            let base = Path::new(&f.path)
                .file_name()
                .and_then(|n| n.to_str())
                .map(sanitize_segment)
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| format!("folder-{}", idx + 1));
            let mut candidate = base.clone();
            let mut n = 2;
            while !used.insert(candidate.to_lowercase()) {
                candidate = format!("{base}-{n}");
                n += 1;
            }
            candidate
        })
        .collect()
}

fn sanitize_segment(input: &str) -> String {
    input
        .trim()
        .chars()
        .map(|ch| match ch {
            '/' | '\\' | ':' | '\0' => '_',
            _ => ch,
        })
        .collect()
}

fn normalize_rel_path(prefix: &str, stripped: &Path) -> Option<String> {
    let mut parts = Vec::new();
    if !prefix.is_empty() {
        parts.push(prefix.to_string());
    }
    for comp in stripped.components() {
        match comp {
            std::path::Component::Normal(s) => {
                let text = s.to_str()?.trim();
                if text.is_empty() || text == "." || text == ".." {
                    return None;
                }
                parts.push(text.to_string());
            }
            _ => return None,
        }
    }
    let joined = parts.join("/");
    is_safe_rel_path(&joined).then_some(joined)
}

fn make_unique_opus_rel_path(rel_path: &str, used: &mut HashSet<String>) -> String {
    let ext_dot = rel_path.rfind('.');
    let slash = rel_path.rfind('/');
    let (stem, orig_ext) = match (ext_dot, slash) {
        (Some(dot), Some(sl)) if dot > sl => (&rel_path[..dot], &rel_path[dot + 1..]),
        (Some(dot), None) => (&rel_path[..dot], &rel_path[dot + 1..]),
        _ => (rel_path, ""),
    };

    let primary = format!("{stem}.opus");
    if used.insert(primary.clone()) {
        return primary;
    }
    if !orig_ext.is_empty() {
        let with_ext = format!("{stem} [{orig_ext}].opus");
        if used.insert(with_ext.clone()) {
            return with_ext;
        }
    }
    let mut n = 2usize;
    loop {
        let candidate = format!("{stem} ({n}).opus");
        if used.insert(candidate.clone()) {
            return candidate;
        }
        n += 1;
    }
}

fn mime_for_serve_path(serve_rel_path: &str, profile: SyncProfile) -> String {
    if profile != SyncProfile::Original {
        return "audio/opus".to_string();
    }
    let ext = Path::new(serve_rel_path)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase());
    match ext.as_deref() {
        Some("flac") => "audio/flac",
        Some("mp3") => "audio/mpeg",
        Some("ogg") => "audio/ogg",
        Some("opus") => "audio/opus",
        Some("wav") => "audio/wav",
        Some("m4a") | Some("mp4") => "audio/mp4",
        Some("aac") => "audio/aac",
        Some("wma") => "audio/x-ms-wma",
        Some("webm") => "audio/webm",
        _ => "application/octet-stream",
    }
    .to_string()
}

fn collect_normalized_playlists(
    custom_dir: &Path,
    safe_to_serve_rel: &HashMap<String, String>,
) -> Result<Vec<SyncPlaylistEntry>, String> {
    let entries = match fs::read_dir(custom_dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => {
            return Err(format!(
                "Failed reading custom playlists dir {}: {e}",
                custom_dir.display()
            ))
        }
    };
    let mut out = Vec::new();

    for entry in entries {
        let path = entry
            .map_err(|e| format!("Failed listing playlists: {e}"))?
            .path();
        let is_m3u = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("m3u8") || e.eq_ignore_ascii_case("m3u"));
        if !is_m3u {
            continue;
        }
        if !fs::metadata(&path)
            .map_err(|e| format!("Failed inspecting playlist {}: {e}", path.display()))?
            .is_file()
        {
            continue;
        }
        let bytes = fs::read(&path)
            .map_err(|e| format!("Failed reading playlist {}: {e}", path.display()))?;
        let raw = crate::db::playlists::decode_playlist_content(&bytes);
        let normalized = normalize_playlist_content(&raw, custom_dir, safe_to_serve_rel);
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Playlist")
            .to_string();
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .map(|s| {
                if s.to_ascii_lowercase().ends_with(".m3u8") {
                    s.to_string()
                } else {
                    format!("{name}.m3u8")
                }
            })
            .unwrap_or_else(|| format!("{name}.m3u8"));

        out.push(SyncPlaylistEntry {
            name,
            file_name,
            content: normalized,
        });
    }

    out.sort_by(|a, b| a.file_name.cmp(&b.file_name));
    Ok(out)
}

/// Normalizes `.m3u8` track entries to relative `serve_rel_path`s while preserving
/// `#EXTM3U`, header/body comments, and per-track `#EXTINF` lines.
pub fn normalize_playlist_content(
    raw_content: &str,
    playlist_parent_dir: &Path,
    safe_to_serve_rel: &HashMap<String, String>,
) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut has_extm3u = false;
    let mut pending_extinf: Vec<String> = Vec::new();

    for raw_line in raw_content.lines() {
        let line = raw_line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() {
            continue;
        }
        if let Some(comment) = line.strip_prefix('#') {
            if line.eq_ignore_ascii_case("#EXTM3U") {
                if !has_extm3u {
                    has_extm3u = true;
                    lines.push("#EXTM3U".to_string());
                }
            } else if comment.to_ascii_uppercase().starts_with("EXTINF") {
                pending_extinf.push(line.to_string());
            } else {
                lines.push(line.to_string());
            }
            continue;
        }

        let candidate = Path::new(line);
        let resolved = if candidate.is_absolute() {
            candidate.to_path_buf()
        } else {
            playlist_parent_dir.join(candidate)
        };
        let sp = safe_path(&resolved.to_string_lossy());
        if let Some(rel) = safe_to_serve_rel.get(&sp) {
            if !has_extm3u {
                has_extm3u = true;
                lines.insert(0, "#EXTM3U".to_string());
            }
            lines.append(&mut pending_extinf);
            lines.push(rel.clone());
        } else {
            pending_extinf.clear();
        }
    }

    if !has_extm3u {
        lines.insert(0, "#EXTM3U".to_string());
    }

    let mut out = lines.join("\n");
    out.push('\n');
    out
}
