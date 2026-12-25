use std::f32::consts::PI;
use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::json;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

use crate::audio::decoder::SymphoniaDecoder;
use crate::audio::HttpStreamOptions;
use crate::contracts::{AppPaths, CoreError, NullEventSink, SettingsPatch};
use crate::db::Database;
use crate::settings::SettingsStore;

use super::manifest::{is_url_allowed, PluginConfigField, PluginManifest, PluginRuntimeKind};
use super::registry::{sha256_hex, RegistryEntry};
use super::runtime_js::JsPluginProvider;
use super::{
    plugin_runtime, PluginCapability, PluginManager, PluginProvider, PluginSearchItem,
    PluginSearchResult, PluginServiceArtifact, PluginServiceSpec, PluginServiceState,
};

#[path = "tests_federated_search.rs"]
mod federated_search;

#[path = "tests_album.rs"]
mod album_transport;

#[path = "tests_warmup.rs"]
mod stream_warmup;

static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

#[test]
fn auth_status_sanitizes_public_device_flow_material() {
    let status = super::sanitize_auth_status(super::PluginAuthStatus {
        authenticated: false,
        library_import_available: Some(false),
        method: Some("OAuth!2 ".into()),
        state: "pending".into(),
        verification_url: Some("javascript:alert(1)".into()),
        user_code: Some("ABCD-EFGH".into()),
        expires_in: Some(600),
        error: Some("x".repeat(600)),
    });
    assert!(!status.authenticated);
    assert_eq!(status.library_import_available, Some(false));
    assert_eq!(status.state, "pending");
    assert_eq!(status.method.as_deref(), Some("oauth2"));
    assert!(status.verification_url.is_none());
    assert_eq!(status.user_code.as_deref(), Some("ABCD-EFGH"));
    assert_eq!(status.error.as_deref().map(str::len), Some(500));

    let connected = super::sanitize_auth_status(super::PluginAuthStatus {
        authenticated: true,
        library_import_available: Some(true),
        method: Some("cookies".into()),
        state: "failed".into(),
        verification_url: Some("https://www.google.com/device".into()),
        user_code: Some("bad\ncode".into()),
        expires_in: Some(600),
        error: Some("stale".into()),
    });
    assert_eq!(connected.state, "connected");
    assert_eq!(connected.library_import_available, Some(true));
    assert_eq!(connected.method.as_deref(), Some("cookies"));
    assert!(connected.user_code.is_none());
    assert_eq!(
        connected.verification_url.as_deref(),
        Some("https://www.google.com/device")
    );
}

#[test]
fn account_requirements_are_validated_as_reviewed_presentation_text() {
    let valid: PluginManifest = serde_json::from_value(json!({
        "id": "requirements-test",
        "name": "Requirements Test",
        "version": "1.0.0",
        "apiVersion": 1,
        "runtime": "http",
        "accountRequirements": {
            "catalog": "Sin cuenta",
            "audio": "Cuenta Free para MP3 128",
            "lossless": "Plan de pago",
            "import": "Cuenta Free o superior"
        }
    }))
    .unwrap();
    valid.validate().unwrap();
    assert_eq!(
        valid
            .account_requirements
            .as_ref()
            .and_then(|requirements| requirements.audio.as_deref()),
        Some("Cuenta Free para MP3 128")
    );

    let invalid: PluginManifest = serde_json::from_value(json!({
        "id": "requirements-test",
        "name": "Requirements Test",
        "version": "1.0.0",
        "apiVersion": 1,
        "runtime": "http",
        "accountRequirements": { "audio": "bad\ntext" }
    }))
    .unwrap();
    assert!(invalid.validate().is_err());
}

#[test]
fn loopback_plugin_timeout_covers_remote_proxy_resolution() {
    assert_eq!(super::plugin_http_timeout(true), Duration::from_secs(30));
    assert_eq!(super::plugin_http_timeout(false), Duration::from_secs(15));
}

#[test]
fn bundled_external_http_descriptor_rebinds_without_persisting_sidecar_token() {
    let env = TestEnv::new("bundled-external-http");
    let request_count = Arc::new(AtomicU64::new(0));
    let server = |token: &'static str| {
        let count = Arc::clone(&request_count);
        spawn_test_server(move |target, headers, _| {
            count.fetch_add(1, Ordering::Relaxed);
            if target == "/v1/health"
                && headers.get("authorization").map(String::as_str) == Some(token)
            {
                (200, vec![], br#"{"status":"ok"}"#.to_vec())
            } else {
                (401, vec![], b"unauthorized".to_vec())
            }
        })
    };
    let old = server("Bearer synthetic-first");
    let new = server("Bearer synthetic-second");
    let id = "bundled-local-fixture";
    let source = env.root.join("bundled-descriptor");
    let installed = env.paths.plugins_dir().join(id);
    let install = |origin: &str| {
        let manifest: PluginManifest = serde_json::from_value(json!({
            "id": id, "name": "Bundled fixture", "version": "1.0.0",
            "apiVersion": 1, "runtime": "http", "endpoint": origin,
            "defaultEnabled": false, "allowLocalhost": true, "allowedDomains": [],
            "capabilities": ["health", "auth", "search"]
        }))
        .unwrap();
        write_test_plugin(&source, &manifest, "");
        let info = env.plugins.install_from_path(&source).unwrap();
        assert!(info.service.is_none());
        assert!(!info.enabled);
    };
    let activate = |origin: &str, token: &str| {
        fs::write(
            installed.join("sidecar.json"),
            serde_json::to_vec(&json!({"pluginId": id, "origin": origin, "token": token})).unwrap(),
        )
        .unwrap();
        env.plugins
            .set_config(
                id,
                json!({"baseUrl": origin, "token": null, "bearerToken": null}),
                Some(true),
            )
            .unwrap();
        assert_eq!(
            env.plugins.get_health(id).unwrap().status,
            super::PluginHealthStatus::Ok
        );
        let raw = env.db.get_plugin_state(id).unwrap().unwrap().config_json;
        assert!(!raw.contains("synthetic-"));
    };

    install(&old.base_url);
    env.plugins
        .set_config(
            id,
            json!({"token": "legacy-fixture", "preferred": "keep"}),
            None,
        )
        .unwrap();
    activate(&old.base_url, "synthetic-first");
    assert_eq!(request_count.load(Ordering::Relaxed), 1);
    // A fresh packaged process may bind a different ephemeral port. Replacing
    // the descriptor revokes the old access scope until explicit activation.
    install(&new.base_url);
    assert!(env.plugins.get_health(id).is_err());
    assert_eq!(request_count.load(Ordering::Relaxed), 1);
    assert!(!installed.join("sidecar.json").exists());
    activate(&new.base_url, "synthetic-second");
    assert_eq!(request_count.load(Ordering::Relaxed), 2);
    let raw = env.db.get_plugin_state(id).unwrap().unwrap().config_json;
    assert!(raw.contains("keep"));
    assert!(!raw.contains("legacy-fixture"));

    env.settings
        .patch(SettingsPatch {
            internet_enabled: Some(false),
            ..Default::default()
        })
        .unwrap();
    assert!(env.plugins.get_health(id).is_err());
    assert_eq!(request_count.load(Ordering::Relaxed), 2);
    assert!(!env.plugins.disconnect_plugin(id).unwrap().enabled);
}

#[test]
fn catalog_artwork_accepts_only_the_configured_effective_origin() {
    let manifest: PluginManifest = serde_json::from_value(json!({
        "id": "effective-origin",
        "name": "Effective origin",
        "version": "1.0.0",
        "apiVersion": 1,
        "runtime": "http",
        "endpoint": "http://127.0.0.1:47910",
        "capabilities": ["home"],
        "allowLocalhost": true
    }))
    .unwrap();
    let configured = "http://127.0.0.1:47936";
    let valid = format!("{configured}/v1/artwork/abc");
    let mut artwork = Some(valid.clone());
    super::catalog_artwork_for(&manifest, Some(configured), &mut artwork);
    assert_eq!(artwork.as_deref(), Some(valid.as_str()));

    let versioned = format!("{configured}/v1/artwork/abc?v=2");
    let mut artwork = Some(versioned.clone());
    super::catalog_artwork_for(&manifest, Some(configured), &mut artwork);
    assert_eq!(artwork.as_deref(), Some(versioned.as_str()));

    let mut unrelated = Some("http://127.0.0.1:9/v1/artwork/abc".to_string());
    super::catalog_artwork_for(&manifest, Some(configured), &mut unrelated);
    assert!(unrelated.is_none());

    let mut default_origin = Some("http://127.0.0.1:47910/v1/artwork/abc".to_string());
    super::catalog_artwork_for(&manifest, Some(configured), &mut default_origin);
    assert!(default_origin.is_none());

    let mut denied: PluginManifest = manifest.clone();
    denied.allow_localhost = false;
    let mut local = Some(valid.clone());
    super::catalog_artwork_for(&denied, Some(configured), &mut local);
    assert!(local.is_none());
}

struct TestEnv {
    root: PathBuf,
    paths: AppPaths,
    db: Arc<Database>,
    settings: Arc<SettingsStore>,
    plugins: Arc<PluginManager>,
}

impl TestEnv {
    fn new(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "ciacco_plugin_test_{label}_{}_{seq}_{nanos}",
            std::process::id()
        ));
        let paths = AppPaths::from_root(root.join("app_data"), root.join("playlists"));
        paths.ensure_dirs().expect("ensure dirs");
        let sink = Arc::new(NullEventSink);
        let db = Arc::new(Database::open_with_paths(&paths).expect("open db"));
        let settings = Arc::new(SettingsStore::load_or_default(&paths, sink));
        let plugins = Arc::new(PluginManager::new(
            paths.plugins_dir(),
            paths.plugin_registry_cache_dir(),
            Arc::clone(&db),
            Arc::clone(&settings),
        ));
        Self {
            root,
            paths,
            db,
            settings,
            plugins,
        }
    }
}

impl Drop for TestEnv {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn write_test_plugin(dir: &Path, manifest: &PluginManifest, script: &str) {
    fs::create_dir_all(dir).expect("create plugin dir");
    fs::write(
        dir.join("manifest.json"),
        serde_json::to_vec_pretty(manifest).expect("serialize manifest"),
    )
    .expect("write manifest");
    if !manifest.entry.is_empty() {
        fs::write(dir.join(&manifest.entry), script).expect("write js entry");
    }
}

#[test]
fn internet_permission_preserves_installed_source_but_rejects_its_provider_operations() {
    let env = TestEnv::new("internet-policy");
    let mut manifest = sample_js_manifest("internet-policy", vec![], false);
    manifest.capabilities = vec![PluginCapability::Search];
    let path = env.root.join("package");
    write_test_plugin(
        &path,
        &manifest,
        "globalThis.plugin = { search() { return {items: []}; } };",
    );
    env.plugins.install_from_dir(&path).unwrap();
    env.plugins.set_enabled(&manifest.id, true).unwrap();
    assert!(env.plugins.search(&manifest.id, "song", "track", 0).is_ok());
    env.settings
        .patch(SettingsPatch {
            internet_enabled: Some(false),
            ..Default::default()
        })
        .unwrap();
    assert!(env.plugins.get_plugin(&manifest.id).unwrap().enabled);
    let issue = env
        .plugins
        .search(&manifest.id, "song", "track", 0)
        .unwrap_err()
        .to_string();
    assert!(issue.contains("Internet desactivado"), "{issue}");
    env.settings
        .patch(SettingsPatch {
            internet_enabled: Some(true),
            ..Default::default()
        })
        .unwrap();
    assert!(env.plugins.search(&manifest.id, "song", "track", 0).is_ok());
}

fn sample_js_manifest(
    id: &str,
    allowed_domains: Vec<String>,
    allow_localhost: bool,
) -> PluginManifest {
    PluginManifest {
        id: id.to_string(),
        name: "Test Plugin".to_string(),
        version: "0.1.0".to_string(),
        api_version: 1,
        runtime: PluginRuntimeKind::Js,
        entry: "index.js".to_string(),
        endpoint: None,
        capabilities: Vec::new(),
        lossless: false,
        session_only: false,
        allowed_domains,
        allow_localhost,
        config_schema: vec![
            PluginConfigField {
                key: "baseUrl".into(),
                label: "Base URL".into(),
                field_type: "url".into(),
                required: false,
                secret: false,
            },
            PluginConfigField {
                key: "apiToken".into(),
                label: "API Token".into(),
                field_type: "string".into(),
                required: false,
                secret: true,
            },
        ],
        description: String::new(),
        author: None,
        license: None,
        homepage: None,
        icon: None,
        accent_color: None,
        account_requirements: None,
        service: None,
        default_enabled: true,
    }
}

fn build_wav_bytes(sample_rate: u32, channels: u16, duration_secs: f32) -> Vec<u8> {
    let num_frames = (sample_rate as f32 * duration_secs) as u32;
    let bits_per_sample: u16 = 16;
    let byte_rate = sample_rate * channels as u32 * (bits_per_sample as u32 / 8);
    let block_align = channels * (bits_per_sample / 8);
    let data_size = num_frames * block_align as u32;
    let riff_size = 36 + data_size;

    let mut out = Vec::with_capacity((44 + data_size) as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&bits_per_sample.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_size.to_le_bytes());

    for i in 0..num_frames {
        let s = (2.0 * PI * 440.0 * i as f32 / sample_rate as f32).sin();
        let sample_i16 = (s * 20_000.0) as i16;
        for _ in 0..channels {
            out.extend_from_slice(&sample_i16.to_le_bytes());
        }
    }
    out
}

fn build_plugin_zip(manifest: &PluginManifest, script: &str) -> Vec<u8> {
    let mut buf = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut buf);
        let opts = SimpleFileOptions::default();
        zip.start_file("manifest.json", opts).unwrap();
        zip.write_all(&serde_json::to_vec(manifest).unwrap())
            .unwrap();
        zip.start_file(&manifest.entry, opts).unwrap();
        zip.write_all(script.as_bytes()).unwrap();
        zip.finish().unwrap();
    }
    buf.into_inner()
}

pub(crate) struct MockServer {
    pub(crate) base_url: String,
    handle: tokio::task::JoinHandle<()>,
}

impl Drop for MockServer {
    fn drop(&mut self) {
        self.handle.abort();
    }
}

pub(crate) fn spawn_test_server<F>(handler: F) -> MockServer
where
    F: Fn(
            String,
            std::collections::HashMap<String, String>,
            Vec<u8>,
        ) -> (u16, Vec<(String, String)>, Vec<u8>)
        + Send
        + Sync
        + 'static,
{
    let handler = Arc::new(handler);
    let rt = plugin_runtime().expect("plugin runtime");
    let (tx, rx) = mpsc::sync_channel(1);
    let handle = rt.handle().spawn(async move {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        let _ = tx.send(base_url);

        loop {
            let Ok((stream, _)) = listener.accept().await else {
                break;
            };
            let h = Arc::clone(&handler);
            tokio::spawn(async move {
                let (read_half, mut write_half) = stream.into_split();
                let mut reader = BufReader::new(read_half);

                let mut req_line = String::new();
                if reader.read_line(&mut req_line).await.unwrap_or(0) == 0 {
                    return;
                }
                let target = req_line
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or("/")
                    .to_string();

                let mut headers = std::collections::HashMap::new();
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).await.unwrap_or(0) == 0 {
                        break;
                    }
                    let trimmed = line.trim_end_matches(['\r', '\n']);
                    if trimmed.is_empty() {
                        break;
                    }
                    if let Some((k, v)) = trimmed.split_once(':') {
                        headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
                    }
                }

                let content_len = headers
                    .get("content-length")
                    .and_then(|v| v.parse::<usize>().ok())
                    .unwrap_or(0);
                let mut body = vec![0u8; content_len];
                if content_len > 0 {
                    let _ = reader.read_exact(&mut body).await;
                }

                let (status, resp_headers, resp_body) = h(target, headers, body);
                let mut head = format!(
                    "HTTP/1.1 {status} OK\r\nContent-Length: {}\r\nConnection: close\r\n",
                    resp_body.len()
                );
                for (k, v) in resp_headers {
                    head.push_str(&format!("{k}: {v}\r\n"));
                }
                head.push_str("\r\n");
                let _ = write_half.write_all(head.as_bytes()).await;
                let _ = write_half.write_all(&resp_body).await;
            });
        }
    });

    MockServer {
        base_url: rx.recv().expect("server addr"),
        handle,
    }
}

