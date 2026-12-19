//! Loopback HTTP/1.1 API for external agents (`ciacco` CLI and MCP mode).
//!
//! Binds an ephemeral port on `127.0.0.1` and publishes `{port, token, pid}`
//! to `AppPaths::agent_info_path()` via single-owner [`AgentJsonGuard`].
//! Every request must carry the Bearer token and a loopback `Host` header.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::net::{SocketAddr, TcpStream as StdTcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::io::{AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;

use crate::audio::analysis::ANALYZER_VERSION;
use crate::audio::AudioEngine;
use crate::contracts::{
    AppPaths, AudioAnalyzer, CoreError, CoreEvent, CoreResult, EventSink, LoopMode, PlayerCommand,
    SettingsPatch, SleepTimerMode,
};
use crate::db::schema::safe_path;
use crate::db::{audio_hash_for_path, playlists, Database, Indexer};
use crate::http_util::{
    constant_time_eq, drain_body, read_limited_line, read_post_body, HEADER_READ_TIMEOUT,
    MAX_HEADER_COUNT,
};
use crate::integrations::lyrics::{parse_lrc, sidecar_blocks_generated_lrc, write_agent_lrc};
use crate::integrations::{align_track_local, Integrations};
use crate::jobs::JobManager;
use crate::ml::{find_similar_tracks_scored, MoodAnalyzer};
use crate::models::{CustomPlaylist, LocalSyncPlan, Track};
use crate::player::Player;
use crate::plugins::{downloader, importer, PluginCapability, PluginManager, PluginTrack};
use crate::settings::SettingsStore;
use crate::sync::discovery::device_name;
use crate::sync::server::generate_sync_token;
use crate::sync::{decode_url_component, SyncManager};

#[cfg(feature = "jam-loopback")]
pub(crate) mod jam;
#[cfg(feature = "jam-tls-loopback")]
pub mod jam_tls;

pub const API_VERSION: u32 = 1;
const MAX_BODY_BYTES: usize = 4 * 1024 * 1024;
const MAX_TRACK_PAGE: usize = 500;
static AGENT_TMP_COUNTER: AtomicU64 = AtomicU64::new(0);
#[derive(Clone)]
pub struct AgentApiContext {
    pub token: String,
    #[cfg(feature = "jam-loopback")]
    pub(crate) jam: Arc<std::sync::Mutex<jam::Lobby>>,
    pub db: Arc<Database>,
    pub settings: Arc<SettingsStore>,
    pub player: Arc<Player>,
    pub sync: Arc<SyncManager>,
    pub jobs: Arc<JobManager>,
    pub audio: Arc<AudioEngine>,
    pub integrations: Arc<Integrations>,
    pub ml: Arc<MoodAnalyzer>,
    pub plugins: Arc<PluginManager>,
    pub paths: AppPaths,
    pub sink: Arc<dyn EventSink>,
}

pub fn agent_info_path(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("agent.json")
}

pub fn remove_agent_info(app_data_dir: &Path) {
    let _ = fs::remove_file(agent_info_path(app_data_dir));
}

/// Single-owner lock/publication guard for `agent.json`.
///
/// Refuses to overwrite an existing `agent.json` owned by a live process and
/// only removes `agent.json` on `Drop` if both `pid` and `port` still match.
pub struct AgentJsonGuard {
    path: PathBuf,
    pid: u32,
    port: u16,
}

#[derive(Deserialize)]
struct AgentOwner {
    pid: u32,
    port: u16,
}

// Strictly read ownership fields only. Do not treat an unreadable or half-
// written marker as permission to replace it or to start a second writer.
fn read_owner(path: &Path) -> CoreResult<Option<AgentOwner>> {
    let unreadable = || CoreError::Conflict("agent.json ownership cannot be verified".into());
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(unreadable()),
    };
    let owner: AgentOwner = serde_json::from_slice(&bytes).map_err(|_| unreadable())?;
    if owner.pid == 0 || owner.port == 0 {
        return Err(unreadable());
    }
    Ok(Some(owner))
}

/// Check legacy desktop owners even when this launch disables the local API.
/// A stale PID alone (e.g. reused after a reboot) does not establish ownership.
pub(super) fn check_profile_owner(path: &Path) -> CoreResult<()> {
    if let Some(owner) = read_owner(path)? {
        if is_process_alive(owner.pid) && loopback_port_open(owner.port) {
            return Err(CoreError::Conflict(
                "agent.json already owned by a running instance".into(),
            ));
        }
    }
    Ok(())
}

impl AgentJsonGuard {
    pub fn acquire(path: PathBuf, port: u16, token: &str) -> CoreResult<Self> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        // Recheck at publication in case an older application started during boot.
        check_profile_owner(&path)?;

        let pid = std::process::id();
        let payload = json!({
            "port": port,
            "token": token,
            "pid": pid,
        })
        .to_string();

        let seq = AGENT_TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let tmp = path.with_file_name(format!(".agent.{pid}.{seq}.json.tmp"));
        write_private_file(&tmp, payload.as_bytes())?;
        if let Err(err) = fs::rename(&tmp, &path) {
            let _ = fs::remove_file(&tmp);
            return Err(err.into());
        }

        Ok(Self { path, pid, port })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for AgentJsonGuard {
    fn drop(&mut self) {
        if let Ok(Some(owner)) = read_owner(&self.path) {
            if owner.pid == self.pid && owner.port == self.port {
                let _ = fs::remove_file(&self.path);
            }
        }
    }
}

fn write_private_file(path: &Path, bytes: &[u8]) -> CoreResult<()> {
    use std::io::Write as _;
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    // The token is a credential: no other local user may read it.
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    if let Err(err) = file.write_all(bytes) {
        let _ = fs::remove_file(path);
        return Err(err.into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

fn loopback_port_open(port: u16) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    StdTcpStream::connect_timeout(&addr, Duration::from_millis(120)).is_ok()
}

fn is_process_alive(pid: u32) -> bool {
    if pid == 0 || pid >= i32::MAX as u32 {
        return false;
    }
    if pid == std::process::id() {
        return true;
    }

    #[cfg(target_os = "windows")]
    {
        use std::ffi::c_void;
        const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
        const STILL_ACTIVE: u32 = 259;
        const ERROR_ACCESS_DENIED: u32 = 5;

        #[link(name = "kernel32")]
        extern "system" {
            fn OpenProcess(access: u32, inherit_handle: i32, process_id: u32) -> *mut c_void;
            fn GetExitCodeProcess(process: *mut c_void, exit_code: *mut u32) -> i32;
            fn CloseHandle(object: *mut c_void) -> i32;
            fn GetLastError() -> u32;
        }

        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if handle.is_null() {
            return unsafe { GetLastError() } == ERROR_ACCESS_DENIED;
        }
        let mut exit_code = 0u32;
        let ok = unsafe { GetExitCodeProcess(handle, &mut exit_code) };
        unsafe { CloseHandle(handle) };
        ok != 0 && exit_code == STILL_ACTIVE
    }

    #[cfg(unix)]
    {
        extern "C" {
            fn kill(pid: i32, sig: i32) -> i32;
        }
        const EPERM: i32 = 1;
        let rc = unsafe { kill(pid as i32, 0) };
        if rc == 0 {
            return true;
        }
        std::io::Error::last_os_error().raw_os_error() == Some(EPERM)
    }

    #[cfg(not(any(target_os = "windows", unix)))]
    {
        let _ = pid;
        false
    }
}

pub struct RunningAgentApi {
    port: u16,
    token: String,
    info_path: PathBuf,
    shutdown_tx: watch::Sender<bool>,
    task: tokio::task::JoinHandle<CoreResult<()>>,
    #[cfg(feature = "jam-loopback")]
    jam_ctx: AgentApiContext,
}

impl RunningAgentApi {
    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    #[cfg(feature = "jam-loopback")]
    pub(crate) fn jam_host(
        &self,
        method: &str,
        action: &str,
        body: &[u8],
    ) -> Result<Value, String> {
        jam::host(method, action, body, &self.jam_ctx).map_err(|err| err.message)
    }

    #[cfg(feature = "jam-tls-loopback")]
    pub(crate) fn jam_tls_context(&self) -> AgentApiContext {
        self.jam_ctx.clone()
    }

    pub fn info_path(&self) -> &Path {
        &self.info_path
    }

    pub async fn stop(self) {
        let _ = self.shutdown_tx.send(true);
        let _ = tokio::time::timeout(Duration::from_secs(3), self.task).await;
    }
}

/// Spawns the loopback agent API in the background and returns a shutdown handle.
pub async fn spawn(ctx: AgentApiContext) -> CoreResult<RunningAgentApi> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    spawn_bound(ctx, listener)
}

/// Only a desktop shell already holding the exclusive profile lease may
/// continue without the optional endpoint. Never swallow publication errors.
pub(super) async fn spawn_desktop(ctx: AgentApiContext) -> CoreResult<Option<RunningAgentApi>> {
    match TcpListener::bind(("127.0.0.1", 0)).await {
        Ok(listener) => spawn_bound(ctx, listener).map(Some),
        Err(err) => desktop_bind_failure(&ctx.paths, err),
    }
}

fn desktop_bind_failure(
    paths: &AppPaths,
    err: std::io::Error,
) -> CoreResult<Option<RunningAgentApi>> {
    check_profile_owner(&paths.agent_info_path())?;
    log::warn!(
        "[AgentAPI] Could not bind local listener; desktop playback remains available: {err}"
    );
    Ok(None)
}

fn spawn_bound(mut ctx: AgentApiContext, listener: TcpListener) -> CoreResult<RunningAgentApi> {
    if ctx.token.is_empty() {
        ctx.token = generate_sync_token();
    }
    let port = listener.local_addr()?.port();
    let info_path = ctx.paths.agent_info_path();
    let guard = AgentJsonGuard::acquire(info_path.clone(), port, &ctx.token)?;
    let token = ctx.token.clone();
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    log::info!("[AgentAPI] listening on 127.0.0.1:{port}");
    #[cfg(feature = "jam-loopback")]
    let jam_ctx = ctx.clone();
    let task = tokio::spawn(serve_loop(listener, ctx, guard, shutdown_rx));
    Ok(RunningAgentApi {
        port,
        token,
        info_path,
        shutdown_tx,
        task,
        #[cfg(feature = "jam-loopback")]
        jam_ctx,
    })
}

/// Binds the loopback listener, acquires `agent.json`, and serves until aborted or stopped.
pub async fn start(mut ctx: AgentApiContext) -> CoreResult<()> {
    if ctx.token.is_empty() {
        ctx.token = generate_sync_token();
    }
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let port = listener.local_addr()?.port();
    let guard = AgentJsonGuard::acquire(ctx.paths.agent_info_path(), port, &ctx.token)?;
    log::info!("[AgentAPI] listening on 127.0.0.1:{port}");
    let (_shutdown_tx, shutdown_rx) = watch::channel(false);
    serve_loop(listener, ctx, guard, shutdown_rx).await
}

async fn serve_loop(
    listener: TcpListener,
    ctx: AgentApiContext,
    _guard: AgentJsonGuard,
    mut shutdown_rx: watch::Receiver<bool>,
) -> CoreResult<()> {
    loop {
        tokio::select! {
            _ = shutdown_rx.changed() => {
                if *shutdown_rx.borrow() {
                    break;
                }
            }
            accepted = listener.accept() => {
                let (stream, _) = match accepted {
                    Ok(accepted) => accepted,
                    Err(err) => {
                        log::warn!("[AgentAPI] accept failed: {err}");
                        continue;
                    }
                };
                let conn_ctx = ctx.clone();
                tokio::spawn(async move {
                    if let Err(err) = handle_connection(stream, conn_ctx).await {
                        log::debug!("[AgentAPI] connection ended: {err}");
                    }
                });
            }
        }
    }
    Ok(())
}

#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub struct ApiError {
    status: u16,
    message: String,
}

impl ApiError {
    fn new(status: u16, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }

