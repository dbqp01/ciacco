use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use image::codecs::jpeg::JpegEncoder;
use image::{ExtendedColorType, ImageBuffer, Rgb};
use rusqlite::params;

use crate::contracts::{AppPaths, CoreError, LibraryRepository};
use crate::db::indexer::extract_and_save_cover_art;
use crate::db::schema::{
    compute_album_key, format_delimited, is_path_under_folder, parse_delimited, safe_path,
    CURRENT_SCHEMA_VERSION,
};
use crate::db::{
    Database, Indexer, PluginArtistCacheRow, PluginStateRow, PluginTrackMapRow, PluginTrackReaction,
};
use crate::models::{
    AnalysisFeatures, AutoEqProfile, BloomIntensity, EqSettings, FilterKind, LocalSyncPlan,
    MultibandBandConfig, MultibandConfig, ParametricFilter, ReplayGainMode, SyncTrackStats,
    TrackAnalysis,
};

fn unique_temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "ciacco_db_test_{label}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create temp test dir");
    dir
}

#[cfg(unix)]
fn make_dir_link(target: &Path, link: &Path) -> bool {
    std::os::unix::fs::symlink(target, link).is_ok()
}

#[cfg(windows)]
fn make_dir_link(target: &Path, link: &Path) -> bool {
    if std::os::windows::fs::symlink_dir(target, link).is_ok() {
        return true;
    }
    // Junctions normally do not require the developer-mode privilege needed
    // for symlink_dir. Pass paths via environment, not script text.
    std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "$ErrorActionPreference='Stop'; $null = New-Item -ItemType Junction -Path $env:CIACCO_TEST_LINK -Target $env:CIACCO_TEST_TARGET",
        ])
        .env("CIACCO_TEST_LINK", link)
        .env("CIACCO_TEST_TARGET", target)
        .status()
        .is_ok_and(|status| status.success())
}

#[cfg(unix)]
fn make_file_link(target: &Path, link: &Path) -> bool {
    std::os::unix::fs::symlink(target, link).is_ok()
}

#[cfg(windows)]
fn make_file_link(target: &Path, link: &Path) -> bool {
    std::os::windows::fs::symlink_file(target, link).is_ok()
}

#[cfg(unix)]
fn remove_dir_link(link: &Path) {
    let _ = fs::remove_file(link);
}

#[cfg(windows)]
fn remove_dir_link(link: &Path) {
    let _ = fs::remove_dir(link);
}

#[test]
fn recovery_preserves_valid_databases_on_schema_errors() {
    let tmp = unique_temp_dir("recovery");
    let paths = AppPaths::from_root(&tmp, tmp.join("playlists"));
    let conn = rusqlite::Connection::open(paths.db_path()).unwrap();
    conn.execute_batch("CREATE TABLE Track (marker TEXT); INSERT INTO Track VALUES ('keep');")
        .unwrap();
    drop(conn);
    assert!(Database::open_with_paths_recovering(&paths).is_err());
    let conn = rusqlite::Connection::open(paths.db_path()).unwrap();
    let value: String = conn
        .query_row("SELECT marker FROM Track", [], |row| row.get(0))
        .unwrap();
    assert_eq!(value, "keep");
    drop(conn);
    let backup = tmp.join("ciacco-v5.db.corrupt");
    assert!(!backup.exists());
    fs::write(paths.db_path(), b"not a database").unwrap();
    drop(Database::open_with_paths_recovering(&paths).unwrap());
    assert_eq!(fs::read(backup).unwrap(), b"not a database");
    fs::remove_dir_all(tmp).unwrap();
}

