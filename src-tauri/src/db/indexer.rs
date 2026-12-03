//! Incremental music library indexer powered by `walkdir`, `lofty`, and `image`.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::ExtendedColorType;
use lofty::picture::PictureType;
use lofty::prelude::*;
use walkdir::WalkDir;

use crate::db::schema::{
    compute_album_key, deterministic_artwork_id, format_delimited, is_path_under_folder, safe_path,
};
use crate::db::{Database, DbError, DbResult};

const SUPPORTED_EXTENSIONS: &[&str] = &[
    "flac", "mp3", "ogg", "opus", "wav", "m4a", "mp4", "aac", "wma",
];

const FOLDER_COVER_CANDIDATES: &[&str] = &[
    "cover.jpg",
    "cover.jpeg",
    "cover.png",
    "cover.webp",
    "folder.jpg",
    "folder.jpeg",
    "folder.png",
    "folder.webp",
    "front.jpg",
    "front.jpeg",
    "front.png",
    "front.webp",
];

const COVER_MAX_DIMENSION: u32 = 360;
const COVER_JPEG_QUALITY: u8 = 80;

#[derive(Debug, Clone)]
pub(crate) struct IndexedTrackData {
    pub folder_id: i64,
    pub path: String,
    pub safe_path: String,
    pub file_name: String,
    pub mime_type: String,
    pub file_size: i64,
    pub bit_rate: i64,
    pub sample_rate: i64,
    pub track_title: String,
    pub artists_delimited: String,
    pub artists_key: String,
    pub genres_delimited: String,
    pub album_title: String,
    pub album_artists_delimited: String,
    pub album_key: String,
    pub track_number: i64,
    pub track_count: i64,
    pub disc_number: i64,
    pub disc_count: i64,
    pub duration_ms: i64,
    pub year: i64,
    pub has_lyrics: bool,
    pub date_file_created: i64,
    pub date_file_modified: i64,
    pub replay_gain_track_gain: Option<f64>,
    pub replay_gain_track_peak: Option<f64>,
    pub replay_gain_album_gain: Option<f64>,
    pub replay_gain_album_peak: Option<f64>,
}

/// Scans configured music folders with `walkdir` and extracts tags/artwork via `lofty`.
pub struct Indexer;

impl Indexer {
    pub fn new() -> Self {
        Self
    }

    /// Incrementally scans all `ShowInCollection = 1` folders, indexing new/modified tracks,
    /// extracting & caching album artwork, and pruning tracks whose files no longer exist.
    /// Returns the number of newly added or updated tracks.
    pub async fn index_all(&self, db: &Database) -> DbResult<usize> {
        let db_clone = db.clone();
        tokio::task::spawn_blocking(move || index_all_sync(&db_clone))
            .await
            .map_err(|e| DbError::Message(format!("Indexer task failed: {e}")))?
    }

    /// Synchronous entrypoint for tests and blocking callers.
    pub fn index_all_sync(&self, db: &Database) -> DbResult<usize> {
        index_all_sync(db)
    }
}

impl Default for Indexer {
    fn default() -> Self {
        Self::new()
    }
}

