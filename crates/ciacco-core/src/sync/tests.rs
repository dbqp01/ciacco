use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use reqwest::header::{AUTHORIZATION, RANGE};
use reqwest::StatusCode;

use crate::contracts::{CoreEvent, EventSink, NullEventSink};
use crate::db::{Database, Indexer};
use crate::integrations::lyrics::MAX_LRC_BYTES;
use crate::models::{SyncProfile, SyncTrackStats};
use crate::sync::client::{
    apply_synced_playlists, canonicalize_clean, delegate_remote_job, delete_confined_file,
    parse_pairing_input, prune_removed_mirror_tracks, resolve_confined_mirror_path,
    run_lan_sync_client, sync_temp_path,
};
use crate::sync::manifest::{
    build_sync_manifest, compute_full_sha256, compute_partial_sha256, ManifestServeKind,
    SyncPlaylistEntry,
};
use crate::sync::pairing_store::save_pairing;
use crate::sync::server::{
    parse_http_range, start_sync_server_on, start_sync_server_on_with_delegate, DelegateJobFn,
    DelegateJobRequest,
};
use crate::sync::transcode::{
    ensure_ffmpeg_available_with_bin, transcode_cache_dir, transcode_to_opus_with_bin,
};

static TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let id = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "ciacco-sync-test-{prefix}-{}-{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp test dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct RecordingEventSink {
    events: Mutex<Vec<CoreEvent>>,
}

impl RecordingEventSink {
    fn new() -> Self {
        Self {
            events: Mutex::new(Vec::new()),
        }
    }

    fn stages(&self) -> Vec<String> {
        self.events
            .lock()
            .expect("lock events")
            .iter()
            .filter_map(|e| match e {
                CoreEvent::SyncProgress { stage, .. } => Some(stage.clone()),
                _ => None,
            })
            .collect()
    }
}

impl EventSink for RecordingEventSink {
    fn emit(&self, event: CoreEvent) {
        self.events.lock().expect("lock events").push(event);
    }
}

fn write_test_wav(path: &Path, num_samples: u32, payload_seed: u8) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create wav parent");
    }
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
    bytes.resize((44 + data_size) as usize, payload_seed);

    fs::write(path, bytes).expect("write wav");
}

fn open_test_db(root: &Path, name: &str) -> Database {
    let app_data = root.join(format!("{name}-appdata"));
    let playlists = root.join(format!("{name}-playlists"));
    fs::create_dir_all(&app_data).expect("appdata");
    fs::create_dir_all(&playlists).expect("playlists");
    Database::open_at_with_playlists(app_data, playlists).expect("open test db")
}

#[test]
fn partial_sha256_detects_head_tail_and_size_changes() {
    let tmp = TempDirGuard::new("partial-hash");
    let a = tmp.path().join("a.bin");
    let b = tmp.path().join("b.bin");
    let c = tmp.path().join("c.bin");

    let mut data_a = vec![0x11u8; 200 * 1024];
    fs::write(&a, &data_a).unwrap();

    let mut data_mid = data_a.clone();
    data_mid[100 * 1024] = 0x99;
    fs::write(&b, &data_mid).unwrap();

    data_a[199 * 1024] = 0x77;
    fs::write(&c, &data_a).unwrap();

    let hash_a = compute_partial_sha256(&a).unwrap();
    let hash_b = compute_partial_sha256(&b).unwrap();
    let hash_c = compute_partial_sha256(&c).unwrap();

    assert_eq!(hash_a.len(), 64);
    assert_eq!(hash_a, hash_b);
    assert_ne!(hash_a, hash_c);

    let empty = tmp.path().join("empty.bin");
    fs::write(&empty, b"").unwrap();
    let small = tmp.path().join("small.bin");
    fs::write(&small, b"hello").unwrap();
    assert_ne!(
        compute_partial_sha256(&empty).unwrap(),
        compute_partial_sha256(&small).unwrap()
    );
}

#[test]
fn manifest_generation_normalizes_playlists_stats_and_opus_paths() {
    let tmp = TempDirGuard::new("manifest");
    let db = open_test_db(tmp.path(), "pc");
    let music = tmp.path().join("Music");
    let track1 = music.join("Artist").join("Album").join("01 Intro.wav");
    let track2 = music.join("Artist").join("Album").join("02 Outro.wav");
    write_test_wav(&track1, 4410, 1);
    write_test_wav(&track2, 4410, 2);

    db.add_folder(&music.to_string_lossy()).unwrap();
    let indexer = Indexer::new();
    indexer.index_all_sync(&db).unwrap();

    let t1 = db
        .get_track_by_path(&track1.to_string_lossy())
        .unwrap()
        .unwrap();
    db.set_track_rating(t1.id, 9).unwrap();
    db.set_track_love(t1.id, 1).unwrap();
    db.record_track_play(t1.id).unwrap();
    db.record_track_skip(t1.id).unwrap();

    let custom_dir = db.custom_playlists_dir();
    fs::create_dir_all(&custom_dir).unwrap();
    let m3u = format!(
        "#EXTM3U\n#CIACCO-CREATED:1700000000000\n# Custom comment\n#EXTINF:10,Artist - Intro\n{}\n#EXTINF:20,Missing\nC:\\nonexistent\\ghost.wav\n{}\n",
        track1.display(),
        track2.display()
    );
    fs::write(custom_dir.join("Favorites.m3u8"), m3u).unwrap();

    let (manifest_orig, serve_orig) =
        build_sync_manifest(&db, SyncProfile::Original, None).unwrap();
    assert_eq!(manifest_orig.tracks.len(), 2);
    assert_eq!(
        manifest_orig.tracks[0].rel_path,
        "Artist/Album/01 Intro.wav"
    );
    assert_eq!(
        manifest_orig.tracks[0].serve_rel_path,
        "Artist/Album/01 Intro.wav"
    );
    assert!(serve_orig.contains_key("Artist/Album/01 Intro.wav"));

    assert_eq!(manifest_orig.playlists.len(), 1);
    let pl = &manifest_orig.playlists[0];
    assert_eq!(pl.file_name, "Favorites.m3u8");
    assert!(pl.content.contains("#EXTM3U"));
    assert!(pl.content.contains("#CIACCO-CREATED:1700000000000"));
    assert!(pl.content.contains("# Custom comment"));
    assert!(pl.content.contains("#EXTINF:10,Artist - Intro"));
    assert!(pl.content.contains("Artist/Album/01 Intro.wav"));
    assert!(pl.content.contains("Artist/Album/02 Outro.wav"));
    assert!(!pl.content.contains("ghost.wav"));

    let stats = manifest_orig
        .stats
        .get("Artist/Album/01 Intro.wav")
        .unwrap();
    assert_eq!(stats.rating, 9);
    assert_eq!(stats.love, 1);
    assert_eq!(stats.play_count, 1);
    assert_eq!(stats.skip_count, 1);
    assert!(stats.date_last_played > 0);

    let (manifest_opus, _) = build_sync_manifest(&db, SyncProfile::Compact192, None).unwrap();
    assert_eq!(
        manifest_opus.tracks[0].serve_rel_path,
        "Artist/Album/01 Intro.opus"
    );
    assert!(manifest_opus.playlists[0]
        .content
        .contains("Artist/Album/01 Intro.opus"));
}

