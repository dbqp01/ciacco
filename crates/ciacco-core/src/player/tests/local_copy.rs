use super::*;

fn map_copy(env: &TestEnv, uri: &str, local_id: i64) {
    let local = env.db.get_track_by_id(local_id).unwrap().unwrap();
    env.db
        .record_plugin_download(
            &crate::db::PluginTrackMapRow {
                plugin_uri: uri.into(),
                local_track_id: Some(local_id),
                title: "Provider title".into(),
                artist: "Provider credit".into(),
                album: String::new(),
                duration_ms: 0,
                artwork_url: None,
                mime_type: "audio/opus".into(),
                bitrate: 128000,
                lossless: false,
                updated_at: 1,
            },
            &local.path,
        )
        .unwrap();
}

fn remote(uri: &str) -> Track {
    Track {
        path: uri.into(),
        title: "Provider title".into(),
        artists: vec!["Provider credit".into()],
        mime_type: "audio/opus".into(),
        bit_rate: 128000,
        ..Track::default()
    }
}

#[test]
fn just_downloaded_exact_uri_plays_offline_with_local_metadata_without_editing_queue() {
    let env = setup_env("late-offline-copy");
    let tracks = insert_db_tracks(&env, 2);
    let local = &tracks[0];
    env.settings
        .patch(SettingsPatch {
            internet_enabled: Some(false),
            infinite_queue: Some(false),
            ..Default::default()
        })
        .unwrap();
    let uri = "plugin://fixture/Case";
    let input = remote(uri);
    let request = env
        .player
        .begin_plugin_queue(vec![input.clone(), tracks[1].clone()], 0)
        .unwrap();
    // The download completed AFTER selection; no manager is installed in this fixture.
    map_copy(&env, uri, local.id);
    let snapshot = request.finish().unwrap();
    assert_eq!(snapshot.track_id, Some(local.id));
    assert_eq!(snapshot.title, local.title);
    assert_eq!(snapshot.lossless, local.lossless);
    assert_eq!(snapshot.stream_source, None);
    assert_eq!(snapshot.stream_bitrate, None);
    let queue = env.player.queue();
    assert_eq!(queue[0].path, uri);
    assert_eq!(queue[0].title, input.title);
    assert_eq!(queue[1].path, tracks[1].path);
    assert!(env
        .player
        .begin_plugin_play(remote("plugin://fixture/case"))
        .unwrap()
        .finish()
        .is_err());
    assert_eq!(env.player.queue(), queue);
    std::fs::remove_file(&local.path).unwrap();
    assert!(env
        .player
        .begin_plugin_play(input)
        .unwrap()
        .finish()
        .is_err());
    assert_eq!(env.player.queue(), queue);
}

#[test]
fn promoted_download_prefers_expected_occurrence_over_an_earlier_identical_local_file() {
    let env = setup_env("mapped-promotion");
    let tracks = insert_db_tracks(&env, 2);
    let local = &tracks[0];
    let uri = "plugin://fixture/Case";
    map_copy(&env, uri, local.id);
    let entries = vec![
        queue_item(local),
        queue_item(&remote(uri)),
        queue_item(&tracks[1]),
    ];
    {
        let mut state = env.player.lock_state();
        state.queue = entries.clone();
        state.queue_index = Some(0);
    }
    assert!(env.player.adopt_promotion(local, 37));
    let snapshot = env.player.snapshot();
    assert_eq!(snapshot.queue_index, 1);
    assert_eq!(snapshot.position_ms, 37);
    assert_eq!(snapshot.track_id, Some(local.id));
    assert_eq!(snapshot.title, local.title);
    assert_eq!(snapshot.lossless, local.lossless);
    // This is an adoption, not a seek/reopen or a mutation of a manual occurrence.
    assert_eq!(env.player.queue(), entries);
}

