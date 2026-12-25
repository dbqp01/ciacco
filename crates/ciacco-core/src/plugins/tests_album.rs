use super::{build_wav_bytes, spawn_test_server, write_test_plugin, TestEnv};
use crate::{
    audio::AudioEngine,
    contracts::{EventSink, NullEventSink, SettingsPatch},
    player::Player,
    plugins::{PluginManifest, PluginWarmupOutcome},
};
use serde_json::{json, Value};
use std::{
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

fn install(env: &TestEnv, base: &str) {
    let manifest: PluginManifest = serde_json::from_value(json!({
        "id":"album-fixture", "name":"Album Fixture", "apiVersion":1,
        "version":"1.0.0", "runtime":"http", "endpoint":base,
        "allowLocalhost":true, "capabilities":["search","stream","health"],
        "configSchema":[{"key":"token","label":"Fixture Token","type":"string","secret":true}]
    }))
    .unwrap();
    let source = env.root.join("album-source");
    write_test_plugin(&source, &manifest, "");
    env.plugins.install_from_dir(&source).unwrap();
    env.plugins
        .set_config(
            "album-fixture",
            json!({"token":"synthetic-manager"}),
            Some(true),
        )
        .unwrap();
}

fn detail(id: &str, partial: bool) -> Vec<u8> {
    serde_json::to_vec(&json!({
        "album":{"remoteId":id,"title":"Synthetic album"},
        "tracks":[{"remoteId":"first","title":"Fixture one","durationMs":1000},
                  {"remoteId":"second","title":"Fixture two","durationMs":1000},
                  {"remoteId":"first","title":"Fixture repeat","durationMs":1000}],
        "incomplete":partial
    }))
    .unwrap()
}

fn player(env: &TestEnv) -> Player {
    let sink: Arc<dyn EventSink> = Arc::new(NullEventSink);
    let audio = Arc::new(AudioEngine::new_with_options(sink.clone(), false));
    env.settings
        .patch(SettingsPatch {
            gapless_playback: Some(false),
            crossfade_ms: Some(0),
            ..Default::default()
        })
        .unwrap();
    let player = Player::new(
        audio,
        env.db.clone(),
        env.settings.clone(),
        sink,
        env.paths.clone(),
    );
    player.set_plugins(env.plugins.clone());
    player
}

#[test]
fn album_cache_singleflight_exact_scope_partial_and_offline() {
    let calls = Arc::new(AtomicUsize::new(0));
    let observed = calls.clone();
    let server = spawn_test_server(move |path, _, _| {
        observed.fetch_add(1, Ordering::AcqRel);
        thread::sleep(Duration::from_millis(130));
        match path.as_str() {
            "/v1/albums/exact" => (200, vec![], detail("exact", false)),
            "/v1/albums/EXACT" => (200, vec![], detail("EXACT", false)),
            "/v1/albums/partial" => (200, vec![], detail("partial", true)),
            "/v1/albums/wrong" => (200, vec![], detail("not-wrong", false)),
            _ => (404, vec![], vec![]),
        }
    });
    let env = TestEnv::new("album_cache");
    install(&env, &server.base_url);
    assert!(env
        .plugins
        .cached_album_detail("album-fixture", "exact")
        .unwrap()
        .is_none());
    assert_eq!(calls.load(Ordering::Acquire), 0);
    let started = Instant::now();
    thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                assert_eq!(
                    env.plugins
                        .get_album("album-fixture", "exact")
                        .unwrap()
                        .tracks
                        .len(),
                    3
                )
            });
        }
    });
    let cold = started.elapsed();
    assert_eq!(
        calls.load(Ordering::Acquire),
        1,
        "one upstream request for four callers"
    );
    let started = Instant::now();
    let cached = env.plugins.get_album("album-fixture", "exact").unwrap();
    let warm = started.elapsed();
    eprintln!(
        "ALBUM_FIXTURE cold_four_ms={:.3} warm_ms={:.3}",
        cold.as_secs_f64() * 1000.0,
        warm.as_secs_f64() * 1000.0
    );
    assert_eq!(cached.tracks[2].remote_id, "first");
    assert_eq!(
        env.plugins
            .cached_album_detail("album-fixture", "exact")
            .unwrap()
            .unwrap()
            .tracks
            .len(),
        3
    );
    assert!(env
        .plugins
        .cached_album_detail("album-fixture", "EXACT")
        .unwrap()
        .is_none());
    assert_eq!(calls.load(Ordering::Acquire), 1);
    assert_eq!(
        env.plugins
            .get_album("album-fixture", "EXACT")
            .unwrap()
            .album
            .remote_id,
        "EXACT"
    );
    for _ in 0..2 {
        assert!(env
            .plugins
            .get_album("album-fixture", "partial")
            .unwrap()
            .is_partial());
        assert!(env.plugins.get_album("album-fixture", "wrong").is_err());
    }
    assert_eq!(calls.load(Ordering::Acquire), 6);
    env.settings
        .patch(SettingsPatch {
            internet_enabled: Some(false),
            ..Default::default()
        })
        .unwrap();
    assert!(env.plugins.get_album("album-fixture", "exact").is_err());
    assert_eq!(calls.load(Ordering::Acquire), 6, "zero offline network");
    env.settings
        .patch(SettingsPatch {
            internet_enabled: Some(true),
            ..Default::default()
        })
        .unwrap();
    env.plugins.get_album("album-fixture", "exact").unwrap();
    assert_eq!(
        calls.load(Ordering::Acquire),
        7,
        "lease invalidates old cache"
    );
    env.plugins.set_enabled("album-fixture", false).unwrap();
    env.plugins.set_enabled("album-fixture", true).unwrap();
    env.plugins.get_album("album-fixture", "exact").unwrap();
    assert_eq!(
        calls.load(Ordering::Acquire),
        8,
        "epoch invalidates old cache"
    );
}