#[test]
fn synced_legacy_playlist_keeps_accented_paths_and_repeated_tracks() {
    let tmp = TempDirGuard::new("sync-m3u-ansi");
    let db = open_test_db(tmp.path(), "pc");
    // Relative entries keep the fixture independent of the host account name.
    let library = db.custom_playlists_dir();
    let title = "Caf\u{e9}.wav";
    write_test_wav(&library.join(title), 4410, 1);
    db.add_folder(&library.to_string_lossy()).unwrap();
    Indexer::new().index_all_sync(&db).unwrap();
    let source = library.join("Mix.m3u");
    let original = b"#EXTM3U\r\n#EXTINF:4,Caf\xe9\r\nCaf\xe9.wav\r\nCaf\xe9.wav\r\n";
    fs::write(&source, original).unwrap();

    let (manifest, _) = build_sync_manifest(&db, SyncProfile::Original, None).unwrap();
    let mirror = tmp.path().join("mirror");
    fs::create_dir_all(&mirror).unwrap();
    let mirror = canonicalize_clean(&mirror).unwrap();
    let dest = tmp.path().join("playlists");
    for _ in 0..2 {
        assert_eq!(
            apply_synced_playlists(&manifest.playlists, &dest, &mirror).unwrap(),
            1
        );
        let local = mirror.join(title);
        let text = fs::read_to_string(dest.join("Mix.m3u8")).unwrap();
        assert_eq!(
            text,
            format!("#EXTM3U\n#EXTINF:4,Caf\u{e9}\n{0}\n{0}\n", local.display())
        );
    }
    assert_eq!(fs::read(&source).unwrap(), original);
}

#[test]
fn sync_playlist_identity_separates_formats_across_retries_and_deletion() {
    let tmp = TempDirGuard::new("playlist-source-ids");
    let db = open_test_db(tmp.path(), "pc");
    let library = db.custom_playlists_dir();
    fs::create_dir_all(&library).unwrap();
    fs::write(library.join("Mix.m3u"), "#EXTM3U\n#legacy\n").unwrap();
    fs::write(library.join("Mix.m3u8"), "#EXTM3U\n#modern\n").unwrap();
    let mirror = canonicalize_clean(tmp.path()).unwrap();
    let dest = tmp.path().join("phone");
    fs::create_dir_all(&dest).unwrap();
    let local = dest.join("Mix.m3u8");
    fs::write(&local, "phone only\n").unwrap();
    let manifest = || {
        build_sync_manifest(&db, SyncProfile::Original, None)
            .unwrap()
            .0
            .playlists
    };
    let mut entries = manifest();
    assert_eq!(entries.len(), 2);
    let ids: HashSet<_> = entries.iter().map(|e| e.file_name.as_str()).collect();
    assert_eq!(ids, HashSet::from(["Mix.m3u", "Mix.m3u8"]));
    // The phone lost its owned modern copy (e.g. manual file cleanup). Its
    // filename is still reserved; the new legacy entry must not capture it.
    let missing = tmp.path().join("missing-owned-file");
    let modern = entries.iter().find(|e| e.file_name == "Mix.m3u8").unwrap();
    apply_synced_playlists(std::slice::from_ref(modern), &missing, &mirror).unwrap();
    fs::remove_file(missing.join("Mix.m3u8")).unwrap();
    apply_synced_playlists(&entries, &missing, &mirror).unwrap();
    assert_eq!(
        fs::read_to_string(missing.join("Mix.m3u8")).unwrap(),
        "#EXTM3U\n#modern\n"
    );
    assert_eq!(
        fs::read_to_string(missing.join("Mix (PC).m3u8")).unwrap(),
        "#EXTM3U\n#legacy\n"
    );

    let mut owned = Vec::new();
    for _ in 0..2 {
        assert_eq!(apply_synced_playlists(&entries, &dest, &mirror).unwrap(), 2);
        let mut files: Vec<_> = fs::read_dir(&dest)
            .unwrap()
            .map(|x| x.unwrap().path())
            .filter(|p| p.extension().is_some_and(|ext| ext == "m3u8") && p != &local)
            .map(|p| (fs::read_to_string(&p).unwrap(), p))
            .collect();
        files.sort();
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].0, "#EXTM3U\n#legacy\n");
        assert_eq!(files[1].0, "#EXTM3U\n#modern\n");
        if owned.is_empty() {
            owned = files
        } else {
            assert_eq!(files, owned)
        }
        entries.reverse();
    }
    fs::remove_file(library.join("Mix.m3u8")).unwrap();
    assert_eq!(
        apply_synced_playlists(&manifest(), &dest, &mirror).unwrap(),
        1
    );
    assert_eq!(fs::read_to_string(&owned[0].1).unwrap(), owned[0].0);
    assert!(!owned[1].1.exists());
    assert_eq!(fs::read_to_string(local).unwrap(), "phone only\n");
}

#[test]
fn sync_playlist_identity_keeps_previous_clients_owned_name_and_rejects_duplicate_keys() {
    let tmp = TempDirGuard::new("playlist-key-upgrade");
    let dest = tmp.path().join("playlists");
    fs::create_dir_all(&dest).unwrap();
    let mirror = canonicalize_clean(tmp.path()).unwrap();
    fs::write(dest.join("Mix.m3u8"), "phone only\n").unwrap();
    let entry = |key: &str, content: &str| SyncPlaylistEntry {
        name: "Mix".into(),
        file_name: key.into(),
        content: content.into(),
    };
    // An older server advertised a lone Mix.m3u as Mix.m3u8.
    apply_synced_playlists(&[entry("Mix.m3u8", "#old")], &dest, &mirror).unwrap();
    let owned = dest.join("Mix (PC).m3u8");
    apply_synced_playlists(&[entry("Mix.m3u", "#new")], &dest, &mirror).unwrap();
    assert_eq!(fs::read_to_string(&owned).unwrap(), "#new\n");
    let duplicates = [entry("Mix.m3u8", "#first"), entry("Mix.m3u8", "#second")];
    assert!(apply_synced_playlists(&duplicates, &dest, &mirror).is_err());
    assert_eq!(fs::read_to_string(owned).unwrap(), "#new\n");
    assert_eq!(
        fs::read_to_string(dest.join("Mix.m3u8")).unwrap(),
        "phone only\n"
    );
    assert!(!dest.join("Mix (PC 2).m3u8").exists());
}