#[test]
fn batch_rejects_mapped_ids_across_sources_even_when_the_provider_changed_the_title() {
    let env = setup_env("mapped-radio-alias");
    let tracks = insert_db_tracks(&env, 2);
    map_copy(&env, "plugin://p/Same", tracks[0].id);
    map_copy(&env, "plugin://q/Alternate", tracks[0].id);
    let local = queue_item(&tracks[0]);
    let mut batch = RadioBatch::new(vec![RadioTrackKey::from(&local)], 8);
    batch.seed_local_ids(&env.db).unwrap();
    for uri in ["plugin://p/Same", "plugin://q/Alternate"] {
        batch.local_aliases.insert(uri.into(), tracks[0].id);
    }
    let mut a = queue_item(&remote("plugin://p/Same"));
    let mut b = queue_item(&remote("plugin://q/Alternate"));
    a.title = "different A".into();
    b.title = "different B".into();
    let other = queue_item(&remote("plugin://p/same")); // exact-case negative
    batch.extend([a.clone(), b.clone(), other.clone()]);
    assert_eq!(batch.items, [other]);
    let mut empty = RadioBatch::new(Vec::new(), 8);
    empty.local_aliases = batch.local_aliases;
    empty.extend([a.clone(), b]);
    assert_eq!(empty.items, [a]);
}

#[test]
fn index_row_reuse_and_an_imported_namesake_never_substitute_the_remote_recording() {
    let env = setup_env("mapped-recycled-index-row");
    let local = insert_db_tracks(&env, 1).pop().unwrap();
    let uri = "plugin://fixture/Specific";
    map_copy(&env, uri, local.id);
    assert_eq!(
        env.db.verified_plugin_track(uri).unwrap().unwrap().path,
        local.path
    );
    env.settings
        .patch(SettingsPatch {
            internet_enabled: Some(false),
            ..Default::default()
        })
        .unwrap();
    // Delete the only row and scan a different file with identical media/title.
    // SQLite reuses the INTEGER PRIMARY KEY; the old file proof must not follow.
    let replacement = env.root.join("music").join("renamed-recording.wav");
    std::fs::rename(&local.path, &replacement).unwrap();
    env.db
        .lock_conn()
        .unwrap()
        .execute("DELETE FROM Track WHERE TrackID=?1", [local.id])
        .unwrap();
    crate::db::Indexer::new()
        .index_file_sync(&env.db, &replacement)
        .unwrap();
    let replacement = env
        .db
        .get_track_by_path(&replacement.to_string_lossy())
        .unwrap()
        .unwrap();
    assert_eq!(
        replacement.id, local.id,
        "fixture must actually reuse the deleted rowid"
    );
    let mut weak_map = env.db.get_plugin_track_map(uri).unwrap().unwrap();
    assert_eq!(weak_map.local_track_id, None);
    weak_map.local_track_id = Some(replacement.id);
    // The importer may record exactly this weak title/duration mapping.
    env.db.upsert_plugin_track_map(&weak_map).unwrap();
    assert!(env.db.verified_plugin_track(uri).unwrap().is_none());
    assert!(env.db.radio_features(&[uri]).unwrap().is_empty());
    assert!(env
        .player
        .begin_plugin_play(remote(uri))
        .unwrap()
        .finish()
        .is_err());
    assert!(env
        .db
        .record_plugin_download(&weak_map, &local.path)
        .is_err());
    assert!(env.db.verified_plugin_track(uri).unwrap().is_none());
    map_copy(&env, uri, replacement.id);
    assert_eq!(
        env.db.verified_plugin_track(uri).unwrap().unwrap().path,
        replacement.path
    );
}

#[test]
fn feedback_on_a_certified_provider_copy_skips_only_its_aliases_and_undo_restores_them() {
    let env = setup_env("certified-vote-alias");
    let tracks = insert_db_tracks(&env, 2);
    let file = &tracks[0];
    let primary = "plugin://p/Case";
    let peer = "plugin://q/OtherTitle";
    map_copy(&env, primary, file.id);
    map_copy(&env, peer, file.id);
    let mut weak = env.db.get_plugin_track_map(peer).unwrap().unwrap();
    weak.plugin_uri = "plugin://q/Importer".into();
    env.db.upsert_plugin_track_map(&weak).unwrap();
    env.settings
        .patch(SettingsPatch {
            infinite_queue: Some(false),
            internet_enabled: Some(false),
            ..Default::default()
        })
        .unwrap();
    env.player
        .play_queue(vec![file.clone(), remote(peer), tracks[1].clone()], 0)
        .unwrap();
    let queue = env.player.queue();
    env.player
        .set_plugin_track_reaction("q", "Importer", PluginTrackReaction::Dislike)
        .unwrap();
    assert_eq!(
        env.player.snapshot().queue_index,
        0,
        "weak imported mapping must never skip current"
    );
    env.player
        .set_plugin_track_reaction("p", "Case", PluginTrackReaction::Dislike)
        .unwrap();
    assert_eq!(
        env.player.snapshot().queue_index,
        2,
        "provider vote must bypass the exact aliases only"
    );
    assert_eq!(
        env.player.queue(),
        queue,
        "manual entries must never be removed"
    );
    let p = env.db.track_preferences().unwrap();
    assert!(
        p.rejected.contains(primary)
            && p.rejected.contains(peer)
            && p.rejected.contains(&file.path)
    );
    assert!(!p.rejected.contains("plugin://p/case"));
    env.player
        .set_plugin_track_reaction("p", "Case", PluginTrackReaction::None)
        .unwrap();
    let p = env.db.track_preferences().unwrap();
    assert!(
        !p.rejected.contains(primary)
            && !p.rejected.contains(peer)
            && !p.rejected.contains(&file.path)
    );
    assert!(p.rejected.contains(&weak.plugin_uri));
    env.player
        .set_recommendation_exclusion("track", "", &file.path, "", true)
        .unwrap();
    let p = env.db.track_preferences().unwrap();
    assert!(p.rejected.contains(primary) && p.rejected.contains(peer));
}

