//! Incremental music library indexer powered by `walkdir`, `lofty`, and `image`.
//!
//! Optimized for both Android and Desktop:
//! - Parallel tag scanning via `std::thread::scope` (capped at `min(cpus, 6)`).
//! - Skips cover art decoding during tag scan (`ParseOptions::read_cover_art(false)`) and
//!   extracts/resizes artwork once per unique unseen `album_key` using fast `FilterType::Triangle`.
//! - Commits all track upserts, `FolderTrack` links, and `AlbumArtwork` rows in a single
//!   batched SQLite transaction.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::ExtendedColorType;
use lofty::config::ParseOptions;
use lofty::picture::PictureType;
use lofty::prelude::*;
use lofty::probe::Probe;
use walkdir::WalkDir;

use crate::db::schema::{
    compute_album_key, deterministic_artwork_id, format_delimited, is_path_under_folder, safe_path,
    PER_TRACK_ART_PREFIX,
};
use crate::db::{Database, DbError, DbResult};
use crate::jobs::CancelToken;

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
/// Sources above this are rejected before decoding: `image` otherwise accepts up to a
/// 512 MiB allocation per artwork worker.
const MAX_COVER_SOURCE_DIMENSION: u32 = 4096;
const COVER_JPEG_QUALITY: u8 = 80;
const MAX_SCAN_THREADS: usize = 6;

#[derive(Debug, Clone)]
pub(crate) struct IndexedTrackData {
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
    pub audio_hash: Option<String>,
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

struct ScanJob {
    path: PathBuf,
    file_size: i64,
    date_created: i64,
    date_modified: i64,
}

/// Scans configured music folders with `walkdir` and extracts tags/artwork via `lofty`.
#[derive(Default)]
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

    /// A full scan rereads tags, sidecars and hashes even when a file's
    /// timestamp and byte count match. Progress is reported outside SQLite
    /// transactions; callbacks must not synchronously re-enter this scan.
    pub fn scan_library_sync(
        &self,
        db: &Database,
        full: bool,
        token: &CancelToken,
        progress: impl Fn(f32, &str),
    ) -> DbResult<usize> {
        scan_library(db, full, Some(token), &progress)
    }
}

fn index_all_sync(db: &Database) -> DbResult<usize> {
    scan_library(db, false, None, &|_, _| {})
}

/// One worker pool for metadata and cover extraction. Errors cannot silently
/// drop a worker's results and publish an incomplete catalog.
fn map_scan_jobs<T: Sync, R: Send>(
    jobs: &[T],
    workers: usize,
    token: Option<&CancelToken>,
    extract: impl Fn(&T) -> Option<R> + Sync,
) -> DbResult<Vec<R>> {
    let next = AtomicUsize::new(0);
    let run = || -> DbResult<Vec<R>> {
        let mut out = Vec::new();
        while let Some(job) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
            check_scan(token)?;
            if let Some(item) = extract(job) {
                out.push(item);
            }
        }
        Ok(out)
    };
    if jobs.is_empty() {
        return Ok(Vec::new());
    }
    let count = workers.max(1).min(jobs.len());
    std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(count);
        let mut error = None;
        for _ in 0..count {
            match std::thread::Builder::new().spawn_scoped(scope, &run) {
                Ok(handle) => handles.push(handle),
                Err(err) => {
                    error = Some(DbError::Io(err));
                    break;
                }
            }
        }
        let mut results = Vec::with_capacity(jobs.len());
        for handle in handles {
            match handle.join() {
                Ok(Ok(rows)) => results.extend(rows),
                Ok(Err(err)) => error = Some(err),
                Err(_) => error = Some(DbError::Message("Indexer worker failed".into())),
            }
        }
        match error {
            Some(err) => Err(err),
            None => Ok(results),
        }
    })
}

fn check_scan(token: Option<&CancelToken>) -> DbResult<()> {
    if token.is_some_and(CancelToken::is_cancelled) {
        return Err(DbError::Message("Escaneo cancelado".into()));
    }
    Ok(())
}

