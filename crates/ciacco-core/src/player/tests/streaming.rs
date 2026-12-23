//! The real resolver, expired media URL, Range reader, decoder, and queue
//! transition run on loopback. Only the hardware output is disabled.
use super::*;
use crate::plugins::{spawn_test_server, MockServer};
use serde_json::json;

type Calls = Arc<Mutex<Vec<(String, bool)>>>;
struct Fixture {
    env: TestEnv,
    _server: MockServer,
    calls: Calls,
}

impl Fixture {
    fn new(label: &str, ids: &[&str]) -> Self {
        Self::with_gate(label, ids, None)
    }
    fn with_gate(
        label: &str,
        ids: &[&str],
        gate: Option<(mpsc::Sender<()>, Mutex<mpsc::Receiver<()>>)>,
    ) -> Self {
        let env = setup_env(label);
        let calls = Calls::default();
        let log = calls.clone();
        let wav = fs::read(write_test_wav(&env.root, "short.wav", 0.7)).unwrap();
        let server = spawn_test_server(move |target, headers, body| {
            if target == "/v1/streams/resolve" {
                let args: serde_json::Value = serde_json::from_slice(&body).unwrap();
                let fresh = args["forceRefresh"] == true;
                let id = args["remoteId"].as_str().unwrap();
                log.lock().unwrap().push((id.into(), fresh));
                if let Some((entered, release)) = &gate {
                    let _ = entered.send(());
                    let _ = release.lock().unwrap().recv_timeout(Duration::from_secs(7));
                }
                let url = if id.starts_with("bad") || (id == "expired" && !fresh) {
                    "denied"
                } else {
                    "ok.wav"
                };
                let origin = &headers["host"];
                return (
                    200,
                    vec![],
                    json!({"url": format!("http://{origin}/{url}"), "mime":"audio/wav"})
                        .to_string()
                        .into_bytes(),
                );
            }
            if target == "/denied" {
                return (403, vec![], b"unavailable".to_vec());
            }
            assert_eq!(target, "/ok.wav");
            let requested = headers
                .get("range")
                .unwrap()
                .strip_prefix("bytes=")
                .unwrap();
            let (start, end) = requested.split_once('-').unwrap();
            let start = start.parse::<usize>().unwrap();
            let end = end
                .parse::<usize>()
                .unwrap_or(wav.len() - 1)
                .min(wav.len() - 1);
            if start >= wav.len() {
                return (416, vec![], vec![]);
            }
            (
                206,
                vec![
                    (
                        "Content-Range".into(),
                        format!("bytes {start}-{end}/{}", wav.len()),
                    ),
                    ("Content-Type".into(), "audio/wav".into()),
                ],
                wav[start..=end].to_vec(),
            )
        });
        let dir = env.root.join("stream-recovery-fixture");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("manifest.json"), json!({
            "id":"wave-fixture","name":"Wave fixture","version":"1.0.0","apiVersion":1,
            "runtime":"http","endpoint":server.base_url,"allowLocalhost":true,"capabilities":["stream"]
        }).to_string()).unwrap();
        let plugins = Arc::new(PluginManager::new(
            env.paths.plugins_dir(),
            env.paths.plugin_registry_cache_dir(),
            env.db.clone(),
            env.settings.clone(),
        ));
        plugins.install_from_dir(&dir).unwrap();
        plugins.set_enabled("wave-fixture", true).unwrap();
        env.player.set_plugins(plugins);
        env.settings
            .patch(SettingsPatch {
                infinite_queue: Some(false),
                gapless_playback: Some(false),
                ..Default::default()
            })
            .unwrap();
        {
            let mut s = env.player.lock_state();
            s.queue = ids
                .iter()
                .map(|id| {
                    queue_item(&Track {
                        path: format!("plugin://wave-fixture/{id}"),
                        title: (*id).into(),
                        duration_ms: 700,
                        ..Default::default()
                    })
                })
                .collect();
            s.queue_index = Some(0);
            s.playing = true;
            s.duration_ms = 700;
        }
        Self {
            env,
            calls,
            _server: server,
        }
    }
    fn warnings(&self) -> Vec<(String, bool)> {
        self.env
            .sink
            .events
            .lock()
            .unwrap()
            .iter()
            .filter_map(|e| match e {
                CoreEvent::PlaybackWarning { title, skipped, .. } => {
                    Some((title.clone(), *skipped))
                }
                _ => None,
            })
            .collect()
    }
    fn calls(&self) -> Vec<(String, bool)> {
        self.calls.lock().unwrap().clone()
    }
    fn decode_error(&self) -> PlayerSnapshot {
        self.env
            .player
            .handle_engine_eof(self.env.audio.transport_epoch(), TransportEnd::DecodeError)
            .unwrap()
    }
}

