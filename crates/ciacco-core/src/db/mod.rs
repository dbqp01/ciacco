//! SQLite database and audio file indexer module.

pub(crate) mod artist_source;
mod feedback;
pub mod indexer;
pub mod playlists;
pub(crate) mod radio_features;
pub mod schema;
pub mod settings;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::types::ValueRef;
use rusqlite::{params, Connection, OptionalExtension};
use thiserror::Error;

use crate::contracts::{AppPaths, CoreError, CoreResult, LibraryRepository};
use crate::db::indexer::IndexedTrackData;
use crate::db::playlists::default_playlists_dir;
use crate::db::schema::{
    canonicalize_clean, initialize_database, is_path_under_folder, parse_delimited, safe_path,
    trim_trailing_path_separators, COVER_ART_ID_PREFIX, PER_TRACK_ART_PREFIX,
};
use crate::models::{
    Album, AppSettings, Artist, CustomPlaylist, EqSettings, Folder, Genre, LibrarySnapshot,
    Playlist, RemoteLibraryTrack, SimilarTrack, SyncTrackStats, Track, TrackAnalysis,
};

pub use crate::db::indexer::Indexer;

pub const DB_FILE: &str = "ciacco-v5.db";
const MAX_OPENED_PATHS: usize = 128;
// Let SQLite use TrackAlbumKeyIndex and TrackSafePathIndex instead of
// evaluating a CASE expression for every track for each removed album.
const TRACK_USES_ART: &str = "SELECT 1 FROM Track WHERE AlbumKey = ?1
    OR (COALESCE(AlbumKey, '') = '' AND SafePath = ?2) LIMIT 1";

fn uses_art_key(stmt: &mut rusqlite::Statement<'_>, key: &str) -> DbResult<bool> {
    Ok(stmt
        .query_row(params![key, key.strip_prefix(PER_TRACK_ART_PREFIX)], |_| {
            Ok(())
        })
        .optional()?
        .is_some())
}

/// Partial SHA-256 (first + last 64 KiB + length) used as the path-independent
/// identity for a recording: a folder rename keeps the same hash.
pub(crate) fn audio_hash_for_path(path: &Path) -> Option<String> {
    crate::sync::manifest::compute_partial_sha256(path).ok()
}