fn index_all_sync(db: &Database) -> DbResult<usize> {
    let folders = db.get_folders()?;
    let active_folders: Vec<_> = folders
        .into_iter()
        .filter(|f| f.show_in_collection)
        .collect();

    let existing = db.load_existing_track_index()?;
    let mut existing_artwork = db.load_existing_album_artwork_keys()?;
    let cover_art_dir = db.cover_art_dir();

    let mut seen_safe_paths: HashSet<String> = HashSet::new();
    let mut indexed_count: usize = 0;

    for folder in &active_folders {
        let folder_path = Path::new(&folder.path);
        if !folder_path.exists() {
            log::warn!("[Indexer] Folder does not exist, skipping: {}", folder.path);
            continue;
        }

        for entry in WalkDir::new(folder_path)
            .follow_links(true)
            .into_iter()
            .filter_map(Result::ok)
        {
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            if !is_supported_audio_file(path) {
                continue;
            }

            let path_str = path.to_string_lossy().to_string();
            let sp = safe_path(&path_str);
            seen_safe_paths.insert(sp.clone());

            let metadata = match fs::metadata(path) {
                Ok(m) => m,
                Err(err) => {
                    log::warn!("[Indexer] Failed to stat {}: {err}", path.display());
                    continue;
                }
            };

            let file_size = metadata.len() as i64;
            let date_modified = system_time_to_millis(metadata.modified().ok());
            let date_created = system_time_to_millis(metadata.created().ok());

            if let Some(existing_entry) = existing.get(&sp) {
                if existing_entry.date_file_modified == date_modified
                    && existing_entry.file_size == file_size
                {
                    if let Err(err) =
                        db.ensure_folder_track_link(folder.id, existing_entry.track_id)
                    {
                        log::warn!(
                            "[Indexer] Failed to link folder {} to track {}: {err}",
                            folder.id,
                            existing_entry.track_id
                        );
                    }
                    // Unchanged file: ensure artwork exists if missing, otherwise skip.
                    if !existing_entry.album_key.is_empty()
                        && !existing_artwork.contains(&existing_entry.album_key)
                    {
                        if let Some(artwork_id) = extract_and_save_cover_art(
                            path,
                            &existing_entry.album_key,
                            &cover_art_dir,
                            None,
                        ) {
                            let _ = db.upsert_album_artwork(&existing_entry.album_key, &artwork_id);
                            existing_artwork.insert(existing_entry.album_key.clone());
                        }
                    }
                    continue;
                }
            }

            let (track_data, embedded_art) =
                extract_track_metadata(path, folder.id, file_size, date_created, date_modified);

            let album_key = track_data.album_key.clone();
            if let Err(err) = db.upsert_indexed_track(&track_data) {
                log::warn!("[Indexer] Failed to upsert {}: {err}", path.display());
                continue;
            }
            indexed_count += 1;

            if !album_key.is_empty() && !existing_artwork.contains(&album_key) {
                if let Some(artwork_id) = extract_and_save_cover_art(
                    path,
                    &album_key,
                    &cover_art_dir,
                    embedded_art.as_deref(),
                ) {
                    if let Err(err) = db.upsert_album_artwork(&album_key, &artwork_id) {
                        log::warn!("[Indexer] Failed to upsert artwork for {album_key}: {err}");
                    } else {
                        existing_artwork.insert(album_key);
                    }
                }
            }
        }
    }

    // Remove missing files that belong to scanned folders (or no longer exist on disk).
    let active_folder_prefixes: Vec<String> = active_folders
        .iter()
        .map(|f| safe_path(&f.path))
        .collect();

    let mut to_remove: Vec<(i64, String, String)> = Vec::new();
    for (sp, entry) in &existing {
        if seen_safe_paths.contains(sp) {
            continue;
        }
        let in_active_folder = active_folder_prefixes
            .iter()
            .any(|prefix| is_path_under_folder(sp, prefix));
        if in_active_folder || !Path::new(&entry.path).exists() {
            to_remove.push((entry.track_id, entry.path.clone(), sp.clone()));
        }
    }

    if !to_remove.is_empty() {
        db.remove_missing_tracks(&to_remove)?;
    }

    log::info!(
        "[Indexer] Completed scan: {} indexed/updated, {} removed",
        indexed_count,
        to_remove.len()
    );
    Ok(indexed_count)
}

pub fn is_supported_audio_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| {
            let lower = ext.to_lowercase();
            SUPPORTED_EXTENSIONS.contains(&lower.as_str())
        })
        .unwrap_or(false)
}

fn mime_type_for_path(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase())
        .as_deref()
    {
        Some("flac") => "audio/flac",
        Some("mp3") => "audio/mpeg",
        Some("ogg") => "audio/ogg",
        Some("opus") => "audio/opus",
        Some("wav") => "audio/wav",
        Some("m4a") | Some("mp4") => "audio/mp4",
        Some("aac") => "audio/aac",
        Some("wma") => "audio/x-ms-wma",
        _ => "application/octet-stream",
    }
}