#[test]
fn manifest_includes_lyrics_sidecars_and_skips_oversized_files() {
    let tmp = TempDirGuard::new("manifest-lyrics");
    let db = open_test_db(tmp.path(), "pc");
    let music = tmp.path().join("Music");
    let track = music.join("Artist").join("01 Song.wav");
    write_test_wav(&track, 4410, 1);
    let lrc = track.with_extension("lrc");
    fs::write(&lrc, "[00:01.00]<00:01.00>Hola <00:01.40>mundo\n").unwrap();

    let oversized = music.join("Artist").join("02 Big.wav");
    write_test_wav(&oversized, 4410, 2);
    fs::write(
        oversized.with_extension("lrc"),
        vec![b'a'; (MAX_LRC_BYTES + 1) as usize],
    )
    .unwrap();

    db.add_folder(&music.to_string_lossy()).unwrap();
    Indexer::new().index_all_sync(&db).unwrap();

    let (manifest, serve) = build_sync_manifest(&db, SyncProfile::Original, None).unwrap();
    assert_eq!(manifest.lyrics.len(), 1, "oversized sidecar is excluded");
    let entry = &manifest.lyrics[0];
    assert_eq!(entry.track_serve_rel_path, "Artist/01 Song.wav");
    assert_eq!(entry.serve_rel_path, "Artist/01 Song.lrc");
    assert_eq!(entry.size, fs::metadata(&lrc).unwrap().len());
    assert_eq!(entry.sha256, compute_full_sha256(&lrc).unwrap());
    let item = serve
        .get("Artist/01 Song.lrc")
        .expect("lyrics in serve map");
    assert_eq!(item.kind, ManifestServeKind::Lyrics);
    assert_eq!(item.mime_type, "text/plain; charset=utf-8");

    let (manifest_opus, _) = build_sync_manifest(&db, SyncProfile::Compact192, None).unwrap();
    assert_eq!(manifest_opus.lyrics.len(), 1);
    assert_eq!(
        manifest_opus.lyrics[0].track_serve_rel_path,
        "Artist/01 Song.opus"
    );
    assert_eq!(manifest_opus.lyrics[0].serve_rel_path, "Artist/01 Song.lrc");
}

#[test]
fn mirror_delete_confinement_and_playlist_rewrite_are_strict() {
    let tmp = TempDirGuard::new("confinement");
    let mirror = tmp.path().join("mirror");
    let outside = tmp.path().join("outside");
    fs::create_dir_all(&mirror).unwrap();
    fs::create_dir_all(&outside).unwrap();

    let mirror_canon = canonicalize_clean(&mirror).unwrap();
    let keep_file = mirror_canon.join("keep.wav");
    let stale_file = mirror_canon.join("sub").join("stale.wav");
    let outside_file = outside.join("precious.wav");
    write_test_wav(&keep_file, 1000, 1);
    write_test_wav(&stale_file, 1000, 2);
    write_test_wav(&outside_file, 1000, 3);

    assert!(resolve_confined_mirror_path(&mirror_canon, "../outside/precious.wav").is_err());
    assert!(resolve_confined_mirror_path(&mirror_canon, "a/../../outside.wav").is_err());
    assert!(resolve_confined_mirror_path(&mirror_canon, "/abs.wav").is_err());
    assert!(resolve_confined_mirror_path(&mirror_canon, "C:drive.wav").is_err());

    let err = delete_confined_file(&mirror_canon, &outside_file).unwrap_err();
    assert!(err.contains("outside mirror root"));
    assert!(outside_file.exists());

    let mut expected = HashSet::new();
    expected.insert(canonicalize_clean(&keep_file).unwrap());
    let deleted = prune_removed_mirror_tracks(&mirror_canon, &expected).unwrap();
    assert_eq!(deleted, 1);
    assert!(keep_file.exists());
    assert!(!stale_file.exists());
    assert!(outside_file.exists());

    let playlists_dir = tmp.path().join("playlists");
    let entries = vec![SyncPlaylistEntry {
        name: "Roadtrip".to_string(),
        file_name: "../../evil.m3u8".to_string(),
        content: "#EXTM3U\n#EXTINF:5,Track\nkeep.wav\n../outside/precious.wav\n".to_string(),
    }];
    let count = apply_synced_playlists(&entries, &playlists_dir, &mirror_canon).unwrap();
    assert_eq!(count, 1);
    assert!(!tmp.path().join("evil.m3u8").exists());
    let written = fs::read_to_string(playlists_dir.join("evil.m3u8")).unwrap();
    assert!(written.contains("#EXTM3U"));
    assert!(written.contains("#EXTINF:5,Track"));
    assert!(written.contains(&keep_file.to_string_lossy().to_string()));
    assert!(!written.contains("precious.wav"));
}

#[test]
fn synced_playlists_never_overwrite_phone_playlists_and_are_pruned() {
    let tmp = TempDirGuard::new("playlist-ownership");
    let mirror = tmp.path().join("mirror");
    fs::create_dir_all(&mirror).unwrap();
    let mirror_canon = canonicalize_clean(&mirror).unwrap();
    let playlists_dir = tmp.path().join("playlists");
    fs::create_dir_all(&playlists_dir).unwrap();

    // A playlist the user created on the phone with the same name the PC sends.
    let user_playlist = playlists_dir.join("Favoritas.m3u8");
    let user_content = "#EXTM3U\nlocal-only.wav\n";
    fs::write(&user_playlist, user_content).unwrap();

    let entries = vec![SyncPlaylistEntry {
        name: "Favoritas".to_string(),
        file_name: "Favoritas.m3u8".to_string(),
        content: "#EXTM3U\nkeep.wav\n".to_string(),
    }];
    assert_eq!(
        apply_synced_playlists(&entries, &playlists_dir, &mirror_canon).unwrap(),
        1
    );
    // The user's file is untouched; the synced copy gets a distinct name.
    assert_eq!(fs::read_to_string(&user_playlist).unwrap(), user_content);
    let synced = playlists_dir.join("Favoritas (PC).m3u8");
    assert!(synced.is_file());

    // Re-syncing rewrites the owned copy instead of creating another one.
    assert_eq!(
        apply_synced_playlists(&entries, &playlists_dir, &mirror_canon).unwrap(),
        1
    );
    assert!(!playlists_dir.join("Favoritas (PC 2).m3u8").exists());

    // Deleting the playlist on the PC removes only the synced copy.
    assert_eq!(
        apply_synced_playlists(&[], &playlists_dir, &mirror_canon).unwrap(),
        0
    );
    assert!(!synced.exists());
    assert_eq!(fs::read_to_string(&user_playlist).unwrap(), user_content);
}