#[test]
fn optional_health_is_permission_gated_and_does_not_assert_playback() {
    use super::PluginHealthStatus;

    let env = TestEnv::new("provider-health");
    let requests = Arc::new(AtomicU64::new(0));
    let observed = Arc::clone(&requests);
    let server = spawn_test_server(move |target, _, _| {
        assert_eq!(target, "/v1/health");
        let (status, body) = match observed.fetch_add(1, Ordering::Relaxed) {
            0 => (200, r#"{"status":"ok"}"#),
            1 => (200, r#"{"status":"degraded"}"#),
            2 => (200, r#"{"status":"maybe"}"#),
            _ => (503, r#"{"status":"ok"}"#),
        };
        (status, Vec::new(), body.as_bytes().to_vec())
    });
    let src = env.root.join("health_provider");
    let mut manifest = sample_js_manifest("provider-health", vec![], true);
    manifest.entry.clear();
    manifest.runtime = PluginRuntimeKind::Http;
    manifest.default_enabled = false;
    manifest.endpoint = Some(server.base_url.clone());
    manifest.capabilities = vec![PluginCapability::Home];
    write_test_plugin(&src, &manifest, "");
    env.plugins.install_from_dir(&src).unwrap();
    env.plugins.set_enabled(&manifest.id, true).unwrap();

    assert!(env.plugins.get_health(&manifest.id).is_err());
    assert_eq!(requests.load(Ordering::Relaxed), 0);

    manifest.capabilities.push(PluginCapability::Health);
    write_test_plugin(&src, &manifest, "");
    assert!(!env.plugins.install_from_dir(&src).unwrap().enabled);
    assert!(env.plugins.get_health(&manifest.id).is_err());
    assert_eq!(requests.load(Ordering::Relaxed), 0);
    env.plugins.set_enabled(&manifest.id, true).unwrap();

    assert_eq!(
        env.plugins.get_health(&manifest.id).unwrap().status,
        PluginHealthStatus::Ok
    );
    assert_eq!(
        env.plugins.get_health(&manifest.id).unwrap().status,
        PluginHealthStatus::Degraded
    );
    assert!(env.plugins.get_health(&manifest.id).is_err());
    assert!(env.plugins.get_health(&manifest.id).is_err());
    assert!(env
        .plugins
        .resolve_stream(&manifest.id, "no-media", None)
        .is_err());
    assert_eq!(requests.load(Ordering::Relaxed), 4);
}

#[test]
fn provider_lyrics_require_consent_exact_identity_and_real_timestamps() {
    let env = TestEnv::new("provider-lyrics");
    let src = env.root.join("lyrics_provider");
    let mut manifest = sample_js_manifest("provider-lyrics", vec![], false);
    manifest.capabilities = vec![PluginCapability::Search];
    let script = r#"
        globalThis.plugin = {
            getLyrics(id) {
                if (id === "timed") {
                    return {remoteId:id, lrc:"[00:00.90]Una línea sin palabras marcadas\n[00:02.00]<00:02.00>Luz <00:02.40>azul", footer:"Original de prueba"};
                }
                if (id === "plain") return {remoteId:id, body:"Texto original"};
                return {remoteId:"different", body:"Texto de una pista ajena"};
            }
        };
    "#;
    write_test_plugin(&src, &manifest, script);
    env.plugins.install_from_dir(&src).unwrap();
    assert!(env.plugins.get_lyrics(&manifest.id, "timed").is_err());

    manifest.capabilities.push(PluginCapability::Lyrics);
    write_test_plugin(&src, &manifest, script);
    assert!(!env.plugins.install_from_dir(&src).unwrap().enabled);
    assert!(env.plugins.get_lyrics(&manifest.id, "timed").is_err());
    env.plugins.set_enabled(&manifest.id, true).unwrap();
    let plain = env.plugins.get_lyrics(&manifest.id, "plain").unwrap();
    assert_eq!(plain.text, "Texto original");
    assert!(!plain.is_synced && plain.lines.is_empty());
    let synced = env.plugins.get_lyrics(&manifest.id, "timed").unwrap();
    assert!(synced.is_synced && synced.has_word_timing);
    assert_eq!(synced.footer, "Original de prueba");
    assert_eq!(synced.lines[0].time_ms, 900);
    assert!(synced.lines[0].words.is_empty(), "no synthetic timings");
    assert_eq!(synced.lines[1].words[1].time_ms, 2400);
    assert!(matches!(
        env.plugins.get_lyrics(&manifest.id, "another"),
        Err(CoreError::Conflict(_))
    ));
}

#[test]
fn manifest_validation_and_url_allowlist() {
    let mut bad = sample_js_manifest("Invalid Slug!", vec!["example.com".into()], false);
    assert!(bad.validate().is_err());

    bad.id = "valid-plugin".into();
    bad.entry = "../escape.js".into();
    assert!(bad.validate().is_err());

    bad.entry = "index.js".into();
    bad.api_version = 99;
    assert!(bad.validate().is_err());

    bad.api_version = 1;
    bad.allowed_domains = vec!["*".into()];
    assert!(bad.validate().is_err());

    assert!(is_url_allowed(
        "https://api.radio-browser.info/json/stations",
        &["*.radio-browser.info".into()],
        false
    ));
    assert!(!is_url_allowed(
        "https://evilradio-browser.info/json",
        &["*.radio-browser.info".into()],
        false
    ));
    assert!(!is_url_allowed(
        "http://127.0.0.1:8080/api",
        &["127.0.0.1".into()],
        false
    ));
    assert!(is_url_allowed("http://127.0.0.1:8080/api", &[], true));
    assert!(!is_url_allowed(
        "file:///etc/passwd",
        &["*.radio-browser.info".into()],
        true
    ));
}

#[test]
fn session_sources_require_consent_and_updates_recheck_permissions() {
    let env = TestEnv::new("consent");
    let source = env.root.join("incoming");
    let mut m = sample_js_manifest("session-test", vec!["media.example".into()], false);
    m.capabilities = vec![PluginCapability::Search, PluginCapability::Stream];
    m.session_only = true;
    let script = "globalThis.plugin = {};";
    write_test_plugin(&source, &m, script);
    assert!(!env.plugins.install_from_dir(&source).unwrap().enabled);
    assert!(
        !env.plugins
            .set_config(&m.id, json!({}), None)
            .unwrap()
            .enabled
    );
    assert!(env
        .plugins
        .check_capability(&m.id, PluginCapability::Search)
        .is_err());
    env.plugins.set_enabled(&m.id, true).unwrap();

    m.version = "0.2.0".into();
    m.capabilities.reverse();
    write_test_plugin(&source, &m, script);
    assert!(env.plugins.install_from_dir(&source).unwrap().enabled);
    m.allowed_domains.push("more.example".into());
    write_test_plugin(&source, &m, script);
    assert!(!env.plugins.install_from_dir(&source).unwrap().enabled);
    env.plugins.set_enabled(&m.id, true).unwrap();

    let zip = env.root.join("update.zip");
    m.capabilities.push(PluginCapability::Auth);
    fs::write(&zip, build_plugin_zip(&m, script)).unwrap();
    assert!(!env.plugins.install_from_path(&zip).unwrap().enabled);
    env.plugins.set_enabled(&m.id, true).unwrap();
    assert!(env.plugins.install_from_path(&zip).unwrap().enabled);
    env.db.delete_plugin_state(&m.id).unwrap();
    assert!(!env.plugins.get_plugin(&m.id).unwrap().enabled);
    assert!(!env.plugins.list_plugins().unwrap()[0].enabled);
    assert!(env
        .plugins
        .check_capability(&m.id, PluginCapability::Search)
        .is_err());
}

#[test]
fn manifest_default_enabled_opt_in_plugin_installs_disabled_until_enabled() {
    let omitted: PluginManifest = serde_json::from_value(json!({
        "id": "legacy",
        "name": "Legacy",
        "version": "0.1.0",
        "apiVersion": 1,
        "entry": "index.js"
    }))
    .unwrap();
    assert!(omitted.default_enabled);

    let env = TestEnv::new("default_disabled");
    let src = env.root.join("src_opt_in");
    let mut manifest = sample_js_manifest("experimental-source", vec![], false);
    manifest.capabilities = vec![PluginCapability::Search];
    manifest.default_enabled = false;
    write_test_plugin(&src, &manifest, "globalThis.plugin = {};");

    let installed = env.plugins.install_from_dir(&src).unwrap();
    assert!(!installed.enabled);
    assert!(!env.plugins.list_plugins().unwrap()[0].enabled);
    assert!(
        !env.plugins
            .get_plugin("experimental-source")
            .unwrap()
            .enabled
    );
    assert!(matches!(
        env.plugins
            .check_capability("experimental-source", PluginCapability::Search),
        Err(CoreError::Conflict(message)) if message.contains("disabled")
    ));

    let configured = env
        .plugins
        .set_config("experimental-source", json!({}), None)
        .unwrap();
    assert!(
        !configured.enabled,
        "config save must not opt in implicitly"
    );

    let enabled = env
        .plugins
        .set_enabled("experimental-source", true)
        .unwrap();
    assert!(enabled.enabled);
    env.plugins
        .check_capability("experimental-source", PluginCapability::Search)
        .unwrap();
    let after_config = env
        .plugins
        .set_config("experimental-source", json!({}), None)
        .unwrap();
    assert!(
        after_config.enabled,
        "explicit opt-in survives config saves"
    );
}

#[test]
fn js_sandbox_blocks_unlisted_domain_terminates_infinite_loop_and_masks_secrets() {
    let env = TestEnv::new("sandbox");
    let src = env.root.join("src_sandbox");
    let mut manifest = sample_js_manifest("sandbox-test", vec!["allowed.example".into()], false);
    manifest.capabilities = vec![PluginCapability::Search];
    let script = r#"
        globalThis.plugin = {
            search(q) {
                if (q === "fetch-evil") {
                    ciacco.http.fetch("https://evil.invalid/leak");
                }
                if (q === "loop") {
                    while (true) {}
                }
                return { items: [] };
            }
        };
    "#;
    write_test_plugin(&src, &manifest, script);

    env.plugins.install_from_dir(&src).expect("install plugin");
    let info = env
        .plugins
        .set_config(
            "sandbox-test",
            json!({
                "baseUrl": "https://allowed.example",
                "apiToken": "my-secret-value"
            }),
            None,
        )
        .expect("set config");

    assert_eq!(info.config["baseUrl"], json!("https://allowed.example"));
    assert_eq!(info.config["apiToken"], json!("********"));

    let blocked = env.plugins.search("sandbox-test", "fetch-evil", "track", 1);
    assert!(
        blocked.is_err(),
        "expected unauthorized domain fetch to fail"
    );

    let plugin_dir = env.paths.plugins_dir().join("sandbox-test");
    let state = env.db.get_plugin_state("sandbox-test").unwrap().unwrap();
    let cfg_map = serde_json::from_str(&state.config_json).unwrap();
    let js = JsPluginProvider::new(plugin_dir, manifest, cfg_map)
        .unwrap()
        .with_loop_limit(5_000);
    let loop_res = js.search("loop", "track", 1);
    assert!(loop_res.is_err(), "expected infinite loop to be terminated");
}

#[test]
fn js_plugin_end_to_end_audio_stream_decodes_real_wav() {
    let wav = Arc::new(build_wav_bytes(44_100, 2, 1.0));
    let wav_srv = Arc::clone(&wav);
    let server = spawn_test_server(move |target, headers, _body| {
        if target.starts_with("/catalog") {
            let body = serde_json::to_vec(&json!({
                "tracks": [{
                    "id": "track-7",
                    "title": "Synthetic Sine",
                    "artists": ["Ciacco"],
                    "album": "Plugin WAV"
                }]
            }))
            .unwrap();
            return (
                200,
                vec![("Content-Type".into(), "application/json".into())],
                body,
            );
        }
        if target.starts_with("/stream/track-7") {
            if headers.get("x-plugin-auth").map(String::as_str) != Some("wav-secret") {
                return (401, vec![], b"unauthorized".to_vec());
            }
            if let Some(range) = headers.get("range") {
                if let Some((s, e)) = range
                    .strip_prefix("bytes=")
                    .and_then(|r| r.split_once('-'))
                    .and_then(|(s, e)| {
                        let start = s.parse::<usize>().ok()?;
                        let end = e.parse::<usize>().ok()?.min(wav_srv.len() - 1);
                        (start <= end).then_some((start, end))
                    })
                {
                    let slice = wav_srv[s..=e].to_vec();
                    return (
                        206,
                        vec![
                            ("Content-Type".into(), "audio/wav".into()),
                            (
                                "Content-Range".into(),
                                format!("bytes {s}-{e}/{}", wav_srv.len()),
                            ),
                        ],
                        slice,
                    );
                }
            }
            return (
                200,
                vec![("Content-Type".into(), "audio/wav".into())],
                (*wav_srv).clone(),
            );
        }
        (404, vec![], b"not found".to_vec())
    });

    let env = TestEnv::new("e2e_wav");
    let src = env.root.join("src_e2e");
    let mut manifest = sample_js_manifest("mock-stream", vec![], true);
    manifest.capabilities = vec![PluginCapability::Search, PluginCapability::Stream];
    let script = r#"
        globalThis.plugin = {
            search(query) {
                const base = ciacco.config.get("baseUrl");
                const resp = ciacco.http.fetch(base + "/catalog?q=" + encodeURIComponent(query));
                const data = JSON.parse(resp.body);
                return {
                    items: data.tracks.map((t) => ({
                        kind: "track",
                        remoteId: t.id,
                        title: t.title,
                        artists: t.artists,
                        album: t.album,
                        durationMs: 1000
                    })),
                    nextPage: null
                };
            },
            resolveStream(remoteId) {
                const base = ciacco.config.get("baseUrl");
                const tok = ciacco.config.get("apiToken");
                return {
                    url: base + "/stream/" + remoteId,
                    headers: { "X-Plugin-Auth": tok },
                    mime: "audio/wav",
                    bitrate: 1411,
                    loudnessDb: 9,
                    durationMs: 123000
                };
            }
        };
    "#;
    write_test_plugin(&src, &manifest, script);
    env.plugins.install_from_dir(&src).unwrap();
    env.plugins
        .set_config(
            "mock-stream",
            json!({ "baseUrl": server.base_url, "apiToken": "wav-secret" }),
            Some(true),
        )
        .unwrap();

    let found = env
        .plugins
        .search("mock-stream", "sine", "track", 1)
        .unwrap();
    let Some(PluginSearchItem::Track(track)) = found.items.first() else {
        panic!("expected track result");
    };
    let uri = format!("plugin://mock-stream/{}", track.remote_id);
    let stream = env.plugins.resolve_uri(&uri, None).unwrap();
    assert_eq!(stream.loudness_db, Some(9.0));
    assert_eq!(stream.duration_ms, Some(123_000));

    let mut dec = SymphoniaDecoder::open_url(
        &stream.url,
        HttpStreamOptions {
            headers: stream.headers.into_iter().collect(),
            mime_hint: stream.mime,
            extension_hint: None,
            internet: None,
            normalization_gain: 1.0,
        },
    )
    .expect("decode resolved plugin stream");
    assert_eq!(dec.sample_rate(), 44_100);
    assert_eq!(dec.channels(), 2);

    let mut pcm = Vec::new();
    assert!(dec.decode_next(&mut pcm).unwrap());
    assert!(!pcm.is_empty());
    let seek_ms = dec.seek(500).expect("seek plugin stream");
    assert!((400..=600).contains(&seek_ms));
}

#[test]
fn legacy_manifest_without_capabilities_remains_configurable_but_cannot_call_a_provider() {
    let env = TestEnv::new("legacy_permissions");
    let src = env.root.join("src_legacy");
    let manifest = sample_js_manifest("empty-permissions", vec![], false);
    write_test_plugin(&src, &manifest, "globalThis.plugin = {};");
    let manifest_path = src.join("manifest.json");
    let mut raw: serde_json::Value =
        serde_json::from_slice(&fs::read(&manifest_path).unwrap()).unwrap();
    raw.as_object_mut().unwrap().remove("capabilities");
    fs::write(&manifest_path, serde_json::to_vec(&raw).unwrap()).unwrap();
    assert!(env.plugins.install_from_dir(&src).unwrap().enabled);
    assert!(env
        .plugins
        .set_config("empty-permissions", json!({}), Some(true))
        .unwrap()
        .manifest
        .capabilities
        .is_empty());
    for cap in [
        PluginCapability::Home,
        PluginCapability::Search,
        PluginCapability::Stream,
        PluginCapability::Download,
        PluginCapability::ImportPlaylists,
        PluginCapability::ImportLikes,
        PluginCapability::ImportSubscriptions,
    ] {
        assert!(matches!(
            env.plugins.check_capability("empty-permissions", cap),
            Err(CoreError::Conflict(message)) if message.contains(cap.as_str())
        ));
    }
    assert!(matches!(
        env.plugins.search("empty-permissions", "fixture", "track", 1),
        Err(CoreError::Conflict(message)) if message.contains("'search'")
    ));
}

const USER_LIBRARY_FIXTURE: &str = "account-library-test";

fn install_user_library_fixture(
    env: &TestEnv,
    endpoint: &str,
    capabilities: &[PluginCapability],
    session_only: bool,
) {
    let manifest: PluginManifest = serde_json::from_value(json!({
        "id": USER_LIBRARY_FIXTURE, "name": "Read-only account fixture",
        "version": "1.0.0", "apiVersion": 1, "runtime": "http",
        "endpoint": endpoint, "allowLocalhost": true,
        "capabilities": capabilities, "sessionOnly": session_only,
    }))
    .unwrap();
    let src = env.root.join("account_fixture");
    write_test_plugin(&src, &manifest, "");
    env.plugins.install_from_dir(&src).unwrap();
    env.plugins.set_enabled(USER_LIBRARY_FIXTURE, true).unwrap();
}

#[test]
fn artist_tracks_pages_respect_coverage_and_capabilities() {
    let requests = Arc::new(Mutex::new(Vec::new()));
    let paths = Arc::clone(&requests);
    let server = spawn_test_server(move |path, _, body| {
        assert!(body.is_empty());
        paths.lock().unwrap().push(path.clone());
        let result = match path.as_str() {
            "/v1/artists/artist%2Fid/tracks?page=0" => json!({
                "coverage":"published","incomplete":false,"nextPage":1,
                "tracks":[{"remoteId":"first","title":"First","artists":["A"],
                           "artworkUrl":"https://outside.invalid/cover"}]
            }),
            "/v1/artists/artist%2Fid/tracks?page=1" => json!({
                "coverage":"published","incomplete":false,"nextPage":1,
                "tracks":[{"remoteId":"second","title":"Second","artists":["A"]}]
            }),
            "/v1/artists/popular/tracks?page=0" => json!({
                "coverage":"popular","incomplete":false,"nextPage":1,"tracks":[]
            }),
            _ => return (404, vec![], vec![]),
        };
        (200, vec![], serde_json::to_vec(&result).unwrap())
    });
    let old = TestEnv::new("artist_tracks_legacy");
    install_user_library_fixture(&old, &server.base_url, &[PluginCapability::Search], false);
    assert!(old
        .plugins
        .get_artist_tracks(USER_LIBRARY_FIXTURE, "artist/id", 0)
        .unwrap_err()
        .to_string()
        .contains("artist_tracks"));
    assert!(requests.lock().unwrap().is_empty());

    let env = TestEnv::new("artist_tracks_pages");
    install_user_library_fixture(
        &env,
        &server.base_url,
        &[PluginCapability::ArtistTracks],
        false,
    );
    assert!(env
        .plugins
        .get_artist_tracks(USER_LIBRARY_FIXTURE, "artist/id", 51)
        .is_err());
    let first = env
        .plugins
        .get_artist_tracks(USER_LIBRARY_FIXTURE, "artist/id", 0)
        .unwrap();
    assert_eq!(first.tracks[0].remote_id, "first");
    assert!(first.tracks[0].artwork_url.is_none());
    assert_eq!(first.next_page, Some(1));
    assert!(!first.incomplete);
    let second = env
        .plugins
        .get_artist_tracks(USER_LIBRARY_FIXTURE, "artist/id", 1)
        .unwrap();
    assert_eq!(second.tracks[0].remote_id, "second");
    assert_eq!(second.next_page, None);
    assert!(second.incomplete);
    let popular = env
        .plugins
        .get_artist_tracks(USER_LIBRARY_FIXTURE, "popular", 0)
        .unwrap();
    assert_eq!(popular.coverage, super::PluginArtistTracksCoverage::Popular);
    assert_eq!(popular.next_page, None);
    assert!(popular.incomplete);
    assert_eq!(requests.lock().unwrap().len(), 3);
}

#[test]
fn user_library_rejects_scope_internet_and_session_only_before_http() {
    use super::PluginUserLibraryKind::{Likes, Playlists};

    let requests = Arc::new(AtomicU64::new(0));
    let count = Arc::clone(&requests);
    let server = spawn_test_server(move |_, _, _| {
        count.fetch_add(1, Ordering::Relaxed);
        (500, vec![], vec![])
    });
    let env = TestEnv::new("user_library_gates");
    install_user_library_fixture(
        &env,
        &server.base_url,
        &[PluginCapability::Auth, PluginCapability::ImportLikes],
        false,
    );
    let issue = env
        .plugins
        .get_user_library_page(USER_LIBRARY_FIXTURE, Playlists, 0)
        .unwrap_err()
        .to_string();
    assert!(issue.contains("'import_playlists'"), "{issue}");
    env.settings
        .patch(SettingsPatch {
            internet_enabled: Some(false),
            ..Default::default()
        })
        .unwrap();
    let issue = env
        .plugins
        .get_user_library_page(USER_LIBRARY_FIXTURE, Likes, 0)
        .unwrap_err()
        .to_string();
    assert!(issue.contains("Internet desactivado"), "{issue}");

    let session = TestEnv::new("user_library_session_only");
    install_user_library_fixture(
        &session,
        &server.base_url,
        &[PluginCapability::Auth, PluginCapability::ImportLikes],
        true,
    );
    let issue = session
        .plugins
        .get_user_library_page(USER_LIBRARY_FIXTURE, Likes, 0)
        .unwrap_err()
        .to_string();
    assert!(issue.contains("durante la sesión"), "{issue}");
    assert_eq!(requests.load(Ordering::Relaxed), 0);
}

#[test]
fn user_library_requires_explicit_auth_and_grant() {
    use super::PluginUserLibraryKind::Likes;

    let scenario = Arc::new(AtomicU64::new(0));
    let variant = Arc::clone(&scenario);
    let library_requests = Arc::new(AtomicU64::new(0));
    let count = Arc::clone(&library_requests);
    let server = spawn_test_server(move |path, _, _| {
        if path != "/v1/auth/status" {
            count.fetch_add(1, Ordering::Relaxed);
            return (500, vec![], vec![]);
        }
        let status = match variant.load(Ordering::Relaxed) {
            0 => json!({"authenticated":false,"state":"connected","libraryImportAvailable":true}),
            1 => json!({"authenticated":true}),
            2 => json!({"authenticated":true,"libraryImportAvailable":false}),
            _ => return (404, vec![], vec![]),
        };
        (200, vec![], serde_json::to_vec(&status).unwrap())
    });
    let env = TestEnv::new("user_library_auth");
    install_user_library_fixture(
        &env,
        &server.base_url,
        &[PluginCapability::Auth, PluginCapability::ImportLikes],
        false,
    );
    let status = env.plugins.get_auth_status(USER_LIBRARY_FIXTURE).unwrap();
    assert!(
        status.authenticated,
        "keep the legacy connected presentation"
    );
    assert_eq!(status.library_import_available, Some(false));
    for (index, expected) in [
        "Conecta una cuenta",
        "no ofrece acceso",
        "no ofrece acceso",
        "No se pudo verificar la cuenta",
    ]
    .into_iter()
    .enumerate()
    {
        scenario.store(index as u64, Ordering::Relaxed);
        let issue = env
            .plugins
            .get_user_library_page(USER_LIBRARY_FIXTURE, Likes, 0)
            .unwrap_err()
            .to_string();
        assert!(issue.contains(expected), "{issue}");
    }
    assert_eq!(library_requests.load(Ordering::Relaxed), 0);
}

#[test]
fn user_library_reads_provider_pages_without_persisting_rows() {
    use super::PluginUserLibraryKind::{Likes, Playlists};

    let requests = Arc::new(Mutex::new(Vec::new()));
    let paths = Arc::clone(&requests);
    let server = spawn_test_server(move |path, _, body| {
        assert!(body.is_empty());
        paths.lock().unwrap().push(path.clone());
        let result = match path.as_str() {
            "/v1/auth/status" => json!({"authenticated":true,"libraryImportAvailable":true}),
            "/v1/user/playlists?page=0" => json!({
                "playlists":[{"remoteId":"list/first","title":"Mismo nombre","trackCount":2,
                              "artworkUrl":"https://outside.invalid/private-cover"}],
                "nextPage":2
            }),
            "/v1/user/playlists?page=2" => json!({
                "playlists":[{"remoteId":"list/second","title":"Mismo nombre"}],
                "nextPage":2
            }),
            "/v1/user/likes?page=7" => json!({
                "tracks":[{"remoteId":"track:7","title":"Liked","artists":["A"],
                           "durationMs":1234,"artworkUrl":"https://outside.invalid/song"}],
                "nextPage":null
            }),
            _ => return (404, vec![], vec![]),
        };
        (200, vec![], serde_json::to_vec(&result).unwrap())
    });
    let env = TestEnv::new("user_library_read_only");
    install_user_library_fixture(
        &env,
        &server.base_url,
        &[
            PluginCapability::Auth,
            PluginCapability::ImportPlaylists,
            PluginCapability::ImportLikes,
        ],
        false,
    );
    let read = |kind, page| {
        let value = env
            .plugins
            .get_user_library_page(USER_LIBRARY_FIXTURE, kind, page)
            .unwrap();
        serde_json::to_value(value).unwrap()
    };
    let first = read(Playlists, 0);
    assert_eq!(first["playlists"][0]["remoteId"], "list/first");
    assert_eq!(first["playlists"][0]["trackCount"], 2);
    assert!(first["playlists"][0]["artworkUrl"].is_null());
    assert!(first.get("tracks").is_none());
    assert_eq!(first["nextPage"], 2);
    let second = read(Playlists, first["nextPage"].as_u64().unwrap() as u32);
    assert_eq!(second["playlists"][0]["remoteId"], "list/second");
    assert_eq!(
        first["playlists"][0]["title"],
        second["playlists"][0]["title"]
    );
    assert!(second["nextPage"].is_null());
    let likes = read(Likes, 7);
    assert_eq!(likes["tracks"][0]["remoteId"], "track:7");
    assert_eq!(likes["tracks"][0]["durationMs"], 1234);
    assert!(likes["tracks"][0]["artworkUrl"].is_null());
    assert!(likes.get("playlists").is_none());
    assert!(likes["nextPage"].is_null());
    let unsupported = env
        .plugins
        .get_user_library_page(USER_LIBRARY_FIXTURE, Likes, 8)
        .unwrap_err()
        .to_string();
    assert!(
        unsupported.contains("La fuente no pudo entregar"),
        "{unsupported}"
    );
    assert_eq!(
        *requests.lock().unwrap(),
        [
            "/v1/auth/status",
            "/v1/user/playlists?page=0",
            "/v1/auth/status",
            "/v1/user/playlists?page=2",
            "/v1/auth/status",
            "/v1/user/likes?page=7",
            "/v1/auth/status",
            "/v1/user/likes?page=8",
        ]
    );
    assert!(env.db.get_tracks(None).unwrap().is_empty());
    assert!(env.db.get_loved_tracks().unwrap().is_empty());
    assert!(env.db.get_custom_playlists().unwrap().is_empty());
    let downloads = env.paths.downloads_dir();
    assert!(!downloads.exists() || fs::read_dir(downloads).unwrap().next().is_none());
}

#[test]
fn http_plugin_adapter_against_mock_json_server() {
    let count = Arc::new(AtomicU64::new(0));
    let observed = Arc::clone(&count);
    let artwork_base = Arc::new(Mutex::new(String::new()));
    let artwork_base_for_server = Arc::clone(&artwork_base);
    let server = spawn_test_server(move |target, headers, body| {
        observed.fetch_add(1, Ordering::Relaxed);
        if headers.get("authorization").map(String::as_str) != Some("Bearer external-token") {
            return (401, vec![], b"unauthorized".to_vec());
        }
        if target == "/v1/home" {
            let artwork_url = format!(
                "{}/v1/artwork/cover.jpg",
                artwork_base_for_server.lock().unwrap()
            );
            let payload = serde_json::to_vec(&json!({
                "shelves": [{
                    "id": "for-you",
                    "title": "Para ti",
                    "items": [{
                        "kind": "track",
                        "remoteId": "ext-99",
                        "title": "External Daemon Track",
                        "artists": ["Sidecar"],
                        "album": "HTTP Adapter",
                        "durationMs": 2000,
                        "artworkUrl": artwork_url
                    }]
                }]
            }))
            .unwrap();
            return (200, vec![], payload);
        }
        if target.starts_with("/v1/search") {
            let payload = serde_json::to_vec(&json!({
                "items": [{
                    "kind": "track",
                    "remoteId": "ext-99",
                    "title": "External Daemon Track",
                    "artists": ["Sidecar"],
                    "album": "HTTP Adapter",
                    "durationMs": 2000
                }]
            }))
            .unwrap();
            return (200, vec![], payload);
        }
        if target.starts_with("/v1/user/subscriptions") {
            let payload = serde_json::to_vec(&json!({
                "artists": [{
                    "remoteId": "artist-1",
                    "name": "Sidecar Artist"
                }],
                "tracks": [{
                    "remoteId": "ext-sub",
                    "title": "Feed Track",
                    "artists": ["Sidecar"],
                    "album": "",
                    "durationMs": 123000
                }],
                "nextPage": null
            }))
            .unwrap();
            return (200, vec![], payload);
        }
        if target == "/v1/streams/resolve" {
            let req: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
            let id = req["remoteId"].as_str().unwrap_or("");
            let payload = serde_json::to_vec(&json!({
                "url": format!("https://cdn.example.com/audio/{id}.flac"),
                "headers": {},
                "mime": "audio/flac",
                "bitrate": 900
            }))
            .unwrap();
            return (200, vec![], payload);
        }
        (404, vec![], b"missing".to_vec())
    });
    *artwork_base.lock().unwrap() = server.base_url.clone();

    let env = TestEnv::new("http_adapter");
    let src = env.root.join("src_http");
    let manifest = PluginManifest {
        id: "external-daemon".into(),
        name: "External HTTP Daemon".into(),
        version: "0.1.0".into(),
        api_version: 1,
        runtime: PluginRuntimeKind::Http,
        entry: String::new(),
        endpoint: None,
        capabilities: vec![
            PluginCapability::Home,
            PluginCapability::Search,
            PluginCapability::Stream,
            PluginCapability::ImportSubscriptions,
        ],
        lossless: false,
        session_only: false,
        allowed_domains: Vec::new(),
        allow_localhost: true,
        config_schema: vec![PluginConfigField {
            key: "token".into(),
            label: "Bearer Token".into(),
            field_type: "string".into(),
            required: false,
            secret: true,
        }],
        description: String::new(),
        author: None,
        license: None,
        homepage: None,
        icon: None,
        accent_color: None,
        account_requirements: None,
        service: None,
        default_enabled: true,
    };
    write_test_plugin(&src, &manifest, "");
    env.plugins.install_from_dir(&src).unwrap();
    env.plugins
        .set_config(
            "external-daemon",
            json!({ "baseUrl": server.base_url, "token": "external-token" }),
            Some(true),
        )
        .unwrap();

    let track = super::PluginTrack {
        remote_id: "ext-99".into(),
        title: "Fixture".into(),
        artists: vec![],
        album: String::new(),
        duration_ms: 1_000,
        artwork_url: None,
        ..Default::default()
    };
    let jobs = crate::jobs::JobManager::new();
    let indexer = crate::db::Indexer::new();
    assert!(matches!(
        super::downloader::download_plugin_track(
            &env.plugins, &env.db, &indexer, &jobs, &env.paths.downloads_dir(),
            "external-daemon", &track, None,
        ),
        Err(CoreError::Conflict(message)) if message.contains("'download'")
    ));
    assert!(matches!(
        super::importer::import_playlist(&env.plugins, &env.db, "external-daemon", "sample", None),
        Err(CoreError::Conflict(message)) if message.contains("'import_playlists'")
    ));
    assert!(matches!(
        super::importer::import_likes(&env.plugins, &env.db, "external-daemon", 0),
        Err(CoreError::Conflict(message)) if message.contains("'import_likes'")
    ));
    assert_eq!(count.load(Ordering::Relaxed), 0);
    assert!(jobs.list().is_empty());
    assert!(env.db.get_tracks(None).unwrap().is_empty());
    assert!(env.db.get_custom_playlists().unwrap().is_empty());

    let home = env.plugins.get_home("external-daemon").expect("HTTP home");
    let artwork_url = format!("{}/v1/artwork/cover.jpg", server.base_url);
    assert!(
        matches!(&home.shelves[0].items[0], super::PluginSearchItem::Track(track)
            if track.artwork_url.as_deref() == Some(artwork_url.as_str()))
    );
    assert_eq!(home.shelves.len(), 1);
    assert_eq!(home.shelves[0].title, "Para ti");
    assert_eq!(home.shelves[0].items.len(), 1);

    let search = env
        .plugins
        .search("external-daemon", "daemon", "track", 1)
        .expect("HTTP search");
    assert_eq!(search.items.len(), 1);

    let resolved = env
        .plugins
        .resolve_stream("external-daemon", "ext-99", Some("lossless"))
        .expect("HTTP resolve");
    assert_eq!(resolved.url, "https://cdn.example.com/audio/ext-99.flac");
    assert_eq!(resolved.mime.as_deref(), Some("audio/flac"));
    assert_eq!(count.load(Ordering::Relaxed), 3);
    let subscriptions =
        super::importer::import_subscriptions(&env.plugins, &env.db, "external-daemon", 0)
            .expect("HTTP subscriptions");
    assert_eq!(subscriptions.artist_count, 1);
    assert_eq!(subscriptions.total_tracks, 1);
    assert_eq!(subscriptions.remote_only, 1);
    assert_eq!(count.load(Ordering::Relaxed), 4);
    env.plugins
        .set_config("external-daemon", json!({}), Some(false))
        .unwrap();
    assert!(matches!(
        env.plugins.search("external-daemon", "fixture", "track", 1),
        Err(CoreError::Conflict(message)) if message.contains("disabled")
    ));
    assert!(matches!(
        env.plugins.get_home("external-daemon"),
        Err(CoreError::Conflict(message)) if message.contains("disabled")
    ));
    assert_eq!(count.load(Ordering::Relaxed), 4);
}

#[test]
fn js_home_feed_requires_declared_capability() {
    let env = TestEnv::new("js_home");
    let src = env.root.join("src_home");
    let mut manifest = sample_js_manifest("home-js", vec!["cdn.example".into()], false);
    manifest.capabilities = vec![PluginCapability::Home];
    let script = r#"
        globalThis.plugin = {
            getHome() {
                return {
                    shelves: [{
                        id: "mixes",
                        title: "Mezclas",
                        subtitle: "Para empezar",
                        items: [
                            { kind: "playlist", remoteId: "pl-1", title: "Noche", trackCount: 3, artworkUrl:"file:///fixture.png" },
                            { kind: "album", remoteId: "al-1", title: "Disco", artists: ["Banda"], year: 2024, artworkUrl:"https://cdn.example/album.png" },
                            { kind: "artist", remoteId: "ar-1", name: "Banda", subscriberCount: 10, artworkUrl:"https://other.example/artist.png" },
                            { kind: "track", remoteId: "t-1", title: "Tema", artists: ["Banda"], durationMs: 1000 }
                        ]
                    }]
                };
            }
        };
    "#;
    write_test_plugin(&src, &manifest, script);
    env.plugins.install_from_dir(&src).unwrap();

    let feed = env.plugins.get_home("home-js").expect("JS home feed");
    assert_eq!(feed.shelves.len(), 1);
    assert_eq!(feed.shelves[0].subtitle, "Para empezar");
    let items = &feed.shelves[0].items;
    assert_eq!(items.len(), 4);
    assert!(matches!(&items[0], PluginSearchItem::Playlist(pl) if pl.artwork_url.is_none()));
    assert!(
        matches!(&items[1], PluginSearchItem::Album(al) if al.artwork_url.as_deref() == Some("https://cdn.example/album.png"))
    );
    assert!(matches!(&items[2], PluginSearchItem::Artist(ar) if ar.artwork_url.is_none()));
    assert!(matches!(
        env.plugins.search("home-js", "x", "track", 0),
        Err(CoreError::Conflict(message)) if message.contains("'search'")
    ));
    let info = env.plugins.list_plugins().unwrap();
    assert!(info[0]
        .manifest
        .capabilities
        .contains(&PluginCapability::Home));
}

#[test]
fn discovery_lists_without_configuration_and_installs_only_the_reviewed_package() {
    use super::RegistryRefresh;

    let env = TestEnv::new("discover_catalogue");
    let index_hits = Arc::new(AtomicU64::new(0));
    let package_hits = Arc::new(AtomicU64::new(0));
    let i = Arc::clone(&index_hits);
    let p = Arc::clone(&package_hits);
    let mut manifest = sample_js_manifest("catalogue-standalone", vec![], false);
    manifest.name = "Standalone test source".into();
    manifest.default_enabled = true; // Catalogue installation must ignore this.
    manifest.capabilities = vec![PluginCapability::Home];
    let zip = build_plugin_zip(
        &manifest,
        r#"globalThis.plugin = { getHome() { return { shelves: [] }; } };"#,
    );
    let hash = sha256_hex(&zip);
    let addr = Arc::new(std::sync::Mutex::new(String::new()));
    let server_addr = Arc::clone(&addr);
    let server =
        spawn_test_server(move |path, _, _| match path.as_str() {
            "/registry.json" => {
                i.fetch_add(1, Ordering::Relaxed);
                let base = server_addr.lock().unwrap().clone();
                (200, vec![], serde_json::to_vec(&json!({"plugins":[{
                "id":"catalogue-standalone", "name":"Standalone test source", "version":"0.1.0",
                "runtime":"js","capabilities":["home"],"sha256":hash,
                "downloadUrl":format!("{base}/plugin.zip")
            }]})).unwrap())
            }
            "/plugin.zip" => {
                p.fetch_add(1, Ordering::Relaxed);
                (200, vec![], zip.clone())
            }
            _ => (404, vec![], vec![]),
        });
    *addr.lock().unwrap() = server.base_url.clone();
    let official = format!("{}/registry.json", server.base_url);
    let lookup = |mode| {
        env.plugins
            .catalogue_with_default(mode, Some(&official))
            .unwrap()
    };
    let set_online = |online| {
        let mut settings = env.settings.get();
        settings.plugin_catalogue_online = online;
        env.settings.replace(settings).unwrap();
    };
    assert!(env.settings.get().plugin_registries.is_empty());
    assert!(lookup(RegistryRefresh::Cached).entries.is_empty());
    set_online(false);
    assert!(lookup(RegistryRefresh::Open).entries.is_empty());
    assert_eq!(index_hits.load(Ordering::Relaxed), 0);
    set_online(true);
    let entry = lookup(RegistryRefresh::Open).entries.remove(0);
    assert_eq!(lookup(RegistryRefresh::Open).entries[0].id, entry.id);
    assert_eq!(index_hits.load(Ordering::Relaxed), 1);
    assert_eq!(package_hits.load(Ordering::Relaxed), 0);
    assert!(env.plugins.list_plugins().unwrap().is_empty());
    assert!(env.settings.get().plugin_registries.is_empty());

    let mut no_hash = entry.clone();
    no_hash.sha256.clear();
    assert!(env.plugins.install_catalogue_entry(&no_hash).is_err());
    let mut not_zip = entry.clone();
    not_zip.download_url = format!("{}/registry.json", server.base_url);
    assert!(env.plugins.install_catalogue_entry(&not_zip).is_err());
    assert_eq!(package_hits.load(Ordering::Relaxed), 0);

    set_online(false);
    assert_eq!(lookup(RegistryRefresh::All).entries[0].id, entry.id);
    assert!(env.plugins.install_catalogue_entry(&entry).is_err());
    assert_eq!(index_hits.load(Ordering::Relaxed), 1);
    assert_eq!(package_hits.load(Ordering::Relaxed), 0);
    set_online(true);

    let mut wrong_hash = entry.clone();
    wrong_hash.sha256 = "0".repeat(64);
    assert!(env.plugins.install_catalogue_entry(&wrong_hash).is_err());
    assert!(!env.plugins.plugins_dir().join(&entry.id).exists());
    let mut changed_scope = entry.clone();
    changed_scope.capabilities = vec![PluginCapability::Search];
    assert!(env.plugins.install_catalogue_entry(&changed_scope).is_err());
    assert!(env.plugins.list_plugins().unwrap().is_empty());
    assert_eq!(
        std::fs::read_dir(env.plugins.plugins_dir())
            .unwrap()
            .count(),
        0
    );
    let installed = env.plugins.install_catalogue_entry(&entry).unwrap();
    assert_eq!(package_hits.load(Ordering::Relaxed), 3);
    assert!(!installed.enabled);
    assert!(env.plugins.get_home(&entry.id).is_err());
    assert!(env.plugins.set_enabled(&entry.id, true).unwrap().enabled);
    assert!(env.plugins.get_home(&entry.id).unwrap().shelves.is_empty());
}

#[test]
fn opened_catalogue_checks_only_consented_stale_sources_and_keeps_valid_cache() {
    use super::RegistryRefresh;

    let env = TestEnv::new("catalog_consent");
    let a_calls = Arc::new(AtomicU64::new(0));
    let b_calls = Arc::new(AtomicU64::new(0));
    let first = Arc::clone(&a_calls);
    let a = spawn_test_server(move |target, _, _| {
        assert_eq!(target, "/registry.json");
        let hit = first.fetch_add(1, Ordering::Relaxed);
        if hit == 0 {
            return (
                200,
                vec![],
                serde_json::to_vec(&json!({
                    "plugins":[{"id":"first", "name":"First", "version":"1",
                               "downloadUrl":"https://invalid.test/never-downloaded.zip"}]
                }))
                .unwrap(),
            );
        }
        (503, vec![], b"offline".to_vec())
    });
    let second = Arc::clone(&b_calls);
    let b = spawn_test_server(move |target, _, _| {
        assert_eq!(target, "/registry.json");
        second.fetch_add(1, Ordering::Relaxed);
        (200, vec![], b"[]".to_vec())
    });
    let urls = vec![
        format!("{}/registry.json", a.base_url),
        format!("{}/registry.json", b.base_url),
    ];
    assert!(env
        .plugins
        .fetch_marketplace_catalogue(RegistryRefresh::Open)
        .unwrap()
        .entries
        .is_empty());
    assert!(env
        .plugins
        .fetch_marketplace_catalogue(RegistryRefresh::One(urls[0].clone()))
        .is_err());
    assert_eq!(a_calls.load(Ordering::Relaxed), 0);
    env.settings
        .patch(SettingsPatch {
            plugin_registries: Some(urls.clone()),
            ..Default::default()
        })
        .unwrap();

    assert!(env
        .plugins
        .fetch_marketplace_catalogue(RegistryRefresh::Cached)
        .unwrap()
        .entries
        .is_empty());
    let added = env
        .plugins
        .fetch_marketplace_catalogue(RegistryRefresh::One(urls[0].clone()))
        .unwrap();
    assert_eq!(added.entries[0].id, "first");
    assert_eq!(a_calls.load(Ordering::Relaxed), 1);
    assert_eq!(b_calls.load(Ordering::Relaxed), 0);

    let open = env
        .plugins
        .fetch_marketplace_catalogue(RegistryRefresh::Open)
        .unwrap();
    assert_eq!(open.entries[0].id, "first");
    assert_eq!(open.repositories.len(), 2);
    assert_eq!(a_calls.load(Ordering::Relaxed), 1);
    assert_eq!(b_calls.load(Ordering::Relaxed), 1);
    let another_open = env
        .plugins
        .fetch_marketplace_catalogue(RegistryRefresh::Open)
        .unwrap();
    assert_eq!(another_open.entries[0].id, "first");
    assert_eq!(a_calls.load(Ordering::Relaxed), 1);
    assert_eq!(b_calls.load(Ordering::Relaxed), 1);

    let refreshed = env
        .plugins
        .fetch_marketplace_catalogue(RegistryRefresh::All)
        .unwrap();
    assert_eq!(refreshed.entries[0].id, "first");
    assert!(matches!(
        refreshed.repositories[0].state,
        super::registry_catalog::RegistryState::Offline
    ));
    assert_eq!(a_calls.load(Ordering::Relaxed), 2);
    assert_eq!(b_calls.load(Ordering::Relaxed), 2);
    env.settings
        .patch(SettingsPatch {
            plugin_registries: Some(vec![urls[1].clone()]),
            ..Default::default()
        })
        .unwrap();
    let removed = env
        .plugins
        .fetch_marketplace_catalogue(RegistryRefresh::Cached)
        .unwrap();
    assert!(removed.entries.is_empty());
    assert_eq!(removed.repositories.len(), 1);
    assert_eq!(a_calls.load(Ordering::Relaxed), 2);
    assert_eq!(b_calls.load(Ordering::Relaxed), 2);
    assert!(env.plugins.list_plugins().unwrap().is_empty());
}

#[test]
fn marketplace_registry_etag_cache_and_sha256_verification() {
    let mut manifest = sample_js_manifest("zip-plugin", vec![], false);
    manifest.session_only = true;
    let zip_bytes = Arc::new(build_plugin_zip(
        &manifest,
        r#"globalThis.plugin = { search() { return { items: [] }; } };"#,
    ));
    let expected_sha = sha256_hex(&zip_bytes);

    let zip_srv = Arc::clone(&zip_bytes);
    let sha_for_reg = expected_sha.clone();
    let etag_hits = Arc::new(AtomicU64::new(0));
    let etag_hits_srv = Arc::clone(&etag_hits);
    let addr_holder: Arc<std::sync::Mutex<String>> = Arc::new(std::sync::Mutex::new(String::new()));
    let addr_srv = Arc::clone(&addr_holder);

    let server = spawn_test_server(move |target, headers, _body| {
        if target == "/registry.json" {
            if headers.get("if-none-match").map(String::as_str) == Some("\"v1-etag\"") {
                etag_hits_srv.fetch_add(1, Ordering::Relaxed);
                return (304, vec![], Vec::new());
            }
            let base = addr_srv.lock().unwrap().clone();
            let reg = serde_json::to_vec(&json!({
                "plugins": [{
                    "id": "zip-plugin",
                    "name": "Zip Plugin",
                    "description": "Test zip package",
                    "version": "0.1.0",
                    "runtime": "js",
                    "capabilities": ["search"],
                    "allowedDomains": [],
                    "allowLocalhost": false,
                    "sessionOnly": true,
                    "downloadUrl": format!("{base}/plugin.zip"),
                    "sha256": sha_for_reg
                }]
            }))
            .unwrap();
            return (200, vec![("ETag".into(), "\"v1-etag\"".into())], reg);
        }
        if target == "/plugin.zip" {
            return (200, vec![], (*zip_srv).clone());
        }
        (404, vec![], b"missing".to_vec())
    });
    *addr_holder.lock().unwrap() = server.base_url.clone();

    let env = TestEnv::new("marketplace");
    env.settings
        .patch(SettingsPatch {
            plugin_registries: Some(vec![format!("{}/registry.json", server.base_url)]),
            ..Default::default()
        })
        .unwrap();

    let first = env.plugins.fetch_marketplace().expect("fetch registry 1");
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].id, "zip-plugin");
    assert!(first[0].session_only);

    let second = env.plugins.fetch_marketplace().expect("fetch registry 2");
    assert_eq!(second.len(), 1);
    assert_eq!(etag_hits.load(Ordering::Relaxed), 1);

    let wrong_sha = env
        .plugins
        .install_from_url(&first[0].download_url, Some(&"0".repeat(64)));
    assert!(wrong_sha.is_err(), "expected sha256 mismatch to reject");

    let installed = env
        .plugins
        .install_from_url(&first[0].download_url, Some(&first[0].sha256))
        .expect("install verified zip");
    assert_eq!(installed.manifest.id, "zip-plugin");
    assert!(!installed.enabled);
    assert_eq!(env.plugins.list_plugins().unwrap().len(), 1);

    // A crash leftover (or live install staging dir) carries a full manifest but
    // must not appear as a duplicate plugin.
    let ghost = env.plugins.plugins_dir().join(".zip-backup-leftover");
    let installed_dir = env.plugins.plugins_dir().join("zip-plugin");
    fs::create_dir_all(&ghost).unwrap();
    for file in ["manifest.json", "index.js"] {
        if installed_dir.join(file).is_file() {
            fs::copy(installed_dir.join(file), ghost.join(file)).unwrap();
        }
    }
    assert_eq!(env.plugins.list_plugins().unwrap().len(), 1);
}

#[test]
fn reference_internet_radio_plugin_installs_and_works_offline() {
    let env = TestEnv::new("internet_radio");
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let radio_dir = repo_root.join("plugins").join("internet-radio");
    assert!(radio_dir.join("manifest.json").is_file());

    let info = env
        .plugins
        .install_from_dir(&radio_dir)
        .expect("install internet-radio plugin");
    assert_eq!(info.manifest.id, "internet-radio");

    let search = env
        .plugins
        .search("internet-radio", "somafm", "track", 1)
        .expect("search preset radio");
    let Some(PluginSearchItem::Track(station)) = search.items.first() else {
        panic!("expected preset track");
    };
    assert_eq!(station.remote_id, "somafm-groovesalad");

    let stream = env
        .plugins
        .resolve_stream("internet-radio", &station.remote_id, None)
        .expect("resolve radio stream");
    assert!(stream.url.starts_with("https://"));
}

#[test]
fn downloader_streams_tags_indexes_and_reuses_existing_track() {
    use crate::db::Indexer;
    use crate::jobs::{JobManager, JobState};
    use lofty::prelude::*;

    let wav = Arc::new(build_wav_bytes(44_100, 2, 0.5));
    let wav_srv = Arc::clone(&wav);
    let png = Arc::new({
        let mut encoded = Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(8, 8, image::Rgba([196, 42, 58, 255]))
            .write_to(&mut encoded, image::ImageFormat::Png)
            .expect("encode cover png");
        encoded.into_inner()
    });
    let png_srv = Arc::clone(&png);
    let server = spawn_test_server(move |target, headers, _body| {
        if target == "/dl/song.wav" {
            if headers.get("x-dl-token").map(String::as_str) != Some("dl-secret") {
                return (401, vec![], b"unauthorized".to_vec());
            }
            return (
                200,
                vec![("Content-Type".into(), "audio/wav".into())],
                (*wav_srv).clone(),
            );
        }
        if target == "/dl/cover.png" {
            // Artwork is a public presentation URL: stream auth headers must
            // not be attached, and the fixture rejects them if they are.
            if headers.contains_key("x-dl-token") {
                return (403, vec![], b"unexpected credentials".to_vec());
            }
            return (
                200,
                vec![("Content-Type".into(), "image/png".into())],
                (*png_srv).clone(),
            );
        }
        (404, vec![], b"missing".to_vec())
    });

    let env = TestEnv::new("downloader");
    let src = env.root.join("src_dl");
    let mut manifest = sample_js_manifest("dl-plugin", vec![], true);
    manifest.capabilities = vec![PluginCapability::Download];
    manifest.endpoint = Some(server.base_url.clone());
    let script = r#"
        globalThis.plugin = {
            resolveStream() {
                return {
                    url: ciacco.config.get("baseUrl") + "/dl/song.wav",
                    headers: { "X-DL-Token": ciacco.config.get("apiToken") },
                    mime: "audio/wav"
                };
            }
        };
    "#;
    write_test_plugin(&src, &manifest, script);
    env.plugins.install_from_dir(&src).unwrap();
    env.plugins
        .set_config(
            "dl-plugin",
            json!({ "baseUrl": server.base_url, "apiToken": "dl-secret" }),
            Some(true),
        )
        .unwrap();

    let jobs = JobManager::new();
    let indexer = Indexer::new();
    let track = super::PluginTrack {
        remote_id: "track-42".into(),
        title: "Midnight Download".into(),
        artists: vec!["Ciacco Band".into()],
        album: "Offline Nights".into(),
        duration_ms: 500,
        artwork_url: Some(format!("{}/dl/cover.png", server.base_url)),
        ..Default::default()
    };

    let first = super::downloader::download_plugin_track(
        &env.plugins,
        &env.db,
        &indexer,
        &jobs,
        &env.paths.downloads_dir(),
        "dl-plugin",
        &track,
        None,
    )
    .expect("download track");

    assert!(!first.reused_existing);
    assert_eq!(first.bytes_written as usize, wav.len());
    assert!(Path::new(&first.local_path).is_file());
    assert!(first.local_track_id.is_some());
    let job_id = first.job_id.expect("download job id");
    assert_eq!(jobs.get(&job_id).unwrap().state, JobState::Done);

    let mapped = env
        .db
        .get_plugin_track_map("plugin://dl-plugin/track-42")
        .unwrap()
        .expect("PluginTrackMap row created");
    assert_eq!(mapped.local_track_id, first.local_track_id);

    let indexed = env
        .db
        .get_track_by_id(first.local_track_id.unwrap())
        .unwrap()
        .expect("indexed local track");
    assert_eq!(Path::new(&indexed.path), Path::new(&first.local_path));
    assert_eq!(indexed.title, "Midnight Download");
    assert_eq!(indexed.artists, vec!["Ciacco Band"]);
    assert_eq!(indexed.album_title, "Offline Nights");
    let artwork_id = indexed
        .artwork_id
        .as_deref()
        .expect("cover extracted from the downloaded audio");
    let cover_path = env
        .db
        .resolve_cover_art_path(Some(artwork_id))
        .expect("resolved cover art path");
    assert!(Path::new(&cover_path).is_file());
    let tagged = lofty::probe::Probe::open(&first.local_path)
        .unwrap()
        .read()
        .unwrap();
    let pictures = tagged
        .primary_tag()
        .map(|tag| tag.pictures().len())
        .unwrap_or(0);
    assert_eq!(pictures, 1, "downloaded file embeds its front cover");

    let no_art_track = super::PluginTrack {
        remote_id: "track-43".into(),
        title: "No Cover Download".into(),
        artists: vec!["Ciacco Band".into()],
        album: "Different Album".into(),
        duration_ms: 500,
        // Different loopback port is a different origin: catalog_artwork drops it.
        artwork_url: Some("http://127.0.0.1:9/cover.png".into()),
        ..Default::default()
    };
    let no_art = super::downloader::download_plugin_track(
        &env.plugins,
        &env.db,
        &indexer,
        &jobs,
        &env.paths.downloads_dir(),
        "dl-plugin",
        &no_art_track,
        None,
    )
    .expect("download without artwork");
    let no_art_indexed = env
        .db
        .get_track_by_id(no_art.local_track_id.unwrap())
        .unwrap()
        .expect("indexed no-art track");
    assert!(no_art_indexed.artwork_id.is_none());
    assert_eq!(
        lofty::probe::Probe::open(&no_art.local_path)
            .unwrap()
            .read()
            .unwrap()
            .primary_tag()
            .map(|tag| tag.pictures().len())
            .unwrap_or(0),
        0
    );

    let second = super::downloader::download_plugin_track(
        &env.plugins,
        &env.db,
        &indexer,
        &jobs,
        &env.paths.downloads_dir(),
        "dl-plugin",
        &track,
        None,
    )
    .expect("reuse downloaded track");
    assert!(second.reused_existing);
    assert_eq!(second.local_track_id, first.local_track_id);
    assert!(second.job_id.is_none());
}

#[test]
fn downloader_album_deduplicates_tracks_and_reuses_offline_copies() {
    use crate::db::Indexer;
    use crate::jobs::{JobManager, JobState};

    let wav = Arc::new(build_wav_bytes(44_100, 1, 0.2));
    let wav_srv = Arc::clone(&wav);
    let server = spawn_test_server(move |target, _headers, _body| {
        if target == "/dl/one.wav" || target == "/dl/two.wav" {
            return (
                200,
                vec![("Content-Type".into(), "audio/wav".into())],
                (*wav_srv).clone(),
            );
        }
        (404, vec![], b"missing".to_vec())
    });

    let env = TestEnv::new("album_downloader");
    let src = env.root.join("src_album_dl");
    let mut manifest = sample_js_manifest("album-dl", vec![], true);
    manifest.capabilities = vec![PluginCapability::Search, PluginCapability::Download];
    manifest.endpoint = Some(server.base_url.clone());
    let script = r#"
        globalThis.plugin = {
            getAlbum(remoteId) {
                return {
                    album: { remoteId, title: "Offline Album", artists: ["Ciacco Band"] },
                    incomplete: remoteId === "partial",
                    tracks: [
                        { remoteId: "one", title: "One", artists: ["Ciacco Band"],
                          album: "Offline Album", durationMs: 200 },
                        { remoteId: "two", title: "Two", artists: ["Ciacco Band"],
                          album: "Offline Album", durationMs: 200 },
                        { remoteId: "one", title: "Duplicate", artists: ["Ciacco Band"],
                          album: "Offline Album", durationMs: 200 }
                    ]
                };
            },
            resolveStream(remoteId) {
                return {
                    url: ciacco.config.get("baseUrl") + "/dl/" + remoteId + ".wav",
                    mime: "audio/wav"
                };
            }
        };
    "#;
    write_test_plugin(&src, &manifest, script);
    env.plugins.install_from_dir(&src).unwrap();
    env.plugins
        .set_config(
            "album-dl",
            json!({ "baseUrl": server.base_url }),
            Some(true),
        )
        .unwrap();

    let jobs = JobManager::new();
    let indexer = Indexer::new();
    let partial = super::downloader::download_plugin_album(
        &env.plugins,
        &env.db,
        &indexer,
        &jobs,
        &env.paths.downloads_dir(),
        "album-dl",
        "partial",
        None,
    );
    assert!(matches!(
        partial,
        Err(crate::contracts::CoreError::Conflict(_))
    ));
    assert!(env.db.saved_plugin_track_ids().unwrap().is_empty());
    let first = super::downloader::download_plugin_album(
        &env.plugins,
        &env.db,
        &indexer,
        &jobs,
        &env.paths.downloads_dir(),
        "album-dl",
        "album-1",
        None,
    )
    .expect("download album");
    assert_eq!(first.album_title, "Offline Album");
    assert_eq!(first.requested, 2, "duplicate remote ids are ignored");
    assert_eq!(first.downloaded, 2);
    assert_eq!(first.reused, 0);
    assert_eq!(first.failed, 0);
    assert!(!first.cancelled);
    let job_id = first.job_id.expect("album job id");
    assert_eq!(jobs.get(&job_id).unwrap().state, JobState::Done);
    for remote in ["one", "two"] {
        let mapped = env
            .db
            .get_plugin_track_map(&format!("plugin://album-dl/{remote}"))
            .unwrap()
            .expect("track mapped");
        let local_id = mapped.local_track_id.expect("local track id");
        let local = env.db.get_track_by_id(local_id).unwrap().unwrap();
        assert_eq!(local.album_title, "Offline Album");
        assert!(Path::new(&local.path).is_file());
    }

    let second = super::downloader::download_plugin_album(
        &env.plugins,
        &env.db,
        &indexer,
        &jobs,
        &env.paths.downloads_dir(),
        "album-dl",
        "album-1",
        None,
    )
    .expect("reuse album");
    assert_eq!(second.downloaded, 0);
    assert_eq!(second.reused, 2);
    assert_eq!(second.failed, 0);
    assert_eq!(
        jobs.get(&second.job_id.unwrap()).unwrap().state,
        JobState::Done
    );
}

#[test]
fn importer_deduplicates_local_tracks_preserves_plugin_uris_and_marks_likes() {
    use crate::db::{playlists, Indexer};

    let env = TestEnv::new("importer");
    let local_dir = env.root.join("local_music");
    fs::create_dir_all(&local_dir).unwrap();
    let local_wav = local_dir.join("Existing Song.wav");
    fs::write(&local_wav, build_wav_bytes(44_100, 2, 1.0)).unwrap();

    // Tag the WAV cleanly via lofty if supported OR ensure Track title/artist match in DB.
    env.db.add_folder(&local_dir.to_string_lossy()).unwrap();
    Indexer::new().index_all_sync(&env.db).unwrap();
    let local_tracks = env.db.get_tracks(None).unwrap();
    assert_eq!(local_tracks.len(), 1);
    let local_track = &local_tracks[0];
    // Force known title + artist in SQLite so matching doesn't depend on RIFF tag write support.
    {
        let conn = env.db.lock_conn().unwrap();
        conn.execute(
            "UPDATE Track SET TrackTitle = ?1, Artists = ?2, Duration = 1000 WHERE TrackID = ?3",
            rusqlite::params!["Existing Song", ";Local Artist;", local_track.id],
        )
        .unwrap();
    }

    let src = env.root.join("src_import");
    let mut manifest = sample_js_manifest("import-plugin", vec![], false);
    manifest.capabilities = vec![
        PluginCapability::ImportPlaylists,
        PluginCapability::ImportLikes,
        PluginCapability::ImportSubscriptions,
    ];
    let script = r#"
        globalThis.plugin = {
            getPlaylist(id) {
                return {
                    playlist: { remoteId: id, title: "My Imported Mix", trackCount: 2 },
                    incomplete: true,
                    tracks: [
                        {
                            remoteId: "r-local",
                            title: "existing song",
                            artists: ["Local Artist"],
                            album: "Album A",
                            durationMs: 1200
                        },
                        {
                            remoteId: "r-remote",
                            title: "Cloud Only Track",
                            artists: ["Remote Band"],
                            album: "Cloud EP",
                            durationMs: 180000
                        }
                    ]
                };
            },
            getLikes(page) {
                if (page === 2) throw new Error("network down");
                return {
                    tracks: page === 0 ? [
                        {
                            remoteId: "r-local",
                            title: "Existing Song",
                            artists: ["Local Artist"],
                            album: "Album A",
                            durationMs: 1000
                        },
                        {
                            remoteId: "r-cloud-like",
                            title: "Favorite Cloud Song",
                            artists: ["Sky Artist"],
                            album: "Sky",
                            durationMs: 210000
                        }
                    ] : [
                        {
                            remoteId: "r-cloud-later",
                            title: "Later Page Song",
                            artists: ["Sky Artist"],
                            album: "Sky",
                            durationMs: 200000
                        }
                    ],
                    nextPage: page === 0 ? 1 : (page === 1 ? 2 : null)
                };
            },
            getSubscriptions(page) {
                if (page === 2) throw new Error("subscriptions offline");
                return {
                    artists: page === 0 ? [
                        { remoteId: "saved-artist-1", name: "Saved One" },
                        { remoteId: "saved-artist-1", name: "Saved One" }
                    ] : [],
                    tracks: page === 0 ? [
                        {
                            remoteId: "r-local",
                            title: "Existing Song",
                            artists: ["Local Artist"],
                            album: "Album A",
                            durationMs: 1000
                        },
                        {
                            remoteId: "r-sub-cloud",
                            title: "Channel Update",
                            artists: ["Creator"],
                            album: "",
                            durationMs: 190000
                        }
                    ] : page === 1 ? [
                        {
                            remoteId: "r-sub-later",
                            title: "Next Feed Track",
                            artists: ["Creator"],
                            album: "",
                            durationMs: 180000
                        },
                        {
                            remoteId: "r-sub-cloud",
                            title: "Channel Update",
                            artists: ["Creator"],
                            album: "",
                            durationMs: 190000
                        }
                    ] : [],
                    nextPage: page === 0 ? 1 : (page === 1 ? 2 : null)
                };
            }
        };
    "#;
    write_test_plugin(&src, &manifest, script);
    env.plugins.install_from_dir(&src).unwrap();

    let pl_report =
        super::importer::import_playlist(&env.plugins, &env.db, "import-plugin", "pl-1", None)
            .expect("import playlist");
    assert_eq!(pl_report.playlist_name, "My Imported Mix");
    assert_eq!(pl_report.total_tracks, 2);
    assert_eq!(pl_report.matched_local, 1);
    assert_eq!(pl_report.remote_only, 1);
    assert_eq!(
        pl_report.missing_uris,
        vec!["plugin://import-plugin/r-remote".to_string()]
    );
    assert!(pl_report.incomplete);

    let m3u_entries = playlists::read_playlist_entries(Path::new(&pl_report.playlist_path))
        .expect("read imported m3u8");
    assert_eq!(m3u_entries.len(), 2);
    assert_eq!(Path::new(&m3u_entries[0]), local_wav.as_path());
    assert_eq!(m3u_entries[1], "plugin://import-plugin/r-remote");

    let likes_report = super::importer::import_likes(&env.plugins, &env.db, "import-plugin", 0)
        .expect("import likes");
    assert_eq!(likes_report.total_tracks, 2);
    assert_eq!(likes_report.loved_local, 1);
    assert_eq!(likes_report.remote_only, 1);
    assert_eq!(likes_report.next_page, Some(1));
    assert!(!likes_report.incomplete);

    let all_likes = super::importer::import_all_likes(&env.plugins, &env.db, "import-plugin")
        .expect("import every likes page");
    assert_eq!(all_likes.total_tracks, 3);
    assert_eq!(all_likes.loved_local, 1);
    assert_eq!(all_likes.remote_only, 2);
    assert_eq!(all_likes.next_page, Some(2));
    assert!(all_likes.incomplete);
    assert!(env
        .db
        .get_plugin_track_map("plugin://import-plugin/r-cloud-later")
        .unwrap()
        .is_some());

    let subscriptions =
        super::importer::import_subscriptions(&env.plugins, &env.db, "import-plugin", 0)
            .expect("import subscriptions page");
    assert_eq!(subscriptions.artist_count, 1);
    assert_eq!(subscriptions.total_tracks, 2);
    assert_eq!(subscriptions.matched_local, 1);
    assert_eq!(subscriptions.remote_only, 1);
    assert_eq!(subscriptions.next_page, Some(1));
    assert!(!subscriptions.incomplete);
    let subscription_entries =
        playlists::read_playlist_entries(Path::new(&subscriptions.playlist_path))
            .expect("read subscriptions m3u8");
    assert_eq!(subscription_entries.len(), 2);
    assert_eq!(Path::new(&subscription_entries[0]), local_wav.as_path());
    assert_eq!(
        subscription_entries[1],
        "plugin://import-plugin/r-sub-cloud"
    );

    let all_subscriptions =
        super::importer::import_all_subscriptions(&env.plugins, &env.db, "import-plugin")
            .expect("import every subscriptions page");
    assert_eq!(all_subscriptions.artist_count, 1);
    assert_eq!(all_subscriptions.total_tracks, 3);
    assert_eq!(all_subscriptions.matched_local, 1);
    assert_eq!(all_subscriptions.remote_only, 2);
    assert_eq!(all_subscriptions.next_page, Some(2));
    assert!(all_subscriptions.incomplete);

    let refreshed_local = env.db.get_track_by_id(local_track.id).unwrap().unwrap();
    assert_eq!(refreshed_local.love, 1);

    let cached_cloud = env
        .db
        .get_plugin_track_map("plugin://import-plugin/r-cloud-like")
        .unwrap()
        .expect("remote like cached");
    assert!(cached_cloud.local_track_id.is_none());
    assert_eq!(cached_cloud.title, "Favorite Cloud Song");
}

#[test]
fn js_provider_returns_artist_detail_and_artist_search_items() {
    let env = TestEnv::new("artist_detail");
    let src = env.root.join("src_artist");
    let mut manifest = sample_js_manifest("artist-plugin", vec![], true);
    manifest.capabilities = vec![PluginCapability::Search];
    let script = r#"
        globalThis.plugin = {
            getArtist(id) {
                return {
                    artist: {
                        remoteId: id,
                        name: "Bridge Artist",
                        artworkUrl: "https://example.com/artist.jpg",
                        subscriberCount: 1234
                    },
                    description: "A test artist",
                    tracks: [
                        {
                            remoteId: "artist-track",
                            title: "Top Song",
                            artists: ["Bridge Artist"],
                            album: "Debut",
                            durationMs: 180000
                        }
                    ],
                    albums: [
                        { remoteId: "artist-album", title: "Debut", artists: ["Bridge Artist"] }
                    ],
                    playlists: [],
                    similarArtists: [],
                    radioId: "radio-artist-1"
                };
            }
        };
    "#;
    write_test_plugin(&src, &manifest, script);
    env.plugins.install_from_dir(&src).unwrap();

    let detail = env
        .plugins
        .get_artist("artist-plugin", "artist-1")
        .expect("artist detail");
    assert_eq!(detail.artist.remote_id, "artist-1");
    assert_eq!(detail.artist.name, "Bridge Artist");
    assert_eq!(detail.artist.subscriber_count, Some(1234));
    assert_eq!(detail.tracks.len(), 1);
    assert_eq!(detail.albums.len(), 1);
    assert_eq!(detail.radio_id.as_deref(), Some("radio-artist-1"));

    // The bridge returns this shape from `kind=artist`; the host must not drop it.
    let search: PluginSearchResult = serde_json::from_value(json!({
        "items": [{
            "kind": "artist",
            "remoteId": "artist-1",
            "name": "Bridge Artist",
            "artworkUrl": "https://example.com/artist.jpg",
            "subscriberCount": 1234
        }],
        "nextPage": null
    }))
    .expect("artist search payload");
    assert!(matches!(
        search.items.first(),
        Some(PluginSearchItem::Artist(artist))
            if artist.remote_id == "artist-1" && artist.subscriber_count == Some(1234)
    ));
}

#[test]
fn player_prefers_local_download_for_plugin_uri_and_resolves_remote() {
    use crate::audio::AudioEngine;
    use crate::db::{Indexer, PluginTrackMapRow};
    use crate::models::Track;
    use crate::player::Player;

    let env = TestEnv::new("player_plugin");
    let src = env.root.join("src_player");
    let mut manifest = sample_js_manifest("player-plugin", vec![], true);
    manifest.capabilities = vec![PluginCapability::Stream];
    let script = r#"
        globalThis.plugin = {
            resolveStream(remoteId, quality) {
                if (remoteId !== "song-1" || quality !== null) {
                    throw new Error("unexpected id");
                }
                return {
                    url: "http://127.0.0.1:9/stream.wav",
                    headers: { "X-Test": "1" },
                    mime: "audio/wav",
                    bitrate: 128,
                    source: "YouTube Music (coincidencia)"
                };
            }
        };
    "#;
    write_test_plugin(&src, &manifest, script);
    let plugins = Arc::new(PluginManager::new(
        env.paths.plugins_dir(),
        env.paths.plugin_registry_cache_dir(),
        Arc::clone(&env.db),
        Arc::clone(&env.settings),
    ));
    plugins.install_from_dir(&src).unwrap();

    let sink: Arc<dyn crate::contracts::EventSink> = Arc::new(NullEventSink);
    let audio = Arc::new(AudioEngine::new_with_options(Arc::clone(&sink), false));
    let player = Player::new(
        audio,
        Arc::clone(&env.db),
        Arc::clone(&env.settings),
        sink,
        env.paths.clone(),
    );
    player.set_plugins(Arc::clone(&plugins));

    let remote_track = Track {
        id: 0,
        path: "plugin://player-plugin/song-1".into(),
        title: "Remote Song".into(),
        artists: vec!["Plugin".into()],
        duration_ms: 2000,
        ..Track::default()
    };
    let snap = player
        .play_queue(vec![remote_track.clone()], 0)
        .expect("headless player resolves plugin:// URI");
    assert!(snap.playing);
    assert_eq!(snap.stream_bitrate, Some(128));
    assert_eq!(snap.stream_mime.as_deref(), Some("audio/wav"));
    assert_eq!(
        snap.stream_source.as_deref(),
        Some("YouTube Music (coincidencia)")
    );

    // Unknown URI rejects cleanly via PluginProvider error instead of passing raw plugin:// to Symphonia.
    let bad_track = Track {
        path: "plugin://player-plugin/missing".into(),
        ..remote_track.clone()
    };
    assert!(player.play_queue(vec![bad_track], 0).is_err());

    // Map plugin URI to an actual indexed local WAV, disable the plugin, and verify local fallback still plays.
    let local_dir = env.root.join("offline");
    fs::create_dir_all(&local_dir).unwrap();
    let local_wav = local_dir.join("song-1.wav");
    fs::write(&local_wav, build_wav_bytes(44_100, 2, 0.5)).unwrap();
    env.db.add_folder(&local_dir.to_string_lossy()).unwrap();
    Indexer::new().index_all_sync(&env.db).unwrap();
    let local_row = env.db.get_tracks(None).unwrap().pop().unwrap();
    env.db
        .record_plugin_download(
            &PluginTrackMapRow {
                plugin_uri: "plugin://player-plugin/song-1".into(),
                local_track_id: Some(local_row.id),
                title: local_row.title.clone(),
                artist: local_row.artists.join(", "),
                album: local_row.album_title.clone(),
                duration_ms: local_row.duration_ms,
                artwork_url: None,
                mime_type: String::new(),
                bitrate: 0,
                lossless: false,
                updated_at: 0,
            },
            &local_row.path,
        )
        .unwrap();
    plugins.set_enabled("player-plugin", false).unwrap();

    let local_snap = player
        .play_queue(vec![remote_track], 0)
        .expect("disabled plugin falls back to local downloaded copy");
    assert!(local_snap.playing);
    assert_eq!(local_snap.stream_bitrate, None);
    assert_eq!(local_snap.stream_mime, None);
}

#[test]
fn player_requests_lossless_quality_for_lossless_plugin() {
    use crate::audio::AudioEngine;
    use crate::models::Track;
    use crate::player::Player;

    let env = TestEnv::new("player_plugin_lossless");
    let src = env.root.join("src_lossless");
    let mut manifest = sample_js_manifest("lossless-plugin", vec![], true);
    manifest.capabilities = vec![PluginCapability::Stream];
    manifest.lossless = true;
    let script = r#"
        globalThis.plugin = {
            resolveStream(remoteId, quality) {
                if (remoteId !== "song-1" || quality !== "lossless") {
                    throw new Error("expected lossless quality");
                }
                return {
                    url: "http://127.0.0.1:9/stream.flac",
                    headers: { "X-Test": "lossless" },
                    mime: "audio/flac",
                    bitrate: 900
                };
            }
        };
    "#;
    write_test_plugin(&src, &manifest, script);
    let plugins = Arc::new(PluginManager::new(
        env.paths.plugins_dir(),
        env.paths.plugin_registry_cache_dir(),
        Arc::clone(&env.db),
        Arc::clone(&env.settings),
    ));
    plugins.install_from_dir(&src).unwrap();

    let sink: Arc<dyn crate::contracts::EventSink> = Arc::new(NullEventSink);
    let audio = Arc::new(AudioEngine::new_with_options(Arc::clone(&sink), false));
    let player = Player::new(
        audio,
        Arc::clone(&env.db),
        Arc::clone(&env.settings),
        sink,
        env.paths.clone(),
    );
    player.set_plugins(Arc::clone(&plugins));

    let remote_track = Track {
        id: 0,
        path: "plugin://lossless-plugin/song-1".into(),
        title: "Lossless Song".into(),
        artists: vec!["Plugin".into()],
        duration_ms: 2000,
        ..Track::default()
    };
    let snap = player
        .play_queue(vec![remote_track], 0)
        .expect("lossless plugin resolves requested quality");
    assert!(snap.playing);
    assert_eq!(snap.stream_bitrate, Some(900));
    assert_eq!(snap.stream_mime.as_deref(), Some("audio/flac"));
}

#[test]
fn player_prefetches_next_remote_track_without_gapless_or_switching() {
    use crate::audio::AudioEngine;
    use crate::models::Track;
    use crate::player::Player;

    let env = TestEnv::new("player_remote_prefetch");
    let wav = build_wav_bytes(44_100, 2, 3.0);
    let second_requests = Arc::new(AtomicU64::new(0));
    let observed = Arc::clone(&second_requests);
    let served_wav = wav.clone();
    let server = spawn_test_server(move |target, headers, _| {
        if target == "/song-2" {
            observed.fetch_add(1, Ordering::Relaxed);
        }
        let ranged = headers
            .get("range")
            .and_then(|value| value.strip_prefix("bytes="))
            .and_then(|value| value.split_once('-'))
            .map(|(start, end)| {
                let start = start
                    .parse::<usize>()
                    .unwrap_or(0)
                    .min(served_wav.len() - 1);
                let end = end
                    .parse::<usize>()
                    .unwrap_or(served_wav.len() - 1)
                    .min(served_wav.len() - 1);
                (start, end.max(start))
            });
        let (start, end) = ranged.unwrap_or((0, served_wav.len() - 1));
        let mut response_headers = vec![
            ("Content-Type".to_string(), "audio/wav".to_string()),
            ("Accept-Ranges".to_string(), "bytes".to_string()),
        ];
        if ranged.is_some() {
            response_headers.push((
                "Content-Range".to_string(),
                format!("bytes {start}-{end}/{}", served_wav.len()),
            ));
        }
        (
            if ranged.is_some() { 206 } else { 200 },
            response_headers,
            served_wav[start..=end].to_vec(),
        )
    });

    let src = env.root.join("src_prefetch");
    let mut manifest = sample_js_manifest("prefetch-plugin", vec![], true);
    manifest.capabilities = vec![PluginCapability::Stream];
    let script = r#"
        globalThis.plugin = {
            resolveStream(remoteId) {
                const base = ciacco.config.get("baseUrl");
                return {
                    url: base + "/" + remoteId,
                    mime: "audio/wav",
                    bitrate: 1411
                };
            }
        };
    "#;
    write_test_plugin(&src, &manifest, script);
    let plugins = Arc::new(PluginManager::new(
        env.paths.plugins_dir(),
        env.paths.plugin_registry_cache_dir(),
        Arc::clone(&env.db),
        Arc::clone(&env.settings),
    ));
    plugins.install_from_dir(&src).unwrap();
    plugins
        .set_config(
            "prefetch-plugin",
            json!({ "baseUrl": server.base_url }),
            Some(true),
        )
        .unwrap();
    env.settings
        .patch(SettingsPatch {
            gapless_playback: Some(false),
            crossfade_ms: Some(0),
            ..Default::default()
        })
        .unwrap();

    let sink: Arc<dyn crate::contracts::EventSink> = Arc::new(NullEventSink);
    let audio = Arc::new(AudioEngine::new_with_options(Arc::clone(&sink), false));
    let player = Player::new(
        audio,
        Arc::clone(&env.db),
        Arc::clone(&env.settings),
        sink,
        env.paths.clone(),
    );
    player.set_plugins(Arc::clone(&plugins));

    let first = Track {
        path: "plugin://prefetch-plugin/song-1".into(),
        title: "First Remote".into(),
        duration_ms: 180_000,
        ..Track::default()
    };
    let second = Track {
        path: "plugin://prefetch-plugin/song-2".into(),
        title: "Second Remote".into(),
        duration_ms: 180_000,
        ..Track::default()
    };
    let snapshot = player.play_queue(vec![first, second], 0).unwrap();
    assert!(snapshot.playing);
    assert_eq!(snapshot.queue_index, 0);

    let deadline = std::time::Instant::now() + Duration::from_secs(4);
    while second_requests.load(Ordering::Relaxed) == 0 && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(
        second_requests.load(Ordering::Relaxed) > 0,
        "the next remote track should be warmed in the background"
    );
    assert_eq!(
        player.snapshot().queue_index,
        0,
        "prefetch must not switch the current track"
    );
}

#[test]
fn transactional_plugin_play_prepares_media_once_and_preserves_the_local_session() {
    use std::sync::Mutex;
    use std::time::Duration;

    use crate::audio::AudioEngine;
    use crate::contracts::{CoreError, PlayerCommand};
    use crate::db::Indexer;
    use crate::models::Track;
    use crate::player::Player;
    use crate::plugins::PluginCapability;

    let env = TestEnv::new("transactional_play");
    let paths = env.paths.clone();
    let plugins = Arc::new(PluginManager::new(
        paths.plugins_dir(),
        paths.plugin_registry_cache_dir(),
        Arc::clone(&env.db),
        Arc::clone(&env.settings),
    ));
    let sink: Arc<dyn crate::contracts::EventSink> = Arc::new(NullEventSink);
    let audio = Arc::new(AudioEngine::new_with_options(Arc::clone(&sink), false));
    let player = Player::new(
        Arc::clone(&audio),
        Arc::clone(&env.db),
        Arc::clone(&env.settings),
        sink,
        paths.clone(),
    );
    player.set_plugins(Arc::clone(&plugins));
    let local_dir = env.root.join("local");
    fs::create_dir_all(&local_dir).unwrap();
    fs::write(local_dir.join("one.wav"), build_wav_bytes(8_000, 1, 3.0)).unwrap();
    fs::write(local_dir.join("two.wav"), build_wav_bytes(8_000, 1, 4.0)).unwrap();
    env.db.add_folder(&local_dir.to_string_lossy()).unwrap();
    Indexer::new().index_all_sync(&env.db).unwrap();
    let tracks = env.db.get_tracks(None).unwrap();
    assert_eq!(tracks.len(), 2);
    player
        .play_queue(
            vec![tracks[0].clone(), tracks[1].clone(), tracks[0].clone()],
            2,
        )
        .unwrap();
    player.dispatch(PlayerCommand::Pause).unwrap();
    player
        .dispatch(PlayerCommand::Seek { position_ms: 1234 })
        .unwrap();
    let old_queue = player.queue();
    let old_session = fs::read(paths.session_path()).unwrap();
    let old_epoch = audio.transport_epoch();
    let remote = |provider, id| Track {
        path: super::format_plugin_uri(provider, id),
        title: "Fixture provider".into(),
        ..Track::default()
    };
    assert!(player
        .begin_plugin_play(remote("missing-provider", "test"))
        .unwrap()
        .finish()
        .is_err());
    assert_eq!(player.queue(), old_queue);
    assert_eq!(audio.transport_epoch(), old_epoch);
    assert_eq!(fs::read(paths.session_path()).unwrap(), old_session);

    let resolve_count = Arc::new(AtomicU64::new(0));
    let server_resolves = Arc::clone(&resolve_count);
    let open_count = Arc::new(AtomicU64::new(0));
    let server_open = Arc::clone(&open_count);
    let (wait_entered, at_media) = mpsc::sync_channel(1);
    let (release, wait_release) = mpsc::sync_channel(1);
    let wait_release = Mutex::new(wait_release);
    let wav = build_wav_bytes(8_000, 1, 2.0);
    let server = spawn_test_server(move |target, headers, body| {
        if target == "/v1/streams/resolve" {
            server_resolves.fetch_add(1, Ordering::Relaxed);
            let req: serde_json::Value = serde_json::from_slice(&body).unwrap();
            let file = match req["remoteId"].as_str() {
                Some("invalid") => "invalid.wav",
                Some("slow") => "slow.wav",
                _ => "good.wav",
            };
            let response = json!({ "url": format!("http://{}/{}", headers["host"], file), "mime": "audio/wav" });
            return (200, vec![], serde_json::to_vec(&response).unwrap());
        }
        server_open.fetch_add(1, Ordering::Relaxed);
        if target == "/invalid.wav" {
            return (200, vec![], b"no audio in this fixture".to_vec());
        }
        if target == "/slow.wav" {
            wait_entered.send(()).unwrap();
            wait_release
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(4))
                .unwrap();
        }
        (
            200,
            vec![("Content-Type".into(), "audio/wav".into())],
            wav.clone(),
        )
    });
    let src = env.root.join("http_fixture");
    let mut manifest = sample_js_manifest("transactional-fixture", vec![], true);
    manifest.runtime = PluginRuntimeKind::Http;
    manifest.entry.clear();
    manifest.endpoint = Some(server.base_url.clone());
    manifest.capabilities = vec![PluginCapability::Stream];
    write_test_plugin(&src, &manifest, "");
    plugins.install_from_dir(&src).unwrap();
    let abandoned = player
        .begin_plugin_play(remote("transactional-fixture", "good"))
        .unwrap();
    assert!(abandoned.cancellation().cancel());
    assert!(
        matches!(abandoned.finish(), Err(CoreError::Conflict(message)) if message.contains("canceló"))
    );
    assert_eq!(resolve_count.load(Ordering::Relaxed), 0);
    let provider = "transactional-fixture";
    let rows = vec![
        remote(provider, "slow"),
        remote(provider, "invalid"),
        remote(provider, "good"),
    ];
    assert!(player
        .begin_plugin_queue(rows, 1)
        .unwrap()
        .finish()
        .is_err());
    let still_local = player.snapshot();
    assert!(still_local.paused && !still_local.playing);
    assert_eq!(still_local.position_ms, 1234);
    assert_eq!(still_local.queue_index, 2);
    assert_eq!(player.queue(), old_queue);
    assert_eq!(audio.transport_epoch(), old_epoch);
    assert_eq!(fs::read(paths.session_path()).unwrap(), old_session);

    let slow = player
        .begin_plugin_play(remote("transactional-fixture", "slow"))
        .unwrap();
    let waiting = std::thread::spawn(move || slow.finish());
    at_media.recv_timeout(Duration::from_secs(4)).unwrap();
    player
        .dispatch(PlayerCommand::Seek { position_ms: 2345 })
        .unwrap();
    let latest_session = fs::read(paths.session_path()).unwrap();
    let newest = player
        .begin_plugin_queue(
            vec![
                remote(provider, "good-alt"),
                remote(provider, "good"),
                remote(provider, "good-alt"),
            ],
            1,
        )
        .unwrap();
    release.send(()).unwrap();
    assert!(matches!(
        waiting.join().unwrap(),
        Err(CoreError::Conflict(_))
    ));
    assert_eq!(player.queue(), old_queue);
    assert_eq!(player.snapshot().position_ms, 2345);
    assert_eq!(fs::read(paths.session_path()).unwrap(), latest_session);

    let late_cancel = newest.cancellation();
    let success = newest.finish().unwrap();
    assert!(!late_cancel.cancel());
    assert!(success.playing && !success.paused);
    assert_eq!(success.queue_len, 3);
    assert_eq!(success.queue_index, 1);
    let source_queue = player.queue();
    assert_eq!(source_queue[1].path, "plugin://transactional-fixture/good");
    assert_eq!(source_queue[0].path, source_queue[2].path);
    assert_ne!(source_queue[0].entry_id, source_queue[2].entry_id);
    assert_eq!(resolve_count.load(Ordering::Relaxed), 3);
    assert_eq!(open_count.load(Ordering::Relaxed), 3);
    let persisted = fs::read_to_string(paths.session_path()).unwrap();
    assert!(persisted.contains("plugin://transactional-fixture/good"));
    assert!(!persisted.contains(&server.base_url));

    let active_remote = player.queue();
    let pending = player
        .begin_plugin_play(remote("transactional-fixture", "slow"))
        .unwrap();
    let cancellation = pending.cancellation();
    let waiting = std::thread::spawn(move || pending.finish());
    at_media.recv_timeout(Duration::from_secs(4)).unwrap();
    assert!(cancellation.cancel());
    release.send(()).unwrap();
    assert!(
        matches!(waiting.join().unwrap(), Err(CoreError::Conflict(message)) if message.contains("canceló"))
    );
    assert_eq!(player.queue(), active_remote);
    assert_eq!(fs::read_to_string(paths.session_path()).unwrap(), persisted);

    assert!(player
        .begin_plugin_queue_index(0, &active_remote[2].entry_id)
        .is_err());
    assert_eq!(player.queue(), active_remote);

    // Removing consent while the first packet is in flight must not commit.
    let pending = player.begin_plugin_play(remote(provider, "slow")).unwrap();
    let waiting = std::thread::spawn(move || pending.finish());
    at_media.recv_timeout(Duration::from_secs(4)).unwrap();
    plugins.set_enabled(provider, false).unwrap();
    release.send(()).unwrap();
    assert!(waiting.join().unwrap().is_err());
    assert_eq!(player.queue(), active_remote);
    assert_eq!(player.snapshot().queue_index, 1);

    // A wholly remote list exposes the failed selection for manual retry,
    // without probing every row or destroying duplicates.
    let stopped = player.dispatch(PlayerCommand::Next).unwrap();
    assert!(!stopped.playing && !stopped.paused);
    assert_eq!(stopped.queue_index, 2);
    assert_eq!(player.queue(), active_remote);
    assert_eq!(resolve_count.load(Ordering::Relaxed), 5);
    plugins.set_enabled(provider, true).unwrap();
    let resumed = player
        .begin_plugin_queue_index(2, &active_remote[2].entry_id)
        .unwrap()
        .finish()
        .unwrap();
    assert!(resumed.playing);
    assert_eq!(resumed.queue_index, 2);
    let after_retry = player.queue();
    assert_eq!(after_retry[..2], active_remote[..2]);
    assert_eq!(after_retry[2].entry_id, active_remote[2].entry_id);
    assert_eq!(after_retry[2].path, active_remote[2].path);
    assert_eq!(after_retry[2].duration_ms, 2_000);

    // Desktop Next does not acquire the transport while media is waiting.
    // A newer stop invalidates the request even if the HTTP read later succeeds.
    let list = vec![
        tracks[0].clone(),
        remote(provider, "slow"),
        tracks[1].clone(),
    ];
    player.play_queue(list, 0).unwrap();
    let pending_next = player.begin_plugin_next().unwrap().unwrap();
    assert_eq!(pending_next.source_id(), provider);
    let q = player.queue();
    let waiting = std::thread::spawn(move || pending_next.finish());
    at_media.recv_timeout(Duration::from_secs(4)).unwrap();
    assert!(player.snapshot().playing);
    assert_eq!(player.snapshot().track_id, Some(tracks[0].id));
    player.dispatch(PlayerCommand::Stop).unwrap();
    release.send(()).unwrap();
    assert!(matches!(
        waiting.join().unwrap(),
        Err(CoreError::Conflict(_))
    ));
    assert!(!player.snapshot().playing);
    assert_eq!(player.queue(), q);

    // A failed direct choice in a mixed list leaves the old local audio
    // selected, and normal Next can safely continue to the next local row.
    let list = vec![
        tracks[0].clone(),
        remote(provider, "invalid"),
        tracks[1].clone(),
    ];
    env.settings
        .patch(crate::contracts::SettingsPatch {
            infinite_queue: Some(false),
            ..Default::default()
        })
        .unwrap();
    player.play_queue(list, 0).unwrap();
    let mixed = player.queue();
    assert!(player
        .begin_plugin_queue_index(1, &mixed[1].entry_id)
        .unwrap()
        .finish()
        .is_err());
    assert_eq!(player.snapshot().track_id, Some(tracks[0].id));
    assert!(player.snapshot().playing);
    assert_eq!(player.queue(), mixed);
    plugins.set_enabled(provider, false).unwrap();
    let local = player.dispatch(PlayerCommand::Next).unwrap();
    assert!(local.playing);
    assert_eq!(local.track_id, Some(tracks[1].id));
    assert_eq!(local.queue_index, 2);
    assert_eq!(player.queue(), mixed);
    assert_eq!(resolve_count.load(Ordering::Relaxed), 8);
}

#[test]
fn native_decoder_seeks_past_the_first_http_range_and_reads_audio() {
    let wav = build_wav_bytes(44_100, 2, 8.0);
    let seen = Arc::new(AtomicU64::new(0));
    let last = Arc::clone(&seen);
    let server = spawn_test_server(move |target, headers, _| {
        assert_eq!(target, "/generated.wav");
        let bytes = headers["range"].strip_prefix("bytes=").unwrap();
        let (first, last_pos) = bytes.split_once('-').unwrap();
        let first: usize = first.parse().unwrap();
        let last_pos = last_pos
            .parse::<usize>()
            .unwrap_or(wav.len() - 1)
            .min(wav.len() - 1);
        last.fetch_max(first as u64, Ordering::Relaxed);
        (
            206,
            vec![
                (
                    "Content-Range".into(),
                    format!("bytes {first}-{last_pos}/{}", wav.len()),
                ),
                ("Content-Type".into(), "audio/wav".into()),
            ],
            wav[first..=last_pos].to_vec(),
        )
    });
    let mut decoder = SymphoniaDecoder::open_url(
        &format!("{}/generated.wav", server.base_url),
        HttpStreamOptions::default(),
    )
    .unwrap();
    let reached = decoder.seek(5_750).unwrap();
    assert!(reached.abs_diff(5_750) < 50, "seek reached {reached}");
    let mut output = Vec::new();
    assert!(decoder.decode_next(&mut output).unwrap());
    assert!(output.iter().any(|s| s.abs() > 0.04));
    assert!(seen.load(Ordering::Relaxed) > 256 * 1024);
}

#[test]
fn session_only_provider_keeps_local_and_durable_rows_but_never_saves_remote_content() {
    use crate::audio::AudioEngine;
    use crate::contracts::{EventSink, PlayerCommand};
    use crate::models::Track;
    use crate::player::Player;

    let env = TestEnv::new("session_only");
    let src = env.root.join("volatile_provider");
    let mut manifest = sample_js_manifest("temporary-fixture", vec![], true);
    manifest.session_only = true;
    manifest.capabilities = vec![
        PluginCapability::Search,
        PluginCapability::Stream,
        PluginCapability::Download,
        PluginCapability::ImportPlaylists,
        PluginCapability::ImportLikes,
    ];
    write_test_plugin(
        &src,
        &manifest,
        r#"
        globalThis.plugin = {
            search() {
                if (ciacco.sessionOnly !== true || typeof ciacco.storage !== "undefined") {
                    throw new Error("Unexpected fixture policy");
                }
                return { items: [] };
            },
            resolveStream() { return { url: "http://127.0.0.1:9/synthetic.wav" }; }
        };
    "#,
    );
    let plugins = Arc::new(PluginManager::new(
        env.paths.plugins_dir(),
        env.paths.plugin_registry_cache_dir(),
        Arc::clone(&env.db),
        Arc::clone(&env.settings),
    ));
    let installed = plugins.install_from_dir(&src).unwrap();
    assert!(!installed.enabled);
    plugins.set_enabled(&manifest.id, true).unwrap();
    assert!(plugins
        .search("temporary-fixture", "fixture", "track", 1)
        .unwrap()
        .items
        .is_empty());
    assert!(!env
        .paths
        .plugins_dir()
        .join("temporary-fixture/.storage.json")
        .exists());
    for denied in [
        PluginCapability::Download,
        PluginCapability::ImportPlaylists,
        PluginCapability::ImportLikes,
    ] {
        assert!(
            matches!(plugins.check_capability("temporary-fixture", denied),
            Err(CoreError::Conflict(message)) if message.contains("sesión"))
        );
    }
    let local_path = env.root.join("fixture-local.wav");
    fs::write(&local_path, build_wav_bytes(8_000, 1, 4.0)).unwrap();
    let local = Track {
        path: local_path.to_string_lossy().into_owned(),
        title: "Local".into(),
        duration_ms: 4_000,
        ..Track::default()
    };
    let volatile = Track {
        path: "plugin://temporary-fixture/transient-item".into(),
        title: "Volatile fixture title".into(),
        duration_ms: 4_000,
        ..Track::default()
    };
    let radio = Track {
        path: "plugin://internet-radio/fixture-station".into(),
        title: "Durable radio".into(),
        ..Track::default()
    };
    let sink: Arc<dyn EventSink> = Arc::new(NullEventSink);
    let audio = Arc::new(AudioEngine::new_with_options(Arc::clone(&sink), false));
    let player = Player::new(
        audio,
        Arc::clone(&env.db),
        Arc::clone(&env.settings),
        sink,
        env.paths.clone(),
    );
    player.set_plugins(Arc::clone(&plugins));
    player
        .play_queue(
            vec![
                local.clone(),
                volatile.clone(),
                local.clone(),
                radio.clone(),
            ],
            1,
        )
        .unwrap();
    let active = player.queue();
    player
        .dispatch(PlayerCommand::Seek { position_ms: 888 })
        .unwrap();
    let saved = fs::read_to_string(env.paths.session_path()).unwrap();
    assert!(!saved.contains("temporary-fixture"));
    assert!(!saved.contains("Volatile fixture title"));
    let json: serde_json::Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(json["queue"].as_array().unwrap().len(), 3);
    assert_eq!(json["queue"][0]["entryId"], active[0].entry_id);
    assert_eq!(json["queue"][1]["entryId"], active[2].entry_id);
    assert_eq!(json["queue"][2]["path"], radio.path);
    assert_eq!(json["queueIndex"], 1);
    assert_eq!(json["positionMs"], 0);
    assert!(env
        .db
        .get_plugin_track_map(&volatile.path)
        .unwrap()
        .is_none());

    // Live-only playback must not overwrite the previous durable session.
    player.play_queue(vec![volatile.clone()], 0).unwrap();
    assert_eq!(fs::read_to_string(env.paths.session_path()).unwrap(), saved);
    player.clear_queue_except_current().unwrap();
    player.save_session();
    assert_eq!(player.queue()[0].path, volatile.path);
    assert!(!env.paths.session_path().exists());

    // Restore an intentionally constructed old mixed session. Selection moves
    // to the following local occurrence with a zero position, not a stale seek.
    let legacy = json!({
        "queue": active,
        "originalQueue": active,
        "queueIndex": 1,
        "currentPath": volatile.path,
        "shuffle": true,
        "loopMode": "off",
        "positionMs": 888,
    });
    fs::write(
        env.paths.session_path(),
        serde_json::to_vec(&legacy).unwrap(),
    )
    .unwrap();
    let restored = player.restore_session().unwrap();
    assert!(restored.paused);
    assert_eq!(restored.queue_len, 3);
    assert_eq!(restored.queue_index, 1);
    assert_eq!(restored.position_ms, 0);
    let local_rows = player.queue();
    assert!(local_rows
        .iter()
        .all(|row| !row.path.contains("temporary-fixture")));
    assert_eq!(local_rows[1].entry_id, active[2].entry_id);
    player.save_session();
    assert!(!fs::read_to_string(env.paths.session_path())
        .unwrap()
        .contains("temporary-fixture"));

    // The policy sticks while rows remain in memory, even if the provider
    // itself has gone away. Explicit deletion of the final local row removes
    // the previous durable session.
    player.play_queue(vec![local, volatile.clone()], 1).unwrap();
    plugins.uninstall("temporary-fixture").unwrap();
    assert!(plugins.session_only_sources().contains("temporary-fixture"));
    let selection = player.snapshot();
    let rows = player.queue();
    assert!(selection.shuffle);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[selection.queue_index].path, volatile.path);
    let volatile_entry = rows[selection.queue_index].entry_id.clone();
    let local_index = rows
        .iter()
        .position(|row| row.path == local_path.to_str().unwrap())
        .expect("the local row survives shuffle");
    player.remove_from_queue(local_index).unwrap();
    player.save_session();
    assert!(!env.paths.session_path().exists());
    assert_eq!(player.queue()[0].path, volatile.path);
    assert_eq!(player.queue()[0].entry_id, volatile_entry);
}