#[test]
fn album_direct_play_uses_single_selected_stream_and_keeps_exact_order() {
    let trace = Arc::new(Mutex::new(Vec::<(String, Option<String>)>::new()));
    let observed = trace.clone();
    let base = Arc::new(Mutex::new(String::new()));
    let fixture_base = base.clone();
    let wav = build_wav_bytes(44_100, 2, 3.0);
    let server = spawn_test_server(move |path, headers, data| {
        let remote = serde_json::from_slice::<Value>(&data)
            .ok()
            .and_then(|v| v["remoteId"].as_str().map(str::to_owned));
        observed
            .lock()
            .unwrap()
            .push((path.clone(), remote.clone()));
        match path.as_str() {
            "/v1/albums/exact" => (200, vec![], detail("exact", false)),
            "/v1/streams/resolve" => (200, vec![], serde_json::to_vec(&json!({"url":format!("{}/audio", fixture_base.lock().unwrap()),"mime":"audio/wav"})).unwrap()),
            "/audio" => {
                let range = headers.get("range").and_then(|v| v.strip_prefix("bytes=")).and_then(|v| v.split_once('-'));
                let (start,end) = range.map_or((0,wav.len()-1), |(start,end)| {
                    let start = start.parse::<usize>().unwrap_or(0).min(wav.len()-1);
                    let end = end.parse::<usize>().unwrap_or(wav.len()-1).clamp(start,wav.len()-1);
                    (start,end)
                });
                let mut response_headers = vec![("Content-Type".into(),"audio/wav".into()),("Accept-Ranges".into(),"bytes".into())];
                if range.is_some() { response_headers.push(("Content-Range".into(),format!("bytes {start}-{end}/{}",wav.len()))); }
                (if range.is_some(){206}else{200},response_headers,wav[start..=end].to_vec())
            }
            _ => (404, vec![], vec![]),
        }
    });
    *base.lock().unwrap() = server.base_url.clone();
    let env = TestEnv::new("album_play");
    install(&env, &server.base_url);
    env.plugins.get_album("album-fixture", "exact").unwrap();
    let player = player(&env);
    let stale = player
        .begin_plugin_album_with_expected_track("album-fixture", "exact", 0, Some("second"))
        .unwrap();
    assert!(
        stale.finish().is_err(),
        "stale row must not start a different recording"
    );
    assert!(player.queue().is_empty());
    let request = player
        .begin_plugin_album_with_expected_track("album-fixture", "exact", 0, Some("first"))
        .unwrap();
    assert!(
        player.queue().is_empty(),
        "don't publish before successful preparation"
    );
    let snapshot = request.finish().unwrap();
    assert!(snapshot.playing);
    let queue = player.queue();
    assert_eq!(
        queue
            .iter()
            .map(|row| row.path.as_str())
            .collect::<Vec<_>>(),
        [
            "plugin://album-fixture/first",
            "plugin://album-fixture/second",
            "plugin://album-fixture/first"
        ]
    );
    assert_ne!(queue[0].entry_id, queue[2].entry_id);
    let trace = trace.lock().unwrap();
    assert_eq!(
        trace
            .iter()
            .filter(|(path, _)| path == "/v1/albums/exact")
            .count(),
        1
    );
    assert_eq!(
        trace
            .iter()
            .filter(|(path, _)| path == "/v1/streams/resolve")
            .map(|(_, id)| id.as_deref())
            .collect::<Vec<_>>(),
        [Some("first")]
    );
}