#[test]
fn apply_sync_stats_snapshot_updates_db_in_one_transaction() {
    let tmp = TempDirGuard::new("stats-tx");
    let db = open_test_db(tmp.path(), "mobile");
    let mirror = tmp.path().join("mirror");
    let track_a = mirror.join("01.wav");
    let track_b = mirror.join("02.wav");
    write_test_wav(&track_a, 4410, 1);
    write_test_wav(&track_b, 4410, 2);

    db.add_folder(&mirror.to_string_lossy()).unwrap();
    Indexer::new().index_all_sync(&db).unwrap();

    let applied = db
        .apply_sync_stats_snapshot(&[
            (
                track_a.to_string_lossy().into_owned(),
                SyncTrackStats {
                    rating: 8,
                    love: 1,
                    play_count: 12,
                    skip_count: 2,
                    date_last_played: 1_700_000_123_000,
                },
            ),
            (
                mirror.join("missing.wav").to_string_lossy().into_owned(),
                SyncTrackStats {
                    rating: 10,
                    love: 1,
                    play_count: 5,
                    skip_count: 0,
                    date_last_played: 100,
                },
            ),
        ])
        .unwrap();

    assert_eq!(applied, 1);
    let reloaded = db
        .get_track_by_path(&track_a.to_string_lossy())
        .unwrap()
        .unwrap();
    assert_eq!(reloaded.rating, 8);
    assert_eq!(reloaded.love, 1);
    assert_eq!(reloaded.play_count, 12);
    assert_eq!(reloaded.skip_count, 2);
    assert_eq!(reloaded.date_last_played, 1_700_000_123_000);
}

#[test]
fn parse_pairing_and_http_range_parsing() {
    assert_eq!(
        parse_pairing_input("ciacco-sync://192.168.1.42:5555?token=secret123", None).unwrap(),
        (
            "http://192.168.1.42:5555".to_string(),
            "secret123".to_string()
        )
    );
    assert!(parse_pairing_input("ftp://192.168.1.42:5555?token=secret123", None).is_err());
    assert_eq!(
        parse_pairing_input("10.0.0.5:8080", Some("override")).unwrap(),
        ("http://10.0.0.5:8080".to_string(), "override".to_string())
    );
    assert_eq!(
        parse_pairing_input("http://127.0.0.1:9000/?token=tok", Some("explicit")).unwrap(),
        ("http://127.0.0.1:9000".to_string(), "explicit".to_string())
    );
    assert!(parse_pairing_input("http://127.0.0.1:9000", None).is_err());

    assert_eq!(
        parse_pairing_input("ciacco-sync://192.168.1.42:5555?v=4&token=tok", None).unwrap(),
        ("http://192.168.1.42:5555".to_string(), "tok".to_string())
    );
    assert!(parse_pairing_input("ciacco-sync://192.168.1.42:5555?v=3&token=tok", None).is_err());
    assert!(parse_pairing_input("ciacco-sync://192.168.1.42:5555?v=abc&token=tok", None).is_err());

    assert_eq!(parse_http_range("bytes=0-9", 100), Some((0, 9)));
    assert_eq!(parse_http_range("bytes=50-", 100), Some((50, 99)));
    assert_eq!(parse_http_range("bytes=-20", 100), Some((80, 99)));
    assert_eq!(parse_http_range("bytes=100-", 100), None);
    assert_eq!(parse_http_range("bytes=5-2", 100), None);
}

#[tokio::test]
async fn transcode_missing_ffmpeg_returns_clear_error() {
    let tmp = TempDirGuard::new("missing-ffmpeg");
    let err = ensure_ffmpeg_available_with_bin("ciacco-nonexistent-ffmpeg-binary-xyz")
        .await
        .unwrap_err();
    assert!(err.contains("ffmpeg is required for Compact Opus mode"));

    let src = tmp.path().join("src.wav");
    write_test_wav(&src, 4410, 1);
    let cache = transcode_cache_dir(tmp.path());
    let err2 = transcode_to_opus_with_bin(
        "ciacco-nonexistent-ffmpeg-binary-xyz",
        &src,
        "abcd1234",
        SyncProfile::Compact192,
        &cache,
    )
    .await
    .unwrap_err();
    assert!(err2.contains("ffmpeg is required for Compact Opus mode"));
}

