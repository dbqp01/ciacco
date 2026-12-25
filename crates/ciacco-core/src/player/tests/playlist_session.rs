use super::*;

fn restore_player(env: &TestEnv) -> Player {
    Player::new(
        Arc::new(AudioEngine::new_with_options(
            Arc::new(NullEventSink),
            false,
        )),
        Arc::clone(&env.db),
        Arc::clone(&env.settings),
        Arc::new(NullEventSink),
        env.paths.clone(),
    )
}

fn library_events(env: &TestEnv) -> usize {
    env.sink
        .events
        .lock()
        .unwrap()
        .iter()
        .filter(|event| matches!(event, CoreEvent::LibraryUpdated))
        .count()
}

fn set_test_queue(env: &TestEnv, paths: &[&str]) {
    let mut state = env.player.lock_state();
    state.queue = paths
        .iter()
        .map(|path| {
            queue_item(&Track {
                path: (*path).to_string(),
                title: "Fixture".into(),
                ..Track::default()
            })
        })
        .collect();
    state.queue_index = (!state.queue.is_empty()).then_some(0);
    state.original_queue.clear();
}

fn assert_playback_state(env: &TestEnv, before: &PlayerSnapshot) {
    let after = env.player.snapshot();
    assert_eq!(after.track_id, before.track_id);
    assert_eq!(after.queue_index, before.queue_index);
    assert_eq!(after.queue_len, before.queue_len);
    assert_eq!(after.playing, before.playing);
    assert_eq!(after.paused, before.paused);
    assert_eq!(after.volume, before.volume);
    assert_eq!(after.shuffle, before.shuffle);
    assert_eq!(after.loop_mode, before.loop_mode);
}

fn assert_timer_and_audio_settings(
    env: &TestEnv,
    expected_mode: SleepTimerMode,
    expected_volume: f32,
    before: &(bool, f32, f32),
) {
    let snapshot = env.player.snapshot();
    assert_eq!(snapshot.sleep_timer_mode, expected_mode);
    assert!((snapshot.volume - expected_volume).abs() < 1e-6);
    match expected_mode {
        SleepTimerMode::Minutes(_) => {
            assert!(snapshot
                .sleep_timer_remaining_sec
                .is_some_and(|sec| sec > 0));
        }
        _ => assert_eq!(snapshot.sleep_timer_remaining_sec, None),
    }
    let settings = env.settings.get();
    assert_eq!(settings.ambient_mode, before.0);
    assert_eq!(settings.volume, before.1);
    assert_eq!(settings.ambient_volume, before.2);
}

#[test]
fn save_queue_as_playlist_dedupes_exact_paths_and_preserves_playback() {
    let env = setup_env("queue-save-playlist");
    env.settings
        .patch(SettingsPatch {
            infinite_queue: Some(false),
            volume: Some(0.37),
            ambient_mode: Some(true),
            ambient_volume: Some(0.22),
            ..Default::default()
        })
        .unwrap();
    env.player.sync_settings();
    let tracks = insert_db_tracks(&env, 2);
    env.player
        .play_queue(
            vec![tracks[0].clone(), tracks[1].clone(), tracks[0].clone()],
            1,
        )
        .unwrap();
    let queue_before = env.player.queue();
    let snapshot_before = env.player.snapshot();
    let playback_events_before = env.sink.playback_events().len();
    let library_events_before = library_events(&env);
    let session_before = fs::read(env.paths.session_path()).unwrap();
    let audio_epoch = env.audio.transport_epoch();
    let audio_settings = (
        env.settings.get().ambient_mode,
        env.settings.get().volume,
        env.settings.get().ambient_volume,
    );

    let playlist = env
        .player
        .save_queue_as_playlist("  Viaje nocturno  ")
        .unwrap();
    assert_eq!(playlist.name, "Viaje nocturno");
    assert_eq!(
        playlist.track_paths,
        vec![tracks[0].path.clone(), tracks[1].path.clone()]
    );
    assert_eq!(env.db.get_custom_playlists().unwrap().len(), 1);
    assert_eq!(library_events(&env), library_events_before + 1);
    assert_eq!(env.sink.playback_events().len(), playback_events_before);
    assert_eq!(env.player.queue(), queue_before);
    assert_playback_state(&env, &snapshot_before);
    assert_eq!(env.audio.transport_epoch(), audio_epoch);
    assert_eq!(fs::read(env.paths.session_path()).unwrap(), session_before);
    assert_timer_and_audio_settings(
        &env,
        snapshot_before.sleep_timer_mode,
        snapshot_before.volume,
        &audio_settings,
    );

    env.db
        .set_custom_playlist_tracks(&playlist.path, std::slice::from_ref(&tracks[1].path))
        .unwrap();
    let edited = env
        .db
        .get_custom_playlists()
        .unwrap()
        .into_iter()
        .find(|item| item.path == playlist.path)
        .unwrap();
    assert_eq!(edited.track_paths, vec![tracks[1].path.clone()]);
    assert_eq!(env.player.queue(), queue_before);
    assert_playback_state(&env, &snapshot_before);
}

