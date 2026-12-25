use std::collections::HashMap;
use std::fs;
use std::io::{Cursor, ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ciacco_core::contracts::{AppPaths, CoreBootConfig, CoreError, NullEventSink};
use ciacco_core::plugins::{
    PluginSearchItem, PluginTrack, PluginUserLibraryKind, PluginUserLibraryPage,
};
use ciacco_core::CiaccoCore;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

type Handler =
    dyn Fn(&str, &HashMap<String, String>, &[u8]) -> (u16, Vec<u8>) + Send + Sync + 'static;

struct MockServer {
    base_url: String,
    stop: Arc<std::sync::atomic::AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl MockServer {
    fn start(
        handler: impl Fn(&str, &HashMap<String, String>, &[u8]) -> (u16, Vec<u8>)
            + Send
            + Sync
            + 'static,
    ) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind loopback");
        listener.set_nonblocking(true).expect("nonblocking");
        let base_url = format!("http://{}", listener.local_addr().expect("addr"));
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stop_flag = Arc::clone(&stop);
        let handler: Arc<Handler> = Arc::new(handler);
        let handle = thread::spawn(move || {
            while !stop_flag.load(Ordering::Acquire) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                        let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
                        if let Some((target, headers, body)) = read_request(&mut stream) {
                            let (status, response) = handler(&target, &headers, &body);
                            write_response(&mut stream, status, &response);
                        }
                    }
                    Err(error) if error.kind() == ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(2));
                    }
                    Err(_) => break,
                }
            }
        });
        Self {
            base_url,
            stop,
            handle: Some(handle),
        }
    }
}

impl Drop for MockServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn read_request(stream: &mut TcpStream) -> Option<(String, HashMap<String, String>, Vec<u8>)> {
    let mut raw = Vec::new();
    let mut buffer = [0u8; 4096];
    let header_end = loop {
        let read = stream.read(&mut buffer).ok()?;
        if read == 0 {
            return None;
        }
        raw.extend_from_slice(&buffer[..read]);
        if let Some(position) = raw.windows(4).position(|bytes| bytes == b"\r\n\r\n") {
            break position + 4;
        }
        if raw.len() > 64 * 1024 {
            return None;
        }
    };
    let head = String::from_utf8_lossy(&raw[..header_end]);
    let mut lines = head.split("\r\n");
    let mut request_line = lines.next()?.split_whitespace();
    let method = request_line.next()?;
    let target = request_line.next()?;
    let mut headers = HashMap::new();
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_string());
        }
    }
    let length = headers
        .get("content-length")
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(0);
    let mut body = raw[header_end..].to_vec();
    while body.len() < length {
        let read = stream.read(&mut buffer).ok()?;
        if read == 0 {
            break;
        }
        body.extend_from_slice(&buffer[..read]);
    }
    body.truncate(length);
    Some((format!("{method} {target}"), headers, body))
}

fn write_response(stream: &mut TcpStream, status: u16, body: &[u8]) {
    let head = format!(
        "HTTP/1.1 {status} Fixture\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn json_body(status: u16, value: Value) -> (u16, Vec<u8>) {
    (status, serde_json::to_vec(&value).expect("serialize json"))
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn js_manifest(id: &str, version: &str, default_enabled: bool) -> Value {
    json!({
        "id": id,
        "name": format!("Fixture {id}"),
        "version": version,
        "apiVersion": 1,
        "runtime": "js",
        "entry": "index.js",
        "capabilities": ["search"],
        "allowedDomains": [],
        "allowLocalhost": false,
        "defaultEnabled": default_enabled
    })
}

fn plugin_zip(manifest: &Value, script: &str) -> Vec<u8> {
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut writer = ZipWriter::new(&mut cursor);
        let options = SimpleFileOptions::default();
        writer
            .start_file("manifest.json", options)
            .expect("start manifest");
        writer
            .write_all(&serde_json::to_vec(manifest).expect("serialize manifest"))
            .expect("write manifest");
        writer.start_file("index.js", options).expect("start entry");
        writer.write_all(script.as_bytes()).expect("write entry");
        writer.finish().expect("finish zip");
    }
    cursor.into_inner()
}

fn write_dir_package(dir: &std::path::Path, manifest: &Value, script: &str) {
    fs::create_dir_all(dir).expect("create plugin dir");
    fs::write(
        dir.join("manifest.json"),
        serde_json::to_vec(manifest).expect("serialize manifest"),
    )
    .expect("write manifest");
    fs::write(dir.join("index.js"), script).expect("write entry");
}

fn catalogue_entry_for(
    manifest: &Value,
    download_url: &str,
    sha256: &str,
) -> ciacco_core::plugins::RegistryEntry {
    let mut entry = manifest.clone();
    entry["downloadUrl"] = Value::String(download_url.to_string());
    entry["sha256"] = Value::String(sha256.to_string());
    serde_json::from_value(entry).expect("derive catalogue entry from reviewed manifest")
}

fn synthetic_wav() -> Vec<u8> {
    let sample_rate = 44_100u32;
    let channels = 1u16;
    let frames = 8_192u32;
    let bits_per_sample = 16u16;
    let block_align = channels * (bits_per_sample / 8);
    let data_size = frames * block_align as u32;
    let mut out = Vec::with_capacity(44 + data_size as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_size).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    let byte_rate = sample_rate * channels as u32 * (bits_per_sample as u32 / 8);
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&bits_per_sample.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_size.to_le_bytes());
    for sample_index in 0..frames {
        let sample =
            ((2.0 * std::f32::consts::PI * 440.0 * sample_index as f32 / sample_rate as f32).sin()
                * 12_000.0) as i16;
        for _ in 0..channels {
            out.extend_from_slice(&sample.to_le_bytes());
        }
    }
    out
}

struct CoreFixture {
    root: PathBuf,
    core: Option<Arc<CiaccoCore>>,
}

