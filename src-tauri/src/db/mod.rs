//! SQLite database and audio file indexer module (owned by `db-indexer` worker).
//!
//! # Legacy `Dopamine.db` Compatibility Reference (Migrations 1–14, `PRAGMA user_version = 14`)
//!
//! ## App Data Path Conventions
//! - Legacy Electron `app.getPath('userData')` with `package.json` `"name": "Dopamine"`:
//!   - Windows: `%APPDATA%\Dopamine\Dopamine.db`
//!   - Linux:   `$XDG_CONFIG_HOME/Dopamine/Dopamine.db` (fallback `~/.config/Dopamine/Dopamine.db`)
//! - Artwork cache directories:
//!   - Cover art:  `<appData>/Cache/CoverArt/<ArtworkID>.jpg` (max 360px, JPEG quality 80)
//!   - Artist art: `<appData>/Cache/ArtistArt/`
//!   - Themes:     `<appData>/Themes/`
//! - Multi-value text columns (`Artists`, `Genres`, `AlbumArtists`, `Composers`) use `;` delimiter
//!   (`Constants.columnValueDelimiter = ';'`, wrapped as `;value1;;value2;`).
//!
//! ## Exact Legacy Tables & Columns (`PRAGMA user_version = 14`)
//!
//! 1. `Folder`:
//!    - `FolderID` INTEGER PRIMARY KEY AUTOINCREMENT
//!    - `Path` TEXT
//!    - `SafePath` TEXT (lowercased path for case-insensitive lookup)
//!    - `ShowInCollection` INTEGER (0/1)
//!
//! 2. `Track`:
//!    - `TrackID` INTEGER PRIMARY KEY
//!    - `Artists` TEXT
//!    - `Genres` TEXT
//!    - `AlbumTitle` TEXT
//!    - `AlbumArtists` TEXT
//!    - `AlbumKey` TEXT
//!    - `Path` TEXT (indexed: `TrackPathIndex`)
//!    - `SafePath` TEXT (indexed: `TrackSafePathIndex`)
//!    - `FileName` TEXT
//!    - `MimeType` TEXT
//!    - `FileSize` INTEGER
//!    - `BitRate` INTEGER
//!    - `SampleRate` INTEGER
//!    - `TrackTitle` TEXT
//!    - `TrackNumber` INTEGER
//!    - `TrackCount` INTEGER
//!    - `DiscNumber` INTEGER
//!    - `DiscCount` INTEGER
//!    - `Duration` INTEGER (milliseconds)
//!    - `Year` INTEGER
//!    - `HasLyrics` INTEGER (0/1)
//!    - `DateAdded` INTEGER (ticks/ms)
//!    - `DateFileCreated` INTEGER
//!    - `DateLastSynced` INTEGER
//!    - `DateFileModified` INTEGER
//!    - `NeedsIndexing` INTEGER (0/1)
//!    - `NeedsAlbumArtworkIndexing` INTEGER (0/1)
//!    - `IndexingSuccess` INTEGER (0/1)
//!    - `IndexingFailureReason` TEXT
//!    - `Rating` INTEGER (legacy 0..5)
//!    - `Love` INTEGER (-1, 0, 1)
//!    - `PlayCount` INTEGER
//!    - `SkipCount` INTEGER
//!    - `DateLastPlayed` INTEGER
//!    - (Migration 4) `AlbumKey2` TEXT, `AlbumKey3` TEXT
//!    - (Migration 8) `NewRating` INT (0..10 half-star rating, `Rating * 2`)
//!    - (Migration 9) `Composers` TEXT, `Conductor` TEXT, `BeatsPerMinute` INT
//!    - (Migration 10) `ReplayGainTrackGain` REAL, `ReplayGainTrackPeak` REAL,
//!      `ReplayGainAlbumGain` REAL, `ReplayGainAlbumPeak` REAL
//!    - (Migration 12) `ArtistsKey` TEXT
//!
//! 3. `AlbumArtwork`:
//!    - `AlbumArtworkID` INTEGER PRIMARY KEY
//!    - `AlbumKey` TEXT
//!    - `ArtworkID` TEXT
//!    - (Migration 11) `IsManuallySet` INTEGER DEFAULT 0
//!
//! 4. `ArtistArtwork` (Migration 12 & 13):
//!    - `ArtistArtworkID` INTEGER PRIMARY KEY
//!    - `Artist` TEXT
//!    - `ArtworkID` TEXT
//!    - `IsManuallySet` INTEGER DEFAULT 0
//!
//! 5. `FolderTrack`:
//!    - `FolderTrackID` INTEGER PRIMARY KEY AUTOINCREMENT
//!    - `FolderID` INTEGER
//!    - `TrackID` INTEGER
//!
//! 6. `RemovedTrack`:
//!    - `TrackID` INTEGER PRIMARY KEY
//!    - `Path` TEXT
//!    - `SafePath` TEXT
//!    - `DateRemoved` INTEGER
//!
//! 7. `QueuedTrack`:
//!    - `QueuedTrackID` INTEGER PRIMARY KEY
//!    - `Path` TEXT
//!    - `SafePath` TEXT
//!    - `IsPlaying` INTEGER
//!    - `ProgressSeconds` INTEGER
//!    - `OrderID` INTEGER
//!
//! 8. `TrackStatistic`:
//!    - `TrackStatisticID` INTEGER PRIMARY KEY AUTOINCREMENT
//!    - `Path` TEXT
//!    - `SafePath` TEXT (indexed: `TrackStatisticSafePathIndex`)
//!    - `Rating` INTEGER
//!    - `Love` INTEGER
//!    - `PlayCount` INTEGER
//!    - `SkipCount` INTEGER
//!    - `DateLastPlayed` INTEGER
//!
//! 9. `PlaylistSession` (Migration 14):
//!    - `PlaylistPath` TEXT PRIMARY KEY
//!    - `LoopMode` INTEGER
//!    - `IsShuffled` INTEGER
//!
//! 10. `PlaylistSessionTrack` (Migration 14):
//!    - `PlaylistPath` TEXT (indexed: `PlaylistSessionTrackPlaylistPathIndex`, FK -> `PlaylistSession`)
//!    - `Path` TEXT
//!    - `OrderID` INTEGER
//!    - `IsPlayed` INTEGER