#[test]
fn save_queue_as_playlist_rejects_empty_and_invalid_paths_without_writes() {
    let env = setup_env("queue-save-reject");
    assert!(matches!(
        env.player.save_queue_as_playlist("Vacía"),
        Err(CoreError::InvalidArgument(_))
    ));
    assert!(env.db.get_custom_playlists().unwrap().is_empty());
    assert_eq!(library_events(&env), 0);

    for path in [
        "",
        "   ",
        " leading.wav",
        "trailing.wav ",
        "#EXTM3U",
        "plugin://fixture/song",
        "line\nbreak.wav",
        "carriage\rreturn.wav",
        "nul\0byte.wav",
    ] {
        set_test_queue(&env, &[path]);
        let queue_before = env.player.queue();
        assert!(
            matches!(
                env.player.save_queue_as_playlist("No debe existir"),
                Err(CoreError::InvalidArgument(_))
            ),
            "{path:?}"
        );
        assert_eq!(env.player.queue(), queue_before);
        assert!(env.db.get_custom_playlists().unwrap().is_empty());
        assert_eq!(library_events(&env), 0);
    }

    let tracks = insert_db_tracks(&env, 1);
    set_test_queue(
        &env,
        &[tracks[0].path.as_str(), "plugin://fixture/session-only"],
    );
    assert!(matches!(
        env.player.save_queue_as_playlist("Mixta"),
        Err(CoreError::InvalidArgument(_))
    ));
    assert!(env.db.get_custom_playlists().unwrap().is_empty());
    assert_eq!(library_events(&env), 0);

    set_test_queue(&env, &[tracks[0].path.as_str(), tracks[0].path.as_str()]);
    let snapshot_before = env.player.snapshot();
    let playlist = env.player.save_queue_as_playlist("   ").unwrap();
    assert_eq!(playlist.name, "Cola guardada");
    assert_eq!(playlist.track_paths, vec![tracks[0].path.clone()]);
    assert_eq!(library_events(&env), 1);
    assert_playback_state(&env, &snapshot_before);
    assert_eq!(env.db.get_custom_playlists().unwrap().len(), 1);
}