#[test]
fn stale_album_request_and_warmup_never_resolve_obsolete_album() {
    let started = Arc::new(AtomicUsize::new(0));
    let observed = started.clone();
    let trace = Arc::new(Mutex::new(Vec::<String>::new()));
    let seen = trace.clone();
    let server = spawn_test_server(move |path, _, _| {
        seen.lock().unwrap().push(path.clone());
        match path.as_str() {
            "/v1/albums/slow" => {
                observed.fetch_add(1, Ordering::Release);
                thread::sleep(Duration::from_millis(400));
                (200, vec![], detail("slow", false))
            }
            "/v1/albums/exact" => (200, vec![], detail("exact", false)),
            "/v1/health" => (
                200,
                vec![],
                br#"{"status":"ok","extensions":{"streamWarmup":1}}"#.to_vec(),
            ),
            "/v1/streams/warmup" => (200, vec![], br#"{"ok":true,"warmedBytes":262144}"#.to_vec()),
            _ => (404, vec![], vec![]),
        }
    });
    let env = TestEnv::new("album_stale");
    install(&env, &server.base_url);
    let player = player(&env);
    let wait_started = |expected| {
        let deadline = Instant::now() + Duration::from_secs(2);
        while started.load(Ordering::Acquire) != expected {
            assert!(Instant::now() < deadline, "fixture never started");
            thread::sleep(Duration::from_millis(5));
        }
    };
    thread::scope(|scope| {
        let stale = player
            .begin_plugin_album("album-fixture", "slow", 0)
            .unwrap();
        let worker = scope.spawn(move || stale.finish());
        wait_started(1);
        let newer = player
            .begin_plugin_album("album-fixture", "exact", 0)
            .unwrap();
        assert!(worker.join().unwrap().is_err());
        assert!(player.queue().is_empty());
        drop(newer);
    });
    thread::scope(|scope| {
        let token = env
            .plugins
            .begin_album_warmup("album-fixture", "slow")
            .unwrap();
        let plugins = env.plugins.clone();
        let worker = scope.spawn(move || plugins.finish_album_warmup(token));
        wait_started(2);
        assert!(env.plugins.cancel_album_warmup(token));
        assert_eq!(
            worker.join().unwrap().unwrap(),
            PluginWarmupOutcome::Skipped
        );
    });
    let fresh = env
        .plugins
        .begin_album_warmup("album-fixture", "exact")
        .unwrap();
    assert_eq!(
        env.plugins.finish_album_warmup(fresh).unwrap(),
        PluginWarmupOutcome::Warmed {
            warmed_bytes: 262144
        }
    );
    assert_eq!(
        env.plugins.finish_album_warmup(fresh).unwrap(),
        PluginWarmupOutcome::Skipped
    );
    let trace = trace.lock().unwrap();
    assert!(!trace.iter().any(|path| path == "/v1/streams/resolve"));
    assert_eq!(
        trace
            .iter()
            .filter(|path| *path == "/v1/streams/warmup")
            .count(),
        1
    );
}

#[test]
fn matching_album_warmup_survives_view_disposal_but_not_unrelated_play() {
    let posted = Arc::new(AtomicUsize::new(0));
    let release = Arc::new(AtomicBool::new(false));
    let observed = posted.clone();
    let permit = release.clone();
    let server = spawn_test_server(move |path, _, data| match path.as_str() {
        "/v1/albums/exact" => (200, vec![], detail("exact", false)),
        "/v1/health" => (
            200,
            vec![],
            br#"{"status":"ok","extensions":{"streamWarmup":1}}"#.to_vec(),
        ),
        "/v1/streams/warmup" => {
            let body: Value = serde_json::from_slice(&data).unwrap();
            assert_eq!(body["remoteId"], "first");
            observed.fetch_add(1, Ordering::AcqRel);
            let until = Instant::now() + Duration::from_secs(3);
            while !permit.load(Ordering::Acquire) {
                assert!(
                    Instant::now() < until,
                    "test did not release warmup receipt"
                );
                thread::sleep(Duration::from_millis(5));
            }
            (200, vec![], br#"{"ok":true,"warmedBytes":64}"#.to_vec())
        }
        _ => (404, vec![], vec![]),
    });
    let env = TestEnv::new("album_handoff");
    install(&env, &server.base_url);
    let player = player(&env);
    let wait_post = |expected| {
        let deadline = Instant::now() + Duration::from_secs(2);
        while posted.load(Ordering::Acquire) != expected {
            assert!(Instant::now() < deadline, "warmup POST not reached");
            thread::sleep(Duration::from_millis(5));
        }
    };
    let old_preview_epoch = env.plugins.available_album_preview_epoch().unwrap();
    thread::scope(|scope| {
        let token = env
            .plugins
            .begin_album_warmup("album-fixture", "exact")
            .unwrap();
        assert!(!env.plugins.album_preview_epoch_current(old_preview_epoch));
        let plugins = env.plugins.clone();
        let worker = scope.spawn(move || plugins.finish_album_warmup(token));
        wait_post(1);
        let play = player
            .begin_plugin_album("album-fixture", "exact", 0)
            .unwrap();
        // Kotlin disposal while preparing the same first occurrence cannot
        // cancel a running provider prefix needed by foreground playback.
        assert!(!env.plugins.cancel_album_warmup(token));
        assert!(
            env.plugins
                .begin_album_warmup("album-fixture", "unrelated")
                .is_err(),
            "a new preview cannot compete with foreground"
        );
        release.store(true, Ordering::Release);
        assert_eq!(
            worker.join().unwrap().unwrap(),
            PluginWarmupOutcome::Warmed { warmed_bytes: 64 }
        );
        drop(play);
    });
    assert!(!env.plugins.album_preview_epoch_current(old_preview_epoch));
    assert!(env.plugins.available_album_preview_epoch().is_some());
    release.store(false, Ordering::Release);
    thread::scope(|scope| {
        let token = env
            .plugins
            .begin_album_warmup("album-fixture", "exact")
            .unwrap();
        let plugins = env.plugins.clone();
        let worker = scope.spawn(move || plugins.finish_album_warmup(token));
        wait_post(2);
        // A second occurrence in the same album is NOT the first-track
        // target; a different explicit selection cancels the preview.
        let play = player
            .begin_plugin_album("album-fixture", "exact", 1)
            .unwrap();
        release.store(true, Ordering::Release);
        assert_eq!(
            worker.join().unwrap().unwrap(),
            PluginWarmupOutcome::Skipped
        );
        drop(play);
    });
    assert!(env.plugins.available_album_preview_epoch().is_some());
}

#[test]
fn explicit_album_preview_can_take_released_speculative_slot() {
    let posted = Arc::new(AtomicUsize::new(0));
    let observed = posted.clone();
    let server = spawn_test_server(move |path, _, _| match path.as_str() {
        "/v1/albums/exact" => (200, vec![], detail("exact", false)),
        "/v1/health" => (
            200,
            vec![],
            br#"{"status":"ok","extensions":{"streamWarmup":1}}"#.to_vec(),
        ),
        "/v1/streams/warmup" => {
            observed.fetch_add(1, Ordering::AcqRel);
            (200, vec![], br#"{"ok":true,"warmedBytes":64}"#.to_vec())
        }
        _ => (404, vec![], vec![]),
    });
    let env = TestEnv::new("album_warmup_slot");
    install(&env, &server.base_url);
    env.plugins.get_album("album-fixture", "exact").unwrap();
    let slot = env.plugins.stream_warmup_slot.try_acquire().unwrap();
    let token = env
        .plugins
        .begin_album_warmup("album-fixture", "exact")
        .unwrap();
    thread::scope(|scope| {
        let plugins = env.plugins.clone();
        let worker = scope.spawn(move || plugins.finish_album_warmup(token));
        // Let the preview contend on the already-held local permit. A normal
        // prefetch would return Skipped immediately; this brief explicit
        // preview wait accepts the permit released by the old speculation.
        thread::sleep(Duration::from_millis(100));
        assert_eq!(posted.load(Ordering::Acquire), 0);
        drop(slot);
        assert_eq!(
            worker.join().unwrap().unwrap(),
            PluginWarmupOutcome::Warmed { warmed_bytes: 64 }
        );
    });
    assert_eq!(posted.load(Ordering::Acquire), 1);
}