#[test]
fn recovery_moves_all_sidecars_or_aborts_without_creating_a_new_database() {
    let tmp = unique_temp_dir("recovery-sidecars");
    let db_path = tmp.join("ciacco-v5.db");
    fs::write(&db_path, b"not a database").unwrap();
    for suffix in ["-wal", "-shm", "-journal"] {
        fs::write(tmp.join(format!("ciacco-v5.db{suffix}")), suffix.as_bytes()).unwrap();
    }
    // A stale backup using the default base forces a unique backup base.
    fs::write(tmp.join("ciacco-v5.db.corrupt-wal"), b"stale").unwrap();

    // A sidecar that cannot be moved aborts and restores the original files.
    let result = super::move_corrupt_database_files(&db_path, &mut |from, to| {
        if from.ends_with("ciacco-v5.db-wal") {
            Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "wal locked",
            ))
        } else {
            fs::rename(from, to)
        }
    });
    assert!(result.is_err());
    assert_eq!(fs::read(&db_path).unwrap(), b"not a database");
    for suffix in ["-wal", "-shm", "-journal"] {
        assert_eq!(
            fs::read(tmp.join(format!("ciacco-v5.db{suffix}"))).unwrap(),
            suffix.as_bytes()
        );
    }
    assert!(!tmp.join("ciacco-v5.db.corrupt-1").exists());

    // A rename that reports success without removing the sidecar must also abort.
    let result = super::move_corrupt_database_files(&db_path, &mut |from, to| {
        if from.ends_with("ciacco-v5.db-shm") {
            Ok(())
        } else {
            fs::rename(from, to)
        }
    });
    assert!(result.is_err());
    assert_eq!(fs::read(&db_path).unwrap(), b"not a database");
    for suffix in ["-wal", "-shm", "-journal"] {
        assert_eq!(
            fs::read(tmp.join(format!("ciacco-v5.db{suffix}"))).unwrap(),
            suffix.as_bytes()
        );
    }

    // Success moves the database and every sidecar to the unique backup base.
    let backup = super::move_corrupt_database_files(&db_path, &mut |from, to| fs::rename(from, to))
        .expect("move corrupt files");
    assert_eq!(backup, tmp.join("ciacco-v5.db.corrupt-1"));
    assert_eq!(fs::read(&backup).unwrap(), b"not a database");
    for suffix in ["-wal", "-shm", "-journal"] {
        assert_eq!(
            fs::read(tmp.join(format!("ciacco-v5.db.corrupt-1{suffix}"))).unwrap(),
            suffix.as_bytes()
        );
        assert!(!tmp.join(format!("ciacco-v5.db{suffix}")).exists());
    }
    assert_eq!(
        fs::read(tmp.join("ciacco-v5.db.corrupt-wal")).unwrap(),
        b"stale"
    );
    for suffix in ["", "-wal", "-shm", "-journal"] {
        fs::remove_file(tmp.join(format!("ciacco-v5.db.corrupt-1{suffix}"))).unwrap();
    }

    // Full recovery propagates a move failure, then succeeds with a unique backup.
    let paths = AppPaths::from_root(tmp.clone(), tmp.join("playlists"));
    fs::write(paths.db_path(), b"not a database").unwrap();
    let result = Database::open_with_paths_recovering_with(&paths, &mut |_, _| {
        Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "locked",
        ))
    });
    assert!(result.is_err());
    assert_eq!(fs::read(paths.db_path()).unwrap(), b"not a database");
    drop(Database::open_with_paths_recovering(&paths).expect("recover"));
    assert_eq!(
        fs::read(tmp.join("ciacco-v5.db.corrupt-1")).unwrap(),
        b"not a database"
    );
    let conn = rusqlite::Connection::open(paths.db_path()).unwrap();
    let version: i32 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, CURRENT_SCHEMA_VERSION);
    drop(conn);
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn recommendation_exclusions_persist_without_crossing_source_or_kind() {
    let root = unique_temp_dir("recommendation-exclusion");
    let db = Database::open_at(root.clone()).unwrap();
    db.set_recommendation_exclusion("track", "", "C:/Library/Track.flac", "", true)
        .unwrap();
    db.set_recommendation_exclusion("artist", "", "same credit", "same credit", true)
        .unwrap();
    db.set_recommendation_exclusion("artist", "source", "ArtistAb", "same credit", true)
        .unwrap();
    drop(db);

    let db = Database::open_at(root.clone()).unwrap();
    let (tracks, artists) = db.recommendation_exclusions("").unwrap();
    assert!(tracks.contains("C:/Library/Track.flac"));
    assert!(artists.contains("same credit"));
    assert!(db
        .recommendation_excluded("artist", "source", "ArtistAb")
        .unwrap());
    assert!(!db
        .recommendation_excluded("artist", "source", "artistab")
        .unwrap());
    assert!(!db
        .recommendation_excluded("artist", "peer", "ArtistAb")
        .unwrap());
    db.set_recommendation_exclusion("artist", "source", "ArtistAb", "same credit", false)
        .unwrap();
    assert!(db.recommendation_exclusions("source").unwrap().1.is_empty());
    assert!(db
        .recommendation_exclusions("")
        .unwrap()
        .1
        .contains("same credit"));
    drop(db);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn plugin_reactions_reopen_without_touching_existing_v7_data() {
    use PluginTrackReaction::{Dislike, Like, None};

    let root = unique_temp_dir("plugin-reactions");
    let db = Database::open_at(root.clone()).unwrap();
    {
        let conn = db.lock_conn().unwrap();
        conn.execute_batch(
            "DROP TABLE PluginTrackReaction;
             INSERT INTO PluginState (PluginID, ConfigJson) VALUES ('fixture', '{}');
             PRAGMA user_version = 7;",
        )
        .unwrap();
    }
    drop(db);

    let db = Database::open_at(root.clone()).unwrap();
    assert!(db.get_plugin_state("fixture").unwrap().is_some());
    assert!(db
        .set_plugin_track_reaction("fixture", "Ab2", Like)
        .unwrap());
    assert!(!db
        .set_plugin_track_reaction("fixture", "Ab2", Like)
        .unwrap());
    assert!(db
        .set_plugin_track_reaction("fixture", "Ab2", Dislike)
        .unwrap());
    assert!(db
        .set_plugin_track_reaction("fixture", "ab2", Like)
        .unwrap());
    assert!(db.set_plugin_track_reaction("other", "Ab2", Like).unwrap());
    drop(db);
    let db = Database::open_at(root.clone()).unwrap();
    let mut ids = vec!["neutral"; 256];
    ids.extend(["Ab2", "ab2"]);
    let reactions = db.plugin_track_reactions("fixture", &ids).unwrap();
    assert_eq!(reactions.len(), 2);
    assert_eq!(reactions["Ab2"], Dislike);
    assert_eq!(reactions["ab2"], Like);
    assert!(db
        .set_plugin_track_reaction("fixture", "Ab2", None)
        .unwrap());
    assert!(!db
        .set_plugin_track_reaction("fixture", "Ab2", None)
        .unwrap());
    let reactions = db.plugin_track_reactions("other", &ids).unwrap();
    assert_eq!(reactions["Ab2"], Like);
    assert!(db
        .plugin_track_reactions("fixture", &["Ab2"])
        .unwrap()
        .is_empty());
    assert!(db
        .get_plugin_track_map("plugin://fixture/ab2")
        .unwrap()
        .is_none());
    drop(db);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn feedback_local_partial_fingerprint_alone_never_vetoes_another_artist() {
    let root = unique_temp_dir("feedback-collision");
    let db = Database::open_at(root.clone()).unwrap();
    db.lock_conn().unwrap().execute_batch(
        "INSERT INTO Track(Path,TrackTitle,Artists,AlbumTitle,FileSize,Duration,AudioHash) VALUES
        ('original','Track','Singer A','Edition',1000,180000,'same-prefix'),
        ('copy','Track','Singer A','Edition',1000,180000,'same-prefix'),
        ('other','Track','Singer B','Edition',1000,180000,'same-prefix')"
    ).unwrap();
    db.set_recommendation_exclusion("track", "", "original", "", true)
        .unwrap();
    let p = db.track_preferences().unwrap();
    assert!(p.rejected.contains("copy"));
    assert!(!p.rejected.contains("other"));
    drop(db);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn feedback_owned_artist_protects_remote_affinity_despite_multiple_rejections() {
    use crate::player::preferences::{Candidate, VoteHint};
    let root = unique_temp_dir("feedback-library-evidence");
    let db = Database::open_at(root.clone()).unwrap();
    for (id, title) in [("A", "First"), ("B", "Second")] {
        db.write_track_reaction(
            "source",
            id,
            PluginTrackReaction::Dislike,
            Some(&VoteHint {
                title: title.into(),
                artists: vec!["Act".into()],
                album: "Album".into(),
                duration_ms: 140_000,
            }),
        )
        .unwrap();
    }
    let other = Candidate {
        path: "plugin://source/C",
        title: "Third",
        credit: "Act",
        album: "Album",
        duration_ms: 144_000,
    };
    assert!(db.track_preferences().unwrap().negative_cost(other, false) > 0);
    db.lock_conn().unwrap().execute("INSERT INTO Track(Path,TrackTitle,Artists,AlbumTitle,Duration) VALUES('mine','Favourite','Act','Album',180000)",[]).unwrap();
    let protected = db.track_preferences().unwrap();
    assert_eq!(protected.negative_cost(other, false), 0);
    assert!(!protected.veto(other));
    drop(db);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn feedback_v8_reactions_migrate_without_guessing_or_losing_votes() {
    use crate::player::preferences::{Candidate, VoteHint};
    let root = unique_temp_dir("feedback-v8");
    let db = Database::open_at(root.clone()).unwrap();
    db.set_plugin_track_reaction("source", "A", PluginTrackReaction::Dislike)
        .unwrap();
    db.lock_conn()
        .unwrap()
        .execute_batch("DROP TABLE TrackFeedbackHint; PRAGMA user_version=8")
        .unwrap();
    drop(db);
    let db = Database::open_at(root.clone()).unwrap();
    let row = Candidate {
        path: "plugin://source/Other",
        title: "Song - Remaster",
        credit: "Act",
        album: "Album",
        duration_ms: 180_000,
    };
    let old = db.track_preferences().unwrap();
    assert!(old.rejected.contains("plugin://source/A"));
    assert!(!old.veto(row));
    let hint = VoteHint {
        title: "Song".into(),
        artists: vec!["Act".into()],
        album: "Album".into(),
        duration_ms: 180_000,
    };
    let enriched = db
        .write_track_reaction("source", "A", PluginTrackReaction::Dislike, Some(&hint))
        .unwrap();
    assert!(enriched.evidence_changed && !enriched.reaction_changed);
    let repeat = db
        .write_track_reaction("source", "A", PluginTrackReaction::Dislike, Some(&hint))
        .unwrap();
    assert!(!repeat.evidence_changed && !repeat.reaction_changed);
    assert!(db.track_preferences().unwrap().veto(row));
    db.set_plugin_track_reaction("source", "A", PluginTrackReaction::None)
        .unwrap();
    assert_eq!(
        db.lock_conn()
            .unwrap()
            .query_row("SELECT count(*) FROM TrackFeedbackHint", [], |r| r
                .get::<_, i64>(0))
            .unwrap(),
        0
    );
    drop(db);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn initializes_current_schema_and_all_tables() {
    let tmp = unique_temp_dir("schema");
    let db = Database::open_at(tmp.clone()).expect("open db");

    {
        let conn = db.lock_conn().expect("lock");
        let version: i32 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .expect("user_version");
        assert_eq!(version, CURRENT_SCHEMA_VERSION);
        assert_eq!(version, 10);

        let expected_tables = [
            "Folder",
            "Track",
            "Artist",
            "Genre",
            "Album",
            "AlbumArtwork",
            "ArtistArtwork",
            "FolderTrack",
            "RemovedTrack",
            "TrackStatistic",
            "PlaylistSession",
            "PlaylistSessionTrack",
            "Lyrics",
            "TrackAnalysis",
            "EqDeviceProfile",
            "TrackEqOverride",
            "ArtistSourceMetadata",
            "ArtistSourceLink",
            "PluginState",
            "PluginTrackMap",
            "PluginTrackReaction",
            "TrackFeedbackHint",
        ];

        for table in expected_tables {
            let exists: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                    params![table],
                    |row| row.get(0),
                )
                .expect("check table");
            assert_eq!(exists, 1, "expected v6 table {table} to exist");
        }

        assert!(table_has_column(&conn, "Track", "AudioHash"));
        assert!(table_has_column(&conn, "TrackStatistic", "NewRating"));
        assert!(table_has_column(&conn, "TrackAnalysis", "Instrumentalness"));
        assert!(table_has_column(&conn, "TrackAnalysis", "MoodTagsJson"));
        assert!(table_has_column(&conn, "TrackAnalysis", "ClapEmbedding"));
        assert!(table_has_column(&conn, "EqDeviceProfile", "DeviceName"));
        assert!(table_has_column(&conn, "EqDeviceProfile", "SettingsJson"));
        assert!(table_has_column(&conn, "EqDeviceProfile", "UpdatedAt"));
        assert!(table_has_column(&conn, "TrackEqOverride", "AudioHash"));
        assert!(table_has_column(&conn, "TrackEqOverride", "SettingsJson"));
        assert!(table_has_column(&conn, "TrackEqOverride", "UpdatedAt"));
        assert!(table_has_column(&conn, "PluginTrackMap", "MimeType"));
        assert!(table_has_column(&conn, "PluginTrackMap", "Bitrate"));
        assert!(table_has_column(&conn, "PluginTrackMap", "Lossless"));
    }

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn migrates_v6_plugin_track_map_without_losing_rows() {
    let tmp = unique_temp_dir("plugin_quality_migration");
    {
        let conn = rusqlite::Connection::open(tmp.join("ciacco-v5.db")).unwrap();
        conn.execute_batch(
            "CREATE TABLE PluginTrackMap (
                PluginUri TEXT PRIMARY KEY,
                LocalTrackID INTEGER,
                Title TEXT NOT NULL DEFAULT '',
                Artist TEXT NOT NULL DEFAULT '',
                Album TEXT NOT NULL DEFAULT '',
                DurationMs INTEGER NOT NULL DEFAULT 0,
                ArtworkUrl TEXT,
                UpdatedAt INTEGER NOT NULL DEFAULT 0
            );
            PRAGMA user_version = 6;
            INSERT INTO PluginTrackMap (PluginUri, Title, Artist, Album, DurationMs, ArtworkUrl)
            VALUES ('plugin://fixture/one', 'Uno', 'Artista', 'Album', 123000,
                    'http://127.0.0.1:47910/v1/artwork/a');",
        )
        .unwrap();
    }

    let db = Database::open_at(tmp.clone()).expect("migrate db");
    {
        let conn = db.lock_conn().expect("lock");
        assert!(table_has_column(&conn, "PluginTrackMap", "MimeType"));
        assert!(table_has_column(&conn, "PluginTrackMap", "Bitrate"));
        assert!(table_has_column(&conn, "PluginTrackMap", "Lossless"));
        let version: i32 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .expect("user_version");
        assert_eq!(version, CURRENT_SCHEMA_VERSION);
    }
    let loaded = db
        .get_plugin_track_map("plugin://fixture/one")
        .expect("load migrated row")
        .expect("row preserved");
    assert_eq!(loaded.title, "Uno");
    assert_eq!(loaded.mime_type, "");
    assert_eq!(loaded.bitrate, 0);
    assert!(!loaded.lossless);
    let remote = db.get_plugin_track_map_remote().expect("remote rows");
    assert_eq!(remote.len(), 1);
    assert_eq!(remote[0].remote_id, "one");
    assert_eq!(remote[0].mime_type, "");
    assert!(!remote[0].lossless);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn legacy_importer_matches_are_retained_as_metadata_not_promoted_to_downloads() {
    let root = unique_temp_dir("v8-uncertified-download");
    let uri = "plugin://fixture/MixedCase";
    {
        let db = Database::open_at(root.clone()).unwrap();
        let conn = db.lock_conn().unwrap();
        conn.execute_batch(
            "DROP TRIGGER plugin_unmap_changed_file;
             DROP TRIGGER plugin_unmap_deleted_track;
             DROP TABLE PluginDownloadedCopy;
             PRAGMA user_version=9;
             INSERT INTO Track(TrackID, Path, SafePath, TrackTitle) VALUES(1,'a.wav','a.wav','Namesake');
             INSERT INTO PluginTrackMap(PluginUri, LocalTrackID, Title) VALUES('plugin://fixture/MixedCase',1,'Namesake');",
        ).unwrap();
    }
    let db = Database::open_at(root.clone()).unwrap();
    let old = db.get_plugin_track_map(uri).unwrap().unwrap();
    assert_eq!(old.local_track_id, Some(1));
    assert_eq!(old.title, "Namesake");
    assert!(db.get_track_by_id(1).unwrap().is_some());
    assert!(db.verified_plugin_track(uri).unwrap().is_none());
    assert!(db.saved_plugin_track_ids().unwrap().is_empty());
    assert!(db.plugin_uris_for_local_track(1).unwrap().is_empty());
    assert_eq!(db.get_plugin_track_map_remote().unwrap()[0].plugin_uri, uri);
    drop(db);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn open_with_paths_uses_app_paths_layout() {
    let tmp = unique_temp_dir("open_with_paths");
    let paths = AppPaths {
        app_data: tmp.join("app"),
        cache: tmp.join("cache"),
        playlists: tmp.join("playlists"),
        logs: tmp.join("logs"),
    };

    let db = Database::open_with_paths(&paths).expect("open_with_paths");
    assert!(paths.db_path().is_file());
    assert_eq!(db.playlists_dir(), paths.playlists.as_path());
    assert_eq!(db.cover_art_dir(), paths.cover_art_dir());
    assert_eq!(db.artist_art_dir(), paths.artist_cache_dir());

    let pl = db
        .create_custom_playlist("AppPathsMix", &[r"C:\Music\a.flac".to_string()], None)
        .expect("create playlist");
    assert!(Path::new(&pl.path).starts_with(&paths.playlists));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn parses_and_formats_semicolon_delimited_columns() {
    assert_eq!(
        parse_delimited(Some(";Daft Punk;;Pharrell Williams;")),
        vec!["Daft Punk", "Pharrell Williams"]
    );
    assert_eq!(
        parse_delimited(Some("Rock; Alternative ; rock ; ; Electronic")),
        vec!["Rock", "Alternative", "Electronic"]
    );
    assert!(parse_delimited(None).is_empty());
    assert!(parse_delimited(Some(";;")).is_empty());

    assert_eq!(
        format_delimited(&["Daft Punk".into(), "Nile Rodgers".into()]),
        ";Daft Punk;;Nile Rodgers;"
    );
    assert_eq!(
        compute_album_key("Discovery", &["Daft Punk".into()], &[]),
        ";Discovery;;Daft Punk;"
    );
}

#[test]
fn queries_tracks_albums_artists_genres_and_search() {
    let tmp = unique_temp_dir("queries");
    let db = Database::open_in_memory(tmp.clone(), tmp.join("Playlists")).expect("open mem db");

    {
        let conn = db.lock_conn().expect("lock");
        conn.execute(
            "INSERT INTO Track (
                TrackID, Artists, Genres, AlbumTitle, AlbumArtists, AlbumKey,
                Path, SafePath, FileName, MimeType, FileSize, BitRate, SampleRate,
                TrackTitle, TrackNumber, TrackCount, DiscNumber, DiscCount,
                Duration, Year, HasLyrics, DateAdded, IndexingSuccess, Rating, Love
            ) VALUES (
                1, ';Daft Punk;;Pharrell Williams;', ';Electronic;;Funk;', 'Random Access Memories',
                ';Daft Punk;', ';Random Access Memories;;Daft Punk;',
                'C:\\Music\\Get Lucky.flac', 'c:\\music\\get lucky.flac', 'Get Lucky.flac',
                'audio/flac', 40000000, 1000, 44100,
                'Get Lucky', 8, 13, 1, 1, 369000, 2013, 1, 1700000000000, 1, 4, 1
            )",
            [],
        )
        .expect("insert track 1");

        conn.execute(
            "INSERT INTO Track (
                TrackID, Artists, Genres, AlbumTitle, AlbumArtists, AlbumKey,
                Path, SafePath, FileName, MimeType, FileSize, BitRate, SampleRate,
                TrackTitle, TrackNumber, Duration, Year, DateAdded, IndexingSuccess
            ) VALUES (
                2, ';Daft Punk;', ';Electronic;', 'Random Access Memories',
                ';Daft Punk;', ';Random Access Memories;;Daft Punk;',
                'C:\\Music\\Instant Crush.flac', 'c:\\music\\instant crush.flac', 'Instant Crush.flac',
                'audio/flac', 35000000, 950, 44100,
                'Instant Crush', 5, 337000, 2013, 1700000001000, 1
            )",
            [],
        )
        .expect("insert track 2");

        conn.execute(
            "INSERT INTO AlbumArtwork (AlbumKey, ArtworkID, IsManuallySet)
             VALUES (';Random Access Memories;;Daft Punk;', 'album-ram-1234', 0)",
            [],
        )
        .expect("insert album art");

        conn.execute(
            "INSERT INTO ArtistArtwork (Artist, ArtworkID, IsManuallySet)
             VALUES ('Daft Punk', 'artist-dp-9999', 0)",
            [],
        )
        .expect("insert artist art");
    }

    let tracks = db.get_tracks(None).expect("get_tracks");
    assert_eq!(tracks.len(), 2);
    assert_eq!(tracks[0].title, "Instant Crush");
    assert_eq!(tracks[1].title, "Get Lucky");
    assert_eq!(tracks[1].artists, vec!["Daft Punk", "Pharrell Williams"]);
    assert_eq!(tracks[1].genres, vec!["Electronic", "Funk"]);
    let expected_cover = db
        .cover_art_dir()
        .join("album-ram-1234.jpg")
        .to_string_lossy()
        .to_string();
    assert_eq!(
        tracks[1].artwork_id.as_deref(),
        Some(expected_cover.as_str())
    );

    let albums = db.get_albums(None).expect("get_albums");
    assert_eq!(albums.len(), 1);
    assert_eq!(albums[0].title, "Random Access Memories");
    assert_eq!(albums[0].track_count, 2);
    assert_eq!(albums[0].duration_ms, 369000 + 337000);
    assert_eq!(
        albums[0].artwork_id.as_deref(),
        Some(expected_cover.as_str())
    );

    let artists = db.get_artists(None).expect("get_artists");
    assert_eq!(artists.len(), 2);
    let dp = artists
        .iter()
        .find(|a| a.name == "Daft Punk")
        .expect("Daft Punk");
    assert_eq!(dp.track_count, 2);
    assert_eq!(dp.album_count, 1);
    let expected_artist_art = db
        .artist_art_dir()
        .join("artist-dp-9999.jpg")
        .to_string_lossy()
        .to_string();
    assert_eq!(dp.artwork_id.as_deref(), Some(expected_artist_art.as_str()));

    let pharrell = artists
        .iter()
        .find(|a| a.name == "Pharrell Williams")
        .expect("Pharrell");
    assert_eq!(pharrell.track_count, 1);
    assert_eq!(pharrell.album_count, 1);
    assert_eq!(
        pharrell.artwork_id.as_deref(),
        Some(expected_cover.as_str()),
        "artist without ArtistArtwork falls back to the album cover"
    );

    let genres = db.get_genres().expect("get_genres");
    assert_eq!(genres.len(), 2);
    let electronic = genres
        .iter()
        .find(|g| g.name == "Electronic")
        .expect("Electronic");
    assert_eq!(electronic.track_count, 2);
    assert_eq!(electronic.album_count, 1);

    let snapshot = db.get_library_snapshot().expect("snapshot");
    assert_eq!(snapshot.tracks.len(), tracks.len());
    assert_eq!(snapshot.albums.len(), albums.len());
    assert_eq!(snapshot.artists.len(), artists.len());
    assert_eq!(snapshot.genres.len(), genres.len());
    assert_eq!(snapshot.folders.len(), db.get_folders().unwrap().len());
    assert!(snapshot.playlists.is_empty());

    assert_eq!(db.search_tracks("pharrell").unwrap().len(), 1);
    assert_eq!(db.get_tracks(Some("funk")).unwrap().len(), 1);
    assert_eq!(db.get_albums(Some("memories")).unwrap().len(), 1);
    assert_eq!(db.get_albums(Some("nonexistent")).unwrap().len(), 0);
    assert_eq!(db.get_artists(Some("daft")).unwrap().len(), 1);

    db.set_track_rating(1, 5).expect("set rating");
    db.set_track_love(1, -1).expect("set love");
    let updated = db.get_track_by_id(1).expect("by id").expect("exists");
    assert_eq!(updated.rating, 5);
    assert_eq!(updated.love, -1);

    db.set_track_rating(1, 9).expect("set half-star rating");
    let updated = db.get_track_by_id(1).expect("by id").expect("exists");
    assert_eq!(updated.rating, 9);
    let statistic_rating: i32 = db
        .lock_conn()
        .expect("lock")
        .query_row(
            "SELECT COALESCE(s.NewRating, -1) FROM TrackStatistic s
             JOIN Track t ON t.SafePath = s.SafePath WHERE t.TrackID = 1",
            [],
            |row| row.get(0),
        )
        .expect("statistic rating");
    assert_eq!(statistic_rating, 9);

    db.set_track_rating(1, 10).expect("set full-star rating");
    let updated = db.get_track_by_id(1).expect("by id").expect("exists");
    assert_eq!(updated.rating, 10);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn reads_ansi_encoded_playlist_entries_instead_of_returning_empty() {
    let tmp = unique_temp_dir("ansi_playlist");
    let playlist_path = tmp.join("legacy.m3u");
    fs::write(
        &playlist_path,
        b"C:\\Music\\Caf\xe9.mp3\r\nC:\\Music\\Plain.mp3\r\n",
    )
    .expect("write ANSI playlist");

    let entries =
        crate::db::playlists::read_playlist_entries(&playlist_path).expect("read playlist");
    assert_eq!(entries.len(), 2);
    assert!(
        entries[0].ends_with("Café.mp3"),
        "ANSIS byte must decode as Windows-1252, got {}",
        entries[0]
    );
    assert!(entries[1].ends_with("Plain.mp3"));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn get_playlist_entries_rejects_paths_outside_the_playlists_folder() {
    let tmp = unique_temp_dir("playlist_guard");
    let playlists_dir = tmp.join("Playlists");
    let db = Database::open_in_memory(tmp.clone(), playlists_dir.clone()).expect("open mem db");

    fs::create_dir_all(&playlists_dir).expect("create playlists dir");
    let inside = playlists_dir.join("mix.m3u");
    fs::write(&inside, b"C:\\Music\\a.flac\r\n").expect("write playlist");
    let outside = tmp.join("notes.m3u");
    fs::write(&outside, b"C:\\Music\\b.flac\r\n").expect("write outside playlist");

    let entries = db
        .get_playlist_entries(&inside.to_string_lossy())
        .expect("read playlist inside folder");
    assert_eq!(entries.len(), 1);

    assert!(db.get_playlist_entries(&outside.to_string_lossy()).is_err());
    assert!(db
        .get_playlist_entries(&inside.with_extension("txt").to_string_lossy())
        .is_err());

    let _ = fs::remove_dir_all(&tmp);
}

#[cfg(unix)]
#[test]
fn custom_playlist_paths_reject_symlinks_and_symlink_traversal() {
    use std::os::unix::fs::symlink;

    let tmp = unique_temp_dir("playlist_symlink");
    let playlists_dir = tmp.join("Playlists");
    let db = Database::open_in_memory(tmp.clone(), playlists_dir.clone()).expect("open mem db");
    let created = db
        .create_custom_playlist("Safe", &["keep.wav".into()], None)
        .expect("create playlist");
    let managed = db.custom_playlists_dir();
    let outside = tmp.join("outside");
    fs::create_dir_all(outside.join("sub")).unwrap();
    let victim = outside.join("victim.m3u8");
    fs::write(&victim, b"#EXTM3U\nvictim.wav\n").unwrap();
    symlink(outside.join("sub"), managed.join("link")).unwrap();
    let escaped = managed
        .join("link")
        .join("..")
        .join("victim.m3u8")
        .to_string_lossy()
        .to_string();

    assert!(db
        .set_custom_playlist_tracks(&escaped, &["x.wav".into()])
        .is_err());
    assert!(db.add_custom_playlist_track(&escaped, "x.wav").is_err());
    assert!(db.rename_custom_playlist(&escaped, "Renamed").is_err());
    assert!(db.delete_custom_playlist(&escaped).is_err());
    assert!(db
        .remove_custom_playlist_track(&escaped, "victim.wav")
        .is_err());
    assert!(db.get_playlist_entries(&escaped).is_err());
    assert_eq!(fs::read(&victim).unwrap(), b"#EXTM3U\nvictim.wav\n");

    // A symlinked playlist file inside the managed folder is rejected too.
    let alias = managed.join("alias.m3u8");
    symlink(&victim, &alias).unwrap();
    assert!(db.get_playlist_entries(&alias.to_string_lossy()).is_err());
    assert!(db.delete_custom_playlist(&alias.to_string_lossy()).is_err());
    assert_eq!(fs::read(&victim).unwrap(), b"#EXTM3U\nvictim.wav\n");

    // A symlinked directory under the playlists root cannot be read through.
    let outside_playlist = outside.join("mix.m3u");
    fs::write(&outside_playlist, b"outside.wav\n").unwrap();
    symlink(&outside, playlists_dir.join("linked")).unwrap();
    assert!(db
        .get_playlist_entries(
            &playlists_dir
                .join("linked")
                .join("mix.m3u")
                .to_string_lossy()
        )
        .is_err());

    // A real managed playlist still works.
    let entries = db.get_playlist_entries(&created.path).unwrap();
    assert_eq!(entries.len(), 1);
    assert!(entries[0].ends_with("keep.wav"));
    drop(db);
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn custom_playlist_creation_rejects_a_linked_managed_folder() {
    let tmp = unique_temp_dir("playlist_symlink_create");
    let playlists_dir = tmp.join("Playlists");
    let outside = tmp.join("outside");
    fs::create_dir_all(&playlists_dir).unwrap();
    fs::create_dir_all(&outside).unwrap();
    let managed = playlists_dir.join("Ciacco");
    if !make_dir_link(&outside, &managed) {
        eprintln!("Directory symlink/junction unavailable; skipping");
        let _ = fs::remove_dir_all(&tmp);
        return;
    }
    let db = Database::open_in_memory(tmp.clone(), playlists_dir).expect("open mem db");

    assert!(db.create_custom_playlist("Escaped", &[], None).is_err());
    assert!(fs::read_dir(&outside).unwrap().next().is_none());
    drop(db);
    remove_dir_link(&managed);
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn playlist_listing_skips_linked_files_and_folders() {
    let tmp = unique_temp_dir("playlist_listing_links");
    let playlists_dir = tmp.join("Playlists");
    let outside = tmp.join("outside");
    fs::create_dir_all(&playlists_dir).unwrap();
    fs::create_dir_all(&outside).unwrap();
    let outside_list = outside.join("outside.m3u");
    fs::write(&outside_list, b"outside.wav\n").unwrap();
    let real = playlists_dir.join("real.m3u");
    fs::write(&real, b"inside.wav\n").unwrap();
    let linked_file = playlists_dir.join("linked-file.m3u");
    let file_link_created = make_file_link(&outside_list, &linked_file);
    let linked_dir = playlists_dir.join("linked-dir");
    let dir_link_created = make_dir_link(&outside, &linked_dir);
    if !file_link_created && !dir_link_created {
        eprintln!("Symlink fixtures unavailable; skipping");
        let _ = fs::remove_dir_all(&tmp);
        return;
    }
    let db = Database::open_in_memory(tmp.clone(), playlists_dir.clone()).expect("open mem db");

    let listed = db.get_playlists().expect("list playlists");
    assert_eq!(
        listed.len(),
        1,
        "only the real playlist must be listed: {listed:?}"
    );
    assert_eq!(listed[0].name, "real");
    for playlist in &listed {
        assert!(
            db.get_playlist_entries(&playlist.path).is_ok(),
            "listed playlist must open: {}",
            playlist.path
        );
    }
    assert!(db
        .get_playlist_entries(&linked_file.to_string_lossy())
        .is_err());
    if dir_link_created {
        assert!(db
            .get_playlist_entries(&linked_dir.join("outside.m3u").to_string_lossy())
            .is_err());
    }

    let managed = db.custom_playlists_dir();
    if make_dir_link(&outside, &managed) {
        assert!(db.get_custom_playlists().expect("list custom").is_empty());
        assert_eq!(db.get_playlists().expect("list playlists").len(), 1);
        remove_dir_link(&managed);
    }
    drop(db);
    if file_link_created {
        let _ = fs::remove_file(&linked_file);
    }
    if dir_link_created {
        remove_dir_link(&linked_dir);
    }
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn linked_playlists_root_keeps_relative_entries_consistent() {
    let tmp = unique_temp_dir("playlist_linked_root");
    let real_root = tmp.join("RealPlaylists");
    fs::create_dir_all(&real_root).unwrap();
    let playlists_dir = tmp.join("Playlists");
    if !make_dir_link(&real_root, &playlists_dir) {
        eprintln!("Directory symlink/junction unavailable; skipping");
        let _ = fs::remove_dir_all(&tmp);
        return;
    }
    let db = Database::open_in_memory(tmp.clone(), playlists_dir.clone()).expect("open mem db");
    let list = db
        .create_custom_playlist("Mix", &["song.wav".into()], None)
        .expect("create on linked root");
    let expected = playlists_dir
        .join("Ciacco")
        .join("song.wav")
        .to_string_lossy()
        .to_string();
    assert_eq!(list.track_paths, vec![expected.clone()]);
    assert_eq!(
        db.get_playlist_entries(&list.path).expect("entries"),
        vec![expected.clone()]
    );
    assert_eq!(
        db.get_custom_playlists().expect("list custom")[0].track_paths,
        vec![expected.clone()]
    );
    assert!(!db.add_custom_playlist_track(&list.path, &expected).unwrap());
    assert!(!db
        .add_custom_playlist_track(&list.path, "song.wav")
        .unwrap());

    fs::write(&list.path, "#EXTM3U\n#EXTINF:5,First\nsong.wav\n").unwrap();
    db.set_custom_playlist_tracks(&list.path, std::slice::from_ref(&expected))
        .expect("rewrite");
    let saved = fs::read_to_string(&list.path).unwrap();
    assert!(
        saved.contains("#EXTINF:5,First"),
        "annotation kept: {saved}"
    );
    assert_eq!(
        db.get_playlist_entries(&list.path).expect("entries"),
        vec![expected.clone()]
    );
    assert!(db
        .remove_custom_playlist_track(&list.path, &expected)
        .unwrap());
    assert!(db
        .get_playlist_entries(&list.path)
        .expect("entries")
        .is_empty());

    drop(db);
    remove_dir_link(&playlists_dir);
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn custom_playlists_round_trip_through_m3u8_files() {
    let tmp = unique_temp_dir("custom_playlists");
    let playlists_dir = tmp.join("Playlists");
    let db = Database::open_in_memory(tmp.clone(), playlists_dir.clone()).expect("open mem db");

    let created = db
        .create_custom_playlist(
            "Road trip",
            &[
                r"C:\Music\a.flac".to_string(),
                r"C:\Music\b.flac".to_string(),
            ],
            Some(1_700_000_000_000),
        )
        .expect("create custom playlist");
    assert!(created.path.ends_with("Road trip.m3u8"));
    assert!(Path::new(&created.path).is_file());
    assert_eq!(created.track_paths.len(), 2);
    assert_eq!(created.created_at, 1_700_000_000_000);

    let listed = db.get_custom_playlists().expect("list custom playlists");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].name, "Road trip");
    assert_eq!(listed[0].track_paths, created.track_paths);

    let created_at = listed[0].created_at;
    db.set_custom_playlist_tracks(&created.path, &[r"C:\Music\b.flac".to_string()])
        .expect("rewrite custom playlist");
    assert_eq!(
        db.get_custom_playlists().expect("list")[0].created_at,
        created_at
    );

    assert!(db.get_playlists().expect("library playlists").is_empty());
    assert_eq!(
        db.get_library_snapshot()
            .expect("snapshot")
            .custom_playlists
            .len(),
        1
    );

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn replacing_a_deleted_playlist_never_recreates_it() {
    let tmp = unique_temp_dir("playlist-stale-set");
    let db = Database::open_in_memory(tmp.clone(), tmp.join("Playlists")).unwrap();
    let list = db.create_custom_playlist("Mix", &[], None).unwrap();
    db.delete_custom_playlist(&list.path).unwrap();
    assert!(db
        .set_custom_playlist_tracks(&list.path, &["later.wav".into()])
        .is_err());
    assert!(!Path::new(&list.path).exists());
    drop(db);
    let _ = fs::remove_dir_all(tmp);
}

#[test]
fn playlist_create_and_replace_preserve_occurrences_and_their_annotations() {
    let tmp = unique_temp_dir("playlist-occurrences");
    let db = Database::open_in_memory(tmp.clone(), tmp.join("Playlists")).unwrap();
    let a = "plugin://fixture/A";
    let b = "plugin://fixture/a";
    let entries = [a.to_owned(), b.to_owned(), a.to_owned()];
    let list = db
        .create_custom_playlist("Mix", &entries, Some(42))
        .unwrap();
    assert_eq!(list.track_paths, entries);
    fs::write(
        &list.path,
        format!("#EXTM3U\n#EXTINF:5,First\n{a}\n{b}\n#EXTINF:7,Second\n{a}\n"),
    )
    .unwrap();
    let reordered = [a.to_owned(), a.to_owned(), b.to_owned(), a.to_owned()];
    db.set_custom_playlist_tracks(&list.path, &reordered)
        .unwrap();
    assert_eq!(db.get_custom_playlists().unwrap()[0].track_paths, reordered);
    assert!(fs::read_to_string(&list.path).unwrap().ends_with(&format!(
        "#EXTINF:5,First\n{a}\n#EXTINF:7,Second\n{a}\n{b}\n{a}\n"
    )));
    assert!(!db.add_custom_playlist_track(&list.path, a).unwrap());
    drop(db);
    let _ = fs::remove_dir_all(tmp);
}

#[test]
fn playlist_rewrite_keeps_extinf_for_equivalent_local_paths() {
    let tmp = unique_temp_dir("playlist-path-annotations");
    let db = Database::open_in_memory(tmp.clone(), tmp.join("Playlists")).unwrap();
    let list = db.create_custom_playlist("Mix", &[], None).unwrap();
    fs::write(
        &list.path,
        "#EXTM3U\n#EXTINF:12,First\nDisc/../track.wav\n#EXTINF:13,Second\ntrack.wav\n",
    )
    .unwrap();
    db.set_custom_playlist_tracks(&list.path, &["track.wav".into(), "track.wav".into()])
        .unwrap();
    assert!(fs::read_to_string(&list.path)
        .unwrap()
        .ends_with("#EXTINF:12,First\ntrack.wav\n#EXTINF:13,Second\ntrack.wav\n"));
    drop(db);
    let _ = fs::remove_dir_all(tmp);
}

#[test]
fn custom_playlist_appends_are_serialized_and_do_not_revive_deleted_lists() {
    let tmp = unique_temp_dir("playlist-append");
    let db = Database::open_in_memory(tmp.clone(), tmp.join("Playlists")).unwrap();
    let playlist = db.create_custom_playlist("Mix", &[], None).unwrap();
    let path = &playlist.path;
    let initial =
        "#EXTM3U\n#EXTINF:17,Original\n../missing.wav\n../missing.wav\nplugin://provider/track\n";
    fs::write(path, initial).unwrap();
    std::thread::scope(|scope| {
        let first = scope.spawn(|| db.add_custom_playlist_track(path, "first.wav"));
        let second = scope.spawn(|| db.add_custom_playlist_track(path, "second.wav"));
        assert!(first.join().unwrap().unwrap());
        assert!(second.join().unwrap().unwrap());
    });
    let saved = fs::read_to_string(path).unwrap();
    assert!(saved.starts_with(initial));
    assert_eq!(saved.matches("first.wav").count(), 1);
    assert_eq!(saved.matches("second.wav").count(), 1);
    assert!(!db.add_custom_playlist_track(path, "./first.wav").unwrap());
    assert!(db.add_custom_playlist_track(path, "a.wav\nb.wav").is_err());
    assert_eq!(fs::read_to_string(path).unwrap(), saved);
    db.delete_custom_playlist(path).unwrap();
    assert!(db.add_custom_playlist_track(path, "third.wav").is_err());
    assert!(!Path::new(path).exists());
    drop(db);
    let _ = fs::remove_dir_all(tmp);
}

#[test]
fn custom_playlist_removal_only_drops_matching_lines_and_their_extinf() {
    let tmp = unique_temp_dir("playlist-remove-lines");
    let db = Database::open_in_memory(tmp.clone(), tmp.join("Playlists")).unwrap();
    let list = db.create_custom_playlist("Mix", &[], None).unwrap();
    let target = tmp.join("Music").join("Café.wav");
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::write(&target, b"synthetic target").unwrap();

    let head = "\u{feff}#EXTM3U\r\n#CIACCO-CREATED:42\r\n#PLAYLIST:Keep\r\n";
    let unaffected = "#Keep comment\r\n\r\n#EXTINF:30,Offline\n../missing.wav\n\
        #EXTINF:31,Similar basename\r\n../../Music/Café Overture.wav\r\n\
        #EXTINF:32,Sibling folder\r\n../../Music2/Café.wav\r\n";
    let suffix = "#EXTINF:33,Repeated offline\r\n../missing.wav\r\n\
        #EXTINF:34,Remote\r\nplugin://provider/Track\r\n\
        #EXTINF:35,Unpaired at EOF";
    let original = format!(
        "{head}#extinf:20,Target one\r\n#Keep comment\r\n\r\n  ../../Music/./Café.wav  \r\n{}\
         #EXTINF:21,Target two\r\n{}\r\n{suffix}",
        unaffected.strip_prefix("#Keep comment\r\n\r\n").unwrap(),
        target.display(),
    );
    fs::write(&list.path, original.as_bytes()).unwrap();
    assert!(db
        .remove_custom_playlist_track(&list.path, target.to_str().unwrap())
        .unwrap());
    let expected = format!("{head}{unaffected}{suffix}").into_bytes();
    assert_eq!(fs::read(&list.path).unwrap(), expected);
    let entries = db.get_playlist_entries(&list.path).unwrap();
    assert_eq!(entries.len(), 5);
    assert_eq!(entries[0], entries[3]);
    assert_eq!(entries[4], "plugin://provider/Track");
    assert!(!db
        .remove_custom_playlist_track(&list.path, target.to_str().unwrap())
        .unwrap());
    assert_eq!(
        fs::read(&list.path).unwrap(),
        expected,
        "a no-op must not rewrite"
    );
    drop(db);
    let _ = fs::remove_dir_all(tmp);
}

#[test]
fn custom_playlist_removal_does_not_reencode_ansi_lines() {
    let tmp = unique_temp_dir("playlist-remove-ansi");
    let db = Database::open_in_memory(tmp.clone(), tmp.join("Playlists")).unwrap();
    let list = db.create_custom_playlist("ANSI", &[], None).unwrap();
    let original = b"#EXTM3U\r\n#EXTINF:1,Caf\xe9\r\nCaf\xe9.wav\r\n#ESP:ma\xf1ana\r\nMu\xf1oz.wav";
    fs::write(&list.path, original).unwrap();
    assert!(db
        .remove_custom_playlist_track(&list.path, "Café.wav")
        .unwrap());
    assert_eq!(
        fs::read(&list.path).unwrap(),
        b"#EXTM3U\r\n#ESP:ma\xf1ana\r\nMu\xf1oz.wav",
    );
    drop(db);
    let _ = fs::remove_dir_all(tmp);
}

#[test]
fn custom_playlist_removal_respects_distinct_case_and_unicode_files() {
    let tmp = unique_temp_dir("playlist-remove-spelling");
    let db = Database::open_in_memory(tmp.clone(), tmp.join("Playlists")).unwrap();
    let list = db.create_custom_playlist("Exact", &[], None).unwrap();
    let music = tmp.join("Music");
    fs::create_dir_all(&music).unwrap();
    let target = music.join("Café.wav");
    let variant_paths = [music.join("CAFÉ.WAV"), music.join("Cafe\u{301}.wav")];
    fs::write(&target, b"target").unwrap();
    let mut expected = String::from("#EXTM3U\n");
    let mut original = format!("#EXTM3U\n{}\n", target.display());
    for path in variant_paths {
        // A case- or normalization-sensitive volume may store both names.
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(_) => {}
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(err) => panic!("{err}"),
        }
        original.push_str(&format!("{}\n", path.display()));
        if fs::canonicalize(&path).unwrap() != fs::canonicalize(&target).unwrap() {
            expected.push_str(&format!("{}\n", path.display()));
        }
    }
    // Even v4's equal spelling key cannot prove identity for offline aliases.
    let offline = music.join("cafE\u{301}.WAV");
    if !offline.is_file() {
        original.push_str(&format!("{}\n", offline.display()));
        expected.push_str(&format!("{}\n", offline.display()));
    }
    fs::write(&list.path, original).unwrap();
    assert!(db
        .remove_custom_playlist_track(&list.path, target.to_str().unwrap())
        .unwrap());
    assert_eq!(fs::read_to_string(&list.path).unwrap(), expected);
    drop(db);
    let _ = fs::remove_dir_all(tmp);
}

#[test]
fn custom_playlist_removal_serializes_with_append_and_rejects_external_lists() {
    let tmp = unique_temp_dir("playlist-remove-serialized");
    let playlists = tmp.join("Playlists");
    let db = Database::open_in_memory(tmp.clone(), playlists.clone()).unwrap();
    let list = db.create_custom_playlist("Mix", &[], None).unwrap();
    let external = playlists.join(Path::new(&list.path).file_name().unwrap());
    let initial = "#EXTM3U\n#EXTINF:1,A\nTarget.wav\nKeep.wav\n./Target.wav\n";
    fs::write(&external, initial).unwrap();
    fs::write(&list.path, initial).unwrap();
    assert!(db
        .remove_custom_playlist_track(external.to_str().unwrap(), "Target.wav")
        .is_err());
    assert_eq!(fs::read_to_string(&external).unwrap(), initial);
    assert_eq!(fs::read_to_string(&list.path).unwrap(), initial);
    let not_file = db.custom_playlists_dir().join("Directory.m3u8");
    fs::create_dir(&not_file).unwrap();
    assert!(db
        .remove_custom_playlist_track(not_file.to_str().unwrap(), "Target.wav")
        .is_err());

    std::thread::scope(|scope| {
        let remove = scope.spawn(|| db.remove_custom_playlist_track(&list.path, "Target.wav"));
        let append = scope.spawn(|| db.add_custom_playlist_track(&list.path, "Other.wav"));
        assert!(remove.join().unwrap().unwrap());
        assert!(append.join().unwrap().unwrap());
    });
    assert_eq!(
        fs::read_to_string(&list.path).unwrap(),
        "#EXTM3U\nKeep.wav\nOther.wav\n"
    );
    db.delete_custom_playlist(&list.path).unwrap();
    assert!(db
        .remove_custom_playlist_track(&list.path, "Other.wav")
        .is_err());
    assert!(!Path::new(&list.path).exists());
    assert_eq!(fs::read_to_string(external).unwrap(), initial);
    drop(db);
    let _ = fs::remove_dir_all(tmp);
}

#[test]
fn custom_playlist_occurrence_edits_preserve_duplicates_annotations_and_reopen() {
    use crate::db::playlists::PlaylistMoveDirection;

    let tmp = unique_temp_dir("playlist-occurrence-edits");
    let playlists = tmp.join("Playlists");
    let db = Database::open_in_memory(tmp.clone(), playlists.clone()).unwrap();
    let list = db.create_custom_playlist("Mix", &[], None).unwrap();
    let initial = concat!(
        "\u{feff}#EXTM3U\r\n#PLAYLIST:Mix\r\n",
        "#EXTINF:5,Primera\r\nA.wav\r\n",
        "#EXTINF:8,Be\r\nB.wav\r\n",
        "#EXTINF:7,Segunda\r\nA.wav\r\n",
        "#EXTINF:9,Ce\r\nC.wav\r\n",
    );
    fs::write(&list.path, initial.as_bytes()).unwrap();

    assert!(db
        .move_custom_playlist_occurrence(&list.path, 2, PlaylistMoveDirection::Up)
        .unwrap());
    let after_up = concat!(
        "\u{feff}#EXTM3U\r\n#PLAYLIST:Mix\r\n",
        "#EXTINF:5,Primera\r\nA.wav\r\n",
        "#EXTINF:7,Segunda\r\nA.wav\r\n",
        "#EXTINF:8,Be\r\nB.wav\r\n",
        "#EXTINF:9,Ce\r\nC.wav\r\n",
    );
    assert_eq!(fs::read_to_string(&list.path).unwrap(), after_up);

    assert!(db
        .move_custom_playlist_occurrence(&list.path, 0, PlaylistMoveDirection::Down)
        .unwrap());
    let after_down = concat!(
        "\u{feff}#EXTM3U\r\n#PLAYLIST:Mix\r\n",
        "#EXTINF:7,Segunda\r\nA.wav\r\n",
        "#EXTINF:5,Primera\r\nA.wav\r\n",
        "#EXTINF:8,Be\r\nB.wav\r\n",
        "#EXTINF:9,Ce\r\nC.wav\r\n",
    );
    assert_eq!(fs::read_to_string(&list.path).unwrap(), after_down);

    assert!(!db
        .move_custom_playlist_occurrence(&list.path, 0, PlaylistMoveDirection::Up)
        .unwrap());
    assert!(!db
        .move_custom_playlist_occurrence(&list.path, 3, PlaylistMoveDirection::Down)
        .unwrap());
    assert_eq!(fs::read_to_string(&list.path).unwrap(), after_down);

    db.remove_custom_playlist_occurrence(&list.path, 1).unwrap();
    let after_remove = concat!(
        "\u{feff}#EXTM3U\r\n#PLAYLIST:Mix\r\n",
        "#EXTINF:7,Segunda\r\nA.wav\r\n",
        "#EXTINF:8,Be\r\nB.wav\r\n",
        "#EXTINF:9,Ce\r\nC.wav\r\n",
    );
    assert_eq!(fs::read_to_string(&list.path).unwrap(), after_remove);
    assert!(db.remove_custom_playlist_occurrence(&list.path, 3).is_err());
    assert!(db
        .move_custom_playlist_occurrence(&list.path, 3, PlaylistMoveDirection::Up)
        .is_err());
    assert_eq!(fs::read_to_string(&list.path).unwrap(), after_remove);

    drop(db);
    let reopened = Database::open_with_paths(&AppPaths::from_root(tmp.clone(), playlists)).unwrap();
    let custom = reopened.get_custom_playlists().unwrap();
    assert_eq!(custom.len(), 1);
    let names: Vec<String> = reopened
        .get_playlist_entries(&custom[0].path)
        .unwrap()
        .into_iter()
        .map(|path| {
            Path::new(&path)
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(names, vec!["A.wav", "B.wav", "C.wav"]);
    assert_eq!(fs::read_to_string(&custom[0].path).unwrap(), after_remove);
    drop(reopened);
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn custom_playlist_add_keeps_qt_dedup_and_preserves_existing_copies() {
    let tmp = unique_temp_dir("playlist-add-dedup");
    let db = Database::open_in_memory(tmp.clone(), tmp.join("Playlists")).unwrap();
    let list = db.create_custom_playlist("Mix", &[], None).unwrap();
    let initial = concat!(
        "\u{feff}#EXTM3U\r\n",
        "#EXTINF:5,Uno\r\nA.wav\r\n",
        "#EXTINF:7,Dos\r\nA.wav\r\n",
    );
    fs::write(&list.path, initial).unwrap();

    assert!(!db.add_custom_playlist_track(&list.path, "A.wav").unwrap());
    assert!(!db.add_custom_playlist_track(&list.path, "./A.wav").unwrap());
    assert_eq!(fs::read_to_string(&list.path).unwrap(), initial);

    assert!(db.add_custom_playlist_track(&list.path, "B.wav").unwrap());
    assert_eq!(
        fs::read_to_string(&list.path).unwrap(),
        format!("{initial}B.wav\r\n")
    );
    let entries = db.get_playlist_entries(&list.path).unwrap();
    assert_eq!(
        entries
            .iter()
            .filter(|path| path.ends_with("A.wav"))
            .count(),
        2
    );
    assert!(entries.last().unwrap().ends_with("B.wav"));

    db.remove_custom_playlist_occurrence(&list.path, 0).unwrap();
    let saved = fs::read_to_string(&list.path).unwrap();
    assert!(!saved.contains("#EXTINF:5,Uno"));
    assert!(saved.contains("#EXTINF:7,Dos\r\nA.wav\r\nB.wav\r\n"));
    drop(db);
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn custom_playlist_occurrence_edits_reject_external_and_stale_requests() {
    use crate::db::playlists::PlaylistMoveDirection;

    let tmp = unique_temp_dir("playlist-occurrence-reject");
    let playlists = tmp.join("Playlists");
    let db = Database::open_in_memory(tmp.clone(), playlists.clone()).unwrap();
    let list = db
        .create_custom_playlist("Mix", &["A.wav".into(), "B.wav".into()], None)
        .unwrap();
    let initial = fs::read(&list.path).unwrap();
    let external = playlists.join("External.m3u8");
    fs::write(&external, &initial).unwrap();

    assert!(db
        .remove_custom_playlist_occurrence(external.to_str().unwrap(), 0)
        .is_err());
    assert!(db
        .move_custom_playlist_occurrence(external.to_str().unwrap(), 0, PlaylistMoveDirection::Down)
        .is_err());
    assert_eq!(fs::read(&external).unwrap(), initial);

    let not_file = db.custom_playlists_dir().join("Directory.m3u8");
    fs::create_dir(&not_file).unwrap();
    assert!(db
        .remove_custom_playlist_occurrence(not_file.to_str().unwrap(), 0)
        .is_err());
    assert!(db
        .move_custom_playlist_occurrence(not_file.to_str().unwrap(), 0, PlaylistMoveDirection::Up)
        .is_err());

    assert!(db.remove_custom_playlist_occurrence(&list.path, 2).is_err());
    assert!(db
        .move_custom_playlist_occurrence(&list.path, 2, PlaylistMoveDirection::Up)
        .is_err());
    assert_eq!(fs::read(&list.path).unwrap(), initial);
    let leftovers: Vec<_> = fs::read_dir(db.custom_playlists_dir())
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty());
    drop(db);
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn rewriting_a_custom_playlist_preserves_extinf_and_header_comments() {
    let tmp = unique_temp_dir("custom_playlist_rewrite");
    let playlists_dir = tmp.join("Playlists");
    let db = Database::open_in_memory(tmp.clone(), playlists_dir.clone()).expect("open mem db");
    let dir = crate::db::playlists::custom_playlists_dir(&playlists_dir);
    fs::create_dir_all(&dir).expect("create custom dir");
    let path = dir.join("Mix.m3u8");
    fs::write(
        &path,
        "#EXTM3U\r\n#PLAYLIST:Mix\r\n#EXTINF:123,A\r\nC:\\Music\\a.flac\r\n#EXTINF:456,B\r\nC:\\Music\\b.flac\r\n",
    )
    .expect("write playlist");

    db.set_custom_playlist_tracks(
        &path.to_string_lossy(),
        &[
            r"C:\Music\b.flac".to_string(),
            r"C:\Music\c.flac".to_string(),
        ],
    )
    .expect("rewrite playlist");

    let content = fs::read_to_string(&path).expect("read rewritten playlist");
    assert!(content.contains("#PLAYLIST:Mix"));
    let extinf_b = content.find("#EXTINF:456,B").expect("kept EXTINF for b");
    let track_b = content.find(r"C:\Music\b.flac").expect("b present");
    assert!(extinf_b < track_b);
    assert!(!content.contains("#EXTINF:123,A"));
    assert!(content.contains(r"C:\Music\c.flac"));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn custom_playlist_names_are_sanitized_and_duplicates_get_a_suffix() {
    let tmp = unique_temp_dir("custom_playlist_names");
    let playlists_dir = tmp.join("Playlists");
    let db = Database::open_in_memory(tmp.clone(), playlists_dir.clone()).expect("open mem db");

    let first = db
        .create_custom_playlist("Rock/Pop: hits?", &[], None)
        .expect("create");
    assert_eq!(first.name, "Rock-Pop- hits-");
    let second = db
        .create_custom_playlist("Rock/Pop: hits?", &[], None)
        .expect("create duplicate");
    assert_ne!(first.path, second.path);
    assert!(second.path.ends_with("Rock-Pop- hits- (2).m3u8"));
    assert!(db.create_custom_playlist("   ", &[], None).is_err());

    let outside = tmp.join("evil.m3u8");
    assert!(db
        .set_custom_playlist_tracks(&outside.to_string_lossy(), &[])
        .is_err());
    assert!(db
        .delete_custom_playlist(&outside.to_string_lossy())
        .is_err());

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn renames_and_deletes_custom_playlists() {
    let tmp = unique_temp_dir("custom_playlist_rename");
    let playlists_dir = tmp.join("Playlists");
    let db = Database::open_in_memory(tmp.clone(), playlists_dir.clone()).expect("open mem db");

    let created = db
        .create_custom_playlist("Old", &[r"C:\Music\a.flac".to_string()], None)
        .expect("create");
    let same = db
        .rename_custom_playlist(&created.path, "Old")
        .expect("same-name rename");
    assert_eq!(same.path, created.path);

    let renamed = db
        .rename_custom_playlist(&created.path, "New name")
        .expect("rename");
    assert_eq!(renamed.name, "New name");
    assert!(!Path::new(&created.path).exists());
    assert_eq!(renamed.track_paths, created.track_paths);

    db.delete_custom_playlist(&renamed.path).expect("delete");
    assert!(db.get_custom_playlists().expect("list").is_empty());

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn custom_playlist_json_uses_id_for_the_file_path() {
    let playlist = crate::models::CustomPlaylist {
        name: "Mix".to_string(),
        path: r"C:\Music\Ciacco\Playlists\Ciacco\Mix.m3u8".to_string(),
        track_paths: vec![r"C:\Music\a.flac".to_string()],
        created_at: 42,
    };
    let json = serde_json::to_value(&playlist).expect("serialize playlist");
    assert_eq!(json["id"], serde_json::json!(playlist.path));
    assert!(json.get("path").is_none());
    assert_eq!(
        json["trackPaths"][0],
        serde_json::json!(playlist.track_paths[0])
    );
}

#[test]
fn persists_and_restores_settings() {
    let tmp = unique_temp_dir("settings");
    let db = Database::open_at(tmp.clone()).expect("open db");

    let defaults = db.load_settings().expect("load defaults");
    assert_eq!(defaults.theme, "dark");
    assert_eq!(defaults.onboarding_version, 0);
    assert_eq!(defaults.accent_color, "#ededed");
    assert_eq!(defaults.fallback_accent_color, "#8a8a8a");
    assert!(defaults.follow_album_cover_color);
    assert_eq!(defaults.equalizer.preset, "Flat");
    assert!(!defaults.equalizer.enabled);
    assert_eq!(defaults.bloom_intensity, BloomIntensity::Intense);
    assert_eq!(defaults.local_sync_plan, LocalSyncPlan::Lite);
    assert_eq!(defaults.whisper_model_id, "");

    let mut custom = defaults;
    custom.theme = "light".into();
    custom.accent_color = "#ff5500".into();
    custom.follow_album_cover_color = true;
    db.save_settings(&custom).expect("save settings");

    let reloaded = db.load_settings().expect("reload settings");
    assert_eq!(reloaded.theme, "light");
    assert_eq!(reloaded.accent_color, "#ff5500");
    assert!(reloaded.follow_album_cover_color);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn partial_settings_file_keeps_defaults_for_missing_fields() {
    let tmp = unique_temp_dir("settings_partial");
    fs::create_dir_all(&tmp).expect("create app data dir");
    fs::write(
        crate::db::settings::settings_path(&tmp),
        r##"{
            "theme": "light",
            "accentColor": "#ff5500",
            "followAlbumCoverColor": true,
            "volume": 0.6,
            "enableDiscordRichPresence": true,
            "downloadLyricsOnline": true,
            "saveLyricsToLrc": true,
            "downloadArtistInformation": true,
            "gaplessPlayback": true
        }"##,
    )
    .expect("write partial settings");

    let db = Database::open_at(tmp.clone()).expect("open db");
    let merged = db.load_settings().expect("load merged settings");

    assert_eq!(merged.theme, "light");
    assert_eq!(merged.accent_color, "#ff5500");
    assert!(merged.follow_album_cover_color);
    assert_eq!(merged.equalizer.preset, "Flat");
    assert_eq!(merged.local_sync_plan, LocalSyncPlan::Lite);
    assert_eq!(merged.whisper_model_id, "");
    assert_eq!(merged.replay_gain_mode, ReplayGainMode::Off);
    assert_eq!(merged.onboarding_version, 0);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn nested_folders_link_each_root_and_detach_the_parent_first() {
    let tmp = unique_temp_dir("scan-nested");
    let child = tmp.join("Music").join("Album");
    fs::create_dir_all(&child).unwrap();
    write_minimal_wav(&child.join("Nested.wav"));
    let db = Database::open_in_memory(tmp.clone(), tmp.join("Playlists")).unwrap();
    let parent = db.add_folder(tmp.join("Music").to_str().unwrap()).unwrap();
    let nested = db.add_folder(child.to_str().unwrap()).unwrap();
    let indexer = Indexer::new();
    assert_eq!(indexer.index_all_sync(&db).unwrap(), 1);
    assert_eq!(indexer.index_all_sync(&db).unwrap(), 0);
    let link_count = db
        .lock_conn()
        .unwrap()
        .query_row("SELECT COUNT(*) FROM FolderTrack", [], |r| {
            r.get::<_, i64>(0)
        })
        .unwrap();
    assert_eq!(link_count, 2);
    // Removing the parent first must not strand the file without a link.
    db.remove_folder(parent.id).unwrap();
    assert_eq!(db.get_tracks(None).unwrap().len(), 1);
    db.remove_folder(nested.id).unwrap();
    assert!(db.get_tracks(None).unwrap().is_empty());
    drop(db);
    let _ = fs::remove_dir_all(tmp);
}

#[test]
fn full_scan_rereads_sidecars_without_resetting_usage() {
    let tmp = unique_temp_dir("full-scan");
    let music = tmp.join("Music");
    fs::create_dir_all(&music).unwrap();
    let wav = music.join("Fixture.wav");
    write_minimal_wav(&wav);
    let db = Database::open_in_memory(tmp.clone(), tmp.join("Playlists")).unwrap();
    db.add_folder(music.to_str().unwrap()).unwrap();
    let indexer = Indexer::new();
    assert_eq!(indexer.index_all_sync(&db).unwrap(), 1);
    let before = db.get_tracks(None).unwrap().remove(0);
    assert!(!before.has_lyrics);
    db.set_track_rating(before.id, 8).unwrap();
    db.record_track_play(before.id).unwrap();
    fs::write(wav.with_extension("lrc"), "[00:00.00]Texto\n").unwrap();
    assert_eq!(indexer.index_all_sync(&db).unwrap(), 0);
    assert!(!db.get_track_by_id(before.id).unwrap().unwrap().has_lyrics);

    let jobs = crate::jobs::JobManager::new();
    let (_, token) = jobs.create("index", None, None);
    let last = std::cell::Cell::new(0.0);
    let count = indexer
        .scan_library_sync(&db, true, &token, |progress, _| {
            assert!(progress > last.get());
            last.set(progress);
        })
        .unwrap();
    assert_eq!(count, 1);
    let after = db.get_track_by_id(before.id).unwrap().unwrap();
    assert!(after.has_lyrics);
    assert_eq!(after.rating, 8);
    assert_eq!(after.play_count, 1);
    drop(db);
    let _ = fs::remove_dir_all(tmp);
}

#[test]
fn full_scan_preserves_existing_tags_if_drive_goes_offline_after_walk() {
    let tmp = unique_temp_dir("scan-unplug");
    let music = tmp.join("Music");
    fs::create_dir_all(&music).unwrap();
    write_minimal_wav(&music.join("One.wav"));
    write_minimal_wav(&music.join("Two.wav"));
    let db = Database::open_in_memory(tmp.clone(), tmp.join("Playlists")).unwrap();
    db.add_folder(music.to_str().unwrap()).unwrap();
    let indexer = Indexer::new();
    indexer.index_all_sync(&db).unwrap();
    let tracks = db.get_tracks(None).unwrap();
    let hash = db.get_audio_hash(tracks[0].id).unwrap().unwrap();
    fs::remove_file(music.join("Two.wav")).unwrap();
    let jobs = crate::jobs::JobManager::new();
    let (_, token) = jobs.create("index", None, None);
    let indexed = indexer
        .scan_library_sync(&db, true, &token, |fraction, _| {
            if fraction == 0.25 {
                fs::rename(&music, tmp.join("Offline")).unwrap();
            }
        })
        .unwrap();
    assert_eq!(indexed, 0);
    assert_eq!(db.get_tracks(None).unwrap().len(), 2);
    for track in tracks {
        assert_eq!(db.get_audio_hash(track.id).unwrap().as_ref(), Some(&hash));
    }
    drop(db);
    let _ = fs::remove_dir_all(tmp);
}

#[test]
fn cancelled_scan_neither_publishes_new_files_nor_prunes_old_ones() {
    let tmp = unique_temp_dir("cancel-scan");
    let old = tmp.join("Old.wav");
    write_minimal_wav(&old);
    let db = Database::open_in_memory(tmp.clone(), tmp.join("Playlists")).unwrap();
    db.add_folder(tmp.to_str().unwrap()).unwrap();
    let indexer = Indexer::new();
    indexer.index_all_sync(&db).unwrap();
    let old_id = db.get_tracks(None).unwrap()[0].id;
    fs::remove_file(old).unwrap();
    for i in 0..6 {
        write_minimal_wav(&tmp.join(format!("{i}.wav")));
    }
    let jobs = crate::jobs::JobManager::new();
    let (id, token) = jobs.create("index", None, None);
    jobs.start(&id);
    let result = indexer.scan_library_sync(&db, true, &token, |progress, _| {
        if progress >= 0.70 {
            jobs.cancel(&id);
        }
    });
    assert!(token.is_cancelled());
    assert!(result.is_err());
    let tracks = db.get_tracks(None).unwrap();
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].id, old_id);
    assert_eq!(indexer.index_all_sync(&db).unwrap(), 6);
    assert_eq!(db.get_tracks(None).unwrap().len(), 6);
    drop(db);
    let _ = fs::remove_dir_all(tmp);
}

#[test]
fn cancelling_inside_catalog_transaction_rolls_back_partial_removals() {
    let tmp = unique_temp_dir("scan-rollback");
    write_minimal_wav(&tmp.join("One.wav"));
    write_minimal_wav(&tmp.join("Two.wav"));
    let db = Database::open_in_memory(tmp.clone(), tmp.join("Playlists")).unwrap();
    db.add_folder(tmp.to_str().unwrap()).unwrap();
    Indexer::new().index_all_sync(&db).unwrap();
    let missing: Vec<_> = db
        .load_existing_track_index()
        .unwrap()
        .into_iter()
        .map(|(sp, row)| (row.track_id, row.path, sp))
        .collect();
    let checks = std::cell::Cell::new(0);
    let result = db.commit_indexed_batch(
        &[],
        &std::collections::HashMap::new(),
        &[],
        &missing,
        || {
            // The entry checkpoint and first removal pass. Cancel before the next.
            checks.set(checks.get() + 1);
            if checks.get() == 3 {
                return Err(crate::db::DbError::Message("Cancelled".into()));
            }
            Ok(())
        },
        || Ok(()),
    );
    assert!(result.is_err());
    assert_eq!(db.get_tracks(None).unwrap().len(), 2);
    let conn = db.lock_conn().unwrap();
    assert_eq!(
        conn.query_row("SELECT COUNT(*) FROM FolderTrack", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        2
    );
    assert_eq!(
        conn.query_row("SELECT COUNT(*) FROM RemovedTrack", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
    drop(conn);
    drop(db);
    let _ = fs::remove_dir_all(tmp);
}

#[test]
fn removed_folder_cannot_be_restored_by_a_scan_in_progress() {
    let tmp = unique_temp_dir("scan-removed-folder");
    write_minimal_wav(&tmp.join("Fixture.wav"));
    let db = Database::open_in_memory(tmp.clone(), tmp.join("Playlists")).unwrap();
    let folder = db.add_folder(tmp.to_str().unwrap()).unwrap();
    let jobs = crate::jobs::JobManager::new();
    let (_, token) = jobs.create("index", None, None);
    let count = Indexer::new()
        .scan_library_sync(&db, true, &token, |fraction, _| {
            if fraction >= 0.90 {
                db.remove_folder(folder.id).unwrap();
            }
        })
        .unwrap();
    assert_eq!(count, 0);
    assert!(db.get_tracks(None).unwrap().is_empty());
    assert!(db.get_folders().unwrap().is_empty());
    drop(db);
    let _ = fs::remove_dir_all(tmp);
}

#[test]
fn incremental_indexer_scans_skips_unchanged_and_prunes_deleted() {
    let tmp = unique_temp_dir("indexer");
    let music_dir = tmp.join("Music");
    let album_dir = music_dir.join("TestAlbum");
    fs::create_dir_all(&album_dir).expect("create album dir");

    let wav_path = album_dir.join("01 - Silence.wav");
    write_minimal_wav(&wav_path);

    let img: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::from_pixel(600, 400, Rgb([20, 120, 220]));
    img.save(album_dir.join("cover.png"))
        .expect("save cover.png");

    let db = Database::open_at(tmp.clone()).expect("open db");
    let folder = db
        .add_folder(&music_dir.to_string_lossy())
        .expect("add folder");
    assert!(folder.show_in_collection);

    let dup = db
        .add_folder(&music_dir.to_string_lossy().to_uppercase())
        .expect("dup add");
    assert_eq!(dup.id, folder.id);

    let sep_dup = db
        .add_folder(&music_dir.to_string_lossy().replace('\\', "/"))
        .expect("separator-variant add");
    assert_eq!(sep_dup.id, folder.id);

    let indexer = Indexer::new();
    let first_count = indexer.index_all_sync(&db).expect("first index");
    assert_eq!(first_count, 1);

    let tracks = db.get_tracks(None).expect("get_tracks");
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].title, "01 - Silence");
    assert_eq!(tracks[0].mime_type, "audio/wav");

    let cover_dir = db.cover_art_dir();
    assert_eq!(fs::read_dir(&cover_dir).expect("cover dir").count(), 1);

    let second_count = indexer.index_all_sync(&db).expect("second index");
    assert_eq!(second_count, 0);

    fs::remove_file(&wav_path).expect("remove wav");
    let third_count = indexer.index_all_sync(&db).expect("third index");
    assert_eq!(third_count, 0);
    assert!(db.get_tracks(None).expect("empty tracks").is_empty());

    {
        let conn = db.lock_conn().expect("lock");
        let art_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM AlbumArtwork", [], |row| row.get(0))
            .expect("art count");
        assert_eq!(art_count, 0);
    }
    assert_eq!(fs::read_dir(&cover_dir).expect("cover dir").count(), 0);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn extracts_and_resizes_folder_cover_art_to_max_1024px_jpeg() {
    let tmp = unique_temp_dir("cover_art");
    let album_dir = tmp.join("Album");
    let cover_dir = tmp.join("Cache").join("Covers");
    fs::create_dir_all(&album_dir).expect("create album dir");

    let dummy_audio = album_dir.join("track.flac");
    fs::write(&dummy_audio, b"not-a-real-flac").expect("write dummy");

    let img: ImageBuffer<Rgb<u8>, Vec<u8>> =
        ImageBuffer::from_pixel(1600, 1000, Rgb([20, 120, 220]));
    img.save(album_dir.join("folder.png"))
        .expect("save folder.png");

    let artwork_id =
        extract_and_save_cover_art(&dummy_audio, ";My Album;;My Artist;", &cover_dir, None)
            .expect("expected artwork id");

    let saved_path = cover_dir.join(format!("{artwork_id}.jpg"));
    assert!(
        saved_path.exists(),
        "expected cached JPEG at {saved_path:?}"
    );

    let decoded = image::open(&saved_path).expect("decode cached jpeg");
    assert!(decoded.width() <= 1024 && decoded.height() <= 1024);
    assert_eq!(decoded.width(), 1024);
    assert_eq!(decoded.height(), 640);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn jpeg_passthrough_cache_preserves_original_bytes() {
    let tmp = unique_temp_dir("jpeg_passthrough");
    let album_dir = tmp.join("Album");
    let cover_dir = tmp.join("Cache").join("Covers");
    fs::create_dir_all(&album_dir).expect("create album dir");
    let dummy_audio = album_dir.join("track.flac");
    fs::write(&dummy_audio, b"not-a-real-flac").expect("write dummy");

    let img: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::from_pixel(640, 640, Rgb([20, 120, 220]));
    let mut original = Vec::new();
    JpegEncoder::new_with_quality(&mut original, 80)
        .encode(&img, 640, 640, ExtendedColorType::Rgb8)
        .expect("encode clean jpeg");

    let artwork_id = extract_and_save_cover_art(
        &dummy_audio,
        ";Passthrough;;My Artist;",
        &cover_dir,
        Some(&original),
    )
    .expect("expected artwork id");
    let cached = fs::read(cover_dir.join(format!("{artwork_id}.jpg"))).expect("read cached cover");
    assert_eq!(
        cached, original,
        "a direct-cache-safe JPEG must be stored without re-encoding"
    );

    // A JPEG wider than 1024px must be resized, so the cache holds new bytes.
    let wide: ImageBuffer<Rgb<u8>, Vec<u8>> =
        ImageBuffer::from_pixel(1600, 1200, Rgb([200, 120, 20]));
    let mut oversized = Vec::new();
    JpegEncoder::new_with_quality(&mut oversized, 80)
        .encode(&wide, 1600, 1200, ExtendedColorType::Rgb8)
        .expect("encode wide jpeg");
    let artwork_id = extract_and_save_cover_art(
        &dummy_audio,
        ";Oversized;;My Artist;",
        &cover_dir,
        Some(&oversized),
    )
    .expect("expected resized artwork id");
    let resized_path = cover_dir.join(format!("{artwork_id}.jpg"));
    assert_ne!(
        fs::read(&resized_path).expect("read resized cover"),
        oversized,
        "an oversized JPEG must be re-encoded"
    );
    let decoded = image::open(&resized_path).expect("decode resized cover");
    assert_eq!((decoded.width(), decoded.height()), (1024, 768));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn parallel_scan_indexes_eight_tracks_and_both_album_covers() {
    let tmp = unique_temp_dir("parallel_scan");
    let music_dir = tmp.join("Music");
    let album_a = music_dir.join("Album A");
    let album_b = music_dir.join("Album B");
    fs::create_dir_all(&album_a).expect("create album a");
    fs::create_dir_all(&album_b).expect("create album b");

    for i in 1..=4 {
        write_minimal_wav(&album_a.join(format!("a{i}.wav")));
        write_minimal_wav(&album_b.join(format!("b{i}.wav")));
    }
    let cover: ImageBuffer<Rgb<u8>, Vec<u8>> =
        ImageBuffer::from_pixel(300, 300, Rgb([10, 200, 30]));
    cover.save(album_a.join("cover.png")).expect("save cover a");
    cover.save(album_b.join("cover.png")).expect("save cover b");

    let db = Database::open_at(tmp.clone()).expect("open db");
    db.add_folder(&music_dir.to_string_lossy())
        .expect("add folder");
    let indexer = Indexer::new();

    assert_eq!(indexer.index_all_sync(&db).expect("parallel index"), 8);
    let tracks = db.get_tracks(None).expect("get_tracks");
    assert_eq!(tracks.len(), 8);
    for track in &tracks {
        let artwork = track.artwork_id.as_deref().expect("artwork resolved");
        assert!(
            Path::new(artwork).is_file(),
            "expected cached cover at {artwork}"
        );
    }

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn coerces_sqlite_real_and_null_values_across_all_queries() {
    let tmp = unique_temp_dir("real_coercion");
    let db = Database::open_in_memory(tmp.clone(), tmp.join("Playlists")).expect("open mem db");

    {
        let conn = db.lock_conn().expect("lock");
        conn.execute(
            "INSERT INTO Folder (FolderID, Path, SafePath, ShowInCollection)
             VALUES (1, 'C:\\Music', 'c:\\music', 1.0)",
            [],
        )
        .expect("insert folder with real bool");

        conn.execute(
            "INSERT INTO Track (
                TrackID, Artists, Genres, AlbumTitle, AlbumArtists, AlbumKey,
                Path, SafePath, FileName, MimeType,
                FileSize, BitRate, SampleRate,
                TrackTitle, TrackNumber, TrackCount, DiscNumber, DiscCount,
                Duration, Year, HasLyrics,
                DateAdded, DateFileModified, DateLastPlayed,
                IndexingSuccess, Rating, Love, PlayCount, SkipCount,
                ReplayGainTrackGain, ReplayGainTrackPeak,
                ReplayGainAlbumGain, ReplayGainAlbumPeak
            ) VALUES (
                1, ';Boards of Canada;', ';Electronic;;Ambient;', 'Music Has the Right to Children',
                ';Boards of Canada;', ';Music Has the Right to Children;;Boards of Canada;',
                'C:\\Music\\Roygbiv.flac', 'c:\\music\\roygbiv.flac', 'Roygbiv.flac', 'audio/flac',
                25123456.8, 947.6, 44100.0,
                'Roygbiv', 7.0, 18.0, 1.0, 1.0,
                151456.7, 1998.0, 1.0,
                1700000000123.4, 1700000000999.6, 1700000055555.5,
                1, 4.6, 1.0, 12.4, 2.6,
                -6, 0.98, -5.5, 1
            )",
            [],
        )
        .expect("insert track with REAL columns");

        conn.execute(
            "INSERT INTO AlbumArtwork (AlbumKey, ArtworkID, IsManuallySet)
             VALUES (';Music Has the Right to Children;;Boards of Canada;', 'album-mhtrtc', 0.0)",
            [],
        )
        .expect("insert album art");

        conn.execute(
            "INSERT INTO ArtistArtwork (Artist, ArtworkID, IsManuallySet)
             VALUES ('Boards of Canada', 'artist-boc', 0.0)",
            [],
        )
        .expect("insert artist art");
    }

    let folders = db.get_folders().expect("get_folders");
    assert_eq!(folders.len(), 1);
    assert!(folders[0].show_in_collection);

    let tracks = db.get_tracks(None).expect("get_tracks with REALs");
    assert_eq!(tracks.len(), 1);
    let t = &tracks[0];
    assert_eq!(t.duration_ms, 151457);
    assert_eq!(t.bit_rate, 948);
    assert_eq!(t.sample_rate, 44100);
    assert_eq!(t.file_size, 25123457);
    assert_eq!(t.track_number, 7);
    assert_eq!(t.track_count, 18);
    assert_eq!(t.disc_number, 1);
    assert_eq!(t.disc_count, 1);
    assert_eq!(t.year, 1998);
    assert_eq!(t.rating, 9);
    assert_eq!(t.love, 1);
    assert_eq!(t.play_count, 12);
    assert_eq!(t.skip_count, 3);
    assert_eq!(t.date_added, 1700000000123);
    assert_eq!(t.date_last_played, 1700000055556);
    assert!(t.has_lyrics);
    assert_eq!(t.replay_gain_track_gain, Some(-6.0));
    assert_eq!(t.replay_gain_track_peak, Some(0.98));
    assert_eq!(t.replay_gain_album_gain, Some(-5.5));
    assert_eq!(t.replay_gain_album_peak, Some(1.0));

    assert!(db.get_track_by_id(1).expect("get_track_by_id").is_some());
    assert!(db
        .get_track_by_path("C:\\Music\\Roygbiv.flac")
        .expect("get_track_by_path")
        .is_some());

    let albums = db.get_albums(None).expect("get_albums");
    assert_eq!(albums.len(), 1);
    assert_eq!(albums[0].duration_ms, 151457);

    let artists = db.get_artists(None).expect("get_artists");
    assert_eq!(artists.len(), 1);
    assert_eq!(artists[0].name, "Boards of Canada");

    let genres = db.get_genres().expect("get_genres");
    assert_eq!(genres.len(), 2);

    assert_eq!(
        db.get_tracks(Some("roygbiv")).expect("search tracks").len(),
        1
    );
    assert_eq!(
        db.get_albums(Some("children"))
            .expect("search albums")
            .len(),
        1
    );
    assert_eq!(
        db.get_artists(Some("canada"))
            .expect("search artists")
            .len(),
        1
    );

    let index = db
        .load_existing_track_index()
        .expect("load_existing_track_index");
    let entry = index
        .get("c:\\music\\roygbiv.flac")
        .expect("indexed entry exists");
    assert_eq!(entry.date_file_modified, 1700000001000);
    assert_eq!(entry.file_size, 25123457);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn records_plays_skips_and_queries_recently_played_most_played_and_loved() {
    let tmp = unique_temp_dir("listening_stats");
    let db = Database::open_in_memory(tmp.clone(), tmp.join("Playlists")).expect("open mem db");

    {
        let conn = db.lock_conn().expect("lock");
        let seed_tracks = [
            (
                1,
                "Zebra Song",
                "C:\\Music\\zebra.flac",
                "c:\\music\\zebra.flac",
                1,
            ),
            (
                2,
                "alpha song",
                "C:\\Music\\alpha.flac",
                "c:\\music\\alpha.flac",
                1,
            ),
            (
                3,
                "Middle Track",
                "C:\\Music\\middle.flac",
                "c:\\music\\middle.flac",
                -1,
            ),
            (
                4,
                "Unplayed Track",
                "C:\\Music\\unplayed.flac",
                "c:\\music\\unplayed.flac",
                0,
            ),
        ];
        for (id, title, path, safe_path, love) in seed_tracks {
            conn.execute(
                "INSERT INTO Track (
                    TrackID, TrackTitle, Path, SafePath, FileName,
                    Duration, IndexingSuccess, Love, PlayCount, SkipCount, DateLastPlayed
                ) VALUES (?1, ?2, ?3, ?4, ?2, 180000, 1, ?5, 0, 0, 0)",
                params![id, title, path, safe_path, love],
            )
            .expect("insert track");
        }
        conn.execute(
            "INSERT INTO TrackStatistic (Path, SafePath, Rating, Love, PlayCount, SkipCount, DateLastPlayed)
             VALUES ('C:\\Music\\zebra.flac', 'c:\\music\\zebra.flac', 0, 1, 0, 0, 0)",
            [],
        )
        .expect("insert track statistic");
    }

    db.record_track_play(1).expect("play 1a");
    std::thread::sleep(std::time::Duration::from_millis(5));
    db.record_track_play(2).expect("play 2a");
    db.record_track_play(2).expect("play 2b");
    db.record_track_play(2).expect("play 2c");
    std::thread::sleep(std::time::Duration::from_millis(5));
    db.record_track_play(1).expect("play 1b");
    std::thread::sleep(std::time::Duration::from_millis(5));
    db.record_track_play(3).expect("play 3a");

    db.record_track_skip(1).expect("skip 1");
    db.record_track_skip(3).expect("skip 3a");
    db.record_track_skip(3).expect("skip 3b");

    let t1 = db.get_track_by_id(1).unwrap().unwrap();
    assert_eq!(t1.play_count, 2);
    assert_eq!(t1.skip_count, 1);
    assert!(t1.date_last_played > 0);

    let t3 = db.get_track_by_id(3).unwrap().unwrap();
    assert_eq!(t3.play_count, 1);
    assert_eq!(t3.skip_count, 2);

    {
        let conn = db.lock_conn().expect("lock");
        let (stat_plays, stat_skips, stat_last): (i32, i32, i64) = conn
            .query_row(
                "SELECT PlayCount, SkipCount, DateLastPlayed FROM TrackStatistic WHERE SafePath = 'c:\\music\\zebra.flac'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .expect("query track statistic");
        assert_eq!(stat_plays, 2);
        assert_eq!(stat_skips, 1);
        assert_eq!(stat_last, t1.date_last_played);
    }

    let recent = db.get_recently_played(10).expect("get_recently_played");
    let recent_ids: Vec<i64> = recent.iter().map(|t| t.id).collect();
    assert_eq!(recent_ids, vec![3, 1, 2]);
    assert_eq!(db.get_recently_played(2).unwrap().len(), 2);

    let most = db.get_most_played(10).expect("get_most_played");
    let most_ids: Vec<i64> = most.iter().map(|t| t.id).collect();
    assert_eq!(most_ids, vec![2, 1, 3]);
    assert_eq!(db.get_most_played(2).unwrap().len(), 2);

    let loved = db.get_loved_tracks().expect("get_loved_tracks");
    let loved_titles: Vec<&str> = loved.iter().map(|t| t.title.as_str()).collect();
    assert_eq!(loved_titles, vec!["alpha song", "Zebra Song"]);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn parent_and_child_folder_indexing_and_removal_preserves_covered_tracks() {
    let tmp = unique_temp_dir("parent_child_folders");
    let music_dir = tmp.join("Music");
    let child_dir = music_dir.join("idk");
    let other_dir = music_dir.join("other");
    fs::create_dir_all(&child_dir).expect("create child dir");
    fs::create_dir_all(&other_dir).expect("create other dir");

    let child_wav = child_dir.join("child_track.wav");
    let other_wav = other_dir.join("other_track.wav");
    write_minimal_wav(&child_wav);
    write_minimal_wav(&other_wav);

    let db = Database::open_at(tmp.clone()).expect("open db");
    let indexer = Indexer::new();

    let child_with_slash = format!(
        "{}{}",
        child_dir.to_string_lossy(),
        std::path::MAIN_SEPARATOR
    );
    let child_folder = db.add_folder(&child_with_slash).expect("add child folder");
    assert_eq!(child_folder.path, child_dir.to_string_lossy());
    let child_dup = db
        .add_folder(&child_dir.to_string_lossy())
        .expect("re-add child folder");
    assert_eq!(child_dup.id, child_folder.id);

    assert_eq!(indexer.index_all_sync(&db).expect("index child"), 1);
    assert_eq!(db.get_tracks(None).expect("tracks after child").len(), 1);

    let parent_folder = db
        .add_folder(&music_dir.to_string_lossy())
        .expect("add parent folder");
    assert_eq!(indexer.index_all_sync(&db).expect("index parent"), 1);

    let tracks = db.get_tracks(None).expect("tracks after parent");
    assert_eq!(tracks.len(), 2);

    {
        let conn = db.lock_conn().expect("lock");
        let linked_to_parent: i64 = conn
            .query_row(
                "SELECT COUNT(DISTINCT TrackID) FROM FolderTrack WHERE FolderID = ?1",
                params![parent_folder.id],
                |row| row.get(0),
            )
            .expect("count parent links");
        assert_eq!(linked_to_parent, 2);
    }

    db.remove_folder(child_folder.id)
        .expect("remove child folder");
    let remaining_tracks = db.get_tracks(None).expect("tracks after removing child");
    assert_eq!(remaining_tracks.len(), 2);
    assert!(remaining_tracks.iter().any(|t| t.title == "child_track"));
    assert!(remaining_tracks.iter().any(|t| t.title == "other_track"));

    db.remove_folder(parent_folder.id)
        .expect("remove parent folder");
    assert!(db
        .get_tracks(None)
        .expect("tracks after removing parent")
        .is_empty());

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn removing_a_folder_prunes_orphaned_album_artwork_and_cached_jpegs() {
    let tmp = unique_temp_dir("folder_art_prune");
    let music_dir = tmp.join("Music");
    for name in ["a", "b", "c"] {
        let dir = music_dir.join(name);
        fs::create_dir_all(&dir).expect("create album dir");
        write_minimal_wav(&dir.join(format!("{name}.wav")));
        let img: ImageBuffer<Rgb<u8>, Vec<u8>> =
            ImageBuffer::from_pixel(80, 80, Rgb([40, 90, 160]));
        img.save(dir.join("cover.png")).expect("save cover.png");
    }

    let db = Database::open_at(tmp.clone()).expect("open db");
    let mut folder_ids = Vec::new();
    for name in ["a", "b", "c"] {
        let folder = db
            .add_folder(&music_dir.join(name).to_string_lossy())
            .expect("add folder");
        folder_ids.push(folder.id);
    }
    Indexer::new().index_all_sync(&db).expect("index");

    let art_rows = |db: &Database| -> Vec<(String, String, i64)> {
        let conn = db.lock_conn().expect("lock");
        let mut stmt = conn
            .prepare(
                "SELECT AlbumKey, COALESCE(ArtworkID, ''), COALESCE(IsManuallySet, 0)
                 FROM AlbumArtwork",
            )
            .expect("prepare");
        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            })
            .expect("query")
            .filter_map(Result::ok)
            .collect();
        rows
    };
    let art_for = |suffix: &str, rows: &[(String, String, i64)]| -> String {
        rows.iter()
            .find(|(key, _, _)| key.ends_with(suffix))
            .map(|(_, id, _)| id.clone())
            .expect("artwork row for track")
    };

    let before = art_rows(&db);
    let art_a = art_for("a.wav", &before);
    let art_b = art_for("b.wav", &before);
    let cover_dir = db.cover_art_dir();
    assert!(cover_dir.join(format!("{art_a}.jpg")).exists());
    assert!(cover_dir.join(format!("{art_b}.jpg")).exists());

    {
        let conn = db.lock_conn().expect("lock");
        conn.execute(
            "UPDATE AlbumArtwork SET IsManuallySet = 1 WHERE AlbumKey LIKE '%b.wav'",
            [],
        )
        .expect("mark manual artwork");
    }

    db.remove_folder(folder_ids[0]).expect("remove folder a");

    assert_eq!(db.get_tracks(None).expect("tracks").len(), 2);
    let after = art_rows(&db);
    assert!(
        !after.iter().any(|(key, _, _)| key.ends_with("a.wav")),
        "orphaned artwork row for folder A was not pruned"
    );
    let manual = after
        .iter()
        .find(|(key, _, _)| key.ends_with("b.wav"))
        .expect("manual artwork must survive");
    assert_eq!(manual.2, 1);
    assert!(after.iter().any(|(key, _, _)| key.ends_with("c.wav")));
    assert!(!cover_dir.join(format!("{art_a}.jpg")).exists());
    assert!(cover_dir.join(format!("{art_b}.jpg")).exists());

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn changing_album_key_prunes_the_previous_artwork_unless_manual() {
    let tmp = unique_temp_dir("album_key_art_prune");
    let album_dir = tmp.join("Album");
    fs::create_dir_all(&album_dir).expect("create album dir");
    let wav = album_dir.join("song.wav");
    write_minimal_wav(&wav);
    let img: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::from_pixel(80, 80, Rgb([40, 90, 160]));
    img.save(album_dir.join("cover.png"))
        .expect("save cover.png");

    let db = Database::open_at(tmp.clone()).expect("open db");
    db.add_folder(&album_dir.to_string_lossy())
        .expect("add folder");
    let indexer = Indexer::new();

    let write_sidecar = |album: &str| {
        fs::write(
            wav.with_file_name("song.wav.ciacco.json"),
            format!(r#"{{"album":"{album}","artists":["Artist"]}}"#),
        )
        .expect("write sidecar");
    };
    let art_rows = |db: &Database| -> Vec<(String, String, i64)> {
        let conn = db.lock_conn().expect("lock");
        let mut stmt = conn
            .prepare(
                "SELECT AlbumKey, COALESCE(ArtworkID, ''), COALESCE(IsManuallySet, 0)
                 FROM AlbumArtwork",
            )
            .expect("prepare");
        stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })
        .expect("query")
        .collect::<Result<Vec<_>, _>>()
        .expect("collect")
    };
    let key_for = |album: &str| compute_album_key(album, &[], &["Artist".to_string()]);
    let cover_dir = db.cover_art_dir();

    write_sidecar("Album A");
    indexer.index_all_sync(&db).expect("first scan");
    let key_a = key_for("Album A");
    let row_a = art_rows(&db)
        .into_iter()
        .find(|(key, _, _)| key == &key_a)
        .expect("artwork for album A");
    assert!(cover_dir.join(format!("{}.jpg", row_a.1)).exists());

    // Retag to album B and change the file size so the incremental scan updates it.
    write_sidecar("Album B");
    write_minimal_wav_with_samples(&wav, 8820);
    indexer.index_all_sync(&db).expect("second scan");
    let key_b = key_for("Album B");
    let rows_b = art_rows(&db);
    assert!(
        !rows_b.iter().any(|(key, _, _)| key == &key_a),
        "old AlbumArtwork row must be pruned"
    );
    let row_b = rows_b
        .iter()
        .find(|(key, _, _)| key == &key_b)
        .expect("artwork for album B");
    assert!(cover_dir.join(format!("{}.jpg", row_b.1)).exists());
    assert!(
        !cover_dir.join(format!("{}.jpg", row_a.1)).exists(),
        "old cached JPEG must be removed after commit"
    );

    // A manually chosen cover for album B survives a later AlbumKey change.
    {
        let conn = db.lock_conn().expect("lock");
        conn.execute(
            "UPDATE AlbumArtwork SET IsManuallySet = 1 WHERE AlbumKey = ?1",
            params![key_b],
        )
        .expect("mark manual");
    }
    write_sidecar("Album C");
    write_minimal_wav_with_samples(&wav, 13230);
    indexer.index_all_sync(&db).expect("third scan");
    let key_c = key_for("Album C");
    let rows_c = art_rows(&db);
    let manual_b = rows_c
        .iter()
        .find(|(key, _, _)| key == &key_b)
        .expect("manual artwork for album B must survive");
    assert_eq!(manual_b.2, 1);
    assert!(cover_dir.join(format!("{}.jpg", manual_b.1)).exists());
    assert!(rows_c.iter().any(|(key, _, _)| key == &key_c));

    drop(db);
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn newer_schema_version_is_not_downgraded() {
    let tmp = unique_temp_dir("newer_schema");
    {
        let db = Database::open_at(tmp.clone()).expect("open db");
        db.lock_conn()
            .expect("lock")
            .pragma_update(None, "user_version", 99)
            .expect("stamp 99");
    }

    let db = Database::open_at(tmp.clone()).expect("reopen db");
    let version: i32 = db
        .lock_conn()
        .expect("lock")
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .expect("user_version");
    assert_eq!(version, 99, "a newer database must not be downgraded");

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn artist_enrichment_methods_do_not_create_schema_on_newer_databases() {
    let tmp = unique_temp_dir("artist_cache_newer_schema");
    {
        let db = Database::open_at(tmp.clone()).expect("open db");
        db.lock_conn()
            .expect("lock")
            .execute_batch(
                "DROP TABLE plugin_artist_cache;
                 PRAGMA user_version = 99;",
            )
            .expect("prepare newer schema without cache table");
    }

    let db = Database::open_at(tmp.clone()).expect("reopen newer db");
    assert!(db
        .get_cached_artist_enrichment("artist")
        .expect("get enrichment")
        .is_none());
    assert!(db
        .list_cached_artist_photos()
        .expect("list photos")
        .is_empty());
    assert_eq!(
        db.prune_stale_artist_enrichment(10)
            .expect("prune enrichment"),
        0
    );
    assert!(db
        .upsert_artist_enrichment(&PluginArtistCacheRow {
            artist_key: "artist".into(),
            plugin_id: "plugin".into(),
            ..Default::default()
        })
        .is_err());

    let conn = db.lock_conn().expect("lock");
    let version: i32 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .expect("user_version");
    assert_eq!(version, 99);
    for name in ["plugin_artist_cache", "idx_plugin_artist_cache_fetched"] {
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name = ?1",
                params![name],
                |row| row.get(0),
            )
            .expect("sqlite_master");
        assert_eq!(count, 0, "{name} must not be created on a newer schema");
    }
    drop(conn);
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn sibling_folders_are_strictly_isolated_by_path_boundary() {
    assert_eq!(
        safe_path("C:\\Users\\You\\Music\\"),
        "c:\\users\\you\\music"
    );
    assert_eq!(safe_path("C:\\"), "c:\\");
    assert_eq!(safe_path("/"), "/");
    assert!(is_path_under_folder(
        "c:\\users\\you\\music\\idk\\song.flac",
        "c:\\users\\you\\music"
    ));
    assert!(!is_path_under_folder(
        "c:\\users\\you\\music2\\song.flac",
        "c:\\users\\you\\music"
    ));
    assert!(is_path_under_folder("/music/a.flac", "/"));
    assert!(is_path_under_folder("c:\\a.flac", "c:\\"));

    let tmp = unique_temp_dir("sibling_folders");
    let music_dir = tmp.join("Music");
    let music2_dir = tmp.join("Music2");
    fs::create_dir_all(&music_dir).expect("create Music");
    fs::create_dir_all(&music2_dir).expect("create Music2");

    let track1 = music_dir.join("in_music.wav");
    let track2 = music2_dir.join("in_music2.wav");
    write_minimal_wav(&track1);
    write_minimal_wav(&track2);

    let db = Database::open_at(tmp.clone()).expect("open db");
    let indexer = Indexer::new();

    let f_music = db
        .add_folder(&music_dir.to_string_lossy())
        .expect("add Music");
    let f_music2 = db
        .add_folder(&music2_dir.to_string_lossy())
        .expect("add Music2");

    assert_eq!(indexer.index_all_sync(&db).expect("index both"), 2);
    assert_eq!(db.get_tracks(None).expect("2 tracks").len(), 2);

    {
        let conn = db.lock_conn().expect("lock");
        conn.execute(
            "UPDATE Folder SET ShowInCollection = 0 WHERE FolderID = ?1",
            params![f_music2.id],
        )
        .expect("hide Music2");
    }
    assert_eq!(indexer.index_all_sync(&db).expect("reindex Music only"), 0);
    assert_eq!(db.get_tracks(None).expect("still 2 tracks").len(), 2);

    // A hidden root that goes offline is not part of this scan.
    fs::rename(&music2_dir, tmp.join("Offline")).unwrap();
    assert_eq!(indexer.index_all_sync(&db).unwrap(), 0);
    assert_eq!(db.get_tracks(None).unwrap().len(), 2);

    db.remove_folder(f_music2.id).expect("remove Music2");
    let remaining = db.get_tracks(None).expect("1 track remaining");
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].title, "in_music");

    db.remove_folder(f_music.id).expect("remove Music");
    assert!(db.get_tracks(None).expect("0 tracks").is_empty());

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn keeps_tracks_of_missing_folder_and_restores_stats_on_reinsert() {
    let tmp = unique_temp_dir("missing_folder");
    let music_dir = tmp.join("Music");
    fs::create_dir_all(&music_dir).expect("create music dir");
    let wav_path = music_dir.join("song.wav");
    write_minimal_wav(&wav_path);

    let db = Database::open_at(tmp.clone()).expect("open db");
    db.add_folder(&music_dir.to_string_lossy())
        .expect("add folder");
    let indexer = Indexer::new();
    indexer.index_all_sync(&db).expect("first index");
    let id = db.get_tracks(None).unwrap()[0].id;
    db.set_track_love(id, 1).expect("love");
    db.record_track_play(id).expect("play");

    let moved = tmp.join("Unplugged");
    fs::rename(&music_dir, &moved).expect("unplug");
    indexer.index_all_sync(&db).expect("index missing folder");
    assert_eq!(db.get_tracks(None).unwrap().len(), 1);
    fs::rename(&moved, &music_dir).expect("replug");

    fs::remove_file(&wav_path).expect("remove wav");
    indexer.index_all_sync(&db).expect("prune");
    assert!(db.get_tracks(None).unwrap().is_empty());
    write_minimal_wav(&wav_path);
    indexer.index_all_sync(&db).expect("reindex");
    let tracks = db.get_tracks(None).unwrap();
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].love, 1);
    assert_eq!(tracks[0].play_count, 1);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn audio_hash_follows_the_recording_and_keeps_its_app_private_lyrics() {
    let tmp = unique_temp_dir("audio_hash");
    let music_dir = tmp.join("Music");
    fs::create_dir_all(&music_dir).expect("create music dir");
    let wav_path = music_dir.join("hash.wav");
    write_minimal_wav(&wav_path);

    let db = Database::open_at(tmp.clone()).expect("open db");
    db.add_folder(&music_dir.to_string_lossy())
        .expect("add folder");
    Indexer::new().index_all_sync(&db).expect("index");

    let track = db.get_tracks(None).expect("tracks").remove(0);
    let hash = db
        .get_audio_hash(track.id)
        .expect("hash")
        .expect("indexer computed the audio hash");
    assert_eq!(
        hash,
        crate::sync::manifest::compute_partial_sha256(&wav_path).expect("expected hash")
    );

    {
        let conn = db.lock_conn().expect("lock");
        conn.execute("UPDATE Track SET AudioHash = NULL", [])
            .expect("clear hash");
    }
    assert_eq!(db.backfill_audio_hashes().expect("backfill"), 1);
    assert_eq!(
        db.get_audio_hash(track.id).expect("hash").as_deref(),
        Some(hash.as_str())
    );

    db.save_lyrics_by_hash(
        &hash,
        &wav_path.to_string_lossy(),
        "[00:01.00]Hola\n",
        "lrclib",
    )
    .expect("save lyrics");

    let moved_dir = tmp.join("Renamed");
    fs::create_dir_all(&moved_dir).expect("create renamed dir");
    let moved = moved_dir.join("hash.wav");
    fs::rename(&wav_path, &moved).expect("move file");
    {
        let conn = db.lock_conn().expect("lock");
        conn.execute(
            "UPDATE Track SET Path = ?1, SafePath = ?2 WHERE TrackID = ?3",
            params![
                moved.to_string_lossy(),
                safe_path(&moved.to_string_lossy()),
                track.id
            ],
        )
        .expect("repoint track");
    }

    let stored = db
        .get_lyrics_by_hash(&hash)
        .expect("app lyrics")
        .expect("lyrics survive the rename");
    assert_eq!(stored.lrc, "[00:01.00]Hola\n");
    assert_eq!(stored.source, "lrclib");

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn stats_follow_the_audio_hash_when_a_folder_is_renamed() {
    let tmp = unique_temp_dir("stats_rename");
    let music_dir = tmp.join("Music");
    fs::create_dir_all(&music_dir).expect("create music dir");
    write_minimal_wav(&music_dir.join("song.wav"));

    let db = Database::open_at(tmp.clone()).expect("open db");
    let old_folder = db
        .add_folder(&music_dir.to_string_lossy())
        .expect("add folder");
    let indexer = Indexer::new();
    indexer.index_all_sync(&db).expect("index");
    let track = db.get_tracks(None).expect("tracks").remove(0);
    db.set_track_rating(track.id, 9).expect("rate");
    db.set_track_love(track.id, 1).expect("love");
    db.record_track_play(track.id).expect("play");

    // Rename the whole library folder: every SafePath changes, the AudioHash does not.
    let moved_dir = tmp.join("Moved");
    fs::rename(&music_dir, &moved_dir).expect("rename folder");
    db.add_folder(&moved_dir.to_string_lossy())
        .expect("add moved folder");
    indexer.index_all_sync(&db).expect("reindex");

    let moved = db
        .get_tracks(None)
        .expect("tracks")
        .into_iter()
        .find(|t| t.path.starts_with(moved_dir.to_string_lossy().as_ref()))
        .expect("moved track indexed");
    assert_eq!(moved.rating, 9, "0..10 rating follows the recording");
    assert_eq!(moved.love, 1);
    assert_eq!(moved.play_count, 1);

    // Dropping the old (now missing) folder leaves only the moved copy, stats intact.
    db.remove_folder(old_folder.id).expect("remove old folder");
    let tracks = db.get_tracks(None).expect("tracks");
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].play_count, 1);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn backfill_audio_hashes_does_not_retry_unreadable_paths() {
    let tmp = unique_temp_dir("audio_hash_missing");
    let missing = tmp.join("missing.wav");

    let db = Database::open_at(tmp.clone()).expect("open db");
    {
        let conn = db.lock_conn().expect("lock");
        conn.execute(
            "INSERT INTO Track (Path, SafePath, FileName, TrackTitle, AudioHash)
             VALUES (?1, ?2, 'missing.wav', 'Missing', NULL)",
            params![
                missing.to_string_lossy(),
                safe_path(&missing.to_string_lossy())
            ],
        )
        .expect("insert missing track");
    }

    assert_eq!(db.backfill_audio_hashes().expect("backfill"), 0);
    let hash: Option<String> = {
        let conn = db.lock_conn().expect("lock");
        conn.query_row(
            "SELECT AudioHash FROM Track WHERE FileName = 'missing.wav'",
            [],
            |row| row.get(0),
        )
        .expect("read hash")
    };
    assert_eq!(hash.as_deref(), Some(""));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn stores_analyses_by_hash_and_ranks_similar_tracks() {
    let tmp = unique_temp_dir("analysis");
    let music_dir = tmp.join("Music");
    fs::create_dir_all(&music_dir).expect("create music dir");
    write_minimal_wav(&music_dir.join("a.wav"));
    write_minimal_wav(&music_dir.join("b.wav"));

    let db = Database::open_at(tmp.clone()).expect("open db");
    db.add_folder(&music_dir.to_string_lossy())
        .expect("add folder");
    Indexer::new().index_all_sync(&db).expect("index");
    let tracks = db.get_tracks(None).expect("tracks");
    assert_eq!(tracks.len(), 2);
    let a = tracks
        .iter()
        .find(|track| track.file_name == "a.wav")
        .expect("a.wav");
    let b = tracks
        .iter()
        .find(|track| track.file_name == "b.wav")
        .expect("b.wav");
    db.set_audio_hash(a.id, "hash-a").expect("hash a");
    db.set_audio_hash(b.id, "hash-b").expect("hash b");

    let analysis = TrackAnalysis {
        audio_hash: "hash-a".into(),
        track_path: a.path.clone(),
        file_size: a.file_size as i64,
        file_mtime: 1,
        bpm: 92.0,
        key_root: 9,
        mode: "minor".into(),
        key: "A minor".into(),
        energy: 0.31,
        valence: 0.42,
        arousal: 0.5,
        instrumentalness: 0.25,
        mood_label: "melancólico".into(),
        mood_source: "dsp".into(),
        mood_confidence: 0.4,
        tags: vec!["ambient".into(), "nocturnal".into()],
        clap_embedding: Vec::new(),
        sampled: false,
        analyzer_version: 1,
        analyzed_at: 123,
        features: AnalysisFeatures {
            spectral_centroid: 800.0,
            ..Default::default()
        },
    };
    db.save_track_analysis(&analysis).expect("save analysis");
    let loaded = db
        .get_track_analysis("hash-a")
        .expect("load")
        .expect("analysis");
    assert_eq!(loaded.key, "A minor");
    assert_eq!(loaded.mood_label, "melancólico");
    assert_eq!(loaded.features.spectral_centroid, 800.0);
    assert!(db.get_track_analysis("missing").expect("missing").is_none());

    let mut updated = analysis.clone();
    updated.bpm = 120.0;
    updated.mood_label = "alegre".into();
    db.save_track_analysis(&updated).expect("update analysis");
    assert_eq!(
        db.get_track_analysis("hash-a")
            .expect("reload")
            .unwrap()
            .bpm,
        120.0
    );

    let mut second = updated.clone();
    second.audio_hash = "hash-b".into();
    second.track_path = b.path.clone();
    db.save_track_analysis(&second)
        .expect("save second analysis");
    assert_eq!(db.count_mood_tracks().expect("mood count"), 2);

    let similar = db.find_similar_tracks(a.id, 10).expect("similar");
    assert_eq!(similar.len(), 1);
    assert_eq!(similar[0].track.id, b.id);
    assert!(similar[0].score > 0.0);

    assert_eq!(
        db.get_track_by_audio_hash("hash-b").unwrap().unwrap().id,
        b.id
    );
    assert!(db.get_track_by_audio_hash("").unwrap().is_none());
    updated.clap_embedding = vec![1.0; crate::ml::clap::CLAP_EMBED_DIM];
    second.clap_embedding = vec![-1.0; crate::ml::clap::CLAP_EMBED_DIM];
    db.save_track_analysis(&updated).unwrap();
    db.save_track_analysis(&second).unwrap();
    assert!(db.find_similar_tracks(a.id, 10).unwrap()[0].score < similar[0].score);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn clap_embedding_tags_instrumentalness_and_joined_analyses_roundtrip() {
    let tmp = unique_temp_dir("clap_embedding");
    let music_dir = tmp.join("Music");
    fs::create_dir_all(&music_dir).expect("create music dir");
    write_minimal_wav(&music_dir.join("01_clap.wav"));
    write_minimal_wav(&music_dir.join("02_no_analysis.wav"));

    let db = Database::open_at(tmp.clone()).expect("open db");
    db.add_folder(&music_dir.to_string_lossy())
        .expect("add folder");
    Indexer::new().index_all_sync(&db).expect("index");

    let tracks = db.get_tracks(None).expect("tracks");
    let track = tracks
        .iter()
        .find(|t| t.file_name == "01_clap.wav")
        .expect("01_clap.wav");
    db.set_audio_hash(track.id, "clap-hash-1")
        .expect("set hash");

    let embedding: Vec<f32> = (0..512)
        .map(|i| ((i as f32) - 255.5) * 0.003_906_25)
        .collect();
    let analysis = TrackAnalysis {
        audio_hash: "clap-hash-1".into(),
        track_path: track.path.clone(),
        file_size: track.file_size as i64,
        file_mtime: 99,
        bpm: 128.5,
        key_root: 0,
        mode: "major".into(),
        key: "C major".into(),
        energy: 0.85,
        valence: 0.72,
        arousal: 0.79,
        instrumentalness: 0.91,
        mood_label: "euphoric".into(),
        mood_source: "clap-v2".into(),
        mood_confidence: 0.93,
        tags: vec![
            "electronic".into(),
            "uplifting".into(),
            "instrumental".into(),
        ],
        clap_embedding: embedding.clone(),
        sampled: true,
        analyzer_version: 2,
        analyzed_at: 1_700_000_000_000,
        features: AnalysisFeatures::default(),
    };
    db.save_track_analysis(&analysis)
        .expect("save clap analysis");

    let loaded = db
        .get_track_analysis("clap-hash-1")
        .expect("get analysis")
        .expect("present");
    assert!((loaded.instrumentalness - 0.91).abs() < 1e-6);
    assert_eq!(loaded.tags, vec!["electronic", "uplifting", "instrumental"]);
    assert_eq!(loaded.clap_embedding.len(), 512);
    for (got, expected) in loaded.clap_embedding.iter().zip(embedding.iter()) {
        assert_eq!(got.to_bits(), expected.to_bits());
    }

    let joined = db
        .get_all_analyses_with_tracks()
        .expect("get_all_analyses_with_tracks");
    assert_eq!(joined.len(), 1);
    assert_eq!(joined[0].0.id, track.id);
    assert_eq!(joined[0].1.clap_embedding, embedding);
    assert_eq!(joined[0].1.tags, loaded.tags);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn eq_device_profiles_and_track_overrides_roundtrip() {
    let tmp = unique_temp_dir("eq_profiles");
    let db = Database::open_at(tmp.clone()).expect("open db");

    assert!(db
        .get_device_eq_profile("HD 600")
        .expect("missing device")
        .is_none());
    assert!(db
        .get_track_eq_override("hash-1")
        .expect("missing override")
        .is_none());

    let device_eq = EqSettings {
        enabled: true,
        preset: "Harman".into(),
        bands: [1.5, 1.0, 0.0, -0.5, 0.0, 0.5, 1.0, 1.5, 1.0, 0.0],
        parametric_bands: vec![ParametricFilter {
            kind: FilterKind::LowShelf,
            frequency: 105.0,
            gain_db: 3.5,
            q: 0.71,
        }],
        multiband: MultibandConfig {
            enabled: true,
            low_crossover_hz: 200.0,
            high_crossover_hz: 3000.0,
            low: MultibandBandConfig::default(),
            mid: MultibandBandConfig::default(),
            high: MultibandBandConfig::default(),
        },
        auto_eq: Some(AutoEqProfile {
            name: "Sennheiser HD 600".into(),
            preamp_db: -4.2,
            filters: vec![ParametricFilter::default()],
        }),
        auto_eq_enabled: true,
        bass_gain_db: 2.0,
        bass_frequency_hz: 95.0,
        balance: -0.05,
        loudness: true,
    };

    db.save_device_eq_profile("HD 600", &device_eq)
        .expect("save device profile");
    assert_eq!(
        db.get_device_eq_profile("HD 600")
            .expect("load device profile"),
        Some(device_eq.clone())
    );

    let track_eq = EqSettings {
        enabled: true,
        preset: "Track Warm".into(),
        bands: [2.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        ..Default::default()
    };
    db.save_track_eq_override("hash-1", &track_eq)
        .expect("save track override");
    assert_eq!(
        db.get_track_eq_override("hash-1")
            .expect("load track override"),
        Some(track_eq)
    );

    db.delete_track_eq_override(" hash-1 ").unwrap();
    assert!(db.get_track_eq_override("hash-1").unwrap().is_none());
    assert_eq!(
        db.get_device_eq_profile("HD 600").unwrap(),
        Some(device_eq.clone())
    );
    assert!(db.delete_track_eq_override(" ").is_err());
    assert!(db.save_device_eq_profile("   ", &device_eq).is_err());
    assert!(db.save_track_eq_override("", &device_eq).is_err());

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn ensure_library_path_enforces_folders_traversal_and_opened_paths_allowlist() {
    let tmp = unique_temp_dir("ensure_path");
    let music_dir = tmp.join("Music");
    let music2_dir = tmp.join("Music2");
    let outside_dir = tmp.join("Outside");
    fs::create_dir_all(music_dir.join("Album")).expect("create music dir");
    fs::create_dir_all(&music2_dir).expect("create music2 dir");
    fs::create_dir_all(&outside_dir).expect("create outside dir");

    let inside_track = music_dir.join("Album").join("song.wav");
    let sibling_track = music2_dir.join("other.wav");
    let outside_allowed = outside_dir.join("opened_from_os.wav");
    let outside_forbidden = outside_dir.join("secret.wav");
    write_minimal_wav(&inside_track);
    write_minimal_wav(&sibling_track);
    write_minimal_wav(&outside_allowed);
    write_minimal_wav(&outside_forbidden);

    let db = Database::open_at(tmp.clone()).expect("open db");
    db.add_folder(&music_dir.to_string_lossy())
        .expect("add music dir");

    // Inside configured library folder
    assert!(db
        .ensure_library_path(&inside_track.to_string_lossy())
        .is_ok());
    let repo: &dyn LibraryRepository = &db;
    assert!(repo.ensure_library_path(&inside_track).is_ok());

    // Empty / invalid paths rejected
    assert!(matches!(
        db.ensure_library_path("   "),
        Err(CoreError::InvalidArgument(_))
    ));
    assert!(matches!(
        db.ensure_library_path("bad\0path.wav"),
        Err(CoreError::InvalidArgument(_))
    ));

    // Outside configured folder & sibling folder prefix rejected
    assert!(matches!(
        db.ensure_library_path(&outside_forbidden.to_string_lossy()),
        Err(CoreError::UnauthorizedPath(_))
    ));
    assert!(matches!(
        db.ensure_library_path(&sibling_track.to_string_lossy()),
        Err(CoreError::UnauthorizedPath(_))
    ));

    // `..` traversal escaping the library folder rejected
    let traversal = format!(
        "{}{}{}",
        music_dir.to_string_lossy(),
        std::path::MAIN_SEPARATOR,
        "..\\Outside\\secret.wav"
    );
    assert!(matches!(
        db.ensure_library_path(&traversal),
        Err(CoreError::UnauthorizedPath(_))
    ));

    // Explicitly OS-opened file outside library folders is allowed, while its neighbor stays blocked
    db.allow_opened_path(&outside_allowed.to_string_lossy());
    assert!(db
        .ensure_library_path(&outside_allowed.to_string_lossy())
        .is_ok());
    assert!(matches!(
        db.ensure_library_path(&outside_forbidden.to_string_lossy()),
        Err(CoreError::UnauthorizedPath(_))
    ));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn add_folder_reenables_hidden_folder_in_collection() {
    let tmp = unique_temp_dir("reenable_folder");
    let music_dir = tmp.join("Music");
    fs::create_dir_all(&music_dir).expect("create music dir");

    let db = Database::open_at(tmp.clone()).expect("open db");
    let folder = db
        .add_folder(&music_dir.to_string_lossy())
        .expect("add folder");
    assert!(folder.show_in_collection);

    {
        let conn = db.lock_conn().expect("lock conn");
        conn.execute(
            "UPDATE Folder SET ShowInCollection = 0 WHERE FolderID = ?1",
            params![folder.id],
        )
        .expect("hide folder");
    }

    let hidden = db.get_folders().expect("get folders");
    assert!(!hidden[0].show_in_collection);

    let readded = db
        .add_folder(&music_dir.to_string_lossy())
        .expect("re-add folder");
    assert_eq!(readded.id, folder.id);
    assert!(readded.show_in_collection);

    let folders = db.get_folders().expect("get folders after re-add");
    assert!(folders[0].show_in_collection);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn concurrent_add_folder_creates_one_row_and_returns_the_same_id() {
    let tmp = unique_temp_dir("add_folder_concurrent");
    let music_dir = tmp.join("Music");
    fs::create_dir_all(&music_dir).expect("create music dir");
    let paths = AppPaths::from_root(tmp.clone(), tmp.join("playlists"));
    let first = Database::open_with_paths(&paths).expect("open first");
    let second = Database::open_with_paths(&paths).expect("open second");
    let path = music_dir.to_string_lossy().to_string();
    let barrier = std::sync::Barrier::new(3);
    let ids = std::thread::scope(|scope| {
        let barrier = &barrier;
        let one = scope.spawn(|| {
            barrier.wait();
            first.add_folder(&path).map(|folder| folder.id)
        });
        let two = scope.spawn(|| {
            barrier.wait();
            second.add_folder(&path).map(|folder| folder.id)
        });
        barrier.wait();
        (one.join().unwrap().unwrap(), two.join().unwrap().unwrap())
    });
    assert_eq!(ids.0, ids.1);

    let db = Database::open_with_paths(&paths).expect("open check");
    let folders = db.get_folders().expect("get folders");
    assert_eq!(folders.len(), 1);
    assert_eq!(folders[0].id, ids.0);
    assert!(folders[0].show_in_collection);
    drop((first, second, db));
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn duplicate_folder_rows_are_merged_on_open_without_bumping_the_schema_version() {
    let tmp = unique_temp_dir("folder_dedupe");
    let paths = AppPaths::from_root(tmp.clone(), tmp.join("playlists"));
    {
        let db = Database::open_with_paths(&paths).expect("open db");
        let conn = db.lock_conn().expect("lock");
        conn.execute_batch(
            "DROP INDEX IF EXISTS FolderSafePathUniqueIndex;
             INSERT INTO Folder (FolderID, Path, SafePath, ShowInCollection) VALUES
                 (10, 'C:\\Music', 'c:\\music', 0),
                 (11, 'C:/Music', 'c:/music', 1),
                 (12, 'D:\\Other', 'd:\\other', 1);
             INSERT INTO FolderTrack (FolderID, TrackID) VALUES (10, 1), (11, 1), (12, 2);",
        )
        .expect("seed duplicate folders");
    }

    let db = Database::open_with_paths(&paths).expect("reopen db");
    let folders = db.get_folders().expect("get folders");
    assert_eq!(folders.len(), 2);
    let merged = folders
        .iter()
        .find(|folder| folder.path.contains("Music"))
        .expect("merged folder");
    assert_eq!(merged.id, 10);
    assert!(merged.show_in_collection);

    let conn = db.lock_conn().expect("lock");
    let version: i32 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .expect("user_version");
    assert_eq!(version, CURRENT_SCHEMA_VERSION);
    let links: Vec<(i64, i64)> = {
        let mut stmt = conn
            .prepare("SELECT FolderID, TrackID FROM FolderTrack ORDER BY FolderID, TrackID")
            .expect("prepare links");
        stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .expect("query links")
            .collect::<Result<Vec<_>, _>>()
            .expect("collect links")
    };
    assert_eq!(links, vec![(10, 1), (12, 2)]);
    let index_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master
             WHERE type = 'index' AND name = 'FolderSafePathUniqueIndex'",
            [],
            |row| row.get(0),
        )
        .expect("index exists");
    assert_eq!(index_count, 1);
    assert!(conn
        .execute(
            "INSERT INTO Folder (Path, SafePath, ShowInCollection) VALUES ('C:/Music', 'c:/music', 1)",
            [],
        )
        .is_err());
    drop(conn);
    drop(db);
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn safe_path_and_containment_block_dotdot_traversal_and_normalize_separators() {
    assert_eq!(
        safe_path("C:/Users\\You/./Music\\"),
        "c:\\users\\you\\music"
    );
    assert_eq!(safe_path("C:/"), "c:\\");
    assert_eq!(safe_path("/music/./sub/../song.flac/"), "/music/song.flac");
    assert_eq!(safe_path("/../../etc/passwd"), "/etc/passwd");
    assert_eq!(
        safe_path("C:\\Music\\..\\..\\secret.flac"),
        "c:\\secret.flac"
    );
    assert_eq!(
        safe_path("//Server/Share/Music/../a.flac"),
        "\\\\server\\share\\a.flac"
    );
    assert_eq!(safe_path("   "), "");

    assert!(!is_path_under_folder(
        "C:\\Music\\..\\..\\secret.flac",
        "C:\\Music"
    ));
    assert!(!is_path_under_folder(
        "/storage/emulated/0/Music/../../secret.flac",
        "/storage/emulated/0/Music"
    ));
    assert!(!is_path_under_folder(
        "C:\\Music\\sub\\..\\..\\Music2\\song.flac",
        "C:\\Music"
    ));
    assert!(!is_path_under_folder("music/../../secret.flac", "music"));

    assert!(is_path_under_folder(
        "C:/Users/You/Music/./sub/../song.flac",
        "C:\\Users\\You\\Music\\"
    ));
    assert!(is_path_under_folder(
        "\\\\Server\\Share\\Music\\a.flac",
        "//server/share/music"
    ));
    assert!(is_path_under_folder(
        "/storage/emulated/0/Music/Sub/../track.flac",
        "/storage/emulated/0/Music"
    ));
}

#[test]
fn sync_stats_merge_keeps_local_progress() {
    let tmp = unique_temp_dir("sync_stats_merge");
    let db = Database::open_at(tmp.clone()).expect("open db");
    let path = "C:\\Music\\Artist\\Track.flac";
    let sp = safe_path(path);
    {
        let conn = db.lock_conn().expect("lock");
        conn.execute(
            "INSERT INTO Track (
                TrackID, Artists, AlbumTitle, AlbumKey, Path, SafePath, FileName,
                TrackTitle, IndexingSuccess, Rating, NewRating, Love, PlayCount,
                SkipCount, DateLastPlayed
            ) VALUES (
                1, ';Artist;', 'Album', ';Album;;Artist;', ?1, ?2, 'Track.flac',
                'Track', 1, 2, 4, 1, 10, 3, 5000
            )",
            params![path, sp],
        )
        .expect("insert track");
    }

    let lower = vec![(
        path.to_string(),
        SyncTrackStats {
            rating: 2,
            love: 0,
            play_count: 1,
            skip_count: 0,
            date_last_played: 1000,
        },
    )];
    assert_eq!(db.apply_sync_stats_snapshot(&lower).expect("apply"), 1);

    let higher = vec![(
        path.to_string(),
        SyncTrackStats {
            rating: 5,
            love: 1,
            play_count: 12,
            skip_count: 4,
            date_last_played: 9000,
        },
    )];
    assert_eq!(db.apply_sync_stats_snapshot(&higher).expect("apply"), 1);

    let conn = db.lock_conn().expect("lock");
    let row: (i32, i32, i32, i32, i32, i64) = conn
        .query_row(
            "SELECT Rating, NewRating, Love, PlayCount, SkipCount, DateLastPlayed
             FROM Track WHERE TrackID = 1",
            [],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                ))
            },
        )
        .expect("read merged stats");
    assert_eq!(row, (3, 5, 1, 12, 4, 9000));
    drop(conn);
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn legacy_settings_without_bloom_intensity_defaults_to_intense() {
    let legacy_json = r##"{
        "theme": "dark",
        "accentColor": "#ededed",
        "followAlbumCoverColor": true,
        "volume": 0.5,
        "enableDiscordRichPresence": true,
        "downloadLyricsOnline": true,
        "saveLyricsToLrc": true,
        "downloadArtistInformation": true,
        "gaplessPlayback": true
    }"##;
    let parsed: crate::models::AppSettings =
        serde_json::from_str(legacy_json).expect("legacy settings should parse");
    assert_eq!(parsed.bloom_intensity, BloomIntensity::Intense);
    assert_eq!(parsed.replay_gain_mode, ReplayGainMode::Off);
    assert_eq!(parsed.onboarding_version, 0);
}

#[test]
fn plugin_state_and_track_map_round_trip() {
    let tmp = unique_temp_dir("plugin_tables");
    let db = Database::open_at(tmp.clone()).expect("open db");

    db.upsert_plugin_state(
        "internet-radio",
        true,
        r#"{"baseUrl":"https://radio.example"}"#,
    )
    .expect("upsert state");
    let state: PluginStateRow = db
        .get_plugin_state("internet-radio")
        .expect("get state")
        .expect("state exists");
    assert_eq!(state.plugin_id, "internet-radio");
    assert!(state.enabled);
    assert_eq!(state.config_json, r#"{"baseUrl":"https://radio.example"}"#);
    assert!(state.installed_at > 0);
    assert_eq!(db.list_plugin_states().expect("list states").len(), 1);

    let map = PluginTrackMapRow {
        plugin_uri: "plugin://internet-radio/station-1".into(),
        local_track_id: Some(42),
        title: "Lofi Stream".into(),
        artist: "Ciacco FM".into(),
        album: "Live".into(),
        duration_ms: 180_000,
        artwork_url: Some("https://radio.example/cover.png".into()),
        mime_type: "audio/flac".into(),
        bitrate: 1411,
        lossless: true,
        updated_at: 0,
    };
    db.upsert_plugin_track_map(&map).expect("upsert map");
    let loaded = db
        .get_plugin_track_map("plugin://internet-radio/station-1")
        .expect("get map")
        .expect("map exists");
    assert_eq!(loaded.local_track_id, Some(42));
    assert_eq!(loaded.title, "Lofi Stream");
    assert_eq!(loaded.duration_ms, 180_000);
    assert_eq!(loaded.mime_type, "audio/flac");
    assert_eq!(loaded.bitrate, 1411);
    assert!(loaded.lossless);

    db.delete_plugin_state("internet-radio")
        .expect("delete state");
    assert!(db
        .get_plugin_state("internet-radio")
        .expect("get deleted")
        .is_none());

    let _ = fs::remove_dir_all(&tmp);
}

fn table_has_column(conn: &rusqlite::Connection, table: &str, column: &str) -> bool {
    let mut stmt = conn
        .prepare(&format!("PRAGMA table_info({table})"))
        .expect("table_info");
    let names: Vec<String> = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .expect("column names")
        .filter_map(Result::ok)
        .collect();
    names.iter().any(|name| name == column)
}

fn write_minimal_wav(path: &Path) {
    write_minimal_wav_with_samples(path, 4410);
}

fn write_minimal_wav_with_samples(path: &Path, num_samples: u32) {
    let sample_rate: u32 = 44100;
    let num_channels: u16 = 1;
    let bits_per_sample: u16 = 16;
    let data_size = num_samples * (num_channels as u32) * (bits_per_sample as u32 / 8);
    let chunk_size = 36 + data_size;
    let byte_rate = sample_rate * (num_channels as u32) * (bits_per_sample as u32 / 8);
    let block_align = num_channels * (bits_per_sample / 8);

    let mut bytes = Vec::with_capacity((44 + data_size) as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&chunk_size.to_le_bytes());
    bytes.extend_from_slice(b"WAVE");
    bytes.extend_from_slice(b"fmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&num_channels.to_le_bytes());
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    bytes.extend_from_slice(&byte_rate.to_le_bytes());
    bytes.extend_from_slice(&block_align.to_le_bytes());
    bytes.extend_from_slice(&bits_per_sample.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_size.to_le_bytes());
    bytes.resize((44 + data_size) as usize, 0u8);

    fs::write(path, bytes).expect("write wav");
}
