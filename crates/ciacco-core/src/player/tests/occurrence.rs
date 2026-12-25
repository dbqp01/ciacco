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

#[test]
fn queue_entry_guards_reject_stale_duplicate_selections_without_mutation() {
    let env = setup_env("queue-entry-guards");
    env.settings
        .patch(SettingsPatch {
            infinite_queue: Some(false),
            ..Default::default()
        })
        .unwrap();
    let tracks = insert_db_tracks(&env, 2);
    let duplicate = tracks[0].clone();
    env.player
        .play_queue(vec![duplicate.clone(), tracks[1].clone(), duplicate], 0)
        .unwrap();
    let before = env.player.queue();
    assert_eq!(before.len(), 3);
    assert_ne!(before[0].entry_id, before[2].entry_id);
    let saved_before = fs::read(env.paths.session_path()).unwrap();

    assert!(matches!(
        env.player.play_queue_entry(2, ""),
        Err(CoreError::InvalidArgument(_))
    ));
    assert!(matches!(
        env.player.play_queue_entry(0, &before[2].entry_id),
        Err(CoreError::Conflict(_))
    ));
    assert_eq!(env.player.queue(), before);
    assert_eq!(env.player.snapshot().queue_index, 0);
    assert_eq!(fs::read(env.paths.session_path()).unwrap(), saved_before);

    let picked = env.player.play_queue_entry(2, &before[2].entry_id).unwrap();
    assert_eq!(picked.queue_index, 2);
    assert_eq!(picked.track_id, Some(tracks[0].id));
    assert_eq!(env.player.queue(), before);
    let saved_after_pick = fs::read(env.paths.session_path()).unwrap();

    assert!(matches!(
        env.player.remove_queue_entry(0, &before[2].entry_id),
        Err(CoreError::Conflict(_))
    ));
    assert_eq!(env.player.queue(), before);
    assert_eq!(env.player.snapshot().queue_index, 2);
    assert_eq!(
        fs::read(env.paths.session_path()).unwrap(),
        saved_after_pick
    );

    let removed = env
        .player
        .remove_queue_entry(0, &before[0].entry_id)
        .unwrap();
    assert_eq!(removed.queue_len, 2);
    assert_eq!(removed.queue_index, 1);
    assert_eq!(removed.track_id, Some(tracks[0].id));
    let after = env.player.queue();
    assert_eq!(after.len(), 2);
    assert_eq!(after[0].entry_id, before[1].entry_id);
    assert_eq!(after[1].entry_id, before[2].entry_id);

    assert!(matches!(
        env.player.move_queue_entry(1, &before[1].entry_id, 0),
        Err(CoreError::Conflict(_))
    ));
    assert_eq!(env.player.queue(), after);
    assert!(matches!(
        env.player.move_queue_entry(0, &after[0].entry_id, 2),
        Err(CoreError::Conflict(_))
    ));
}