    fn bad(message: impl Into<String>) -> Self {
        Self::new(400, message)
    }

    fn not_found(message: impl Into<String>) -> Self {
        Self::new(404, message)
    }

    fn conflict(message: impl Into<String>) -> Self {
        Self::new(409, message)
    }

    fn internal(message: impl Into<String>) -> Self {
        Self::new(500, message)
    }

    fn unavailable(message: impl Into<String>) -> Self {
        Self::new(501, message)
    }

    fn from_core(err: CoreError) -> Self {
        match err {
            CoreError::InvalidArgument(msg) => Self::bad(msg),
            CoreError::NotFound(msg) => Self::not_found(msg),
            CoreError::Conflict(msg) => Self::conflict(msg),
            CoreError::UnauthorizedPath(p) => Self::new(
                403,
                format!("Path outside library folders: {}", p.display()),
            ),
            other => Self::internal(other.to_string()),
        }
    }
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        411 => "Length Required",
        413 => "Payload Too Large",
        422 => "Unprocessable Entity",
        500 => "Internal Server Error",
        501 => "Not Implemented",
        _ => "Error",
    }
}

async fn send_json<W: AsyncWriteExt + Unpin>(
    writer: &mut W,
    status: u16,
    value: &Value,
    head_only: bool,
) -> Result<(), String> {
    let body = serde_json::to_vec(value).map_err(|e| format!("JSON encode failed: {e}"))?;
    let header = format!(
        "HTTP/1.1 {status} {}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        reason(status),
        body.len()
    );
    writer
        .write_all(header.as_bytes())
        .await
        .map_err(|e| format!("Socket write failed: {e}"))?;
    if !head_only {
        writer
            .write_all(&body)
            .await
            .map_err(|e| format!("Socket write failed: {e}"))?;
    }
    writer
        .flush()
        .await
        .map_err(|e| format!("Socket flush failed: {e}"))
}

#[derive(Clone, Copy)]
enum ConnectionScope {
    Agent,
    #[cfg(feature = "jam-tls-loopback")]
    JamTls,
}

async fn handle_connection(stream: TcpStream, ctx: AgentApiContext) -> Result<(), String> {
    scoped_connection(stream, ctx, ConnectionScope::Agent).await
}

async fn scoped_connection<IO>(
    stream: IO,
    ctx: AgentApiContext,
    _scope: ConnectionScope,
) -> Result<(), String>
where
    IO: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    let (reader_half, mut writer) = tokio::io::split(stream);
    let mut reader = BufReader::new(reader_half);

    let req_line = tokio::time::timeout(HEADER_READ_TIMEOUT, read_limited_line(&mut reader))
        .await
        .map_err(|_| "Request header timeout".to_string())??;
    if req_line.is_empty() {
        return Ok(());
    }
    let mut parts = req_line.split_whitespace();
    let Some(method) = parts.next().map(str::to_string) else {
        return send_json(
            &mut writer,
            400,
            &json!({"error": "Malformed request line"}),
            false,
        )
        .await;
    };
    let Some(target) = parts.next().map(str::to_string) else {
        return send_json(
            &mut writer,
            400,
            &json!({"error": "Missing request target"}),
            false,
        )
        .await;
    };

    let mut headers: HashMap<String, String> = HashMap::new();
    for _ in 0..MAX_HEADER_COUNT {
        let line = tokio::time::timeout(HEADER_READ_TIMEOUT, read_limited_line(&mut reader))
            .await
            .map_err(|_| "Request header timeout".to_string())??;
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_string());
        }
    }

    if method != "GET" && method != "HEAD" && method != "POST" {
        drain_body(&mut reader).await;
        return send_json(
            &mut writer,
            405,
            &json!({"error": "Only GET, HEAD and POST are supported"}),
            false,
        )
        .await;
    }

    #[cfg(feature = "jam-tls-loopback")]
    if matches!(_scope, ConnectionScope::JamTls)
        && !matches!(
            (method.as_str(), target.as_str()),
            ("POST", "/v1/jam/guest/redeem" | "/v1/jam/guest/propose")
                | ("GET", "/v1/jam/guest/shortlist")
        )
    {
        return send_json(
            &mut writer,
            404,
            &json!({"error": "Guest scope only"}),
            false,
        )
        .await;
    }
    #[cfg(feature = "jam-loopback")]
    let max_body_bytes = if target.starts_with("/v1/jam/") {
        1024
    } else {
        MAX_BODY_BYTES
    };
    #[cfg(not(feature = "jam-loopback"))]
    let max_body_bytes = MAX_BODY_BYTES;
    let body = if method == "POST" {
        match read_post_body(&mut reader, &headers, max_body_bytes).await {
            Ok(body) => body,
            Err((status, message)) => {
                drain_body(&mut reader).await;
                return send_json(&mut writer, status, &json!({ "error": message }), false).await;
            }
        }
    } else {
        Vec::new()
    };

    if !host_is_loopback(&headers) {
        return send_json(
            &mut writer,
            403,
            &json!({"error": "Host must be loopback (127.0.0.1 or localhost)"}),
            false,
        )
        .await;
    }
    // Scope-limited tokens never reach the general agent dispatcher.
    #[cfg(feature = "jam-loopback")]
    if let Some(action) = target.strip_prefix("/v1/jam/guest/") {
        let reply = jam::guest(&method, action, &headers, &body, &ctx);
        return match reply {
            Ok(value) => send_json(&mut writer, 200, &value, false).await,
            Err(err) => {
                send_json(
                    &mut writer,
                    err.status,
                    &json!({"error": err.message}),
                    false,
                )
                .await
            }
        };
    }
    if !bearer_matches(&headers, &ctx.token) {
        return send_json(
            &mut writer,
            401,
            &json!({"error": "Missing or invalid Bearer token"}),
            false,
        )
        .await;
    }

    let (path, query) = target.split_once('?').unwrap_or((target.as_str(), ""));
    let segments: Result<Vec<String>, String> = path
        .trim_start_matches('/')
        .split('/')
        .map(decode_url_component)
        .collect();
    let Ok(segments) = segments else {
        return send_json(
            &mut writer,
            400,
            &json!({"error": "Invalid URL encoding"}),
            false,
        )
        .await;
    };
    let route: Vec<&str> = segments.iter().map(String::as_str).collect();
    let head_only = method == "HEAD";
    match dispatch(&method, &route, query, body, &ctx).await {
        Ok(value) => send_json(&mut writer, 200, &value, head_only).await,
        Err(err) => {
            send_json(
                &mut writer,
                err.status,
                &json!({ "error": err.message }),
                false,
            )
            .await
        }
    }
}

fn host_is_loopback(headers: &HashMap<String, String>) -> bool {
    let Some(host) = headers.get("host") else {
        return false;
    };
    let host = host.trim();
    let name = if let Some(rest) = host.strip_prefix('[') {
        rest.split(']').next().unwrap_or("")
    } else {
        host.split(':').next().unwrap_or("")
    };
    name.eq_ignore_ascii_case("127.0.0.1")
        || name.eq_ignore_ascii_case("localhost")
        || name.eq_ignore_ascii_case("::1")
}

fn bearer_matches(headers: &HashMap<String, String>, token: &str) -> bool {
    headers
        .get("authorization")
        .and_then(|value| {
            let value = value.trim();
            value
                .get(..7)
                .filter(|prefix| prefix.eq_ignore_ascii_case("bearer "))
                .map(|_| value[7..].trim())
        })
        .is_some_and(|provided| constant_time_eq(provided.as_bytes(), token.as_bytes()))
}

fn query_param(query: &str, key: &str) -> Result<Option<String>, ApiError> {
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        if name == key {
            return decode_url_component(value)
                .map(Some)
                .map_err(|err| ApiError::bad(format!("Invalid query parameter '{key}': {err}")));
        }
    }
    Ok(None)
}

fn parse_json<T: DeserializeOwned>(body: &[u8]) -> Result<T, ApiError> {
    if body.is_empty() {
        return Err(ApiError::bad("Missing JSON body"));
    }
    serde_json::from_slice(body).map_err(|err| ApiError::bad(format!("Invalid JSON body: {err}")))
}

fn to_value<T: serde::Serialize>(value: &T) -> Result<Value, ApiError> {
    serde_json::to_value(value).map_err(|err| ApiError::internal(err.to_string()))
}

/// Broadcasts `LibraryUpdated` only after a successful write so open shells
/// refresh the playlists they cached from the API.
fn announce_library_update(
    sink: &dyn EventSink,
    result: Result<Value, ApiError>,
) -> Result<Value, ApiError> {
    let value = result?;
    sink.emit(CoreEvent::LibraryUpdated);
    Ok(value)
}

fn track_by_id(db: &Database, track_id: i64) -> Result<Track, ApiError> {
    db.get_track_by_id(track_id)
        .map_err(|err| ApiError::internal(err.to_string()))?
        .ok_or_else(|| ApiError::not_found(format!("No track with id {track_id}")))
}