fn extract_track_metadata(
    path: &Path,
    folder_id: i64,
    file_size: i64,
    date_file_created: i64,
    date_file_modified: i64,
) -> (IndexedTrackData, Option<Vec<u8>>) {
    let path_str = path.to_string_lossy().to_string();
    let sp = safe_path(&path_str);
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_string();
    let fallback_title = path
        .file_stem()
        .and_then(|n| n.to_str())
        .unwrap_or(&file_name)
        .to_string();
    let mime_type = mime_type_for_path(path).to_string();

    let mut track_title = fallback_title;
    let mut artists: Vec<String> = Vec::new();
    let mut album_title = String::new();
    let mut album_artists: Vec<String> = Vec::new();
    let mut genres: Vec<String> = Vec::new();
    let mut track_number: i64 = 0;
    let mut track_count: i64 = 0;
    let mut disc_number: i64 = 0;
    let mut disc_count: i64 = 0;
    let mut duration_ms: i64 = 0;
    let mut year: i64 = 0;
    let mut bit_rate: i64 = 0;
    let mut sample_rate: i64 = 0;
    let mut has_lyrics = has_adjacent_lrc(path);
    let mut embedded_art: Option<Vec<u8>> = None;
    let mut rg_track_gain: Option<f64> = None;
    let mut rg_track_peak: Option<f64> = None;
    let mut rg_album_gain: Option<f64> = None;
    let mut rg_album_peak: Option<f64> = None;

    match lofty::read_from_path(path) {
        Ok(tagged_file) => {
            let props = tagged_file.properties();
            duration_ms = props.duration().as_millis() as i64;
            bit_rate = props.audio_bitrate().unwrap_or(0) as i64;
            sample_rate = props.sample_rate().unwrap_or(0) as i64;

            if let Some(tag) = tagged_file
                .primary_tag()
                .or_else(|| tagged_file.first_tag())
            {
                if let Some(t) = tag.title() {
                    let trimmed = t.trim();
                    if !trimmed.is_empty() {
                        track_title = trimmed.to_string();
                    }
                }
                if let Some(a) = tag.album() {
                    album_title = a.trim().to_string();
                }

                artists = collect_tag_values(tag.get_strings(&ItemKey::TrackArtist));
                album_artists = collect_tag_values(tag.get_strings(&ItemKey::AlbumArtist));
                genres = collect_tag_values(tag.get_strings(&ItemKey::Genre));

                track_number = tag.track().unwrap_or(0) as i64;
                track_count = tag.track_total().unwrap_or(0) as i64;
                disc_number = tag.disk().unwrap_or(0) as i64;
                disc_count = tag.disk_total().unwrap_or(0) as i64;
                year = tag.year().unwrap_or(0) as i64;

                if !has_lyrics {
                    has_lyrics = tag
                        .get_string(&ItemKey::Lyrics)
                        .map(|s| !s.trim().is_empty())
                        .unwrap_or(false);
                }

                rg_track_gain = parse_replay_gain(tag.get_string(&ItemKey::ReplayGainTrackGain));
                rg_track_peak = parse_replay_gain(tag.get_string(&ItemKey::ReplayGainTrackPeak));
                rg_album_gain = parse_replay_gain(tag.get_string(&ItemKey::ReplayGainAlbumGain));
                rg_album_peak = parse_replay_gain(tag.get_string(&ItemKey::ReplayGainAlbumPeak));

                let pictures = tag.pictures();
                if let Some(pic) = pictures
                    .iter()
                    .find(|p| p.pic_type() == PictureType::CoverFront)
                    .or_else(|| pictures.first())
                {
                    if !pic.data().is_empty() {
                        embedded_art = Some(pic.data().to_vec());
                    }
                }
            }
        }
        Err(err) => {
            log::debug!(
                "[Indexer] lofty could not parse tags for {} (using filename fallback): {err}",
                path.display()
            );
        }
    }

    let album_key = compute_album_key(&album_title, &album_artists, &artists);
    let artists_delimited = format_delimited(&artists);
    let artists_key = artists_delimited.to_lowercase();
    let album_artists_delimited = format_delimited(&album_artists);
    let genres_delimited = format_delimited(&genres);

    (
        IndexedTrackData {
            folder_id,
            path: path_str,
            safe_path: sp,
            file_name,
            mime_type,
            file_size,
            bit_rate,
            sample_rate,
            track_title,
            artists_delimited,
            artists_key,
            genres_delimited,
            album_title,
            album_artists_delimited,
            album_key,
            track_number,
            track_count,
            disc_number,
            disc_count,
            duration_ms,
            year,
            has_lyrics,
            date_file_created,
            date_file_modified,
            replay_gain_track_gain: rg_track_gain,
            replay_gain_track_peak: rg_track_peak,
            replay_gain_album_gain: rg_album_gain,
            replay_gain_album_peak: rg_album_peak,
        },
        embedded_art,
    )
}