#[test]
fn queue_entry_move_confirms_persistence_and_restores_duplicate_occurrences() {
    let env = setup_env("queue-entry-persist");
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
    let duplicate = tracks[0].clone();
    env.player
        .play_queue(vec![duplicate.clone(), tracks[1].clone(), duplicate], 0)
        .unwrap();
    let before = env.player.queue();
    let expected_ids: HashSet<_> = before.iter().map(|item| item.entry_id.clone()).collect();
    let volume_before = env.player.snapshot().volume;
    let settings_before = env.settings.get();
    assert!((volume_before - 0.22).abs() < 1e-6);

    let moved = env
        .player
        .move_queue_entry(2, &before[2].entry_id, 0)
        .unwrap();
    assert_eq!(moved.queue_index, 1);
    assert_eq!(moved.track_id, Some(tracks[0].id));
    let reordered = env.player.queue();
    assert_eq!(
        reordered
            .iter()
            .map(|item| item.entry_id.as_str())
            .collect::<Vec<_>>(),
        vec![
            before[2].entry_id.as_str(),
            before[0].entry_id.as_str(),
            before[1].entry_id.as_str(),
        ]
    );
    assert_eq!(
        reordered
            .iter()
            .map(|item| item.entry_id.clone())
            .collect::<HashSet<_>>(),
        expected_ids
    );
    assert!((env.player.snapshot().volume - volume_before).abs() < 1e-6);
    assert_eq!(
        env.settings.get().ambient_mode,
        settings_before.ambient_mode
    );
    assert_eq!(
        env.settings.get().ambient_volume,
        settings_before.ambient_volume
    );

    env.player
        .dispatch(PlayerCommand::SetShuffle { enabled: true })
        .unwrap();
    let shuffled = env.player.queue();
    let current_entry = shuffled[env.player.snapshot().queue_index].entry_id.clone();
    let from = shuffled.len() - 1;
    let to = 1;
    let shuffled_move = env
        .player
        .move_queue_entry(from, &shuffled[from].entry_id, to)
        .unwrap();
    let after_shuffle_move = env.player.queue();
    assert_eq!(
        after_shuffle_move
            .iter()
            .map(|item| item.entry_id.clone())
            .collect::<HashSet<_>>(),
        expected_ids
    );
    assert_eq!(
        after_shuffle_move[shuffled_move.queue_index].entry_id,
        current_entry
    );

    let stored: PersistedSession =
        serde_json::from_slice(&fs::read(env.paths.session_path()).unwrap()).unwrap();
    assert_eq!(stored.queue, after_shuffle_move);
    assert_eq!(stored.queue_index, shuffled_move.queue_index);
    assert_eq!(stored.original_queue.len(), after_shuffle_move.len());
    assert_eq!(
        stored
            .original_queue
            .iter()
            .map(|item| item.entry_id.clone())
            .collect::<HashSet<_>>(),
        expected_ids
    );

    let restored = restore_player(&env);
    let restored_snapshot = restored.restore_session().unwrap();
    assert_eq!(restored.queue(), after_shuffle_move);
    assert_eq!(restored_snapshot.queue_index, shuffled_move.queue_index);
    assert_eq!(restored_snapshot.track_id, Some(tracks[0].id));
    assert!((restored_snapshot.volume - volume_before).abs() < 1e-6);
    assert!(restored_snapshot.shuffle);
    assert_eq!(
        restored.queue()[restored_snapshot.queue_index].entry_id,
        current_entry
    );
}

#[test]
fn queue_entry_clear_checks_current_duplicate_and_respects_end_of_track_timer() {
    let env = setup_env("queue-entry-clear");
    env.settings
        .patch(SettingsPatch {
            infinite_queue: Some(false),
            ..Default::default()
        })
        .unwrap();
    let tracks = insert_db_tracks(&env, 2);
    let duplicate = tracks[0].clone();
    env.player
        .play_queue(vec![duplicate.clone(), tracks[1].clone(), duplicate], 2)
        .unwrap();
    env.player
        .dispatch(PlayerCommand::SetSleepTimer {
            mode: SleepTimerMode::EndOfTrack,
        })
        .unwrap();
    let before = env.player.queue();
    let saved_before = fs::read(env.paths.session_path()).unwrap();

    assert!(matches!(
        env.player.clear_queue_except_entry(&before[0].entry_id),
        Err(CoreError::Conflict(_))
    ));
    assert_eq!(env.player.queue(), before);
    assert_eq!(
        env.player.snapshot().sleep_timer_mode,
        SleepTimerMode::EndOfTrack
    );
    assert_eq!(fs::read(env.paths.session_path()).unwrap(), saved_before);

    let (snapshot, kept) = env
        .player
        .clear_queue_except_entry(&before[2].entry_id)
        .unwrap();
    assert_eq!(kept, vec![before[2].clone()]);
    assert_eq!(snapshot.queue_len, 1);
    assert_eq!(snapshot.queue_index, 0);
    assert_eq!(snapshot.track_id, Some(tracks[0].id));
    assert_eq!(snapshot.sleep_timer_mode, SleepTimerMode::EndOfTrack);
    assert!(snapshot.playing && !snapshot.paused);

    let ended = env.player.handle_eof().unwrap();
    assert!(!ended.playing && !ended.paused);
    assert_eq!(ended.sleep_timer_mode, SleepTimerMode::Off);
    assert_eq!(ended.track_id, Some(tracks[0].id));
    assert_eq!(env.player.queue(), kept);
}

