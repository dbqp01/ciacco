//! Incremental music library indexer powered by `walkdir`, `lofty`, and `image`.
//!
//! Optimized for both Android and Desktop:
//! - Parallel tag scanning via `std::thread::scope` (capped at `min(cpus, 6)`).
//! - Skips cover art decoding during tag scan (`ParseOptions::read_cover_art(false)`) and
//!   extracts/resizes artwork once per unique unseen `album_key` using fast `FilterType::Triangle`.
//! - Commits all track upserts, `FolderTrack` links, and `AlbumArtwork` rows in a single
//!   batched SQLite transaction.

use std::borrow::Cow;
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
use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

use crate::db::schema::{
    compute_album_key, deterministic_artwork_id, format_delimited, is_normalized_path_under_folder,
    is_path_under_folder, safe_path, COVER_ART_ID_PREFIX, PER_TRACK_ART_PREFIX,
};
use crate::db::{Database, DbError, DbResult};
use crate::jobs::CancelToken;

const SUPPORTED_EXTENSIONS: &[&str] = &[
    "flac", "mp3", "ogg", "opus", "wav", "m4a", "mp4", "aac", "wma", "webm",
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

const COVER_MAX_DIMENSION: u32 = 1024;
/// Sources above this are rejected before decoding: `image` otherwise accepts up to a
/// 512 MiB allocation per artwork worker.
const MAX_COVER_SOURCE_DIMENSION: u32 = 4096;
const COVER_JPEG_QUALITY: u8 = 88;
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

    /// Incrementally indexes a single newly downloaded file without walking
    /// every configured music folder. Returns 0 when the path is outside active
    /// collection folders or disappeared before it could be read.
    pub fn index_file_sync(&self, db: &Database, path: &Path) -> DbResult<usize> {
        if !path.is_file() || !is_supported_audio_file(path) {
            return Ok(0);
        }
        let Some(path_str) = path.to_str() else {
            return Ok(0);
        };
        let safe = safe_path(path_str);
        let _scan = db.scan_lock.lock().unwrap_or_else(|p| p.into_inner());
        let folders = db.get_folders()?;
        let folder_ids: Vec<i64> = folders
            .iter()
            .filter(|folder| folder.show_in_collection)
            .filter(|folder| is_path_under_folder(&safe, &safe_path(&folder.path)))
            .map(|folder| folder.id)
            .collect();
        if folder_ids.is_empty() {
            return Ok(0);
        }
        let metadata = match fs::metadata(path) {
            Ok(metadata) => metadata,
            Err(_) => return Ok(0),
        };
        let track = extract_track_metadata(
            path,
            metadata.len() as i64,
            system_time_to_millis(metadata.created().ok()),
            system_time_to_millis(metadata.modified().ok()),
        );
        if track.audio_hash.is_none() {
            return Ok(0);
        }
        let artwork_key = if track.album_key.is_empty() {
            format!("{PER_TRACK_ART_PREFIX}{}", track.safe_path)
        } else {
            track.album_key.clone()
        };
        let existing_artwork = db.load_existing_album_artwork_keys(|| Ok(()))?;
        let mut new_artworks = Vec::new();
        if !existing_artwork.contains(&artwork_key) {
            if let Some(artwork_id) =
                extract_album_cover(&artwork_key, &[path.to_path_buf()], &db.cover_art_dir())
            {
                new_artworks.push((artwork_key, artwork_id));
            }
        }
        let mut folder_links = HashMap::new();
        folder_links.insert(safe, folder_ids);
        db.commit_indexed_batch(
            &[track],
            &folder_links,
            &new_artworks,
            &[],
            || Ok(()),
            || Ok(()),
        )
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
        scan_library(db, full, Some(token), None, &progress)
    }

    /// Reconcile only the authorized roots which the desktop watcher could
    /// register. Distinct from the manual scan: neither roots nor auxiliary
    /// artwork/lyrics/sidecar reads may follow links out of the watched tree.
    pub fn scan_watched_library_sync(
        &self,
        db: &Database,
        watched_roots: &[PathBuf],
        excluded: &[PathBuf],
        token: &CancelToken,
        progress: impl Fn(f32, &str),
    ) -> DbResult<usize> {
        let scope = WatchedScope {
            roots: watched_roots
                .iter()
                .map(|path| safe_path(&path.to_string_lossy()))
                .collect(),
            excluded: excluded
                .iter()
                .map(|path| safe_path(&path.to_string_lossy()))
                .collect(),
        };
        scan_library(db, false, Some(token), Some(&scope), &progress)
    }
}