#[tokio::test]
async fn localhost_e2e_sync_range_resume_cancellation_and_incremental_prune() {
    let tmp = TempDirGuard::new("e2e");

    let pc_db = open_test_db(tmp.path(), "pc");
    let pc_music = tmp.path().join("pc_music");
    let track1 = pc_music.join("Artist").join("01 First.wav");
    let track2 = pc_music.join("Artist").join("02 Second.wav");
    write_test_wav(&track1, 88200, 0x2A);
    write_test_wav(&track2, 88200, 0x3B);

    pc_db.add_folder(&pc_music.to_string_lossy()).unwrap();
    Indexer::new().index_all(&pc_db).await.unwrap();

    let t1 = pc_db
        .get_track_by_path(&track1.to_string_lossy())
        .unwrap()
        .unwrap();
    pc_db.set_track_rating(t1.id, 10).unwrap();
    pc_db.record_track_play(t1.id).unwrap();

    let pc_custom_pl = pc_db.custom_playlists_dir();
    fs::create_dir_all(&pc_custom_pl).unwrap();
    fs::write(
        pc_custom_pl.join("Workout.m3u8"),
        format!("#EXTM3U\n#EXTINF:2,First\n{}\n", track1.display()),
    )
    .unwrap();

    let mut lrc_bytes = vec![0xFF, 0xFE];
    for unit in "[00:01.00]<00:01.00>Hola <00:01.40>mundo\r\n".encode_utf16() {
        lrc_bytes.extend_from_slice(&unit.to_le_bytes());
    }
    fs::write(track1.with_extension("lrc"), &lrc_bytes).unwrap();

    pc_db
        .save_settings(&crate::models::AppSettings {
            theme: "light".into(),
            accent_color: "#123456".into(),
            volume: 0.92,
            sync_token: "test-pc-only".into(),
            output_device: Some("PC speakers".into()),
            ..Default::default()
        })
        .unwrap();
    let server = start_sync_server_on(&pc_db, SyncProfile::Original, "127.0.0.1:0")
        .await
        .expect("start localhost sync server");
    let token = server.info().token.clone().unwrap();
    let addr = server.local_addr();
    let base_url = format!("http://127.0.0.1:{}", addr.port());
    let pairing_url = format!("ciacco-sync://127.0.0.1:{}?v=4&token={token}", addr.port());
    assert!(server
        .info()
        .url
        .as_deref()
        .is_some_and(|u| u.starts_with("ciacco-sync://")));

    assert!(server.info().qr_svg.as_deref().unwrap().starts_with("<svg"));
    assert_eq!(server.info().track_count, 2);

    let http = reqwest::Client::new();
    let unauth = http
        .get(format!("{base_url}/manifest"))
        .send()
        .await
        .unwrap();
    assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

    let outdated = http
        .get(format!("{base_url}/manifest"))
        .header(AUTHORIZATION, format!("Bearer {token}"))
        .send()
        .await
        .unwrap();
    assert_eq!(outdated.status(), StatusCode::UPGRADE_REQUIRED);

    let mut sync_headers = reqwest::header::HeaderMap::new();
    sync_headers.insert(
        reqwest::header::HeaderName::from_static("x-ciacco-sync-version"),
        reqwest::header::HeaderValue::from_static("4"),
    );
    let http = reqwest::Client::builder()
        .default_headers(sync_headers)
        .build()
        .unwrap();

    let traversal = http
        .get(format!("{base_url}/file?rel=../secret.txt"))
        .header(AUTHORIZATION, format!("Bearer {token}"))
        .send()
        .await
        .unwrap();
    assert_eq!(traversal.status(), StatusCode::FORBIDDEN);

    let range_resp = http
        .get(format!("{base_url}/file?rel=Artist/01%20First.wav"))
        .header(AUTHORIZATION, format!("Bearer {token}"))
        .header(RANGE, "bytes=0-1023")
        .send()
        .await
        .unwrap();
    assert_eq!(range_resp.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        range_resp
            .headers()
            .get("accept-ranges")
            .and_then(|v| v.to_str().ok()),
        Some("bytes")
    );
    let partial_bytes = range_resp.bytes().await.unwrap();
    assert_eq!(partial_bytes.len(), 1024);

    let now_playing = http
        .get(format!("{base_url}/now-playing"))
        .header(AUTHORIZATION, format!("Bearer {token}"))
        .send()
        .await
        .unwrap();
    assert_eq!(now_playing.status(), StatusCode::OK);
    let np: crate::models::SyncNowPlaying =
        serde_json::from_slice(&now_playing.bytes().await.unwrap()).unwrap();
    assert!(!np.device.is_empty());
    assert!(np.title.is_none());

    let mobile_db = open_test_db(tmp.path(), "mobile");
    let mobile_mirror = tmp.path().join("mobile_mirror");
    let track1_hash = compute_partial_sha256(&track1).unwrap();
    let mobile_track1_dest = mobile_mirror.join("Artist").join("01 First.wav");
    let mobile_track1_tmp =
        sync_temp_path(&mobile_track1_dest, SyncProfile::Original, &track1_hash);
    fs::create_dir_all(mobile_track1_tmp.parent().unwrap()).unwrap();
    let original_t1_bytes = fs::read(&track1).unwrap();
    fs::write(&mobile_track1_tmp, &original_t1_bytes[..4096]).unwrap();

    let stale_tmp = sync_temp_path(&mobile_track1_dest, SyncProfile::Original, "stale0000000");
    fs::write(&stale_tmp, b"corrupt-stale-bytes").unwrap();

    let cancel_now = Arc::new(AtomicBool::new(true));
    let cancelled = run_lan_sync_client(
        mobile_db.clone(),
        &Indexer::new(),
        Arc::new(NullEventSink),
        pairing_url.clone(),
        None,
        Some(mobile_mirror.to_string_lossy().into_owned()),
        cancel_now,
    )
    .await;
    assert!(cancelled.is_err());
    assert!(mobile_track1_tmp.exists());

    let sink = Arc::new(RecordingEventSink::new());
    let sink_dyn: Arc<dyn EventSink> = sink.clone();
    let cancel_false = Arc::new(AtomicBool::new(false));
    let mobile_settings =
        crate::settings::SettingsStore::load_or_default(mobile_db.paths(), Arc::new(NullEventSink));
    let previous = mobile_settings.get();
    let res1 = super::client::sync_with_settings(
        mobile_db.clone(),
        &Indexer::new(),
        sink_dyn,
        pairing_url.clone(),
        None,
        Some(mobile_mirror.to_string_lossy().into_owned()),
        Arc::clone(&cancel_false),
        Some(&mobile_settings),
    )
    .await
    .expect("first sync should succeed");
    let synced = mobile_settings.get();
    assert_eq!(synced.theme, "light");
    assert_eq!(synced.accent_color, "#123456");
    assert_eq!(synced.volume, previous.volume);
    assert_eq!(synced.sync_token, previous.sync_token);
    assert_eq!(synced.output_device, previous.output_device);

    let stages = sink.stages();
    assert!(stages.contains(&"connecting".to_string()));
    assert!(stages.contains(&"comparing".to_string()));
    assert!(stages.contains(&"copying".to_string()));
    assert!(stages.contains(&"applying".to_string()));
    assert_eq!(stages.last().map(String::as_str), Some("done"));

    assert_eq!(res1.copied, 2);
    assert_eq!(res1.skipped, 0);
    assert_eq!(res1.deleted, 0);
    assert_eq!(res1.playlists_applied, 1);
    assert_eq!(res1.stats_applied, 1);

    let mobile_track1 = mobile_mirror.join("Artist").join("01 First.wav");
    let mobile_track2 = mobile_mirror.join("Artist").join("02 Second.wav");
    assert_eq!(fs::read(&mobile_track1).unwrap(), original_t1_bytes);
    assert!(!mobile_track1_tmp.exists());
    assert!(!stale_tmp.exists());
    assert!(mobile_track2.exists());

    let mobile_lrc = mobile_mirror.join("Artist").join("01 First.lrc");
    assert_eq!(fs::read(&mobile_lrc).unwrap(), lrc_bytes);

    // The mirror is stored under its canonical root. On Windows the temp
    // directory can be spelled with an 8.3 alias even though it is the same file.
    let indexed_track1 = canonicalize_clean(&mobile_track1).unwrap();
    let indexed_track1 = indexed_track1.to_string_lossy();
    let mobile_playlists = mobile_db.get_custom_playlists().unwrap();
    assert_eq!(mobile_playlists.len(), 1);
    assert_eq!(
        mobile_playlists[0].track_paths,
        vec![indexed_track1.to_string()]
    );

    let mobile_t1 = mobile_db
        .get_track_by_path(&indexed_track1)
        .unwrap()
        .unwrap();
    assert_eq!(mobile_t1.rating, 10);
    assert_eq!(mobile_t1.play_count, 1);

    let res2 = run_lan_sync_client(
        mobile_db.clone(),
        &Indexer::new(),
        Arc::new(NullEventSink),
        pairing_url.clone(),
        None,
        Some(mobile_mirror.to_string_lossy().into_owned()),
        Arc::clone(&cancel_false),
    )
    .await
    .expect("second sync should succeed");
    assert_eq!(res2.copied, 0);
    assert_eq!(res2.skipped, 2);
    assert_eq!(res2.deleted, 0);
    assert_eq!(fs::read(&mobile_lrc).unwrap(), lrc_bytes);

    server.stop().await;

    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;

        // An inaccessible file must never be advertised as a deletion.
        for path in [
            &track2,
            &track1.with_extension("lrc"),
            &pc_custom_pl.join("Workout.m3u8"),
        ] {
            let lock = fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(path)
                .unwrap();
            assert!(build_sync_manifest(&pc_db, SyncProfile::Original, None).is_err());
            drop(lock);
        }
        let (retry, _) = build_sync_manifest(&pc_db, SyncProfile::Original, None).unwrap();
        assert_eq!(retry.tracks.len(), 2);
        assert_eq!(retry.lyrics.len(), 1);
        assert_eq!(retry.playlists.len(), 1);
    }

    fs::remove_file(&track2).unwrap();
    let server2 = start_sync_server_on(&pc_db, SyncProfile::Original, "127.0.0.1:0")
        .await
        .unwrap();
    let pairing2 = format!(
        "ciacco-sync://127.0.0.1:{}?token={}",
        server2.local_addr().port(),
        server2.info().token.as_ref().unwrap()
    );
    let res3 = run_lan_sync_client(
        mobile_db.clone(),
        &Indexer::new(),
        Arc::new(NullEventSink),
        pairing2,
        None,
        Some(mobile_mirror.to_string_lossy().into_owned()),
        cancel_false,
    )
    .await
    .unwrap();
    assert_eq!(res3.copied, 0);
    assert_eq!(res3.skipped, 1);
    assert_eq!(res3.deleted, 1);
    assert!(!mobile_track2.exists());
    assert!(mobile_track1.exists());
    assert_eq!(fs::read(&mobile_lrc).unwrap(), lrc_bytes);

    server2.stop().await;

    // The user replaced the last mirrored file with a different recording of the same size.
    write_test_wav(&mobile_track1, 88200, 0x63);
    let replacement = fs::read(&mobile_track1).unwrap();
    assert_eq!(replacement.len(), original_t1_bytes.len());
    assert_ne!(replacement, original_t1_bytes);
    fs::remove_file(track1).unwrap();
    write_test_wav(&track2, 88200, 0x3B);
    let server3 = start_sync_server_on(&pc_db, SyncProfile::Original, "127.0.0.1:0")
        .await
        .unwrap();
    let pairing3 = format!(
        "ciacco-sync://127.0.0.1:{}?token={}",
        server3.local_addr().port(),
        server3.info().token.unwrap()
    );
    run_lan_sync_client(
        mobile_db,
        &Indexer::new(),
        Arc::new(NullEventSink),
        pairing3,
        None,
        Some(mobile_mirror.to_string_lossy().into_owned()),
        Arc::new(AtomicBool::new(false)),
    )
    .await
    .unwrap();
    assert_eq!(fs::read(&mobile_track1).unwrap(), replacement);
    server3.stop().await;
}