#[test]
fn sleep_timer_and_audio_settings_survive_queue_edits_and_reopen() {
    let env = setup_env("sleep-timer-reopen");
    env.settings
        .patch(SettingsPatch {
            infinite_queue: Some(false),
            volume: Some(0.37),
            ambient_mode: Some(true),
            ambient_volume: Some(0.22),
            ..Default::default()
        })
        .unwrap();
    env.player.sync_settings();
    let tracks = insert_db_tracks(&env, 3);
    env.player
        .play_queue(
            vec![
                tracks[0].clone(),
                tracks[1].clone(),
                tracks[0].clone(),
                tracks[2].clone(),
            ],
            1,
        )
        .unwrap();
    let audio_settings = (
        env.settings.get().ambient_mode,
        env.settings.get().volume,
        env.settings.get().ambient_volume,
    );
    let volume_before = env.player.snapshot().volume;
    env.player
        .dispatch(PlayerCommand::SetSleepTimer {
            mode: SleepTimerMode::Minutes(30),
        })
        .unwrap();
    let timer_snapshot = env.player.snapshot();
    assert_eq!(timer_snapshot.sleep_timer_mode, SleepTimerMode::Minutes(30));
    assert!(timer_snapshot
        .sleep_timer_remaining_sec
        .is_some_and(|sec| (1790..=1800).contains(&sec)));
    let stored: PersistedSession =
        serde_json::from_slice(&fs::read(env.paths.session_path()).unwrap()).unwrap();
    assert_eq!(stored.sleep_timer_mode, SleepTimerMode::Minutes(30));
    assert!(stored.sleep_timer_deadline_unix_ms.is_some());

    let initial = env.player.queue();
    let moved = env
        .player
        .move_queue_entry(3, &initial[3].entry_id, 0)
        .unwrap();
    assert_eq!(moved.track_id, Some(tracks[1].id));
    assert_timer_and_audio_settings(
        &env,
        SleepTimerMode::Minutes(30),
        volume_before,
        &audio_settings,
    );

    let session_before_playlist = fs::read(env.paths.session_path()).unwrap();
    env.player
        .save_queue_as_playlist("Antes de dormir")
        .unwrap();
    assert_eq!(
        fs::read(env.paths.session_path()).unwrap(),
        session_before_playlist
    );
    assert_timer_and_audio_settings(
        &env,
        SleepTimerMode::Minutes(30),
        volume_before,
        &audio_settings,
    );

    env.player.save_session();
    let after_move = env.player.queue();
    let removed = env
        .player
        .remove_queue_entry(0, &after_move[0].entry_id)
        .unwrap();
    assert_eq!(removed.track_id, Some(tracks[1].id));
    assert_timer_and_audio_settings(
        &env,
        SleepTimerMode::Minutes(30),
        volume_before,
        &audio_settings,
    );

    let queue_before_clear = env.player.queue();
    let current_id = queue_before_clear[removed.queue_index].entry_id.clone();
    let (cleared, kept) = env.player.clear_queue_except_entry(&current_id).unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].entry_id, current_id);
    assert_eq!(cleared.track_id, Some(tracks[1].id));
    assert_eq!(cleared.sleep_timer_mode, SleepTimerMode::Minutes(30));
    assert!(cleared
        .sleep_timer_remaining_sec
        .is_some_and(|sec| sec > 1700));
    assert_timer_and_audio_settings(
        &env,
        SleepTimerMode::Minutes(30),
        volume_before,
        &audio_settings,
    );
    let stored: PersistedSession =
        serde_json::from_slice(&fs::read(env.paths.session_path()).unwrap()).unwrap();
    assert_eq!(stored.sleep_timer_mode, SleepTimerMode::Minutes(30));
    assert_eq!(stored.queue.len(), 1);
    assert!(stored
        .sleep_timer_deadline_unix_ms
        .is_some_and(|deadline| deadline > unix_time_ms().unwrap()));

    let restored = restore_player(&env);
    let reopened = restored.restore_session().unwrap();
    assert_eq!(restored.queue().len(), 1);
    assert_eq!(reopened.track_id, Some(tracks[1].id));
    assert_eq!(reopened.sleep_timer_mode, SleepTimerMode::Minutes(30));
    assert!(reopened
        .sleep_timer_remaining_sec
        .is_some_and(|sec| sec > 1700 && sec <= 1800));
    assert!((reopened.volume - volume_before).abs() < 1e-6);
    let settings = env.settings.get();
    assert_eq!(settings.ambient_mode, audio_settings.0);
    assert_eq!(settings.volume, audio_settings.1);
    assert_eq!(settings.ambient_volume, audio_settings.2);

    env.player
        .dispatch(PlayerCommand::SetSleepTimer {
            mode: SleepTimerMode::EndOfTrack,
        })
        .unwrap();
    let stored: PersistedSession =
        serde_json::from_slice(&fs::read(env.paths.session_path()).unwrap()).unwrap();
    assert_eq!(stored.sleep_timer_mode, SleepTimerMode::EndOfTrack);
    assert_eq!(stored.sleep_timer_deadline_unix_ms, None);
    let end_of_track = restore_player(&env);
    let restored_end = end_of_track.restore_session().unwrap();
    assert_eq!(restored_end.sleep_timer_mode, SleepTimerMode::EndOfTrack);
    assert_eq!(restored_end.sleep_timer_remaining_sec, None);
    assert_eq!(restored_end.track_id, Some(tracks[1].id));
    assert!((restored_end.volume - volume_before).abs() < 1e-6);
}