fn index_all_sync(db: &Database) -> DbResult<usize> {
    scan_library(db, false, None, None, &|_, _| {})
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
            match std::thread::Builder::new().spawn_scoped(scope, run) {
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

struct WatchedScope {
    roots: HashSet<String>,
    excluded: Vec<String>,
}

impl WatchedScope {
    fn excludes(&self, path: &Path) -> bool {
        path.to_str().is_none_or(|path| {
            self.excluded
                .iter()
                .any(|prefix| is_path_under_folder(path, prefix))
        })
    }

    fn directory(&self, path: &Path) -> bool {
        path.to_str()
            .is_some_and(|path| self.roots.contains(&safe_path(path)))
            && !self.excludes(path)
            && plain_metadata(path).is_ok_and(|md| md.is_dir())
    }

    fn file(&self, path: &Path) -> bool {
        !self.excludes(path) && plain_metadata(path).is_ok_and(|md| md.is_file())
    }
}

pub(crate) fn is_link_or_reparse(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // FILE_ATTRIBUTE_REPARSE_POINT includes Windows junctions and cloud aliases.
        metadata.file_attributes() & 0x0400 != 0
    }
    #[cfg(not(windows))]
    {
        metadata.file_type().is_symlink()
    }
}

/// Stop at a link before inspecting any child. In particular, do not use
/// WalkDir for this policy: it may open a directory before returning the entry.
fn plain_metadata(path: &Path) -> std::io::Result<fs::Metadata> {
    use std::io::{Error, ErrorKind};
    use std::path::Component;
    if !path.is_absolute() || path.components().any(|part| part == Component::ParentDir) {
        return Err(Error::new(ErrorKind::InvalidInput, "invalid watched path"));
    }
    let parts: Vec<_> = path.ancestors().filter(|part| part.is_absolute()).collect();
    for part in parts.into_iter().rev() {
        let metadata = fs::symlink_metadata(part)?;
        if is_link_or_reparse(&metadata) {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "watched path is a link",
            ));
        }
        if part == path {
            return Ok(metadata);
        }
        if !metadata.is_dir() {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "watched parent is not a directory",
            ));
        }
    }
    Err(Error::new(ErrorKind::InvalidInput, "no watched path"))
}

fn walk_watched_folder(
    folder: &Path,
    scope: &WatchedScope,
    token: Option<&CancelToken>,
    protected: &mut Vec<String>,
    mut file: impl FnMut(&Path, Option<fs::Metadata>),
) -> DbResult<()> {
    let mut directories = vec![folder.to_owned()];
    while let Some(dir) = directories.pop() {
        check_scan(token)?;
        if !plain_metadata(&dir).is_ok_and(|md| md.is_dir()) {
            protected.push(safe_path(&dir.to_string_lossy()));
            continue;
        }
        let read = match fs::read_dir(&dir) {
            Ok(read) => read,
            Err(_) => {
                protected.push(safe_path(&dir.to_string_lossy()));
                continue;
            }
        };
        for entry in read {
            check_scan(token)?;
            let Ok(entry) = entry else {
                // The OS did not report which child failed.
                protected.push(safe_path(&dir.to_string_lossy()));
                continue;
            };
            let path = entry.path();
            if scope.excludes(&path) {
                protected.push(safe_path(&path.to_string_lossy()));
                continue;
            }
            match entry.metadata() {
                Ok(md) if !is_link_or_reparse(&md) && md.is_dir() => directories.push(path),
                Ok(md) if !is_link_or_reparse(&md) && md.is_file() => file(&path, Some(md)),
                _ => protected.push(safe_path(&path.to_string_lossy())),
            }
        }
    }
    Ok(())
}

fn confirmed_missing_in_watched_scan(
    path: &Path,
    safe: &str,
    walked: &[String],
    protected: &[String],
    scope: &WatchedScope,
) -> bool {
    !scope.excludes(path)
        && walked.iter().any(|root| is_path_under_folder(safe, root))
        && !protected
            .iter()
            .any(|prefix| is_path_under_folder(safe, prefix))
        && proves_absent(plain_metadata(path))
}