#[test]
fn expired_media_url_resolves_fresh_once_for_automatic_and_deferred_next() {
    for deferred in [false, true] {
        let f = Fixture::new("refresh", &["seed", "expired"]);
        let before = f.env.player.queue();
        let result = if deferred {
            f.env
                .player
                .begin_plugin_next()
                .unwrap()
                .unwrap()
                .finish()
                .unwrap()
        } else {
            f.env.player.handle_eof().unwrap()
        };
        assert!(result.playing && result.queue_index == 1);
        assert_eq!(f.env.player.queue(), before);
        assert_eq!(
            f.calls(),
            vec![("expired".into(), false), ("expired".into(), true)]
        );
        assert!(f.warnings().is_empty());
    }
}

#[test]
fn remote_queue_skips_two_broken_rows_but_stops_on_third() {
    for (ids, succeeds) in [
        (vec!["seed", "bad1", "bad2", "ok"], true),
        (
            vec!["seed", "bad1", "bad2", "bad3", "never-requested"],
            false,
        ),
    ] {
        let f = Fixture::new("skip-bound", &ids);
        let before = f.env.player.queue();
        let result = f.env.player.dispatch(PlayerCommand::Next).unwrap();
        assert_eq!((result.queue_index, result.playing), (3, succeeds));
        assert_eq!(f.env.player.queue(), before);
        let mut calls = vec![
            ("bad1".into(), false),
            ("bad1".into(), true),
            ("bad2".into(), false),
            ("bad2".into(), true),
        ];
        let mut warnings = vec![("bad1".into(), true), ("bad2".into(), true)];
        if succeeds {
            calls.push(("ok".into(), false));
        } else {
            calls.extend([("bad3".into(), false), ("bad3".into(), true)]);
            warnings.push(("bad3".into(), false));
        }
        assert_eq!(f.calls(), calls);
        assert_eq!(f.warnings(), warnings);
    }
}

#[test]
fn decode_recovery_resumes_at_pcm_position_once_and_ignores_stale_eof() {
    let f = Fixture::new("resume", &["expired"]);
    f.env.player.lock_state().position_ms = 350;
    let old_epoch = f.env.audio.transport_epoch();
    let snap = f.decode_error();
    assert!(snap.playing);
    assert!(
        snap.position_ms > 0 && snap.position_ms.abs_diff(350) < 30,
        "{}",
        snap.position_ms
    );
    assert!(f.warnings().is_empty());
    let stale = f
        .env
        .player
        .handle_engine_eof(old_epoch, TransportEnd::DecodeError)
        .unwrap();
    assert!(stale.playing);
    let done = f.decode_error();
    assert!(!done.playing);
    assert_eq!(f.calls(), vec![("expired".into(), true)]);
    assert_eq!(f.warnings(), vec![("expired".into(), false)]);
}

#[test]
fn zero_position_or_sleep_does_not_silently_restart_broken_remote() {
    let f = Fixture::new("zero", &["ok"]);
    assert!(!f.decode_error().playing);
    assert!(f.calls().is_empty());
    let f = Fixture::new("end-sleep", &["ok", "next"]);
    {
        let mut s = f.env.player.lock_state();
        s.position_ms = 350;
        s.sleep_timer_mode = SleepTimerMode::EndOfTrack;
    }
    assert!(!f.decode_error().playing);
    assert!(f.calls().is_empty());
    assert!(f.warnings().is_empty());
}