use std::path::PathBuf;

use thiserror::Error;

use crate::models::{Album, Artist, Folder, Genre, Playlist, Track};

#[derive(Debug, Error)]
pub enum DbError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Database error: {0}")]
    Message(String),
}

pub type DbResult<T> = Result<T, DbError>;

/// Resolves the legacy-compatible Dopamine application data directory.
pub fn default_app_data_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Dopamine")
}

/// Manages the SQLite `Dopamine.db` connection and queries.
pub struct Database {
    app_data_dir: PathBuf,
}

impl Database {
    pub fn open_default() -> DbResult<Self> {
        let app_data_dir = default_app_data_dir();
        Ok(Self { app_data_dir })
    }

    pub fn app_data_dir(&self) -> &PathBuf {
        &self.app_data_dir
    }

    pub fn get_folders(&self) -> DbResult<Vec<Folder>> {
        Ok(Vec::new())
    }

    pub fn add_folder(&self, _path: &str) -> DbResult<Folder> {
        Err(DbError::Message("Not implemented yet (db-indexer)".into()))
    }

    pub fn remove_folder(&self, _folder_id: i64) -> DbResult<()> {
        Ok(())
    }

    pub fn get_tracks(&self, _search: Option<&str>) -> DbResult<Vec<Track>> {
        Ok(Vec::new())
    }

    pub fn get_albums(&self, _search: Option<&str>) -> DbResult<Vec<Album>> {
        Ok(Vec::new())
    }

    pub fn get_artists(&self, _search: Option<&str>) -> DbResult<Vec<Artist>> {
        Ok(Vec::new())
    }

    pub fn get_genres(&self) -> DbResult<Vec<Genre>> {
        Ok(Vec::new())
    }

    pub fn get_playlists(&self) -> DbResult<Vec<Playlist>> {
        Ok(Vec::new())
    }

    pub fn set_track_rating(&self, _track_id: i64, _rating: i32) -> DbResult<()> {
        Ok(())
    }

    pub fn set_track_love(&self, _track_id: i64, _love: i32) -> DbResult<()> {
        Ok(())
    }
}

/// Scans configured music folders with `walkdir` and extracts tags/artwork via `lofty`.
pub struct Indexer;

impl Indexer {
    pub fn new() -> Self {
        Self
    }

    pub async fn index_all(&self, _db: &Database) -> DbResult<usize> {
        log::info!("[Indexer] index_all stub invoked");
        Ok(0)
    }
}

impl Default for Indexer {
    fn default() -> Self {
        Self::new()
    }
}
