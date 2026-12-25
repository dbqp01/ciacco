use super::{spawn_test_server, write_test_plugin, TestEnv};
use crate::{
    contracts::SettingsPatch,
    plugins::{federated_search::SearchStatus, PluginManifest},
};
use serde_json::json;
use std::{
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

fn install(env: &TestEnv, base: &str, id: &str) {
    let manifest: PluginManifest = serde_json::from_value(json!({
        "id":id,"name":id,"apiVersion":1,"version":"1.0.0","runtime":"http",
        "endpoint":base, "allowLocalhost":true,"capabilities":["search"],
        "defaultEnabled":true
    }))
    .unwrap();
    let source = env.root.join(format!("{id}-source"));
    write_test_plugin(&source, &manifest, "");
    env.plugins.install_from_dir(&source).unwrap();
    env.plugins.set_config(id, json!({}), Some(true)).unwrap();
}

#[test]
fn federated_loopback_parallel_exact_identity_offline_and_cancellation() {
    let calls = Arc::new(AtomicUsize::new(0));
    let active = Arc::new(AtomicUsize::new(0));
    let peak = Arc::new(AtomicUsize::new(0));
    let observed = calls.clone();
    let running = active.clone();
    let max = peak.clone();
    let server = spawn_test_server(move |path, _, _| {
        if !path.starts_with("/v1/search?") {
            return (404, vec![], vec![]);
        }
        observed.fetch_add(1, Ordering::AcqRel);
        let count = running.fetch_add(1, Ordering::AcqRel) + 1;
        max.fetch_max(count, Ordering::AcqRel);
        thread::sleep(Duration::from_millis(160));
        running.fetch_sub(1, Ordering::AcqRel);
        (
            200,
            vec![],
            serde_json::to_vec(&json!({
                "items":[{"kind":"track","remoteId":"same","title":"Synthetic"},
                         {"kind":"track","remoteId":"same","title":"Duplicate"},
                         {"kind":"track","remoteId":"SAME","title":"Exact case"}],
                "nextPage":1
            }))
            .unwrap(),
        )
    });
    let env = TestEnv::new("federated_fanout");
    install(&env, &server.base_url, "fixture-a");
    install(&env, &server.base_url, "fixture-b");
    let start = Instant::now();
    let request = env
        .plugins
        .begin_federated_search("fixture", "all", "track", 0, None)
        .unwrap();
    let snapshot = loop {
        let snapshot = request.snapshot();
        if snapshot.done {
            break snapshot;
        }
        assert!(start.elapsed() < Duration::from_secs(8));
        thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(snapshot.providers.len(), 2);
    assert!(snapshot
        .providers
        .iter()
        .all(|p| p.status == SearchStatus::Ready && p.items.len() == 2 && p.next_page == Some(1)));
    assert_eq!(calls.load(Ordering::Acquire), 2);
    assert!(
        peak.load(Ordering::Acquire) >= 2,
        "providers actually overlapped"
    );
    let request = env
        .plugins
        .begin_federated_search("fixture", "plugin:fixture-b", "track", 0, None)
        .unwrap();
    assert_eq!(request.snapshot().providers.len(), 1);
    request.cancel();
    assert_eq!(
        request.snapshot().providers[0].status,
        SearchStatus::Cancelled
    );
    // Let already-submitted cancelled work settle before counting offline calls.
    thread::sleep(Duration::from_millis(250));
    env.settings
        .patch(SettingsPatch {
            internet_enabled: Some(false),
            ..Default::default()
        })
        .unwrap();
    let before = calls.load(Ordering::Acquire);
    let empty = env
        .plugins
        .begin_federated_search("fixture", "all", "track", 0, None)
        .unwrap();
    assert!(empty.snapshot().done && empty.snapshot().providers.is_empty());
    thread::sleep(Duration::from_millis(200));
    assert_eq!(calls.load(Ordering::Acquire), before);
}