impl CoreFixture {
    fn new(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let root = std::env::temp_dir().join(format!(
            "ciacco-core-ui-ops-{label}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&root).expect("create temp root");
        let paths = AppPaths::from_root(root.join("app"), root.join("playlists"));
        let core = CiaccoCore::boot_desktop(
            paths,
            CoreBootConfig {
                enable_audio: false,
                enable_agent_api: false,
                enable_sync: false,
            },
            Arc::new(NullEventSink),
        )
        .expect("boot core");
        Self {
            root,
            core: Some(core),
        }
    }

    fn core(&self) -> &Arc<CiaccoCore> {
        self.core.as_ref().expect("core available")
    }

    fn install_plugin(
        &self,
        plugin_id: &str,
        base_url: &str,
        capabilities: &[&str],
        enabled: bool,
        secret: Option<&str>,
    ) {
        let source = self.root.join(format!("package-{plugin_id}"));
        fs::create_dir_all(&source).expect("create plugin package");
        let manifest = json!({
            "id": plugin_id,
            "name": format!("Fixture {plugin_id}"),
            "version": "1.0.0",
            "apiVersion": 1,
            "runtime": "http",
            "capabilities": capabilities,
            "allowedDomains": [],
            "allowLocalhost": true,
            "defaultEnabled": false
        });
        fs::write(
            source.join("manifest.json"),
            serde_json::to_vec_pretty(&manifest).expect("manifest json"),
        )
        .expect("write manifest");
        self.core()
            .plugins
            .install_from_dir(&source)
            .expect("install fixture");
        let mut config = json!({ "baseUrl": base_url });
        if let Some(secret) = secret {
            config["apiToken"] = Value::String(secret.to_string());
        }
        self.core()
            .set_plugin_config(plugin_id, config, Some(enabled))
            .expect("configure fixture");
    }
}

impl Drop for CoreFixture {
    fn drop(&mut self) {
        if let Some(core) = self.core.take() {
            core.shutdown();
            drop(core);
        }
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn remote_catalog_lyrics_and_stream_wrappers_validate_and_redact_secrets() {
    let request_log = Arc::new(Mutex::new(Vec::<String>::new()));
    let log_for_handler = Arc::clone(&request_log);
    let server = MockServer::start(move |target, headers, body| {
        log_for_handler
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .push(target.to_string());
        let host = headers.get("host").cloned().unwrap_or_default();
        let origin = format!("http://{host}");
        match target {
            "GET /v1/health" => json_body(200, json!({ "status": "ok" })),
            "GET /v1/home" => json_body(
                200,
                json!({
                    "shelves": [{
                        "id": "for-you",
                        "title": "Para ti",
                        "items": [
                            {
                                "kind": "track",
                                "remoteId": "track-1",
                                "title": "Tema",
                                "artists": ["Ana"],
                                "durationMs": 1000,
                                "artworkUrl": format!("{origin}/v1/artwork/ok.jpg")
                            },
                            {
                                "kind": "track",
                                "remoteId": "track-2",
                                "title": "Fuera",
                                "artists": ["Ana"],
                                "durationMs": 1200,
                                "artworkUrl": "https://outside.invalid/cover.jpg"
                            }
                        ]
                    }]
                }),
            ),
            "GET /v1/search?q=nina&kind=track&page=1" => json_body(
                200,
                json!({
                    "items": [{
                        "kind": "track",
                        "remoteId": "track-1",
                        "title": "Tema",
                        "artists": ["Ana"],
                        "durationMs": 1000,
                        "artworkUrl": "https://outside.invalid/result.jpg"
                    }]
                }),
            ),
            "GET /v1/artists/art-1" => json_body(
                200,
                json!({
                    "artist": { "remoteId": "art-1", "name": "Ana" },
                    "description": "Biografía",
                    "tracks": [],
                    "albums": [{ "remoteId": "alb-1", "title": "Uno" }],
                    "playlists": [],
                    "similarArtists": [],
                    "radioId": "radio-art"
                }),
            ),
            "GET /v1/artists/art-1/tracks?page=0" => json_body(
                200,
                json!({
                    "tracks": [{
                        "remoteId": "art-track",
                        "title": "De artista",
                        "artists": ["Ana"],
                        "durationMs": 900
                    }],
                    "nextPage": null,
                    "coverage": "published",
                    "incomplete": false
                }),
            ),
            "GET /v1/albums/alb-1" => json_body(
                200,
                json!({
                    "album": {
                        "remoteId": "alb-1",
                        "title": "Uno",
                        "artists": ["Ana"],
                        "year": 2026
                    },
                    "tracks": [{
                        "remoteId": "alb-track",
                        "title": "De álbum",
                        "artists": ["Ana"],
                        "durationMs": 900
                    }]
                }),
            ),
            "GET /v1/playlists/pl-1" => json_body(
                200,
                json!({
                    "playlist": { "remoteId": "pl-1", "title": "Lista" },
                    "tracks": [{
                        "remoteId": "pl-track",
                        "title": "De lista",
                        "artists": ["Ana"],
                        "durationMs": 800
                    }],
                    "incomplete": true
                }),
            ),
            "GET /v1/related/track-1" => json_body(
                200,
                json!({
                    "tracks": [{
                        "remoteId": "related-track",
                        "title": "Relacionada",
                        "artists": ["Ana"],
                        "durationMs": 700
                    }],
                    "otherVersions": [],
                    "albums": [],
                    "artists": [],
                    "playlists": []
                }),
            ),
            "GET /v1/radio/track/track-1?page=0" => json_body(
                200,
                json!({
                    "tracks": [{
                        "remoteId": "radio-track",
                        "title": "Radio",
                        "artists": ["Ana"],
                        "durationMs": 600
                    }],
                    "nextPage": null
                }),
            ),
            "GET /v1/lyrics/track-1" => json_body(
                200,
                json!({
                    "remoteId": "track-1",
                    "body": "",
                    "lrc": "[00:01.00]Hola\n[00:02.50]Mundo",
                    "footer": "Synthetic"
                }),
            ),
            "POST /v1/streams/resolve" => {
                let request: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
                if request.get("remoteId").and_then(Value::as_str) != Some("track-1")
                    || request.get("quality").and_then(Value::as_str) != Some("lossless")
                {
                    return json_body(400, json!({ "error": "unexpected resolve payload" }));
                }
                json_body(
                    200,
                    json!({
                        "url": format!("{origin}/media/track-1.wav"),
                        "headers": {
                            "Authorization": "Bearer synthetic-header-secret",
                            "X-Plugin-Auth": "synthetic-plugin-secret"
                        },
                        "mime": "audio/wav",
                        "bitrate": 1411,
                        "loudnessDb": 7.5,
                        "durationMs": 1000,
                        "source": "Synthetic source"
                    }),
                )
            }
            _ => json_body(404, json!({ "error": "missing" })),
        }
    });

    let fixture = CoreFixture::new("remote");
    let core = fixture.core();
    let secret = "config-secret-sentinel";
    fixture.install_plugin(
        "ui-remote",
        &server.base_url,
        &[
            "home",
            "search",
            "artist_tracks",
            "lyrics",
            "stream",
            "health",
        ],
        true,
        Some(secret),
    );

    let info = core.plugin_info("ui-remote").expect("plugin info");
    assert_eq!(info.manifest.id, "ui-remote");
    assert!(info.enabled);
    let serialized_info = serde_json::to_string(&info).expect("serialize info");
    assert!(!serialized_info.contains(secret));
    assert_eq!(
        info.config.get("apiToken").and_then(Value::as_str),
        Some("********")
    );
    assert_eq!(
        core.plugin_health("ui-remote").expect("health").status,
        ciacco_core::plugins::PluginHealthStatus::Ok
    );

    let home = core.plugin_home("ui-remote").expect("remote home");
    assert_eq!(home.shelves.len(), 1);
    assert_eq!(home.shelves[0].items.len(), 2);
    match &home.shelves[0].items[0] {
        PluginSearchItem::Track(track) => {
            assert_eq!(track.remote_id, "track-1");
            assert_eq!(
                track.artwork_url.as_deref(),
                Some(format!("{}/v1/artwork/ok.jpg", server.base_url).as_str())
            );
        }
        other => panic!("expected track home item, got {other:?}"),
    }
    match &home.shelves[0].items[1] {
        PluginSearchItem::Track(track) => assert!(track.artwork_url.is_none()),
        other => panic!("expected track home item, got {other:?}"),
    }

    let search = core
        .plugin_search("ui-remote", " nina ", "", 1)
        .expect("remote search");
    assert_eq!(search.items.len(), 1);
    match &search.items[0] {
        PluginSearchItem::Track(track) => {
            assert_eq!(track.remote_id, "track-1");
            assert!(track.artwork_url.is_none());
        }
        other => panic!("expected track search item, got {other:?}"),
    }
    assert_eq!(
        *request_log
            .lock()
            .unwrap_or_else(|poison| poison.into_inner()),
        vec![
            "GET /v1/health",
            "GET /v1/home",
            "GET /v1/search?q=nina&kind=track&page=1"
        ]
    );

    let requests_before_invalid = request_log
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .len();
    for result in [
        core.plugin_search("ui-remote", "", "track", 0).map(|_| ()),
        core.plugin_search("ui-remote", &"x".repeat(513), "track", 0)
            .map(|_| ()),
        core.plugin_search("ui-remote", "nina", "video", 0)
            .map(|_| ()),
        core.plugin_search("ui-remote", "nina", "track", 1001)
            .map(|_| ()),
        core.plugin_album("ui-remote", " bad ").map(|_| ()),
        core.plugin_playlist("ui-remote", "").map(|_| ()),
        core.plugin_lyrics("ui-remote", &"x".repeat(513))
            .map(|_| ()),
        core.resolve_plugin_uri("https://outside.invalid/track", None)
            .map(|_| ()),
        core.resolve_plugin_uri("plugin://ui-remote/bad\nid", None)
            .map(|_| ()),
        core.resolve_plugin_uri("plugin://ui-remote/track-1", Some("bad\nquality"))
            .map(|_| ()),
    ] {
        assert!(matches!(result, Err(CoreError::InvalidArgument(_))));
    }
    assert_eq!(
        request_log
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .len(),
        requests_before_invalid
    );

    let artist = core
        .plugin_artist("ui-remote", "art-1")
        .expect("artist detail");
    assert_eq!(artist.artist.name, "Ana");
    assert_eq!(artist.albums[0].remote_id, "alb-1");
    let artist_tracks = core
        .plugin_artist_tracks("ui-remote", "art-1", 0)
        .expect("artist tracks");
    assert_eq!(artist_tracks.tracks[0].remote_id, "art-track");
    let album = core
        .plugin_album("ui-remote", "alb-1")
        .expect("album detail");
    assert_eq!(album.album.title, "Uno");
    assert_eq!(album.tracks[0].remote_id, "alb-track");
    let playlist = core
        .plugin_playlist("ui-remote", "pl-1")
        .expect("playlist detail");
    assert_eq!(playlist.playlist.title, "Lista");
    assert!(playlist.incomplete);
    let related = core
        .plugin_related("ui-remote", "track-1")
        .expect("related");
    assert_eq!(related.tracks[0].remote_id, "related-track");
    let radio = core
        .plugin_radio("ui-remote", "track", "track-1", 0)
        .expect("radio");
    assert_eq!(radio.tracks[0].remote_id, "radio-track");

    let lyrics = core
        .plugin_lyrics("ui-remote", "track-1")
        .expect("plugin lyrics");
    assert_eq!(lyrics.text, "Hola\nMundo");
    assert_eq!(lyrics.footer, "Synthetic");
    assert!(lyrics.is_synced);
    assert_eq!(lyrics.lines.len(), 2);
    assert_eq!(lyrics.lines[0].time_ms, 1_000);

    let resolved = core
        .resolve_plugin_uri("plugin://ui-remote/track-1", Some("lossless"))
        .expect("resolve plugin uri");
    assert_eq!(
        resolved.url,
        format!("{}/media/track-1.wav", server.base_url)
    );
    assert_eq!(resolved.mime.as_deref(), Some("audio/wav"));
    assert_eq!(resolved.bitrate, Some(1_411));
    assert_eq!(resolved.loudness_db, Some(7.5));
    assert_eq!(resolved.duration_ms, Some(1_000));
    assert_eq!(resolved.source.as_deref(), Some("Synthetic source"));
    assert!(resolved.headers.is_empty());
    let serialized_stream = serde_json::to_string(&resolved).expect("serialize stream");
    assert!(!serialized_stream.contains("synthetic-header-secret"));
    assert!(!serialized_stream.contains("synthetic-plugin-secret"));

    fixture.install_plugin("ui-search-only", &server.base_url, &["search"], true, None);
    fixture.install_plugin("ui-no-search", &server.base_url, &["home"], true, None);
    let before_missing_capabilities = request_log
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .len();
    for result in [
        core.plugin_home("ui-search-only").map(|_| ()),
        core.plugin_lyrics("ui-search-only", "track-1").map(|_| ()),
        core.plugin_artist("ui-no-search", "art-1").map(|_| ()),
        core.plugin_search("ui-no-search", "nina", "track", 0)
            .map(|_| ()),
        core.resolve_plugin_uri("plugin://ui-search-only/track-1", None)
            .map(|_| ()),
    ] {
        match result {
            Err(CoreError::Conflict(message)) => {
                assert!(message.contains("manifest.json"), "{message}");
            }
            other => panic!("expected missing capability conflict, got {other:?}"),
        }
    }
    fixture.install_plugin(
        "ui-disabled",
        &server.base_url,
        &["home", "search"],
        false,
        None,
    );
    for result in [
        core.plugin_home("ui-disabled").map(|_| ()),
        core.plugin_search("ui-disabled", "nina", "track", 0)
            .map(|_| ()),
    ] {
        match result {
            Err(CoreError::Conflict(message)) => assert!(message.contains("disabled"), "{message}"),
            other => panic!("expected disabled conflict, got {other:?}"),
        }
    }
    assert!(matches!(
        core.plugin_info("missing-plugin"),
        Err(CoreError::NotFound(_))
    ));
    assert!(matches!(
        core.plugin_home("missing-plugin"),
        Err(CoreError::NotFound(_))
    ));
    assert_eq!(
        request_log
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .len(),
        before_missing_capabilities
    );
}

#[test]
fn account_and_auth_wrappers_keep_device_flow_public_and_cancel_on_logout() {
    let phase = Arc::new(AtomicU64::new(0));
    let request_log = Arc::new(Mutex::new(Vec::<String>::new()));
    let phase_for_handler = Arc::clone(&phase);
    let log_for_handler = Arc::clone(&request_log);
    let server = MockServer::start(move |target, _headers, _body| {
        log_for_handler
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .push(target.to_string());
        match target {
            "GET /v1/auth/status" => match phase_for_handler.load(Ordering::Acquire) {
                0 => json_body(
                    200,
                    json!({
                        "authenticated": false,
                        "state": "idle",
                        "accessToken": "synthetic-status-token"
                    }),
                ),
                1 => json_body(
                    200,
                    json!({
                        "authenticated": false,
                        "state": "pending",
                        "method": "device",
                        "verificationUrl": "https://auth.example.invalid/device",
                        "userCode": "ABCD-1234",
                        "expiresIn": 600,
                        "accessToken": "synthetic-status-token"
                    }),
                ),
                2 => json_body(
                    200,
                    json!({
                        "authenticated": true,
                        "libraryImportAvailable": true,
                        "state": "connected",
                        "method": "device",
                        "accessToken": "synthetic-status-token"
                    }),
                ),
                3 => json_body(
                    200,
                    json!({
                        "authenticated": false,
                        "state": "failed",
                        "expiresIn": 0,
                        "error": "La vinculación caducó. Vuelve a intentarlo.",
                        "verificationUrl": "javascript:alert(1)",
                        "userCode": "BAD\nCODE",
                        "refreshToken": "synthetic-refresh-token"
                    }),
                ),
                4 => json_body(
                    200,
                    json!({
                        "authenticated": false,
                        "state": "connected",
                        "libraryImportAvailable": true
                    }),
                ),
                _ => json_body(
                    200,
                    json!({
                        "authenticated": true,
                        "libraryImportAvailable": false,
                        "state": "connected"
                    }),
                ),
            },
            "POST /v1/auth/device" => {
                phase_for_handler.store(1, Ordering::Release);
                json_body(
                    200,
                    json!({
                        "authenticated": false,
                        "state": "pending",
                        "method": "OAuth Device!",
                        "verificationUrl": "https://auth.example.invalid/device",
                        "userCode": "ABCD-1234",
                        "expiresIn": 600,
                        "accessToken": "synthetic-access-token",
                        "token": "synthetic-refresh-token",
                        "cookies": "session=synthetic-cookie"
                    }),
                )
            }
            "POST /v1/auth/logout" => {
                phase_for_handler.store(0, Ordering::Release);
                json_body(200, json!({ "authenticated": false, "state": "idle" }))
            }
            "GET /v1/user/playlists?page=0" => json_body(
                200,
                json!({
                    "playlists": [{
                        "remoteId": "pl-1",
                        "title": "Lista de cuenta",
                        "trackCount": 2
                    }],
                    "nextPage": null
                }),
            ),
            _ => json_body(404, json!({ "error": "missing" })),
        }
    });

    let fixture = CoreFixture::new("auth");
    let core = fixture.core();
    fixture.install_plugin(
        "ui-auth",
        &server.base_url,
        &["auth", "import_playlists"],
        true,
        Some("auth-config-secret"),
    );

    let idle = core.plugin_auth_status("ui-auth").expect("idle status");
    assert!(!idle.authenticated);
    assert_eq!(idle.state, "idle");
    assert!(!serde_json::to_string(&idle)
        .unwrap()
        .contains("synthetic-status-token"));

    let pending = core.begin_plugin_auth("ui-auth").expect("begin auth");
    assert!(!pending.authenticated);
    assert_eq!(pending.state, "pending");
    assert_eq!(pending.method.as_deref(), Some("oauthdevice"));
    assert_eq!(
        pending.verification_url.as_deref(),
        Some("https://auth.example.invalid/device")
    );
    assert_eq!(pending.user_code.as_deref(), Some("ABCD-1234"));
    assert_eq!(pending.expires_in, Some(600));
    let serialized_pending = serde_json::to_string(&pending).unwrap();
    assert!(!serialized_pending.contains("synthetic-access-token"));
    assert!(!serialized_pending.contains("synthetic-refresh-token"));
    assert!(!serialized_pending.contains("synthetic-cookie"));

    let pending_status = core.plugin_auth_status("ui-auth").expect("pending status");
    assert_eq!(pending_status.state, "pending");
    assert_eq!(pending_status.expires_in, Some(600));

    let cancelled = core.logout_plugin_auth("ui-auth").expect("cancel pending");
    assert!(!cancelled.authenticated);
    assert_eq!(cancelled.state, "idle");

    core.begin_plugin_auth("ui-auth").expect("begin again");
    phase.store(3, Ordering::Release);
    let expired = core.plugin_auth_status("ui-auth").expect("failed status");
    assert!(!expired.authenticated);
    assert_eq!(expired.state, "failed");
    assert_eq!(
        expired.error.as_deref(),
        Some("La vinculación caducó. Vuelve a intentarlo.")
    );
    assert_eq!(expired.expires_in, Some(0));
    assert!(expired.verification_url.is_none());
    assert!(expired.user_code.is_none());
    assert!(!serde_json::to_string(&expired)
        .unwrap()
        .contains("synthetic-refresh-token"));
    core.logout_plugin_auth("ui-auth").expect("clear failure");

    phase.store(2, Ordering::Release);
    let connected = core
        .plugin_auth_status("ui-auth")
        .expect("connected status");
    assert!(connected.authenticated);
    assert_eq!(connected.state, "connected");
    assert_eq!(connected.library_import_available, Some(true));
    let page = core
        .plugin_user_library_page("ui-auth", PluginUserLibraryKind::Playlists, 0)
        .expect("account playlists");
    match page {
        PluginUserLibraryPage::Playlists(page) => {
            assert_eq!(page.playlists.len(), 1);
            assert_eq!(page.playlists[0].remote_id, "pl-1");
            assert_eq!(page.next_page, None);
        }
        _ => panic!("expected playlists page"),
    }

    phase.store(4, Ordering::Release);
    let legacy = core
        .plugin_auth_status("ui-auth")
        .expect("legacy connected");
    assert!(legacy.authenticated);
    assert_eq!(legacy.library_import_available, Some(false));

    phase.store(5, Ordering::Release);
    let requests_before_denied = request_log
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .len();
    match core.plugin_user_library_page("ui-auth", PluginUserLibraryKind::Playlists, 0) {
        Err(CoreError::Conflict(message)) => {
            assert!(message.contains("no ofrece acceso"), "{message}")
        }
        other => panic!("expected denied account import, got {other:?}"),
    }
    assert_eq!(
        request_log
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .len(),
        requests_before_denied + 1
    );

    fixture.install_plugin("ui-no-auth", &server.base_url, &["search"], true, None);
    let before_rejections = request_log
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .len();
    for result in [
        core.plugin_auth_status("ui-no-auth").map(|_| ()),
        core.begin_plugin_auth("ui-no-auth").map(|_| ()),
        core.logout_plugin_auth("ui-no-auth").map(|_| ()),
    ] {
        match result {
            Err(CoreError::Conflict(message)) => assert!(message.contains("'auth'"), "{message}"),
            other => panic!("expected auth capability conflict, got {other:?}"),
        }
    }
    fixture.install_plugin("ui-auth-disabled", &server.base_url, &["auth"], false, None);
    match core.begin_plugin_auth("ui-auth-disabled") {
        Err(CoreError::Conflict(message)) => assert!(message.contains("disabled"), "{message}"),
        other => panic!("expected disabled auth conflict, got {other:?}"),
    }
    assert!(matches!(
        core.plugin_auth_status("missing-auth"),
        Err(CoreError::NotFound(_))
    ));
    assert_eq!(
        request_log
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .len(),
        before_rejections
    );
}

#[test]
fn consent_sha256_rejects_changed_folder_zip_and_url_without_installing() {
    let fixture = CoreFixture::new("consent-sha");
    let core = fixture.core();

    let folder = fixture.root.join("folder-source");
    let folder_manifest = js_manifest("consent-folder", "1.0.0", false);
    write_dir_package(&folder, &folder_manifest, "original");
    let folder_preview =
        ciacco_core::plugins::install_preview::inspect_path(&folder).expect("folder preview");
    assert_eq!(folder_preview.sha256.len(), 64);
    assert!(folder_preview
        .sha256
        .bytes()
        .all(|byte| byte.is_ascii_hexdigit()));
    fs::write(folder.join("index.js"), "mutated").expect("mutate folder");
    let rejected = core
        .install_plugin_from_path_verified(&folder, &folder_preview.sha256)
        .expect_err("changed folder must be rejected");
    assert!(matches!(rejected, CoreError::Conflict(_)), "{rejected:?}");
    assert!(core.plugin_info("consent-folder").is_err());
    assert!(!core.paths.plugins_dir().join("consent-folder").exists());
    assert!(matches!(
        core.install_plugin_from_path_verified(&folder, "not-a-sha256")
            .expect_err("malformed preview hash"),
        CoreError::InvalidArgument(_)
    ));
    fs::write(folder.join("index.js"), "original").expect("restore folder");
    let installed = core
        .install_plugin_from_path_verified(&folder, &folder_preview.sha256)
        .expect("unchanged folder installs from snapshot");
    assert_eq!(installed.manifest.id, "consent-folder");
    assert!(!installed.enabled);

    let zip_manifest = js_manifest("consent-zip", "1.0.0", false);
    let original_zip = plugin_zip(&zip_manifest, "original");
    let zip_path = fixture.root.join("consent.zip");
    fs::write(&zip_path, &original_zip).expect("write zip");
    let zip_preview =
        ciacco_core::plugins::install_preview::inspect_path(&zip_path).expect("zip preview");
    fs::write(&zip_path, plugin_zip(&zip_manifest, "mutated")).expect("mutate zip");
    let rejected = core
        .install_plugin_from_path_verified(&zip_path, &zip_preview.sha256)
        .expect_err("changed zip must be rejected");
    assert!(matches!(rejected, CoreError::Conflict(_)), "{rejected:?}");
    assert!(core.plugin_info("consent-zip").is_err());
    assert!(!core.paths.plugins_dir().join("consent-zip").exists());
    fs::write(&zip_path, &original_zip).expect("restore zip");
    let installed = core
        .install_plugin_from_path_verified(&zip_path, &zip_preview.sha256)
        .expect("unchanged zip installs from snapshot");
    assert_eq!(installed.manifest.id, "consent-zip");
    assert!(!installed.enabled);

    let url_manifest = js_manifest("consent-url", "1.0.0", false);
    let original_url_zip = plugin_zip(&url_manifest, "original");
    let served = Arc::new(Mutex::new(original_url_zip.clone()));
    let serve_for_handler = Arc::clone(&served);
    let server = MockServer::start(move |target, _headers, _body| {
        if target == "GET /plugin.zip" {
            (
                200,
                serve_for_handler
                    .lock()
                    .unwrap_or_else(|poison| poison.into_inner())
                    .clone(),
            )
        } else {
            (404, b"missing".to_vec())
        }
    });
    let url = format!("{}/plugin.zip", server.base_url);
    let url_preview = core
        .preview_plugin_from_url(&url, None)
        .expect("url preview");
    assert_eq!(url_preview.sha256.len(), 64);
    *served.lock().unwrap_or_else(|poison| poison.into_inner()) =
        plugin_zip(&url_manifest, "mutated");
    let rejected = core
        .install_plugin_from_url(&url, Some(&url_preview.sha256))
        .expect_err("changed remote package must be rejected");
    assert!(matches!(rejected, CoreError::Conflict(_)), "{rejected:?}");
    assert!(core.plugin_info("consent-url").is_err());
    assert!(!core.paths.plugins_dir().join("consent-url").exists());
    *served.lock().unwrap_or_else(|poison| poison.into_inner()) = original_url_zip;
    let installed = core
        .install_plugin_from_url(&url, Some(&url_preview.sha256))
        .expect("unchanged remote package installs");
    assert_eq!(installed.manifest.id, "consent-url");
    assert!(!installed.enabled);
}

#[test]
fn catalogue_install_and_connect_enables_after_verification_and_fails_safe() {
    let plain_manifest = js_manifest("catalogue-plain", "1.0.0", true);
    let plain_zip_bytes = plugin_zip(&plain_manifest, "plain");
    let service_zip = Arc::new(Mutex::new(Vec::new()));
    let service_zip_for_handler = Arc::clone(&service_zip);
    let plain_zip_for_handler = plain_zip_bytes.clone();
    let server = MockServer::start(move |target, _headers, _body| match target {
        "GET /plain.zip" => (200, plain_zip_for_handler.clone()),
        "GET /service.zip" => (
            200,
            service_zip_for_handler
                .lock()
                .unwrap_or_else(|poison| poison.into_inner())
                .clone(),
        ),
        "GET /svc.bin" => (200, b"not-the-declared-binary".to_vec()),
        _ => (404, b"missing".to_vec()),
    });

    let service_manifest = json!({
        "id": "catalogue-svc",
        "name": "Catalogue Service",
        "version": "1.0.0",
        "apiVersion": 1,
        "runtime": "http",
        "capabilities": ["search"],
        "allowedDomains": [],
        "allowLocalhost": true,
        "defaultEnabled": false,
        "service": {
            "artifacts": [{
                "url": format!("{}/svc.bin", server.base_url),
                "sha256": "0".repeat(64),
                "file": "svc.bin"
            }],
            "executable": "svc.bin",
            "args": [],
            "startupTimeoutMs": 5000
        }
    });
    let service_bytes = plugin_zip(&service_manifest, "service");
    *service_zip
        .lock()
        .unwrap_or_else(|poison| poison.into_inner()) = service_bytes.clone();

    let fixture = CoreFixture::new("catalogue-connect");
    let core = fixture.core();

    let plain_entry = catalogue_entry_for(
        &plain_manifest,
        &format!("{}/plain.zip", server.base_url),
        &sha256_hex(&plain_zip_bytes),
    );
    let direct = core
        .install_catalogue_plugin(&plain_entry)
        .expect("direct catalogue install");
    assert!(
        !direct.enabled,
        "direct catalogue install must start disabled until consented"
    );
    core.uninstall_plugin("catalogue-plain")
        .expect("uninstall direct install");
    let connected = core
        .install_catalogue_plugin_and_connect(&plain_entry)
        .expect("install and connect plain plugin");
    assert!(connected.enabled);
    assert_eq!(connected.manifest.id, "catalogue-plain");

    let service_entry = catalogue_entry_for(
        &service_manifest,
        &format!("{}/service.zip", server.base_url),
        &sha256_hex(&service_bytes),
    );
    let failed = core
        .install_catalogue_plugin_and_connect(&service_entry)
        .expect_err("artifact hash mismatch must fail connect");
    assert!(
        failed.to_string().contains("SHA-256") || failed.to_string().contains("no coincide"),
        "{failed}"
    );
    let installed = core
        .plugin_info("catalogue-svc")
        .expect("verified plugin remains installed");
    assert!(
        !installed.enabled,
        "failed connect must keep plugin disabled"
    );
    assert!(core
        .paths
        .plugins_dir()
        .join("catalogue-svc")
        .join("manifest.json")
        .is_file());
}

#[test]
fn plugin_registry_management_validates_persists_and_reloads() {
    let fixture = CoreFixture::new("registry-ops");
    let core = fixture.core();
    let canonical = "https://github.com/owner/repo";

    let added = core
        .add_plugin_registry(" HTTPS://GitHub.COM/Owner/Repo.git/ ")
        .expect("add canonical github repository");
    assert_eq!(added, vec![canonical.to_string()]);
    assert_eq!(
        core.settings.get().plugin_registries,
        vec![canonical.to_string()]
    );
    let reloaded =
        ciacco_core::settings::SettingsStore::load_or_default(&core.paths, Arc::new(NullEventSink));
    assert_eq!(
        reloaded.get().plugin_registries,
        vec![canonical.to_string()],
        "normalized repository must persist to disk"
    );

    assert!(matches!(
        core.add_plugin_registry("https://github.com/OWNER/REPO")
            .expect_err("duplicate alias"),
        CoreError::Conflict(_)
    ));
    let embedded_password = ["synthetic", "pass", "fixture"].concat();
    let embedded_url = format!("https://demo-user:{embedded_password}@example.org/registry.json");
    for invalid in [
        "file:///tmp/registry.json".to_string(),
        "http://github.com/owner/repo".to_string(),
        embedded_url,
        "https://example.org/registry.json?token=secret".to_string(),
    ] {
        let err = core
            .add_plugin_registry(&invalid)
            .expect_err("invalid repository must be rejected");
        assert!(matches!(err, CoreError::InvalidArgument(_)), "{err:?}");
        let message = err.to_string();
        assert!(
            !message.contains(&embedded_password) && !message.contains("secret"),
            "{message}"
        );
    }
    assert_eq!(
        core.settings.get().plugin_registries,
        vec![canonical.to_string()]
    );

    for index in 1..ciacco_core::plugins::MAX_CONFIGURED_REPOSITORIES {
        core.add_plugin_registry(&format!("https://cat{index}.example.org/registry.json"))
            .expect("add repository within limit");
    }
    assert_eq!(
        core.settings.get().plugin_registries.len(),
        ciacco_core::plugins::MAX_CONFIGURED_REPOSITORIES
    );
    assert!(matches!(
        core.add_plugin_registry("https://overflow.example.org/registry.json")
            .expect_err("repository limit"),
        CoreError::Conflict(_)
    ));

    let remaining = core
        .remove_plugin_registry("HTTPS://GITHUB.COM/OWNER/REPO/")
        .expect("remove by canonical alias");
    assert_eq!(
        remaining.len(),
        ciacco_core::plugins::MAX_CONFIGURED_REPOSITORIES - 1
    );
    assert!(!remaining.contains(&canonical.to_string()));
    assert_eq!(core.settings.get().plugin_registries, remaining);
    assert!(matches!(
        core.remove_plugin_registry(canonical)
            .expect_err("already removed"),
        CoreError::NotFound(_)
    ));
}

#[test]
fn download_and_import_wrappers_use_local_fixtures_and_enforce_capabilities() {
    let request_log = Arc::new(Mutex::new(Vec::<String>::new()));
    let log_for_handler = Arc::clone(&request_log);
    let wav = synthetic_wav();
    let server = MockServer::start(move |target, headers, body| {
        log_for_handler
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .push(format!("{target} :: {}", String::from_utf8_lossy(body)));
        let host = headers.get("host").cloned().unwrap_or_default();
        let origin = format!("http://{host}");
        if target == "GET /media/track-1.wav" {
            return (200, wav.clone());
        }
        if target == "POST /v1/streams/resolve" {
            let body: Value = serde_json::from_slice(body).unwrap_or_default();
            let remote_id = body
                .get("remoteId")
                .and_then(Value::as_str)
                .unwrap_or("missing");
            return json_body(
                200,
                json!({
                    "url": format!("{origin}/media/{remote_id}.wav"),
                    "headers": { "X-Plugin-Auth": "download-header-secret" },
                    "mime": "audio/wav",
                    "bitrate": 1411,
                    "durationMs": 1000
                }),
            );
        }
        match target {
            "GET /v1/playlists/pl-1" => json_body(
                200,
                json!({
                    "playlist": { "remoteId": "pl-1", "title": "Lista sintética" },
                    "tracks": [
                        {
                            "remoteId": "track-1",
                            "title": "Synthetic Track",
                            "artists": ["Synthetic Artist"],
                            "album": "Synthetic Album",
                            "durationMs": 1000
                        },
                        {
                            "remoteId": "imp-2",
                            "title": "Remote Only",
                            "artists": ["Synthetic Artist"],
                            "album": "Synthetic Album",
                            "durationMs": 900
                        }
                    ],
                    "incomplete": false
                }),
            ),
            "GET /v1/user/likes?page=0" => json_body(
                200,
                json!({
                    "tracks": [
                        {
                            "remoteId": "track-1",
                            "title": "Synthetic Track",
                            "artists": ["Synthetic Artist"],
                            "album": "Synthetic Album",
                            "durationMs": 1000
                        },
                        {
                            "remoteId": "liked-2",
                            "title": "Liked Remote",
                            "artists": ["Synthetic Artist"],
                            "album": "Synthetic Album",
                            "durationMs": 950
                        }
                    ],
                    "nextPage": null
                }),
            ),
            "GET /v1/albums/alb-1" => json_body(
                200,
                json!({
                    "album": {
                        "remoteId": "alb-1",
                        "title": "Synthetic Album",
                        "artists": ["Synthetic Artist"]
                    },
                    "tracks": [{
                        "remoteId": "track-1",
                        "title": "Synthetic Track",
                        "artists": ["Synthetic Artist"],
                        "album": "Synthetic Album",
                        "durationMs": 1000
                    }]
                }),
            ),
            _ => json_body(404, json!({ "error": "missing" })),
        }
    });

    let fixture = CoreFixture::new("download");
    let core = fixture.core();
    fixture.install_plugin(
        "ui-download",
        &server.base_url,
        &[
            "search",
            "stream",
            "download",
            "import_playlists",
            "import_likes",
        ],
        true,
        None,
    );
    let track = PluginTrack {
        remote_id: "track-1".to_string(),
        title: "Synthetic Track".to_string(),
        artists: vec!["Synthetic Artist".to_string()],
        album: "Synthetic Album".to_string(),
        duration_ms: 1_000,
        ..PluginTrack::default()
    };

    let downloaded = core
        .download_plugin_track("ui-download", &track, Some("lossless"))
        .expect("download synthetic track");
    assert_eq!(downloaded.plugin_uri, "plugin://ui-download/track-1");
    assert!(!downloaded.reused_existing);
    assert!(downloaded.bytes_written > 0);
    assert!(std::path::Path::new(&downloaded.local_path).is_file());
    let tracks = core.db.get_tracks(None).expect("library tracks");
    assert!(tracks
        .iter()
        .any(|row| row.path == downloaded.local_path && row.title == "Synthetic Track"));

    let requests_after_download = request_log
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .len();
    let reused = core
        .download_plugin_track("ui-download", &track, None)
        .expect("reuse synthetic track");
    assert!(reused.reused_existing);
    assert_eq!(reused.local_path, downloaded.local_path);
    assert_eq!(
        request_log
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .len(),
        requests_after_download
    );

    let playlist = core
        .import_plugin_playlist("ui-download", "pl-1", None)
        .expect("import playlist");
    assert_eq!(playlist.playlist_name, "Lista sintética");
    assert_eq!(playlist.total_tracks, 2);
    assert_eq!(playlist.matched_local, 1);
    assert_eq!(playlist.remote_only, 1);
    assert_eq!(
        playlist.missing_uris,
        vec!["plugin://ui-download/imp-2".to_string()]
    );
    assert!(!playlist.incomplete);
    let entries = core
        .playlist_entries(&playlist.playlist_path)
        .expect("playlist entries");
    assert_eq!(
        entries,
        vec![
            downloaded.local_path.clone(),
            "plugin://ui-download/imp-2".to_string()
        ]
    );
    assert!(core
        .custom_playlists()
        .expect("custom playlists")
        .iter()
        .any(|row| row.name == "Lista sintética"));
    let remote_only = core
        .db
        .get_plugin_track_map("plugin://ui-download/imp-2")
        .expect("read plugin map")
        .expect("mapped remote track");
    assert!(remote_only.local_track_id.is_none());

    let likes = core
        .import_plugin_likes("ui-download", 0)
        .expect("import likes");
    assert_eq!(likes.total_tracks, 2);
    assert_eq!(likes.loved_local, 1);
    assert_eq!(likes.remote_only, 1);
    assert!(!likes.incomplete);
    let liked = core
        .db
        .get_plugin_track_map("plugin://ui-download/liked-2")
        .expect("read liked map")
        .expect("mapped liked track");
    assert!(liked.local_track_id.is_none());

    let album = core
        .download_plugin_album("ui-download", "alb-1", None)
        .expect("download album");
    assert_eq!(album.requested, 1);
    assert_eq!(album.reused, 1);
    assert_eq!(album.downloaded, 0);
    assert_eq!(album.failed, 0);
    assert!(!album.cancelled);

    fixture.install_plugin(
        "ui-readonly",
        &server.base_url,
        &["search", "stream"],
        true,
        None,
    );
    fixture.install_plugin(
        "ui-download-disabled",
        &server.base_url,
        &[
            "search",
            "stream",
            "download",
            "import_playlists",
            "import_likes",
        ],
        false,
        None,
    );
    let before_rejections = request_log
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .len();
    match core.download_plugin_track("ui-readonly", &track, None) {
        Err(CoreError::Conflict(message)) => assert!(message.contains("'download'"), "{message}"),
        other => panic!("expected download capability conflict, got {other:?}"),
    }
    match core.download_plugin_album("ui-readonly", "alb-1", None) {
        Err(CoreError::Conflict(message)) => assert!(message.contains("'download'"), "{message}"),
        other => panic!("expected album download capability conflict, got {other:?}"),
    }
    match core.import_plugin_playlist("ui-readonly", "pl-1", None) {
        Err(CoreError::Conflict(message)) => {
            assert!(message.contains("'import_playlists'"), "{message}")
        }
        other => panic!("expected playlist import capability conflict, got {other:?}"),
    }
    match core.import_plugin_likes("ui-readonly", 0) {
        Err(CoreError::Conflict(message)) => {
            assert!(message.contains("'import_likes'"), "{message}")
        }
        other => panic!("expected likes import capability conflict, got {other:?}"),
    }
    for result in [
        core.download_plugin_track("ui-download-disabled", &track, None)
            .map(|_| ()),
        core.import_plugin_playlist("ui-download-disabled", "pl-1", None)
            .map(|_| ()),
        core.import_plugin_likes("ui-download-disabled", 0)
            .map(|_| ()),
    ] {
        match result {
            Err(CoreError::Conflict(message)) => assert!(message.contains("disabled"), "{message}"),
            other => panic!("expected disabled conflict, got {other:?}"),
        }
    }
    assert!(matches!(
        core.download_plugin_track("missing-provider", &track, None),
        Err(CoreError::NotFound(_))
    ));
    assert!(matches!(
        core.import_plugin_playlist("missing-provider", "pl-1", None),
        Err(CoreError::NotFound(_))
    ));
    assert_eq!(
        request_log
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .len(),
        before_rejections
    );
}