fn scan_library(
    db: &Database,
    full: bool,
    token: Option<&CancelToken>,
    progress: &dyn Fn(f32, &str),
) -> DbResult<usize> {
    check_scan(token)?;
    // Clones used by desktop, plugins, sync and the local API share this lock.
    // Keep the SQLite connection free while walking and extracting metadata.
    let _scan = db.scan_lock.lock().unwrap_or_else(|p| p.into_inner());
    check_scan(token)?;
    progress(
        0.05,
        if full {
            "Releyendo la biblioteca"
        } else {
            "Buscando cambios"
        },
    );
    check_scan(token)?;
    let folders = db.get_folders()?;

    let existing = db.load_existing_track_index()?;
    let existing_artwork = db.load_existing_album_artwork_keys(|| check_scan(token))?;
    let cover_art_dir = db.cover_art_dir();

    // A nested file has one set of tags but may belong to several active roots.
    let mut folder_links: HashMap<String, Vec<i64>> = HashMap::new();
    let mut artwork_candidates: Vec<(String, PathBuf)> = Vec::new();
    let mut scan_jobs: Vec<ScanJob> = Vec::new();
    // Folders actually walked may prune unseen tracks; tracks under missing folders or
    // unreadable paths are kept (unplugged drive, revoked permission).
    let mut walked_prefixes: Vec<String> = Vec::new();
    let mut protected_prefixes: Vec<String> = folders
        .iter()
        .filter(|folder| !folder.show_in_collection)
        .map(|folder| safe_path(&folder.path))
        .collect();

    // Phase 1: Walk active folders and stat audio files.
    for folder in folders.iter().filter(|folder| folder.show_in_collection) {
        check_scan(token)?;
        let folder_path = Path::new(&folder.path);
        if !folder_path.is_dir() {
            log::warn!("[Indexer] Folder unavailable, skipping: {}", folder.path);
            protected_prefixes.push(safe_path(&folder.path));
            continue;
        }
        walked_prefixes.push(safe_path(&folder.path));

        for entry in WalkDir::new(folder_path).follow_links(true) {
            check_scan(token)?;
            let entry = match entry {
                Ok(e) => e,
                Err(err) => {
                    let failed = err
                        .path()
                        .map(|p| p.to_string_lossy().to_string())
                        .unwrap_or_else(|| folder.path.clone());
                    log::warn!("[Indexer] Failed to read {failed}: {err}");
                    protected_prefixes.push(safe_path(&failed));
                    continue;
                }
            };
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            if !is_supported_audio_file(path) {
                continue;
            }

            let Some(path_str) = path.to_str() else {
                log::warn!("[Indexer] Skipping non-UTF-8 path: {}", path.display());
                continue;
            };
            let sp = safe_path(path_str);
            let roots = folder_links
                .entry(sp.clone())
                .or_insert_with(|| Vec::with_capacity(1));
            if roots.last() == Some(&folder.id) {
                continue;
            }
            roots.push(folder.id);
            if roots.len() > 1 {
                continue;
            }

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

            if let Some(existing_entry) = existing.get(&sp).filter(|_| !full) {
                if existing_entry.date_file_modified == date_modified
                    && existing_entry.file_size == file_size
                {
                    let art_key = if existing_entry.album_key.is_empty() {
                        format!("{PER_TRACK_ART_PREFIX}{sp}")
                    } else {
                        existing_entry.album_key.clone()
                    };
                    if !existing_artwork.contains(&art_key) {
                        artwork_candidates.push((art_key, path.to_path_buf()));
                    }
                    continue;
                }
            }

            scan_jobs.push(ScanJob {
                path: path.to_path_buf(),
                file_size,
                date_created,
                date_modified,
            });
        }
    }

    let num_workers = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(2)
        .clamp(1, MAX_SCAN_THREADS);
    // Decoding/resizing covers is the memory-heavy phase; phones get two workers
    // so a large library cannot balloon the app while scanning.
    #[cfg(target_os = "android")]
    let artwork_workers = num_workers.min(2);
    #[cfg(not(target_os = "android"))]
    let artwork_workers = num_workers;

    // Phase 2: Parallel tag scanning (without reading cover art bytes on every track).
    progress(0.25, "Leyendo metadatos de audio");
    check_scan(token)?;
    let metadata_workers = if scan_jobs.len() < 4 { 1 } else { num_workers };
    let scanned_tracks = map_scan_jobs(&scan_jobs, metadata_workers, token, |job| {
        let track = extract_track_metadata(
            &job.path,
            job.file_size,
            job.date_created,
            job.date_modified,
        );
        // The file may have disappeared between stat and extraction. Don't
        // replace an existing recording's tags with a fallback and a NULL hash.
        track.audio_hash.is_some().then_some(track)
    })?;
    check_scan(token)?;

    // Phase 3: Deduplicate unseen albums and extract cover art ONCE per unique album_key.
    // Collect several candidate tracks per album: one file may carry no embedded art while
    // its siblings do, and the folder cover (if any) is found from any path in the folder.
    const MAX_ART_CANDIDATES: usize = 4;
    let mut artwork_jobs: HashMap<String, Vec<PathBuf>> = HashMap::new();
    let push_candidate = |map: &mut HashMap<String, Vec<PathBuf>>, key: &str, path: PathBuf| {
        if key.is_empty() || existing_artwork.contains(key) {
            return;
        }
        let list = map.entry(key.to_string()).or_default();
        if list.len() < MAX_ART_CANDIDATES && !list.contains(&path) {
            list.push(path);
        }
    };
    for (album_key, sample_path) in artwork_candidates {
        check_scan(token)?;
        push_candidate(&mut artwork_jobs, &album_key, sample_path);
    }
    for track in &scanned_tracks {
        check_scan(token)?;
        // Untagged files have no AlbumKey; key their embedded art by path so singles
        // still get a cover instead of the placeholder.
        let key = if track.album_key.is_empty() {
            format!("{PER_TRACK_ART_PREFIX}{}", track.safe_path)
        } else {
            track.album_key.clone()
        };
        push_candidate(&mut artwork_jobs, &key, PathBuf::from(&track.path));
    }
    let unique_artwork_jobs: Vec<(String, Vec<PathBuf>)> = artwork_jobs.into_iter().collect();

    progress(0.70, "Procesando carátulas");
    check_scan(token)?;
    let new_artworks = map_scan_jobs(
        &unique_artwork_jobs,
        artwork_workers,
        token,
        |(album_key, paths)| {
            extract_album_cover(album_key, paths, &cover_art_dir)
                .map(|artwork_id| (album_key.clone(), artwork_id))
        },
    )?;
    check_scan(token)?;

    // Plan removals before opening a transaction. Do not hold a SQLite lock
    // while checking the filesystem or calling a progress callback.
    // A removable drive may have gone offline since the initial walkthrough.
    for folder in folders.iter().filter(|folder| folder.show_in_collection) {
        check_scan(token)?;
        if !Path::new(&folder.path).is_dir() {
            protected_prefixes.push(safe_path(&folder.path));
        }
    }
    let mut to_remove: Vec<(i64, String, String)> = Vec::new();
    for (sp, entry) in &existing {
        check_scan(token)?;
        if folder_links.contains_key(sp) {
            continue;
        }
        if protected_prefixes
            .iter()
            .any(|prefix| is_path_under_folder(sp, prefix))
        {
            continue;
        }
        let in_walked_folder = walked_prefixes
            .iter()
            .any(|prefix| is_path_under_folder(sp, prefix));
        if in_walked_folder || !Path::new(&entry.path).exists() {
            to_remove.push((entry.track_id, entry.path.clone(), sp.clone()));
        }
    }

    progress(0.90, "Actualizando la biblioteca");
    check_scan(token)?;
    let indexed_count = db.commit_indexed_batch(
        &scanned_tracks,
        &folder_links,
        &new_artworks,
        &to_remove,
        || check_scan(token),
        || {
            if token.is_some_and(|token| !token.begin_commit()) {
                return Err(DbError::Message("Escaneo cancelado".into()));
            }
            Ok(())
        },
    )?;

    log::info!(
        "[Indexer] Completed scan: {} indexed/updated, {} artworks cached, {} removed",
        indexed_count,
        new_artworks.len(),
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
    file_size: i64,
    date_file_created: i64,
    date_file_modified: i64,
) -> IndexedTrackData {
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
    let mut rg_track_gain: Option<f64> = None;
    let mut rg_track_peak: Option<f64> = None;
    let mut rg_album_gain: Option<f64> = None;
    let mut rg_album_peak: Option<f64> = None;

    let parse_opts = ParseOptions::new()
        .read_properties(true)
        .read_cover_art(false);

    let read_result = Probe::open(path)
        .map_err(|e| e.to_string())
        .and_then(|probe| probe.options(parse_opts).read().map_err(|e| e.to_string()));

    match read_result {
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

    IndexedTrackData {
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
        audio_hash: super::audio_hash_for_path(path),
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
    }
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

/// Tries every candidate track of an album until one yields embedded art, then falls
/// back to the folder cover next to the first existing candidate.
fn extract_album_cover(album_key: &str, paths: &[PathBuf], cover_art_dir: &Path) -> Option<String> {
    for path in paths {
        if let Some(bytes) = read_embedded_art_from_file(path) {
            if let Some(id) = save_cover_bytes(&bytes, album_key, cover_art_dir) {
                return Some(id);
            }
        }
    }
    let mut checked_parents: HashSet<&Path> = HashSet::new();
    for path in paths {
        let Some(parent) = path.parent() else {
            continue;
        };
        // Sibling tracks share a directory: list it once per album, not once per candidate.
        if !checked_parents.insert(parent) {
            continue;
        }
        if let Some(folder_cover) = find_folder_cover(path) {
            if let Ok(bytes) = fs::read(&folder_cover) {
                if let Some(id) = save_cover_bytes(&bytes, album_key, cover_art_dir) {
                    return Some(id);
                }
            }
        }
    }
    None
}

/// Extracts embedded cover art (or folder cover art `cover.jpg`/`folder.jpg`/`front.jpg`),
/// resizes to max 360px JPEG (quality 80) using fast `FilterType::Triangle`, writes
/// `<cover_art_dir>/<ArtworkID>.jpg`, and returns `<ArtworkID>`.
#[cfg(test)]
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
    } else {
        let folder_cover = find_folder_cover(audio_path)?;
        fs::read(folder_cover).ok()?
    };

    save_cover_bytes(&raw_bytes, album_key, cover_art_dir)
}

static COVER_TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Resizes raw image bytes to a JPEG under `<cover_art_dir>/<ArtworkID>.jpg`.
fn save_cover_bytes(raw_bytes: &[u8], album_key: &str, cover_art_dir: &Path) -> Option<String> {
    let reader = image::ImageReader::new(std::io::Cursor::new(raw_bytes))
        .with_guessed_format()
        .ok()?;
    let (width, height) = reader.into_dimensions().ok()?;
    if width > MAX_COVER_SOURCE_DIMENSION || height > MAX_COVER_SOURCE_DIMENSION {
        log::warn!(
            "[Indexer] Skipping oversized cover art {width}x{height} for album '{album_key}'"
        );
        return None;
    }
    let decoded = image::load_from_memory(raw_bytes).ok()?;
    let resized = if decoded.width() > COVER_MAX_DIMENSION || decoded.height() > COVER_MAX_DIMENSION
    {
        decoded.resize(
            COVER_MAX_DIMENSION,
            COVER_MAX_DIMENSION,
            FilterType::Triangle,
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
    // Write-then-rename with a per-write temp name so concurrent scans of case-differing
    // albums cannot race on the same `.tmp` file.
    let tmp_path = cover_art_dir.join(format!(
        "{artwork_id}.{}.jpg.tmp",
        COVER_TMP_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    fs::write(&tmp_path, &jpeg_buf).ok()?;
    if fs::rename(&tmp_path, &out_path).is_err() {
        let _ = fs::remove_file(&tmp_path);
        return None;
    }

    Some(artwork_id)
}

/// Original bytes for an already indexed track. This is an on-demand read,
/// not part of indexing and not a replacement for the library thumbnail.
pub fn listening_cover_for_track(db: &Database, track_id: i64) -> Option<Vec<u8>> {
    use std::io::{self, Read, Seek, SeekFrom};

    const MAX_IMAGE_BYTES: u64 = 16 * 1024 * 1024;
    const MAX_PROBE_BYTES: u64 = 32 * 1024 * 1024;

    struct MetadataBudget {
        file: fs::File,
        remaining: u64,
    }
    impl Read for MetadataBudget {
        fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
            if self.remaining == 0 && !out.is_empty() {
                return Err(io::Error::other("artwork metadata budget exhausted"));
            }
            let take = out.len().min(self.remaining as usize);
            let count = self.file.read(&mut out[..take])?;
            self.remaining -= count as u64;
            Ok(count)
        }
    }
    impl Seek for MetadataBudget {
        fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
            self.file.seek(pos)
        }
    }

    fn area(bytes: &[u8]) -> Option<u64> {
        if bytes.is_empty() || bytes.len() as u64 > MAX_IMAGE_BYTES {
            return None;
        }
        let (width, height) = image::ImageReader::new(io::Cursor::new(bytes))
            .with_guessed_format()
            .ok()?
            .into_dimensions()
            .ok()?;
        if width == 0
            || height == 0
            || width > MAX_COVER_SOURCE_DIMENSION
            || height > MAX_COVER_SOURCE_DIMENSION
        {
            return None;
        }
        Some(u64::from(width) * u64::from(height))
    }

    let track = db.get_track_by_id(track_id).ok().flatten()?;
    if track_id <= 0 {
        return None;
    }
    let audio_path = Path::new(&track.path);
    if !audio_path.is_absolute() || !audio_path.is_file() {
        return None;
    }

    let embedded = || {
        let limited = MetadataBudget {
            file: fs::File::open(audio_path).ok()?,
            remaining: MAX_PROBE_BYTES,
        };
        let tagged = Probe::new(io::BufReader::new(limited))
            .guess_file_type()
            .ok()?
            .options(
                ParseOptions::new()
                    .read_properties(false)
                    .read_cover_art(true),
            )
            .read()
            .ok()?;
        let pic = cover_picture(&tagged)?;
        Some((area(pic.data())?, pic.data().to_vec()))
    };
    let sidecar = || {
        let path = find_folder_cover(audio_path)?;
        // A folder image may be a symlink. Never follow one outside the
        // indexed track's directory for this request.
        let image_path = fs::canonicalize(path).ok()?;
        let directory = fs::canonicalize(audio_path.parent()?).ok()?;
        if image_path.parent()? != directory || !image_path.is_file() {
            return None;
        }
        let mut bytes = Vec::new();
        fs::File::open(image_path)
            .ok()?
            .take(MAX_IMAGE_BYTES + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        Some((area(&bytes)?, bytes))
    };
    match (embedded(), sidecar()) {
        (Some((a, embedded)), Some((b, sidecar))) => Some(if b > a { sidecar } else { embedded }),
        (Some((_, bytes)), None) | (None, Some((_, bytes))) => Some(bytes),
        (None, None) => None,
    }
}

fn cover_picture(tagged: &lofty::file::TaggedFile) -> Option<&lofty::picture::Picture> {
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag())?;
    tag.pictures()
        .iter()
        .find(|p| p.pic_type() == PictureType::CoverFront)
        .or_else(|| tag.pictures().first())
}

fn read_embedded_art_from_file(audio_path: &Path) -> Option<Vec<u8>> {
    let parse_opts = ParseOptions::new()
        .read_properties(false)
        .read_cover_art(true);
    let tagged = Probe::open(audio_path)
        .ok()?
        .options(parse_opts)
        .read()
        .ok()?;
    let pic = cover_picture(&tagged)?;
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