#[test]
fn session_only_js_errors_use_exact_host_notices_without_formatting_exceptions() {
    let env = TestEnv::new("closed_session_errors");
    let src = env.root.join("closed_session_fixture");
    let mut manifest = sample_js_manifest("closed-session-errors", vec![], false);
    manifest.capabilities = vec![PluginCapability::Search, PluginCapability::Stream];
    manifest.session_only = true;
    write_test_plugin(
        &src,
        &manifest,
        r#"
        globalThis.plugin = {
            search(query) {
                switch (query) {
                case "rate": throw new Error("rate_limited");
                case "outage": throw new Error("temporarily_unavailable");
                case "missing": throw new Error("not_available");
                case "restricted":
                    throw new Error("restricted", { cause: "fixture-private-cause" });
                case "suffix": throw new Error("restricted fixture-private-suffix");
                case "prefix": throw new Error("fixture-private-prefix restricted");
                case "case": throw new Error("RATE_LIMITED");
                case "space": throw new Error("rate_limited ");
                case "control": throw new Error("restricted\n");
                case "plain": throw "not_available";
                case "object": throw { message: "not_available" };
                case "getter":
                    throw Object.defineProperty(new Error(), "message", {
                        get() { return "restricted"; }
                    });
                case "inherited":
                    Error.prototype.message = "not_available";
                    throw new Error();
                case "typed":
                    throw Object.defineProperty(new Error(), "message", {
                        value: { toString() { return "restricted"; } }
                    });
                case "empty": throw new Error();
                case "malformed": return {items: "fixture-private-payload"};
                default: throw new Error("fixture-private-unknown");
                }
            },
            resolveStream(id) {
                if (id === "bad-url") return { url: "fixture-private-not-a-url" };
                throw new Error("restricted");
            }
        };
        "#,
    );
    env.plugins.install_from_dir(&src).unwrap();
    env.plugins.set_enabled(&manifest.id, true).unwrap();
    for (query, expected) in [
        ("rate", "La fuente recibió demasiadas solicitudes. Espera un momento antes de volver a intentar."),
        ("outage", "La fuente no está disponible temporalmente. Inténtalo más tarde."),
        ("missing", "El contenido no está disponible en esta fuente."),
        ("restricted", "La fuente restringe el acceso a este contenido."),
    ] {
        assert!(matches!(
            env.plugins.search(&manifest.id, query, "track", 1),
            Err(CoreError::Internal(message)) if message == expected
        ), "{query}");
    }
    assert!(matches!(
        env.plugins.resolve_stream(&manifest.id, "fixture", None),
        Err(CoreError::Internal(message)) if message == "La fuente restringe el acceso a este contenido."
    ));
    assert!(matches!(
        env.plugins.resolve_stream(&manifest.id, "bad-url", None),
        Err(CoreError::Internal(message)) if message == "No se pudo completar la operación en esta fuente."
    ));
    for query in [
        "suffix",
        "prefix",
        "case",
        "space",
        "control",
        "plain",
        "object",
        "getter",
        "inherited",
        "typed",
        "malformed",
        "empty",
        "unknown",
    ] {
        assert!(
            matches!(
                env.plugins.search(&manifest.id, query, "track", 1),
                Err(CoreError::Internal(message)) if message == "No se pudo completar la operación en esta fuente."
            ),
            "{query}"
        );
    }

    // Only a provider method may report a public status. Errors initializing
    // the script remain generic, even if the message matches a reserved code.
    let loader = env.root.join("loader_fixture");
    manifest.id = "closed-session-loader".into();
    write_test_plugin(&loader, &manifest, r#"throw new Error("not_available");"#);
    env.plugins.install_from_dir(&loader).unwrap();
    env.plugins.set_enabled(&manifest.id, true).unwrap();
    assert!(matches!(
        env.plugins.search(&manifest.id, "fixture", "track", 1),
        Err(CoreError::Internal(message)) if message == "No se pudo completar la operación en esta fuente."
    ));
}

#[test]
fn normal_js_plugin_errors_keep_the_existing_diagnostics() {
    let env = TestEnv::new("legacy_plugin_errors");
    let src = env.root.join("legacy_fixture");
    let mut manifest = sample_js_manifest("legacy-error-fixture", vec![], false);
    manifest.capabilities = vec![PluginCapability::Search];
    write_test_plugin(
        &src,
        &manifest,
        r#"
        globalThis.plugin = { search() { throw new Error("fixture normal diagnostic"); } };
    "#,
    );
    env.plugins.install_from_dir(&src).unwrap();
    let error = env
        .plugins
        .search(&manifest.id, "fixture", "track", 1)
        .unwrap_err();
    assert!(matches!(error, CoreError::Internal(message)
        if message.contains("legacy-error-fixture") && message.contains("fixture normal diagnostic")));
}

#[test]
fn retired_audius_does_not_restore_session_rows_or_remove_manual_install() {
    use crate::contracts::{CoreBootConfig, QueueItem};
    use crate::models::Track;

    for installed in [false, true] {
        let env = TestEnv::new("retired_audius");
        let plugin_path = env.paths.plugins_dir().join("audius");
        if installed {
            let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/audius");
            let info = env.plugins.install_from_dir(&source).unwrap();
            assert!(info.manifest.session_only);
            env.plugins.set_enabled("audius", false).unwrap();
        }
        let manifest_before = fs::read(plugin_path.join("manifest.json")).ok();
        let js_before = fs::read(plugin_path.join("index.js")).ok();

        let local = |slot: &str| {
            let path = env.root.join(format!("{slot}.wav"));
            fs::write(&path, build_wav_bytes(8_000, 1, 2.0)).unwrap();
            let mut item = QueueItem::from(&Track {
                path: path.to_string_lossy().into_owned(),
                title: slot.into(),
                duration_ms: 2_000,
                ..Track::default()
            });
            item.entry_id = slot.into();
            item
        };
        let a = local("A");
        let c = local("C");
        let mut b = QueueItem::from(&Track {
            path: "plugin://audius/old-live-item".into(),
            title: "Old Audius session item".into(),
            duration_ms: 2_000,
            ..Track::default()
        });
        b.entry_id = "old-live".into();
        let legacy_rows = vec![a.clone(), b.clone(), c.clone()];
        fs::write(
            env.paths.session_path(),
            serde_json::to_vec(&json!({
                "queue": legacy_rows,
                "originalQueue": legacy_rows,
                "queueIndex": 1,
                "currentPath": b.path,
                "positionMs": 700,
                "shuffle": true,
                "loopMode": "off",
            }))
            .unwrap(),
        )
        .unwrap();

        let config = CoreBootConfig {
            enable_audio: false,
            enable_agent_api: false,
            enable_sync: false,
        };
        for _ in 0..2 {
            let core =
                crate::CiaccoCore::boot_desktop(env.paths.clone(), config, Arc::new(NullEventSink))
                    .unwrap();
            let catalog = core.plugins.bundled_catalog().unwrap();
            assert_eq!(catalog.len(), 1);
            assert_eq!(catalog[0].id, "internet-radio");
            assert!(core.plugins.install_bundled("audius").is_err());
            assert_eq!(core.plugins.get_plugin("audius").is_ok(), installed);
            if installed {
                let plugin = core.plugins.get_plugin("audius").unwrap();
                assert!(plugin.manifest.session_only);
                assert!(!plugin.enabled);
            }
            assert_eq!(
                fs::read(plugin_path.join("manifest.json")).ok(),
                manifest_before
            );
            assert_eq!(fs::read(plugin_path.join("index.js")).ok(), js_before);

            let queue = core.player.queue();
            assert_eq!(queue, vec![a.clone(), c.clone()]);
            let snapshot = core.snapshot();
            assert!(snapshot.paused);
            assert_eq!(snapshot.queue_index, 1);
            assert_eq!(snapshot.position_ms, 0);
            core.shutdown();
            assert!(!fs::read_to_string(env.paths.session_path())
                .unwrap()
                .contains("plugin://audius/"));
        }
    }
}

#[test]
fn bundled_plugins_install_without_network_and_keep_state() {
    let env = TestEnv::new("bundled");
    let catalog = env.plugins.bundled_catalog().expect("catalog");
    assert_eq!(catalog.len(), 1);
    assert!(env.plugins.list_plugins().unwrap().is_empty());
    assert!(catalog.iter().any(|m| m.id == "internet-radio"
        && !m.description.is_empty()
        && m.license.as_deref() == Some("MIT")));

    let radio = env
        .plugins
        .install_bundled("internet-radio")
        .expect("install radio");
    assert_eq!(radio.manifest.id, "internet-radio");
    assert!(env.plugins.install_bundled("audius").is_err());
    assert!(env.plugins.get_plugin("audius").is_err());
    assert!(env.plugins.install_bundled("missing").is_err());

    env.plugins
        .set_enabled("internet-radio", false)
        .expect("disable");
    let reinstall = env
        .plugins
        .install_bundled("internet-radio")
        .expect("reinstall");
    assert!(!reinstall.enabled);
    let leftovers = fs::read_dir(env.paths.plugins_dir())
        .unwrap()
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_name().to_string_lossy().starts_with('.'))
        .count();
    assert_eq!(leftovers, 0);
    assert_eq!(env.plugins.list_plugins().expect("list").len(), 1);

    let mut cursor = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut cursor);
        let options = SimpleFileOptions::default();
        let manifest = sample_js_manifest("local-zip", Vec::new(), false);
        zip.start_file("plugin/manifest.json", options).unwrap();
        zip.write_all(&serde_json::to_vec(&manifest).unwrap())
            .unwrap();
        zip.start_file("plugin/index.js", options).unwrap();
        zip.write_all(b"globalThis.plugin = {};").unwrap();
        zip.finish().unwrap();
    }
    let zip_path = env.root.join("local-zip.zip");
    fs::write(&zip_path, cursor.into_inner()).unwrap();
    let local = env.plugins.install_from_path(&zip_path).expect("local zip");
    assert_eq!(local.manifest.id, "local-zip");
    env.plugins.uninstall("internet-radio").expect("uninstall");
    assert!(env.plugins.get_plugin("internet-radio").is_err());
}