#[test]
fn volume_or_exhausted_preparation_slots_do_not_orphan_terminal_handoff() {
    let f = Fixture::new("slot", &["seed", "ok"]);
    let one = PluginPreparation::try_reserve(&f.env.player.inner.plugin_preparations).unwrap();
    let two = PluginPreparation::try_reserve(&f.env.player.inner.plugin_preparations).unwrap();
    let generation = *f.env.player.transport_guard();
    let player = f.env.player.clone();
    let t = std::thread::spawn(move || player.handle_eof().unwrap());
    let deadline = Instant::now() + Duration::from_secs(3);
    while *f.env.player.transport_guard() == generation {
        assert!(Instant::now() < deadline);
        std::thread::yield_now();
    }
    f.env
        .player
        .dispatch(PlayerCommand::SetVolume { volume: 0.25 })
        .unwrap();
    drop((one, two));
    assert!(t.join().unwrap().playing);
    assert_eq!(f.calls(), vec![("ok".into(), false)]);
}

#[test]
fn stopped_transport_cannot_be_revived_by_terminal_waiter() {
    let f = Fixture::new("cancel", &["seed", "ok"]);
    let one = PluginPreparation::try_reserve(&f.env.player.inner.plugin_preparations).unwrap();
    let two = PluginPreparation::try_reserve(&f.env.player.inner.plugin_preparations).unwrap();
    let generation = *f.env.player.transport_guard();
    let player = f.env.player.clone();
    let t = std::thread::spawn(move || player.handle_eof());
    let deadline = Instant::now() + Duration::from_secs(3);
    while *f.env.player.transport_guard() == generation {
        assert!(Instant::now() < deadline);
        std::thread::yield_now();
    }
    f.env.player.dispatch(PlayerCommand::Stop).unwrap();
    drop((one, two));
    assert!(t.join().unwrap().is_err());
    assert!(!f.env.player.snapshot().playing);
    assert!(f.calls().is_empty());
}

#[test]
fn policy_change_during_an_automatic_open_replans_sleep_instead_of_orphaning_eof() {
    let f = Fixture::new("replan", &["seed", "next"]);
    let one = PluginPreparation::try_reserve(&f.env.player.inner.plugin_preparations).unwrap();
    let two = PluginPreparation::try_reserve(&f.env.player.inner.plugin_preparations).unwrap();
    let generation = *f.env.player.transport_guard();
    let player = f.env.player.clone();
    let t = std::thread::spawn(move || player.handle_eof().unwrap());
    let deadline = Instant::now() + Duration::from_secs(3);
    while *f.env.player.transport_guard() == generation {
        assert!(Instant::now() < deadline);
        std::thread::yield_now();
    }
    f.env
        .player
        .dispatch(PlayerCommand::SetSleepTimer {
            mode: SleepTimerMode::EndOfTrack,
        })
        .unwrap();
    drop((one, two));
    let out = t.join().unwrap();
    assert!(!out.playing);
    assert_eq!(out.sleep_timer_mode, SleepTimerMode::Off);
    assert!(f.calls().is_empty());
}

#[test]
fn offline_recovery_never_reaches_the_resolver() {
    let f = Fixture::new("offline", &["seed", "next"]);
    f.env
        .settings
        .patch(SettingsPatch {
            internet_enabled: Some(false),
            ..Default::default()
        })
        .unwrap();
    assert!(!f.env.player.handle_eof().unwrap().playing);
    assert!(f.calls().is_empty());
}

