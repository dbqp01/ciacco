//! Thin client for the app's loopback agent API.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::Value;

#[derive(Debug)]
pub enum CliError {
    Usage(String),
    AppUnavailable(String),
    Api { status: u16, message: String },
    JobFailed(String),
    Other(String),
}

impl CliError {
    pub fn exit_code(&self) -> i32 {
        match self {
            CliError::Usage(_) => 2,
            CliError::AppUnavailable(_) => 3,
            CliError::JobFailed(_) => 4,
            _ => 1,
        }
    }
}

impl std::fmt::Display for CliError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CliError::Usage(message)
            | CliError::AppUnavailable(message)
            | CliError::JobFailed(message)
            | CliError::Other(message) => write!(f, "{message}"),
            CliError::Api { status, message } => write!(f, "{message} (HTTP {status})"),
        }
    }
}

pub const APP_NOT_RUNNING: &str =
    "Ciacco no está corriendo. Abrí la app o dejá que la CLI la lance con --tray.";

/// Percent-encodes a query value (RFC 3986 unreserved characters stay as-is).
pub fn encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(*byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

pub fn agent_info_path(explicit: Option<&Path>, app_data: Option<&Path>) -> PathBuf {
    if let Some(path) = explicit {
        return path.to_path_buf();
    }
    if let Ok(path) = std::env::var("CIACCO_AGENT_JSON") {
        if !path.trim().is_empty() {
            return PathBuf::from(path);
        }
    }
    app_data
        .map(Path::to_path_buf)
        .unwrap_or_else(ciacco_core::db::default_app_data_dir)
        .join("agent.json")
}

struct AgentInfo {
    port: u16,
    token: String,
}

fn read_info(path: &Path) -> Result<AgentInfo, CliError> {
    let bytes =
        std::fs::read(path).map_err(|_| CliError::AppUnavailable(APP_NOT_RUNNING.into()))?;
    let value: Value = serde_json::from_slice(&bytes)
        .map_err(|err| CliError::Other(format!("agent.json inválido: {err}")))?;
    let port = value["port"]
        .as_u64()
        .ok_or_else(|| CliError::Other("agent.json sin puerto".into()))? as u16;
    let token = value["token"]
        .as_str()
        .ok_or_else(|| CliError::Other("agent.json sin token".into()))?
        .to_string();
    Ok(AgentInfo { port, token })
}

pub struct Agent {
    base: String,
    token: String,
    client: reqwest::blocking::Client,
    info_path: PathBuf,
    allow_launch: bool,
}

impl Agent {
    pub fn connect(
        explicit_agent_json: Option<&Path>,
        allow_launch: bool,
    ) -> Result<Self, CliError> {
        let info_path = agent_info_path(explicit_agent_json, None);
        if let Ok(agent) = Self::from_path(&info_path, allow_launch) {
            if agent.reachable() {
                return Ok(agent);
            }
        }
        if !allow_launch {
            return Err(CliError::AppUnavailable(APP_NOT_RUNNING.into()));
        }
        launch_app()?;
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            if let Ok(agent) = Self::from_path(&info_path, allow_launch) {
                if agent.reachable() {
                    return Ok(agent);
                }
            }
            if Instant::now() >= deadline {
                return Err(CliError::AppUnavailable(
                    "Ciacco no respondió después de lanzarlo; revisá que la app abra bien".into(),
                ));
            }
            std::thread::sleep(Duration::from_millis(400));
        }
    }

    /// Re-reads agent.json after an app restart (new port, new token).
    pub fn reconnect(&mut self) -> Result<(), CliError> {
        let info_path = self.info_path.clone();
        let allow_launch = self.allow_launch;
        *self = Self::connect(Some(&info_path), allow_launch)?;
        Ok(())
    }

    fn from_path(info_path: &Path, allow_launch: bool) -> Result<Self, CliError> {
        let info = read_info(info_path)?;
        let client = reqwest::blocking::Client::builder()
            .connect_timeout(Duration::from_secs(3))
            .build()
            .map_err(|err| CliError::Other(err.to_string()))?;
        Ok(Self {
            base: format!("http://127.0.0.1:{}", info.port),
            token: info.token,
            client,
            info_path: info_path.to_path_buf(),
            allow_launch,
        })
    }

    fn reachable(&self) -> bool {
        self.get_with_timeout("/v1/status", Duration::from_secs(2))
            .is_ok()
    }

    pub fn get(&self, path: &str) -> Result<Value, CliError> {
        self.get_with_timeout(path, Duration::from_secs(30))
    }

    fn get_with_timeout(&self, path: &str, timeout: Duration) -> Result<Value, CliError> {
        self.send(reqwest::Method::GET, path, None, timeout)
    }

    pub fn post(&self, path: &str, body: Value) -> Result<Value, CliError> {
        self.send(
            reqwest::Method::POST,
            path,
            Some(body),
            Duration::from_secs(30),
        )
    }

    pub fn post_empty(&self, path: &str) -> Result<Value, CliError> {
        self.send(reqwest::Method::POST, path, None, Duration::from_secs(30))
    }

    fn send(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<Value>,
        timeout: Duration,
    ) -> Result<Value, CliError> {
        let mut request = self
            .client
            .request(method, format!("{}{}", self.base, path))
            .bearer_auth(&self.token)
            .timeout(timeout);
        if let Some(body) = body {
            let payload =
                serde_json::to_vec(&body).map_err(|err| CliError::Other(err.to_string()))?;
            request = request
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .body(payload);
        }
        let response = request
            .send()
            .map_err(|err| CliError::AppUnavailable(format!("No pude hablar con Ciacco: {err}")))?;
        let status = response.status().as_u16();
        let text = response.text().unwrap_or_default();
        let value: Value = if text.trim().is_empty() {
            Value::Null
        } else {
            serde_json::from_str(&text).unwrap_or(Value::String(text))
        };
        if status >= 400 {
            let message = value
                .get("error")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| format!("HTTP {status}"));
            return Err(CliError::Api { status, message });
        }
        Ok(value)
    }

    /// Polls a job until it reaches a terminal state. `on_update` sees every
    /// snapshot so callers can print progress.
    pub fn wait_job(
        &self,
        job_id: &str,
        mut on_update: impl FnMut(&Value),
    ) -> Result<Value, CliError> {
        let deadline = Instant::now() + Duration::from_secs(6 * 60 * 60);
        let mut last_message;
        loop {
            let job = self.get(&format!("/v1/jobs/{job_id}"))?;
            on_update(&job);
            last_message = job["message"].as_str().unwrap_or("").to_string();
            match job["state"].as_str().unwrap_or("") {
                "done" => return Ok(job),
                "failed" => {
                    let error = job["error"]
                        .as_str()
                        .filter(|value| !value.trim().is_empty())
                        .unwrap_or("el trabajo falló");
                    return Err(CliError::JobFailed(error.to_string()));
                }
                "cancelled" => return Err(CliError::JobFailed("trabajo cancelado".into())),
                _ => {}
            }
            if Instant::now() >= deadline {
                return Err(CliError::JobFailed(format!(
                    "el trabajo {job_id} sigue corriendo ({last_message}); consultalo con `ciacco jobs get {job_id}`"
                )));
            }
            std::thread::sleep(Duration::from_millis(300));
        }
    }
}