#[test]
fn sleep_timer_session_is_backward_compatible_and_handles_expiry_corruption() {
    let env = setup_env("sleep-timer-compat");
    env.settings
        .patch(SettingsPatch {
            infinite_queue: Some(false),
            volume: Some(0.37),
            ambient_mode: Some(true),
            ambient_volume: Some(0.22),
            ..Default::default()
        })
        .unwrap();
    env.player.sync_settings();
    let tracks = insert_db_tracks(&env, 2);
    env.player.play_queue(tracks.clone(), 0).unwrap();
    env.player
        .dispatch(PlayerCommand::SetSleepTimer {
            mode: SleepTimerMode::EndOfTrack,
        })
        .unwrap();
    env.player.save_session();
    let before = env.player.snapshot();

    fs::write(env.paths.session_path(), b"not-json").unwrap();
    let rejected = env.player.restore_session().unwrap();
    assert_eq!(rejected.track_id, before.track_id);
    assert_eq!(rejected.queue_index, before.queue_index);
    assert_eq!(rejected.sleep_timer_mode, SleepTimerMode::EndOfTrack);

    let missing = serde_json::json!({
        "queue": [],
        "queueIndex": 0,
        "currentPath": "Z:\\missing\\session.flac",
        "shuffle": false,
        "loopMode": "off",
        "positionMs": 0,
        "sleepTimerMode": {"kind": "minutes", "minutes": 5},
        "sleepTimerDeadlineUnixMs": unix_time_ms().unwrap() + 60_000
    });
    fs::write(
        env.paths.session_path(),
        serde_json::to_vec(&missing).unwrap(),
    )
    .unwrap();
    let rejected = env.player.restore_session().unwrap();
    assert_eq!(rejected.track_id, before.track_id);
    assert_eq!(rejected.sleep_timer_mode, SleepTimerMode::EndOfTrack);
    assert_eq!(env.player.queue().len(), 2);
    assert_timer_and_audio_settings(
        &env,
        SleepTimerMode::EndOfTrack,
        before.volume,
        &(
            env.settings.get().ambient_mode,
            env.settings.get().volume,
            env.settings.get().ambient_volume,
        ),
    );

    env.player.save_session();
    let mut legacy: serde_json::Value =
        serde_json::from_slice(&fs::read(env.paths.session_path()).unwrap()).unwrap();
    legacy.as_object_mut().unwrap().remove("sleepTimerMode");
    legacy
        .as_object_mut()
        .unwrap()
        .remove("sleepTimerDeadlineUnixMs");
    fs::write(
        env.paths.session_path(),
        serde_json::to_vec(&legacy).unwrap(),
    )
    .unwrap();
    let legacy_player = restore_player(&env);
    let legacy_snapshot = legacy_player.restore_session().unwrap();
    assert_eq!(legacy_player.queue().len(), 2);
    assert_eq!(legacy_snapshot.track_id, Some(tracks[0].id));
    assert_eq!(legacy_snapshot.sleep_timer_mode, SleepTimerMode::Off);
    assert_eq!(legacy_snapshot.sleep_timer_remaining_sec, None);

    let mut expired = legacy.clone();
    let expired_object = expired.as_object_mut().unwrap();
    expired_object.insert(
        "sleepTimerMode".into(),
        serde_json::json!({"kind": "minutes", "minutes": 5}),
    );
    expired_object.insert(
        "sleepTimerDeadlineUnixMs".into(),
        serde_json::json!(unix_time_ms().unwrap().saturating_sub(1_000)),
    );
    fs::write(
        env.paths.session_path(),
        serde_json::to_vec(&expired).unwrap(),
    )
    .unwrap();
    let expired_player = restore_player(&env);
    let expired_snapshot = expired_player.restore_session().unwrap();
    assert_eq!(expired_player.queue().len(), 2);
    assert_eq!(expired_snapshot.track_id, Some(tracks[0].id));
    assert_eq!(expired_snapshot.sleep_timer_mode, SleepTimerMode::Off);
    assert_eq!(expired_snapshot.sleep_timer_remaining_sec, None);
}

#[test]
fn expired_sleep_timer_is_persisted_as_off_without_changing_queue_or_volume() {
    let env = setup_env("sleep-timer-expire-persist");
    env.settings
        .patch(SettingsPatch {
            infinite_queue: Some(false),
            volume: Some(0.37),
            ambient_mode: Some(true),
            ambient_volume: Some(0.22),
            ..Default::default()
        })
        .unwrap();
    env.player.sync_settings();
    let tracks = insert_db_tracks(&env, 2);
    env.player.play_queue(tracks.clone(), 0).unwrap();
    env.player.dispatch(PlayerCommand::Pause).unwrap();
    let volume_before = env.player.snapshot().volume;
    env.player
        .dispatch(PlayerCommand::SetSleepTimer {
            mode: SleepTimerMode::Minutes(2),
        })
        .unwrap();
    let generation = env.player.lock_state().sleep_generation;
    env.player.expire_sleep_timer(generation);
    let expired = env.player.snapshot();
    assert_eq!(expired.sleep_timer_mode, SleepTimerMode::Off);
    assert_eq!(expired.sleep_timer_remaining_sec, None);
    assert!(expired.paused);
    assert!(!expired.playing);
    assert_eq!(expired.track_id, Some(tracks[0].id));
    assert!((expired.volume - volume_before).abs() < 1e-6);
    assert!(env.settings.get().ambient_mode);
    let stored: PersistedSession =
        serde_json::from_slice(&fs::read(env.paths.session_path()).unwrap()).unwrap();
    assert_eq!(stored.sleep_timer_mode, SleepTimerMode::Off);
    assert_eq!(stored.sleep_timer_deadline_unix_ms, None);
    assert_eq!(stored.queue_index, 0);
    let restored = restore_player(&env);
    let restored_snapshot = restored.restore_session().unwrap();
    assert_eq!(restored_snapshot.sleep_timer_mode, SleepTimerMode::Off);
    assert_eq!(restored_snapshot.track_id, Some(tracks[0].id));
    assert!((restored_snapshot.volume - volume_before).abs() < 1e-6);
}