#[test]
fn superseded_next_does_not_count_the_previous_track_twice() {
    let f = Fixture::new("stale", &["seed", "bad1"]);
    let mut local = insert_db_tracks(&f.env, 1);
    let local = local.pop().unwrap();
    {
        let mut state = f.env.player.lock_state();
        state.queue[0] = queue_item(&local);
    }
    let old = f.env.player.begin_plugin_next().unwrap().unwrap();
    let new = f.env.player.begin_plugin_next().unwrap().unwrap();
    assert!(old.finish().is_err());
    assert!(!new.finish().unwrap().playing);
    let stored = f.env.db.get_track_by_id(local.id).unwrap().unwrap();
    assert_eq!(stored.play_count + stored.skip_count, 1);
    assert_eq!(
        f.calls(),
        vec![("bad1".into(), false), ("bad1".into(), true)]
    );
}

#[test]
fn repeat_one_does_not_skip_a_broken_occurrence() {
    let f = Fixture::new("repeat", &["bad1", "never-requested"]);
    f.env.player.lock_state().loop_mode = LoopMode::One;
    assert!(!f.env.player.handle_eof().unwrap().playing);
    assert_eq!(
        f.calls(),
        vec![("bad1".into(), false), ("bad1".into(), true)]
    );
    assert_eq!(f.warnings(), vec![("bad1".into(), false)]);
}

#[test]
fn dislike_silences_before_remote_open_and_stop_fences_delayed_success() {
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let f = Fixture::with_gate(
        "dislike-slow",
        &["seed", "slow"],
        Some((entered_tx, Mutex::new(release_rx))),
    );
    let (saved_tx, saved_rx) = mpsc::channel();
    let p = f.env.player.clone();
    let t = std::thread::spawn(move || {
        saved_tx
            .send(p.set_plugin_track_reaction("wave-fixture", "seed", PluginTrackReaction::Dislike))
            .unwrap();
    });
    entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(saved_rx
        .recv_timeout(Duration::from_secs(2))
        .unwrap()
        .is_ok());
    assert!(!f.env.player.snapshot().playing);
    f.env.player.dispatch(PlayerCommand::Stop).unwrap();
    release_tx.send(()).unwrap();
    t.join().unwrap();
    let until = Instant::now() + Duration::from_secs(3);
    while f
        .env
        .player
        .inner
        .plugin_preparations
        .load(Ordering::Acquire)
        > 0
    {
        assert!(Instant::now() < until);
        std::thread::yield_now();
    }
    assert!(!f.env.player.snapshot().playing);
    assert_eq!(f.calls(), vec![("slow".into(), false)]);
}

#[test]
fn dislike_reaches_remote_successor_once_without_clicking_next_again() {
    let f = Fixture::new("dislike-remote", &["seed", "ok", "unrequested"]);
    f.env
        .player
        .set_plugin_track_reaction("wave-fixture", "seed", PluginTrackReaction::Dislike)
        .unwrap();
    let until = Instant::now() + Duration::from_secs(3);
    while !(f.env.player.snapshot().playing && f.env.player.snapshot().queue_index == 1) {
        assert!(Instant::now() < until);
        std::thread::yield_now();
    }
    assert_eq!(f.calls(), vec![("ok".into(), false)]);
}

#[test]
fn dislike_fallback_does_not_replay_rejected_recording_after_failed_remote_open() {
    for mode in [LoopMode::One, LoopMode::All] {
        let f = Fixture::new(
            "dislike-broken-then-duplicate",
            &["seed", "bad1", "seed", "ok"],
        );
        f.env.player.lock_state().loop_mode = mode;
        let before = f.env.player.queue();
        f.env
            .player
            .set_plugin_track_reaction("wave-fixture", "seed", PluginTrackReaction::Dislike)
            .unwrap();
        let until = Instant::now() + Duration::from_secs(5);
        while !(f.env.player.snapshot().playing && f.env.player.snapshot().queue_index == 3) {
            assert!(Instant::now() < until);
            std::thread::yield_now();
        }
        assert_eq!(before, f.env.player.queue());
        assert_eq!(
            f.calls(),
            vec![
                ("bad1".into(), false),
                ("bad1".into(), true),
                ("ok".into(), false)
            ]
        );
    }
}
