//! Real DB + player recommendation paths; all metadata is synthetic.
use super::*;

#[test]
fn session_reranks_remote_rows_from_exact_local_features_without_registering_candidates() {
    let env = setup_env("radio-session-evidence");
    let tracks = insert_db_tracks(&env, 2);
    let t = &tracks[0];
    let peer = &tracks[1];
    {
        let cx = env.db.lock_conn().unwrap();
        cx.execute("UPDATE Track SET Genres='Jazz' WHERE TrackID=?1", [t.id])
            .unwrap();
        cx.execute("UPDATE Track SET Genres='Jazz' WHERE TrackID=?1", [peer.id])
            .unwrap();
        cx.execute("INSERT INTO PluginTrackMap(PluginUri,LocalTrackID) VALUES ('plugin://fixture/Exact',?1)",[peer.id]).unwrap();
        cx.execute("INSERT INTO PluginDownloadedCopy(PluginUri,TrackID,FilePath) VALUES ('plugin://fixture/Exact',?1,?2)",rusqlite::params![peer.id,peer.path]).unwrap();
    }
    let raw = |uri: &str, artist: &str| {
        queue_item(&Track {
            path: uri.into(),
            title: uri.into(),
            artists: vec![artist.into()],
            duration_ms: 60_000,
            ..Track::default()
        })
    };
    let mut anchor = queue_item(t);
    anchor.artist = "trusted".into();
    env.player
        .observe_radio_signal(anchor, recommender::Signal::Completed);
    for key in ["a", "b"] {
        env.player.observe_radio_signal(
            raw(&format!("plugin://fixture/{key}"), "trusted"),
            recommender::Signal::Completed,
        );
    }
    let exact = raw("plugin://fixture/Exact", "new artist");
    let wrong_case = raw("plugin://fixture/exact", "new artist");
    let aligned = raw("plugin://fixture/new", "trusted");
    let drift = raw("plugin://fixture/drift", "unrelated");
    let cooled = raw("plugin://fixture/a", "trusted");
    let prefs = crate::player::preferences::TrackPreferences::default();
    let mut batch = RadioBatch::new(vec![], 16);
    let candidates = env
        .player
        .rerank_radio_pool(
            vec![drift, wrong_case, exact.clone(), cooled, aligned.clone()],
            &prefs,
            &[],
            &mut batch,
        )
        .unwrap();
    assert_eq!(
        candidates
            .iter()
            .map(|r| r.path.as_str())
            .collect::<Vec<_>>(),
        [
            aligned.path.as_str(),
            exact.path.as_str(),
            "plugin://fixture/drift"
        ]
    );
    assert_eq!(
        batch.local_aliases.get("plugin://fixture/Exact"),
        Some(&peer.id)
    );
    assert!(!batch.local_aliases.contains_key("plugin://fixture/exact"));
    assert_eq!(env.db.count_tracks().unwrap(), 2);
    assert!(env
        .db
        .get_plugin_track_map("plugin://fixture/new")
        .unwrap()
        .is_none());
}

#[test]
fn isolated_dislike_vetoes_one_recording_not_observed_favorite_artist() {
    use crate::player::preferences::{Candidate, TrackPreferences};
    let env = setup_env("radio-protected-artist");
    let row = |id: &str, artist: &str| {
        queue_item(&Track {
            path: format!("plugin://fixture/{id}"),
            title: id.into(),
            artists: vec![artist.into()],
            duration_ms: 60_000,
            ..Track::default()
        })
    };
    let liked_artist = row("new", "favorite");
    let disliked = row("never", "favorite");
    let neutral = row("unknown", "other");
    env.player
        .observe_radio_signal(row("complete", "favorite"), recommender::Signal::Completed);
    let mut prefs = TrackPreferences::default();
    prefs.vote(Candidate::from(&disliked), false, &[]);
    let pool = dislike::rank_auto_rows(
        &prefs,
        vec![disliked, neutral.clone(), liked_artist.clone()],
    );
    let ranked = env
        .player
        .rerank_radio_pool(pool, &prefs, &[], &mut RadioBatch::new(vec![], 16))
        .unwrap();
    assert_eq!(ranked, [liked_artist, neutral]);
}

#[test]
fn already_queued_separator_does_not_break_artist_run_artificially() {
    let env = setup_env("radio-artist-separator");
    let row = |id: &str, artist: &str| {
        queue_item(&Track {
            path: format!("plugin://fixture/{id}"),
            title: id.into(),
            artists: vec![artist.into()],
            duration_ms: 60_000,
            ..Track::default()
        })
    };
    let queued = row("existing", "b");
    let rows = vec![
        row("1", "a"),
        row("2", "a"),
        queued.clone(),
        row("3", "a"),
        row("4", "c"),
    ];
    let mut batch = RadioBatch::new(vec![RadioTrackKey::from(&queued)], 16);
    let prefs = crate::player::preferences::TrackPreferences::default();
    let ranked = env
        .player
        .rerank_radio_pool(rows, &prefs, &[], &mut batch)
        .unwrap();
    batch.extend(ranked);
    assert_eq!(
        batch
            .items
            .iter()
            .map(|r| r.title.as_str())
            .collect::<Vec<_>>(),
        ["1", "2", "4", "3"]
    );
}