#[cfg(windows)]
#[test]
fn locked_session_rejects_edits_without_losing_timer_volume_or_ambient() {
    use std::os::windows::fs::OpenOptionsExt;

    let env = setup_env("sleep-timer-locked-session");
    env.settings
        .patch(SettingsPatch {
            infinite_queue: Some(false),
            volume: Some(0.37),
            ambient_mode: Some(true),
            ambient_volume: Some(0.22),
            ..Default::default()
        })
        .unwrap();
    env.player.sync_settings();
    let tracks = insert_db_tracks(&env, 3);
    env.player.play_queue(tracks.clone(), 1).unwrap();
    env.player.dispatch(PlayerCommand::Pause).unwrap();
    env.player
        .dispatch(PlayerCommand::SetSleepTimer {
            mode: SleepTimerMode::Minutes(15),
        })
        .unwrap();
    let queue_before = env.player.queue();
    let snapshot_before = env.player.snapshot();
    let settings_before = env.settings.get();
    let saved_before = fs::read(env.paths.session_path()).unwrap();
    assert_eq!(
        snapshot_before.sleep_timer_mode,
        SleepTimerMode::Minutes(15)
    );
    assert!(snapshot_before.sleep_timer_remaining_sec.is_some());

    let lock = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(env.paths.session_path())
        .unwrap();
    for result in [
        env.player.move_queue_entry(2, &queue_before[2].entry_id, 0),
        env.player.remove_queue_entry(0, &queue_before[0].entry_id),
        env.player
            .clear_queue_except_entry(&queue_before[1].entry_id)
            .map(|_| PlayerSnapshot::default()),
    ] {
        assert!(matches!(result, Err(CoreError::Internal(_))));
        assert_eq!(env.player.queue(), queue_before);
        assert_playback_state(&env, &snapshot_before);
        let snapshot = env.player.snapshot();
        assert_eq!(snapshot.sleep_timer_mode, SleepTimerMode::Minutes(15));
        let remaining = snapshot.sleep_timer_remaining_sec.unwrap();
        let previous = snapshot_before.sleep_timer_remaining_sec.unwrap();
        assert!(remaining <= previous && previous - remaining <= 2);
        assert_eq!(fs::read(env.paths.session_path()).unwrap(), saved_before);
        let settings = env.settings.get();
        assert_eq!(settings.ambient_mode, settings_before.ambient_mode);
        assert_eq!(settings.volume, settings_before.volume);
        assert_eq!(settings.ambient_volume, settings_before.ambient_volume);
    }
    drop(lock);

    let moved = env
        .player
        .move_queue_entry(2, &queue_before[2].entry_id, 0)
        .unwrap();
    assert_eq!(moved.sleep_timer_mode, SleepTimerMode::Minutes(15));
    let restored = restore_player(&env);
    let restored_snapshot = restored.restore_session().unwrap();
    assert_eq!(restored.queue(), env.player.queue());
    assert_eq!(
        restored_snapshot.sleep_timer_mode,
        SleepTimerMode::Minutes(15)
    );
    assert!(restored_snapshot
        .sleep_timer_remaining_sec
        .is_some_and(|sec| sec > 800 && sec <= 900));
    assert!((restored_snapshot.volume - snapshot_before.volume).abs() < 1e-6);
    assert_eq!(
        env.settings.get().ambient_mode,
        settings_before.ambient_mode
    );
    assert_eq!(env.settings.get().volume, settings_before.volume);
    assert_eq!(
        env.settings.get().ambient_volume,
        settings_before.ambient_volume
    );
}
