//! Clean Ciacco v5 SQLite schema and path/column helpers.

use std::collections::{HashMap, HashSet};

use rusqlite::{params, Connection};

use crate::db::DbResult;

pub const CURRENT_SCHEMA_VERSION: i32 = 10;
pub const COLUMN_VALUE_DELIMITER: char = ';';

/// Initializes a new or existing Ciacco v5 SQLite connection with WAL mode,
/// foreign keys, busy timeout, and clean `CREATE TABLE IF NOT EXISTS` tables.
pub fn initialize_database(conn: &Connection) -> DbResult<()> {
    conn.execute_batch(
        "
        PRAGMA journal_mode = WAL;
        PRAGMA synchronous = NORMAL;
        PRAGMA foreign_keys = ON;
        PRAGMA busy_timeout = 5000;
        PRAGMA temp_store = MEMORY;
        PRAGMA cache_size = -16000;
        PRAGMA mmap_size = 67108864;
        ",
    )?;

    let user_version: i32 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if user_version > CURRENT_SCHEMA_VERSION {
        log::warn!(
            "Database schema v{user_version} is newer than this build (v{CURRENT_SCHEMA_VERSION}); leaving it untouched"
        );
        return Ok(());
    }

    // DDL and user_version advance together; a partial migration is never advertised.
    let tx = conn.unchecked_transaction()?;
    tx.execute_batch(V5_SCHEMA_SQL)?;
    ensure_plugin_track_quality_columns(&tx)?;
    ensure_unique_folder_paths(&tx)?;
    ensure_artist_source_link_evidence_check(&tx)?;
    if user_version < CURRENT_SCHEMA_VERSION {
        tx.pragma_update(None, "user_version", CURRENT_SCHEMA_VERSION)?;
    }

    tx.commit()?;
    Ok(())
}