/// Lyrics persisted in the app-private store (Android cannot write a `.lrc`
/// beside `/Music`, and synced tracks keep their identity across renames).
#[derive(Debug, Clone)]
pub struct StoredLyrics {
    pub lrc: String,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginStateRow {
    pub plugin_id: String,
    pub enabled: bool,
    pub config_json: String,
    pub installed_at: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PluginArtistCacheRow {
    pub artist_key: String,
    pub plugin_id: String,
    pub remote_id: String,
    pub display_name: String,
    pub artwork_url: String,
    pub description: String,
    pub subscriber_count: Option<u64>,
    pub albums_json: String,
    pub tracks_json: String,
    pub playlists_json: String,
    pub similar_artists_json: String,
    pub fetched_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginTrackMapRow {
    pub plugin_uri: String,
    pub local_track_id: Option<i64>,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub artwork_url: Option<String>,
    pub mime_type: String,
    pub bitrate: u32,
    pub lossless: bool,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PluginTrackReaction {
    Dislike = -1,
    #[default]
    None = 0,
    Like = 1,
}

#[derive(Debug, Error)]
pub enum DbError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Database error: {0}")]
    Message(String),
}

impl From<DbError> for CoreError {
    fn from(err: DbError) -> Self {
        match err {
            DbError::Io(e) => CoreError::Io(e),
            DbError::Sqlite(e) => CoreError::Internal(e.to_string()),
            DbError::Message(msg) => CoreError::Internal(msg),
        }
    }
}

pub type DbResult<T> = Result<T, DbError>;

#[derive(Debug, Clone)]
pub(crate) struct ExistingTrackIndex {
    pub track_id: i64,
    pub path: String,
    pub date_file_modified: i64,
    pub file_size: i64,
    pub album_key: String,
}

/// Resolves the default Ciacco application data directory when a platform shell
/// does not supply `AppPaths`.
pub fn default_app_data_dir() -> PathBuf {
    dirs::config_dir()
        .or_else(dirs::data_dir)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Ciacco")
}

/// Resolves the default user music folder, checking `/storage/emulated/0/Music` on Android
/// when `dirs::audio_dir()` returns `None`.
pub fn default_music_dir() -> Option<PathBuf> {
    #[cfg(target_os = "android")]
    {
        dirs::audio_dir().or_else(|| {
            let candidate = PathBuf::from("/storage/emulated/0/Music");
            candidate.exists().then_some(candidate)
        })
    }
    #[cfg(not(target_os = "android"))]
    {
        dirs::audio_dir()
    }
}

pub(crate) fn cover_art_filename(id: &str) -> String {
    let bytes = id.as_bytes();
    let has_ext = (bytes.len() >= 4
        && (bytes[bytes.len() - 4..].eq_ignore_ascii_case(b".jpg")
            || bytes[bytes.len() - 4..].eq_ignore_ascii_case(b".png")))
        || (bytes.len() >= 5 && bytes[bytes.len() - 5..].eq_ignore_ascii_case(b".jpeg"));
    if has_ext {
        id.to_string()
    } else {
        format!("{id}.jpg")
    }
}

fn resolve_cover_art_path_in(cover_dir: &Path, id: &str) -> Option<String> {
    let file_name = cover_art_filename(id);
    Some(cover_dir.join(file_name).to_string_lossy().to_string())
}

/// Moves a corrupt database and its sidecars to a unique backup base. Any failure
/// restores the files and aborts recovery so a fresh database never opens next to
/// stale WAL/SHM/journal files.
fn move_corrupt_database_files(
    db_path: &Path,
    rename: &mut impl FnMut(&Path, &Path) -> std::io::Result<()>,
) -> DbResult<PathBuf> {
    let parent = db_path.parent().unwrap_or_else(|| Path::new("."));
    let base_name = db_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(DB_FILE);
    let suffixes = ["-wal", "-shm", "-journal"];
    let mut backup_name = format!("{base_name}.corrupt");
    let mut n = 1;
    while ["", "-wal", "-shm", "-journal"]
        .iter()
        .any(|suffix| fs::symlink_metadata(parent.join(format!("{backup_name}{suffix}"))).is_ok())
    {
        backup_name = format!("{base_name}.corrupt-{n}");
        n += 1;
    }
    let backup = parent.join(&backup_name);
    if let Err(err) = rename(db_path, &backup) {
        log::error!(
            "[Database] Failed to move unusable database '{}' to '{}': {err}",
            db_path.display(),
            backup.display()
        );
        return Err(DbError::Io(err));
    }
    let mut moved: Vec<(PathBuf, PathBuf)> = vec![(db_path.to_path_buf(), backup.clone())];
    let result = (|| -> DbResult<()> {
        for suffix in suffixes {
            let sidecar = parent.join(format!("{base_name}{suffix}"));
            match fs::symlink_metadata(&sidecar) {
                Ok(_) => {}
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => continue,
                Err(err) => return Err(DbError::Io(err)),
            }
            let target = parent.join(format!("{backup_name}{suffix}"));
            if let Err(err) = rename(&sidecar, &target) {
                log::error!(
                    "[Database] Failed to move sidecar '{}' to '{}': {err}",
                    sidecar.display(),
                    target.display()
                );
                return Err(DbError::Message(format!(
                    "Failed to move database sidecar '{}' aside: {err}",
                    sidecar.display()
                )));
            }
            moved.push((sidecar, target));
        }
        for suffix in suffixes {
            let sidecar = parent.join(format!("{base_name}{suffix}"));
            match fs::symlink_metadata(&sidecar) {
                Ok(_) => {
                    return Err(DbError::Message(format!(
                        "Database sidecar '{}' still exists after moving aside",
                        sidecar.display()
                    )))
                }
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                Err(err) => return Err(DbError::Io(err)),
            }
        }
        Ok(())
    })();
    if let Err(err) = result {
        for (from, to) in moved.into_iter().rev() {
            let _ = rename(&to, &from);
        }
        return Err(err);
    }
    Ok(backup)
}

const TRACK_COLUMNS_SQL: &str = "
    t.TrackID,
    COALESCE(t.Path, ''),
    COALESCE(t.FileName, ''),
    COALESCE(t.TrackTitle, ''),
    t.Artists,
    COALESCE(t.AlbumTitle, ''),
    t.AlbumArtists,
    COALESCE(t.AlbumKey, ''),
    t.Genres,
    COALESCE(t.TrackNumber, 0),
    COALESCE(t.TrackCount, 0),
    COALESCE(t.DiscNumber, 0),
    COALESCE(t.DiscCount, 0),
    COALESCE(t.Duration, 0),
    COALESCE(t.Year, 0),
    COALESCE(t.BitRate, 0),
    COALESCE(t.SampleRate, 0),
    COALESCE(t.FileSize, 0),
    COALESCE(t.MimeType, ''),
    COALESCE(t.NewRating, COALESCE(t.Rating, 0) * 2),
    COALESCE(t.Love, 0),
    COALESCE(t.PlayCount, 0),
    COALESCE(t.SkipCount, 0),
    COALESCE(t.DateAdded, 0),
    COALESCE(t.DateLastPlayed, 0),
    COALESCE(t.HasLyrics, 0),
    (SELECT aa.ArtworkID FROM AlbumArtwork aa WHERE aa.AlbumKey = CASE WHEN COALESCE(t.AlbumKey, '') = '' THEN '!track!' || COALESCE(t.SafePath, '') ELSE t.AlbumKey END LIMIT 1),
    t.ReplayGainTrackGain,
    t.ReplayGainTrackPeak,
    t.ReplayGainAlbumGain,
    t.ReplayGainAlbumPeak";

const TRACK_SELECT_SQL: &str = "SELECT
    t.TrackID,
    COALESCE(t.Path, ''),
    COALESCE(t.FileName, ''),
    COALESCE(t.TrackTitle, ''),
    t.Artists,
    COALESCE(t.AlbumTitle, ''),
    t.AlbumArtists,
    COALESCE(t.AlbumKey, ''),
    t.Genres,
    COALESCE(t.TrackNumber, 0),
    COALESCE(t.TrackCount, 0),
    COALESCE(t.DiscNumber, 0),
    COALESCE(t.DiscCount, 0),
    COALESCE(t.Duration, 0),
    COALESCE(t.Year, 0),
    COALESCE(t.BitRate, 0),
    COALESCE(t.SampleRate, 0),
    COALESCE(t.FileSize, 0),
    COALESCE(t.MimeType, ''),
    COALESCE(t.NewRating, COALESCE(t.Rating, 0) * 2),
    COALESCE(t.Love, 0),
    COALESCE(t.PlayCount, 0),
    COALESCE(t.SkipCount, 0),
    COALESCE(t.DateAdded, 0),
    COALESCE(t.DateLastPlayed, 0),
    COALESCE(t.HasLyrics, 0),
    (SELECT aa.ArtworkID FROM AlbumArtwork aa WHERE aa.AlbumKey = CASE WHEN COALESCE(t.AlbumKey, '') = '' THEN '!track!' || COALESCE(t.SafePath, '') ELSE t.AlbumKey END LIMIT 1),
    t.ReplayGainTrackGain,
    t.ReplayGainTrackPeak,
    t.ReplayGainAlbumGain,
    t.ReplayGainAlbumPeak
 FROM Track t";

const ANALYSIS_COLUMNS: &str = "a.AudioHash, a.TrackPath, a.FileSize, a.FileMtime, a.Bpm,
    a.KeyRoot, a.Mode, a.Energy, a.Arousal, a.Valence, a.Instrumentalness,
    a.MoodLabel, a.MoodSource, a.MoodConfidence, a.MoodTagsJson, a.ClapEmbedding,
    a.FeaturesJson, a.Sampled, a.AnalyzerVersion, a.AnalyzedAt";

/// Manages the SQLite `ciacco-v5.db` connection, queries, playlists, EQ overrides,
/// library path allowlist, and `v5-settings.json`.
#[derive(Clone)]
pub struct Database {
    paths: AppPaths,
    conn: Arc<Mutex<Connection>>,
    scan_lock: Arc<Mutex<()>>,
    opened_paths: Arc<Mutex<Vec<String>>>,
}

impl Database {
    /// Opens `<paths.app_data>/ciacco-v5.db` using the platform-supplied `AppPaths`.
    pub fn open_with_paths(paths: &AppPaths) -> DbResult<Self> {
        fs::create_dir_all(&paths.app_data)?;
        let db_path = paths.db_path();
        if let Some(parent) = db_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(&db_path)?;
        initialize_database(&conn)?;
        ensure_plugin_artist_cache_table_if_supported(&conn)?;
        Ok(Self {
            paths: paths.clone(),
            conn: Arc::new(Mutex::new(conn)),
            scan_lock: Arc::new(Mutex::new(())),
            opened_paths: Arc::new(Mutex::new(Vec::new())),
        })
    }

    /// Opens `<app_data_dir>/ciacco-v5.db` with default playlists dir.
    pub fn open_at(app_data_dir: PathBuf) -> DbResult<Self> {
        let playlists_dir = default_playlists_dir(&app_data_dir);
        Self::open_at_with_playlists(app_data_dir, playlists_dir)
    }

    /// Opens `<app_data_dir>/ciacco-v5.db` with an explicit playlists directory.
    pub fn open_at_with_playlists(app_data_dir: PathBuf, playlists_dir: PathBuf) -> DbResult<Self> {
        let paths = AppPaths::from_root(app_data_dir, playlists_dir);
        Self::open_with_paths(&paths)
    }

    /// Only confirmed corruption warrants a fresh database, never a lock or I/O error.
    pub fn open_with_paths_recovering(paths: &AppPaths) -> DbResult<Self> {
        Self::open_with_paths_recovering_with(paths, &mut |from, to| fs::rename(from, to))
    }

    fn open_with_paths_recovering_with(
        paths: &AppPaths,
        rename: &mut impl FnMut(&Path, &Path) -> std::io::Result<()>,
    ) -> DbResult<Self> {
        use rusqlite::ErrorCode::{DatabaseCorrupt, NotADatabase};
        match Self::open_with_paths(paths) {
            Ok(db) => Ok(db),
            Err(DbError::Sqlite(e))
                if matches!(e.sqlite_error_code(), Some(DatabaseCorrupt | NotADatabase)) =>
            {
                let err = DbError::Sqlite(e);
                let db_path = paths.db_path();
                if !db_path.exists() {
                    return Err(err);
                }
                let backup = move_corrupt_database_files(&db_path, rename)?;
                log::error!(
                    "[Database] Database unusable ({err}); moved to '{}' and starting fresh",
                    backup.display()
                );
                Self::open_with_paths(paths)
            }
            Err(err) => Err(err),
        }
    }

    /// Convenience wrapper around [`Self::open_with_paths_recovering`].
    pub fn open_at_recovering(app_data_dir: PathBuf) -> DbResult<Self> {
        let playlists_dir = default_playlists_dir(&app_data_dir);
        let paths = AppPaths::from_root(app_data_dir, playlists_dir);
        Self::open_with_paths_recovering(&paths)
    }

    /// Opens an in-memory SQLite database initialized with the v5 schema.
    pub fn open_in_memory(app_data_dir: PathBuf, playlists_dir: PathBuf) -> DbResult<Self> {
        let paths = AppPaths::from_root(app_data_dir, playlists_dir);
        let conn = Connection::open_in_memory()?;
        initialize_database(&conn)?;
        ensure_plugin_artist_cache_table_if_supported(&conn)?;
        Ok(Self {
            paths,
            conn: Arc::new(Mutex::new(conn)),
            scan_lock: Arc::new(Mutex::new(())),
            opened_paths: Arc::new(Mutex::new(Vec::new())),
        })
    }

    pub fn paths(&self) -> &AppPaths {
        &self.paths
    }

    pub fn app_data_dir(&self) -> &Path {
        &self.paths.app_data
    }

    pub fn playlists_dir(&self) -> &Path {
        &self.paths.playlists
    }

    pub fn custom_playlists_dir(&self) -> PathBuf {
        playlists::custom_playlists_dir(&self.paths.playlists)
    }

    pub fn cover_art_dir(&self) -> PathBuf {
        self.paths.cover_art_dir()
    }

    pub fn artist_art_dir(&self) -> PathBuf {
        self.paths.artist_cache_dir()
    }

    /// Resolves a raw `AlbumArtwork.ArtworkID` into `<cache>/Covers/<ArtworkID>.jpg`.
    pub fn resolve_cover_art_path(&self, raw_id: Option<&str>) -> Option<String> {
        let id = raw_id?.trim();
        if id.is_empty() {
            return None;
        }
        if Path::new(id).is_absolute() {
            return Some(id.to_string());
        }
        let cover_dir = self.cover_art_dir();
        resolve_cover_art_path_in(&cover_dir, id)
    }

    /// Resolves a raw `ArtistArtwork.ArtworkID` into `<cache>/Artists/<ArtworkID>.jpg`.
    pub fn resolve_artist_art_path(&self, raw_id: Option<&str>) -> Option<String> {
        let id = raw_id?.trim();
        if id.is_empty() {
            return None;
        }
        let path = Path::new(id);
        if path.is_absolute() {
            return Some(id.to_string());
        }
        let file_name = cover_art_filename(id);
        Some(
            self.artist_art_dir()
                .join(file_name)
                .to_string_lossy()
                .to_string(),
        )
    }

    /// Registers an exact file path opened by the OS (file association / second launch)
    /// so it may be played without residing inside a configured library folder.
    pub fn allow_opened_path(&self, path: &str) {
        if path.contains('\0') {
            return;
        }
        let key = safe_path(path);
        if key.is_empty() {
            return;
        }
        if let Ok(mut opened) = self.opened_paths.lock() {
            if !opened.iter().any(|existing| existing == &key) {
                opened.push(key);
            }
            if opened.len() > MAX_OPENED_PATHS {
                let excess = opened.len() - MAX_OPENED_PATHS;
                opened.drain(..excess);
            }
        }
    }

    /// Verifies that `path` is inside a configured library folder (or was explicitly
    /// opened via [`Self::allow_opened_path`]), blocking traversal (`..`) and escapes.
    pub fn ensure_library_path(&self, path: &str) -> CoreResult<()> {
        if path.trim().is_empty() || path.contains('\0') {
            return Err(CoreError::InvalidArgument(
                "Empty or invalid track path".into(),
            ));
        }
        let key = safe_path(path);
        if key.is_empty() {
            return Err(CoreError::InvalidArgument("Empty track path".into()));
        }

        let opened_from_os = self
            .opened_paths
            .lock()
            .map(|opened| opened.iter().any(|existing| existing == &key))
            .unwrap_or(false);
        if opened_from_os {
            return Ok(());
        }

        let folders = self.get_folders()?;
        if !folders
            .iter()
            .any(|folder| is_path_under_folder(path, &folder.path))
        {
            return Err(CoreError::UnauthorizedPath(PathBuf::from(path)));
        }

        if let Ok(canon_target) = canonicalize_clean(Path::new(path)) {
            let target_str = canon_target.to_string_lossy();
            let inside_canonical = folders.iter().any(|folder| {
                let folder_canon = canonicalize_clean(Path::new(&folder.path))
                    .unwrap_or_else(|_| PathBuf::from(&folder.path));
                is_path_under_folder(&target_str, &folder_canon.to_string_lossy())
            });
            if !inside_canonical {
                return Err(CoreError::UnauthorizedPath(PathBuf::from(path)));
            }
        }

        Ok(())
    }

    pub(crate) fn lock_conn(&self) -> DbResult<MutexGuard<'_, Connection>> {
        self.conn
            .lock()
            .map_err(|_| DbError::Message("SQLite connection lock poisoned".into()))
    }

    // --- Folders ---

    pub fn get_folders(&self) -> DbResult<Vec<Folder>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT FolderID, COALESCE(Path, ''), COALESCE(ShowInCollection, 1)
             FROM Folder
             ORDER BY Path COLLATE NOCASE ASC",
        )?;
        let folders = stmt
            .query_map([], |row| {
                Ok(Folder {
                    id: col_i64(row, 0)?,
                    path: col_string(row, 1)?,
                    show_in_collection: col_bool(row, 2)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(folders)
    }

    pub fn add_folder(&self, path: &str) -> DbResult<Folder> {
        let trimmed = trim_trailing_path_separators(path);
        if trimmed.is_empty() {
            return Err(DbError::Message("Folder path cannot be empty".into()));
        }
        let sp = safe_path(trimmed);
        let mut conn = self.lock_conn()?;
        // BEGIN IMMEDIATE takes the write lock before the insert so two connections
        // (e.g. parallel one-shot CLIs) cannot both miss and insert the same folder.
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        // The unique index on normalized SafePath turns any remaining race into a
        // no-op; read back the stored row so both callers get the same FolderID.
        let inserted = tx.execute(
            "INSERT OR IGNORE INTO Folder (Path, SafePath, ShowInCollection) VALUES (?1, ?2, 1)",
            params![trimmed, sp],
        )?;
        let mut folder = if inserted == 1 {
            Folder {
                id: tx.last_insert_rowid(),
                path: trimmed.to_string(),
                show_in_collection: true,
            }
        } else {
            tx.query_row(
                "SELECT FolderID, COALESCE(Path, ''), COALESCE(ShowInCollection, 1)
                 FROM Folder
                 WHERE REPLACE(SafePath, '\\', '/') = REPLACE(?1, '\\', '/')
                 ORDER BY FolderID ASC LIMIT 1",
                params![sp],
                |row| {
                    Ok(Folder {
                        id: col_i64(row, 0)?,
                        path: col_string(row, 1)?,
                        show_in_collection: col_bool(row, 2)?,
                    })
                },
            )?
        };
        if !folder.show_in_collection {
            tx.execute(
                "UPDATE Folder SET ShowInCollection = 1 WHERE FolderID = ?1",
                params![folder.id],
            )?;
            folder.show_in_collection = true;
        }
        tx.commit()?;
        Ok(folder)
    }

    pub fn remove_folder(&self, folder_id: i64) -> DbResult<()> {
        let mut conn = self.lock_conn()?;
        let tx = conn.transaction()?;

        let candidate_tracks: Vec<(i64, String, String)> = {
            let mut stmt = tx.prepare(
                "SELECT DISTINCT t.TrackID, COALESCE(t.SafePath, ''), COALESCE(t.AlbumKey, '')
                 FROM Track t
                 INNER JOIN FolderTrack ft ON ft.TrackID = t.TrackID
                 WHERE ft.FolderID = ?1",
            )?;
            let rows = stmt
                .query_map(params![folder_id], |row| {
                    Ok((col_i64(row, 0)?, col_string(row, 1)?, col_string(row, 2)?))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            rows
        };

        tx.execute(
            "DELETE FROM FolderTrack WHERE FolderID = ?1",
            params![folder_id],
        )?;
        tx.execute("DELETE FROM Folder WHERE FolderID = ?1", params![folder_id])?;

        let remaining_folders: Vec<String> = {
            let mut stmt = tx.prepare("SELECT COALESCE(SafePath, '') FROM Folder")?;
            let rows = stmt
                .query_map([], |row| col_string(row, 0))?
                .collect::<Result<Vec<_>, _>>()?;
            rows
        };

        let mut removed_art_keys: HashSet<String> = HashSet::new();
        for (track_id, track_safe_path, album_key) in candidate_tracks {
            let has_other_link: bool = tx
                .query_row(
                    "SELECT 1 FROM FolderTrack WHERE TrackID = ?1 LIMIT 1",
                    params![track_id],
                    |_| Ok(true),
                )
                .optional()?
                .unwrap_or(false);
            if has_other_link {
                continue;
            }
            let under_remaining_folder = remaining_folders
                .iter()
                .any(|folder_sp| is_path_under_folder(&track_safe_path, folder_sp));
            if !under_remaining_folder {
                tx.execute("DELETE FROM Track WHERE TrackID = ?1", params![track_id])?;
                removed_art_keys.insert(if album_key.is_empty() {
                    format!("{PER_TRACK_ART_PREFIX}{track_safe_path}")
                } else {
                    album_key
                });
            }
        }

        let stale_cover_paths =
            self.prune_orphan_album_artwork(&tx, &removed_art_keys, &|| Ok(()))?;
        tx.commit()?;
        for cover_path in stale_cover_paths {
            let _ = fs::remove_file(cover_path);
        }
        Ok(())
    }

    // --- Tracks ---

    pub fn get_tracks(&self, search: Option<&str>) -> DbResult<Vec<Track>> {
        let conn = self.lock_conn()?;
        let sql = format!(
            "{TRACK_SELECT_SQL}
             WHERE (t.IndexingSuccess IS NULL OR t.IndexingSuccess = 1)
             ORDER BY COALESCE(t.AlbumTitle, '') COLLATE NOCASE ASC,
                      COALESCE(t.DiscNumber, 0) ASC,
                      COALESCE(t.TrackNumber, 0) ASC,
                      COALESCE(t.TrackTitle, '') COLLATE NOCASE ASC"
        );
        let mut stmt = conn.prepare(&sql)?;
        let cover_dir = self.cover_art_dir();

        let mut tracks: Vec<Track> = stmt
            .query_map([], |row| self.map_track_row_with_dir(row, &cover_dir))?
            .collect::<Result<Vec<_>, _>>()?;

        if let Some(query) = normalize_search(search) {
            tracks.retain(|t| track_matches_query(t, &query));
        }

        Ok(tracks)
    }

    pub fn search_tracks(&self, query: &str) -> DbResult<Vec<Track>> {
        self.get_tracks(Some(query))
    }

    pub fn count_tracks(&self) -> DbResult<u64> {
        let conn = self.lock_conn()?;
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM Track t
             WHERE (t.IndexingSuccess IS NULL OR t.IndexingSuccess = 1)",
            [],
            |row| row.get(0),
        )?;
        Ok(count as u64)
    }

    pub fn count_mood_tracks(&self) -> DbResult<u64> {
        let conn = self.lock_conn()?;
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM TrackAnalysis WHERE TRIM(MoodLabel) <> ''",
            [],
            |row| row.get(0),
        )?;
        Ok(count as u64)
    }

    pub fn get_track_by_id(&self, track_id: i64) -> DbResult<Option<Track>> {
        let conn = self.lock_conn()?;
        let sql = format!("{TRACK_SELECT_SQL} WHERE t.TrackID = ?1");
        let track = conn
            .query_row(&sql, params![track_id], |row| self.map_track_row(row))
            .optional()?;
        Ok(track)
    }

    /// Loads tracks for the given IDs in chunked `IN` queries under a single
    /// connection lock. Duplicate input IDs are deduplicated for querying.
    pub fn get_tracks_by_ids(&self, ids: &[i64]) -> DbResult<HashMap<i64, Track>> {
        let mut tracks = HashMap::new();
        if ids.is_empty() {
            return Ok(tracks);
        }
        let mut seen = HashSet::with_capacity(ids.len());
        let unique_ids: Vec<i64> = ids.iter().copied().filter(|id| seen.insert(*id)).collect();
        let conn = self.lock_conn()?;
        let cover_dir = self.cover_art_dir();
        const TRACK_ID_CHUNK_SIZE: usize = 500;
        for chunk in unique_ids.chunks(TRACK_ID_CHUNK_SIZE) {
            let placeholders = vec!["?"; chunk.len()].join(",");
            let sql = format!("{TRACK_SELECT_SQL} WHERE t.TrackID IN ({placeholders})");
            let mut stmt = conn.prepare(&sql)?;
            for row in stmt.query_map(rusqlite::params_from_iter(chunk.iter().copied()), |row| {
                self.map_track_row_with_dir(row, &cover_dir)
            })? {
                let track = row?;
                tracks.insert(track.id, track);
            }
        }
        Ok(tracks)
    }

    pub fn get_track_by_path(&self, path: &str) -> DbResult<Option<Track>> {
        let sp = safe_path(path);
        let conn = self.lock_conn()?;
        let sql = format!("{TRACK_SELECT_SQL} WHERE t.SafePath = ?1");
        let track = conn
            .query_row(&sql, params![sp], |row| self.map_track_row(row))
            .optional()?;
        Ok(track)
    }

    pub fn get_track_by_audio_hash(&self, hash: &str) -> DbResult<Option<Track>> {
        if hash.trim().is_empty() {
            return Ok(None);
        }
        let conn = self.lock_conn()?;
        let sql = format!(
            "{TRACK_SELECT_SQL} WHERE t.AudioHash = ?1
            AND (t.IndexingSuccess IS NULL OR t.IndexingSuccess = 1)
            ORDER BY t.TrackID LIMIT 1"
        );
        Ok(conn
            .query_row(&sql, params![hash], |row| self.map_track_row(row))
            .optional()?)
    }

    pub fn get_audio_hash(&self, track_id: i64) -> DbResult<Option<String>> {
        let conn = self.lock_conn()?;
        let hash = conn
            .query_row(
                "SELECT AudioHash FROM Track WHERE TrackID = ?1",
                params![track_id],
                |row| col_opt_string(row, 0),
            )
            .optional()?
            .flatten()
            .filter(|hash| !hash.is_empty());
        Ok(hash)
    }

    pub fn set_has_lyrics(&self, track_id: i64, has_lyrics: bool) -> DbResult<()> {
        let conn = self.lock_conn()?;
        conn.execute(
            "UPDATE Track SET HasLyrics = ?1 WHERE TrackID = ?2",
            params![if has_lyrics { 1 } else { 0 }, track_id],
        )?;
        Ok(())
    }

    pub fn get_app_lyrics(&self, audio_hash: &str) -> DbResult<Option<StoredLyrics>> {
        let conn = self.lock_conn()?;
        Ok(conn
            .query_row(
                "SELECT Lrc, Source FROM Lyrics WHERE AudioHash = ?1",
                params![audio_hash],
                |row| {
                    Ok(StoredLyrics {
                        lrc: col_string(row, 0)?,
                        source: col_string(row, 1)?,
                    })
                },
            )
            .optional()?)
    }

    pub fn save_app_lyrics(
        &self,
        audio_hash: &str,
        track_path: &str,
        lrc: &str,
        source: &str,
    ) -> DbResult<()> {
        let mut conn = self.lock_conn()?;
        let tx = conn.transaction()?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS LyricsPrevious (
            AudioHash TEXT PRIMARY KEY, Lrc TEXT NOT NULL, Source TEXT NOT NULL
        );",
        )?;
        tx.execute(
            "INSERT INTO LyricsPrevious (AudioHash, Lrc, Source)
             SELECT AudioHash, Lrc, Source FROM Lyrics WHERE AudioHash = ?1 AND Lrc <> ?2
             ON CONFLICT(AudioHash) DO UPDATE SET Lrc = excluded.Lrc, Source = excluded.Source",
            params![audio_hash, lrc],
        )?;
        tx.execute(
            "INSERT INTO Lyrics (AudioHash, TrackPath, Lrc, Source, UpdatedAt)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(AudioHash) DO UPDATE SET
                 TrackPath = excluded.TrackPath,
                 Lrc = excluded.Lrc,
                 Source = excluded.Source,
                 UpdatedAt = excluded.UpdatedAt",
            params![audio_hash, safe_path(track_path), lrc, source, now_millis()],
        )?;
        Self::bump_lyrics_version_epoch(&tx, audio_hash)?;
        tx.commit()?;
        Ok(())
    }

    pub fn get_previous_app_lyrics(&self, audio_hash: &str) -> DbResult<Option<StoredLyrics>> {
        let conn = self.lock_conn()?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS LyricsPrevious (
                AudioHash TEXT PRIMARY KEY, Lrc TEXT NOT NULL, Source TEXT NOT NULL
            );",
        )?;
        Ok(conn
            .query_row(
                "SELECT Lrc, Source FROM LyricsPrevious WHERE AudioHash = ?1",
                params![audio_hash],
                |row| {
                    Ok(StoredLyrics {
                        lrc: col_string(row, 0)?,
                        source: col_string(row, 1)?,
                    })
                },
            )
            .optional()?)
    }

    /// Swaps the active lyric with its last saved version so a mistaken
    /// automatic replacement can be undone without touching audio files.
    pub fn restore_previous_app_lyrics(
        &self,
        audio_hash: &str,
        track_path: &str,
    ) -> DbResult<Option<StoredLyrics>> {
        let mut conn = self.lock_conn()?;
        let tx = conn.transaction()?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS LyricsPrevious (
                AudioHash TEXT PRIMARY KEY, Lrc TEXT NOT NULL, Source TEXT NOT NULL
            );",
        )?;
        let previous = tx
            .query_row(
                "SELECT Lrc, Source FROM LyricsPrevious WHERE AudioHash = ?1",
                params![audio_hash],
                |row| {
                    Ok(StoredLyrics {
                        lrc: col_string(row, 0)?,
                        source: col_string(row, 1)?,
                    })
                },
            )
            .optional()?;
        let Some(previous) = previous else {
            tx.commit()?;
            return Ok(None);
        };
        if let Some(current) = tx
            .query_row(
                "SELECT Lrc, Source FROM Lyrics WHERE AudioHash = ?1",
                params![audio_hash],
                |row| {
                    Ok(StoredLyrics {
                        lrc: col_string(row, 0)?,
                        source: col_string(row, 1)?,
                    })
                },
            )
            .optional()?
        {
            tx.execute(
                "INSERT INTO LyricsPrevious (AudioHash, Lrc, Source)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(AudioHash) DO UPDATE SET
                     Lrc = excluded.Lrc, Source = excluded.Source",
                params![audio_hash, current.lrc, current.source],
            )?;
        }
        tx.execute(
            "INSERT INTO Lyrics (AudioHash, TrackPath, Lrc, Source, UpdatedAt)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(AudioHash) DO UPDATE SET
                 TrackPath = excluded.TrackPath,
                 Lrc = excluded.Lrc,
                 Source = excluded.Source,
                 UpdatedAt = excluded.UpdatedAt",
            params![
                audio_hash,
                safe_path(track_path),
                previous.lrc,
                previous.source,
                now_millis()
            ],
        )?;
        Self::bump_lyrics_version_epoch(&tx, audio_hash)?;
        tx.commit()?;
        Ok(Some(previous))
    }

    fn bump_lyrics_version_epoch(tx: &rusqlite::Transaction<'_>, audio_hash: &str) -> DbResult<()> {
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS LyricsVersionEpoch (
                AudioHash TEXT PRIMARY KEY, Epoch INTEGER NOT NULL
            );",
        )?;
        tx.execute(
            "INSERT INTO LyricsVersionEpoch (AudioHash, Epoch) VALUES (?1, 1)
             ON CONFLICT(AudioHash) DO UPDATE SET Epoch = Epoch + 1",
            params![audio_hash],
        )?;
        Ok(())
    }