fn app_candidates(exe_dir: Option<&Path>) -> Vec<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    // Installed v5 desktop app (Windows: %LOCALAPPDATA%\Programs\Ciacco-v5).
    // Kept first so v5 wins over legacy builds/installs when both exist.
    if let Some(local) = dirs::data_local_dir() {
        candidates.push(
            local
                .join("Programs")
                .join("Ciacco-v5")
                .join("ciacco_desktop.exe"),
        );
    }
    if let Some(dir) = exe_dir {
        candidates.push(dir.join("Ciacco.exe"));
        candidates.push(dir.join("dafhi.exe"));
    }
    // Dev checkout: the CLI lives in cli/, the app binary in src-tauri/target.
    if let Some(manifest) = option_env!("CARGO_MANIFEST_DIR") {
        let root = Path::new(manifest).parent().unwrap_or(Path::new("."));
        candidates.push(root.join("src-tauri/target/debug/dafhi.exe"));
        candidates.push(root.join("src-tauri/target/release/dafhi.exe"));
    }
    // Legacy Tauri install (Windows: %LOCALAPPDATA%\Ciacco\dafhi.exe).
    if let Some(local) = dirs::data_local_dir() {
        candidates.push(local.join("Ciacco").join("dafhi.exe"));
    }
    candidates
}