#[tokio::test]
async fn jobs_delegate_endpoint_validates_auth_payload_and_invokes_callback() {
    let tmp = TempDirGuard::new("jobs-delegate");
    let pc_db = open_test_db(tmp.path(), "pc");

    // Server without a delegate handler responds with 501 Not Implemented.
    let no_delegate = start_sync_server_on(&pc_db, SyncProfile::Original, "127.0.0.1:0")
        .await
        .unwrap();
    let no_del_url = format!("http://127.0.0.1:{}", no_delegate.local_addr().port());
    let no_del_token = no_delegate.info().token.clone().unwrap();
    let http = reqwest::Client::new();
    let resp_501 = http
        .post(format!("{no_del_url}/jobs/delegate"))
        .header(AUTHORIZATION, format!("Bearer {no_del_token}"))
        .header("x-ciacco-sync-version", "4")
        .header("content-type", "application/json")
        .body(
            serde_json::to_vec(&serde_json::json!({
                "kind": "mood",
                "audioHash": "abc123",
                "trackTitle": "Test"
            }))
            .unwrap(),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(resp_501.status(), StatusCode::NOT_IMPLEMENTED);
    no_delegate.stop().await;

    // Server with a delegate handler forwards validated align/mood requests.
    let received: Arc<Mutex<Vec<DelegateJobRequest>>> = Arc::new(Mutex::new(Vec::new()));
    let rec_clone = Arc::clone(&received);
    let handler: DelegateJobFn = Arc::new(move |req, slot| {
        slot.set(super::server::DelegateResult::Align(
            "[00:01.00]Hola".into(),
        ))
        .unwrap();
        rec_clone.lock().expect("lock").push(req.clone());
        Ok(format!("job-{}-{}", req.kind, req.audio_hash))
    });

    let server = start_sync_server_on_with_delegate(
        &pc_db,
        SyncProfile::Original,
        "127.0.0.1:0",
        Some(handler),
    )
    .await
    .unwrap();
    let token = server.info().token.clone().unwrap();
    let base_url = format!("http://127.0.0.1:{}", server.local_addr().port());

    let unauth = http
        .post(format!("{base_url}/jobs/delegate"))
        .header("x-ciacco-sync-version", "4")
        .header("content-type", "application/json")
        .body(serde_json::to_vec(&serde_json::json!({"kind": "mood", "audioHash": "h1"})).unwrap())
        .send()
        .await
        .unwrap();
    assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

    let invalid_kind = http
        .post(format!("{base_url}/jobs/delegate"))
        .header(AUTHORIZATION, format!("Bearer {token}"))
        .header("x-ciacco-sync-version", "4")
        .header("content-type", "application/json")
        .body(
            serde_json::to_vec(&serde_json::json!({"kind": "transcode", "audioHash": "h1"}))
                .unwrap(),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(invalid_kind.status(), StatusCode::BAD_REQUEST);

    let empty_hash = http
        .post(format!("{base_url}/jobs/delegate"))
        .header(AUTHORIZATION, format!("Bearer {token}"))
        .header("x-ciacco-sync-version", "4")
        .header("content-type", "application/json")
        .body(
            serde_json::to_vec(&serde_json::json!({"kind": "align", "audioHash": "   "})).unwrap(),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(empty_hash.status(), StatusCode::BAD_REQUEST);

    let ok_mood = http
        .post(format!("{base_url}/jobs/delegate"))
        .header(AUTHORIZATION, format!("Bearer {token}"))
        .header("x-ciacco-sync-version", "4")
        .header("content-type", "application/json")
        .body(
            serde_json::to_vec(&serde_json::json!({
                "kind": " Mood ",
                "audioHash": "hash-mood-1",
                "trackTitle": "  Dream Track  "
            }))
            .unwrap(),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(ok_mood.status(), StatusCode::OK);
    let mood_bytes = ok_mood.bytes().await.unwrap();
    let mood_json: serde_json::Value = serde_json::from_slice(&mood_bytes).unwrap();
    assert_eq!(mood_json["ok"].as_bool(), Some(true));
    assert_eq!(mood_json["accepted"].as_bool(), Some(true));
    assert_eq!(mood_json["jobId"], "job-mood-hash-mood-1");

    // Also test client-side helper through pairing_store.
    let mobile_db = open_test_db(tmp.path(), "mobile");
    save_pairing(&mobile_db, &base_url, Some(&token)).unwrap();
    let align_job_id = delegate_remote_job(&mobile_db, "align", "hash-align-2", None)
        .await
        .unwrap();
    assert_eq!(align_job_id, "job-align-hash-align-2");
    let result = super::client::fetch_delegate_result(&mobile_db, &align_job_id)
        .await
        .unwrap();
    assert!(matches!(result, super::server::DelegateResult::Align(lrc) if lrc == "[00:01.00]Hola"));
    assert!(super::client::fetch_delegate_result(&mobile_db, "missing")
        .await
        .is_err());

    {
        let recorded = received.lock().expect("lock");
        assert_eq!(
            recorded.as_slice(),
            &[
                DelegateJobRequest {
                    kind: "mood".to_string(),
                    audio_hash: "hash-mood-1".to_string(),
                    track_title: Some("Dream Track".to_string()),
                },
                DelegateJobRequest {
                    kind: "align".to_string(),
                    audio_hash: "hash-align-2".to_string(),
                    track_title: None,
                },
            ]
        );
    }

    let music = tmp.path().join("local");
    let audio = music.join("local.wav");
    write_test_wav(&audio, 88200, 0x2A);
    let sidecar = audio.with_extension("lrc");
    fs::write(&sidecar, "[00:00.00]Original").unwrap();
    mobile_db.add_folder(&music.to_string_lossy()).unwrap();
    Indexer::new().index_all(&mobile_db).await.unwrap();
    let track = mobile_db
        .get_track_by_path(&audio.to_string_lossy())
        .unwrap()
        .unwrap();
    let hash = mobile_db.get_audio_hash(track.id).unwrap().unwrap();
    let cancel = AtomicBool::new(false);
    super::client::delegate_track_and_import(&mobile_db, "align", track.id, &cancel)
        .await
        .unwrap();
    assert_eq!(
        mobile_db.get_app_lyrics(&hash).unwrap().unwrap().lrc,
        "[00:01.00]Hola"
    );
    assert_eq!(fs::read_to_string(sidecar).unwrap(), "[00:00.00]Original");
    server.stop().await;
}

#[tokio::test]
async fn cancelling_sync_during_handshake_does_not_wait_for_peer_timeout() {
    use tokio::io::AsyncReadExt;
    use tokio::time::{timeout, Duration};
    let tmp = TempDirGuard::new("cancel-handshake");
    let db = open_test_db(tmp.path(), "guest");
    let mirror = tmp.path().join("mirror");
    fs::create_dir_all(&mirror).unwrap();
    let existing = mirror.join("keep.wav");
    fs::write(&existing, b"existing mirror").unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let flag = Arc::new(AtomicBool::new(false));
    let indexer = Indexer::new();
    let mut sync = std::pin::pin!(run_lan_sync_client(
        db,
        &indexer,
        Arc::new(NullEventSink),
        format!("http://{}", listener.local_addr().unwrap()),
        Some("fixture".into()),
        Some(mirror.to_string_lossy().into_owned()),
        flag.clone(),
    ));
    let accept_request = async {
        let (mut socket, _) = listener.accept().await.unwrap();
        assert_eq!(socket.read_u8().await.unwrap(), b'P'); // POST /sync-request
        socket
    };
    let _stalled_peer = tokio::select! {
        result = &mut sync => panic!("sync ended before a request: {result:?}"),
        socket = timeout(Duration::from_secs(10), accept_request) => socket.unwrap(),
    };
    flag.store(true, Ordering::SeqCst);
    let err = timeout(Duration::from_secs(2), sync)
        .await
        .expect("cancellation must not wait for the peer's 60 s read timeout")
        .unwrap_err();
    assert_eq!(err, "Sync cancelled");
    assert_eq!(fs::read(existing).unwrap(), b"existing mirror");
}

#[tokio::test]
async fn cancelling_sync_during_sidecar_headers_preserves_the_mirror() {
    use super::manifest::{SyncLyricsEntry, SyncManifest, SyncTrackEntry, MANIFEST_VERSION};
    use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
    use tokio::time::{timeout, Duration};

    let tmp = TempDirGuard::new("cancel-sidecar");
    let mirror = tmp.path().join("mirror");
    fs::create_dir_all(&mirror).unwrap();
    let audio = mirror.join("track.wav");
    let lyrics = mirror.join("track.lrc");
    fs::write(&audio, b"audio").unwrap();
    fs::write(&lyrics, b"original sidecar").unwrap();
    let manifest = SyncManifest {
        version: MANIFEST_VERSION,
        profile: SyncProfile::Original,
        tracks: vec![SyncTrackEntry {
            serve_rel_path: "track.wav".into(),
            size: 5,
            sha256_partial: compute_partial_sha256(&audio).unwrap(),
            ..Default::default()
        }],
        lyrics: vec![SyncLyricsEntry {
            track_serve_rel_path: "track.wav".into(),
            serve_rel_path: "track.lrc".into(),
            size: 4,
            ..Default::default()
        }],
        ..Default::default()
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let db = open_test_db(tmp.path(), "guest");
    let flag = Arc::new(AtomicBool::new(false));
    let indexer = Indexer::new();
    let mut sync = std::pin::pin!(run_lan_sync_client(
        db,
        &indexer,
        Arc::new(NullEventSink),
        format!("http://{}", listener.local_addr().unwrap()),
        Some("fixture".into()),
        Some(mirror.to_string_lossy().into_owned()),
        flag.clone(),
    ));
    let peer = async {
        for (expected, body) in [
            ("POST /sync-request ", "{}".to_string()),
            ("GET /manifest ", serde_json::to_string(&manifest).unwrap()),
            ("GET /file?rel=track.lrc ", String::new()),
        ] {
            let (socket, _) = listener.accept().await.unwrap();
            let mut socket = BufReader::new(socket);
            let mut line = String::new();
            socket.read_line(&mut line).await.unwrap();
            assert!(line.starts_with(expected), "unexpected request: {line}");
            loop {
                line.clear();
                assert_ne!(socket.read_line(&mut line).await.unwrap(), 0);
                if line == "\r\n" {
                    break;
                }
            }
            if expected.starts_with("POST ") {
                let mut payload = [0; 2];
                socket.read_exact(&mut payload).await.unwrap();
                assert_eq!(&payload, b"{}");
            }
            if body.is_empty() {
                return socket; // Deliberately never send response headers.
            }
            socket
                .get_mut()
                .write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    )
                    .as_bytes(),
                )
                .await
                .unwrap();
        }
        unreachable!()
    };
    let _stalled_peer = tokio::select! {
        result = &mut sync => panic!("sync ended before sidecar: {result:?}"),
        socket = timeout(Duration::from_secs(10), peer) => socket.unwrap(),
    };
    flag.store(true, Ordering::SeqCst);
    let error = timeout(Duration::from_secs(2), sync)
        .await
        .expect("sidecar headers must not wait for the 60 s read timeout")
        .unwrap_err();
    assert_eq!(error, "Sync cancelled");
    assert_eq!(fs::read(audio).unwrap(), b"audio");
    assert_eq!(fs::read(lyrics).unwrap(), b"original sidecar");
    assert!(!fs::read_dir(&mirror)
        .unwrap()
        .flatten()
        .any(|e| e.file_name().to_string_lossy().ends_with(".sync.tmp")));
}

#[tokio::test]
async fn interrupted_download_resumes_on_third_attempt() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let dir = TempDirGuard::new("retry");
    let src = dir.path().join("source");
    let dest = dir.path().join("track.wav");
    fs::write(&src, b"abcdef").unwrap();
    fs::write(&dest, b"old").unwrap();
    let entry = super::manifest::SyncTrackEntry {
        size: 6,
        serve_rel_path: "track.wav".into(),
        sha256_partial: compute_partial_sha256(&src).unwrap(),
        ..Default::default()
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        for (index, response) in [
            "503 Unavailable\r\nContent-Length: 0\r\n\r\n",
            "200 OK\r\nContent-Length: 6\r\n\r\nabc",
            "206 Partial Content\r\nContent-Range: bytes 3-5/6\r\nContent-Length: 3\r\n\r\ndef",
        ]
        .iter()
        .enumerate()
        {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                request.push(socket.read_u8().await.unwrap());
            }
            if index == 2 {
                assert!(String::from_utf8(request)
                    .unwrap()
                    .to_lowercase()
                    .contains("range: bytes=3-"));
            }
            socket
                .write_all(format!("HTTP/1.1 {response}").as_bytes())
                .await
                .unwrap();
        }
    });
    let mut bytes = 0;
    super::client::download_file_resumable(
        &reqwest::Client::new(),
        &url,
        "test",
        &entry,
        &dest,
        SyncProfile::Original,
        &AtomicBool::new(false),
        &mut bytes,
        |_| {
            assert_eq!(fs::read(&dest).unwrap(), b"old");
        },
    )
    .await
    .unwrap();
    server.await.unwrap();
    assert_eq!(bytes, 6);
    assert_eq!(fs::read(dest).unwrap(), b"abcdef");
}