/// Adds the `Folder.SafePath` unique index idempotently without bumping the schema
/// version: existing duplicate rows (from older concurrent `add_folder` races) are
/// merged first, keeping the lowest FolderID and repointing FolderTrack links.
fn ensure_unique_folder_paths(conn: &Connection) -> DbResult<()> {
    let has_index: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master
         WHERE type = 'index' AND name = 'FolderSafePathUniqueIndex'",
        [],
        |row| row.get(0),
    )?;
    if has_index == 0 {
        let rows: Vec<(i64, String, bool)> = {
            let mut stmt = conn.prepare(
                "SELECT FolderID, COALESCE(SafePath, ''), COALESCE(ShowInCollection, 1) != 0
                 FROM Folder ORDER BY FolderID ASC",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, bool>(2)?,
                ))
            })?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        let mut survivors: HashMap<String, i64> = HashMap::new();
        for (id, safe_path, visible) in rows {
            let key = safe_path.replace('\\', "/");
            if let Some(&survivor_id) = survivors.get(&key) {
                conn.execute(
                    "INSERT INTO FolderTrack (FolderID, TrackID)
                     SELECT ?1, TrackID FROM FolderTrack
                     WHERE FolderID = ?2
                       AND NOT EXISTS (
                           SELECT 1 FROM FolderTrack existing
                           WHERE existing.FolderID = ?1 AND existing.TrackID = FolderTrack.TrackID
                       )",
                    params![survivor_id, id],
                )?;
                conn.execute("DELETE FROM FolderTrack WHERE FolderID = ?1", params![id])?;
                conn.execute("DELETE FROM Folder WHERE FolderID = ?1", params![id])?;
                if visible {
                    conn.execute(
                        "UPDATE Folder SET ShowInCollection = 1 WHERE FolderID = ?1",
                        params![survivor_id],
                    )?;
                }
            } else {
                survivors.insert(key, id);
            }
        }
    }
    conn.execute_batch(
        r#"
        CREATE UNIQUE INDEX IF NOT EXISTS FolderSafePathUniqueIndex
            ON Folder (REPLACE(SafePath, '\', '/'));
        "#,
    )?;
    Ok(())
}

fn ensure_plugin_track_quality_columns(conn: &Connection) -> DbResult<()> {
    let mut stmt = conn.prepare("PRAGMA table_info(PluginTrackMap)")?;
    let columns = stmt
        .query_map([], |row| row.get::<_, String>(1))?
        .collect::<Result<HashSet<_>, _>>()?;
    for (name, definition) in [
        ("MimeType", "TEXT NOT NULL DEFAULT ''"),
        ("Bitrate", "INTEGER NOT NULL DEFAULT 0"),
        ("Lossless", "INTEGER NOT NULL DEFAULT 0"),
    ] {
        if !columns.contains(name) {
            conn.execute_batch(&format!(
                "ALTER TABLE PluginTrackMap ADD COLUMN {name} {definition};"
            ))?;
        }
    }
    Ok(())
}

fn ensure_artist_source_link_evidence_check(conn: &Connection) -> DbResult<()> {
    let sql: Option<String> = conn
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'ArtistSourceLink'",
            [],
            |row| row.get(0),
        )
        .ok();
    let needs_upgrade = sql.as_deref().is_some_and(|ddl| !ddl.contains("'tracks'"));
    if !needs_upgrade {
        return Ok(());
    }
    conn.execute_batch(
        r#"
        CREATE TABLE ArtistSourceLink_new (
            ProviderID TEXT NOT NULL COLLATE BINARY,
            LocalKey TEXT NOT NULL COLLATE BINARY,
            LocalName TEXT NOT NULL,
            RemoteArtistID TEXT NOT NULL COLLATE BINARY,
            Evidence TEXT NOT NULL CHECK (Evidence IN ('exactMap', 'releases', 'tracks')),
            AnchorVersion TEXT NOT NULL,
            SourceVersion TEXT NOT NULL,
            PRIMARY KEY (ProviderID, LocalKey),
            FOREIGN KEY (ProviderID, RemoteArtistID)
                REFERENCES ArtistSourceMetadata (ProviderID, RemoteArtistID) ON DELETE CASCADE
        );
        INSERT INTO ArtistSourceLink_new
            (ProviderID, LocalKey, LocalName, RemoteArtistID, Evidence, AnchorVersion, SourceVersion)
        SELECT ProviderID, LocalKey, LocalName, RemoteArtistID, Evidence, AnchorVersion, SourceVersion
        FROM ArtistSourceLink;
        DROP TABLE ArtistSourceLink;
        ALTER TABLE ArtistSourceLink_new RENAME TO ArtistSourceLink;
        CREATE INDEX IF NOT EXISTS idx_artist_source_remote ON ArtistSourceLink(ProviderID, RemoteArtistID);
        "#,
    )?;
    Ok(())
}