fn proves_absent(result: std::io::Result<fs::Metadata>) -> bool {
    result.is_err_and(|err| err.kind() == std::io::ErrorKind::NotFound)
}

fn scan_library(
    db: &Database,
    full: bool,
    token: Option<&CancelToken>,
    watched: Option<&WatchedScope>,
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
        if !watched.map_or_else(
            || folder_path.is_dir(),
            |scope| scope.directory(folder_path),
        ) {
            log::warn!("[Indexer] Folder unavailable, skipping: {}", folder.path);
            protected_prefixes.push(safe_path(&folder.path));
            continue;
        }
        walked_prefixes.push(safe_path(&folder.path));

        let mut add_file = |path: &Path, inspected: Option<fs::Metadata>| {
            if !is_supported_audio_file(path) {
                return;
            }

            let Some(path_str) = path.to_str() else {
                log::warn!("[Indexer] Skipping non-UTF-8 path: {}", path.display());
                return;
            };
            let sp = safe_path(path_str);
            let roots = folder_links
                .entry(sp.clone())
                .or_insert_with(|| Vec::with_capacity(1));
            if roots.last() == Some(&folder.id) {
                return;
            }
            roots.push(folder.id);
            if roots.len() > 1 {
                return;
            }

            let metadata = match inspected.map_or_else(|| fs::metadata(path), Ok) {
                Ok(m) => m,
                Err(err) => {
                    log::warn!("[Indexer] Failed to stat {}: {err}", path.display());
                    return;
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
                    return;
                }
            }

            scan_jobs.push(ScanJob {
                path: path.to_path_buf(),
                file_size,
                date_created,
                date_modified,
            });
        };
        if let Some(scope) = watched {
            walk_watched_folder(folder_path, scope, token, &mut protected_prefixes, add_file)?;
            continue;
        }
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
            add_file(entry.path(), None);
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
        if watched.is_some_and(|scope| !scope.file(&job.path)) {
            return None;
        }
        let track = extract_track_metadata_scoped(
            &job.path,
            job.file_size,
            job.date_created,
            job.date_modified,
            watched,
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
            if watched.is_some() && !plain_metadata(&cover_art_dir).is_ok_and(|md| md.is_dir()) {
                return None;
            }
            extract_album_cover_scoped(album_key, paths, &cover_art_dir, watched)
                .map(|artwork_id| (album_key.clone(), artwork_id))
        },
    )?;
    check_scan(token)?;

    // Plan removals before opening a transaction. Do not hold a SQLite lock
    // while checking the filesystem or calling a progress callback.
    // A removable drive may have gone offline since the initial walkthrough.
    for folder in folders.iter().filter(|folder| folder.show_in_collection) {
        check_scan(token)?;
        let path = Path::new(&folder.path);
        if !watched.map_or_else(|| path.is_dir(), |scope| scope.directory(path)) {
            protected_prefixes.push(safe_path(&folder.path));
        }
    }
    let mut to_remove: Vec<(i64, String, String)> = Vec::new();
    for (sp, entry) in &existing {
        check_scan(token)?;
        if folder_links.contains_key(sp) {
            continue;
        }
        if let Some(scope) = watched {
            // Background work must never prune a path we did not actually
            // walk, or turn access-denied into proof of deletion.
            if confirmed_missing_in_watched_scan(
                Path::new(&entry.path),
                sp,
                &walked_prefixes,
                &protected_prefixes,
                scope,
            ) {
                to_remove.push((entry.track_id, entry.path.clone(), sp.clone()));
            }
            continue;
        }
        if protected_prefixes
            .iter()
            .any(|prefix| is_normalized_path_under_folder(sp, prefix))
        {
            continue;
        }
        let in_walked_folder = walked_prefixes
            .iter()
            .any(|prefix| is_normalized_path_under_folder(sp, prefix));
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

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct AudioMetadataSidecar {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub artists: Vec<String>,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub duration_ms: u64,
}

pub(crate) fn metadata_sidecar_path(audio_path: &Path) -> PathBuf {
    let file_name = audio_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    audio_path.with_file_name(format!("{file_name}.ciacco.json"))
}

fn read_metadata_sidecar(
    audio_path: &Path,
    scope: Option<&WatchedScope>,
) -> Option<AudioMetadataSidecar> {
    let path = metadata_sidecar_path(audio_path);
    if scope.is_some_and(|scope| !scope.file(&path)) {
        return None;
    }
    let raw = fs::read(path).ok()?;
    let sidecar: AudioMetadataSidecar = serde_json::from_slice(&raw).ok()?;
    let has_metadata = !sidecar.title.trim().is_empty()
        || !sidecar.artists.is_empty()
        || !sidecar.album.trim().is_empty();
    has_metadata.then_some(sidecar)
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
        Some("webm") => "audio/webm",
        _ => "application/octet-stream",
    }
}