#[test]
fn http_plugin_adapter_serves_catalog_navigation_and_lyrics() {
    let server = spawn_test_server(|target, _headers, _body| {
        let payload = match target.as_str() {
            "/v1/albums/partial" => json!({
                "album": {"remoteId": "partial", "title": "Album One"}, "nextPage": 1
            }),
            "/v1/albums/ALB-1" => json!({
                "album": {"remoteId": "alb-1", "title": "Album One"}
            }),
            "/v1/albums/alb-1" => json!({
                "album": {
                    "remoteId": "alb-1",
                    "title": "Album One",
                    "artists": ["Artist One"],
                    "year": 2024,
                    "artworkUrl": "https://cdn.example.com/alb.jpg"
                },
                "tracks": [{
                    "remoteId": "t-alb",
                    "title": "Album Track",
                    "artists": ["Artist One"],
                    "album": "Album One",
                    "durationMs": 1000
                }]
            }),
            "/v1/playlists/pl-1" => json!({
                "playlist": {
                    "remoteId": "pl-1",
                    "title": "Playlist One",
                    "trackCount": 2
                },
                "tracks": [{
                    "remoteId": "t-pl",
                    "title": "Playlist Track",
                    "artists": ["Artist One"],
                    "durationMs": 1000
                }],
                "incomplete": true
            }),
            "/v1/artists/ar-1" => json!({
                "artist": {
                    "remoteId": "ar-1",
                    "name": "Artist One",
                    "subscriberCount": 42
                },
                "description": "Biography",
                "tracks": [],
                "albums": [{
                    "remoteId": "alb-1",
                    "title": "Album One",
                    "artists": ["Artist One"]
                }],
                "playlists": [{
                    "remoteId": "pl-1",
                    "title": "Playlist One",
                    "trackCount": 2
                }],
                "similarArtists": [{
                    "remoteId": "ar-2",
                    "name": "Artist Two"
                }],
                "radioId": "radio-ar"
            }),
            "/v1/radio/track/t-1?page=2" => json!({
                "tracks": [{
                    "remoteId": "t-radio",
                    "title": "Radio Track",
                    "artists": ["Artist Two"],
                    "durationMs": 1200
                }],
                "nextPage": null
            }),
            "/v1/related/t-1" => json!({
                "tracks": [{
                    "remoteId": "t-related",
                    "title": "Related Track",
                    "artists": ["Artist Two"],
                    "durationMs": 1200
                }],
                "otherVersions": [{
                    "remoteId": "t-version",
                    "title": "Related Version",
                    "artists": ["Artist One"],
                    "durationMs": 1100
                }],
                "albums": [{
                    "remoteId": "alb-1",
                    "title": "Album One",
                    "artists": ["Artist One"]
                }],
                "artists": [{
                    "remoteId": "ar-1",
                    "name": "Artist One"
                }],
                "playlists": [{
                    "remoteId": "pl-1",
                    "title": "Playlist One",
                    "trackCount": 2
                }]
            }),
            "/v1/lyrics/t-1" => json!({
                "body": "Line one\nLine two",
                "footer": "Source"
            }),
            _ => return (404, vec![], b"missing".to_vec()),
        };
        (200, vec![], serde_json::to_vec(&payload).unwrap())
    });

    let env = TestEnv::new("http_nav");
    let src = env.root.join("src_nav");
    let manifest = PluginManifest {
        id: "nav-daemon".into(),
        name: "Nav Daemon".into(),
        version: "0.1.0".into(),
        api_version: 1,
        runtime: PluginRuntimeKind::Http,
        entry: String::new(),
        endpoint: None,
        capabilities: vec![PluginCapability::Search, PluginCapability::Lyrics],
        lossless: false,
        session_only: false,
        allowed_domains: Vec::new(),
        allow_localhost: true,
        config_schema: Vec::new(),
        description: String::new(),
        author: None,
        license: None,
        homepage: None,
        icon: None,
        accent_color: None,
        account_requirements: None,
        service: None,
        default_enabled: true,
    };
    write_test_plugin(&src, &manifest, "");
    env.plugins.install_from_dir(&src).unwrap();
    env.plugins
        .set_config(
            "nav-daemon",
            json!({ "baseUrl": server.base_url }),
            Some(true),
        )
        .unwrap();

    let album = env.plugins.get_album("nav-daemon", "alb-1").expect("album");
    assert_eq!(album.album.title, "Album One");
    assert_eq!(album.tracks[0].remote_id, "t-alb");
    assert!(!album.is_partial());
    assert!(env.plugins.get_album("nav-daemon", "ALB-1").is_err());
    assert!(env
        .plugins
        .get_album("nav-daemon", "partial")
        .expect("readable first page")
        .is_partial());

    let playlist = env
        .plugins
        .get_playlist("nav-daemon", "pl-1")
        .expect("playlist");
    assert_eq!(playlist.playlist.title, "Playlist One");
    assert!(playlist.incomplete);
    assert_eq!(playlist.tracks.len(), 1);

    let artist = env
        .plugins
        .get_artist("nav-daemon", "ar-1")
        .expect("artist");
    assert_eq!(artist.artist.name, "Artist One");
    assert_eq!(artist.description.as_deref(), Some("Biography"));
    assert_eq!(artist.radio_id.as_deref(), Some("radio-ar"));
    assert_eq!(artist.similar_artists.len(), 1);

    let radio = env
        .plugins
        .get_radio("nav-daemon", "track", "t-1", 2)
        .expect("radio");
    assert_eq!(radio.tracks[0].remote_id, "t-radio");
    assert!(radio.next_page.is_none());

    let related = env
        .plugins
        .get_related("nav-daemon", "t-1")
        .expect("related");
    assert_eq!(related.tracks[0].remote_id, "t-related");
    assert_eq!(related.other_versions[0].remote_id, "t-version");
    assert_eq!(related.albums[0].remote_id, "alb-1");
    assert_eq!(related.artists[0].remote_id, "ar-1");
    assert_eq!(related.playlists[0].remote_id, "pl-1");

    let lyrics = env.plugins.get_lyrics("nav-daemon", "t-1").expect("lyrics");
    assert_eq!(lyrics.text, "Line one\nLine two");
    assert_eq!(lyrics.footer, "Source");

    assert!(matches!(
        env.plugins.get_radio("nav-daemon", "album", "t-1", 0),
        Err(CoreError::InvalidArgument(_))
    ));
}

