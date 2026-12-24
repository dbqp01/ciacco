use super::{spawn_test_server, write_test_plugin, TestEnv};
use crate::contracts::SettingsPatch;
use crate::plugins::{PluginManifest, PluginWarmupCurrent, PluginWarmupOutcome};
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc, Mutex,
};
use std::time::Duration;

fn install(env: &TestEnv, base: &str, capabilities: &[&str], token: bool) {
    let manifest: PluginManifest = serde_json::from_value(json!({
        "id":"warmup-fixture", "name":"Warmup Fixture", "apiVersion":1,
        "version":"1.0.0", "runtime":"http", "endpoint":base,
        "allowLocalhost":true, "capabilities":capabilities,
        "configSchema":[{"key":"token","label":"Fixture Token","type":"string","secret":true}]
    }))
    .unwrap();
    let source = env.root.join("warmup-source");
    write_test_plugin(&source, &manifest, "");
    env.plugins.install_from_dir(&source).unwrap();
    env.plugins
        .set_config(
            "warmup-fixture",
            if token {
                json!({"token":"synthetic-manager"})
            } else {
                json!({})
            },
            Some(true),
        )
        .unwrap();
}

fn active() -> PluginWarmupCurrent {
    Arc::new(|| true)
}

fn contract() -> Value {
    serde_json::from_str(include_str!("fixtures/bridge-v1-contract.json")).unwrap()
}

#[test]
fn manager_stream_warmup_shared_contract_receipt_status_and_rate_limit() {
    let fixture = contract();
    let warmup = &fixture["streamWarmup"];
    for case in warmup["cases"].as_array().unwrap() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let observed = calls.clone();
        let expected_request = case["request"].clone();
        let expected = expected_request.clone();
        let status = case["status"].as_u64().unwrap() as u16;
        let headers: Vec<_> = case["headers"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned()))
            .collect();
        let response = serde_json::to_vec(&case["body"]).unwrap();
        let health = serde_json::to_vec(
            &json!({"status":"ok", "extensions":warmup["managementExtensions"]}),
        )
        .unwrap();
        let server = spawn_test_server(move |path, headers_in, body| {
            observed.lock().unwrap().push(path.clone());
            assert_eq!(
                headers_in.get("authorization").map(String::as_str),
                Some("Bearer synthetic-manager")
            );
            match path.as_str() {
                "/v1/health" => (200, vec![], health.clone()),
                "/v1/streams/warmup" => {
                    assert_eq!(
                        headers_in.get("content-type").map(String::as_str),
                        Some("application/json")
                    );
                    assert_eq!(serde_json::from_slice::<Value>(&body).unwrap(), expected);
                    (status, headers.clone(), response.clone())
                }
                "/v1/streams/resolve" => (
                    200,
                    vec![],
                    br#"{"url":"https://fixture.invalid/audio","mime":"audio/wav"}"#.to_vec(),
                ),
                _ => (404, vec![], vec![]),
            }
        });
        let env = TestEnv::new("warmup_contract");
        install(&env, &server.base_url, &["stream", "health"], true);
        let uri = format!(
            "plugin://warmup-fixture/{}",
            expected_request["remoteId"].as_str().unwrap()
        );
        let quality = expected_request["quality"].as_str();
        let outcome = env.plugins.warmup_uri(&uri, quality, active()).unwrap();
        let expected = if status == 200 {
            PluginWarmupOutcome::Warmed {
                warmed_bytes: case["body"]["warmedBytes"].as_u64().unwrap(),
            }
        } else {
            PluginWarmupOutcome::Unavailable
        };
        assert_eq!(outcome, expected, "{}", case["name"]);
        assert_eq!(*calls.lock().unwrap(), ["/v1/health", "/v1/streams/warmup"]);
        if status == 429 {
            assert_eq!(
                env.plugins.warmup_uri(&uri, quality, active()).unwrap(),
                PluginWarmupOutcome::Unavailable
            );
            assert_eq!(*calls.lock().unwrap(), ["/v1/health", "/v1/streams/warmup"]);
            // Speculative rate limiting must not poison an unrelated actual
            // playback resolve in the same provider/account scope.
            assert!(env
                .plugins
                .resolve_playback_uri("plugin://warmup-fixture/foreground-other", None, false)
                .is_ok());
            assert_eq!(
                *calls.lock().unwrap(),
                ["/v1/health", "/v1/streams/warmup", "/v1/streams/resolve"]
            );
        }
    }
}