#[test]
fn sync_temp_path_varies_by_profile_and_source_hash() {
    let dest = Path::new("/mirror/Artist/Track.opus");
    let p1 = sync_temp_path(dest, SyncProfile::Original, "abcdef1234567890");
    let p2 = sync_temp_path(dest, SyncProfile::Compact192, "abcdef1234567890");
    let p3 = sync_temp_path(dest, SyncProfile::Compact256, "abcdef1234567890");
    let p4 = sync_temp_path(dest, SyncProfile::Compact192, "fedcba9876543210");
    assert_ne!(p1, p2);
    assert_ne!(p2, p3);
    assert_ne!(p2, p4);
}

#[tokio::test]
async fn sync_reenables_hidden_mirror_folder_and_saves_index_on_mid_sync_cancel() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    let tmp = TempDirGuard::new("cancel-index");
    let pc_db = open_test_db(tmp.path(), "pc");
    let pc_music = tmp.path().join("pc_music");
    let t1 = pc_music.join("01.wav");
    let t2 = pc_music.join("02.wav");
    write_test_wav(&t1, 4410, 0x11);
    write_test_wav(&t2, 4410, 0x22);
    pc_db.add_folder(&pc_music.to_string_lossy()).unwrap();
    Indexer::new().index_all(&pc_db).await.unwrap();

    let mut manifest = build_sync_manifest(&pc_db, SyncProfile::Compact192, None)
        .unwrap()
        .0;
    manifest
        .tracks
        .sort_by(|a, b| a.serve_rel_path.cmp(&b.serve_rel_path));
    let manifest_json = serde_json::to_vec(&manifest).unwrap();
    let t1_bytes = fs::read(&t1).unwrap();
    let cancel_flag = Arc::new(AtomicBool::new(false));
    let cancel_on_second = Arc::clone(&cancel_flag);

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server_task = tokio::spawn(async move {
        for _ in 0..4 {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let mut buf = [0u8; 2048];
            let n = sock.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            let first_line = req.lines().next().unwrap_or("");
            if first_line.starts_with("POST /sync-request ") {
                let ack = br#"{"ready":true}"#;
                let hdr = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    ack.len()
                );
                let _ = sock.write_all(hdr.as_bytes()).await;
                let _ = sock.write_all(ack).await;
            } else if first_line.starts_with("GET /manifest ") {
                let hdr = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    manifest_json.len()
                );
                let _ = sock.write_all(hdr.as_bytes()).await;
                let _ = sock.write_all(&manifest_json).await;
            } else if first_line.contains("01.opus") {
                let hdr = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    t1_bytes.len()
                );
                let _ = sock.write_all(hdr.as_bytes()).await;
                let _ = sock.write_all(&t1_bytes).await;
            } else {
                cancel_on_second.store(true, Ordering::SeqCst);
                let hdr = "HTTP/1.1 200 OK\r\nContent-Length: 100\r\nConnection: close\r\n\r\n";
                let _ = sock.write_all(hdr.as_bytes()).await;
                let _ = sock.write_all(b"partial").await;
            }
        }
    });

    let mobile_db = open_test_db(tmp.path(), "mobile");
    let mirror = tmp.path().join("mirror");
    fs::create_dir_all(&mirror).unwrap();
    let mirror_canon = canonicalize_clean(&mirror).unwrap();

    let res = run_lan_sync_client(
        mobile_db.clone(),
        &Indexer::new(),
        Arc::new(NullEventSink),
        format!("http://127.0.0.1:{port}?token=tok"),
        None,
        Some(mirror_canon.to_string_lossy().into_owned()),
        cancel_flag,
    )
    .await;
    assert!(res.is_err());
    server_task.abort();

    let index_json = fs::read_to_string(mirror_canon.join(".ciacco-sync-index.json")).unwrap();
    assert!(index_json.contains("01.opus"));
    assert!(!index_json.contains("02.opus"));

    let folder = mobile_db
        .add_folder(&mirror_canon.to_string_lossy())
        .unwrap();
    assert!(folder.show_in_collection);
}