fn service_manifest(
    id: &str,
    artifact_url: String,
    sha256: String,
    executable: &str,
    args: Vec<String>,
) -> PluginManifest {
    let mut manifest = sample_js_manifest(id, Vec::new(), true);
    manifest.runtime = PluginRuntimeKind::Http;
    manifest.entry.clear();
    manifest.endpoint = Some("http://127.0.0.1:47910".into());
    manifest.capabilities = vec![
        PluginCapability::Home,
        PluginCapability::Health,
        PluginCapability::Auth,
    ];
    manifest.default_enabled = false;
    manifest.service = Some(PluginServiceSpec {
        artifacts: vec![PluginServiceArtifact {
            url: artifact_url,
            sha256,
            file: "service.bin".into(),
        }],
        executable: executable.into(),
        args,
        startup_timeout_ms: 15_000,
    });
    manifest
}

#[test]
fn managed_service_manifest_rejects_unverified_or_unsafe_artifacts() {
    let payload = b"managed-service-artifact";
    let hash = sha256_hex(payload);
    let url = "http://127.0.0.1:48123/service.bin".to_string();

    let valid = service_manifest(
        "valid-service",
        url.clone(),
        hash.clone(),
        "service.bin",
        vec![],
    );
    assert!(valid.validate().is_ok());

    let mut bad_hash = valid.clone();
    bad_hash.service.as_mut().unwrap().artifacts[0].sha256 = "abc".into();
    assert!(bad_hash.validate().is_err());

    let mut remote_http = valid.clone();
    remote_http.service.as_mut().unwrap().artifacts[0].url =
        "http://example.test/service.bin".into();
    assert!(remote_http.validate().is_err());

    let mut missing_executable = valid.clone();
    missing_executable.service.as_mut().unwrap().executable = "bin/other.bin".into();
    assert!(missing_executable.validate().is_err());

    let mut missing_bare_name = valid.clone();
    missing_bare_name.service.as_mut().unwrap().executable = "missing-service.exe".into();
    assert!(missing_bare_name.validate().is_err());

    let mut path_traversal = valid.clone();
    path_traversal.service.as_mut().unwrap().artifacts[0].file = "../service.bin".into();
    assert!(path_traversal.validate().is_err());

    let mut duplicate = valid.clone();
    let first = duplicate.service.as_ref().unwrap().artifacts[0].clone();
    duplicate.service.as_mut().unwrap().artifacts.push(first);
    assert!(duplicate.validate().is_err());

    let mut timeout = valid.clone();
    timeout.service.as_mut().unwrap().startup_timeout_ms = 100;
    assert!(timeout.validate().is_err());

    let mut control_arg = valid;
    control_arg.service.as_mut().unwrap().args = vec!["bad\narg".into()];
    assert!(control_arg.validate().is_err());
}