#[test]
fn warmup_is_explicit_and_not_added_to_ordinary_resolution() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let observed = calls.clone();
    let server = spawn_test_server(move |path, _, _| {
        observed.lock().unwrap().push(path.clone());
        match path.as_str() {
            "/v1/streams/resolve" => (
                200,
                vec![],
                br#"{"url":"https://fixture.invalid/audio","mime":"audio/wav"}"#.to_vec(),
            ),
            _ => (404, vec![], vec![]),
        }
    });
    let env = TestEnv::new("warmup_foreground");
    install(&env, &server.base_url, &["stream", "health"], true);
    let uri = "plugin://warmup-fixture/synthetic";
    assert!(env.plugins.resolve_uri(uri, None).is_ok());
    assert!(env.plugins.resolve_playback_uri(uri, None, false).is_ok());
    assert_eq!(
        *calls.lock().unwrap(),
        ["/v1/streams/resolve", "/v1/streams/resolve"]
    );
}

#[test]
fn warmup_selection_legacy_caps_and_malformed_receipts() {
    for (capabilities, token, health, status, receipt, expected, expected_calls) in [
        (
            vec!["stream"],
            true,
            json!({"status":"ok","extensions":{"streamWarmup":1}}),
            200,
            json!({"ok":true,"warmedBytes":0}),
            PluginWarmupOutcome::Unsupported,
            vec![],
        ),
        (
            vec!["stream", "health"],
            false,
            json!({"status":"ok","extensions":{"streamWarmup":1}}),
            200,
            json!({"ok":true,"warmedBytes":0}),
            PluginWarmupOutcome::Unsupported,
            vec![],
        ),
        (
            vec!["stream", "health"],
            true,
            json!({"status":"ok"}),
            200,
            json!({"ok":true,"warmedBytes":0}),
            PluginWarmupOutcome::Unsupported,
            vec!["/v1/health"],
        ),
        (
            vec!["stream", "health"],
            true,
            json!({"status":"ok","extensions":{"streamWarmup":2}}),
            200,
            json!({"ok":true,"warmedBytes":0}),
            PluginWarmupOutcome::Unsupported,
            vec!["/v1/health"],
        ),
        (
            vec!["stream", "health"],
            true,
            json!({"status":"ok","extensions":{"streamWarmup":1}}),
            404,
            json!({}),
            PluginWarmupOutcome::Unsupported,
            vec!["/v1/health", "/v1/streams/warmup"],
        ),
        (
            vec!["stream", "health"],
            true,
            json!({"status":"ok","extensions":{"streamWarmup":1}}),
            200,
            json!({"ok":true,"warmedBytes":262145}),
            PluginWarmupOutcome::Unavailable,
            vec!["/v1/health", "/v1/streams/warmup"],
        ),
        (
            vec!["stream", "health"],
            true,
            json!({"status":"ok","extensions":{"streamWarmup":1}}),
            200,
            json!({"ok":false,"warmedBytes":0}),
            PluginWarmupOutcome::Unavailable,
            vec!["/v1/health", "/v1/streams/warmup"],
        ),
    ] {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let observed = calls.clone();
        let server = spawn_test_server(move |path, _, _| {
            observed.lock().unwrap().push(path.clone());
            if path == "/v1/health" {
                (200, vec![], serde_json::to_vec(&health).unwrap())
            } else {
                (status, vec![], serde_json::to_vec(&receipt).unwrap())
            }
        });
        let env = TestEnv::new("warmup_legacy");
        install(&env, &server.base_url, &capabilities, token);
        assert_eq!(
            env.plugins
                .warmup_uri("plugin://warmup-fixture/synthetic", None, active())
                .unwrap(),
            expected
        );
        assert_eq!(*calls.lock().unwrap(), expected_calls);
    }
    let env = TestEnv::new("warmup_permission");
    let server = spawn_test_server(|_, _, _| panic!("operation without Stream permission"));
    install(&env, &server.base_url, &["health"], true);
    assert!(env
        .plugins
        .warmup_uri("plugin://warmup-fixture/synthetic", None, active())
        .is_err());
}