#[test]
fn queue_entry_operations_reject_empty_queue_and_invalid_targets() {
    let env = setup_env("queue-entry-empty");
    assert_eq!(env.player.queue().len(), 0);
    assert!(matches!(
        env.player.play_queue_entry(0, "missing"),
        Err(CoreError::Conflict(_))
    ));
    assert!(matches!(
        env.player.remove_queue_entry(0, "missing"),
        Err(CoreError::Conflict(_))
    ));
    assert!(matches!(
        env.player.move_queue_entry(0, "missing", 0),
        Err(CoreError::Conflict(_))
    ));
    assert!(matches!(
        env.player.clear_queue_except_entry("missing"),
        Err(CoreError::Conflict(_))
    ));
    assert!(matches!(
        env.player.remove_queue_entry(0, " "),
        Err(CoreError::InvalidArgument(_))
    ));
    let snapshot = env.player.snapshot();
    assert_eq!(snapshot.queue_len, 0);
    assert_eq!(snapshot.track_id, None);
    assert!(!snapshot.playing && !snapshot.paused);
    assert!(!env.paths.session_path().exists());
}

#[test]
fn entry_play_followed_by_rapid_next_keeps_occurrences_and_advances_once() {
    let env = setup_env("queue-entry-rapid-next");
    env.settings
        .patch(SettingsPatch {
            infinite_queue: Some(false),
            ..Default::default()
        })
        .unwrap();
    let tracks = insert_db_tracks(&env, 3);
    env.player
        .play_queue(
            vec![
                tracks[0].clone(),
                tracks[1].clone(),
                tracks[0].clone(),
                tracks[2].clone(),
            ],
            0,
        )
        .unwrap();
    let before = env.player.queue();
    assert_ne!(before[0].entry_id, before[2].entry_id);

    let picked = env.player.play_queue_entry(2, &before[2].entry_id).unwrap();
    assert_eq!(picked.queue_index, 2);
    assert_eq!(picked.track_id, Some(tracks[0].id));
    let next = env.player.dispatch(PlayerCommand::Next).unwrap();
    assert_eq!(next.queue_index, 3);
    assert_eq!(next.track_id, Some(tracks[2].id));
    assert_eq!(next.queue_len, before.len());
    assert_eq!(env.player.queue(), before);

    let stored: PersistedSession =
        serde_json::from_slice(&fs::read(env.paths.session_path()).unwrap()).unwrap();
    assert_eq!(stored.queue, before);
    assert_eq!(stored.queue_index, 3);
}

#[cfg(windows)]
#[test]
fn queue_entry_edits_propagate_session_lock_errors_without_changing_memory() {
    use std::os::windows::fs::OpenOptionsExt;

    let env = setup_env("queue-entry-locked-session");
    env.settings
        .patch(SettingsPatch {
            infinite_queue: Some(false),
            ..Default::default()
        })
        .unwrap();
    let tracks = insert_db_tracks(&env, 3);
    env.player.play_queue(tracks.clone(), 1).unwrap();
    env.player.dispatch(PlayerCommand::Pause).unwrap();
    let before_queue = env.player.queue();
    let before_snapshot = env.player.snapshot();
    let saved = fs::read(env.paths.session_path()).unwrap();
    let lock = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(env.paths.session_path())
        .unwrap();

    assert!(matches!(
        env.player.move_queue_entry(2, &before_queue[2].entry_id, 0),
        Err(CoreError::Internal(_))
    ));
    assert_eq!(env.player.queue(), before_queue);
    assert_eq!(
        env.player.snapshot().queue_index,
        before_snapshot.queue_index
    );
    assert_eq!(env.player.snapshot().track_id, before_snapshot.track_id);
    assert_eq!(fs::read(env.paths.session_path()).unwrap(), saved);

    assert!(matches!(
        env.player.remove_queue_entry(0, &before_queue[0].entry_id),
        Err(CoreError::Internal(_))
    ));
    assert_eq!(env.player.queue(), before_queue);
    assert_eq!(env.player.snapshot().track_id, before_snapshot.track_id);
    assert_eq!(fs::read(env.paths.session_path()).unwrap(), saved);

    drop(lock);
    let moved = env
        .player
        .move_queue_entry(2, &before_queue[2].entry_id, 0)
        .unwrap();
    assert_eq!(moved.queue_len, 3);
    let stored: PersistedSession =
        serde_json::from_slice(&fs::read(env.paths.session_path()).unwrap()).unwrap();
    assert_eq!(stored.queue, env.player.queue());
    assert_eq!(stored.queue_index, moved.queue_index);
}