fn launch_app() -> Result<(), CliError> {
    if let Ok(path) = std::env::var("CIACCO_APP_EXE") {
        if !path.trim().is_empty() {
            return spawn_app(Path::new(path.trim()));
        }
    }
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf));
    let current = std::env::current_exe()
        .ok()
        .and_then(|exe| std::fs::canonicalize(exe).ok());
    for candidate in app_candidates(exe_dir.as_deref()) {
        if !candidate.is_file() {
            continue;
        }
        // Windows paths are case-insensitive: `Ciacco.exe` next to `ciacco.exe`
        // resolves to the CLI itself and would relaunch it.
        let resolved = std::fs::canonicalize(&candidate).ok();
        if resolved.is_some() && resolved == current {
            continue;
        }
        return spawn_app(&candidate);
    }
    Err(CliError::AppUnavailable(
        "No encontré el ejecutable de Ciacco; abrí la app y volvé a intentar (o definí CIACCO_APP_EXE)"
            .into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn candidates_prefer_the_v5_desktop_over_the_legacy_app() {
        let candidates = app_candidates(None);
        let local = dirs::data_local_dir().expect("local app data dir");
        let v5 = local
            .join("Programs")
            .join("Ciacco-v5")
            .join("ciacco_desktop.exe");
        let legacy = local.join("Ciacco").join("dafhi.exe");
        let v5_index = candidates.iter().position(|path| *path == v5);
        let legacy_index = candidates.iter().position(|path| *path == legacy);
        assert!(v5_index.is_some_and(|index| Some(index) < legacy_index));
    }

    #[test]
    fn agent_info_path_prefers_explicit_then_app_data() {
        let explicit = Path::new("/tmp/explicit.json");
        assert_eq!(
            agent_info_path(Some(explicit), Some(Path::new("/tmp/app"))),
            explicit
        );
        if std::env::var_os("CIACCO_AGENT_JSON").is_none() {
            assert_eq!(
                agent_info_path(None, Some(Path::new("/tmp/app"))),
                PathBuf::from("/tmp/app").join("agent.json")
            );
        }
    }

    #[test]
    fn agent_client_talks_to_booted_core_loopback() {
        use std::sync::Arc;
        use std::time::{SystemTime, UNIX_EPOCH};

        struct TempDir(PathBuf);
        impl Drop for TempDir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = TempDir(std::env::temp_dir().join(format!(
            "ciacco-cli-loopback-{}-{nanos}",
            std::process::id()
        )));
        let paths =
            ciacco_core::AppPaths::from_root(root.0.join("app_data"), root.0.join("playlists"));
        let agent_path = paths.agent_info_path();

        let core = ciacco_core::CiaccoCore::boot(
            paths,
            ciacco_core::CoreBootConfig {
                enable_audio: false,
                enable_agent_api: true,
                enable_sync: false,
            },
            Arc::new(ciacco_core::NullEventSink),
        )
        .expect("boot ciacco-core");
        assert!(agent_path.is_file());

        let agent = Agent::connect(Some(&agent_path), false).expect("connect loopback agent");
        let status = agent.get("/v1/status").expect("GET /v1/status");
        assert_eq!(status["apiVersion"], 1);
        assert_eq!(status["library"]["tracks"], 0);

        let tracks = agent
            .get("/v1/library/tracks")
            .expect("GET /v1/library/tracks");
        assert_eq!(tracks["total"], 0);
        assert_eq!(tracks["tracks"].as_array().map(Vec::len), Some(0));

        drop(agent);
        core.shutdown();
        assert!(!agent_path.exists());
    }
}

#[cfg(target_os = "windows")]
mod stdio_inheritance {
    use std::ffi::c_void;

    const HANDLE_FLAG_INHERIT: u32 = 1;
    const STD_INPUT_HANDLE: u32 = -10i32 as u32;
    const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
    const STD_ERROR_HANDLE: u32 = -12i32 as u32;
    const INVALID_HANDLE_VALUE: *mut c_void = -1isize as *mut c_void;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetStdHandle(std_handle: u32) -> *mut c_void;
        fn SetHandleInformation(handle: *mut c_void, mask: u32, flags: u32) -> i32;
    }

    /// Clears the inherit flag on the CLI's std handles; returns which changed.
    pub fn disable() -> [bool; 3] {
        [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE].map(|std| {
            let handle = unsafe { GetStdHandle(std) };
            if handle.is_null() || handle == INVALID_HANDLE_VALUE {
                return false;
            }
            unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) != 0 }
        })
    }

    pub fn restore(disabled: [bool; 3]) {
        let handles = [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE];
        for (std, disabled) in handles.into_iter().zip(disabled) {
            if !disabled {
                continue;
            }
            let handle = unsafe { GetStdHandle(std) };
            if !handle.is_null() && handle != INVALID_HANDLE_VALUE {
                unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) };
            }
        }
    }

    #[cfg(test)]
    fn inheritable(std: u32) -> Option<bool> {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetHandleInformation(handle: *mut c_void, flags: *mut u32) -> i32;
        }
        let handle = unsafe { GetStdHandle(std) };
        if handle.is_null() || handle == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut flags = 0u32;
        (unsafe { GetHandleInformation(handle, &mut flags) } != 0)
            .then_some(flags & HANDLE_FLAG_INHERIT != 0)
    }

    #[test]
    fn clears_and_restores_the_inherit_flag() {
        // No console (or an already detached stdout): nothing to check.
        if inheritable(STD_OUTPUT_HANDLE) != Some(true) {
            return;
        }
        let disabled = disable();
        assert!(disabled[1]);
        assert_eq!(inheritable(STD_OUTPUT_HANDLE), Some(false));
        restore(disabled);
        assert_eq!(inheritable(STD_OUTPUT_HANDLE), Some(true));
    }
}

fn spawn_app(exe: &Path) -> Result<(), CliError> {
    let mut command = std::process::Command::new(exe);
    command
        .arg("--tray")
        // Detach stdio: a console-subsystem debug build would otherwise keep the
        // caller's pipes open and hide the CLI output behind app logs.
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    // Windows inherits every inheritable handle, so the null stdio above is not
    // enough: the app would keep the caller's pipes (e.g. `ciacco status | jq`)
    // open until it exits.
    #[cfg(target_os = "windows")]
    let disabled = stdio_inheritance::disable();
    let spawned = command.spawn();
    #[cfg(target_os = "windows")]
    stdio_inheritance::restore(disabled);
    spawned.map_err(|err| {
        CliError::AppUnavailable(format!("No pude lanzar {}: {err}", exe.display()))
    })?;
    Ok(())
}