fn collect_tag_values<'a>(iter: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for raw in iter {
        for part in raw.split(';') {
            let trimmed = part.trim();
            if trimmed.is_empty() {
                continue;
            }
            if seen.insert(trimmed.to_lowercase()) {
                out.push(trimmed.to_string());
            }
        }
    }
    out
}

fn parse_replay_gain(raw: Option<&str>) -> Option<f64> {
    let s = raw?.trim();
    let cleaned = s
        .trim_end_matches("dB")
        .trim_end_matches("db")
        .trim_end_matches("DB")
        .trim();
    cleaned.parse::<f64>().ok()
}

fn has_adjacent_lrc(audio_path: &Path) -> bool {
    let lrc_path = audio_path.with_extension("lrc");
    lrc_path.exists()
}

/// Extracts embedded cover art (or folder cover art `cover.jpg`/`folder.jpg`/`front.jpg`),
/// resizes to max 360px JPEG (quality 80), writes `<cover_art_dir>/<ArtworkID>.jpg`,
/// and returns `<ArtworkID>`.
pub(crate) fn extract_and_save_cover_art(
    audio_path: &Path,
    album_key: &str,
    cover_art_dir: &Path,
    embedded_bytes: Option<&[u8]>,
) -> Option<String> {
    let raw_bytes: Vec<u8> = if let Some(bytes) = embedded_bytes {
        bytes.to_vec()
    } else if let Some(bytes) = read_embedded_art_from_file(audio_path) {
        bytes
    } else if let Some(folder_cover) = find_folder_cover(audio_path) {
        fs::read(folder_cover).ok()?
    } else {
        return None;
    };

    let decoded = image::load_from_memory(&raw_bytes).ok()?;
    let resized = if decoded.width() > COVER_MAX_DIMENSION || decoded.height() > COVER_MAX_DIMENSION
    {
        decoded.resize(
            COVER_MAX_DIMENSION,
            COVER_MAX_DIMENSION,
            FilterType::Lanczos3,
        )
    } else {
        decoded
    };
    let rgb = resized.to_rgb8();

    let mut jpeg_buf = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut jpeg_buf, COVER_JPEG_QUALITY);
    encoder
        .encode(&rgb, rgb.width(), rgb.height(), ExtendedColorType::Rgb8)
        .ok()?;

    fs::create_dir_all(cover_art_dir).ok()?;
    let artwork_id = deterministic_artwork_id("album", album_key);
    let out_path = cover_art_dir.join(format!("{artwork_id}.jpg"));
    fs::write(&out_path, &jpeg_buf).ok()?;

    Some(artwork_id)
}

fn read_embedded_art_from_file(audio_path: &Path) -> Option<Vec<u8>> {
    let tagged = lofty::read_from_path(audio_path).ok()?;
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag())?;
    let pic = tag
        .pictures()
        .iter()
        .find(|p| p.pic_type() == PictureType::CoverFront)
        .or_else(|| tag.pictures().first())?;
    if pic.data().is_empty() {
        None
    } else {
        Some(pic.data().to_vec())
    }
}

fn find_folder_cover(audio_path: &Path) -> Option<PathBuf> {
    let parent = audio_path.parent()?;
    let entries = fs::read_dir(parent).ok()?;
    let mut lower_map: HashMap<String, PathBuf> = HashMap::new();
    for entry in entries.filter_map(Result::ok) {
        let p = entry.path();
        if p.is_file() {
            if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                lower_map.insert(name.to_lowercase(), p);
            }
        }
    }
    for candidate in FOLDER_COVER_CANDIDATES {
        if let Some(found) = lower_map.get(*candidate) {
            return Some(found.clone());
        }
    }
    None
}

fn system_time_to_millis(time: Option<SystemTime>) -> i64 {
    time.and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}