#[test]
fn catalogue_install_replaces_a_verified_older_version_and_keeps_reviewed_scope() {
    let env = TestEnv::new("catalogue-update");
    let mut v1 = sample_js_manifest("catalogue-update", vec![], false);
    v1.name = "Catalogue Update".into();
    v1.version = "0.1.0".into();
    v1.capabilities = vec![PluginCapability::Home];
    let v1_zip = build_plugin_zip(
        &v1,
        r#"globalThis.plugin = { getHome() { return { shelves: [] }; } };"#,
    );
    let mut v2 = v1.clone();
    v2.version = "0.2.0".into();
    let v2_zip = build_plugin_zip(
        &v2,
        r#"globalThis.plugin = { getHome() { return { shelves: [{ id: "v2", title: "v2", items: [] }] }; } };"#,
    );
    let v1_hash = sha256_hex(&v1_zip);
    let v2_hash = sha256_hex(&v2_zip);
    let served = Arc::new(std::sync::Mutex::new((v1_zip, v2_zip)));
    let v1_srv = Arc::clone(&served);
    let server = spawn_test_server(move |target, _, _| match target.as_str() {
        "/v1.zip" => (200, Vec::new(), v1_srv.lock().unwrap().0.clone()),
        "/v2.zip" => (200, Vec::new(), v1_srv.lock().unwrap().1.clone()),
        _ => (404, Vec::new(), b"missing".to_vec()),
    });
    let entry = |version: &str, path: &str, hash: &str| RegistryEntry {
        id: "catalogue-update".into(),
        name: "Catalogue Update".into(),
        description: String::new(),
        version: version.into(),
        runtime: PluginRuntimeKind::Js,
        capabilities: vec![PluginCapability::Home],
        allowed_domains: Vec::new(),
        allow_localhost: false,
        session_only: false,
        lossless: false,
        download_url: format!("{}{path}", server.base_url),
        sha256: hash.into(),
        homepage: None,
        icon: None,
        accent_color: None,
        account_requirements: None,
        service: None,
    };

    let first = entry("0.1.0", "/v1.zip", &v1_hash);
    let installed = env.plugins.install_catalogue_entry(&first).unwrap();
    assert_eq!(installed.manifest.version, "0.1.0");
    assert!(!installed.enabled);
    env.plugins
        .set_config(
            "catalogue-update",
            json!({ "baseUrl": "https://kept.example.test" }),
            Some(true),
        )
        .unwrap();

    let second = entry("0.2.0", "/v2.zip", &v2_hash);
    let updated = env.plugins.install_catalogue_entry(&second).unwrap();
    assert_eq!(updated.manifest.version, "0.2.0");
    assert!(!updated.enabled);
    assert_eq!(
        updated
            .config
            .get("baseUrl")
            .and_then(|value| value.as_str()),
        Some("https://kept.example.test")
    );
    assert!(env.plugins.install_catalogue_entry(&second).is_err());

    let mut wrong = entry("0.3.0", "/v2.zip", &"0".repeat(64));
    wrong.name = "Wrong".into();
    assert!(env.plugins.install_catalogue_entry(&wrong).is_err());
    let after_failure = env.plugins.get_plugin("catalogue-update").unwrap();
    assert_eq!(after_failure.manifest.version, "0.2.0");
    assert!(!after_failure.enabled);
}

#[test]
fn managed_service_installation_checks_hashes_persists_receipt_and_removes() {
    let env = TestEnv::new("service-install");
    let payload = b"managed-service-artifact-bytes".to_vec();
    let good_hash = sha256_hex(&payload);
    let served = payload.clone();
    let server = spawn_test_server(move |target, _, _| match target.as_str() {
        "/service.bin" => (200, Vec::new(), served.clone()),
        _ => (404, Vec::new(), b"not found".to_vec()),
    });

    let url = format!("{}/service.bin", server.base_url);
    let manifest = service_manifest(
        "managed-install",
        url.clone(),
        good_hash.clone(),
        "service.bin",
        vec![],
    );
    let src = env.root.join("managed_install_src");
    write_test_plugin(&src, &manifest, "");
    env.plugins.install_from_dir(&src).unwrap();
    let before = env.plugins.get_plugin("managed-install").unwrap();
    let before_service = before.service.expect("service status");
    assert!(!before_service.installed);
    assert_eq!(before_service.state, PluginServiceState::NotInstalled);

    let mut wrong = manifest.clone();
    wrong.version = "0.2.0".into();
    wrong.service.as_mut().unwrap().artifacts[0].sha256 = "0".repeat(64);
    let lease = env.settings.internet().lease().unwrap();
    assert!(env
        .plugins
        .services
        .ensure_installed(&wrong, Some(lease))
        .is_err());
    assert_eq!(
        env.plugins
            .get_plugin("managed-install")
            .unwrap()
            .service
            .unwrap()
            .state,
        PluginServiceState::NotInstalled
    );

    let lease = env.settings.internet().lease().unwrap();
    let installed = env
        .plugins
        .services
        .ensure_installed(&manifest, Some(lease))
        .unwrap();
    assert!(installed.join("service.bin").is_file());
    assert!(installed.join(".ciacco-installed.json").is_file());
    assert_eq!(
        std::fs::read(installed.join("service.bin")).unwrap(),
        payload
    );
    let status = env
        .plugins
        .get_plugin("managed-install")
        .unwrap()
        .service
        .unwrap();
    assert!(status.installed);
    assert_eq!(status.state, PluginServiceState::Stopped);
    assert_eq!(status.artifact_count, 1);
    assert_eq!(status.executable, "service.bin");

    // An interrupted or altered installation must not be treated as ready for
    // restart. Explicit Connect redownloads the declared bytes.
    std::fs::write(installed.join("service.bin"), b"incomplete").unwrap();
    let lease = env.settings.internet().lease().unwrap();
    let repaired = env
        .plugins
        .services
        .ensure_installed(&manifest, Some(lease))
        .unwrap();
    assert_eq!(
        std::fs::read(repaired.join("service.bin")).unwrap(),
        payload
    );

    env.plugins.uninstall("managed-install").unwrap();
    assert!(env.plugins.get_plugin("managed-install").is_err());
    let services_root = env
        .paths
        .plugins_dir()
        .parent()
        .unwrap()
        .join("services")
        .join("managed-install");
    assert!(!services_root.exists());
}