async fn dispatch(
    method: &str,
    route: &[&str],
    query: &str,
    body: Vec<u8>,
    ctx: &AgentApiContext,
) -> Result<Value, ApiError> {
    match (method, route) {
        #[cfg(feature = "jam-loopback")]
        (_, ["v1", "jam", "host", action]) => jam::host(method, action, &body, ctx),
        ("GET" | "HEAD", ["v1", "status"]) => status(ctx).await,
        ("GET" | "HEAD", ["v1", "library", "tracks"]) => list_tracks(query, ctx),
        ("GET" | "HEAD", ["v1", "library", "tracks", id]) => {
            let track = track_by_id(&ctx.db, parse_id(id)?)?;
            to_value(&track)
        }
        ("GET" | "HEAD", ["v1", "library", "tracks", id, "similar"])
        | ("GET" | "HEAD", ["v1", "similar", id]) => similar_tracks(parse_id(id)?, query, ctx),
        ("GET" | "HEAD", ["v1", "library", "playlists"])
        | ("GET" | "HEAD", ["v1", "playlists"]) => playlists(ctx),
        ("POST", ["v1", "library", "playlists"]) | ("POST", ["v1", "playlists"]) => {
            announce_library_update(&*ctx.sink, create_playlist(&body, &ctx.db))
        }
        ("POST", ["v1", "library", "playlists", "update"])
        | ("POST", ["v1", "playlists", "update"]) => {
            announce_library_update(&*ctx.sink, update_playlist(&body, &ctx.db))
        }
        ("POST", ["v1", "library", "playlists", "tracks"])
        | ("POST", ["v1", "playlists", "tracks"]) => {
            announce_library_update(&*ctx.sink, edit_playlist_tracks(&body, &ctx.db))
        }
        ("POST", ["v1", "library", "playlists", "delete"])
        | ("POST", ["v1", "playlists", "delete"]) => {
            announce_library_update(&*ctx.sink, delete_playlist(&body, &ctx.db))
        }
        ("POST", ["v1", "library", "index"]) => index_library(ctx),
        ("GET" | "HEAD", ["v1", "playback"]) => to_value(&ctx.player.snapshot()),
        ("POST", ["v1", "playback", action]) => playback_action(action, &body, ctx),
        ("GET" | "HEAD", ["v1", "lyrics", id]) => lyrics_get(parse_id(id)?, query, ctx).await,
        ("POST", ["v1", "lyrics", id]) => lyrics_set(parse_id(id)?, &body, ctx),
        ("POST", ["v1", "lyrics", id, "align"]) | ("POST", ["v1", "align", id]) => {
            lyrics_align(parse_id(id)?, &body, ctx).await
        }
        ("GET" | "HEAD", ["v1", "analysis", id]) | ("GET" | "HEAD", ["v1", "analyze", id]) => {
            analysis_get(parse_id(id)?, ctx)
        }
        ("POST", ["v1", "analysis"]) | ("POST", ["v1", "analyze"]) => analysis_start(&body, ctx),
        ("GET" | "HEAD", ["v1", "jobs"]) => to_value(&ctx.jobs.list()),
        ("GET" | "HEAD", ["v1", "jobs", id]) => {
            let job = ctx
                .jobs
                .get(id)
                .ok_or_else(|| ApiError::not_found(format!("No job '{id}'")))?;
            to_value(&job)
        }
        ("POST", ["v1", "jobs", id, "cancel"]) => {
            let job = ctx
                .jobs
                .get(id)
                .ok_or_else(|| ApiError::conflict("Job not found or already finished"))?;
            if !ctx.jobs.cancel(id) {
                // Preserve legacy 409 payloads for clients retrying cancellation
                // after an index job has finished or claimed its final commit.
                return Err(ApiError::conflict(if job.kind == "index" {
                    "Index jobs cannot be cancelled once started"
                } else {
                    "Job not found or already finished"
                }));
            }
            #[cfg(target_os = "windows")]
            if job.kind == "align" {
                // Never signal the Windows aligner for an already finished job.
                crate::integrations::request_cancel();
            }
            Ok(json!({ "cancelled": true, "jobId": id }))
        }
        ("GET" | "HEAD", ["v1", "compute", "peers"]) => {
            let path = ctx.paths.app_data.join("compute-peers.json");
            match fs::read(&path) {
                Ok(bytes) => serde_json::from_slice::<Value>(&bytes).map_err(|err| {
                    ApiError::internal(format!("Invalid compute-peers.json: {err}"))
                }),
                Err(_) => Ok(json!([])),
            }
        }
        ("POST", ["v1", "compute", "pair"]) => Err(ApiError::unavailable(
            "Peer pairing arrives with the remote-compute phase",
        )),
        ("GET" | "HEAD", ["v1", "settings"]) => settings_get(ctx),
        ("POST", ["v1", "settings"]) => settings_patch(&body, ctx),
        ("GET" | "HEAD", ["v1", "plugins"]) => plugins_list(ctx),
        ("GET" | "HEAD", ["v1", "plugins", "marketplace"]) => plugins_marketplace(ctx),
        ("POST", ["v1", "plugins", "install"]) => plugins_install(&body, ctx),
        ("POST", ["v1", "plugins", "install-catalogue"]) => plugins_install_catalogue(&body, ctx),
        ("POST", ["v1", "plugins", id, "connect"]) => plugins_connect(id, ctx),
        ("POST", ["v1", "plugins", id, "disconnect"]) => plugins_disconnect(id, ctx),
        ("POST", ["v1", "plugins", id, "config"]) => plugins_config(id, &body, ctx),
        ("POST", ["v1", "plugins", id, "uninstall"]) => plugins_uninstall(id, ctx),
        ("GET" | "HEAD", ["v1", "plugins", id, "search"]) => plugins_search(id, query, ctx),
        ("POST", ["v1", "plugins", id, "resolve"]) => plugins_resolve(id, &body, ctx),
        ("POST", ["v1", "plugins", id, "download"]) => plugins_download(id, &body, ctx).await,
        ("POST", ["v1", "plugins", id, "import", "playlist"]) => {
            announce_library_update(&*ctx.sink, plugins_import_playlist(id, &body, ctx).await)
        }
        ("POST", ["v1", "plugins", id, "import", "likes"]) => {
            announce_library_update(&*ctx.sink, plugins_import_likes(id, &body, ctx).await)
        }
        ("POST", ["v1", "plugins", id, "import", "subscriptions"]) => announce_library_update(
            &*ctx.sink,
            plugins_import_subscriptions(id, &body, ctx).await,
        ),
        _ => Err(ApiError::not_found("Unknown endpoint")),
    }
}

fn parse_id(raw: &str) -> Result<i64, ApiError> {
    raw.parse::<i64>()
        .map_err(|_| ApiError::bad(format!("Invalid track id '{raw}'")))
}

async fn status(ctx: &AgentApiContext) -> Result<Value, ApiError> {
    let track_count = ctx
        .db
        .count_tracks()
        .map_err(|err| ApiError::internal(err.to_string()))?;
    let playlist_count = ctx
        .db
        .get_playlists()
        .map_err(|err| ApiError::internal(err.to_string()))?
        .len();
    let playback = ctx.player.sync_now_playing(&device_name());
    let player = ctx.player.snapshot();
    let sync_status = ctx.sync.server_status().await;
    Ok(json!({
        "apiVersion": API_VERSION,
        "appVersion": env!("CARGO_PKG_VERSION"),
        "pid": std::process::id(),
        "library": { "tracks": track_count, "playlists": playlist_count },
        "playback": playback,
        "player": player,
        "sync": {
            "running": sync_status.running,
            "profile": sync_status.profile,
            "trackCount": sync_status.track_count,
            "port": sync_status.port,
        },
        "jobs": ctx.jobs.list(),
        "capabilities": capabilities(ctx),
    }))
}

fn capabilities(ctx: &AgentApiContext) -> Value {
    json!({
        "analysis": true,
        "clap": ctx.ml.supports_clap(),
        "lyrics": true,
        "localAlign": cfg!(target_os = "windows"),
        "computePair": false,
    })
}

fn list_tracks(query: &str, ctx: &AgentApiContext) -> Result<Value, ApiError> {
    let search = query_param(query, "search")?.filter(|value| !value.trim().is_empty());
    let limit = query_param(query, "limit")?
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(50)
        .clamp(1, MAX_TRACK_PAGE);
    let offset = query_param(query, "offset")?
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(0);
    let tracks = ctx
        .db
        .get_tracks(search.as_deref())
        .map_err(|err| ApiError::internal(err.to_string()))?;
    let total = tracks.len();
    let page: Vec<&Track> = tracks.iter().skip(offset).take(limit).collect();
    Ok(json!({ "total": total, "offset": offset, "tracks": page }))
}

fn similar_tracks(track_id: i64, query: &str, ctx: &AgentApiContext) -> Result<Value, ApiError> {
    let limit = query_param(query, "limit")?
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(20)
        .clamp(1, 200);
    let target_track = track_by_id(&ctx.db, track_id)?;
    let target_analysis = ctx
        .db
        .get_audio_hash(track_id)
        .map_err(|err| ApiError::internal(err.to_string()))?
        .and_then(|hash| ctx.db.get_track_analysis(&hash).ok().flatten());

    if let Some(analysis) = target_analysis {
        let candidates = ctx
            .db
            .get_all_analyses_with_tracks()
            .map_err(|err| ApiError::internal(err.to_string()))?;
        let scored = find_similar_tracks_scored(&(target_track, analysis), &candidates, limit);
        if !scored.is_empty() {
            return to_value(&scored);
        }
    }

    let similar = ctx
        .db
        .find_similar_tracks(track_id, limit)
        .map_err(|err| ApiError::internal(err.to_string()))?;
    to_value(&similar)
}