const V5_SCHEMA_SQL: &str = r#"
-- Name-based plugin_artist_cache is legacy, never evidence for these links.
CREATE TABLE IF NOT EXISTS ArtistSourceMetadata (
    ProviderID TEXT NOT NULL COLLATE BINARY,
    RemoteArtistID TEXT NOT NULL COLLATE BINARY,
    Detail TEXT NOT NULL,
    SourceVersion TEXT NOT NULL,
    FetchedAt INTEGER NOT NULL,
    PRIMARY KEY (ProviderID, RemoteArtistID)
);
CREATE INDEX IF NOT EXISTS idx_artist_source_age ON ArtistSourceMetadata(FetchedAt);
CREATE TABLE IF NOT EXISTS ArtistSourceLink (
    ProviderID TEXT NOT NULL COLLATE BINARY,
    LocalKey TEXT NOT NULL COLLATE BINARY,
    LocalName TEXT NOT NULL,
    RemoteArtistID TEXT NOT NULL COLLATE BINARY,
    Evidence TEXT NOT NULL CHECK (Evidence IN ('exactMap', 'releases', 'tracks')),
    AnchorVersion TEXT NOT NULL,
    SourceVersion TEXT NOT NULL,
    PRIMARY KEY (ProviderID, LocalKey),
    FOREIGN KEY (ProviderID, RemoteArtistID)
        REFERENCES ArtistSourceMetadata (ProviderID, RemoteArtistID) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_artist_source_remote ON ArtistSourceLink(ProviderID, RemoteArtistID);

CREATE TABLE IF NOT EXISTS Folder (
    FolderID INTEGER PRIMARY KEY AUTOINCREMENT,
    Path TEXT,
    SafePath TEXT,
    ShowInCollection INTEGER
);

CREATE TABLE IF NOT EXISTS Track (
    TrackID INTEGER PRIMARY KEY,
    Artists TEXT,
    Genres TEXT,
    AlbumTitle TEXT,
    AlbumArtists TEXT,
    AlbumKey TEXT,
    Path TEXT,
    SafePath TEXT,
    FileName TEXT,
    MimeType TEXT,
    FileSize INTEGER,
    BitRate INTEGER,
    SampleRate INTEGER,
    TrackTitle TEXT,
    TrackNumber INTEGER,
    TrackCount INTEGER,
    DiscNumber INTEGER,
    DiscCount INTEGER,
    Duration INTEGER,
    Year INTEGER,
    HasLyrics INTEGER,
    DateAdded INTEGER,
    DateFileCreated INTEGER,
    DateLastSynced INTEGER,
    DateFileModified INTEGER,
    NeedsIndexing INTEGER,
    NeedsAlbumArtworkIndexing INTEGER,
    IndexingSuccess INTEGER,
    IndexingFailureReason TEXT,
    Rating INTEGER,
    Love INTEGER,
    PlayCount INTEGER,
    SkipCount INTEGER,
    DateLastPlayed INTEGER,
    NewRating INTEGER,
    ReplayGainTrackGain REAL,
    ReplayGainTrackPeak REAL,
    ReplayGainAlbumGain REAL,
    ReplayGainAlbumPeak REAL,
    ArtistsKey TEXT,
    AudioHash TEXT
);

CREATE INDEX IF NOT EXISTS TrackPathIndex ON Track (Path);
CREATE INDEX IF NOT EXISTS TrackSafePathIndex ON Track (SafePath);
CREATE INDEX IF NOT EXISTS TrackAlbumKeyIndex ON Track (AlbumKey);
CREATE INDEX IF NOT EXISTS idx_track_audio_hash ON Track (AudioHash);

CREATE TABLE IF NOT EXISTS Artist (
    ArtistID INTEGER PRIMARY KEY AUTOINCREMENT,
    Name TEXT NOT NULL UNIQUE,
    ArtworkID TEXT
);

CREATE TABLE IF NOT EXISTS Genre (
    GenreID INTEGER PRIMARY KEY AUTOINCREMENT,
    Name TEXT NOT NULL UNIQUE
);

CREATE TABLE IF NOT EXISTS Album (
    AlbumID INTEGER PRIMARY KEY AUTOINCREMENT,
    AlbumKey TEXT NOT NULL UNIQUE,
    Title TEXT NOT NULL DEFAULT '',
    AlbumArtists TEXT NOT NULL DEFAULT '',
    Year INTEGER NOT NULL DEFAULT 0,
    ArtworkID TEXT
);

CREATE TABLE IF NOT EXISTS AlbumArtwork (
    AlbumArtworkID INTEGER PRIMARY KEY,
    AlbumKey TEXT,
    ArtworkID TEXT,
    IsManuallySet INTEGER DEFAULT 0
);

-- Every track row looks up its cover by AlbumKey; without this it is a full scan per track.
CREATE INDEX IF NOT EXISTS AlbumArtworkAlbumKeyIndex ON AlbumArtwork (AlbumKey);

CREATE TABLE IF NOT EXISTS ArtistArtwork (
    ArtistArtworkID INTEGER PRIMARY KEY,
    Artist TEXT,
    ArtworkID TEXT,
    IsManuallySet INTEGER DEFAULT 0
);

CREATE TABLE IF NOT EXISTS FolderTrack (
    FolderTrackID INTEGER PRIMARY KEY AUTOINCREMENT,
    FolderID INTEGER,
    TrackID INTEGER
);

-- The indexer checks links with (FolderID, TrackID); without these the commit degrades to O(N^2).
CREATE INDEX IF NOT EXISTS FolderTrackFolderTrackIndex ON FolderTrack (FolderID, TrackID);
CREATE INDEX IF NOT EXISTS FolderTrackTrackIndex ON FolderTrack (TrackID);

CREATE TABLE IF NOT EXISTS RemovedTrack (
    TrackID INTEGER PRIMARY KEY,
    Path TEXT,
    SafePath TEXT,
    DateRemoved INTEGER
);

CREATE TABLE IF NOT EXISTS TrackStatistic (
    TrackStatisticID INTEGER PRIMARY KEY AUTOINCREMENT,
    Path TEXT,
    SafePath TEXT,
    Rating INTEGER,
    NewRating INTEGER,
    Love INTEGER,
    PlayCount INTEGER,
    SkipCount INTEGER,
    DateLastPlayed INTEGER
);

CREATE INDEX IF NOT EXISTS TrackStatisticSafePathIndex ON TrackStatistic (SafePath);

CREATE TABLE IF NOT EXISTS PlaylistSession (
    PlaylistPath TEXT PRIMARY KEY,
    LoopMode INTEGER,
    IsShuffled INTEGER
);

CREATE TABLE IF NOT EXISTS PlaylistSessionTrack (
    PlaylistPath TEXT,
    Path TEXT,
    OrderID INTEGER,
    IsPlayed INTEGER,
    FOREIGN KEY (PlaylistPath) REFERENCES PlaylistSession (PlaylistPath) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS PlaylistSessionTrackPlaylistPathIndex ON PlaylistSessionTrack (PlaylistPath);

CREATE TABLE IF NOT EXISTS Lyrics (
    AudioHash TEXT PRIMARY KEY,
    TrackPath TEXT NOT NULL DEFAULT '',
    Lrc TEXT NOT NULL,
    Source TEXT NOT NULL DEFAULT '',
    UpdatedAt INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_lyrics_path ON Lyrics (TrackPath);

CREATE TABLE IF NOT EXISTS TrackAnalysis (
    AudioHash TEXT PRIMARY KEY,
    TrackPath TEXT NOT NULL DEFAULT '',
    FileSize INTEGER NOT NULL DEFAULT 0,
    FileMtime INTEGER NOT NULL DEFAULT 0,
    Bpm REAL NOT NULL DEFAULT 0,
    KeyRoot INTEGER NOT NULL DEFAULT 0,
    Mode TEXT NOT NULL DEFAULT '',
    Energy REAL NOT NULL DEFAULT 0,
    Arousal REAL NOT NULL DEFAULT 0,
    Valence REAL NOT NULL DEFAULT 0,
    Instrumentalness REAL NOT NULL DEFAULT 0,
    MoodLabel TEXT NOT NULL DEFAULT '',
    MoodSource TEXT NOT NULL DEFAULT '',
    MoodConfidence REAL NOT NULL DEFAULT 0,
    MoodTagsJson TEXT NOT NULL DEFAULT '[]',
    ClapEmbedding BLOB,
    FeaturesJson TEXT NOT NULL DEFAULT '{}',
    Sampled INTEGER NOT NULL DEFAULT 0,
    AnalyzerVersion INTEGER NOT NULL DEFAULT 0,
    AnalyzedAt INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_track_analysis_path ON TrackAnalysis (TrackPath);

CREATE TABLE IF NOT EXISTS EqDeviceProfile (
    DeviceName TEXT PRIMARY KEY,
    SettingsJson TEXT NOT NULL,
    UpdatedAt INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS TrackEqOverride (
    AudioHash TEXT PRIMARY KEY,
    SettingsJson TEXT NOT NULL,
    UpdatedAt INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS PluginState (
    PluginID TEXT PRIMARY KEY,
    Enabled INTEGER NOT NULL DEFAULT 1,
    ConfigJson TEXT NOT NULL DEFAULT '{}',
    InstalledAt INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS PluginTrackMap (
    PluginUri TEXT PRIMARY KEY,
    LocalTrackID INTEGER,
    Title TEXT NOT NULL DEFAULT '',
    Artist TEXT NOT NULL DEFAULT '',
    Album TEXT NOT NULL DEFAULT '',
    DurationMs INTEGER NOT NULL DEFAULT 0,
    ArtworkUrl TEXT,
    MimeType TEXT NOT NULL DEFAULT '',
    Bitrate INTEGER NOT NULL DEFAULT 0,
    Lossless INTEGER NOT NULL DEFAULT 0,
    UpdatedAt INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_plugin_track_local ON PluginTrackMap (LocalTrackID);

-- Generic maps may refer to fuzzy playlist-import matches. Only the downloader
-- witnesses which indexed file a provider URI actually delivered. Existing
-- maps have no provenance; keep them for metadata, never manufacture proof.
CREATE TABLE IF NOT EXISTS PluginDownloadedCopy (
    PluginUri TEXT PRIMARY KEY COLLATE BINARY REFERENCES PluginTrackMap(PluginUri) ON DELETE CASCADE,
    TrackID INTEGER NOT NULL REFERENCES Track(TrackID) ON DELETE CASCADE,
    FilePath TEXT NOT NULL COLLATE BINARY
);
CREATE INDEX IF NOT EXISTS idx_downloaded_copy_track ON PluginDownloadedCopy (TrackID);

-- TrackID uses rowid allocation and can be reused immediately after deletion.
CREATE TRIGGER IF NOT EXISTS plugin_unmap_deleted_track AFTER DELETE ON Track
BEGIN
    UPDATE PluginTrackMap SET LocalTrackID = NULL WHERE LocalTrackID = OLD.TrackID;
END;
-- Same index row, different physical recording or path. Reindexing unchanged
-- file metadata (e.g. a love/play count) must not remove a valid download.
CREATE TRIGGER IF NOT EXISTS plugin_unmap_changed_file
AFTER UPDATE OF Path, FileSize, DateFileModified ON Track
WHEN OLD.Path IS NOT NEW.Path OR OLD.FileSize IS NOT NEW.FileSize
     OR OLD.DateFileModified IS NOT NEW.DateFileModified
BEGIN
    DELETE FROM PluginDownloadedCopy WHERE TrackID = OLD.TrackID;
END;

CREATE TABLE IF NOT EXISTS RecommendationExclusion (
    Kind TEXT NOT NULL CHECK (Kind IN ('track', 'artist')),
    Provider TEXT NOT NULL,
    Target TEXT NOT NULL,
    Credit TEXT NOT NULL,
    PRIMARY KEY (Kind, Provider, Target)
);

CREATE TABLE IF NOT EXISTS PluginTrackReaction (
    PluginID TEXT COLLATE BINARY NOT NULL,
    RemoteID TEXT COLLATE BINARY NOT NULL,
    Reaction INTEGER NOT NULL CHECK (Reaction IN (-1, 1)),
    PRIMARY KEY (PluginID, RemoteID)
);

-- Purged on undo. Explicit vote evidence is not an imported track/catalog row.
CREATE TABLE IF NOT EXISTS TrackFeedbackHint (
    PluginID TEXT COLLATE BINARY NOT NULL,
    RemoteID TEXT COLLATE BINARY NOT NULL,
    Title TEXT NOT NULL, Credit TEXT NOT NULL, Album TEXT NOT NULL, DurationMs INTEGER NOT NULL,
    PRIMARY KEY (PluginID, RemoteID),
    FOREIGN KEY (PluginID, RemoteID) REFERENCES PluginTrackReaction(PluginID, RemoteID) ON DELETE CASCADE
);
"#;

/// Trims whitespace and trailing path separators (`/` and `\`) while preserving
/// filesystem roots (`/` or Windows drive roots like `C:\` / `C:/`).
pub fn trim_trailing_path_separators(path: &str) -> &str {
    let mut trimmed = path.trim();
    while trimmed.ends_with('/') || trimmed.ends_with('\\') {
        if trimmed.len() == 1 {
            break;
        }
        let bytes = trimmed.as_bytes();
        if bytes.len() == 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            break;
        }
        trimmed = &trimmed[..trimmed.len() - 1];
    }
    trimmed
}

/// Normalizes a filesystem path into `SafePath`: lowercased, `.` and `..`
/// resolved lexically, path separators unified (`\` for Windows drive/UNC paths,
/// `/` otherwise), and trailing separators trimmed while preserving roots.
pub fn safe_path(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let bytes = trimmed.as_bytes();
    if (trimmed.starts_with("\\\\") || trimmed.starts_with("//")) && trimmed.len() > 2 {
        let after_slashes = &trimmed[2..];
        let mut segs = after_slashes.split(['/', '\\']).filter(|s| !s.is_empty());
        if let (Some(server), Some(share)) = (segs.next(), segs.next()) {
            let tail: Vec<&str> = segs.collect();
            let unc_root = format!("\\\\{}\\{}", server.to_lowercase(), share.to_lowercase());
            return join_normalized(&unc_root, true, '\\', &tail);
        }
        let raw_parts: Vec<&str> = after_slashes.split(['/', '\\']).collect();
        return join_normalized("\\\\", true, '\\', &raw_parts);
    }

    let (prefix, has_root, sep, rest) =
        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            let drive = (bytes[0] as char).to_ascii_lowercase();
            let rooted = matches!(bytes.get(2), Some(b'/' | b'\\'));
            if rooted {
                (format!("{drive}:\\"), true, '\\', &trimmed[3..])
            } else {
                (format!("{drive}:"), false, '\\', &trimmed[2..])
            }
        } else if trimmed.starts_with('/') || trimmed.starts_with('\\') {
            ("/".to_string(), true, '/', &trimmed[1..])
        } else {
            (String::new(), false, '/', trimmed)
        };

    let raw_parts: Vec<&str> = rest.split(['/', '\\']).collect();
    join_normalized(&prefix, has_root, sep, &raw_parts)
}

fn join_normalized(prefix: &str, has_root: bool, sep: char, raw_parts: &[&str]) -> String {
    let mut parts: Vec<String> = Vec::with_capacity(raw_parts.len());
    for seg in raw_parts {
        if seg.is_empty() || *seg == "." {
            continue;
        }
        if *seg == ".." {
            if let Some(last) = parts.last() {
                if last != ".." {
                    parts.pop();
                    continue;
                }
            }
            if !has_root {
                parts.push("..".to_string());
            }
            continue;
        }
        parts.push(seg.to_lowercase());
    }

    if parts.is_empty() {
        return if prefix.is_empty() {
            ".".to_string()
        } else {
            prefix.to_string()
        };
    }

    let mut out = String::from(prefix);
    if !out.is_empty() && !out.ends_with(sep) && !out.ends_with(':') {
        out.push(sep);
    }
    let sep_str = if sep == '\\' { "\\" } else { "/" };
    out.push_str(&parts.join(sep_str));
    out
}

/// Canonicalizes `path` while stripping the Windows `\\?\` verbatim prefix so
/// paths remain comparable with `safe_path` and SQLite rows.
pub(crate) fn canonicalize_clean(path: &std::path::Path) -> std::io::Result<std::path::PathBuf> {
    let canon = std::fs::canonicalize(path)?;
    #[cfg(windows)]
    {
        let s = canon.to_string_lossy();
        if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
            return Ok(std::path::PathBuf::from(format!(r"\\{rest}")));
        }
        if let Some(rest) = s.strip_prefix(r"\\?\") {
            return Ok(std::path::PathBuf::from(rest));
        }
    }
    Ok(canon)
}

/// Returns `true` if `file_safe_path` is equal to or located inside `folder_safe_path`,
/// enforcing a path separator boundary so sibling folders like `music` and `music2`
/// never falsely match.
pub fn is_path_under_folder(file_safe_path: &str, folder_safe_path: &str) -> bool {
    let file = safe_path(file_safe_path);
    let folder = safe_path(folder_safe_path);
    is_normalized_path_under_folder(&file, &folder)
}

/// Fast path for callers that already normalized both arguments with `safe_path`.
pub(crate) fn is_normalized_path_under_folder(file: &str, folder: &str) -> bool {
    if file.is_empty() || folder.is_empty() {
        return false;
    }
    if file == folder {
        return true;
    }
    if folder.ends_with('/') || folder.ends_with('\\') {
        return file.starts_with(folder);
    }
    if let Some(rest) = file.strip_prefix(folder) {
        rest.starts_with('/') || rest.starts_with('\\')
    } else {
        false
    }
}

/// Parses a `;`-delimited column (e.g., `;Artist A;;Artist B;` or `Artist A;Artist B`)
/// into a deduplicated list of trimmed non-empty values, preserving original casing & order.
pub fn parse_delimited(raw: Option<&str>) -> Vec<String> {
    let Some(raw) = raw else {
        return Vec::new();
    };
    let mut parts = raw
        .split(COLUMN_VALUE_DELIMITER)
        .map(str::trim)
        .filter(|part| !part.is_empty());
    let Some(head) = parts.next() else {
        return Vec::new();
    };
    let Some(second) = parts.next() else {
        return vec![head.to_string()];
    };
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(2);
    seen.insert(head.to_lowercase());
    out.push(head.to_string());
    for trimmed in std::iter::once(second).chain(parts) {
        let lower = trimmed.to_lowercase();
        if seen.insert(lower) {
            out.push(trimmed.to_string());
        }
    }

    out
}

/// Formats values into `;value1;;value2;` column representation.
pub fn format_delimited(values: &[String]) -> String {
    let cleaned: Vec<&str> = values
        .iter()
        .map(|v| v.trim())
        .filter(|v| !v.is_empty())
        .collect();
    if cleaned.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    for val in cleaned {
        out.push(COLUMN_VALUE_DELIMITER);
        out.push_str(val);
        out.push(COLUMN_VALUE_DELIMITER);
    }
    out
}

/// `AlbumArtwork.AlbumKey` prefix for untagged files (no album tag), keyed by `SafePath`.
/// Keep in sync with the `'!track!'` SQL literals in `db/mod.rs`.
pub const PER_TRACK_ART_PREFIX: &str = "!track!";

/// Computes a deterministic `AlbumKey` from album title and album artists
/// (`;AlbumTitle;;AlbumArtist1;;AlbumArtist2;`).
pub fn compute_album_key(
    album_title: &str,
    album_artists: &[String],
    artists: &[String],
) -> String {
    let title = album_title.trim();
    if title.is_empty() {
        return String::new();
    }

    let key_artists: &[String] = if !album_artists.is_empty() {
        album_artists
    } else {
        artists
    };

    let mut parts = Vec::with_capacity(1 + key_artists.len());
    parts.push(title.to_string());
    for artist in key_artists {
        let a = artist.trim();
        if !a.is_empty() {
            parts.push(a.to_string());
        }
    }
    format_delimited(&parts)
}

/// Computes a deterministic 64-bit FNV-1a hex ID for cached artwork files without extra dependencies.
pub fn deterministic_artwork_id(prefix: &str, key: &str) -> String {
    const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
    const FNV_PRIME: u64 = 0x100000001b3;

    let mut hash = FNV_OFFSET_BASIS;
    let mut utf8 = [0u8; 4];
    for ch in key.chars() {
        for lower in ch.to_lowercase() {
            for byte in lower.encode_utf8(&mut utf8).as_bytes() {
                hash ^= *byte as u64;
                hash = hash.wrapping_mul(FNV_PRIME);
            }
        }
    }
    format!("{prefix}-{hash:016x}")
}

/// Versioned prefix for generated covers. Bump it when resize/quality rules
/// change so existing profiles regenerate cached artwork once instead of
/// keeping the old low-resolution JPEG forever.
pub const COVER_ART_ID_PREFIX: &str = "album-hi";