#[cfg(target_os = "windows")]
#[test]
fn managed_service_connect_discovers_token_checks_health_and_stops() {
    let probe = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = probe.local_addr().unwrap().port();
    drop(probe);

    let env = TestEnv::new("service connect pruéba");
    let source = env.root.join("managed-health-fixture.rs");
    let executable = env.root.join("managed-health-fixture.exe");
    std::fs::write(&source, include_str!("fixtures/managed_health.rs.txt")).unwrap();
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let result = std::process::Command::new(rustc)
        .arg("--edition=2021")
        .arg(&source)
        .arg("-o")
        .arg(&executable)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let payload = std::fs::read(executable).unwrap();
    let hash = sha256_hex(&payload);
    let server = spawn_test_server(move |target, _, _| match target.as_str() {
        "/managed-health.exe" => (200, Vec::new(), payload.clone()),
        _ => (404, Vec::new(), b"not found".to_vec()),
    });

    let endpoint = format!("http://127.0.0.1:{port}");
    let mut manifest = service_manifest(
        "managed-connect",
        format!("{}/managed-health.exe", server.base_url),
        hash,
        "managed-health.exe",
        vec![port.to_string()],
    );
    manifest.endpoint = Some(endpoint);
    manifest.service.as_mut().unwrap().artifacts[0].file = "managed-health.exe".into();
    let src = env.root.join("managed_connect_src");
    write_test_plugin(&src, &manifest, "");
    env.plugins.install_from_dir(&src).unwrap();

    let connected = env.plugins.connect_plugin("managed-connect").unwrap();
    assert!(connected.enabled);
    let service = connected.service.expect("service status");
    assert!(service.installed);
    assert!(service.running);
    assert_eq!(service.state, PluginServiceState::Running);
    assert_eq!(service.health.as_deref(), Some("ok"));
    assert_eq!(
        env.plugins
            .get_home("managed-connect")
            .unwrap()
            .shelves
            .len(),
        0
    );

    let disconnected = env.plugins.disconnect_plugin("managed-connect").unwrap();
    assert!(!disconnected.enabled);
    let service = disconnected.service.expect("service status");
    assert!(!service.running);
    assert_eq!(service.state, PluginServiceState::Stopped);
}

fn free_loopback_port() -> u16 {
    let probe = std::net::TcpListener::bind("127.0.0.1:0").expect("bind free port");
    let port = probe.local_addr().unwrap().port();
    drop(probe);
    port
}

fn loopback_port_accepts(port: u16) -> bool {
    std::net::TcpStream::connect_timeout(
        &std::net::SocketAddr::from(([127, 0, 0, 1], port)),
        Duration::from_millis(150),
    )
    .is_ok()
}

#[cfg(target_os = "windows")]
fn compile_service_fixture(env: &TestEnv, name: &str, source: &str) -> (String, Vec<u8>) {
    let source_path = env.root.join(format!("{name}.rs"));
    let exe_name = format!("{name}.exe");
    let executable = env.root.join(&exe_name);
    fs::write(&source_path, source).expect("write fixture source");
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let output = std::process::Command::new(rustc)
        .arg("--edition=2021")
        .arg(&source_path)
        .arg("-o")
        .arg(&executable)
        .output()
        .expect("run rustc on fixture");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    (
        exe_name,
        fs::read(&executable).expect("read compiled fixture"),
    )
}

#[cfg(target_os = "windows")]
#[allow(clippy::too_many_arguments)]
fn install_managed_fixture(
    env: &TestEnv,
    id: &str,
    exe_name: &str,
    payload: Vec<u8>,
    args: Vec<String>,
    endpoint: String,
) -> (PluginManifest, MockServer) {
    let hash = sha256_hex(&payload);
    let route = format!("/{exe_name}");
    let served = payload.clone();
    let server = spawn_test_server(move |target, _, _| {
        if target == route {
            (200, Vec::new(), served.clone())
        } else {
            (404, Vec::new(), b"missing".to_vec())
        }
    });
    let mut manifest = service_manifest(
        id,
        format!("{}/{}", server.base_url, exe_name),
        hash,
        exe_name,
        args,
    );
    manifest.endpoint = Some(endpoint);
    manifest.service.as_mut().unwrap().artifacts[0].file = exe_name.to_string();
    let src = env.root.join(format!("{id}_src"));
    write_test_plugin(&src, &manifest, "");
    env.plugins
        .install_from_dir(&src)
        .expect("install managed fixture");
    (manifest, server)
}

#[cfg(target_os = "windows")]
#[test]
fn managed_service_stops_on_offline_and_requires_internet_for_start_paths() {
    let env = TestEnv::new("managed-offline");
    let id = "managed-offline";
    let port = free_loopback_port();
    let (exe_name, payload) = compile_service_fixture(
        &env,
        "managed-health-offline",
        include_str!("fixtures/managed_health.rs.txt"),
    );
    let (manifest, _server) = install_managed_fixture(
        &env,
        id,
        &exe_name,
        payload,
        vec![port.to_string()],
        format!("http://127.0.0.1:{port}"),
    );
    let config: std::collections::HashMap<String, serde_json::Value> =
        serde_json::from_value(json!({})).unwrap();
    let connected = env.plugins.connect_plugin(id).expect("connect online");
    assert!(connected.enabled);
    let service = connected.service.expect("service status");
    assert!(service.running);
    assert_eq!(service.state, PluginServiceState::Running);

    let stale_lease = env.settings.internet().lease().unwrap();
    env.settings
        .patch(SettingsPatch {
            internet_enabled: Some(false),
            ..Default::default()
        })
        .unwrap();
    let stopped = env.plugins.get_plugin(id).unwrap();
    assert!(
        stopped.enabled,
        "disabling Internet does not discard the persisted plugin state"
    );
    let service = stopped.service.expect("service status");
    assert!(!service.running, "managed sidecar still running offline");
    assert_eq!(service.state, PluginServiceState::Stopped);

    assert!(
        env.plugins
            .services
            .start(&manifest, &config, &stale_lease)
            .is_err(),
        "a stale Internet lease must not start a sidecar"
    );
    assert_eq!(
        env.plugins.get_plugin(id).unwrap().service.unwrap().state,
        PluginServiceState::Stopped
    );

    // Saving local settings for a stopped provider stays available, but it
    // must not spawn the sidecar while Internet is off.
    let saved = env
        .plugins
        .set_config(
            id,
            json!({ "baseUrl": format!("http://127.0.0.1:{port}") }),
            None,
        )
        .expect("offline config save");
    assert!(saved.enabled);
    assert_eq!(saved.service.unwrap().state, PluginServiceState::Stopped);

    let home = env.plugins.get_home(id);
    assert!(home.is_err(), "provider operations require Internet");
    assert_eq!(
        env.plugins.get_plugin(id).unwrap().service.unwrap().state,
        PluginServiceState::Stopped
    );

    let disconnected = env
        .plugins
        .disconnect_plugin(id)
        .expect("stopping a local service stays available offline");
    assert!(!disconnected.enabled);
    assert!(!disconnected.service.unwrap().running);

    let enable_err = env.plugins.set_enabled(id, true).unwrap_err();
    assert!(enable_err.to_string().contains("Internet"), "{enable_err}");
    let connect_err = env.plugins.connect_plugin(id).unwrap_err();
    assert!(
        connect_err.to_string().contains("Internet"),
        "{connect_err}"
    );
    let config_err = env
        .plugins
        .set_config(
            id,
            json!({ "baseUrl": format!("http://127.0.0.1:{port}") }),
            Some(true),
        )
        .unwrap_err();
    assert!(config_err.to_string().contains("Internet"), "{config_err}");
    let final_info = env.plugins.get_plugin(id).unwrap();
    assert!(!final_info.enabled);
    let service = final_info.service.expect("service status");
    assert!(!service.running);
    assert_eq!(service.state, PluginServiceState::Stopped);
}

#[cfg(target_os = "windows")]
#[test]
fn managed_service_exit_during_startup_does_not_deadlock_status() {
    let env = TestEnv::new("managed-exit-race");
    let id = "managed-exit-race";
    let source = r#"
use std::time::Duration;
fn main() {
    if let Ok(data) = std::env::var("CIACCO_PLUGIN_DATA_DIR") {
        let _ = std::fs::write(std::path::Path::new(&data).join("started.marker"), b"started");
    }
    std::thread::sleep(Duration::from_millis(200));
    std::process::exit(7);
}
"#;
    let (exe_name, payload) = compile_service_fixture(&env, "managed-exit-race-fixture", source);
    let endpoint_port = free_loopback_port();
    let (manifest, _server) = install_managed_fixture(
        &env,
        id,
        &exe_name,
        payload,
        Vec::new(),
        format!("http://127.0.0.1:{endpoint_port}"),
    );
    let lease = env.settings.internet().lease().unwrap();
    env.plugins
        .services
        .ensure_installed(&manifest, Some(lease))
        .expect("install fixture artifact");
    let marker = env
        .paths
        .plugins_dir()
        .parent()
        .expect("plugins parent")
        .join("services")
        .join(id)
        .join("data")
        .join("started.marker");
    let config: std::collections::HashMap<String, serde_json::Value> =
        serde_json::from_value(json!({})).unwrap();
    let (tx, rx) = mpsc::channel();
    let plugins = Arc::clone(&env.plugins);
    let manifest_thread = manifest.clone();
    let config_thread = config.clone();
    let settings = Arc::clone(&env.settings);
    let thread = std::thread::spawn(move || {
        let lease = settings.internet().lease().expect("lease in start thread");
        let result = plugins
            .services
            .start(&manifest_thread, &config_thread, &lease);
        let _ = tx.send(result);
    });

    let started_by = Instant::now() + Duration::from_secs(5);
    while !marker.exists() {
        assert!(Instant::now() < started_by, "fixture never started");
        std::thread::sleep(Duration::from_millis(5));
    }
    let status_deadline = Instant::now() + Duration::from_secs(5);
    let mut observed_failed = false;
    while Instant::now() < status_deadline {
        let failed = env
            .plugins
            .get_plugin(id)
            .ok()
            .and_then(|info| info.service)
            .is_some_and(|service| service.state == PluginServiceState::Failed);
        if failed {
            observed_failed = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        observed_failed,
        "status must observe the exited child during startup"
    );
    let result = rx
        .recv_timeout(Duration::from_secs(3))
        .expect("start must not deadlock after status observes the exit");
    assert!(result.is_err());
    let _ = thread.join();
    let after = env
        .plugins
        .get_plugin(id)
        .expect("plugin still listed")
        .service
        .expect("service status");
    assert_eq!(after.state, PluginServiceState::Failed);
    assert!(!after.running);
}

#[cfg(target_os = "windows")]
#[test]
fn managed_service_setup_failure_records_failed_and_allows_retry() {
    let env = TestEnv::new("managed-setup");
    let id = "managed-setup";
    let port = free_loopback_port();
    let (exe_name, payload) = compile_service_fixture(
        &env,
        "managed-health-setup",
        include_str!("fixtures/managed_health.rs.txt"),
    );
    let (manifest, _server) = install_managed_fixture(
        &env,
        id,
        &exe_name,
        payload,
        vec![port.to_string()],
        format!("http://127.0.0.1:{port}"),
    );
    let lease = env.settings.internet().lease().unwrap();
    env.plugins
        .services
        .ensure_installed(&manifest, Some(lease))
        .unwrap();
    let base = env
        .paths
        .plugins_dir()
        .parent()
        .unwrap()
        .join("services")
        .join(id);
    fs::create_dir_all(&base).unwrap();
    let blocker = base.join("logs");
    fs::write(&blocker, b"not a directory").unwrap();

    let first = env.plugins.connect_plugin(id);
    assert!(first.is_err());
    let failed = env.plugins.get_plugin(id).unwrap();
    let service = failed.service.expect("service status");
    assert!(service.installed);
    assert_eq!(
        service.state,
        PluginServiceState::Failed,
        "preparation errors must not leave the service Starting"
    );
    assert!(!service.running);
    assert!(
        service
            .error
            .as_deref()
            .unwrap_or("")
            .contains("No se pudo preparar"),
        "{:?}",
        service.error
    );

    fs::remove_file(&blocker).unwrap();
    let connected = env
        .plugins
        .connect_plugin(id)
        .expect("retry succeeds after fixing the setup path");
    assert!(connected.enabled);
    let service = connected.service.expect("service status");
    assert!(service.running);
    assert_eq!(service.state, PluginServiceState::Running);
    env.plugins.disconnect_plugin(id).unwrap();
}

#[cfg(target_os = "windows")]
#[test]
fn reinstalling_or_updating_running_service_stops_the_old_sidecar() {
    let env = TestEnv::new("managed-reinstall");
    let id = "managed-reinstall";
    let port = free_loopback_port();
    let (exe_name, payload) = compile_service_fixture(
        &env,
        "managed-health-reinstall",
        include_str!("fixtures/managed_health.rs.txt"),
    );
    let (manifest, _server) = install_managed_fixture(
        &env,
        id,
        &exe_name,
        payload,
        vec![port.to_string()],
        format!("http://127.0.0.1:{port}"),
    );
    let src = env.root.join(format!("{id}_src"));
    let connected = env.plugins.connect_plugin(id).unwrap();
    assert!(connected.service.as_ref().unwrap().running);

    let reinstalled = env
        .plugins
        .install_from_dir(&src)
        .expect("reinstall same manifest");
    assert!(
        reinstalled.enabled,
        "reinstalling the same manifest preserves enabled state"
    );
    let service = reinstalled.service.expect("service status");
    assert!(
        !service.running,
        "old sidecar must stop before replacing its directory"
    );
    assert_eq!(service.state, PluginServiceState::Stopped);
    assert!(!loopback_port_accepts(port), "old sidecar still listening");

    let reconnected = env.plugins.connect_plugin(id).unwrap();
    assert!(reconnected.service.as_ref().unwrap().running);

    let mut updated = manifest.clone();
    updated.version = "0.2.0".into();
    updated.service = None;
    updated.capabilities = vec![PluginCapability::Home];
    let next_src = env.root.join(format!("{id}_next_src"));
    write_test_plugin(&next_src, &updated, "");
    let replaced = env
        .plugins
        .install_from_dir(&next_src)
        .expect("update removing the managed service");
    assert!(replaced.manifest.service.is_none());
    assert!(!replaced.enabled, "changed access resets consent");
    assert!(
        !loopback_port_accepts(port),
        "update removing the service must stop the old sidecar"
    );
    env.plugins.disconnect_plugin(id).unwrap();
}

fn files_with_suffix(dir: &Path, suffix: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(files_with_suffix(&path, suffix));
        } else if path.to_string_lossy().ends_with(suffix) {
            out.push(path);
        }
    }
    out
}

struct HangingHttpServer {
    base_url: String,
    accepted: Arc<std::sync::atomic::AtomicUsize>,
    stop: Arc<std::sync::atomic::AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl HangingHttpServer {
    fn new(response_prefix: Option<Vec<u8>>) -> Self {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind hanging server");
        listener
            .set_nonblocking(true)
            .expect("nonblocking listener");
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        let accepted = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let accepted_srv = Arc::clone(&accepted);
        let stop_srv = Arc::clone(&stop);
        let handle = std::thread::spawn(move || {
            let mut streams = Vec::new();
            while !stop_srv.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        accepted_srv.fetch_add(1, Ordering::SeqCst);
                        let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
                        let mut buf = [0u8; 2048];
                        let _ = std::io::Read::read(&mut stream, &mut buf);
                        if let Some(prefix) = response_prefix.as_ref() {
                            let _ = stream.write_all(prefix);
                            let _ = stream.flush();
                        }
                        streams.push(stream);
                    }
                    Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
            drop(streams);
        });
        Self {
            base_url,
            accepted,
            stop,
            handle: Some(handle),
        }
    }
}

impl Drop for HangingHttpServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn install_js_download_plugin(
    env: &TestEnv,
    id: &str,
    base_url: &str,
    capabilities: Vec<PluginCapability>,
    script: &str,
) {
    let src = env.root.join(format!("src_{id}"));
    let mut manifest = sample_js_manifest(id, Vec::new(), true);
    manifest.capabilities = capabilities;
    manifest.endpoint = Some(base_url.to_string());
    write_test_plugin(&src, &manifest, script);
    env.plugins.install_from_dir(&src).unwrap();
    env.plugins
        .set_config(id, json!({ "baseUrl": base_url }), Some(true))
        .unwrap();
}

#[test]
fn download_cancel_while_waiting_for_headers_returns_promptly_and_releases_reservation() {
    use crate::db::Indexer;
    use crate::jobs::{JobManager, JobState};

    let server = HangingHttpServer::new(None);
    let env = TestEnv::new("dl-hang-headers");
    install_js_download_plugin(
        &env,
        "dl-hang-headers",
        &server.base_url,
        vec![PluginCapability::Download],
        r#"
            globalThis.plugin = {
                resolveStream() {
                    return { url: ciacco.config.get("baseUrl") + "/hang.wav", mime: "audio/wav" };
                }
            };
        "#,
    );
    let jobs = Arc::new(JobManager::new());
    let track = super::PluginTrack {
        remote_id: "hang-1".into(),
        title: "Hanging".into(),
        artists: vec!["Artist".into()],
        album: "Album".into(),
        ..Default::default()
    };
    let (tx, rx) = mpsc::channel();
    let worker = {
        let plugins = Arc::clone(&env.plugins);
        let db = Arc::clone(&env.db);
        let jobs = Arc::clone(&jobs);
        let downloads = env.paths.downloads_dir();
        let track = track.clone();
        std::thread::spawn(move || {
            let indexer = Indexer::new();
            let result = super::downloader::download_plugin_track(
                &plugins,
                &db,
                &indexer,
                &jobs,
                &downloads,
                "dl-hang-headers",
                &track,
                None,
            );
            let _ = tx.send(result);
        })
    };

    let deadline = Instant::now() + Duration::from_secs(5);
    let job_id = loop {
        if let Some(job) = jobs
            .list()
            .into_iter()
            .find(|job| job.kind == "plugin_download")
        {
            break job.id;
        }
        assert!(Instant::now() < deadline, "download job was not created");
        std::thread::sleep(Duration::from_millis(10));
    };
    while server.accepted.load(Ordering::SeqCst) == 0 {
        assert!(Instant::now() < deadline, "request never reached server");
        std::thread::sleep(Duration::from_millis(10));
    }

    let started = Instant::now();
    assert!(jobs.cancel(&job_id));
    let result = rx
        .recv_timeout(Duration::from_secs(2))
        .expect("hanging-header download must return promptly after cancellation");
    assert!(started.elapsed() < Duration::from_secs(2));
    worker.join().expect("download thread");
    assert!(result.is_err());
    assert_eq!(jobs.get(&job_id).unwrap().state, JobState::Cancelled);
    assert!(env
        .plugins
        .active_track_downloads
        .lock()
        .unwrap()
        .is_empty());
    assert!(files_with_suffix(&env.paths.downloads_dir(), ".part").is_empty());
    assert!(!env.paths.downloads_dir().join("dl-hang-headers").exists());
    assert!(env.db.saved_plugin_track_ids().unwrap().is_empty());
}

#[test]
fn download_cancel_while_streaming_body_cleans_part_file() {
    use crate::db::Indexer;
    use crate::jobs::{JobManager, JobState};

    let mut response = b"HTTP/1.1 200 OK\r\nContent-Type: audio/wav\r\nContent-Length: 4096\r\nConnection: close\r\n\r\n".to_vec();
    response.extend(std::iter::repeat(b'x').take(512));
    let server = HangingHttpServer::new(Some(response));
    let env = TestEnv::new("dl-hang-body");
    install_js_download_plugin(
        &env,
        "dl-hang-body",
        &server.base_url,
        vec![PluginCapability::Download],
        r#"
            globalThis.plugin = {
                resolveStream() {
                    return { url: ciacco.config.get("baseUrl") + "/hang.wav", mime: "audio/wav" };
                }
            };
        "#,
    );
    let downloads = env.paths.downloads_dir();
    let jobs = Arc::new(JobManager::new());
    let track = super::PluginTrack {
        remote_id: "hang-2".into(),
        title: "Streaming".into(),
        artists: vec!["Artist".into()],
        album: "Album".into(),
        ..Default::default()
    };
    let (tx, rx) = mpsc::channel();
    let worker = {
        let plugins = Arc::clone(&env.plugins);
        let db = Arc::clone(&env.db);
        let jobs = Arc::clone(&jobs);
        let downloads = downloads.clone();
        let track = track.clone();
        std::thread::spawn(move || {
            let indexer = Indexer::new();
            let result = super::downloader::download_plugin_track(
                &plugins,
                &db,
                &indexer,
                &jobs,
                &downloads,
                "dl-hang-body",
                &track,
                None,
            );
            let _ = tx.send(result);
        })
    };

    let deadline = Instant::now() + Duration::from_secs(5);
    let job_id = loop {
        if let Some(job) = jobs
            .list()
            .into_iter()
            .find(|job| job.kind == "plugin_download")
        {
            break job.id;
        }
        assert!(Instant::now() < deadline, "download job was not created");
        std::thread::sleep(Duration::from_millis(10));
    };
    while files_with_suffix(&downloads, ".part").is_empty() {
        assert!(Instant::now() < deadline, "part file was not created");
        std::thread::sleep(Duration::from_millis(10));
    }

    let started = Instant::now();
    assert!(jobs.cancel(&job_id));
    let result = rx
        .recv_timeout(Duration::from_secs(2))
        .expect("body-hanging download must return promptly after cancellation");
    assert!(started.elapsed() < Duration::from_secs(2));
    worker.join().expect("download thread");
    assert!(result.is_err());
    assert_eq!(jobs.get(&job_id).unwrap().state, JobState::Cancelled);
    assert!(
        files_with_suffix(&downloads, ".part").is_empty(),
        "cancelled download left a .part file"
    );
    assert!(files_with_suffix(&downloads, "").is_empty());
    assert!(env
        .plugins
        .active_track_downloads
        .lock()
        .unwrap()
        .is_empty());
    assert!(env.db.saved_plugin_track_ids().unwrap().is_empty());
}