#[test]
fn exact_download_lookup_never_uses_a_folded_collision_or_ambiguous_path() {
    let env = setup_env("download-case-sensitive");
    let local = insert_db_tracks(&env, 1).pop().unwrap();
    let sibling = format!("{}.other-case", local.path);
    let lower = sibling.to_lowercase();
    let upper = sibling.to_uppercase();
    env.db
        .lock_conn()
        .unwrap()
        .execute(
            "INSERT INTO Track(Path,SafePath) VALUES(?1,?2), (?3,?2)",
            rusqlite::params![lower, crate::db::schema::safe_path(&lower), upper],
        )
        .unwrap();
    let lower_id = env.db.download_index_id(&lower).unwrap().unwrap();
    let upper_id = env.db.download_index_id(&upper).unwrap().unwrap();
    assert_ne!(lower_id, upper_id);
    assert!(env
        .db
        .download_index_id(&format!("{sibling}Missing"))
        .unwrap()
        .is_none());
    map_copy(&env, "plugin://fixture/Good", local.id);
    let mut row = env
        .db
        .get_plugin_track_map("plugin://fixture/Good")
        .unwrap()
        .unwrap();
    row.local_track_id = Some(lower_id);
    assert!(env.db.record_plugin_download(&row, &upper).is_err());
    assert_eq!(
        env.db
            .verified_plugin_track(&row.plugin_uri)
            .unwrap()
            .unwrap()
            .id,
        local.id
    );
    env.db
        .lock_conn()
        .unwrap()
        .execute(
            "INSERT INTO Track(Path,SafePath) VALUES(?1,?2)",
            rusqlite::params![lower, crate::db::schema::safe_path(&lower)],
        )
        .unwrap();
    assert!(env.db.download_index_id(&lower).unwrap().is_none());
    assert!(env.db.record_plugin_download(&row, &lower).is_err());
}

#[test]
fn changed_physical_file_is_not_substituted_even_before_the_next_scan() {
    let env = setup_env("download-changed-on-disk");
    let local = insert_db_tracks(&env, 1).pop().unwrap();
    let uri = "plugin://fixture/Verified";
    map_copy(&env, uri, local.id);
    assert!(env.db.verified_plugin_track(uri).unwrap().is_some());
    env.player
        .set_plugin_track_reaction("fixture", "Verified", PluginTrackReaction::Dislike)
        .unwrap();
    assert!(env
        .db
        .track_preferences()
        .unwrap()
        .rejected
        .contains(&local.path));
    std::fs::write(&local.path, b"different recording").unwrap();
    let prefs = env.db.track_preferences().unwrap();
    assert!(prefs.rejected.contains(uri), "exact provider vote stays");
    assert!(
        !prefs.rejected.contains(&local.path),
        "new file is not the rejected remote recording"
    );
    assert!(env.db.verified_vote_aliases(uri).unwrap().is_empty());
    assert!(env.db.verified_plugin_track(uri).unwrap().is_none());
    env.settings
        .patch(SettingsPatch {
            internet_enabled: Some(false),
            ..Default::default()
        })
        .unwrap();
    assert!(env
        .player
        .begin_plugin_play(remote(uri))
        .unwrap()
        .finish()
        .is_err());
}