fn playlists(ctx: &AgentApiContext) -> Result<Value, ApiError> {
    let scanned = ctx
        .db
        .get_playlists()
        .map_err(|err| ApiError::internal(err.to_string()))?;
    let custom = ctx
        .db
        .get_custom_playlists()
        .map_err(|err| ApiError::internal(err.to_string()))?;
    Ok(json!({ "playlists": scanned, "custom": custom }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreatePlaylistRequest {
    name: String,
    #[serde(default)]
    track_ids: Vec<i64>,
}

fn resolve_track_paths(db: &Database, ids: &[i64]) -> Result<Vec<String>, ApiError> {
    let mut paths = Vec::with_capacity(ids.len());
    for id in ids {
        paths.push(track_by_id(db, *id)?.path);
    }
    Ok(paths)
}

pub fn create_playlist(body: &[u8], db: &Database) -> Result<Value, ApiError> {
    let request: CreatePlaylistRequest = parse_json(body)?;
    let paths = resolve_track_paths(db, &request.track_ids)?;
    let playlist = db
        .create_custom_playlist(&request.name, &paths, None)
        .map_err(|err| ApiError::bad(err.to_string()))?;
    to_value(&playlist)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdatePlaylistRequest {
    name: Option<String>,
    path: Option<String>,
    /// CustomPlaylist serializes its path as `id`; accept that spelling too.
    id: Option<String>,
    new_name: Option<String>,
    track_ids: Option<Vec<i64>>,
}

/// Finds an app-managed playlist by name or path. Scanned user playlists are
/// deliberately not editable through the agent API.
fn find_custom_playlist(
    db: &Database,
    name: Option<&str>,
    path: Option<&str>,
) -> Result<CustomPlaylist, ApiError> {
    if name.is_none() && path.is_none() {
        return Err(ApiError::bad("Provide name or path"));
    }
    db.get_custom_playlists()
        .map_err(|err| ApiError::internal(err.to_string()))?
        .into_iter()
        .find(|playlist| {
            path.is_none_or(|path| playlist.path == path)
                && name.is_none_or(|name| playlist.name == name)
        })
        .ok_or_else(|| ApiError::not_found("Playlist not found"))
}

pub fn update_playlist(body: &[u8], db: &Database) -> Result<Value, ApiError> {
    let request: UpdatePlaylistRequest = parse_json(body)?;
    let _guard = db
        .lock_playlist_writes()
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let target = find_custom_playlist(
        db,
        request.name.as_deref(),
        request.path.as_deref().or(request.id.as_deref()),
    )?;
    if let Some(ids) = request.track_ids.as_deref() {
        let paths = resolve_track_paths(db, ids)?;
        playlists::set_custom_playlist_tracks(db.playlists_dir(), &target.path, &paths)
            .map_err(|err| ApiError::bad(err.to_string()))?;
    }
    let updated = if let Some(new_name) = request.new_name.as_deref() {
        playlists::rename_custom_playlist(db.playlists_dir(), &target.path, new_name)
            .map_err(|err| ApiError::bad(err.to_string()))?
    } else {
        db.get_custom_playlists()
            .map_err(|err| ApiError::internal(err.to_string()))?
            .into_iter()
            .find(|playlist| playlist.path == target.path)
            .unwrap_or(target)
    };
    to_value(&updated)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlaylistRefRequest {
    name: Option<String>,
    path: Option<String>,
    id: Option<String>,
}

pub fn delete_playlist(body: &[u8], db: &Database) -> Result<Value, ApiError> {
    let request: PlaylistRefRequest = parse_json(body)?;
    let _guard = db
        .lock_playlist_writes()
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let target = find_custom_playlist(
        db,
        request.name.as_deref(),
        request.path.as_deref().or(request.id.as_deref()),
    )?;
    playlists::delete_custom_playlist(db.playlists_dir(), &target.path)
        .map_err(|err| ApiError::bad(err.to_string()))?;
    Ok(json!({
        "deleted": true,
        "name": target.name,
        "id": target.path,
    }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EditPlaylistTracksRequest {
    name: Option<String>,
    path: Option<String>,
    id: Option<String>,
    op: String,
    #[serde(default)]
    track_ids: Vec<i64>,
}

/// Appends or removes tracks without replacing the rest of the playlist.
pub fn edit_playlist_tracks(body: &[u8], db: &Database) -> Result<Value, ApiError> {
    let request: EditPlaylistTracksRequest = parse_json(body)?;
    if request.track_ids.is_empty() {
        return Err(ApiError::bad("trackIds must not be empty"));
    }
    let additions = resolve_track_paths(db, &request.track_ids)?;
    let _guard = db
        .lock_playlist_writes()
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let target = find_custom_playlist(
        db,
        request.name.as_deref(),
        request.path.as_deref().or(request.id.as_deref()),
    )?;
    let mut paths = target.track_paths;
    match request.op.as_str() {
        "add" => {
            let mut present: HashSet<String> = paths.iter().map(|path| safe_path(path)).collect();
            for path in additions {
                if present.insert(safe_path(&path)) {
                    paths.push(path);
                }
            }
        }
        "remove" => {
            let removals: HashSet<String> = additions.iter().map(|path| safe_path(path)).collect();
            paths.retain(|path| !removals.contains(&safe_path(path)));
        }
        other => {
            return Err(ApiError::bad(format!(
                "op must be 'add' or 'remove', got '{other}'"
            )))
        }
    }
    playlists::set_custom_playlist_tracks(db.playlists_dir(), &target.path, &paths)
        .map_err(|err| ApiError::bad(err.to_string()))?;
    let updated = db
        .get_custom_playlists()
        .map_err(|err| ApiError::internal(err.to_string()))?
        .into_iter()
        .find(|playlist| playlist.path == target.path)
        .ok_or_else(|| ApiError::internal("Playlist disappeared after editing"))?;
    to_value(&updated)
}

fn index_library(ctx: &AgentApiContext) -> Result<Value, ApiError> {
    if ctx
        .jobs
        .list()
        .iter()
        .any(|job| job.kind == "index" && !job.state.is_terminal())
    {
        return Err(ApiError::conflict("An index job is already running"));
    }
    let (job_id, token) = ctx.jobs.create("index", None, None);
    let jobs = Arc::clone(&ctx.jobs);
    let db = Arc::clone(&ctx.db);
    let sink = Arc::clone(&ctx.sink);
    let worker = job_id.clone();
    tokio::spawn(async move {
        if !jobs.start(&worker) {
            return;
        }
        let progress_jobs = Arc::clone(&jobs);
        let progress_id = worker.clone();
        let result = tokio::task::spawn_blocking(move || {
            Indexer::new().scan_library_sync(&db, false, &token, |fraction, message| {
                progress_jobs.progress(&progress_id, fraction, message)
            })
        })
        .await;
        match result {
            Ok(Ok(count)) => {
                sink.emit(CoreEvent::LibraryUpdated);
                jobs.progress(&worker, 1.0, &format!("{count} pistas actualizadas"));
                jobs.complete(&worker);
            }
            Ok(Err(err)) => {
                jobs.fail(&worker, &err.to_string());
            }
            Err(err) => {
                jobs.fail(&worker, &err.to_string());
            }
        }
    });
    Ok(json!({ "jobId": job_id }))
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct PlaybackRequest {
    track_id: Option<i64>,
    path: Option<String>,
    position_ms: Option<u64>,
    volume: Option<f32>,
    enabled: Option<bool>,
    #[serde(rename = "loopMode")]
    loop_mode: Option<LoopMode>,
    sleep_timer: Option<SleepTimerMode>,
}

fn playback_action(action: &str, body: &[u8], ctx: &AgentApiContext) -> Result<Value, ApiError> {
    let request: PlaybackRequest = if body.is_empty() {
        PlaybackRequest::default()
    } else {
        parse_json(body)?
    };
    let snap = match action {
        "play" => {
            if let Some(track) = if let Some(id) = request.track_id {
                Some(track_by_id(&ctx.db, id)?)
            } else if let Some(path) = request.path.as_deref() {
                Some(
                    ctx.db
                        .get_track_by_path(path)
                        .map_err(|err| ApiError::internal(err.to_string()))?
                        .ok_or_else(|| ApiError::not_found("Path is not in the library"))?,
                )
            } else {
                None
            } {
                let played = ctx
                    .player
                    .play_queue(vec![track], 0)
                    .map_err(ApiError::from_core)?;
                if let Some(position_ms) = request.position_ms {
                    ctx.player
                        .dispatch(PlayerCommand::Seek { position_ms })
                        .map_err(ApiError::from_core)?
                } else {
                    played
                }
            } else if ctx.player.snapshot().queue_len > 0 {
                ctx.player
                    .dispatch(PlayerCommand::Resume)
                    .map_err(ApiError::from_core)?
            } else {
                return Err(ApiError::bad("Provide trackId or path to play"));
            }
        }
        "pause" => ctx
            .player
            .dispatch(PlayerCommand::Pause)
            .map_err(ApiError::from_core)?,
        "resume" => ctx
            .player
            .dispatch(PlayerCommand::Resume)
            .map_err(ApiError::from_core)?,
        "stop" => ctx
            .player
            .dispatch(PlayerCommand::Stop)
            .map_err(ApiError::from_core)?,
        "toggle" => ctx
            .player
            .dispatch(PlayerCommand::Toggle)
            .map_err(ApiError::from_core)?,
        "next" => ctx
            .player
            .dispatch(PlayerCommand::Next)
            .map_err(ApiError::from_core)?,
        "previous" => ctx
            .player
            .dispatch(PlayerCommand::Previous)
            .map_err(ApiError::from_core)?,
        "seek" => {
            let position_ms = request
                .position_ms
                .ok_or_else(|| ApiError::bad("seek needs positionMs"))?;
            ctx.player
                .dispatch(PlayerCommand::Seek { position_ms })
                .map_err(ApiError::from_core)?
        }
        "volume" => {
            let volume = request
                .volume
                .ok_or_else(|| ApiError::bad("volume needs volume (0..1)"))?;
            ctx.player
                .dispatch(PlayerCommand::SetVolume { volume })
                .map_err(ApiError::from_core)?
        }
        "shuffle" => {
            let enabled = request
                .enabled
                .unwrap_or_else(|| !ctx.player.snapshot().shuffle);
            ctx.player
                .dispatch(PlayerCommand::SetShuffle { enabled })
                .map_err(ApiError::from_core)?
        }
        "loop" => {
            let mode = request
                .loop_mode
                .ok_or_else(|| ApiError::bad("loop needs loopMode"))?;
            ctx.player
                .dispatch(PlayerCommand::SetLoop { mode })
                .map_err(ApiError::from_core)?
        }
        "sleep" => {
            let mode = request
                .sleep_timer
                .ok_or_else(|| ApiError::bad("sleep needs sleepTimer"))?;
            ctx.player
                .dispatch(PlayerCommand::SetSleepTimer { mode })
                .map_err(ApiError::from_core)?
        }
        _ => {
            return Err(ApiError::not_found(format!(
                "Unknown playback action '{action}'"
            )))
        }
    };
    to_value(&snap)
}

async fn lyrics_get(track_id: i64, query: &str, ctx: &AgentApiContext) -> Result<Value, ApiError> {
    let track = track_by_id(&ctx.db, track_id)?;
    let online = query_param(query, "online")?.is_some_and(|value| value == "1" || value == "true");
    let result = ctx
        .integrations
        .get_lyrics(&track, Some(&ctx.db), online, false, false)
        .await
        .map_err(|err| ApiError::not_found(err.to_string()))?;
    to_value(&result)
}

#[derive(Deserialize)]
struct LyricsSetRequest {
    lrc: String,
    #[serde(default)]
    overwrite: bool,
}

fn lyrics_set(track_id: i64, body: &[u8], ctx: &AgentApiContext) -> Result<Value, ApiError> {
    let request: LyricsSetRequest = parse_json(body)?;
    let track = track_by_id(&ctx.db, track_id)?;
    let saved = write_agent_lrc(&track, &request.lrc, request.overwrite, Some(&ctx.db)).map_err(
        |reason| match reason.as_str() {
            "invalid_lrc" => ApiError::new(422, "The LRC has no valid [mm:ss] timestamps"),
            "sidecar_exists" => {
                ApiError::conflict("A .lrc sidecar exists; pass overwrite:true to replace it")
            }
            other => ApiError::internal(format!("Could not save lyrics: {other}")),
        },
    )?;
    Ok(json!({ "saved": saved, "trackId": track_id }))
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct AlignRequest {
    engine: Option<String>,
    text: Option<String>,
}

async fn lyrics_align(
    track_id: i64,
    body: &[u8],
    ctx: &AgentApiContext,
) -> Result<Value, ApiError> {
    let request: AlignRequest = if body.is_empty() {
        AlignRequest::default()
    } else {
        parse_json(body)?
    };
    let engine = request.engine.as_deref().unwrap_or("local");
    if engine != "local" {
        return Err(ApiError::unavailable(
            "Only the local engine is available; remote alignment arrives with the compute-peer phase",
        ));
    }
    if !cfg!(target_os = "windows") {
        return Err(ApiError::unavailable(
            "Local alignment is Windows-only for now",
        ));
    }
    let track = track_by_id(&ctx.db, track_id)?;
    if sidecar_blocks_generated_lrc(&track) {
        return Err(ApiError::conflict(
            "The track has a hand-edited .lrc sidecar; alignment never overwrites it. Replace it with lyrics set --overwrite first",
        ));
    }
    let (text, lines) = match request.text {
        Some(text) => {
            let lines = parse_lrc(&text);
            if lines.is_empty() {
                return Err(ApiError::new(
                    422,
                    "text has no valid [mm:ss] timestamps; send plain text through the peer flow instead",
                ));
            }
            (text, lines)
        }
        None => {
            let current = ctx
                .integrations
                .get_lyrics(&track, Some(&ctx.db), false, false, false)
                .await
                .map_err(|err| ApiError::not_found(err.to_string()))?;
            (current.text, current.lines)
        }
    };
    let selected_model = ctx.settings.get().whisper_model_id;
    let internet = ctx.settings.internet().clone();
    let app_data = ctx.paths.app_data.clone();
    let (job_id, token) = ctx.jobs.create("align", Some(track.id), None);
    let jobs = Arc::clone(&ctx.jobs);
    let db = Arc::clone(&ctx.db);
    let worker = job_id.clone();
    tokio::spawn(async move {
        jobs.start(&worker);
        if token.is_cancelled() {
            return;
        }
        jobs.progress(&worker, 0.1, "alineando letra");
        let result = crate::integrations::with_internet_access(
            &internet,
            align_track_local(
                &app_data,
                &db,
                track,
                text,
                lines,
                true,
                LocalSyncPlan::Auto,
                true,
                &selected_model,
            ),
        )
        .await;
        match result {
            Ok(output) => {
                let message = match &output.saved_lrc_path {
                    Some(_) => "letra guardada junto a la pista",
                    None => "alineación terminada sin sidecar; revisá lyrics get",
                };
                jobs.progress(&worker, 1.0, message);
                jobs.complete(&worker);
            }
            Err(err) => {
                jobs.fail(&worker, &err);
            }
        }
    });
    Ok(json!({ "jobId": job_id }))
}

fn analysis_get(track_id: i64, ctx: &AgentApiContext) -> Result<Value, ApiError> {
    let hash = ctx
        .db
        .get_audio_hash(track_id)
        .map_err(|err| ApiError::internal(err.to_string()))?
        .ok_or_else(|| ApiError::not_found("Track has no audio hash yet; run index first"))?;
    let analysis = ctx
        .db
        .get_track_analysis(&hash)
        .map_err(|err| ApiError::internal(err.to_string()))?
        .ok_or_else(|| ApiError::not_found("Track has not been analyzed yet"))?;
    to_value(&analysis)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AnalyzeRequest {
    track_ids: Option<Vec<i64>>,
    limit: Option<u32>,
    #[serde(default)]
    force: bool,
}

fn analysis_start(body: &[u8], ctx: &AgentApiContext) -> Result<Value, ApiError> {
    let request: AnalyzeRequest = if body.is_empty() {
        AnalyzeRequest {
            track_ids: None,
            limit: None,
            force: false,
        }
    } else {
        parse_json(body)?
    };
    if ctx
        .jobs
        .list()
        .iter()
        .any(|job| job.kind == "analyze" && !job.state.is_terminal())
    {
        return Err(ApiError::conflict("An analysis job is already running"));
    }
    let tracks = match request.track_ids {
        Some(ids) => {
            let mut tracks = Vec::with_capacity(ids.len());
            for id in ids {
                tracks.push(track_by_id(&ctx.db, id)?);
            }
            tracks
        }
        None => pending_analysis_tracks(&ctx.db, request.limit, request.force),
    };
    let job_id = start_analysis_job(
        Arc::clone(&ctx.db),
        Arc::clone(&ctx.jobs),
        Arc::clone(&ctx.ml),
        ctx.paths.models_dir(),
        tracks,
        request.force,
    );
    Ok(json!({ "jobId": job_id }))
}

fn file_mtime_ms(path: &str) -> i64 {
    fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or(0)
}

fn pending_analysis_tracks(db: &Database, limit: Option<u32>, force: bool) -> Vec<Track> {
    let mut pending = Vec::new();
    let Ok(tracks) = db.get_tracks(None) else {
        return pending;
    };
    for track in tracks {
        if limit.is_some_and(|max| pending.len() >= max as usize) {
            break;
        }
        let Ok(metadata) = fs::metadata(&track.path) else {
            continue;
        };
        if !metadata.is_file() {
            continue;
        }
        if !force {
            let up_to_date = db
                .get_audio_hash(track.id)
                .ok()
                .flatten()
                .and_then(|hash| db.get_track_analysis(&hash).ok().flatten())
                .is_some_and(|existing| {
                    existing.analyzer_version == ANALYZER_VERSION
                        && existing.file_size == metadata.len() as i64
                        && existing.file_mtime == file_mtime_ms(&track.path)
                });
            if up_to_date {
                continue;
            }
        }
        pending.push(track);
    }
    pending
}

pub(crate) fn start_analysis_job(
    db: Arc<Database>,
    jobs: Arc<JobManager>,
    ml: Arc<MoodAnalyzer>,
    models_dir: PathBuf,
    tracks: Vec<Track>,
    force: bool,
) -> String {
    let (job_id, token) = jobs.create("analyze", None, None);
    if tracks.is_empty() {
        jobs.start(&job_id);
        jobs.complete(&job_id);
        return job_id;
    }
    let worker_job_id = job_id.clone();
    let watchdog_jobs = Arc::clone(&jobs);
    let watchdog_id = job_id.clone();
    let handle = tokio::task::spawn_blocking(move || {
        jobs.start(&worker_job_id);
        let total = tracks.len();
        let mut failures = 0usize;
        let mut last_error = String::new();
        for (index, track) in tracks.iter().enumerate() {
            if token.is_cancelled() {
                return;
            }
            jobs.progress(
                &worker_job_id,
                index as f32 / total as f32,
                &format!("{}/{} · {}", index + 1, total, track.title),
            );
            if let Err(err) = analyze_track_row(&db, &ml, &models_dir, track, force) {
                failures += 1;
                log::warn!("[analysis] {}: {err}", track.path);
                last_error = err;
            }
        }
        if failures == total {
            jobs.fail(&worker_job_id, &last_error);
        } else {
            jobs.complete(&worker_job_id);
        }
    });
    // A panic in the blocking worker skips the calls above and would leave the
    // job Running forever, blocking every later analysis.
    tokio::spawn(async move {
        if handle.await.is_err() {
            watchdog_jobs.fail(&watchdog_id, "Analysis worker panicked");
        }
    });
    job_id
}

fn analyze_track_row(
    db: &Database,
    ml: &MoodAnalyzer,
    models_dir: &Path,
    track: &Track,
    force: bool,
) -> Result<(), String> {
    let audio_hash = match db.get_audio_hash(track.id).map_err(|e| e.to_string())? {
        Some(hash) => hash,
        None => {
            let hash = audio_hash_for_path(Path::new(&track.path))
                .ok_or_else(|| format!("Could not read '{}'", track.path))?;
            db.set_audio_hash(track.id, &hash)
                .map_err(|e| e.to_string())?;
            hash
        }
    };
    let metadata =
        fs::metadata(&track.path).map_err(|e| format!("Could not read '{}': {e}", track.path))?;
    let file_size = metadata.len() as i64;
    let file_mtime = file_mtime_ms(&track.path);

    if !force {
        if let Some(existing) = db
            .get_track_analysis(&audio_hash)
            .map_err(|e| e.to_string())?
        {
            if existing.analyzer_version == ANALYZER_VERSION
                && existing.file_size == file_size
                && existing.file_mtime == file_mtime
            {
                return Ok(());
            }
        }
    }

    let analysis = ml
        .analyze_to_track_analysis(
            Path::new(&track.path),
            models_dir,
            &audio_hash,
            file_size,
            file_mtime,
        )
        .map_err(|e| e.to_string())?;
    db.save_track_analysis(&analysis)
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn sanitized_settings_value(ctx: &AgentApiContext) -> Result<Value, ApiError> {
    let mut settings_val = serde_json::to_value(ctx.settings.get())
        .map_err(|err| ApiError::internal(err.to_string()))?;
    if let Some(obj) = settings_val.as_object_mut() {
        obj.remove("syncToken");
        obj.insert(
            "appVersion".to_string(),
            Value::String(env!("CARGO_PKG_VERSION").to_string()),
        );
        obj.insert("capabilities".to_string(), capabilities(ctx));
    }
    Ok(settings_val)
}

fn settings_get(ctx: &AgentApiContext) -> Result<Value, ApiError> {
    sanitized_settings_value(ctx)
}

fn settings_patch(body: &[u8], ctx: &AgentApiContext) -> Result<Value, ApiError> {
    let patch: SettingsPatch = parse_json(body)?;
    ctx.settings.patch(patch).map_err(ApiError::from_core)?;
    ctx.player.sync_settings();
    sanitized_settings_value(ctx)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PluginInstallBody {
    url: Option<String>,
    sha256: Option<String>,
    dir: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PluginCatalogueInstallBody {
    id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PluginConfigBody {
    config: Option<Value>,
    enabled: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PluginResolveBody {
    remote_id: String,
    quality: Option<String>,
}

fn plugins_list(ctx: &AgentApiContext) -> Result<Value, ApiError> {
    let items = ctx.plugins.list_plugins().map_err(ApiError::from_core)?;
    to_value(&items)
}

fn plugins_marketplace(ctx: &AgentApiContext) -> Result<Value, ApiError> {
    let items = ctx
        .plugins
        .discover_plugin_catalogue(crate::plugins::RegistryRefresh::All)
        .map_err(ApiError::from_core)?;
    to_value(&items.entries)
}

fn plugins_install(body: &[u8], ctx: &AgentApiContext) -> Result<Value, ApiError> {
    let req: PluginInstallBody = parse_json(body)?;
    let info = if let Some(url) = req.url.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        ctx.plugins
            .install_from_url(url, req.sha256.as_deref())
            .map_err(ApiError::from_core)?
    } else if let Some(dir) = req.dir.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        ctx.plugins
            .install_from_dir(Path::new(dir))
            .map_err(ApiError::from_core)?
    } else {
        return Err(ApiError::bad("Provide either 'url' or 'dir'"));
    };
    to_value(&info)
}

fn plugins_install_catalogue(body: &[u8], ctx: &AgentApiContext) -> Result<Value, ApiError> {
    let req: PluginCatalogueInstallBody = parse_json(body)?;
    let id = req.id.trim();
    if id.is_empty() {
        return Err(ApiError::bad("Provide the catalogue plugin 'id'"));
    }
    let entry = ctx
        .plugins
        .discover_plugin_catalogue(crate::plugins::RegistryRefresh::All)
        .map_err(ApiError::from_core)?
        .entries
        .into_iter()
        .find(|entry| entry.id == id)
        .ok_or_else(|| ApiError::not_found(format!("No catalogue plugin '{id}'")))?;
    let info = match ctx.plugins.get_plugin(id) {
        Ok(current) if current.manifest.version == entry.version => current,
        _ => ctx
            .plugins
            .install_catalogue_entry(&entry)
            .map_err(ApiError::from_core)?,
    };
    to_value(&info)
}

fn plugins_connect(id: &str, ctx: &AgentApiContext) -> Result<Value, ApiError> {
    let info = ctx
        .plugins
        .connect_plugin(id)
        .map_err(ApiError::from_core)?;
    to_value(&info)
}

fn plugins_disconnect(id: &str, ctx: &AgentApiContext) -> Result<Value, ApiError> {
    let info = ctx
        .plugins
        .disconnect_plugin(id)
        .map_err(ApiError::from_core)?;
    to_value(&info)
}

fn plugins_config(id: &str, body: &[u8], ctx: &AgentApiContext) -> Result<Value, ApiError> {
    let req: PluginConfigBody = parse_json(body)?;
    let info = if let Some(cfg) = req.config {
        ctx.plugins
            .set_config(id, cfg, req.enabled)
            .map_err(ApiError::from_core)?
    } else if let Some(enabled) = req.enabled {
        ctx.plugins
            .set_enabled(id, enabled)
            .map_err(ApiError::from_core)?
    } else {
        return Err(ApiError::bad("Provide 'config' and/or 'enabled'"));
    };
    to_value(&info)
}

fn plugins_uninstall(id: &str, ctx: &AgentApiContext) -> Result<Value, ApiError> {
    ctx.plugins.uninstall(id).map_err(ApiError::from_core)?;
    Ok(json!({ "uninstalled": true, "id": id }))
}

fn plugins_search(id: &str, query: &str, ctx: &AgentApiContext) -> Result<Value, ApiError> {
    let q = query_param(query, "q")?.unwrap_or_default();
    let kind = query_param(query, "kind")?
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "track".to_string());
    let page = query_param(query, "page")?
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0);
    let res = ctx
        .plugins
        .search(id, &q, &kind, page)
        .map_err(ApiError::from_core)?;
    to_value(&res)
}

fn plugins_resolve(id: &str, body: &[u8], ctx: &AgentApiContext) -> Result<Value, ApiError> {
    let req: PluginResolveBody = parse_json(body)?;
    let resolved = ctx
        .plugins
        .resolve_stream(id, &req.remote_id, req.quality.as_deref())
        .map_err(ApiError::from_core)?;
    to_value(&resolved)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PluginDownloadBody {
    remote_id: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    artists: Vec<String>,
    #[serde(default)]
    album: Option<String>,
    #[serde(default)]
    duration_ms: u64,
    #[serde(default)]
    artwork_url: Option<String>,
    #[serde(default)]
    quality: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PluginImportPlaylistBody {
    remote_id: String,
    #[serde(default)]
    name: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct PluginImportPageBody {
    #[serde(default = "default_page_zero")]
    page: u32,
}

fn default_page_zero() -> u32 {
    0
}

async fn plugins_download(id: &str, body: &[u8], ctx: &AgentApiContext) -> Result<Value, ApiError> {
    let req: PluginDownloadBody = parse_json(body)?;
    ctx.plugins
        .check_capability(id, PluginCapability::Download)
        .map_err(ApiError::from_core)?;
    let plugin_id = id.to_string();
    let track = PluginTrack {
        remote_id: req.remote_id.clone(),
        title: req.title.unwrap_or_else(|| req.remote_id.clone()),
        artists: req.artists,
        album: req.album.unwrap_or_default(),
        duration_ms: req.duration_ms,
        artwork_url: req.artwork_url,
        ..Default::default()
    };
    let quality = req.quality;
    let plugins = Arc::clone(&ctx.plugins);
    let db = Arc::clone(&ctx.db);
    let jobs = Arc::clone(&ctx.jobs);
    let downloads_dir = ctx.paths.downloads_dir();

    let result = tokio::task::spawn_blocking(move || {
        downloader::download_plugin_track(
            &plugins,
            &db,
            &Indexer::new(),
            &jobs,
            &downloads_dir,
            &plugin_id,
            &track,
            quality.as_deref(),
        )
    })
    .await
    .map_err(|err| ApiError::internal(err.to_string()))?
    .map_err(ApiError::from_core)?;
    to_value(&result)
}

async fn plugins_import_playlist(
    id: &str,
    body: &[u8],
    ctx: &AgentApiContext,
) -> Result<Value, ApiError> {
    let req: PluginImportPlaylistBody = parse_json(body)?;
    ctx.plugins
        .check_capability(id, PluginCapability::ImportPlaylists)
        .map_err(ApiError::from_core)?;
    let plugin_id = id.to_string();
    let plugins = Arc::clone(&ctx.plugins);
    let db = Arc::clone(&ctx.db);

    let report = tokio::task::spawn_blocking(move || {
        importer::import_playlist(
            &plugins,
            &db,
            &plugin_id,
            &req.remote_id,
            req.name.as_deref(),
        )
    })
    .await
    .map_err(|err| ApiError::internal(err.to_string()))?
    .map_err(ApiError::from_core)?;
    to_value(&report)
}

async fn plugins_import_likes(
    id: &str,
    body: &[u8],
    ctx: &AgentApiContext,
) -> Result<Value, ApiError> {
    let req: PluginImportPageBody = if body.is_empty() {
        PluginImportPageBody::default()
    } else {
        parse_json(body)?
    };
    ctx.plugins
        .check_capability(id, PluginCapability::ImportLikes)
        .map_err(ApiError::from_core)?;
    let plugin_id = id.to_string();
    let plugins = Arc::clone(&ctx.plugins);
    let db = Arc::clone(&ctx.db);

    let report = tokio::task::spawn_blocking(move || {
        importer::import_likes(&plugins, &db, &plugin_id, req.page)
    })
    .await
    .map_err(|err| ApiError::internal(err.to_string()))?
    .map_err(ApiError::from_core)?;
    to_value(&report)
}

async fn plugins_import_subscriptions(
    id: &str,
    body: &[u8],
    ctx: &AgentApiContext,
) -> Result<Value, ApiError> {
    let req: PluginImportPageBody = if body.is_empty() {
        PluginImportPageBody::default()
    } else {
        parse_json(body)?
    };
    ctx.plugins
        .check_capability(id, PluginCapability::ImportSubscriptions)
        .map_err(ApiError::from_core)?;
    let plugin_id = id.to_string();
    let plugins = Arc::clone(&ctx.plugins);
    let db = Arc::clone(&ctx.db);

    let report = tokio::task::spawn_blocking(move || {
        importer::import_subscriptions(&plugins, &db, &plugin_id, req.page)
    })
    .await
    .map_err(|err| ApiError::internal(err.to_string()))?
    .map_err(ApiError::from_core)?;
    to_value(&report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;
    use std::io::Write;
    use std::time::SystemTime;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    static TEST_SERVER_COUNTER: AtomicU64 = AtomicU64::new(0);

    #[derive(Default)]
    struct CountingSink {
        library_updates: std::sync::atomic::AtomicUsize,
    }

    impl crate::contracts::EventSink for CountingSink {
        fn emit(&self, event: CoreEvent) {
            if matches!(event, CoreEvent::LibraryUpdated) {
                self.library_updates.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    struct TestServer {
        root: PathBuf,
        paths: AppPaths,
        db: Arc<Database>,
        settings: Arc<SettingsStore>,
        player: Arc<Player>,
        sink: Arc<CountingSink>,
        jobs: Arc<JobManager>,
        api: Option<RunningAgentApi>,
    }

    impl Drop for TestServer {
        fn drop(&mut self) {
            if let Some(api) = self.api.take() {
                api.shutdown_tx.send(true).ok();
                api.task.abort();
            }
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn write_test_wav(dir: &Path, name: &str) -> PathBuf {
        let sample_rate = 48_000u32;
        let channels = 2u16;
        let path = dir.join(name);
        let num_frames = (sample_rate as f32 * 0.1) as u32;
        let data_size = num_frames * 4;
        let riff_size = 36 + data_size;
        let mut f = fs::File::create(&path).unwrap();
        f.write_all(b"RIFF").unwrap();
        f.write_all(&riff_size.to_le_bytes()).unwrap();
        f.write_all(b"WAVE").unwrap();
        f.write_all(b"fmt ").unwrap();
        f.write_all(&16u32.to_le_bytes()).unwrap();
        f.write_all(&1u16.to_le_bytes()).unwrap();
        f.write_all(&channels.to_le_bytes()).unwrap();
        f.write_all(&sample_rate.to_le_bytes()).unwrap();
        f.write_all(&(sample_rate * 4).to_le_bytes()).unwrap();
        f.write_all(&4u16.to_le_bytes()).unwrap();
        f.write_all(&16u16.to_le_bytes()).unwrap();
        f.write_all(b"data").unwrap();
        f.write_all(&data_size.to_le_bytes()).unwrap();
        for i in 0..num_frames {
            let s = (2.0 * PI * 440.0 * i as f32 / sample_rate as f32).sin();
            let v = (s * 12_000.0) as i16;
            f.write_all(&v.to_le_bytes()).unwrap();
            f.write_all(&v.to_le_bytes()).unwrap();
        }
        path
    }

    async fn spawn_server() -> TestServer {
        spawn_server_with_app_dir("app_data").await
    }

    async fn spawn_server_with_app_dir(app_dir: &str) -> TestServer {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or(0);
        let sequence = TEST_SERVER_COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "ciacco-agent-api-{}-{stamp}-{sequence}",
            std::process::id()
        ));
        fs::create_dir_all(&root).unwrap();
        let paths = AppPaths::from_root(root.join(app_dir), root.join("playlists"));
        paths.ensure_dirs().unwrap();
        let db = Arc::new(Database::open_with_paths(&paths).unwrap());
        let sink = Arc::new(CountingSink::default());
        let settings = Arc::new(SettingsStore::load_or_default(&paths, sink.clone()));
        let audio = Arc::new(AudioEngine::new_with_options(sink.clone(), false));
        let player = Arc::new(Player::new(
            Arc::clone(&audio),
            Arc::clone(&db),
            Arc::clone(&settings),
            sink.clone(),
            paths.clone(),
        ));
        let ctx = AgentApiContext {
            token: String::new(),
            #[cfg(feature = "jam-loopback")]
            jam: Default::default(),
            db: Arc::clone(&db),
            settings: Arc::clone(&settings),
            player: Arc::clone(&player),
            sync: Arc::new(SyncManager::new()),
            jobs: Arc::new(JobManager::new()),
            audio,
            integrations: Arc::new(Integrations::with_app_data_dir(
                &paths.app_data,
                settings.internet().clone(),
            )),
            ml: Arc::new(MoodAnalyzer::new()),
            plugins: Arc::new(PluginManager::new(
                paths.plugins_dir(),
                paths.plugin_registry_cache_dir(),
                Arc::clone(&db),
                Arc::clone(&settings),
            )),
            paths: paths.clone(),
            sink: sink.clone(),
        };
        let jobs = Arc::clone(&ctx.jobs);
        let api = spawn(ctx).await.unwrap();
        TestServer {
            root,
            paths,
            db,
            settings,
            player,
            sink,
            jobs,
            api: Some(api),
        }
    }

    async fn raw_request(port: u16, request: &str) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut response = Vec::new();
        let mut chunk = [0u8; 4096];
        while let Ok(read) = stream.read(&mut chunk).await {
            if read == 0 {
                break;
            }
            response.extend_from_slice(&chunk[..read]);
        }
        String::from_utf8_lossy(&response).into_owned()
    }

    fn get_req(target: &str, host: &str, token: Option<&str>) -> String {
        let auth = token
            .map(|t| format!("Authorization: Bearer {t}\r\n"))
            .unwrap_or_default();
        format!("GET {target} HTTP/1.1\r\nHost: {host}\r\n{auth}Connection: close\r\n\r\n")
    }

    fn post_req(target: &str, host: &str, token: Option<&str>, body: &str) -> String {
        let auth = token
            .map(|t| format!("Authorization: Bearer {t}\r\n"))
            .unwrap_or_default();
        format!(
            "POST {target} HTTP/1.1\r\nHost: {host}\r\n{auth}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    }

    fn body_json(raw: &str) -> Value {
        let (_, body) = raw.split_once("\r\n\r\n").unwrap();
        serde_json::from_str(body).unwrap()
    }

    #[tokio::test]
    async fn status_enforces_bearer_auth_and_loopback_host() {
        let server = spawn_server().await;
        let api = server.api.as_ref().unwrap();
        let host = format!("127.0.0.1:{}", api.port());

        let missing_auth = raw_request(api.port(), &get_req("/v1/status", &host, None)).await;
        assert!(missing_auth.starts_with("HTTP/1.1 401"), "{missing_auth}");

        let wrong_auth =
            raw_request(api.port(), &get_req("/v1/status", &host, Some("wrong"))).await;
        assert!(wrong_auth.starts_with("HTTP/1.1 401"), "{wrong_auth}");

        let bad_host = raw_request(
            api.port(),
            &get_req("/v1/status", "evil.example", Some(api.token())),
        )
        .await;
        assert!(bad_host.starts_with("HTTP/1.1 403"), "{bad_host}");

        let ok = raw_request(api.port(), &get_req("/v1/status", &host, Some(api.token()))).await;
        assert!(ok.starts_with("HTTP/1.1 200"), "{ok}");
        let parsed = body_json(&ok);
        assert_eq!(parsed["apiVersion"], 1);
    }

    #[cfg(feature = "jam-loopback")]
    #[tokio::test]
    async fn jam_loopback_host_and_guest_can_approve_exactly_one_track() {
        let server = spawn_server().await;
        let music = server.root.join("music");
        fs::create_dir_all(&music).unwrap();
        server.db.add_folder(&music.to_string_lossy()).unwrap();
        write_test_wav(&music, "host-track.wav");
        write_test_wav(&music, "offered-track.wav");
        Indexer::new().index_all_sync(&server.db).unwrap();
        let tracks = server.db.get_tracks(None).unwrap();
        let host_track = tracks
            .iter()
            .find(|t| t.title == "host-track")
            .unwrap()
            .clone();
        let offer_track = tracks
            .iter()
            .find(|t| t.title == "offered-track")
            .unwrap()
            .clone();
        let api = server.api.as_ref().unwrap();
        let port = api.port();
        let address = format!("127.0.0.1:{port}");
        let host = Some(api.token());

        let status = raw_request(port, &get_req("/v1/jam/host/status", &address, host)).await;
        assert_eq!(body_json(&status)["open"], false);
        let open = raw_request(port, &post_req("/v1/jam/host/open", &address, host, "{}")).await;
        assert_eq!(body_json(&open)["scope"], "loopback");
        let invite = body_json(
            &raw_request(port, &post_req("/v1/jam/host/invite", &address, host, "{}")).await,
        );
        assert_eq!(invite["expires_in_seconds"], 120);
        let code = invite["code"].as_str().unwrap();
        let wrong_scope = raw_request(
            port,
            &get_req("/v1/jam/guest/shortlist", &address, Some(code)),
        )
        .await;
        assert!(wrong_scope.starts_with("HTTP/1.1 401"));
        let cancel = raw_request(
            port,
            &post_req("/v1/jam/host/cancel-invite", &address, host, "{}"),
        )
        .await;
        assert_eq!(body_json(&cancel)["cancelled"], true);
        let body = json!({"code":code}).to_string();
        let cancelled = raw_request(
            port,
            &post_req("/v1/jam/guest/redeem", &address, None, &body),
        )
        .await;
        assert!(cancelled.starts_with("HTTP/1.1 401"));
        let invite = body_json(
            &raw_request(port, &post_req("/v1/jam/host/invite", &address, host, "{}")).await,
        );
        let body = json!({"code":invite["code"]}).to_string();
        let admitted = body_json(
            &raw_request(
                port,
                &post_req("/v1/jam/guest/redeem", &address, None, &body),
            )
            .await,
        );
        let spent = raw_request(
            port,
            &post_req("/v1/jam/guest/redeem", &address, None, &body),
        )
        .await;
        assert!(spent.starts_with("HTTP/1.1 401"));
        let guest = admitted["token"].as_str();
        assert_eq!(guest.unwrap().len(), 64);
        let forbidden = raw_request(port, &get_req("/v1/library/tracks", &address, guest)).await;
        assert!(forbidden.starts_with("HTTP/1.1 401"));
        let empty = raw_request(port, &get_req("/v1/jam/guest/shortlist", &address, guest)).await;
        assert_eq!(body_json(&empty)["offers"], json!([]));

        let body = json!({"track_id":offer_track.id}).to_string();
        let published = body_json(
            &raw_request(
                port,
                &post_req("/v1/jam/host/publish", &address, host, &body),
            )
            .await,
        );
        let shortlist = body_json(
            &raw_request(port, &get_req("/v1/jam/guest/shortlist", &address, guest)).await,
        );
        assert_eq!(
            shortlist,
            json!({"offers":[{"id":published["id"],"title":offer_track.title,"artist":offer_track.artists.join(", ")}]})
        );
        let body = json!({"id":published["id"]}).to_string();
        let proposed = body_json(
            &raw_request(
                port,
                &post_req("/v1/jam/guest/propose", &address, guest, &body),
            )
            .await,
        );
        let body = proposed.to_string();
        let queue_empty = raw_request(
            port,
            &post_req("/v1/jam/host/approve", &address, host, &body),
        )
        .await;
        assert!(queue_empty.starts_with("HTTP/1.1 409"));
        assert!(server.player.queue().is_empty());
        let pending =
            body_json(&raw_request(port, &get_req("/v1/jam/host/pending", &address, host)).await);
        assert_eq!(pending["proposals"][0]["id"], proposed["id"]);
        server.player.play_queue(vec![host_track], 0).unwrap();
        let approved = raw_request(
            port,
            &post_req("/v1/jam/host/approve", &address, host, &body),
        )
        .await;
        assert_eq!(body_json(&approved)["queued"], true);
        assert_eq!(server.player.queue().len(), 2);
        let repeated = raw_request(
            port,
            &post_req("/v1/jam/host/approve", &address, host, &body),
        )
        .await;
        assert!(repeated.starts_with("HTTP/1.1 404"));
        assert_eq!(server.player.queue().len(), 2);

        let body = json!({"id":admitted["id"]}).to_string();
        raw_request(
            port,
            &post_req("/v1/jam/host/revoke", &address, host, &body),
        )
        .await;
        let revoked = raw_request(port, &get_req("/v1/jam/guest/shortlist", &address, guest)).await;
        assert!(revoked.starts_with("HTTP/1.1 401"));
        let admitted_again = body_json(
            &raw_request(port, &post_req("/v1/jam/host/admit", &address, host, "{}")).await,
        );
        assert_ne!(admitted_again["id"], admitted["id"]);
        assert_ne!(admitted_again["token"], admitted["token"]);
        let second = admitted_again["token"].as_str();
        let second_list =
            raw_request(port, &get_req("/v1/jam/guest/shortlist", &address, second)).await;
        assert_eq!(body_json(&second_list), shortlist);
        let closed = raw_request(port, &post_req("/v1/jam/host/close", &address, host, "{}")).await;
        assert_eq!(body_json(&closed)["open"], false);
        let stale = raw_request(port, &get_req("/v1/jam/guest/shortlist", &address, second)).await;
        assert!(stale.starts_with("HTTP/1.1 401"));
    }

    #[cfg(feature = "jam-loopback")]
    #[ignore = "explicit local QA: requires Python cryptography and optionally JDK 21"]
    #[tokio::test]
    async fn jam_tls_guest_redeems_one_time_invite() {
        let python = std::env::var_os("CIACCO_JAM_TLS_PYTHON").expect("QA Python executable");
        let server = spawn_server_with_app_dir("ciacco-jam-tls-qa-test").await;
        let music = server.root.join("music");
        fs::create_dir_all(&music).unwrap();
        server.db.add_folder(&music.to_string_lossy()).unwrap();
        write_test_wav(&music, "tls-fixture.wav");
        Indexer::new().index_all_sync(&server.db).unwrap();
        let tracks = server.db.get_tracks(None).unwrap();
        assert_eq!(tracks.len(), 1);
        let script =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/windows/jam_tls_loopback.py");
        #[cfg(feature = "jam-tls-loopback")]
        let (native, material) = {
            let material = server.root.join("tls-material");
            let generated = tokio::time::timeout(
                Duration::from_secs(20),
                tokio::process::Command::new(&python)
                    .arg("-I")
                    .arg(&script)
                    .arg("--material-dir")
                    .arg(&material)
                    .kill_on_drop(true)
                    .output(),
            )
            .await
            .expect("certificate preparation timed out")
            .unwrap();
            assert!(
                generated.status.success(),
                "TLS materials: {}",
                String::from_utf8_lossy(&generated.stderr)
            );
            let context = server.api.as_ref().unwrap().jam_tls_context();
            let native = jam_tls::spawn(
                context,
                fs::read(material.join("leaf.der")).unwrap(),
                fs::read(material.join("leaf-key.der")).unwrap(),
            )
            .await
            .unwrap();
            assert!(native.address().ip().is_loopback());
            (native, material)
        };
        let mut command = tokio::process::Command::new(python);
        command
            .arg("-I")
            .arg(script)
            .arg(&server.paths.app_data)
            .arg(tracks[0].id.to_string())
            .kill_on_drop(true);
        #[cfg(feature = "jam-tls-loopback")]
        command
            .arg("--native-dir")
            .arg(material)
            .arg("--native-port")
            .arg(native.address().port().to_string());
        if let Some(java) = std::env::var_os("CIACCO_JAM_TLS_JAVA_HOME") {
            command.arg("--java-home").arg(java);
        }
        let output = tokio::time::timeout(Duration::from_secs(60), command.output())
            .await
            .expect("TLS QA timed out")
            .expect("TLS QA process");
        assert!(
            output.status.success(),
            "TLS QA: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let result: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(result["protocol"], "TLSv1.3");
        assert_eq!(result["invitation_reuse_rejected"], true);
        assert_eq!(result["wrong_identity_rejected"], true);
        assert_eq!(result["proposed_then_revoked"], true);
        if std::env::var_os("CIACCO_JAM_TLS_JAVA_HOME").is_some() {
            assert_eq!(result["jdk21_guest_correct_and_wrong_ca"], true);
        }
        #[cfg(feature = "jam-tls-loopback")]
        {
            assert_eq!(result["native_rustls"], true);
            let address = native.address();
            native.stop().await;
            assert!(TcpStream::connect(address).await.is_err());
        }
        println!("QA TLS: {result}");
    }

    #[tokio::test]
    async fn playback_next_mutates_player_directly() {
        let server = spawn_server().await;
        let music = server.root.join("music");
        fs::create_dir_all(&music).unwrap();
        server.db.add_folder(&music.to_string_lossy()).unwrap();
        write_test_wav(&music, "a.wav");
        write_test_wav(&music, "b.wav");
        Indexer::new().index_all_sync(&server.db).unwrap();
        let tracks = server.db.get_tracks(None).unwrap();
        assert_eq!(tracks.len(), 2);

        server.player.play_queue(tracks.clone(), 0).unwrap();
        assert_eq!(server.player.snapshot().track_id, Some(tracks[0].id));

        let api = server.api.as_ref().unwrap();
        let host = format!("127.0.0.1:{}", api.port());
        let resp = raw_request(
            api.port(),
            &post_req("/v1/playback/next", &host, Some(api.token()), "{}"),
        )
        .await;
        assert!(resp.starts_with("HTTP/1.1 200"), "{resp}");
        let parsed = body_json(&resp);
        assert_eq!(parsed["trackId"], tracks[1].id);
        assert_eq!(parsed["queueIndex"], 1);
        assert_eq!(server.player.snapshot().track_id, Some(tracks[1].id));
    }

    #[tokio::test]
    async fn settings_endpoint_omits_sensitive_tokens() {
        let server = spawn_server().await;
        let mut settings = server.settings.get();
        settings.sync_token = "SECRET-SYNC-TOKEN-DO-NOT-LEAK".to_string();
        settings.ambient_volume = 0.22;
        settings.reduced_motion = true;
        server.settings.replace(settings).unwrap();

        let api = server.api.as_ref().unwrap();
        let host = format!("127.0.0.1:{}", api.port());
        let resp = raw_request(
            api.port(),
            &get_req("/v1/settings", &host, Some(api.token())),
        )
        .await;
        assert!(resp.starts_with("HTTP/1.1 200"), "{resp}");
        assert!(!resp.contains("SECRET-SYNC-TOKEN-DO-NOT-LEAK"));
        assert!(!resp.contains(api.token()));
        let parsed = body_json(&resp);
        assert!(parsed.get("syncToken").is_none());
        assert!(parsed.get("token").is_none());
        assert_eq!(parsed["reducedMotion"], true);
    }

    #[test]
    fn desktop_bind_failure_never_masks_unknown_ownership() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("ciacco-bind-{}-{nanos}", std::process::id()));
        let paths = AppPaths::from_root(&root, root.join("Playlists"));
        std::fs::create_dir_all(&root).unwrap();
        let unavailable = || std::io::Error::from(std::io::ErrorKind::AddrNotAvailable);
        assert!(desktop_bind_failure(&paths, unavailable())
            .unwrap()
            .is_none());
        std::fs::write(paths.agent_info_path(), "{").unwrap();
        assert!(matches!(
            desktop_bind_failure(&paths, unavailable()),
            Err(CoreError::Conflict(_))
        ));
        assert_eq!(
            std::fs::read_to_string(paths.agent_info_path()).unwrap(),
            "{"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn agent_json_guard_enforces_single_owner_and_cleans_up_on_drop() {
        let mut server = spawn_server().await;
        let info_path = server.paths.agent_info_path();
        assert!(info_path.is_file());

        // Live process already owns agent.json -> second acquire must conflict.
        let conflict = AgentJsonGuard::acquire(info_path.clone(), 50_001, "other-token");
        assert!(matches!(conflict, Err(CoreError::Conflict(_))));

        // Stopping server drops AgentJsonGuard and removes agent.json.
        let api = server.api.take().unwrap();
        api.stop().await;
        assert!(!info_path.exists());

        // Stale dead PID file may be overwritten cleanly, and drop cleans up only when PID matches.
        fs::write(
            &info_path,
            json!({ "port": 59_999, "token": "stale", "pid": 999_999_999u32 }).to_string(),
        )
        .unwrap();
        let guard = AgentJsonGuard::acquire(info_path.clone(), 50_002, "fresh").unwrap();
        assert!(info_path.is_file());

        // Overwrite with another PID -> dropping original guard must NOT delete the newer owner's file.
        fs::write(
            &info_path,
            json!({ "port": 50_003, "token": "newer", "pid": 999_999_998u32 }).to_string(),
        )
        .unwrap();
        drop(guard);
        assert!(info_path.exists());
    }

    fn seed_tracks(server: &TestServer, count: usize) -> Vec<Track> {
        let music = server.root.join("music");
        fs::create_dir_all(&music).unwrap();
        server.db.add_folder(&music.to_string_lossy()).unwrap();
        for index in 0..count {
            write_test_wav(&music, &format!("track{index}.wav"));
        }
        Indexer::new().index_all_sync(&server.db).unwrap();
        let mut tracks = server.db.get_tracks(None).unwrap();
        tracks.sort_by_key(|track| track.id);
        tracks
    }

    async fn request_json(
        api: &RunningAgentApi,
        expected_status: &str,
        route: &str,
        body: Option<Value>,
    ) -> (u16, Value) {
        let host = format!("127.0.0.1:{}", api.port());
        let raw = match body {
            Some(body) => {
                raw_request(
                    api.port(),
                    &post_req(route, &host, Some(api.token()), &body.to_string()),
                )
                .await
            }
            None => raw_request(api.port(), &get_req(route, &host, Some(api.token()))).await,
        };
        assert!(
            raw.starts_with(&format!("HTTP/1.1 {expected_status}")),
            "{raw}"
        );
        let status = raw
            .split_whitespace()
            .nth(1)
            .and_then(|value| value.parse::<u16>().ok())
            .unwrap_or(0);
        (status, body_json(&raw))
    }

    #[tokio::test]
    async fn index_cancel_acknowledges_only_before_commit_and_success_updates_library() {
        let server = spawn_server().await;
        let api = server.api.as_ref().unwrap();
        let cancel_route = |id: &str| format!("/v1/jobs/{id}/cancel");
        let music = server.root.join("music");
        fs::create_dir_all(&music).unwrap();
        server.db.add_folder(music.to_str().unwrap()).unwrap();
        write_test_wav(&music, "Reference.wav");

        // Hold the test connection on a blocking thread so that the real scan
        // has announced progress but cannot finish before the cancellation.
        let db = Arc::clone(&server.db);
        let (locked_tx, locked_rx) = tokio::sync::oneshot::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        let blocker = tokio::task::spawn_blocking(move || {
            let _conn = db.lock_conn().unwrap();
            locked_tx.send(()).unwrap();
            release_rx.recv_timeout(Duration::from_secs(15)).unwrap();
        });
        locked_rx.await.unwrap();
        let (_, scan) = request_json(api, "200", "/v1/library/index", Some(json!({}))).await;
        let id = scan["jobId"].as_str().unwrap();
        tokio::time::timeout(Duration::from_secs(5), async {
            while server.jobs.get(id).unwrap().progress == 0.0 {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("scan should have started");
        request_json(api, "409", "/v1/library/index", Some(json!({}))).await;
        let (_, reply) = request_json(api, "200", &cancel_route(id), Some(json!({}))).await;
        assert_eq!(reply, json!({ "cancelled": true, "jobId": id }));
        assert!(server.jobs.is_cancelled(id));
        let (_, finished) = request_json(api, "409", &cancel_route(id), Some(json!({}))).await;
        assert_eq!(
            finished,
            json!({ "error": "Index jobs cannot be cancelled once started" })
        );
        let (_, missing) =
            request_json(api, "409", &cancel_route("unknown"), Some(json!({}))).await;
        assert_eq!(
            missing,
            json!({ "error": "Job not found or already finished" })
        );
        release_tx.send(()).unwrap();
        blocker.await.unwrap();

        let (id, token) = server.jobs.create("index", None, None);
        assert!(server.jobs.start(&id));
        assert!(token.begin_commit());
        let (_, committing) = request_json(api, "409", &cancel_route(&id), Some(json!({}))).await;
        assert_eq!(committing, finished);
        assert!(!token.is_cancelled());
        assert!(server.jobs.complete(&id));
        assert_eq!(server.sink.library_updates.load(Ordering::Relaxed), 0);

        // The second scan waits behind the cancelled worker and must still
        // discover the new track. A false acknowledgement would return zero.
        let (_, scan) = request_json(api, "200", "/v1/library/index", Some(json!({}))).await;
        let id = scan["jobId"].as_str().unwrap();
        tokio::time::timeout(Duration::from_secs(10), async {
            while !server.jobs.get(id).unwrap().state.is_terminal() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("index should finish");
        let done = server.jobs.get(id).unwrap();
        assert_eq!(done.state, crate::jobs::JobState::Done);
        assert!(done.message.starts_with("1 "), "{done:?}");
        assert_eq!(server.db.get_tracks(None).unwrap().len(), 1);
        assert_eq!(server.sink.library_updates.load(Ordering::Relaxed), 1);
        let (_, already_done) = request_json(api, "409", &cancel_route(id), Some(json!({}))).await;
        assert_eq!(already_done, finished);
    }

    #[tokio::test]
    async fn playlist_tracks_can_be_added_removed_and_deleted() {
        let server = spawn_server().await;
        let tracks = seed_tracks(&server, 2);
        let api = server.api.as_ref().unwrap();

        let (status, created) = request_json(
            api,
            "200",
            "/v1/library/playlists",
            Some(json!({ "name": "Noche", "trackIds": [tracks[0].id] })),
        )
        .await;
        assert_eq!(status, 200, "{created}");
        assert_eq!(created["name"], "Noche");
        assert_eq!(created["trackPaths"].as_array().map(Vec::len), Some(1));
        let updates = || server.sink.library_updates.load(Ordering::Relaxed);
        assert_eq!(updates(), 1, "create must emit LibraryUpdated");

        let (status, edited) = request_json(
            api,
            "200",
            "/v1/library/playlists/tracks",
            Some(json!({
                "name": "Noche",
                "op": "add",
                "trackIds": [tracks[1].id, tracks[1].id],
            })),
        )
        .await;
        assert_eq!(status, 200, "{edited}");
        assert_eq!(edited["trackPaths"].as_array().map(Vec::len), Some(2));
        assert_eq!(updates(), 2, "add must emit LibraryUpdated");

        let (status, removed) = request_json(
            api,
            "200",
            "/v1/library/playlists/tracks",
            Some(json!({
                "id": created["id"],
                "op": "remove",
                "trackIds": [tracks[0].id],
            })),
        )
        .await;
        assert_eq!(status, 200, "{removed}");
        assert_eq!(removed["trackPaths"].as_array().map(Vec::len), Some(1));
        assert_eq!(
            removed["trackPaths"][0].as_str(),
            Some(tracks[1].path.as_str())
        );
        assert_eq!(updates(), 3, "remove must emit LibraryUpdated");

        let (status, bad_op) = request_json(
            api,
            "400",
            "/v1/library/playlists/tracks",
            Some(json!({
                "name": "Noche",
                "op": "shuffle",
                "trackIds": [tracks[1].id],
            })),
        )
        .await;
        assert_eq!(status, 400, "{bad_op}");
        assert_eq!(updates(), 3, "failed writes must not emit");

        // Scanned user playlists are not editable through the API.
        fs::write(
            server.paths.playlists.join("Usuario.m3u8"),
            tracks[0].path.as_bytes(),
        )
        .unwrap();
        let (status, refused) = request_json(
            api,
            "404",
            "/v1/library/playlists/delete",
            Some(json!({ "name": "Usuario" })),
        )
        .await;
        assert_eq!(status, 404, "{refused}");
        assert!(server.paths.playlists.join("Usuario.m3u8").is_file());
        assert_eq!(updates(), 3, "refused deletes must not emit");

        let (status, _) = request_json(
            api,
            "404",
            "/v1/library/playlists/delete",
            Some(json!({ "name": "Noche", "id": "different" })),
        )
        .await;
        assert_eq!(status, 404);
        let (status, deleted) = request_json(
            api,
            "200",
            "/v1/library/playlists/delete",
            Some(json!({ "name": "Noche" })),
        )
        .await;
        assert_eq!(status, 200, "{deleted}");
        assert_eq!(deleted["deleted"], true);
        assert_eq!(updates(), 4, "delete must emit LibraryUpdated");
        let (_, listed) = request_json(api, "200", "/v1/library/playlists", None).await;
        assert!(listed["custom"]
            .as_array()
            .is_some_and(|playlists| playlists.is_empty()));
    }

    #[tokio::test]
    async fn concurrent_playlist_edits_keep_every_track() {
        let server = spawn_server().await;
        let tracks = seed_tracks(&server, 8);
        let api = server.api.as_ref().unwrap();
        let (status, created) = request_json(
            api,
            "200",
            "/v1/library/playlists",
            Some(json!({ "name": "Concurrente", "trackIds": [] })),
        )
        .await;
        assert_eq!(status, 200, "{created}");

        let port = api.port();
        let token = api.token().to_string();
        let host = format!("127.0.0.1:{port}");
        let mut handles = Vec::new();
        for track in &tracks {
            let host = host.clone();
            let token = token.clone();
            let body = json!({
                "name": "Concurrente",
                "op": "add",
                "trackIds": [track.id],
            })
            .to_string();
            handles.push(tokio::spawn(async move {
                raw_request(
                    port,
                    &post_req("/v1/library/playlists/tracks", &host, Some(&token), &body),
                )
                .await
            }));
        }
        for handle in handles {
            let response = handle.await.unwrap();
            assert!(response.starts_with("HTTP/1.1 200"), "{response}");
        }

        let (_, listed) = request_json(api, "200", "/v1/library/playlists", None).await;
        let playlist = listed["custom"]
            .as_array()
            .unwrap()
            .iter()
            .find(|playlist| playlist["name"] == "Concurrente")
            .unwrap();
        assert_eq!(
            playlist["trackPaths"].as_array().map(Vec::len),
            Some(tracks.len())
        );
    }
}