#[test]
fn album_cancel_propagates_to_current_track_and_prevents_indexing() {
    use crate::db::Indexer;
    use crate::jobs::{JobManager, JobState};

    let mut response = b"HTTP/1.1 200 OK\r\nContent-Type: audio/wav\r\nContent-Length: 4096\r\nConnection: close\r\n\r\n".to_vec();
    response.extend(std::iter::repeat(b'z').take(512));
    let server = HangingHttpServer::new(Some(response));
    let env = TestEnv::new("album-cancel");
    install_js_download_plugin(
        &env,
        "album-cancel",
        &server.base_url,
        vec![PluginCapability::Search, PluginCapability::Download],
        r#"
            globalThis.plugin = {
                getAlbum(remoteId) {
                    return {
                        album: { remoteId, title: "Cancel Album", artists: ["Artist"] },
                        tracks: [
                            { remoteId: "one", title: "One", artists: ["Artist"],
                              album: "Cancel Album", durationMs: 200 },
                            { remoteId: "two", title: "Two", artists: ["Artist"],
                              album: "Cancel Album", durationMs: 200 }
                        ]
                    };
                },
                resolveStream(remoteId) {
                    return {
                        url: ciacco.config.get("baseUrl") + "/dl/" + remoteId + ".wav",
                        mime: "audio/wav"
                    };
                }
            };
        "#,
    );
    let downloads = env.paths.downloads_dir();
    let jobs = Arc::new(JobManager::new());
    let (tx, rx) = mpsc::channel();
    let worker = {
        let plugins = Arc::clone(&env.plugins);
        let db = Arc::clone(&env.db);
        let jobs = Arc::clone(&jobs);
        let downloads = downloads.clone();
        std::thread::spawn(move || {
            let indexer = Indexer::new();
            let result = super::downloader::download_plugin_album(
                &plugins,
                &db,
                &indexer,
                &jobs,
                &downloads,
                "album-cancel",
                "album-1",
                None,
            );
            let _ = tx.send(result);
        })
    };

    let deadline = Instant::now() + Duration::from_secs(5);
    let (outer_id, inner_id) = loop {
        let list = jobs.list();
        let outer = list
            .iter()
            .find(|job| job.kind == "plugin_album_download")
            .map(|job| job.id.clone());
        let inner = list
            .iter()
            .find(|job| job.kind == "plugin_download")
            .map(|job| job.id.clone());
        if let (Some(outer), Some(inner)) = (outer, inner) {
            if !files_with_suffix(&downloads, ".part").is_empty() {
                break (outer, inner);
            }
        }
        assert!(
            Instant::now() < deadline,
            "album download never reached the current track stream"
        );
        std::thread::sleep(Duration::from_millis(10));
    };
    assert_eq!(server.accepted.load(Ordering::SeqCst), 1);

    let started = Instant::now();
    assert!(jobs.cancel(&outer_id));
    let result = rx
        .recv_timeout(Duration::from_secs(2))
        .expect("album download must return promptly after cancellation");
    assert!(started.elapsed() < Duration::from_secs(2));
    worker.join().expect("album thread");
    let album = result.expect("album cancellation returns a result");
    assert!(album.cancelled);
    assert_eq!(album.downloaded, 0);
    assert_eq!(album.reused, 0);
    assert_eq!(album.failed, 0);
    assert!(album.errors.is_empty(), "{:?}", album.errors);
    assert_eq!(jobs.get(&outer_id).unwrap().state, JobState::Cancelled);
    assert_eq!(jobs.get(&inner_id).unwrap().state, JobState::Cancelled);
    assert_eq!(server.accepted.load(Ordering::SeqCst), 1);
    assert!(files_with_suffix(&downloads, ".part").is_empty());
    assert!(files_with_suffix(&downloads, "").is_empty());
    assert!(env
        .plugins
        .active_track_downloads
        .lock()
        .unwrap()
        .is_empty());
    assert!(env.db.saved_plugin_track_ids().unwrap().is_empty());
    for remote in ["one", "two"] {
        assert!(env
            .db
            .get_plugin_track_map(&format!("plugin://album-cancel/{remote}"))
            .unwrap()
            .is_none());
    }
}

#[test]
fn concurrent_identical_metadata_downloads_reserve_distinct_destinations() {
    use crate::db::Indexer;
    use crate::jobs::JobManager;

    let wav = Arc::new(build_wav_bytes(44_100, 1, 0.2));
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind concurrent server");
    let base_url = format!("http://{}", listener.local_addr().unwrap());
    let wav_srv = Arc::clone(&wav);
    let server = std::thread::spawn(move || {
        let mut streams = Vec::new();
        for _ in 0..2 {
            let (mut stream, _) = listener.accept().expect("accept download");
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut head = Vec::new();
            let mut buf = [0u8; 1024];
            while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                let read = std::io::Read::read(&mut stream, &mut buf).expect("read request");
                if read == 0 {
                    break;
                }
                head.extend_from_slice(&buf[..read]);
            }
            let response_head = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: audio/wav\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                wav_srv.len()
            );
            stream.write_all(response_head.as_bytes()).unwrap();
            stream.flush().unwrap();
            streams.push(stream);
        }
        std::thread::sleep(Duration::from_millis(150));
        for mut stream in streams {
            let _ = stream.write_all(&wav_srv);
            let _ = stream.flush();
        }
    });
    let env = TestEnv::new("dl-concurrent");
    install_js_download_plugin(
        &env,
        "dl-concurrent",
        &base_url,
        vec![PluginCapability::Download],
        r#"
            globalThis.plugin = {
                resolveStream(remoteId) {
                    return {
                        url: ciacco.config.get("baseUrl") + "/dl/" + remoteId + ".wav",
                        mime: "audio/wav"
                    };
                }
            };
        "#,
    );
    let jobs = Arc::new(JobManager::new());
    let downloads = env.paths.downloads_dir();
    let spawn_download = |remote_id: &str| {
        let plugins = Arc::clone(&env.plugins);
        let db = Arc::clone(&env.db);
        let jobs = Arc::clone(&jobs);
        let downloads = downloads.clone();
        let track = super::PluginTrack {
            remote_id: remote_id.into(),
            title: "Same Title".into(),
            artists: vec!["Same Artist".into()],
            album: "Same Album".into(),
            duration_ms: 200,
            ..Default::default()
        };
        std::thread::spawn(move || {
            let indexer = Indexer::new();
            super::downloader::download_plugin_track(
                &plugins,
                &db,
                &indexer,
                &jobs,
                &downloads,
                "dl-concurrent",
                &track,
                None,
            )
        })
    };
    let first_thread = spawn_download("remote-one");
    let second_thread = spawn_download("remote-two");
    let first = first_thread
        .join()
        .expect("first download thread")
        .expect("first concurrent download");
    let second = second_thread
        .join()
        .expect("second download thread")
        .expect("second concurrent download");
    server.join().expect("concurrent server thread");

    assert!(!first.reused_existing && !second.reused_existing);
    assert_ne!(
        first.local_path, second.local_path,
        "concurrent downloads with equal metadata must use distinct destinations"
    );
    assert!(Path::new(&first.local_path).is_file());
    assert!(Path::new(&second.local_path).is_file());
    assert!(fs::metadata(&first.local_path).unwrap().len() > 0);
    assert!(fs::metadata(&second.local_path).unwrap().len() > 0);

    let one = env
        .db
        .get_plugin_track_map("plugin://dl-concurrent/remote-one")
        .unwrap()
        .expect("first mapping");
    let two = env
        .db
        .get_plugin_track_map("plugin://dl-concurrent/remote-two")
        .unwrap()
        .expect("second mapping");
    let one_id = one.local_track_id.expect("first local track");
    let two_id = two.local_track_id.expect("second local track");
    assert_ne!(one_id, two_id);
    let one_path = env.db.get_track_by_id(one_id).unwrap().unwrap().path;
    let two_path = env.db.get_track_by_id(two_id).unwrap().unwrap().path;
    assert_eq!(one_path, first.local_path);
    assert_eq!(two_path, second.local_path);
    assert_eq!(env.db.saved_plugin_track_ids().unwrap().len(), 2);
    assert!(files_with_suffix(&downloads, ".part").is_empty());
    assert!(env
        .plugins
        .active_track_downloads
        .lock()
        .unwrap()
        .is_empty());
}

#[test]
fn download_rename_failure_removes_part_file_and_releases_reservation() {
    use crate::db::Indexer;
    use crate::jobs::JobManager;

    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind rename server");
    let base_url = format!("http://{}", listener.local_addr().unwrap());
    let (gate_tx, gate_rx) = mpsc::channel::<()>();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept rename server");
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut head = Vec::new();
        let mut buf = [0u8; 1024];
        while !head.windows(4).any(|w| w == b"\r\n\r\n") {
            let read = std::io::Read::read(&mut stream, &mut buf).expect("read request");
            if read == 0 {
                break;
            }
            head.extend_from_slice(&buf[..read]);
        }
        let prefix = b"HTTP/1.1 200 OK\r\nContent-Type: audio/wav\r\nContent-Length: 1024\r\nConnection: close\r\n\r\n";
        stream.write_all(prefix).unwrap();
        stream.write_all(&[0x11u8; 128]).unwrap();
        stream.flush().unwrap();
        let _ = gate_rx.recv_timeout(Duration::from_secs(5));
        let _ = stream.write_all(&[0x22u8; 1024 - 128]);
        let _ = stream.flush();
    });
    let env = TestEnv::new("dl-rename-failure");
    install_js_download_plugin(
        &env,
        "dl-rename-failure",
        &base_url,
        vec![PluginCapability::Download],
        r#"
            globalThis.plugin = {
                resolveStream() {
                    return { url: ciacco.config.get("baseUrl") + "/dl/rename.wav", mime: "audio/wav" };
                }
            };
        "#,
    );
    let downloads = env.paths.downloads_dir();
    let jobs = Arc::new(JobManager::new());
    let track = super::PluginTrack {
        remote_id: "rename-1".into(),
        title: "Rename Target".into(),
        artists: vec!["Artist".into()],
        album: "Album".into(),
        ..Default::default()
    };
    let (tx, rx) = mpsc::channel();
    let worker = {
        let plugins = Arc::clone(&env.plugins);
        let db = Arc::clone(&env.db);
        let jobs = Arc::clone(&jobs);
        let downloads = downloads.clone();
        let track = track.clone();
        std::thread::spawn(move || {
            let indexer = Indexer::new();
            let result = super::downloader::download_plugin_track(
                &plugins,
                &db,
                &indexer,
                &jobs,
                &downloads,
                "dl-rename-failure",
                &track,
                None,
            );
            let _ = tx.send(result);
        })
    };
    let deadline = Instant::now() + Duration::from_secs(5);
    let part = loop {
        if let Some(part) = files_with_suffix(&downloads, ".part").into_iter().next() {
            break part;
        }
        assert!(Instant::now() < deadline, "part file was not created");
        std::thread::sleep(Duration::from_millis(10));
    };
    let name = part.file_name().unwrap().to_string_lossy().into_owned();
    let marker = format!(".{}.", std::process::id());
    let idx = name.rfind(&marker).expect("part name contains pid");
    let dest = part.parent().unwrap().join(&name[..idx]);
    fs::create_dir(&dest).expect("block rename destination with a directory");
    gate_tx.send(()).unwrap();

    let result = rx
        .recv_timeout(Duration::from_secs(3))
        .expect("rename failure must finish the download");
    worker.join().expect("download thread");
    server.join().expect("rename server thread");
    assert!(result.is_err());
    assert!(dest.is_dir(), "blocking directory must remain");
    assert!(
        files_with_suffix(&downloads, ".part").is_empty(),
        "part file must be removed when rename fails"
    );
    assert!(files_with_suffix(&downloads, "").is_empty());
    assert!(env.db.saved_plugin_track_ids().unwrap().is_empty());
    assert!(env
        .plugins
        .active_track_downloads
        .lock()
        .unwrap()
        .is_empty());
}

#[test]
fn download_redirect_does_not_forward_plugin_headers_cross_origin() {
    use crate::db::Indexer;
    use crate::jobs::JobManager;

    let wav = Arc::new(build_wav_bytes(44_100, 1, 0.2));
    let final_headers = Arc::new(Mutex::new(
        Vec::<std::collections::HashMap<String, String>>::new(),
    ));
    let recorded_final = Arc::clone(&final_headers);
    let wav_final = Arc::clone(&wav);
    let second = spawn_test_server(move |target, headers, _| {
        recorded_final.lock().unwrap().push(headers);
        if target == "/redirected.wav" {
            (
                200,
                vec![("Content-Type".into(), "audio/wav".into())],
                (*wav_final).clone(),
            )
        } else {
            (404, Vec::new(), b"missing".to_vec())
        }
    });
    let second_url = second.base_url.clone();
    let first_headers = Arc::new(Mutex::new(
        Vec::<std::collections::HashMap<String, String>>::new(),
    ));
    let recorded_first = Arc::clone(&first_headers);
    let first = spawn_test_server(move |target, headers, _| {
        recorded_first.lock().unwrap().push(headers);
        if target == "/start.wav" {
            (
                302,
                vec![("Location".into(), format!("{second_url}/redirected.wav"))],
                Vec::new(),
            )
        } else {
            (404, Vec::new(), b"missing".to_vec())
        }
    });
    let env = TestEnv::new("dl-cross-origin");
    install_js_download_plugin(
        &env,
        "dl-cross-origin",
        &first.base_url,
        vec![PluginCapability::Download],
        r#"
            globalThis.plugin = {
                resolveStream() {
                    return {
                        url: ciacco.config.get("baseUrl") + "/start.wav",
                        headers: {
                            "Authorization": "Bearer cross-origin-secret",
                            "Cookie": "session=secret-cookie",
                            "X-Stream-Token": "stream-secret",
                            "X-Plugin-Header": "plugin-value"
                        },
                        mime: "audio/wav"
                    };
                }
            };
        "#,
    );
    let jobs = JobManager::new();
    let indexer = Indexer::new();
    let track = super::PluginTrack {
        remote_id: "redirect-1".into(),
        title: "Redirected".into(),
        artists: vec!["Artist".into()],
        album: "Album".into(),
        ..Default::default()
    };
    let downloaded = super::downloader::download_plugin_track(
        &env.plugins,
        &env.db,
        &indexer,
        &jobs,
        &env.paths.downloads_dir(),
        "dl-cross-origin",
        &track,
        None,
    )
    .expect("redirected download");
    assert!(Path::new(&downloaded.local_path).is_file());

    let first_headers = first_headers.lock().unwrap();
    assert_eq!(first_headers.len(), 1);
    assert_eq!(
        first_headers[0].get("authorization").map(String::as_str),
        Some("Bearer cross-origin-secret")
    );
    assert_eq!(
        first_headers[0].get("x-stream-token").map(String::as_str),
        Some("stream-secret")
    );
    assert!(first_headers[0].contains_key("range"));
    let final_headers = final_headers.lock().unwrap();
    assert_eq!(final_headers.len(), 1);
    for sensitive in [
        "authorization",
        "cookie",
        "x-stream-token",
        "x-plugin-header",
    ] {
        assert!(
            !final_headers[0].contains_key(sensitive),
            "cross-origin redirect forwarded {sensitive}"
        );
    }
    assert!(final_headers[0].contains_key("range"));
}

#[test]
fn download_same_origin_redirect_keeps_plugin_headers() {
    use crate::db::Indexer;
    use crate::jobs::JobManager;

    let wav = Arc::new(build_wav_bytes(44_100, 1, 0.2));
    let landing = Arc::new(Mutex::new(
        Vec::<std::collections::HashMap<String, String>>::new(),
    ));
    let recorded = Arc::clone(&landing);
    let wav_srv = Arc::clone(&wav);
    let server = spawn_test_server(move |target, headers, _| {
        if target == "/start.wav" {
            (
                302,
                vec![("Location".into(), "/landing.wav".into())],
                Vec::new(),
            )
        } else if target == "/landing.wav" {
            recorded.lock().unwrap().push(headers);
            (
                200,
                vec![("Content-Type".into(), "audio/wav".into())],
                (*wav_srv).clone(),
            )
        } else {
            (404, Vec::new(), b"missing".to_vec())
        }
    });
    let env = TestEnv::new("dl-same-origin");
    install_js_download_plugin(
        &env,
        "dl-same-origin",
        &server.base_url,
        vec![PluginCapability::Download],
        r#"
            globalThis.plugin = {
                resolveStream() {
                    return {
                        url: ciacco.config.get("baseUrl") + "/start.wav",
                        headers: {
                            "Authorization": "Bearer same-origin-secret",
                            "X-Stream-Token": "stream-secret"
                        },
                        mime: "audio/wav"
                    };
                }
            };
        "#,
    );
    let jobs = JobManager::new();
    let indexer = Indexer::new();
    let track = super::PluginTrack {
        remote_id: "redirect-2".into(),
        title: "Same Origin".into(),
        artists: vec!["Artist".into()],
        album: "Album".into(),
        ..Default::default()
    };
    let downloaded = super::downloader::download_plugin_track(
        &env.plugins,
        &env.db,
        &indexer,
        &jobs,
        &env.paths.downloads_dir(),
        "dl-same-origin",
        &track,
        None,
    )
    .expect("same-origin redirect download");
    assert!(Path::new(&downloaded.local_path).is_file());
    let landing = landing.lock().unwrap();
    assert_eq!(landing.len(), 1);
    assert_eq!(
        landing[0].get("authorization").map(String::as_str),
        Some("Bearer same-origin-secret")
    );
    assert_eq!(
        landing[0].get("x-stream-token").map(String::as_str),
        Some("stream-secret")
    );
    assert!(landing[0].contains_key("range"));
}

#[test]
fn playlist_import_preview_matches_local_first_and_queries_only_authorized_metadata() {
    use super::playlist_import_match::{PlaylistMatchKind, PlaylistMatchSource};
    use super::playlist_import_parse::{PlaylistImportEntry, PlaylistProvenance};
    use std::sync::atomic::AtomicBool;

    let env = TestEnv::new("playlist-preview");
    let local_path = env
        .root
        .join("synthetic-local.flac")
        .to_string_lossy()
        .into_owned();
    let local_id = {
        let conn = env.db.lock_conn().unwrap();
        conn.execute(
            "INSERT INTO Track(Path,TrackTitle,Artists,AlbumTitle,Duration) VALUES(?1,?2,?3,?4,?5)",
            rusqlite::params![
                &local_path,
                "Local Fixture",
                ";Local Artist;",
                "Local Album",
                180000
            ],
        )
        .unwrap();
        // This raw synthetic fixture intentionally bypasses the indexer,
        // including its SafePath normalization.
        conn.last_insert_rowid()
    };
    // A malformed remote path with corroborated metadata must not suppress
    // the explicit provider lookup by masquerading as a local file.
    env.db
        .lock_conn()
        .unwrap()
        .execute(
            "INSERT INTO Track(Path,TrackTitle,Artists,AlbumTitle,Duration) VALUES(?1,?2,?3,?4,?5)",
            rusqlite::params![
                "plugin://broken",
                "Remote Fixture",
                ";Remote Artist;",
                "Remote Album",
                180000
            ],
        )
        .unwrap();
    let mut manifest = sample_js_manifest("preview-source", vec![], false);
    manifest.capabilities = vec![PluginCapability::Search, PluginCapability::Stream];
    let package = env.root.join("preview-package");
    write_test_plugin(
        &package,
        &manifest,
        r#"
        globalThis.plugin = {
            search(query) {
                if (query.startsWith("Broken")) throw new Error("Synthetic lookup failure");
                return {items: [{kind: "track", remoteId: "OpaqueCase",
                    title: "Remote Fixture", artists: ["Remote Artist"],
                    album: "Remote Album", durationMs: 180000}]};
            },
            resolveStream() { throw new Error("Preview must never resolve a stream"); }
        };
    "#,
    );
    env.plugins.install_from_dir(&package).unwrap();
    env.plugins.set_enabled(&manifest.id, true).unwrap();
    let provider_ids = vec![manifest.id.clone()];
    let make_entry = |position, title: &str, artist: &str, album: &str| PlaylistImportEntry {
        position,
        title: title.into(),
        artists: vec![artist.into()],
        album: Some(album.into()),
        duration_ms: Some(180_000),
        isrc: None,
        version: None,
        provenance: PlaylistProvenance::Csv,
    };
    let local_input = make_entry(0, "Local Fixture", "Local Artist", "Local Album");
    let remote_input = make_entry(1, "Remote Fixture", "Remote Artist", "Remote Album");
    let cancel = AtomicBool::new(false);
    let result = env
        .plugins
        .preview_playlist_import_matches(
            &[local_input.clone(), remote_input.clone()],
            &provider_ids,
            &cancel,
        )
        .unwrap();
    assert_eq!(result.remote_queries, 1);
    assert_eq!(result.remote_attempts, 1);
    // Native schemas have no authoritative ISRC evidence; high metadata
    // confidence is a local/remote proposal, never an automatic identity.
    assert_eq!(result.rows[0].kind, PlaylistMatchKind::ProbableMatch);
    assert_eq!(
        result.rows[0].alternatives[0].candidate.source,
        PlaylistMatchSource::Local { track_id: local_id }
    );
    assert_eq!(result.rows[0].selected, None);
    assert!(!result.rows[0].remote_candidates_partial);
    assert_eq!(result.rows[1].kind, PlaylistMatchKind::ProbableMatch);
    assert_eq!(
        result.rows[1].alternatives[0].candidate.source,
        PlaylistMatchSource::Remote {
            plugin_id: manifest.id.clone(),
            remote_id: "OpaqueCase".into(),
        }
    );
    assert_eq!(result.rows[1].selected, None);
    assert_eq!(env.db.count_tracks().unwrap(), 2);
    assert!(env
        .db
        .get_plugin_track_map("plugin://preview-source/OpaqueCase")
        .unwrap()
        .is_none());

    let mut repeated = remote_input.clone();
    repeated.position = 17;
    repeated.provenance = PlaylistProvenance::Json;
    let mut divergent = repeated.clone();
    divergent.position = 18;
    divergent.duration_ms = Some(500_000);
    let duplicates = env
        .plugins
        .preview_playlist_import_matches(
            &[remote_input.clone(), repeated, divergent],
            &provider_ids,
            &cancel,
        )
        .unwrap();
    assert_eq!(duplicates.remote_queries, 1);
    assert_eq!(duplicates.remote_attempts, 1);
    assert_eq!(duplicates.remote_cache_hits, 2);
    assert_eq!(
        duplicates
            .rows
            .iter()
            .map(|row| row.position)
            .collect::<Vec<_>>(),
        [1, 17, 18]
    );
    assert_eq!(duplicates.rows[0].provenance, PlaylistProvenance::Csv);
    assert_eq!(duplicates.rows[1].provenance, PlaylistProvenance::Json);
    assert_eq!(duplicates.rows[0].kind, PlaylistMatchKind::ProbableMatch);
    assert_eq!(duplicates.rows[1].kind, PlaylistMatchKind::ProbableMatch);
    // A reused candidate is scored separately for each occurrence.
    assert_eq!(duplicates.rows[2].kind, PlaylistMatchKind::Unmatched);

    let failed_entry = make_entry(3, "Broken", "Remote Artist", "Remote Album");
    let failures = env
        .plugins
        .preview_playlist_import_matches(
            &[failed_entry.clone(), failed_entry],
            &provider_ids,
            &cancel,
        )
        .unwrap();
    assert_eq!(failures.remote_queries, 2);
    assert_eq!(failures.remote_failures, 2);
    assert_eq!(failures.remote_cache_hits, 0);
    assert!(failures
        .rows
        .iter()
        .all(|row| row.remote_candidates_partial));

    let budget_inputs: Vec<_> = (0..80)
        .map(|position| {
            let mut input = remote_input.clone();
            input.position = position;
            input.title = format!("Remote Fixture {position}");
            input
        })
        .collect();
    let bounded = env
        .plugins
        .preview_playlist_import_matches(&budget_inputs, &provider_ids, &cancel)
        .unwrap();
    assert_eq!(bounded.remote_attempts, 64);
    assert_eq!(bounded.remote_queries, 64);
    assert!(bounded.remote_budget_exhausted);
    assert!(bounded.rows[79].remote_candidates_partial);

    env.settings
        .patch(SettingsPatch {
            internet_enabled: Some(false),
            ..Default::default()
        })
        .unwrap();
    let offline = env
        .plugins
        .preview_playlist_import_matches(
            &[local_input, remote_input.clone()],
            &provider_ids,
            &cancel,
        )
        .unwrap();
    assert!(offline.offline);
    assert_eq!(offline.remote_queries, 0);
    assert_eq!(offline.rows[0].kind, PlaylistMatchKind::ProbableMatch);
    assert_eq!(offline.rows[1].kind, PlaylistMatchKind::Unmatched);

    cancel.store(true, std::sync::atomic::Ordering::Release);
    let cancelled = env
        .plugins
        .preview_playlist_import_matches(&[remote_input], &provider_ids, &cancel)
        .unwrap();
    assert!(cancelled.cancelled);
    assert!(cancelled.rows.is_empty());
    assert_eq!(cancelled.remote_queries, 0);
}