fn extract_track_metadata(
    path: &Path,
    file_size: i64,
    date_file_created: i64,
    date_file_modified: i64,
) -> IndexedTrackData {
    extract_track_metadata_scoped(path, file_size, date_file_created, date_file_modified, None)
}

fn extract_track_metadata_scoped(
    path: &Path,
    file_size: i64,
    date_file_created: i64,
    date_file_modified: i64,
    scope: Option<&WatchedScope>,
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
    let mut has_lyrics = scope.map_or_else(
        || has_adjacent_lrc(path),
        |scope| scope.file(&path.with_extension("lrc")),
    );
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

    if let Some(sidecar) = read_metadata_sidecar(path, scope) {
        if !sidecar.title.trim().is_empty() {
            track_title = sidecar.title.trim().to_string();
        }
        if !sidecar.artists.is_empty() {
            artists = sidecar.artists;
        }
        if !sidecar.album.trim().is_empty() {
            album_title = sidecar.album.trim().to_string();
        }
        if duration_ms == 0 && sidecar.duration_ms > 0 {
            duration_ms = sidecar.duration_ms as i64;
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
    extract_album_cover_scoped(album_key, paths, cover_art_dir, None)
}

fn extract_album_cover_scoped(
    album_key: &str,
    paths: &[PathBuf],
    cover_art_dir: &Path,
    scope: Option<&WatchedScope>,
) -> Option<String> {
    for path in paths {
        if scope.is_some_and(|scope| !scope.file(path)) {
            continue;
        }
        if let Some(bytes) = read_embedded_art_from_file(path) {
            if let Some(id) =
                save_cover_bytes_scoped(&bytes, album_key, cover_art_dir, scope.is_some())
            {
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
        if scope.is_some_and(|scope| !scope.file(path)) {
            continue;
        }
        if let Some(folder_cover) = find_folder_cover_scoped(path, scope) {
            if let Ok(bytes) = fs::read(&folder_cover) {
                if let Some(id) =
                    save_cover_bytes_scoped(&bytes, album_key, cover_art_dir, scope.is_some())
                {
                    return Some(id);
                }
            }
        }
    }
    None
}

/// Extracts embedded cover art (or folder cover art `cover.jpg`/`folder.jpg`/`front.jpg`),
/// resizes to max 1024px JPEG (quality 88) using fast `FilterType::Triangle`, writes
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
#[cfg(test)]
fn save_cover_bytes(raw_bytes: &[u8], album_key: &str, cover_art_dir: &Path) -> Option<String> {
    save_cover_bytes_scoped(raw_bytes, album_key, cover_art_dir, false)
}

const MAX_PASSTHROUGH_JPEG_BYTES: usize = 512 * 1024;

/// Returns `true` if `raw` is a self-contained baseline or progressive 8-bit
/// 1/3-component JPEG within the expected dimensions, without EXIF metadata
/// (so camera GPS/orientation tags still go through re-encoding) or non-standard
/// Adobe color transforms.
fn jpeg_is_direct_cache_safe(raw: &[u8], expected_w: u32, expected_h: u32) -> bool {
    if raw.len() < 4 || raw[0] != 0xFF || raw[1] != 0xD8 || !raw.ends_with(&[0xFF, 0xD9]) {
        return false;
    }
    let mut i = 2usize;
    let mut saw_sof = false;
    while i + 1 < raw.len() {
        if raw[i] != 0xFF {
            return false;
        }
        while i < raw.len() && raw[i] == 0xFF {
            i += 1;
        }
        if i >= raw.len() {
            return false;
        }
        let marker = raw[i];
        i += 1;
        match marker {
            0x01 | 0xD0..=0xD7 => continue,
            0xD9 => return false,
            0xDA => return saw_sof,
            _ => {}
        }
        if i + 2 > raw.len() {
            return false;
        }
        let seg_len = u16::from_be_bytes([raw[i], raw[i + 1]]) as usize;
        if seg_len < 2 || i + seg_len > raw.len() {
            return false;
        }
        let payload = &raw[i + 2..i + seg_len];
        match marker {
            0xE1 if payload.starts_with(b"Exif\0\0") => return false,
            0xEE if payload.len() >= 12 && payload.starts_with(b"Adobe") && payload[11] != 1 => {
                return false;
            }
            0xC0 | 0xC2 => {
                if payload.len() < 6 {
                    return false;
                }
                let precision = payload[0];
                let h = u16::from_be_bytes([payload[1], payload[2]]) as u32;
                let w = u16::from_be_bytes([payload[3], payload[4]]) as u32;
                let comps = payload[5];
                if precision != 8
                    || (comps != 1 && comps != 3)
                    || w != expected_w
                    || h != expected_h
                {
                    return false;
                }
                saw_sof = true;
            }
            0xC1 | 0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => return false,
            _ => {}
        }
        i += seg_len;
    }
    false
}

fn save_cover_bytes_scoped(
    raw_bytes: &[u8],
    album_key: &str,
    cover_art_dir: &Path,
    watched: bool,
) -> Option<String> {
    let reader = image::ImageReader::new(std::io::Cursor::new(raw_bytes))
        .with_guessed_format()
        .ok()?;
    let format = reader.format()?;
    let (width, height) = reader.into_dimensions().ok()?;
    if width == 0
        || height == 0
        || width > MAX_COVER_SOURCE_DIMENSION
        || height > MAX_COVER_SOURCE_DIMENSION
    {
        log::warn!(
            "[Indexer] Skipping oversized cover art {width}x{height} for album '{album_key}'"
        );
        return None;
    }

    let encoded: Cow<'_, [u8]> = if format == image::ImageFormat::Jpeg
        && width <= COVER_MAX_DIMENSION
        && height <= COVER_MAX_DIMENSION
        && raw_bytes.len() <= MAX_PASSTHROUGH_JPEG_BYTES
        && jpeg_is_direct_cache_safe(raw_bytes, width, height)
    {
        Cow::Borrowed(raw_bytes)
    } else {
        let decoded = image::ImageReader::with_format(std::io::Cursor::new(raw_bytes), format)
            .decode()
            .ok()?;
        let resized =
            if decoded.width() > COVER_MAX_DIMENSION || decoded.height() > COVER_MAX_DIMENSION {
                decoded.resize(
                    COVER_MAX_DIMENSION,
                    COVER_MAX_DIMENSION,
                    FilterType::Triangle,
                )
            } else {
                decoded
            };
        let rgb = resized.into_rgb8();

        let mut jpeg_buf = Vec::with_capacity(raw_bytes.len().clamp(32 * 1024, 128 * 1024));
        let mut encoder = JpegEncoder::new_with_quality(&mut jpeg_buf, COVER_JPEG_QUALITY);
        encoder
            .encode(&rgb, rgb.width(), rgb.height(), ExtendedColorType::Rgb8)
            .ok()?;
        Cow::Owned(jpeg_buf)
    };

    if watched {
        if !plain_metadata(cover_art_dir).is_ok_and(|md| md.is_dir()) {
            return None;
        }
    } else {
        fs::create_dir_all(cover_art_dir).ok()?;
    }
    let artwork_id = deterministic_artwork_id(COVER_ART_ID_PREFIX, album_key);
    let out_path = cover_art_dir.join(format!("{artwork_id}.jpg"));
    if watched && fs::symlink_metadata(&out_path).is_ok_and(|md| is_link_or_reparse(&md)) {
        return None;
    }
    let tmp_path = write_cover_temp_file(
        cover_art_dir,
        &artwork_id,
        encoded.as_ref(),
        &COVER_TMP_COUNTER,
    )?;
    if fs::rename(&tmp_path, &out_path).is_err() {
        let _ = fs::remove_file(&tmp_path);
        return None;
    }

    Some(artwork_id)
}

/// Writes `bytes` to a unique temp file beside the cover, created exclusively and
/// retried when a name is already taken so leftover files from a crash never block it.
fn write_cover_temp_file(
    cover_art_dir: &Path,
    artwork_id: &str,
    bytes: &[u8],
    counter: &std::sync::atomic::AtomicU64,
) -> Option<PathBuf> {
    for _ in 0..64 {
        let tmp_path = cover_art_dir.join(format!(
            "{artwork_id}.{}.{}.jpg.tmp",
            std::process::id(),
            counter.fetch_add(1, Ordering::Relaxed)
        ));
        // create_new also rejects an existing dangling reparse point.
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)
        {
            Ok(mut file) => {
                let write = std::io::Write::write_all(&mut file, bytes);
                drop(file);
                if write.is_err() {
                    let _ = fs::remove_file(&tmp_path);
                    return None;
                }
                return Some(tmp_path);
            }
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => return None,
        }
    }
    None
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

#[cfg(test)]
fn find_folder_cover(audio_path: &Path) -> Option<PathBuf> {
    find_folder_cover_scoped(audio_path, None)
}

fn find_folder_cover_scoped(audio_path: &Path, scope: Option<&WatchedScope>) -> Option<PathBuf> {
    let parent = audio_path.parent()?;
    let entries = fs::read_dir(parent).ok()?;
    let mut lower_map: HashMap<String, PathBuf> = HashMap::new();
    for entry in entries.filter_map(Result::ok) {
        let p = entry.path();
        let is_file = scope.map_or_else(
            || entry.file_type().is_ok_and(|ft| ft.is_file()) || p.is_file(),
            |scope| scope.file(&p),
        );
        if is_file {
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

#[cfg(test)]
mod watched_scope_tests {
    use super::*;

    #[test]
    fn watched_pruning_distinguishes_missing_from_permission_or_io_failure() {
        use std::io::{Error, ErrorKind};
        assert!(proves_absent(Err(Error::from(ErrorKind::NotFound))));
        for kind in [
            ErrorKind::PermissionDenied,
            ErrorKind::InvalidInput,
            ErrorKind::Other,
        ] {
            assert!(!proves_absent(Err(Error::from(kind))));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn webm_is_indexable_and_uses_metadata_sidecar() {
        assert!(is_supported_audio_file(Path::new("track.webm")));
        assert_eq!(mime_type_for_path(Path::new("track.webm")), "audio/webm");

        let dir = std::env::temp_dir().join(format!(
            "ciacco-indexer-webm-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let audio = dir.join("Una cancion.webm");
        fs::write(&audio, b"not-real-audio-but-enough-for-fallback").unwrap();
        let sidecar = AudioMetadataSidecar {
            title: "Una canción".into(),
            artists: vec!["Artista Uno".into(), "Artista Dos".into()],
            album: "Álbum de prueba".into(),
            duration_ms: 198_000,
        };
        fs::write(
            metadata_sidecar_path(&audio),
            serde_json::to_vec(&sidecar).unwrap(),
        )
        .unwrap();

        let indexed = extract_track_metadata(&audio, 42, 1, 2);
        assert_eq!(indexed.track_title, "Una canción");
        assert_eq!(indexed.artists_delimited, ";Artista Uno;;Artista Dos;");
        assert_eq!(indexed.album_title, "Álbum de prueba");
        assert_eq!(indexed.duration_ms, 198_000);
        assert_eq!(indexed.mime_type, "audio/webm");
        assert_eq!(
            indexed.album_key,
            compute_album_key(
                "Álbum de prueba",
                &[],
                &["Artista Uno".into(), "Artista Dos".into()]
            )
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cover_temp_files_include_pid_retry_leftovers_and_clean_up_on_errors() {
        let dir = std::env::temp_dir().join(format!(
            "ciacco-indexer-cover-tmp-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let img = image::RgbImage::from_pixel(64, 64, image::Rgb([30, 140, 220]));
        let mut jpeg = Vec::new();
        JpegEncoder::new_with_quality(&mut jpeg, 85)
            .encode(&img, 64, 64, ExtendedColorType::Rgb8)
            .expect("encode jpeg");

        // A leftover from an older build without PID/nonce must not block watched writes.
        let leftover_key = ";Leftover;;Artist;";
        let leftover_id = deterministic_artwork_id(COVER_ART_ID_PREFIX, leftover_key);
        fs::write(dir.join(format!("{leftover_id}.0.jpg.tmp")), b"stale").unwrap();
        assert_eq!(
            save_cover_bytes_scoped(&jpeg, leftover_key, &dir, true).as_deref(),
            Some(leftover_id.as_str())
        );
        assert!(dir.join(format!("{leftover_id}.jpg")).is_file());
        fs::remove_file(dir.join(format!("{leftover_id}.0.jpg.tmp"))).unwrap();

        // An existing temp with the next PID+nonce name is skipped, not fatal.
        let retry_key = ";Retry;;Artist;";
        let retry_id = deterministic_artwork_id(COVER_ART_ID_PREFIX, retry_key);
        let counter = std::sync::atomic::AtomicU64::new(0);
        let blocked = dir.join(format!("{retry_id}.{}.0.jpg.tmp", std::process::id()));
        fs::write(&blocked, b"blocked").unwrap();
        let written = write_cover_temp_file(&dir, &retry_id, &jpeg, &counter)
            .expect("retry with the next nonce");
        let expected_name = format!("{retry_id}.{}.1.jpg.tmp", std::process::id());
        assert_eq!(
            written.file_name().and_then(|name| name.to_str()),
            Some(expected_name.as_str())
        );
        assert_eq!(fs::read(&written).unwrap(), jpeg);
        assert_eq!(counter.load(Ordering::Relaxed), 2);
        fs::remove_file(&written).unwrap();
        fs::remove_file(&blocked).unwrap();

        // A failed rename removes our own temp file.
        let fail_key = ";RenameFails;;Artist;";
        let fail_id = deterministic_artwork_id(COVER_ART_ID_PREFIX, fail_key);
        fs::create_dir(dir.join(format!("{fail_id}.jpg"))).unwrap();
        assert!(save_cover_bytes_scoped(&jpeg, fail_key, &dir, false).is_none());
        let leaked_tmp = fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .any(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                name.starts_with(&fail_id) && name.ends_with(".jpg.tmp")
            });
        assert!(!leaked_tmp, "failed rename must clean up its temp file");

        // Concurrent writers to the same artwork use distinct temps and publish a valid JPEG.
        let shared_key = ";Concurrent;;Artist;";
        let shared_id = deterministic_artwork_id(COVER_ART_ID_PREFIX, shared_key);
        let results: Vec<Option<String>> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..4)
                .map(|_| scope.spawn(|| save_cover_bytes_scoped(&jpeg, shared_key, &dir, false)))
                .collect();
            handles
                .into_iter()
                .map(|handle| handle.join().unwrap())
                .collect()
        });
        assert!(results
            .iter()
            .all(|result| result.as_deref() == Some(shared_id.as_str())));
        let published = fs::read(dir.join(format!("{shared_id}.jpg"))).unwrap();
        assert!(image::load_from_memory(&published).is_ok());
        let shared_tmp = fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .any(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                name.starts_with(&shared_id) && name.ends_with(".jpg.tmp")
            });
        assert!(!shared_tmp);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn jpeg_passthrough_accepts_clean_rgb_and_rejects_exif_or_truncated() {
        let img = image::RgbImage::from_pixel(64, 48, image::Rgb([30, 140, 220]));
        let mut clean = Vec::new();
        JpegEncoder::new_with_quality(&mut clean, 85)
            .encode(&img, 64, 48, ExtendedColorType::Rgb8)
            .expect("encode clean jpeg");
        assert!(jpeg_is_direct_cache_safe(&clean, 64, 48));
        assert!(!jpeg_is_direct_cache_safe(&clean, 65, 48));
        assert!(!jpeg_is_direct_cache_safe(
            &clean[..clean.len() - 2],
            64,
            48
        ));

        // Inject an APP1 Exif segment right after SOI so passthrough must reject it.
        let mut with_exif = Vec::with_capacity(clean.len() + 12);
        with_exif.extend_from_slice(&clean[..2]);
        with_exif.extend_from_slice(&[0xFF, 0xE1, 0x00, 0x0A]);
        with_exif.extend_from_slice(b"Exif\0\0\0\0");
        with_exif.extend_from_slice(&clean[2..]);
        assert!(!jpeg_is_direct_cache_safe(&with_exif, 64, 48));

        // Inject an Adobe APP14 segment with non-YCbCr transform (0 = RGB/CMYK).
        let mut with_adobe = Vec::with_capacity(clean.len() + 16);
        with_adobe.extend_from_slice(&clean[..2]);
        with_adobe.extend_from_slice(&[0xFF, 0xEE, 0x00, 0x0E]);
        with_adobe.extend_from_slice(b"Adobe\0d\x80\0\0\0\0");
        with_adobe.extend_from_slice(&clean[2..]);
        assert!(!jpeg_is_direct_cache_safe(&with_adobe, 64, 48));
    }
}