#[test]
fn warmup_cancellation_and_permission_revocations_do_not_retry() {
    for mode in ["caller", "internet", "source"] {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let observed = calls.clone();
        let (entered_tx, entered_rx) = mpsc::channel();
        let server = spawn_test_server(move |path, _, _| {
            observed.lock().unwrap().push(path.clone());
            if path == "/v1/health" {
                (
                    200,
                    vec![],
                    br#"{"status":"ok","extensions":{"streamWarmup":1}}"#.to_vec(),
                )
            } else {
                entered_tx.send(()).unwrap();
                std::thread::sleep(Duration::from_millis(300));
                (200, vec![], br#"{"ok":true,"warmedBytes":1}"#.to_vec())
            }
        });
        let env = TestEnv::new("warmup_cancel");
        install(&env, &server.base_url, &["stream", "health"], true);
        let current = Arc::new(AtomicBool::new(true));
        let current_worker = current.clone();
        let manager = env.plugins.clone();
        let worker = std::thread::spawn(move || {
            manager.warmup_uri(
                "plugin://warmup-fixture/synthetic",
                Some("high"),
                Arc::new(move || current_worker.load(Ordering::Acquire)),
            )
        });
        entered_rx.recv_timeout(Duration::from_secs(4)).unwrap();
        // A second request cannot wait behind or compete with the active slot.
        assert_eq!(
            env.plugins
                .warmup_uri("plugin://warmup-fixture/other", None, active())
                .unwrap(),
            PluginWarmupOutcome::Skipped
        );
        if mode == "internet" {
            env.settings
                .patch(SettingsPatch {
                    internet_enabled: Some(false),
                    ..Default::default()
                })
                .unwrap();
            env.settings
                .patch(SettingsPatch {
                    internet_enabled: Some(true),
                    ..Default::default()
                })
                .unwrap();
            assert!(worker.join().unwrap().is_err());
        } else {
            if mode == "source" {
                env.plugins.set_enabled("warmup-fixture", false).unwrap();
                env.plugins.set_enabled("warmup-fixture", true).unwrap();
            } else {
                current.store(false, Ordering::Release);
            }
            assert_eq!(
                worker.join().unwrap().unwrap(),
                PluginWarmupOutcome::Skipped
            );
        }
        assert_eq!(*calls.lock().unwrap(), ["/v1/health", "/v1/streams/warmup"]);
    }
}

#[test]
fn player_background_prefetch_negotiates_warmup_without_duplicate_range_or_foreground_effect() {
    use crate::audio::AudioEngine;
    use crate::contracts::{EventSink, NullEventSink};
    use crate::models::Track;
    use crate::player::Player;
    use std::time::Instant;

    // Success: only the optional bridge prefix call for the next track.
    // Legacy endpoint: retain the existing resolve + initial Range behavior.
    // 429: speculative attempt stops (current transport keeps playing).
    for mode in ["success", "legacy", "rate-limited"] {
        let calls = Arc::new(Mutex::new(Vec::<(String, Option<String>)>::new()));
        let observed = calls.clone();
        let base = Arc::new(Mutex::new(String::new()));
        let fixture_base = base.clone();
        let wav = super::build_wav_bytes(44_100, 2, 3.0);
        let server = spawn_test_server(move |target, headers, body| {
            let remote = serde_json::from_slice::<Value>(&body)
                .ok()
                .and_then(|v| v["remoteId"].as_str().map(str::to_owned));
            observed
                .lock()
                .unwrap()
                .push((target.clone(), remote.clone()));
            match target.as_str() {
                "/v1/health" => (200, vec![], br#"{"status":"ok","extensions":{"streamWarmup":1}}"#.to_vec()),
                "/v1/streams/warmup" => {
                    assert_eq!(remote.as_deref(), Some("song-2"));
                    assert_eq!(headers.get("authorization").map(String::as_str), Some("Bearer synthetic-manager"));
                    match mode {
                        "legacy" => (404, vec![], vec![]),
                        "rate-limited" => (429, vec![("Retry-After".into(), "30".into())], br#"{"code":"rateLimited","retryAfterMs":30000}"#.to_vec()),
                        _ => (200, vec![], br#"{"ok":true,"warmedBytes":262144}"#.to_vec()),
                    }
                }
                "/v1/streams/resolve" => (200, vec![], serde_json::to_vec(&json!({"url":format!("{}/{}", fixture_base.lock().unwrap(), remote.unwrap()),"mime":"audio/wav","bitrate":1411})).unwrap()),
                "/song-1" | "/song-2" => {
                    let ranged = headers.get("range").and_then(|range| range.strip_prefix("bytes=")).and_then(|range| range.split_once('-'));
                    let (start, end) = ranged.map_or((0, wav.len()-1), |(start,end)| {
                        let start = start.parse::<usize>().unwrap_or(0).min(wav.len()-1);
                        let end = end.parse::<usize>().unwrap_or(wav.len()-1).min(wav.len()-1);
                        (start, end.max(start))
                    });
                    let mut response_headers = vec![("Content-Type".into(), "audio/wav".into()), ("Accept-Ranges".into(), "bytes".into())];
                    if ranged.is_some() {response_headers.push(("Content-Range".into(), format!("bytes {start}-{end}/{}", wav.len())));}
                    (if ranged.is_some(){206}else{200}, response_headers, wav[start..=end].to_vec())
                }
                _ => (404, vec![], vec![]),
            }
        });
        *base.lock().unwrap() = server.base_url.clone();
        let env = TestEnv::new("player_stream_warmup");
        install(&env, &server.base_url, &["stream", "health"], true);
        env.settings
            .patch(SettingsPatch {
                gapless_playback: Some(false),
                crossfade_ms: Some(0),
                ..Default::default()
            })
            .unwrap();
        let sink: Arc<dyn EventSink> = Arc::new(NullEventSink);
        let audio = Arc::new(AudioEngine::new_with_options(sink.clone(), false));
        let player = Player::new(
            audio,
            env.db.clone(),
            env.settings.clone(),
            sink,
            env.paths.clone(),
        );
        player.set_plugins(env.plugins.clone());
        let first = Track {
            path: "plugin://warmup-fixture/song-1".into(),
            title: "First synthetic".into(),
            duration_ms: 180_000,
            ..Track::default()
        };
        let second = Track {
            path: "plugin://warmup-fixture/song-2".into(),
            title: "Second synthetic".into(),
            duration_ms: 180_000,
            ..Track::default()
        };
        let snapshot = player.play_queue(vec![first, second], 0).unwrap();
        assert!(snapshot.playing);
        assert_eq!(snapshot.queue_index, 0);
        let wait_until = Instant::now() + Duration::from_secs(4);
        loop {
            let trace = calls.lock().unwrap();
            let warmed = trace.iter().any(|(path, _)| path == "/v1/streams/warmup");
            let classic_range = trace.iter().any(|(path, _)| path == "/song-2");
            if warmed && (mode != "legacy" || classic_range) {
                break;
            }
            assert!(
                Instant::now() < wait_until,
                "prefetch did not complete expected stage in {mode}: {trace:?}"
            );
            drop(trace);
            std::thread::sleep(Duration::from_millis(20));
        }
        // Give the background worker time to process the mock receipt before
        // verifying that it did not issue an unnecessary Classic fallback.
        std::thread::sleep(Duration::from_millis(150));
        let trace = calls.lock().unwrap();
        assert_eq!(
            trace
                .iter()
                .filter(|(path, _)| path == "/v1/streams/warmup")
                .count(),
            1,
            "{mode}"
        );
        assert_eq!(
            trace
                .iter()
                .any(|(path, id)| path == "/v1/streams/resolve" && id.as_deref() == Some("song-2")),
            mode == "legacy",
            "{mode}: {trace:?}"
        );
        assert_eq!(
            trace.iter().any(|(path, _)| path == "/song-2"),
            mode == "legacy",
            "{mode}: {trace:?}"
        );
        drop(trace);
        assert_eq!(
            player.snapshot().queue_index,
            0,
            "prefetch changed transport in {mode}"
        );
    }
}