    /// Monotonic counter of lyric writes/swaps per audio identity. Opaque
    /// restoration consents are bound to it so an old confirmation cannot be
    /// replayed after versions returned to a previously seen arrangement.
    pub fn lyrics_version_epoch(&self, audio_hash: &str) -> DbResult<u64> {
        let conn = self.lock_conn()?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS LyricsVersionEpoch (
                AudioHash TEXT PRIMARY KEY, Epoch INTEGER NOT NULL
            );",
        )?;
        let epoch: i64 = conn
            .query_row(
                "SELECT Epoch FROM LyricsVersionEpoch WHERE AudioHash = ?1",
                params![audio_hash],
                |row| row.get(0),
            )
            .optional()?
            .unwrap_or(0);
        Ok(epoch.max(0) as u64)
    }

    pub fn delete_app_lyrics(&self, audio_hash: &str) -> DbResult<()> {
        let conn = self.lock_conn()?;
        conn.execute(
            "DELETE FROM Lyrics WHERE AudioHash = ?1",
            params![audio_hash],
        )?;
        Ok(())
    }

    /// Remote caches must not replace newer studio edits or local generation,
    /// even if they were saved between the lookup and the cache write.
    pub(crate) fn cache_lrclib_lyrics(
        &self,
        audio_hash: &str,
        track_path: &str,
        lrc: &str,
    ) -> DbResult<bool> {
        let conn = self.lock_conn()?;
        let changed = conn.execute(
            "INSERT INTO Lyrics (AudioHash, TrackPath, Lrc, Source, UpdatedAt)
             VALUES (?1, ?2, ?3, 'lrclib', ?4)
             ON CONFLICT(AudioHash) DO UPDATE SET
                 TrackPath = excluded.TrackPath,
                 Lrc = excluded.Lrc,
                 UpdatedAt = excluded.UpdatedAt
             WHERE Lyrics.Source = 'lrclib'",
            params![audio_hash, safe_path(track_path), lrc, now_millis()],
        )?;
        Ok(changed > 0)
    }

    pub fn get_lyrics_by_hash(&self, audio_hash: &str) -> DbResult<Option<StoredLyrics>> {
        self.get_app_lyrics(audio_hash)
    }

    pub fn save_lyrics_by_hash(
        &self,
        audio_hash: &str,
        track_path: &str,
        lrc: &str,
        source: &str,
    ) -> DbResult<()> {
        self.save_app_lyrics(audio_hash, track_path, lrc, source)
    }

    /// Fills `AudioHash` for rows missing a hash, one bounded batch at a time.
    /// Hashing happens outside the connection lock so playback stats and the
    /// indexer keep writing. Unreadable files get `''` so they are not retried
    /// until the next scan rewrites the row.
    pub fn backfill_audio_hashes(&self) -> DbResult<usize> {
        const BATCH: i64 = 32;
        let mut filled = 0usize;
        loop {
            let batch: Vec<(i64, String)> = {
                let conn = self.lock_conn()?;
                let mut stmt = conn.prepare(
                    "SELECT TrackID, Path FROM Track
                     WHERE AudioHash IS NULL AND COALESCE(Path, '') <> ''
                     ORDER BY TrackID LIMIT ?1",
                )?;
                let rows = stmt.query_map(params![BATCH], |row| {
                    Ok((col_i64(row, 0)?, col_string(row, 1)?))
                })?;
                rows.collect::<Result<Vec<_>, _>>()?
            };
            if batch.is_empty() {
                break;
            }
            for (track_id, path) in batch {
                let hash = audio_hash_for_path(Path::new(&path));
                let conn = self.lock_conn()?;
                match hash {
                    Some(hash) => {
                        filled += conn.execute(
                            "UPDATE Track SET AudioHash = ?1,
                                HasLyrics = CASE
                                    WHEN COALESCE(HasLyrics, 0) = 1
                                      OR EXISTS (SELECT 1 FROM Lyrics WHERE AudioHash = ?1)
                                    THEN 1 ELSE 0 END
                             WHERE TrackID = ?2 AND (AudioHash IS NULL OR AudioHash = '')",
                            params![hash, track_id],
                        )?;
                    }
                    None => {
                        conn.execute(
                            "UPDATE Track SET AudioHash = ''
                             WHERE TrackID = ?1 AND (AudioHash IS NULL OR AudioHash = '')",
                            params![track_id],
                        )?;
                    }
                }
            }
        }
        Ok(filled)
    }

    pub fn set_audio_hash(&self, track_id: i64, audio_hash: &str) -> DbResult<()> {
        let conn = self.lock_conn()?;
        conn.execute(
            "UPDATE Track SET AudioHash = ?1 WHERE TrackID = ?2",
            params![audio_hash, track_id],
        )?;
        Ok(())
    }

    // --- Track Analysis & CLAP Embeddings ---

    pub fn save_track_analysis(&self, analysis: &TrackAnalysis) -> DbResult<()> {
        let tags_json = serde_json::to_string(&analysis.tags).unwrap_or_else(|_| "[]".into());
        let clap_blob = encode_f32_blob(&analysis.clap_embedding);
        let features = serde_json::to_string(&analysis.features).unwrap_or_else(|_| "{}".into());
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO TrackAnalysis (
                 AudioHash, TrackPath, FileSize, FileMtime, Bpm, KeyRoot, Mode,
                 Energy, Arousal, Valence, Instrumentalness,
                 MoodLabel, MoodSource, MoodConfidence, MoodTagsJson, ClapEmbedding,
                 FeaturesJson, Sampled, AnalyzerVersion, AnalyzedAt
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)
             ON CONFLICT(AudioHash) DO UPDATE SET
                 TrackPath = excluded.TrackPath,
                 FileSize = excluded.FileSize,
                 FileMtime = excluded.FileMtime,
                 Bpm = excluded.Bpm,
                 KeyRoot = excluded.KeyRoot,
                 Mode = excluded.Mode,
                 Energy = excluded.Energy,
                 Arousal = excluded.Arousal,
                 Valence = excluded.Valence,
                 Instrumentalness = excluded.Instrumentalness,
                 MoodLabel = excluded.MoodLabel,
                 MoodSource = excluded.MoodSource,
                 MoodConfidence = excluded.MoodConfidence,
                 MoodTagsJson = excluded.MoodTagsJson,
                 ClapEmbedding = excluded.ClapEmbedding,
                 FeaturesJson = excluded.FeaturesJson,
                 Sampled = excluded.Sampled,
                 AnalyzerVersion = excluded.AnalyzerVersion,
                 AnalyzedAt = excluded.AnalyzedAt",
            params![
                analysis.audio_hash,
                analysis.track_path,
                analysis.file_size,
                analysis.file_mtime,
                analysis.bpm as f64,
                analysis.key_root as i64,
                analysis.mode,
                analysis.energy as f64,
                analysis.arousal as f64,
                analysis.valence as f64,
                analysis.instrumentalness as f64,
                analysis.mood_label,
                analysis.mood_source,
                analysis.mood_confidence as f64,
                tags_json,
                clap_blob,
                features,
                if analysis.sampled { 1 } else { 0 },
                analysis.analyzer_version as i64,
                analysis.analyzed_at,
            ],
        )?;
        Ok(())
    }

    pub fn get_track_analysis(&self, audio_hash: &str) -> DbResult<Option<TrackAnalysis>> {
        let conn = self.lock_conn()?;
        let sql = format!("SELECT {ANALYSIS_COLUMNS} FROM TrackAnalysis a WHERE a.AudioHash = ?1");
        Ok(conn
            .query_row(&sql, params![audio_hash], |row| map_analysis_row(row, 0))
            .optional()?)
    }

    pub fn get_all_analyses_with_tracks(&self) -> DbResult<Vec<(Track, TrackAnalysis)>> {
        let conn = self.lock_conn()?;
        let sql = format!(
            "SELECT {TRACK_COLUMNS_SQL}, {ANALYSIS_COLUMNS}
             FROM Track t
             INNER JOIN TrackAnalysis a ON a.AudioHash = t.AudioHash
             WHERE COALESCE(t.IndexingSuccess, 1) = 1
               AND COALESCE(t.AudioHash, '') <> ''
             ORDER BY COALESCE(t.AlbumTitle, '') COLLATE NOCASE ASC,
                      COALESCE(t.DiscNumber, 0) ASC,
                      COALESCE(t.TrackNumber, 0) ASC,
                      COALESCE(t.TrackTitle, '') COLLATE NOCASE ASC"
        );
        let mut stmt = conn.prepare(&sql)?;
        let cover_dir = self.cover_art_dir();
        let rows = stmt.query_map([], |row| {
            Ok((
                self.map_track_row_with_dir(row, &cover_dir)?,
                map_analysis_row(row, 31)?,
            ))
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    fn analyses_by_track_id(&self) -> DbResult<HashMap<i64, TrackAnalysis>> {
        let conn = self.lock_conn()?;
        let sql = format!(
            "SELECT t.TrackID, {ANALYSIS_COLUMNS}
             FROM TrackAnalysis a
             JOIN Track t ON t.AudioHash = a.AudioHash
             WHERE COALESCE(t.IndexingSuccess, 1) = 1"
        );
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map([], |row| Ok((col_i64(row, 0)?, map_analysis_row(row, 1)?)))?;
        let mut analyses = HashMap::new();
        for row in rows {
            let (track_id, analysis) = row?;
            analyses.insert(track_id, analysis);
        }
        Ok(analyses)
    }

    /// Ranks the library against one track: CLAP and DSP features when both have an
    /// analysis, plus metadata and the user's own usage signals.
    pub fn find_similar_tracks(&self, track_id: i64, limit: usize) -> DbResult<Vec<SimilarTrack>> {
        let Some(target) = self.get_track_by_id(track_id)? else {
            return Ok(Vec::new());
        };
        let tracks = self.get_tracks(None)?;
        let analyses = self.analyses_by_track_id()?;
        let target_analysis = analyses.get(&track_id);
        let mut scored: Vec<SimilarTrack> = tracks
            .into_iter()
            .filter(|track| track.id != track_id)
            .map(|track| {
                let score =
                    similarity_score(&target, target_analysis, &track, analyses.get(&track.id));
                SimilarTrack { track, score }
            })
            .collect();
        scored.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then_with(|| a.track.id.cmp(&b.track.id))
        });
        scored.truncate(limit.clamp(1, 200));
        Ok(scored)
    }

    /// Ranks local library tracks as automatic radio candidates after `track_id`.
    /// Uses audio analysis (when available), artist/genre/album/year similarity,
    /// and prefers least recently played tracks within the same affinity tier.
    pub fn local_station_candidates(&self, track_id: i64, limit: usize) -> DbResult<Vec<Track>> {
        let Some(target) = self.get_track_by_id(track_id)? else {
            return Ok(Vec::new());
        };
        let tracks = self.get_tracks(None)?;
        let analyses = self.analyses_by_track_id()?;
        let target_analysis = analyses.get(&track_id);
        let mut scored: Vec<(Track, f32)> = tracks
            .into_iter()
            .filter(|track| {
                track.id > 0
                    && track.id != track_id
                    && !track.path.is_empty()
                    && !track.path.contains("://")
            })
            .map(|track| {
                let score =
                    similarity_score(&target, target_analysis, &track, analyses.get(&track.id));
                (track, score)
            })
            .collect();
        scored.sort_by(|(a_track, a_score), (b_track, b_score)| {
            let a_bucket = (*a_score * 20.0).round() as i32;
            let b_bucket = (*b_score * 20.0).round() as i32;
            b_bucket
                .cmp(&a_bucket)
                .then_with(|| a_track.date_last_played.cmp(&b_track.date_last_played))
                .then_with(|| b_score.total_cmp(a_score))
                .then_with(|| a_track.id.cmp(&b_track.id))
        });
        scored.truncate(limit.clamp(1, 200));
        Ok(scored.into_iter().map(|(track, _)| track).collect())
    }

    // --- Per-Device EQ Profiles & Per-Track EQ Overrides ---

    pub fn get_device_eq_profile(&self, device_name: &str) -> DbResult<Option<EqSettings>> {
        self.get_eq_json(
            "SELECT SettingsJson FROM EqDeviceProfile WHERE DeviceName = ?1",
            device_name,
        )
    }

    pub fn save_device_eq_profile(&self, device_name: &str, settings: &EqSettings) -> DbResult<()> {
        if device_name.trim().is_empty() {
            return Err(DbError::Message("Device name cannot be empty".into()));
        }
        self.save_eq_json(
            "INSERT INTO EqDeviceProfile (DeviceName, SettingsJson, UpdatedAt)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(DeviceName) DO UPDATE SET
                 SettingsJson = excluded.SettingsJson,
                 UpdatedAt = excluded.UpdatedAt",
            device_name.trim(),
            settings,
        )
    }

    pub fn get_track_eq_override(&self, audio_hash: &str) -> DbResult<Option<EqSettings>> {
        self.get_eq_json(
            "SELECT SettingsJson FROM TrackEqOverride WHERE AudioHash = ?1",
            audio_hash,
        )
    }

    pub fn save_track_eq_override(&self, audio_hash: &str, settings: &EqSettings) -> DbResult<()> {
        if audio_hash.trim().is_empty() {
            return Err(DbError::Message("Audio hash cannot be empty".into()));
        }
        self.save_eq_json(
            "INSERT INTO TrackEqOverride (AudioHash, SettingsJson, UpdatedAt)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(AudioHash) DO UPDATE SET
                 SettingsJson = excluded.SettingsJson,
                 UpdatedAt = excluded.UpdatedAt",
            audio_hash.trim(),
            settings,
        )
    }

    pub fn delete_track_eq_override(&self, audio_hash: &str) -> DbResult<()> {
        if audio_hash.trim().is_empty() {
            return Err(DbError::Message("Audio hash cannot be empty".into()));
        }
        self.lock_conn()?.execute(
            "DELETE FROM TrackEqOverride WHERE AudioHash = ?1",
            params![audio_hash.trim()],
        )?;
        Ok(())
    }

    pub fn get_plugin_state(&self, plugin_id: &str) -> DbResult<Option<PluginStateRow>> {
        let id = plugin_id.trim();
        if id.is_empty() {
            return Ok(None);
        }
        let conn = self.lock_conn()?;
        conn.query_row(
            "SELECT PluginID, Enabled, ConfigJson, InstalledAt
             FROM PluginState WHERE PluginID = ?1",
            params![id],
            |row| {
                Ok(PluginStateRow {
                    plugin_id: col_string(row, 0)?,
                    enabled: col_bool(row, 1)?,
                    config_json: col_string(row, 2)?,
                    installed_at: col_i64(row, 3)?,
                })
            },
        )
        .optional()
        .map_err(DbError::from)
    }

    pub fn list_plugin_states(&self) -> DbResult<Vec<PluginStateRow>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT PluginID, Enabled, ConfigJson, InstalledAt
             FROM PluginState ORDER BY PluginID",
        )?;
        let rows = stmt
            .query_map([], |row| {
                Ok(PluginStateRow {
                    plugin_id: col_string(row, 0)?,
                    enabled: col_bool(row, 1)?,
                    config_json: col_string(row, 2)?,
                    installed_at: col_i64(row, 3)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn upsert_plugin_state(
        &self,
        plugin_id: &str,
        enabled: bool,
        config_json: &str,
    ) -> DbResult<()> {
        let id = plugin_id.trim();
        if id.is_empty() {
            return Err(DbError::Message("Plugin ID cannot be empty".into()));
        }
        let now = now_millis();
        self.lock_conn()?.execute(
            "INSERT INTO PluginState (PluginID, Enabled, ConfigJson, InstalledAt)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(PluginID) DO UPDATE SET
                 Enabled = excluded.Enabled,
                 ConfigJson = excluded.ConfigJson",
            params![id, i32::from(enabled), config_json, now],
        )?;
        Ok(())
    }

    pub fn delete_plugin_state(&self, plugin_id: &str) -> DbResult<()> {
        let id = plugin_id.trim();
        if id.is_empty() {
            return Ok(());
        }
        self.lock_conn()?
            .execute("DELETE FROM PluginState WHERE PluginID = ?1", params![id])?;
        Ok(())
    }

    pub fn get_cached_artist_enrichment(
        &self,
        artist_key: &str,
    ) -> DbResult<Option<PluginArtistCacheRow>> {
        let key = artist_key.trim();
        if key.is_empty() {
            return Ok(None);
        }
        let conn = self.lock_conn()?;
        if !ensure_plugin_artist_cache_table_if_supported(&conn)? {
            return Ok(None);
        }
        conn.query_row(
            "SELECT artist_key, plugin_id, remote_id, display_name, artwork_url,
                    description, subscriber_count, albums_json, tracks_json,
                    playlists_json, similar_artists_json, fetched_at
             FROM plugin_artist_cache
             WHERE artist_key = ?1
             ORDER BY fetched_at DESC, rowid DESC
             LIMIT 1",
            params![key],
            |row| {
                let raw_artwork = col_string(row, 4)?;
                let artwork_url = validate_cached_artwork_url(&raw_artwork).unwrap_or_default();
                let subscriber_count: Option<i64> = row.get(6)?;
                Ok(PluginArtistCacheRow {
                    artist_key: col_string(row, 0)?,
                    plugin_id: col_string(row, 1)?,
                    remote_id: col_string(row, 2)?,
                    display_name: col_string(row, 3)?,
                    artwork_url,
                    description: col_string(row, 5)?,
                    subscriber_count: subscriber_count.filter(|&v| v > 0).map(|v| v as u64),
                    albums_json: col_string(row, 7)?,
                    tracks_json: col_string(row, 8)?,
                    playlists_json: col_string(row, 9)?,
                    similar_artists_json: col_string(row, 10)?,
                    fetched_at: col_i64(row, 11)?,
                })
            },
        )
        .optional()
        .map_err(DbError::from)
    }

    pub fn upsert_artist_enrichment(&self, row: &PluginArtistCacheRow) -> DbResult<()> {
        let key = row.artist_key.trim();
        let plugin_id = row.plugin_id.trim();
        if key.is_empty() {
            return Err(DbError::Message("Artist key cannot be empty".into()));
        }
        if plugin_id.is_empty() {
            return Err(DbError::Message("Plugin ID cannot be empty".into()));
        }
        let artwork_url = validate_cached_artwork_url(&row.artwork_url).unwrap_or_default();
        let fetched_at = if row.fetched_at > 0 {
            row.fetched_at
        } else {
            now_secs()
        };
        let subscriber_count = row
            .subscriber_count
            .filter(|&v| v > 0)
            .map(|v| v.min(i64::MAX as u64) as i64);
        let albums_json = if row.albums_json.trim().is_empty() {
            "[]"
        } else {
            row.albums_json.as_str()
        };
        let tracks_json = if row.tracks_json.trim().is_empty() {
            "[]"
        } else {
            row.tracks_json.as_str()
        };
        let playlists_json = if row.playlists_json.trim().is_empty() {
            "[]"
        } else {
            row.playlists_json.as_str()
        };
        let similar_artists_json = if row.similar_artists_json.trim().is_empty() {
            "[]"
        } else {
            row.similar_artists_json.as_str()
        };
        let conn = self.lock_conn()?;
        if !ensure_plugin_artist_cache_table_if_supported(&conn)? {
            return Err(DbError::Message(
                "Artist cache is unavailable for this database schema".into(),
            ));
        }
        conn.execute(
            "INSERT INTO plugin_artist_cache (
                 artist_key, plugin_id, remote_id, display_name, artwork_url,
                 description, subscriber_count, albums_json, tracks_json,
                 playlists_json, similar_artists_json, fetched_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT(artist_key, plugin_id) DO UPDATE SET
                 remote_id = excluded.remote_id,
                 display_name = excluded.display_name,
                 artwork_url = excluded.artwork_url,
                 description = excluded.description,
                 subscriber_count = excluded.subscriber_count,
                 albums_json = excluded.albums_json,
                 tracks_json = excluded.tracks_json,
                 playlists_json = excluded.playlists_json,
                 similar_artists_json = excluded.similar_artists_json,
                 fetched_at = excluded.fetched_at",
            params![
                key,
                plugin_id,
                row.remote_id.trim(),
                row.display_name.trim(),
                artwork_url,
                row.description.trim(),
                subscriber_count,
                albums_json,
                tracks_json,
                playlists_json,
                similar_artists_json,
                fetched_at,
            ],
        )?;
        Ok(())
    }

    pub fn list_cached_artist_photos(&self) -> DbResult<BTreeMap<String, String>> {
        let conn = self.lock_conn()?;
        if !ensure_plugin_artist_cache_table_if_supported(&conn)? {
            return Ok(BTreeMap::new());
        }
        let mut stmt = conn.prepare(
            "SELECT artist_key, artwork_url
             FROM plugin_artist_cache
             WHERE artwork_url <> ''
             ORDER BY fetched_at ASC, rowid ASC",
        )?;
        let mut map = BTreeMap::new();
        let rows = stmt.query_map([], |row| Ok((col_string(row, 0)?, col_string(row, 1)?)))?;
        for row in rows {
            let (key, raw_url) = row?;
            if let Some(url) = validate_cached_artwork_url(&raw_url) {
                map.insert(key, url);
            }
        }
        Ok(map)
    }

    pub fn prune_stale_artist_enrichment(&self, max_entries: usize) -> DbResult<usize> {
        let conn = self.lock_conn()?;
        if !ensure_plugin_artist_cache_table_if_supported(&conn)? {
            return Ok(0);
        }
        if max_entries == 0 {
            return Ok(conn.execute("DELETE FROM plugin_artist_cache", [])?);
        }
        let deleted = conn.execute(
            "DELETE FROM plugin_artist_cache
             WHERE rowid NOT IN (
                 SELECT rowid FROM plugin_artist_cache
                 ORDER BY fetched_at DESC, rowid DESC
                 LIMIT ?1
             )",
            params![max_entries.min(i64::MAX as usize) as i64],
        )?;
        Ok(deleted)
    }

    pub fn set_recommendation_exclusion(
        &self,
        kind: &str,
        provider: &str,
        target: &str,
        credit: &str,
        excluded: bool,
    ) -> DbResult<bool> {
        let conn = self.lock_conn()?;
        let changed = if excluded {
            conn.execute(
                "INSERT INTO RecommendationExclusion (Kind, Provider, Target, Credit)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (Kind, Provider, Target) DO UPDATE SET Credit = excluded.Credit
                 WHERE RecommendationExclusion.Credit <> excluded.Credit",
                params![kind, provider, target, credit],
            )?
        } else {
            conn.execute(
                "DELETE FROM RecommendationExclusion WHERE Kind = ?1 AND Provider = ?2 AND Target = ?3",
                params![kind, provider, target],
            )?
        };
        Ok(changed > 0)
    }

    pub fn recommendation_excluded(
        &self,
        kind: &str,
        provider: &str,
        target: &str,
    ) -> DbResult<bool> {
        Ok(self.lock_conn()?.query_row(
            "SELECT EXISTS(SELECT 1 FROM RecommendationExclusion
                           WHERE Kind = ?1 AND Provider = ?2 AND Target = ?3)",
            params![kind, provider, target],
            |row| row.get(0),
        )?)
    }

    /// Only the matching data for a source; source and target remain case-sensitive.
    pub fn recommendation_exclusions(
        &self,
        provider: &str,
    ) -> DbResult<(HashSet<String>, HashSet<String>)> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT Kind, Target, Credit FROM RecommendationExclusion WHERE Provider = ?1",
        )?;
        let rows = stmt.query_map([provider], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;
        let (mut tracks, mut artists) = (HashSet::new(), HashSet::new());
        for row in rows {
            let (kind, target, credit) = row?;
            if kind == "track" {
                tracks.insert(target);
            } else {
                artists.insert(credit);
            }
        }
        Ok((tracks, artists))
    }

    pub fn set_plugin_track_reaction(
        &self,
        plugin_id: &str,
        remote_id: &str,
        reaction: PluginTrackReaction,
    ) -> DbResult<bool> {
        self.write_track_reaction(plugin_id, remote_id, reaction, None)
            .map(|write| write.reaction_changed)
    }

    pub fn plugin_track_reactions(
        &self,
        plugin_id: &str,
        remote_ids: &[&str],
    ) -> DbResult<HashMap<String, PluginTrackReaction>> {
        let mut reactions = HashMap::new();
        if remote_ids.is_empty() {
            return Ok(reactions);
        }
        let conn = self.lock_conn()?;
        for ids in remote_ids.chunks(256) {
            let placeholders = vec!["?"; ids.len()].join(",");
            let sql = format!(
                "SELECT RemoteID, Reaction FROM PluginTrackReaction
                 WHERE PluginID = ? AND RemoteID IN ({placeholders})"
            );
            let mut stmt = conn.prepare(&sql)?;
            let values = std::iter::once(plugin_id).chain(ids.iter().copied());
            for row in stmt.query_map(rusqlite::params_from_iter(values), |row| {
                let reaction = if row.get::<_, i32>(1)? == 1 {
                    PluginTrackReaction::Like
                } else {
                    PluginTrackReaction::Dislike
                };
                Ok((row.get(0)?, reaction))
            })? {
                let (id, reaction) = row?;
                reactions.insert(id, reaction);
            }
        }
        Ok(reactions)
    }

    /// Returns provider URIs mapped to an indexed local track, newest first.
    pub fn plugin_uris_for_local_track(&self, local_track_id: i64) -> DbResult<Vec<String>> {
        if local_track_id <= 0 {
            return Ok(Vec::new());
        }
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare_cached(
            "SELECT c.PluginUri FROM PluginDownloadedCopy c
             JOIN Track t ON t.TrackID=c.TrackID AND t.Path=c.FilePath COLLATE BINARY
             JOIN PluginTrackMap m ON m.PluginUri=c.PluginUri
             WHERE c.TrackID=?1 AND COALESCE(t.IndexingSuccess,1)=1
             ORDER BY m.UpdatedAt DESC, c.PluginUri ASC
             LIMIT 16",
        )?;
        let rows = stmt.query_map(params![local_track_id], |row| col_string(row, 0))?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn get_plugin_track_map(&self, plugin_uri: &str) -> DbResult<Option<PluginTrackMapRow>> {
        let uri = plugin_uri.trim();
        if uri.is_empty() {
            return Ok(None);
        }
        let conn = self.lock_conn()?;
        conn.query_row(
            "SELECT PluginUri, LocalTrackID, Title, Artist, Album, DurationMs, ArtworkUrl, UpdatedAt,
                    MimeType, Bitrate, Lossless
             FROM PluginTrackMap WHERE PluginUri = ?1",
            params![uri],
            |row| {
                Ok(PluginTrackMapRow {
                    plugin_uri: col_string(row, 0)?,
                    local_track_id: row.get(1)?,
                    title: col_string(row, 2)?,
                    artist: col_string(row, 3)?,
                    album: col_string(row, 4)?,
                    duration_ms: col_u64(row, 5)?,
                    artwork_url: col_opt_string(row, 6)?,
                    updated_at: col_i64(row, 7)?,
                    mime_type: col_string(row, 8)?,
                    bitrate: col_u32(row, 9)?,
                    lossless: col_bool(row, 10)?,
                })
            },
        )
        .optional()
        .map_err(DbError::from)
    }

    /// An operation that actually wrote a file may not infer its identity
    /// through SafePath: case-distinct files share a folded key on POSIX.
    pub(crate) fn download_index_id(&self, exact_file: &str) -> DbResult<Option<i64>> {
        let conn = self.lock_conn()?;
        Ok(conn
            .query_row(
                "SELECT MIN(TrackID) FROM Track WHERE Path=?1 COLLATE BINARY
            AND COALESCE(IndexingSuccess,1)=1 HAVING COUNT(*)=1",
                [exact_file],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub(crate) fn indexed_copy_is_current(file: &str, size: u64, mtime: i64) -> bool {
        fs::metadata(file).ok().is_some_and(|data| {
            data.is_file()
                && size > 0
                && data.len() == size
                && mtime > 0
                && data
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .is_some_and(|d| d.as_millis() == mtime as u128)
        })
    }

    /// Resolves the indexed URI, path, size and timestamp in a single snapshot,
    /// then checks the physical file without holding SQLite during filesystem I/O.
    pub(crate) fn verified_plugin_track(&self, plugin_uri: &str) -> DbResult<Option<Track>> {
        let row = {
            let conn = self.lock_conn()?;
            let sql = format!("SELECT recorded.*, t.DateFileModified AS checked_mtime
                FROM PluginDownloadedCopy c JOIN Track t ON t.TrackID=c.TrackID AND c.FilePath=t.Path COLLATE BINARY
                JOIN ({TRACK_SELECT_SQL}) recorded ON recorded.TrackID=t.TrackID
                WHERE c.PluginUri=?1 AND COALESCE(t.IndexingSuccess,1)=1");
            conn.query_row(&sql, [plugin_uri], |r| {
                Ok((
                    self.map_track_row(r)?,
                    r.get::<_, Option<i64>>("checked_mtime")?.unwrap_or(0),
                ))
            })
            .optional()?
        };
        Ok(row.and_then(|(track, mtime)| {
            Self::indexed_copy_is_current(&track.path, track.file_size, mtime).then_some(track)
        }))
    }

    /// Only the completed download operation can attest this path; importer
    /// matches, names, timestamps and partial audio fingerprints are not proof.
    pub fn record_plugin_download(
        &self,
        row: &PluginTrackMapRow,
        exact_file: &str,
    ) -> DbResult<()> {
        let mut conn = self.lock_conn()?;
        let tx = conn.transaction()?;
        Self::write_plugin_track_map(&tx, row)?;
        tx.execute(
            "DELETE FROM PluginDownloadedCopy WHERE PluginUri=?1",
            [&row.plugin_uri],
        )?;
        if let Some(id) = row.local_track_id {
            let verified = tx.execute(
                "INSERT INTO PluginDownloadedCopy (PluginUri, TrackID, FilePath)
                 SELECT ?1, MIN(TrackID), ?3 FROM Track WHERE Path=?3 COLLATE BINARY
                   AND COALESCE(IndexingSuccess,1)=1 HAVING COUNT(*)=1 AND MIN(TrackID)=?2",
                params![row.plugin_uri, id, exact_file],
            )?;
            if verified != 1 {
                return Err(DbError::Message(
                    "Downloaded file changed before it could be linked".into(),
                ));
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn upsert_plugin_track_map(&self, row: &PluginTrackMapRow) -> DbResult<()> {
        let conn = self.lock_conn()?;
        Self::write_plugin_track_map(&conn, row)
    }

    fn write_plugin_track_map(conn: &Connection, row: &PluginTrackMapRow) -> DbResult<()> {
        let uri = row.plugin_uri.trim();
        if uri.is_empty() {
            return Err(DbError::Message("Plugin URI cannot be empty".into()));
        }
        let updated_at = if row.updated_at > 0 {
            row.updated_at
        } else {
            now_millis()
        };
        conn.execute(
            "INSERT INTO PluginTrackMap
                (PluginUri, LocalTrackID, Title, Artist, Album, DurationMs, ArtworkUrl, UpdatedAt,
                 MimeType, Bitrate, Lossless)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT(PluginUri) DO UPDATE SET
                 LocalTrackID = excluded.LocalTrackID,
                 Title = excluded.Title,
                 Artist = excluded.Artist,
                 Album = excluded.Album,
                 DurationMs = excluded.DurationMs,
                 ArtworkUrl = excluded.ArtworkUrl,
                 UpdatedAt = excluded.UpdatedAt,
                 MimeType = excluded.MimeType,
                 Bitrate = excluded.Bitrate,
                 Lossless = excluded.Lossless",
            params![
                uri,
                row.local_track_id,
                row.title,
                row.artist,
                row.album,
                row.duration_ms as i64,
                row.artwork_url,
                updated_at,
                row.mime_type,
                row.bitrate as i64,
                row.lossless,
            ],
        )?;
        Ok(())
    }

    /// Cache only portable display metadata for saved playlist references.
    /// Do not overwrite a downloaded-file mapping or persist transport URLs.
    pub fn cache_playlist_remote_track(&self, row: &PluginTrackMapRow) -> DbResult<()> {
        self.lock_conn()?.execute(
            "INSERT INTO PluginTrackMap (PluginUri, Title, Artist, Album, DurationMs, UpdatedAt)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (PluginUri) DO UPDATE SET
                Title = COALESCE(NULLIF(excluded.Title, ''), PluginTrackMap.Title),
                Artist = COALESCE(NULLIF(excluded.Artist, ''), PluginTrackMap.Artist),
                Album = COALESCE(NULLIF(excluded.Album, ''), PluginTrackMap.Album),
                DurationMs = COALESCE(NULLIF(excluded.DurationMs, 0), PluginTrackMap.DurationMs),
                UpdatedAt = excluded.UpdatedAt",
            params![
                row.plugin_uri,
                row.title,
                row.artist,
                row.album,
                row.duration_ms as i64,
                now_millis()
            ],
        )?;
        Ok(())
    }

    /// Exact provider identities for copies still indexed in this library.
    pub fn saved_plugin_track_ids(&self) -> DbResult<BTreeMap<String, i64>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT c.PluginUri, t.TrackID FROM PluginDownloadedCopy c
             JOIN Track t ON t.TrackID=c.TrackID AND t.Path=c.FilePath COLLATE BINARY
             WHERE COALESCE(t.IndexingSuccess,1)=1",
        )?;
        let rows = stmt.query_map([], |row| Ok((col_string(row, 0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn get_plugin_track_map_remote(&self) -> DbResult<Vec<RemoteLibraryTrack>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT m.PluginUri, m.Title, m.Artist, m.Album, m.DurationMs, m.ArtworkUrl,
                    m.MimeType, m.Bitrate, m.Lossless
             FROM PluginTrackMap m
             LEFT JOIN PluginDownloadedCopy c ON c.PluginUri=m.PluginUri
             LEFT JOIN Track t ON t.TrackID=c.TrackID AND t.Path=c.FilePath COLLATE BINARY
                   AND COALESCE(t.IndexingSuccess,1)=1
             WHERE t.TrackID IS NULL
             ORDER BY m.UpdatedAt DESC, m.Title COLLATE NOCASE ASC
             LIMIT 10000",
        )?;
        let rows = stmt
            .query_map([], |row| {
                Ok((
                    col_string(row, 0)?,
                    col_string(row, 1)?,
                    col_string(row, 2)?,
                    col_string(row, 3)?,
                    col_u64(row, 4)?,
                    col_opt_string(row, 5)?,
                    col_string(row, 6)?,
                    col_u32(row, 7)?,
                    col_bool(row, 8)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows
            .into_iter()
            .filter_map(
                |(
                    plugin_uri,
                    title,
                    artist,
                    album,
                    duration_ms,
                    artwork_url,
                    mime_type,
                    bitrate,
                    lossless,
                )| {
                    let (plugin_id, remote_id) = crate::plugins::parse_plugin_uri(&plugin_uri)?;
                    let artists = artist
                        .split(',')
                        .map(str::trim)
                        .filter(|value| !value.is_empty())
                        .map(ToOwned::to_owned)
                        .collect();
                    Some(RemoteLibraryTrack {
                        plugin_id: plugin_id.to_string(),
                        remote_id: remote_id.to_string(),
                        plugin_uri,
                        title,
                        artists,
                        album,
                        duration_ms,
                        artwork_url,
                        mime_type,
                        bitrate,
                        lossless,
                    })
                },
            )
            .collect())
    }

    fn get_eq_json(&self, sql: &str, key: &str) -> DbResult<Option<EqSettings>> {
        let trimmed = key.trim();
        if trimmed.is_empty() {
            return Ok(None);
        }
        let conn = self.lock_conn()?;
        let Some(raw) = conn
            .query_row(sql, params![trimmed], |row| col_string(row, 0))
            .optional()?
        else {
            return Ok(None);
        };
        let parsed = serde_json::from_str::<EqSettings>(&raw)
            .map_err(|e| DbError::Message(format!("Failed to parse EQ settings: {e}")))?;
        Ok(Some(parsed))
    }

    fn save_eq_json(&self, sql: &str, key: &str, settings: &EqSettings) -> DbResult<()> {
        let json = serde_json::to_string(settings)
            .map_err(|e| DbError::Message(format!("Failed to serialize EQ settings: {e}")))?;
        let conn = self.lock_conn()?;
        conn.execute(sql, params![key, json, now_millis()])?;
        Ok(())
    }

    fn map_track_row(&self, row: &rusqlite::Row<'_>) -> rusqlite::Result<Track> {
        let cover_dir = self.cover_art_dir();
        self.map_track_row_with_dir(row, &cover_dir)
    }

    fn map_track_row_with_dir(
        &self,
        row: &rusqlite::Row<'_>,
        cover_dir: &Path,
    ) -> rusqlite::Result<Track> {
        let path = col_string(row, 1)?;
        let bit_rate = col_u32(row, 15)?;
        let mime_type = col_string(row, 18)?;
        let raw_artists = col_opt_string(row, 4)?;
        let raw_album_artists = col_opt_string(row, 6)?;
        let raw_genres = col_opt_string(row, 8)?;
        let raw_artwork_id = col_opt_string(row, 26)?;
        let artwork_id = raw_artwork_id.as_deref().and_then(|raw| {
            let id = raw.trim();
            if id.is_empty() {
                None
            } else if Path::new(id).is_absolute() {
                Some(id.to_string())
            } else {
                resolve_cover_art_path_in(cover_dir, id)
            }
        });

        Ok(Track {
            id: col_i64(row, 0)?,
            path: path.clone(),
            file_name: col_string(row, 2)?,
            title: col_string(row, 3)?,
            artists: parse_delimited(raw_artists.as_deref()),
            album_title: col_string(row, 5)?,
            album_artists: parse_delimited(raw_album_artists.as_deref()),
            album_key: col_string(row, 7)?,
            genres: parse_delimited(raw_genres.as_deref()),
            track_number: col_u32(row, 9)?,
            track_count: col_u32(row, 10)?,
            disc_number: col_u32(row, 11)?,
            disc_count: col_u32(row, 12)?,
            duration_ms: col_u64(row, 13)?,
            year: col_u32(row, 14)?,
            bit_rate,
            sample_rate: col_u32(row, 16)?,
            file_size: col_u64(row, 17)?,
            mime_type: mime_type.clone(),
            rating: col_i32(row, 19)?,
            love: col_i32(row, 20)?,
            play_count: col_i32(row, 21)?,
            skip_count: col_i32(row, 22)?,
            date_added: col_i64(row, 23)?,
            date_last_played: col_i64(row, 24)?,
            has_lyrics: col_bool(row, 25)?,
            artwork_id,
            artwork_url: None,
            lossless: is_lossless_audio(&mime_type, &path, bit_rate),
            replay_gain_track_gain: col_opt_f64(row, 27)?,
            replay_gain_track_peak: col_opt_f64(row, 28)?,
            replay_gain_album_gain: col_opt_f64(row, 29)?,
            replay_gain_album_peak: col_opt_f64(row, 30)?,
        })
    }

    pub fn set_track_rating(&self, track_id: i64, rating: i32) -> DbResult<()> {
        let new_rating = rating.clamp(0, 10);
        let clamped_legacy = ((new_rating + 1) / 2).min(5);

        let mut conn = self.lock_conn()?;
        let tx = conn.transaction()?;
        ensure_track_statistic(&tx, track_id)?;
        tx.execute(
            "UPDATE Track SET Rating = ?1, NewRating = ?2 WHERE TrackID = ?3",
            params![clamped_legacy, new_rating, track_id],
        )?;
        tx.execute(
            "UPDATE TrackStatistic SET Rating = ?1, NewRating = ?2
             WHERE SafePath = (SELECT SafePath FROM Track WHERE TrackID = ?3)",
            params![clamped_legacy, new_rating, track_id],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn set_track_love(&self, track_id: i64, love: i32) -> DbResult<()> {
        let clamped = love.clamp(-1, 1);
        let mut conn = self.lock_conn()?;
        let tx = conn.transaction()?;
        ensure_track_statistic(&tx, track_id)?;
        tx.execute(
            "UPDATE Track SET Love = ?1 WHERE TrackID = ?2",
            params![clamped, track_id],
        )?;
        tx.execute(
            "UPDATE TrackStatistic SET Love = ?1
             WHERE SafePath = (SELECT SafePath FROM Track WHERE TrackID = ?2)",
            params![clamped, track_id],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn record_track_play(&self, track_id: i64) -> DbResult<()> {
        self.record_playback_outcome(track_id, None, true)
            .map(|_| ())
    }

    pub fn record_track_skip(&self, track_id: i64) -> DbResult<()> {
        self.record_playback_outcome(track_id, None, false)
            .map(|_| ())
    }

    /// Returns true only for an existing track whose counters were committed.
    /// Queued items also carry the original path because SQLite can reuse an ID
    /// after a folder is removed while its tracks are still playing.
    pub(crate) fn record_playback_outcome(
        &self,
        track_id: i64,
        expected_path: Option<&str>,
        played: bool,
    ) -> DbResult<bool> {
        let mut conn = self.lock_conn()?;
        let tx = conn.transaction()?;
        if let Some(path) = expected_path {
            let existing = tx
                .query_row(
                    "SELECT COALESCE(Path, '') FROM Track WHERE TrackID = ?1",
                    params![track_id],
                    |row| col_string(row, 0),
                )
                .optional()?;
            if !existing.is_some_and(|current| safe_path(&current) == safe_path(path)) {
                return Ok(false);
            }
        }

        ensure_track_statistic(&tx, track_id)?;
        let changed = if played {
            let now = now_millis();
            let changed = tx.execute(
                "UPDATE Track
                 SET PlayCount = COALESCE(PlayCount, 0) + 1, DateLastPlayed = ?1
                 WHERE TrackID = ?2",
                params![now, track_id],
            )?;
            tx.execute(
                "UPDATE TrackStatistic
                 SET PlayCount = COALESCE(PlayCount, 0) + 1, DateLastPlayed = ?1
                 WHERE SafePath = (SELECT SafePath FROM Track WHERE TrackID = ?2)",
                params![now, track_id],
            )?;
            changed
        } else {
            let changed = tx.execute(
                "UPDATE Track SET SkipCount = COALESCE(SkipCount, 0) + 1 WHERE TrackID = ?1",
                params![track_id],
            )?;
            tx.execute(
                "UPDATE TrackStatistic
                 SET SkipCount = COALESCE(SkipCount, 0) + 1
                 WHERE SafePath = (SELECT SafePath FROM Track WHERE TrackID = ?1)",
                params![track_id],
            )?;
            changed
        };
        tx.commit()?;
        Ok(changed != 0)
    }

    pub fn get_sync_track_stats(&self) -> DbResult<HashMap<String, SyncTrackStats>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT COALESCE(SafePath, ''),
                    COALESCE(NewRating, COALESCE(Rating, 0) * 2),
                    COALESCE(Love, 0),
                    COALESCE(PlayCount, 0),
                    COALESCE(SkipCount, 0),
                    COALESCE(DateLastPlayed, 0)
             FROM Track
             WHERE COALESCE(NewRating, COALESCE(Rating, 0) * 2) != 0
                OR COALESCE(Love, 0) != 0
                OR COALESCE(PlayCount, 0) != 0
                OR COALESCE(SkipCount, 0) != 0
                OR COALESCE(DateLastPlayed, 0) != 0",
        )?;
        let mut map = HashMap::new();
        let rows = stmt.query_map([], |row| {
            Ok((
                col_string(row, 0)?,
                SyncTrackStats {
                    rating: col_i32(row, 1)?,
                    love: col_i32(row, 2)?,
                    play_count: col_i32(row, 3)?,
                    skip_count: col_i32(row, 4)?,
                    date_last_played: col_i64(row, 5)?,
                },
            ))
        })?;
        for row in rows {
            let (path, entry) = row?;
            if !path.is_empty() {
                map.insert(path, entry);
            }
        }
        Ok(map)
    }

    /// Applies synced track stats (`(local_abs_path, stats)`) inside a single SQLite transaction.
    pub fn apply_sync_stats_snapshot(
        &self,
        entries: &[(String, SyncTrackStats)],
    ) -> DbResult<usize> {
        if entries.is_empty() {
            return Ok(0);
        }
        let mut conn = self.lock_conn()?;
        let tx = conn.transaction()?;
        let mut applied = 0usize;
        {
            let mut find_track = tx.prepare(
                "SELECT TrackID, COALESCE(Path, ''), COALESCE(SafePath, '') FROM Track WHERE SafePath = ?1 LIMIT 1",
            )?;
            let mut update_track = tx.prepare(
                "UPDATE Track
                 SET Rating = MAX(Rating, ?1), NewRating = MAX(NewRating, ?2), Love = MAX(Love, ?3),
                     PlayCount = MAX(PlayCount, ?4), SkipCount = MAX(SkipCount, ?5),
                     DateLastPlayed = MAX(DateLastPlayed, ?6)
                 WHERE TrackID = ?7",
            )?;
            let mut find_stat = tx.prepare(
                "SELECT TrackStatisticID FROM TrackStatistic WHERE SafePath = ?1 LIMIT 1",
            )?;
            let mut update_stat = tx.prepare(
                "UPDATE TrackStatistic
                 SET Rating = MAX(Rating, ?1), NewRating = MAX(NewRating, ?2), Love = MAX(Love, ?3),
                     PlayCount = MAX(PlayCount, ?4), SkipCount = MAX(SkipCount, ?5),
                     DateLastPlayed = MAX(DateLastPlayed, ?6)
                 WHERE TrackStatisticID = ?7",
            )?;
            let mut insert_stat = tx.prepare(
                "INSERT INTO TrackStatistic (Path, SafePath, Rating, NewRating, Love, PlayCount, SkipCount, DateLastPlayed)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?;
            let mut canon_track_map: Option<HashMap<String, (i64, String, String)>> = None;

            for (abs_path, stat) in entries {
                let sp = safe_path(abs_path);
                if sp.is_empty() {
                    continue;
                }
                let direct_match = find_track
                    .query_row(params![sp], |row| {
                        Ok((col_i64(row, 0)?, col_string(row, 1)?, col_string(row, 2)?))
                    })
                    .optional()?;

                let matched = match direct_match {
                    Some(hit) => Some(hit),
                    None => {
                        let map = match canon_track_map.as_ref() {
                            Some(m) => m,
                            None => {
                                let mut built = HashMap::new();
                                let mut all_stmt = tx.prepare(
                                    "SELECT TrackID, COALESCE(Path, ''), COALESCE(SafePath, '') FROM Track",
                                )?;
                                let rows = all_stmt.query_map([], |row| {
                                    Ok((col_i64(row, 0)?, col_string(row, 1)?, col_string(row, 2)?))
                                })?;
                                for row in rows {
                                    let (tid, tpath, tsp) = row?;
                                    if let Ok(canon) = canonicalize_clean(Path::new(&tpath)) {
                                        let csp = safe_path(&canon.to_string_lossy());
                                        if !csp.is_empty() {
                                            built.entry(csp).or_insert((tid, tpath, tsp));
                                        }
                                    }
                                }
                                canon_track_map.insert(built)
                            }
                        };
                        canonicalize_clean(Path::new(abs_path))
                            .ok()
                            .and_then(|canon| {
                                let csp = safe_path(&canon.to_string_lossy());
                                map.get(&csp).cloned()
                            })
                    }
                };

                let Some((track_id, db_path, db_sp)) = matched else {
                    continue;
                };

                let new_rating = stat.rating.clamp(0, 10);
                let legacy_rating = ((new_rating + 1) / 2).min(5);
                let love = stat.love.clamp(-1, 1);
                let play_count = stat.play_count.max(0);
                let skip_count = stat.skip_count.max(0);
                let date_last_played = stat.date_last_played.max(0);

                update_track.execute(params![
                    legacy_rating,
                    new_rating,
                    love,
                    play_count,
                    skip_count,
                    date_last_played,
                    track_id,
                ])?;

                let stat_id: Option<i64> = find_stat
                    .query_row(params![db_sp], |row| col_i64(row, 0))
                    .optional()?;
                if let Some(id) = stat_id {
                    update_stat.execute(params![
                        legacy_rating,
                        new_rating,
                        love,
                        play_count,
                        skip_count,
                        date_last_played,
                        id,
                    ])?;
                } else {
                    insert_stat.execute(params![
                        db_path,
                        db_sp,
                        legacy_rating,
                        new_rating,
                        love,
                        play_count,
                        skip_count,
                        date_last_played,
                    ])?;
                }
                applied += 1;
            }
        }
        tx.commit()?;
        Ok(applied)
    }

    pub fn get_recently_played(&self, limit: usize) -> DbResult<Vec<Track>> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let conn = self.lock_conn()?;
        let sql = format!(
            "{TRACK_SELECT_SQL}
             WHERE (t.IndexingSuccess IS NULL OR t.IndexingSuccess = 1)
               AND COALESCE(t.DateLastPlayed, 0) > 0
             ORDER BY COALESCE(t.DateLastPlayed, 0) DESC
             LIMIT ?1"
        );
        let mut stmt = conn.prepare(&sql)?;
        let cover_dir = self.cover_art_dir();

        let tracks = stmt
            .query_map(params![limit as i64], |row| {
                self.map_track_row_with_dir(row, &cover_dir)
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(tracks)
    }

    pub fn get_most_played(&self, limit: usize) -> DbResult<Vec<Track>> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let conn = self.lock_conn()?;
        let sql = format!(
            "{TRACK_SELECT_SQL}
             WHERE (t.IndexingSuccess IS NULL OR t.IndexingSuccess = 1)
               AND COALESCE(t.PlayCount, 0) > 0
             ORDER BY COALESCE(t.PlayCount, 0) DESC, COALESCE(t.DateLastPlayed, 0) DESC
             LIMIT ?1"
        );
        let mut stmt = conn.prepare(&sql)?;
        let cover_dir = self.cover_art_dir();

        let tracks = stmt
            .query_map(params![limit as i64], |row| {
                self.map_track_row_with_dir(row, &cover_dir)
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(tracks)
    }

    pub fn get_loved_tracks(&self) -> DbResult<Vec<Track>> {
        let conn = self.lock_conn()?;
        let sql = format!(
            "{TRACK_SELECT_SQL}
             WHERE (t.IndexingSuccess IS NULL OR t.IndexingSuccess = 1)
               AND COALESCE(t.Love, 0) = 1
             ORDER BY COALESCE(t.TrackTitle, '') COLLATE NOCASE ASC"
        );
        let mut stmt = conn.prepare(&sql)?;
        let cover_dir = self.cover_art_dir();

        let tracks = stmt
            .query_map([], |row| self.map_track_row_with_dir(row, &cover_dir))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(tracks)
    }

    /// One local track scan for search; do not read folders, remote maps, playlist
    /// tables or analysis counts for each keystroke.
    pub(crate) fn get_local_search_snapshot(&self) -> DbResult<LibrarySnapshot> {
        let tracks = self.get_tracks(None)?;
        let albums = Self::albums_from_tracks(&tracks);
        let artist_artwork_map = self.load_artist_artwork_map()?;
        let artists = Self::artists_from_tracks(&tracks, &artist_artwork_map);
        let genres = Self::genres_from_tracks(&tracks);
        Ok(LibrarySnapshot {
            tracks,
            albums,
            artists,
            genres,
            ..Default::default()
        })
    }

    /// One Track read feeds every collection view, so a library refresh is a single scan.
    pub fn get_library_snapshot(&self) -> DbResult<LibrarySnapshot> {
        let tracks = self.get_tracks(None)?;
        let albums = Self::albums_from_tracks(&tracks);
        let artist_artwork_map = self.load_artist_artwork_map()?;
        let artists = Self::artists_from_tracks(&tracks, &artist_artwork_map);
        let genres = Self::genres_from_tracks(&tracks);
        let folders = self.get_folders()?;
        let playlists = self.get_playlists()?;
        let custom_playlists = self.get_custom_playlists()?;
        let remote_tracks = self.get_plugin_track_map_remote()?;
        Ok(LibrarySnapshot {
            folders,
            tracks,
            albums,
            artists,
            genres,
            playlists,
            custom_playlists,
            mood_track_count: self.count_mood_tracks()?,
            remote_tracks,
        })
    }

    // --- Albums ---

    pub fn get_albums(&self, search: Option<&str>) -> DbResult<Vec<Album>> {
        let mut albums = Self::albums_from_tracks(&self.get_tracks(None)?);

        if let Some(query) = normalize_search(search) {
            albums.retain(|album| {
                album.title.to_lowercase().contains(&query)
                    || album
                        .album_artists
                        .iter()
                        .any(|a| a.to_lowercase().contains(&query))
                    || album
                        .artists
                        .iter()
                        .any(|a| a.to_lowercase().contains(&query))
                    || album
                        .genres
                        .iter()
                        .any(|g| g.to_lowercase().contains(&query))
            });
        }

        Ok(albums)
    }

    fn albums_from_tracks(tracks: &[Track]) -> Vec<Album> {
        let mut grouped: BTreeMap<String, AlbumAccumulator> = BTreeMap::new();

        for track in tracks {
            let key_cow: std::borrow::Cow<'_, str> = if track.album_key.is_empty() {
                if track.album_title.is_empty() {
                    continue;
                }
                std::borrow::Cow::Owned(track.album_title.to_lowercase())
            } else {
                std::borrow::Cow::Borrowed(track.album_key.as_str())
            };

            let acc = if let Some(existing) = grouped.get_mut(key_cow.as_ref()) {
                existing
            } else {
                let key = key_cow.into_owned();
                grouped
                    .entry(key.clone())
                    .or_insert_with(|| AlbumAccumulator {
                        album_key: key,
                        title: track.album_title.clone(),
                        album_artists: Vec::new(),
                        album_artists_seen: HashSet::new(),
                        artists: Vec::new(),
                        artists_seen: HashSet::new(),
                        genres: Vec::new(),
                        genres_seen: HashSet::new(),
                        year: track.year,
                        track_count: 0,
                        duration_ms: 0,
                        date_added: track.date_added,
                        artwork_id: track.artwork_id.clone(),
                    })
            };

            if acc.title.is_empty() && !track.album_title.is_empty() {
                acc.title = track.album_title.clone();
            }
            if acc.year == 0 && track.year > 0 {
                acc.year = track.year;
            }
            if track.date_added > acc.date_added {
                acc.date_added = track.date_added;
            }
            if acc.artwork_id.is_none() && track.artwork_id.is_some() {
                acc.artwork_id = track.artwork_id.clone();
            }

            for aa in &track.album_artists {
                if acc.album_artists_seen.insert(aa.to_lowercase()) {
                    acc.album_artists.push(aa.clone());
                }
            }
            for a in &track.artists {
                if acc.artists_seen.insert(a.to_lowercase()) {
                    acc.artists.push(a.clone());
                }
            }
            for g in &track.genres {
                if acc.genres_seen.insert(g.to_lowercase()) {
                    acc.genres.push(g.clone());
                }
            }

            acc.track_count += 1;
            acc.duration_ms += track.duration_ms;
        }

        let mut albums: Vec<Album> = grouped
            .into_values()
            .map(AlbumAccumulator::into_album)
            .collect();
        albums.sort_by_cached_key(|a| a.title.to_lowercase());
        albums
    }

    // --- Artists ---

    pub fn get_artists(&self, search: Option<&str>) -> DbResult<Vec<Artist>> {
        let artist_artwork_map = self.load_artist_artwork_map()?;
        let mut artists = Self::artists_from_tracks(&self.get_tracks(None)?, &artist_artwork_map);

        if let Some(query) = normalize_search(search) {
            artists.retain(|a| a.name.to_lowercase().contains(&query));
        }

        Ok(artists)
    }

    fn artists_from_tracks(
        tracks: &[Track],
        artist_artwork_map: &HashMap<String, String>,
    ) -> Vec<Artist> {
        let mut acc_map: HashMap<String, ArtistAccumulator> = HashMap::new();

        for track in tracks {
            let mut track_artist_keys: HashSet<String> = HashSet::new();
            let combined = track.artists.iter().chain(track.album_artists.iter());

            for name in combined {
                let lower = name.to_lowercase();
                if !track_artist_keys.insert(lower.clone()) {
                    continue;
                }
                let entry = acc_map
                    .entry(lower.clone())
                    .or_insert_with(|| ArtistAccumulator {
                        name: name.clone(),
                        albums: HashSet::new(),
                        track_count: 0,
                        artwork_id: artist_artwork_map.get(&lower).cloned(),
                        fallback_artwork: None,
                    });
                entry.track_count += 1;
                if entry.fallback_artwork.is_none() {
                    entry.fallback_artwork = track.artwork_id.clone();
                }
                if !track.album_key.is_empty() {
                    entry.albums.insert(track.album_key.clone());
                } else if !track.album_title.is_empty() {
                    entry.albums.insert(track.album_title.to_lowercase());
                }
            }
        }

        let mut artists: Vec<Artist> = acc_map
            .into_values()
            .map(|acc| Artist {
                name: acc.name,
                album_count: acc.albums.len() as u32,
                track_count: acc.track_count,
                artwork_id: acc.artwork_id.or(acc.fallback_artwork),
            })
            .collect();

        artists.sort_by_cached_key(|a| a.name.to_lowercase());
        artists
    }

    fn load_artist_artwork_map(&self) -> DbResult<HashMap<String, String>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare("SELECT COALESCE(Artist, ''), COALESCE(ArtworkID, '') FROM ArtistArtwork")?;
        let mut map = HashMap::new();
        let rows = stmt.query_map([], |row| Ok((col_string(row, 0)?, col_string(row, 1)?)))?;
        for row in rows.flatten() {
            let artist = row.0.trim();
            if artist.is_empty() {
                continue;
            }
            if let Some(resolved) = self.resolve_artist_art_path(Some(&row.1)) {
                map.insert(artist.to_lowercase(), resolved);
            }
        }
        Ok(map)
    }

    // --- Genres ---

    pub fn get_genres(&self) -> DbResult<Vec<Genre>> {
        Ok(Self::genres_from_tracks(&self.get_tracks(None)?))
    }

    fn genres_from_tracks(tracks: &[Track]) -> Vec<Genre> {
        let mut acc_map: HashMap<String, GenreAccumulator> = HashMap::new();

        for track in tracks {
            let mut seen_in_track = HashSet::new();
            for genre in &track.genres {
                let lower = genre.to_lowercase();
                if !seen_in_track.insert(lower.clone()) {
                    continue;
                }
                let entry = acc_map.entry(lower).or_insert_with(|| GenreAccumulator {
                    name: genre.clone(),
                    albums: HashSet::new(),
                    track_count: 0,
                });
                entry.track_count += 1;
                if !track.album_key.is_empty() {
                    entry.albums.insert(track.album_key.clone());
                } else if !track.album_title.is_empty() {
                    entry.albums.insert(track.album_title.to_lowercase());
                }
            }
        }

        let mut genres: Vec<Genre> = acc_map
            .into_values()
            .map(|acc| Genre {
                name: acc.name,
                album_count: acc.albums.len() as u32,
                track_count: acc.track_count,
            })
            .collect();

        genres.sort_by_cached_key(|g| g.name.to_lowercase());
        genres
    }

    // --- Playlists ---

    pub fn get_playlists(&self) -> DbResult<Vec<Playlist>> {
        playlists::list_playlists(&self.paths.playlists)
    }

    pub fn get_custom_playlists(&self) -> DbResult<Vec<CustomPlaylist>> {
        playlists::list_custom_playlists(&self.paths.playlists)
    }

    /// Hold across the entire read-modify-write, including one-shot CLI processes.
    pub(crate) fn lock_playlist_writes(&self) -> DbResult<fs::File> {
        let dir = playlists::ensure_managed_custom_dir(&self.paths.playlists)?;
        let guard = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(dir.join(".ciacco-write.lock"))?;
        guard.lock()?;
        Ok(guard)
    }

    pub fn create_custom_playlist(
        &self,
        name: &str,
        track_paths: &[String],
        created_at: Option<i64>,
    ) -> DbResult<CustomPlaylist> {
        let _guard = self.lock_playlist_writes()?;
        playlists::create_custom_playlist(&self.paths.playlists, name, track_paths, created_at)
    }

    /// Saves one new entry without rebuilding the playlist from indexed tracks.
    /// Returns false if the track is already there.
    pub fn add_custom_playlist_track(&self, path: &str, track: &str) -> DbResult<bool> {
        let _guard = self.lock_playlist_writes()?;
        playlists::add_custom_playlist_track(&self.paths.playlists, path, track)
    }

    /// Removes only matching occurrences from a managed playlist on disk.
    /// Returns false without rewriting the file if the track is absent.
    pub fn remove_custom_playlist_track(&self, path: &str, track: &str) -> DbResult<bool> {
        // Reject external or vanished files before opening a write lock or
        // creating the managed directory. Validate again once serialized.
        playlists::existing_custom_playlist_for_removal(&self.paths.playlists, path)?;
        let _guard = self.lock_playlist_writes()?;
        playlists::remove_custom_playlist_track(&self.paths.playlists, path, track)
    }

    /// Removes one occurrence by its 0-based index, preserving every other copy.
    pub fn remove_custom_playlist_occurrence(&self, path: &str, occurrence: usize) -> DbResult<()> {
        playlists::existing_custom_playlist_for_removal(&self.paths.playlists, path)?;
        let _guard = self.lock_playlist_writes()?;
        playlists::remove_custom_playlist_occurrence(&self.paths.playlists, path, occurrence)
    }

    /// Moves one occurrence one step; returns false without rewriting at an edge.
    pub fn move_custom_playlist_occurrence(
        &self,
        path: &str,
        occurrence: usize,
        direction: playlists::PlaylistMoveDirection,
    ) -> DbResult<bool> {
        playlists::existing_custom_playlist_for_removal(&self.paths.playlists, path)?;
        let _guard = self.lock_playlist_writes()?;
        playlists::move_custom_playlist_occurrence(
            &self.paths.playlists,
            path,
            occurrence,
            direction,
        )
    }

    pub fn add_remote_playlist_reference(&self, path: &str, uri: &str) -> DbResult<bool> {
        let _guard = self.lock_playlist_writes()?;
        let file = playlists::existing_custom_playlist_for_removal(&self.paths.playlists, path)?;
        playlists::add_track_to_validated_playlist(&file, uri)
    }

    pub fn set_custom_playlist_tracks(&self, path: &str, track_paths: &[String]) -> DbResult<()> {
        let _guard = self.lock_playlist_writes()?;
        playlists::set_custom_playlist_tracks(&self.paths.playlists, path, track_paths)
    }

    pub fn rename_custom_playlist(&self, path: &str, name: &str) -> DbResult<CustomPlaylist> {
        let _guard = self.lock_playlist_writes()?;
        playlists::rename_custom_playlist(&self.paths.playlists, path, name)
    }

    pub fn delete_custom_playlist(&self, path: &str) -> DbResult<()> {
        let _guard = self.lock_playlist_writes()?;
        playlists::delete_custom_playlist(&self.paths.playlists, path)
    }

    /// Reads the track entries of one playlist. Restricted to playlist files inside the
    /// managed playlists folder so callers cannot read arbitrary files.
    pub fn get_playlist_entries(&self, path: &str) -> DbResult<Vec<String>> {
        let playlist_path = playlists::existing_playlist_for_read(&self.paths.playlists, path)?;
        playlists::read_playlist_entries(&playlist_path)
    }

    // --- Settings Persistence (`v5-settings.json`) ---

    pub fn load_settings(&self) -> DbResult<AppSettings> {
        settings::load_settings_at(&self.paths.settings_path())
    }

    pub fn save_settings(&self, app_settings: &AppSettings) -> DbResult<()> {
        settings::save_settings_at(&self.paths.settings_path(), app_settings)
    }

    // --- Internal Indexer Helpers ---

    pub(crate) fn load_existing_track_index(
        &self,
    ) -> DbResult<HashMap<String, ExistingTrackIndex>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT TrackID, COALESCE(Path, ''), COALESCE(SafePath, ''),
                    COALESCE(DateFileModified, 0), COALESCE(FileSize, 0),
                    COALESCE(AlbumKey, '')
             FROM Track",
        )?;
        let mut map = HashMap::new();
        let rows = stmt.query_map([], |row| {
            Ok((
                col_string(row, 2)?,
                ExistingTrackIndex {
                    track_id: col_i64(row, 0)?,
                    path: col_string(row, 1)?,
                    date_file_modified: col_i64(row, 3)?,
                    file_size: col_i64(row, 4)?,
                    album_key: col_string(row, 5)?,
                },
            ))
        })?;
        for row in rows.flatten() {
            if !row.0.is_empty() {
                map.insert(row.0, row.1);
            }
        }
        Ok(map)
    }

    pub(crate) fn load_existing_album_artwork_keys(
        &self,
        check_scan: impl Fn() -> DbResult<()>,
    ) -> DbResult<HashSet<String>> {
        // Thousands of metadata() calls on a slow disk must not stall playback
        // statistics or UI queries sharing the same SQLite connection.
        let rows = {
            let conn = self.lock_conn()?;
            let mut stmt = conn.prepare(
                "SELECT COALESCE(AlbumKey, ''), ArtworkID, COALESCE(IsManuallySet, 0) FROM AlbumArtwork WHERE ArtworkID IS NOT NULL AND ArtworkID != ''",
            )?;
            let rows = stmt
                .query_map([], |row| {
                    Ok((col_string(row, 0)?, col_string(row, 1)?, col_i64(row, 2)?))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            rows
        };
        let cover_dir = self.cover_art_dir();
        let existing_files: HashSet<String> = fs::read_dir(&cover_dir)
            .ok()
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let len_ok = entry
                    .metadata()
                    .is_ok_and(|md| md.is_file() && md.len() > 0);
                len_ok
                    .then(|| entry.file_name().to_str().map(str::to_owned))
                    .flatten()
            })
            .collect();
        let prefix = format!("{COVER_ART_ID_PREFIX}-");
        let mut keys = HashSet::with_capacity(rows.len());
        for (key, artwork_id, manual) in rows {
            check_scan()?;
            if !key.is_empty()
                && (manual != 0 || artwork_id.to_ascii_lowercase().starts_with(&prefix))
            {
                let file_name = cover_art_filename(&artwork_id);
                let exists = existing_files.contains(&file_name)
                    || cover_dir
                        .join(&file_name)
                        .metadata()
                        .is_ok_and(|m| m.len() > 0);
                if exists {
                    keys.insert(key);
                }
            }
        }
        Ok(keys)
    }

    /// Commit tracks, folder links, artwork and removals together. Cancellation
    /// before commit rolls back the entire catalog change.
    pub(crate) fn commit_indexed_batch(
        &self,
        tracks: &[IndexedTrackData],
        folder_links: &HashMap<String, Vec<i64>>,
        new_artworks: &[(String, String)],
        missing: &[(i64, String, String)],
        check_scan: impl Fn() -> DbResult<()>,
        begin_commit: impl FnOnce() -> DbResult<()>,
    ) -> DbResult<usize> {
        check_scan()?;
        if tracks.is_empty()
            && folder_links.is_empty()
            && new_artworks.is_empty()
            && missing.is_empty()
        {
            begin_commit()?;
            return Ok(0);
        }

        let now = now_millis();
        let mut conn = self.lock_conn()?;
        let tx = conn.transaction()?;

        // FolderTrack has no foreign key. Never reinsert tracks owned solely
        // by a folder that was detached during tag extraction.
        let mut indexed = 0;
        let live_folders = {
            let mut stmt =
                tx.prepare("SELECT FolderID FROM Folder WHERE COALESCE(ShowInCollection, 1) != 0")?;
            let ids = stmt
                .query_map([], |row| col_i64(row, 0))?
                .collect::<Result<HashSet<_>, _>>()?;
            ids
        };
        let has_track_stats = tx
            .query_row("SELECT 1 FROM TrackStatistic LIMIT 1", [], |_| Ok(true))
            .optional()?
            .unwrap_or(false);
        let has_lyrics_rows = tx
            .query_row("SELECT 1 FROM Lyrics LIMIT 1", [], |_| Ok(true))
            .optional()?
            .unwrap_or(false);
        let mut changed_art_keys: HashSet<String> = HashSet::new();
        {
            let mut find_track_stmt = tx
                .prepare("SELECT TrackID, COALESCE(AlbumKey, '') FROM Track WHERE SafePath = ?1")?;
            let update_sql = if has_lyrics_rows {
                "UPDATE Track SET
                    Artists = ?1,
                    Genres = ?2,
                    AlbumTitle = ?3,
                    AlbumArtists = ?4,
                    AlbumKey = ?5,
                    Path = ?6,
                    FileName = ?7,
                    MimeType = ?8,
                    FileSize = ?9,
                    BitRate = ?10,
                    SampleRate = ?11,
                    TrackTitle = ?12,
                    TrackNumber = ?13,
                    TrackCount = ?14,
                    DiscNumber = ?15,
                    DiscCount = ?16,
                    Duration = ?17,
                    Year = ?18,
                    HasLyrics = CASE
                        WHEN ?19 = 1 OR EXISTS (SELECT 1 FROM Lyrics WHERE AudioHash = ?27)
                        THEN 1 ELSE 0 END,
                    DateFileCreated = ?20,
                    DateLastSynced = ?21,
                    DateFileModified = ?22,
                    NeedsIndexing = 0,
                    NeedsAlbumArtworkIndexing = 0,
                    IndexingSuccess = 1,
                    IndexingFailureReason = NULL,
                    ReplayGainTrackGain = ?23,
                    ReplayGainTrackPeak = ?24,
                    ReplayGainAlbumGain = ?25,
                    ReplayGainAlbumPeak = ?26,
                    AudioHash = COALESCE(?27, AudioHash),
                    ArtistsKey = ?28
                 WHERE TrackID = ?29"
            } else {
                "UPDATE Track SET
                    Artists = ?1,
                    Genres = ?2,
                    AlbumTitle = ?3,
                    AlbumArtists = ?4,
                    AlbumKey = ?5,
                    Path = ?6,
                    FileName = ?7,
                    MimeType = ?8,
                    FileSize = ?9,
                    BitRate = ?10,
                    SampleRate = ?11,
                    TrackTitle = ?12,
                    TrackNumber = ?13,
                    TrackCount = ?14,
                    DiscNumber = ?15,
                    DiscCount = ?16,
                    Duration = ?17,
                    Year = ?18,
                    HasLyrics = ?19,
                    DateFileCreated = ?20,
                    DateLastSynced = ?21,
                    DateFileModified = ?22,
                    NeedsIndexing = 0,
                    NeedsAlbumArtworkIndexing = 0,
                    IndexingSuccess = 1,
                    IndexingFailureReason = NULL,
                    ReplayGainTrackGain = ?23,
                    ReplayGainTrackPeak = ?24,
                    ReplayGainAlbumGain = ?25,
                    ReplayGainAlbumPeak = ?26,
                    AudioHash = COALESCE(?27, AudioHash),
                    ArtistsKey = ?28
                 WHERE TrackID = ?29"
            };
            let mut update_track_stmt = tx.prepare(update_sql)?;
            let insert_sql = if has_track_stats {
                "INSERT INTO Track (
                    Artists, Genres, AlbumTitle, AlbumArtists, AlbumKey,
                    Path, SafePath, FileName, MimeType, FileSize,
                    BitRate, SampleRate, TrackTitle, TrackNumber, TrackCount,
                    DiscNumber, DiscCount, Duration, Year, HasLyrics,
                    DateAdded, DateFileCreated, DateLastSynced, DateFileModified,
                    NeedsIndexing, NeedsAlbumArtworkIndexing, IndexingSuccess, IndexingFailureReason,
                    Rating, Love, PlayCount, SkipCount, DateLastPlayed,
                    NewRating, ReplayGainTrackGain, ReplayGainTrackPeak,
                    ReplayGainAlbumGain, ReplayGainAlbumPeak, ArtistsKey, AudioHash
                ) VALUES (
                    ?1, ?2, ?3, ?4, ?5,
                    ?6, ?7, ?8, ?9, ?10,
                    ?11, ?12, ?13, ?14, ?15,
                    ?16, ?17, ?18, ?19,
                    CASE WHEN ?20 = 1 OR EXISTS (SELECT 1 FROM Lyrics WHERE AudioHash = ?30)
                         THEN 1 ELSE 0 END,
                    ?21, ?22, ?23, ?24,
                    0, 0, 1, NULL,
                    COALESCE((SELECT Rating FROM TrackStatistic WHERE SafePath = ?7 LIMIT 1),
                             (SELECT ts.Rating FROM TrackStatistic ts JOIN Track t ON t.SafePath = ts.SafePath
                              WHERE t.AudioHash = ?30 LIMIT 1), 0),
                    COALESCE((SELECT Love FROM TrackStatistic WHERE SafePath = ?7 LIMIT 1),
                             (SELECT ts.Love FROM TrackStatistic ts JOIN Track t ON t.SafePath = ts.SafePath
                              WHERE t.AudioHash = ?30 LIMIT 1), 0),
                    COALESCE((SELECT PlayCount FROM TrackStatistic WHERE SafePath = ?7 LIMIT 1),
                             (SELECT ts.PlayCount FROM TrackStatistic ts JOIN Track t ON t.SafePath = ts.SafePath
                              WHERE t.AudioHash = ?30 LIMIT 1), 0),
                    COALESCE((SELECT SkipCount FROM TrackStatistic WHERE SafePath = ?7 LIMIT 1),
                             (SELECT ts.SkipCount FROM TrackStatistic ts JOIN Track t ON t.SafePath = ts.SafePath
                              WHERE t.AudioHash = ?30 LIMIT 1), 0),
                    COALESCE((SELECT DateLastPlayed FROM TrackStatistic WHERE SafePath = ?7 LIMIT 1),
                             (SELECT ts.DateLastPlayed FROM TrackStatistic ts JOIN Track t ON t.SafePath = ts.SafePath
                              WHERE t.AudioHash = ?30 LIMIT 1), 0),
                    COALESCE((SELECT NewRating FROM TrackStatistic WHERE SafePath = ?7 LIMIT 1),
                             (SELECT Rating * 2 FROM TrackStatistic WHERE SafePath = ?7 LIMIT 1),
                             (SELECT ts.NewRating FROM TrackStatistic ts JOIN Track t ON t.SafePath = ts.SafePath
                              WHERE t.AudioHash = ?30 LIMIT 1),
                             (SELECT ts.Rating * 2 FROM TrackStatistic ts JOIN Track t ON t.SafePath = ts.SafePath
                              WHERE t.AudioHash = ?30 LIMIT 1), 0), ?25, ?26,
                    ?27, ?28, ?29, ?30
                )"
            } else if has_lyrics_rows {
                "INSERT INTO Track (
                    Artists, Genres, AlbumTitle, AlbumArtists, AlbumKey,
                    Path, SafePath, FileName, MimeType, FileSize,
                    BitRate, SampleRate, TrackTitle, TrackNumber, TrackCount,
                    DiscNumber, DiscCount, Duration, Year, HasLyrics,
                    DateAdded, DateFileCreated, DateLastSynced, DateFileModified,
                    NeedsIndexing, NeedsAlbumArtworkIndexing, IndexingSuccess, IndexingFailureReason,
                    Rating, Love, PlayCount, SkipCount, DateLastPlayed,
                    NewRating, ReplayGainTrackGain, ReplayGainTrackPeak,
                    ReplayGainAlbumGain, ReplayGainAlbumPeak, ArtistsKey, AudioHash
                ) VALUES (
                    ?1, ?2, ?3, ?4, ?5,
                    ?6, ?7, ?8, ?9, ?10,
                    ?11, ?12, ?13, ?14, ?15,
                    ?16, ?17, ?18, ?19,
                    CASE WHEN ?20 = 1 OR EXISTS (SELECT 1 FROM Lyrics WHERE AudioHash = ?30)
                         THEN 1 ELSE 0 END,
                    ?21, ?22, ?23, ?24,
                    0, 0, 1, NULL,
                    0, 0, 0, 0, 0, 0,
                    ?25, ?26, ?27, ?28, ?29, ?30
                )"
            } else {
                "INSERT INTO Track (
                    Artists, Genres, AlbumTitle, AlbumArtists, AlbumKey,
                    Path, SafePath, FileName, MimeType, FileSize,
                    BitRate, SampleRate, TrackTitle, TrackNumber, TrackCount,
                    DiscNumber, DiscCount, Duration, Year, HasLyrics,
                    DateAdded, DateFileCreated, DateLastSynced, DateFileModified,
                    NeedsIndexing, NeedsAlbumArtworkIndexing, IndexingSuccess, IndexingFailureReason,
                    Rating, Love, PlayCount, SkipCount, DateLastPlayed,
                    NewRating, ReplayGainTrackGain, ReplayGainTrackPeak,
                    ReplayGainAlbumGain, ReplayGainAlbumPeak, ArtistsKey, AudioHash
                ) VALUES (
                    ?1, ?2, ?3, ?4, ?5,
                    ?6, ?7, ?8, ?9, ?10,
                    ?11, ?12, ?13, ?14, ?15,
                    ?16, ?17, ?18, ?19, ?20,
                    ?21, ?22, ?23, ?24,
                    0, 0, 1, NULL,
                    0, 0, 0, 0, 0, 0,
                    ?25, ?26, ?27, ?28, ?29, ?30
                )"
            };
            let mut insert_track_stmt = tx.prepare(insert_sql)?;
            let mut insert_link_by_id_stmt = tx.prepare(
                "INSERT INTO FolderTrack (FolderID, TrackID)
                 SELECT ?1, ?2
                 WHERE NOT EXISTS (SELECT 1 FROM FolderTrack WHERE FolderID = ?1 AND TrackID = ?2)",
            )?;
            let mut insert_link_stmt = tx.prepare(
                "INSERT INTO FolderTrack (FolderID, TrackID)
                 SELECT ?1, t.TrackID FROM (SELECT TrackID FROM Track WHERE SafePath = ?2 LIMIT 1) t
                 WHERE NOT EXISTS (SELECT 1 FROM FolderTrack WHERE FolderID = ?1 AND TrackID = t.TrackID)",
            )?;
            let mut track_ids_by_safe_path: HashMap<&str, i64> =
                HashMap::with_capacity(tracks.len());
            let mut has_album_stmt = tx.prepare(TRACK_USES_ART)?;
            let mut find_art_stmt = tx.prepare(
                "SELECT AlbumArtworkID, COALESCE(IsManuallySet, 0)
                 FROM AlbumArtwork WHERE AlbumKey = ?1 LIMIT 1",
            )?;
            let mut update_art_stmt =
                tx.prepare("UPDATE AlbumArtwork SET ArtworkID = ?1 WHERE AlbumArtworkID = ?2")?;
            let mut insert_art_stmt = tx.prepare(
                "INSERT INTO AlbumArtwork (AlbumKey, ArtworkID, IsManuallySet)
                 VALUES (?1, ?2, 0)",
            )?;

            for data in tracks {
                check_scan()?;
                if !folder_links
                    .get(&data.safe_path)
                    .is_some_and(|roots| roots.iter().any(|id| live_folders.contains(id)))
                {
                    continue;
                }
                let existing_id: Option<(i64, String)> = find_track_stmt
                    .query_row(params![data.safe_path], |row| {
                        Ok((col_i64(row, 0)?, col_string(row, 1)?))
                    })
                    .optional()?;

                if let Some((id, previous_album_key)) = existing_id {
                    changed_art_keys.insert(if previous_album_key.is_empty() {
                        format!("{PER_TRACK_ART_PREFIX}{}", data.safe_path)
                    } else {
                        previous_album_key
                    });
                    update_track_stmt.execute(params![
                        data.artists_delimited,
                        data.genres_delimited,
                        data.album_title,
                        data.album_artists_delimited,
                        data.album_key,
                        data.path,
                        data.file_name,
                        data.mime_type,
                        data.file_size,
                        data.bit_rate,
                        data.sample_rate,
                        data.track_title,
                        data.track_number,
                        data.track_count,
                        data.disc_number,
                        data.disc_count,
                        data.duration_ms,
                        data.year,
                        if data.has_lyrics { 1 } else { 0 },
                        data.date_file_created,
                        now,
                        data.date_file_modified,
                        data.replay_gain_track_gain,
                        data.replay_gain_track_peak,
                        data.replay_gain_album_gain,
                        data.replay_gain_album_peak,
                        data.audio_hash,
                        data.artists_key,
                        id,
                    ])?;
                    track_ids_by_safe_path.insert(&data.safe_path, id);
                } else {
                    insert_track_stmt.execute(params![
                        data.artists_delimited,
                        data.genres_delimited,
                        data.album_title,
                        data.album_artists_delimited,
                        data.album_key,
                        data.path,
                        data.safe_path,
                        data.file_name,
                        data.mime_type,
                        data.file_size,
                        data.bit_rate,
                        data.sample_rate,
                        data.track_title,
                        data.track_number,
                        data.track_count,
                        data.disc_number,
                        data.disc_count,
                        data.duration_ms,
                        data.year,
                        if data.has_lyrics { 1 } else { 0 },
                        now,
                        data.date_file_created,
                        now,
                        data.date_file_modified,
                        data.replay_gain_track_gain,
                        data.replay_gain_track_peak,
                        data.replay_gain_album_gain,
                        data.replay_gain_album_peak,
                        data.artists_key,
                        data.audio_hash,
                    ])?;
                    track_ids_by_safe_path.insert(&data.safe_path, tx.last_insert_rowid());
                }
                indexed += 1;
            }

            for (safe_path, roots) in folder_links {
                check_scan()?;
                let known_id = track_ids_by_safe_path.get(safe_path.as_str()).copied();
                for root in roots {
                    if live_folders.contains(root) {
                        if let Some(track_id) = known_id {
                            insert_link_by_id_stmt.execute(params![root, track_id])?;
                        } else {
                            insert_link_stmt.execute(params![root, safe_path])?;
                        }
                    }
                }
            }

            for (album_key, artwork_id) in new_artworks {
                check_scan()?;
                if !uses_art_key(&mut has_album_stmt, album_key)? {
                    continue;
                }
                let existing: Option<(i64, i64)> = find_art_stmt
                    .query_row(params![album_key], |row| {
                        Ok((col_i64(row, 0)?, col_i64(row, 1)?))
                    })
                    .optional()?;
                match existing {
                    Some((id, 0)) => {
                        update_art_stmt.execute(params![artwork_id, id])?;
                    }
                    Some(_) => {}
                    None => {
                        insert_art_stmt.execute(params![album_key, artwork_id])?;
                    }
                }
            }
        }

        let mut stale_covers = self.remove_missing_tracks(&tx, missing, &check_scan)?;
        if !changed_art_keys.is_empty() {
            stale_covers.extend(self.prune_orphan_album_artwork(
                &tx,
                &changed_art_keys,
                &check_scan,
            )?);
        }
        begin_commit()?;
        tx.commit()?;
        drop(conn);
        for cover in stale_covers {
            let _ = fs::remove_file(cover);
        }
        Ok(indexed)
    }

    /// Deletes non-manual `AlbumArtwork` rows whose album key no longer has any track and
    /// returns the cached JPEG paths to remove after the transaction commits.
    fn prune_orphan_album_artwork(
        &self,
        conn: &Connection,
        album_keys: &HashSet<String>,
        check_scan: &impl Fn() -> DbResult<()>,
    ) -> DbResult<Vec<PathBuf>> {
        let mut stale_cover_paths = Vec::new();
        let mut has_album_stmt = conn.prepare(TRACK_USES_ART)?;
        for album_key in album_keys {
            check_scan()?;
            if uses_art_key(&mut has_album_stmt, album_key)? {
                continue;
            }
            let artwork_ids: Vec<String> = {
                let mut stmt = conn.prepare(
                    "SELECT COALESCE(ArtworkID, '') FROM AlbumArtwork
                     WHERE AlbumKey = ?1 AND COALESCE(IsManuallySet, 0) = 0",
                )?;
                let rows = stmt
                    .query_map(params![album_key], |row| col_string(row, 0))?
                    .collect::<Result<Vec<_>, _>>()?;
                rows
            };
            if artwork_ids.is_empty() {
                continue;
            }
            conn.execute(
                "DELETE FROM AlbumArtwork WHERE AlbumKey = ?1 AND COALESCE(IsManuallySet, 0) = 0",
                params![album_key],
            )?;
            for artwork_id in artwork_ids {
                if !artwork_id.is_empty() && !Path::new(&artwork_id).is_absolute() {
                    stale_cover_paths
                        .push(self.cover_art_dir().join(cover_art_filename(&artwork_id)));
                }
            }
        }
        Ok(stale_cover_paths)
    }

    fn remove_missing_tracks(
        &self,
        tx: &Connection,
        tracks: &[(i64, String, String)],
        check_scan: &impl Fn() -> DbResult<()>,
    ) -> DbResult<Vec<PathBuf>> {
        let now = now_millis();

        let mut removed_art_keys: HashSet<String> = HashSet::new();
        for (track_id, path, sp) in tracks {
            check_scan()?;
            let Some(art_key) = tx
                .query_row(
                    "SELECT CASE WHEN COALESCE(AlbumKey, '') = '' THEN ?1 || COALESCE(SafePath, '')
                                 ELSE AlbumKey END
                     FROM Track WHERE TrackID = ?2 AND SafePath = ?3",
                    params![PER_TRACK_ART_PREFIX, track_id, sp],
                    |row| col_string(row, 0),
                )
                .optional()?
            else {
                continue;
            };
            removed_art_keys.insert(art_key);
            tx.execute(
                "DELETE FROM FolderTrack WHERE TrackID = ?1",
                params![track_id],
            )?;
            tx.execute("DELETE FROM Track WHERE TrackID = ?1", params![track_id])?;
            tx.execute(
                "INSERT OR REPLACE INTO RemovedTrack (TrackID, Path, SafePath, DateRemoved)
                 VALUES (?1, ?2, ?3, ?4)",
                params![track_id, path, sp, now],
            )?;
        }

        self.prune_orphan_album_artwork(tx, &removed_art_keys, check_scan)
    }
}

impl LibraryRepository for Database {
    fn ensure_library_path(&self, path: &Path) -> CoreResult<()> {
        Database::ensure_library_path(self, &path.to_string_lossy())
    }
}

struct AlbumAccumulator {
    album_key: String,
    title: String,
    album_artists: Vec<String>,
    album_artists_seen: HashSet<String>,
    artists: Vec<String>,
    artists_seen: HashSet<String>,
    genres: Vec<String>,
    genres_seen: HashSet<String>,
    year: u32,
    track_count: u32,
    duration_ms: u64,
    date_added: i64,
    artwork_id: Option<String>,
}

impl AlbumAccumulator {
    fn into_album(self) -> Album {
        Album {
            album_key: self.album_key,
            title: self.title,
            album_artists: self.album_artists,
            artists: self.artists,
            year: self.year,
            genres: self.genres,
            track_count: self.track_count,
            duration_ms: self.duration_ms,
            date_added: self.date_added,
            artwork_id: self.artwork_id,
        }
    }
}

struct ArtistAccumulator {
    name: String,
    albums: HashSet<String>,
    track_count: u32,
    artwork_id: Option<String>,
    fallback_artwork: Option<String>,
}

struct GenreAccumulator {
    name: String,
    albums: HashSet<String>,
    track_count: u32,
}

/// Creates the track's TrackStatistic row (copied from Track) if missing, so stats survive
/// the track getting a new row. Call before updating Track so the copy holds the old values.
fn ensure_track_statistic(conn: &Connection, track_id: i64) -> DbResult<()> {
    conn.execute(
        "INSERT INTO TrackStatistic (Path, SafePath, Rating, NewRating, Love, PlayCount, SkipCount, DateLastPlayed)
         SELECT Path, SafePath, Rating, COALESCE(NewRating, COALESCE(Rating, 0) * 2), Love, PlayCount, SkipCount, DateLastPlayed
         FROM Track
         WHERE TrackID = ?1
           AND NOT EXISTS (SELECT 1 FROM TrackStatistic s WHERE s.SafePath = Track.SafePath)",
        params![track_id],
    )?;
    Ok(())
}

fn normalize_search(search: Option<&str>) -> Option<String> {
    let q = search?.trim().to_lowercase();
    if q.is_empty() {
        None
    } else {
        Some(q)
    }
}

fn track_matches_query(track: &Track, query: &str) -> bool {
    track.title.to_lowercase().contains(query)
        || track.album_title.to_lowercase().contains(query)
        || track.file_name.to_lowercase().contains(query)
        || track
            .artists
            .iter()
            .any(|a| a.to_lowercase().contains(query))
        || track
            .album_artists
            .iter()
            .any(|a| a.to_lowercase().contains(query))
        || track
            .genres
            .iter()
            .any(|g| g.to_lowercase().contains(query))
}

fn encode_f32_blob(values: &[f32]) -> Option<Vec<u8>> {
    if values.is_empty() {
        return None;
    }
    let mut bytes = Vec::with_capacity(values.len() * 4);
    for &v in values {
        bytes.extend_from_slice(&v.to_le_bytes());
    }
    Some(bytes)
}

fn col_f32_blob(row: &rusqlite::Row<'_>, idx: usize) -> rusqlite::Result<Vec<f32>> {
    match row.get_ref(idx)? {
        ValueRef::Null => Ok(Vec::new()),
        ValueRef::Blob(bytes) => {
            if !bytes.len().is_multiple_of(4) {
                return Ok(Vec::new());
            }
            let mut out = Vec::with_capacity(bytes.len() / 4);
            for chunk in bytes.as_chunks::<4>().0 {
                out.push(f32::from_le_bytes(*chunk));
            }
            Ok(out)
        }
        _ => Ok(Vec::new()),
    }
}

fn map_analysis_row(row: &rusqlite::Row<'_>, offset: usize) -> rusqlite::Result<TrackAnalysis> {
    let key_root = col_i64(row, offset + 5)?.clamp(0, 11) as u8;
    let mode = col_string(row, offset + 6)?;
    let tags_json = col_string(row, offset + 14)?;
    let features_json = col_string(row, offset + 16)?;
    Ok(TrackAnalysis {
        audio_hash: col_string(row, offset)?,
        track_path: col_string(row, offset + 1)?,
        file_size: col_i64(row, offset + 2)?,
        file_mtime: col_i64(row, offset + 3)?,
        bpm: col_f32(row, offset + 4)?,
        key_root,
        key: crate::models::key_label(key_root, &mode),
        mode,
        energy: col_f32(row, offset + 7)?,
        arousal: col_f32(row, offset + 8)?,
        valence: col_f32(row, offset + 9)?,
        instrumentalness: col_f32(row, offset + 10)?,
        mood_label: col_string(row, offset + 11)?,
        mood_source: col_string(row, offset + 12)?,
        mood_confidence: col_f32(row, offset + 13)?,
        tags: serde_json::from_str(&tags_json).unwrap_or_default(),
        clap_embedding: col_f32_blob(row, offset + 15)?,
        features: serde_json::from_str(&features_json).unwrap_or_default(),
        sampled: col_bool(row, offset + 17)?,
        analyzer_version: col_u32(row, offset + 18)?,
        analyzed_at: col_i64(row, offset + 19)?,
    })
}

fn metadata_similarity(a: &Track, b: &Track) -> f32 {
    let same_artist = a
        .artists
        .iter()
        .any(|x| b.artists.iter().any(|y| x.eq_ignore_ascii_case(y)));
    let same_genre = a
        .genres
        .iter()
        .any(|x| b.genres.iter().any(|y| x.eq_ignore_ascii_case(y)));
    let same_album = !a.album_key.is_empty() && a.album_key == b.album_key;
    let year = match (a.year, b.year) {
        (0, _) | (_, 0) => 0.0,
        (x, y) => 1.0 - (x.abs_diff(y) as f32 / 20.0).min(1.0),
    };
    0.5 * if same_artist { 1.0 } else { 0.0 }
        + 0.3 * if same_genre { 1.0 } else { 0.0 }
        + 0.1 * if same_album { 1.0 } else { 0.0 }
        + 0.1 * year
}

fn usage_similarity(track: &Track) -> f32 {
    let love = if track.love > 0 { 1.0 } else { 0.0 };
    let play = track.play_count.clamp(0, 20) as f32 / 20.0;
    let skip = track.skip_count.clamp(0, 10) as f32 / 10.0;
    (0.5 * love + 0.3 * play - 0.2 * skip).clamp(0.0, 1.0)
}

fn similarity_score(
    target: &Track,
    target_analysis: Option<&TrackAnalysis>,
    candidate: &Track,
    candidate_analysis: Option<&TrackAnalysis>,
) -> f32 {
    let metadata = metadata_similarity(target, candidate);
    let usage = usage_similarity(candidate);
    match (target_analysis, candidate_analysis) {
        (Some(a), Some(b)) => {
            (0.6 * crate::ml::pair_similarity(a, b) + 0.25 * metadata + 0.15 * usage)
                .clamp(0.0, 1.0)
        }
        _ => (0.7 * metadata + 0.3 * usage).clamp(0.0, 1.0),
    }
}

fn is_lossless_audio(mime_type: &str, path: &str, bit_rate: u32) -> bool {
    let mime = mime_type.trim().to_ascii_lowercase();
    if matches!(
        mime.as_str(),
        "audio/flac"
            | "audio/x-flac"
            | "audio/wav"
            | "audio/x-wav"
            | "audio/aiff"
            | "audio/x-aiff"
            | "audio/alac"
            | "audio/x-ape"
            | "audio/wavpack"
    ) {
        return true;
    }
    let lower = path.to_ascii_lowercase();
    [
        "flac", "wav", "wave", "aif", "aiff", "alac", "ape", "wv", "dsf", "dff",
    ]
    .iter()
    .any(|ext| {
        lower
            .rsplit_once('.')
            .is_some_and(|(_, actual)| actual == *ext)
    }) || bit_rate >= 700
}

fn col_i64(row: &rusqlite::Row<'_>, idx: usize) -> rusqlite::Result<i64> {
    match row.get_ref(idx)? {
        ValueRef::Null => Ok(0),
        ValueRef::Integer(v) => Ok(v),
        ValueRef::Real(v) => Ok(if v.is_finite() { v.round() as i64 } else { 0 }),
        ValueRef::Text(bytes) => Ok(std::str::from_utf8(bytes)
            .ok()
            .and_then(|s| s.trim().parse::<f64>().ok())
            .filter(|v| v.is_finite())
            .map(|v| v.round() as i64)
            .unwrap_or(0)),
        ValueRef::Blob(_) => Ok(0),
    }
}

fn col_i32(row: &rusqlite::Row<'_>, idx: usize) -> rusqlite::Result<i32> {
    Ok(col_i64(row, idx)?.clamp(i32::MIN as i64, i32::MAX as i64) as i32)
}

fn col_u32(row: &rusqlite::Row<'_>, idx: usize) -> rusqlite::Result<u32> {
    Ok(col_i64(row, idx)?.clamp(0, u32::MAX as i64) as u32)
}

fn col_u64(row: &rusqlite::Row<'_>, idx: usize) -> rusqlite::Result<u64> {
    Ok(col_i64(row, idx)?.max(0) as u64)
}

fn col_bool(row: &rusqlite::Row<'_>, idx: usize) -> rusqlite::Result<bool> {
    Ok(col_i64(row, idx)? != 0)
}

fn col_f32(row: &rusqlite::Row<'_>, idx: usize) -> rusqlite::Result<f32> {
    match row.get_ref(idx)? {
        ValueRef::Null => Ok(0.0),
        ValueRef::Real(v) => Ok(if v.is_finite() { v as f32 } else { 0.0 }),
        ValueRef::Integer(v) => Ok(v as f32),
        ValueRef::Text(bytes) => Ok(std::str::from_utf8(bytes)
            .ok()
            .and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .unwrap_or(0.0)),
        ValueRef::Blob(_) => Ok(0.0),
    }
}

fn col_opt_f64(row: &rusqlite::Row<'_>, idx: usize) -> rusqlite::Result<Option<f64>> {
    match row.get_ref(idx)? {
        ValueRef::Null => Ok(None),
        ValueRef::Real(v) => Ok(if v.is_finite() { Some(v) } else { None }),
        ValueRef::Integer(v) => Ok(Some(v as f64)),
        ValueRef::Text(bytes) => Ok(std::str::from_utf8(bytes)
            .ok()
            .and_then(|s| s.trim().parse::<f64>().ok())
            .filter(|v| v.is_finite())),
        ValueRef::Blob(_) => Ok(None),
    }
}

fn col_string(row: &rusqlite::Row<'_>, idx: usize) -> rusqlite::Result<String> {
    match row.get_ref(idx)? {
        ValueRef::Null => Ok(String::new()),
        ValueRef::Text(bytes) => Ok(String::from_utf8_lossy(bytes).into_owned()),
        ValueRef::Integer(v) => Ok(v.to_string()),
        ValueRef::Real(v) => Ok(v.to_string()),
        ValueRef::Blob(bytes) => Ok(String::from_utf8_lossy(bytes).into_owned()),
    }
}

fn col_opt_string(row: &rusqlite::Row<'_>, idx: usize) -> rusqlite::Result<Option<String>> {
    match row.get_ref(idx)? {
        ValueRef::Null => Ok(None),
        ValueRef::Text(bytes) => Ok(Some(String::from_utf8_lossy(bytes).into_owned())),
        ValueRef::Integer(v) => Ok(Some(v.to_string())),
        ValueRef::Real(v) => Ok(Some(v.to_string())),
        ValueRef::Blob(bytes) => Ok(Some(String::from_utf8_lossy(bytes).into_owned())),
    }
}

fn ensure_plugin_artist_cache_table_if_supported(conn: &Connection) -> DbResult<bool> {
    let user_version: i32 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if user_version > schema::CURRENT_SCHEMA_VERSION {
        return Ok(conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master
                           WHERE type = 'table' AND name = 'plugin_artist_cache')",
            [],
            |row| row.get(0),
        )?);
    }
    ensure_plugin_artist_cache_table(conn)?;
    Ok(true)
}

fn ensure_plugin_artist_cache_table(conn: &Connection) -> DbResult<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS plugin_artist_cache (
            artist_key TEXT NOT NULL,
            plugin_id TEXT NOT NULL,
            remote_id TEXT NOT NULL DEFAULT '',
            display_name TEXT NOT NULL DEFAULT '',
            artwork_url TEXT NOT NULL DEFAULT '',
            description TEXT NOT NULL DEFAULT '',
            subscriber_count INTEGER,
            albums_json TEXT NOT NULL DEFAULT '[]',
            tracks_json TEXT NOT NULL DEFAULT '[]',
            playlists_json TEXT NOT NULL DEFAULT '[]',
            similar_artists_json TEXT NOT NULL DEFAULT '[]',
            fetched_at INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (artist_key, plugin_id)
        );
        CREATE INDEX IF NOT EXISTS idx_plugin_artist_cache_fetched
            ON plugin_artist_cache (fetched_at DESC);",
    )?;
    Ok(())
}

/// Validates a public HTTP/HTTPS artwork URL suitable for persistence in SQLite
/// and display by presentation shells without provider credentials.
pub(crate) fn validate_cached_artwork_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 || trimmed.chars().any(char::is_control) {
        return None;
    }
    let url = reqwest::Url::parse(trimmed).ok()?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none_or(str::is_empty)
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
    {
        return None;
    }
    if url.query_pairs().any(|(key, _)| {
        !matches!(
            key.as_ref(),
            "w" | "h" | "width" | "height" | "size" | "quality" | "fit" | "format" | "crop" | "v"
        )
    }) {
        return None;
    }
    Some(url.to_string())
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod batch_tests {
    use super::*;

    #[test]
    fn get_tracks_by_ids_handles_empty_duplicates_missing_and_chunks() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir =
            std::env::temp_dir().join(format!("ciacco_db_batch_{}_{nanos}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let paths = AppPaths::from_root(&dir, dir.join("playlists"));
        let db = Database::open_with_paths(&paths).unwrap();

        assert!(db.get_tracks_by_ids(&[]).unwrap().is_empty());

        const TOTAL: i64 = 520;
        {
            let conn = db.lock_conn().unwrap();
            let tx = conn.unchecked_transaction().unwrap();
            for id in 1..=TOTAL {
                let path = format!("/music/track-{id}.flac");
                tx.execute(
                    "INSERT INTO Track (
                        TrackID, Path, SafePath, FileName, TrackTitle, IndexingSuccess
                    ) VALUES (?1, ?2, ?3, ?4, ?5, 1)",
                    params![
                        id,
                        path,
                        safe_path(&path),
                        format!("track-{id}.flac"),
                        format!("Track {id}"),
                    ],
                )
                .unwrap();
            }
            tx.commit().unwrap();
        }

        let mut request_ids: Vec<i64> = (1..=TOTAL).rev().collect();
        request_ids.push(5);
        request_ids.push(520);
        request_ids.push(999_999);

        let by_id = db.get_tracks_by_ids(&request_ids).unwrap();
        assert_eq!(by_id.len(), TOTAL as usize);
        assert!(!by_id.contains_key(&999_999));

        let ordered: Vec<i64> = request_ids
            .iter()
            .filter_map(|id| by_id.get(id).map(|t| t.id))
            .collect();
        let expected: Vec<i64> = request_ids
            .iter()
            .copied()
            .filter(|id| *id != 999_999)
            .collect();
        assert_eq!(ordered, expected);
        assert_eq!(by_id[&1].title, "Track 1");
        assert_eq!(by_id[&520].title, "Track 520");

        let _ = fs::remove_dir_all(&dir);
    }
}
