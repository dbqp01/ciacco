//! Managed external sidecars declared by an HTTP plugin manifest.
//!
//! The descriptor package stays tiny and MIT-safe: it only declares artifacts,
//! hashes, the executable and startup arguments. Installation, process lifetime,
//! health checks and cleanup live here in the host, outside provider code.

use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use reqwest::redirect::Policy;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::contracts::{CoreError, CoreResult};
use crate::network::InternetLease;

use super::manifest::{PluginManifest, PluginServiceSpec};
use super::registry::sha256_hex;
use super::runtime_http::HttpPluginAdapter;
use super::{run_plugin_async, PluginHealth, PluginHealthStatus, PluginProvider};

const MAX_ARTIFACT_BYTES: u64 = 128 * 1024 * 1024;
const MAX_TOTAL_ARTIFACT_BYTES: u64 = 256 * 1024 * 1024;
const RECEIPT_FILE: &str = ".ciacco-installed.json";
const MAX_RECEIPT_BYTES: u64 = 64 * 1024;
const HEALTH_POLL_INTERVAL: Duration = Duration::from_millis(150);

static SERVICE_STAGING_SEQ: AtomicU64 = AtomicU64::new(0);
static SERVICE_HTTP_CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();
static SERVICE_LOOPBACK_CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();

// Android only executes native sidecars packaged and supervised by the app.
// Registry-managed desktop descriptors may still be visible on Android, but
// must never download or execute their artifacts from app-writable storage.
fn check_managed_service_platform(android: bool) -> CoreResult<()> {
    if android {
        return Err(CoreError::Conflict(
            "Los servicios externos descargables no están disponibles en Android; usa la fuente local incluida en la aplicación.".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn downloaded_managed_services_are_rejected_on_android_only() {
    assert!(matches!(
        check_managed_service_platform(true),
        Err(CoreError::Conflict(_))
    ));
    assert!(check_managed_service_platform(false).is_ok());
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PluginServiceState {
    NotInstalled,
    Stopped,
    Starting,
    Running,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginServiceStatus {
    pub installed: bool,
    pub version: Option<String>,
    pub state: PluginServiceState,
    pub running: bool,
    pub health: Option<String>,
    pub error: Option<String>,
    pub executable: String,
    pub artifact_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ServiceReceipt {
    version: String,
    executable: String,
    artifacts: HashMap<String, String>,
}

struct RunningService {
    child: Child,
    #[cfg(target_os = "windows")]
    job: Option<usize>,
    health: Option<String>,
    terminated: bool,
    startup_id: u64,
}

impl RunningService {
    fn terminate(&mut self) {
        if self.terminated {
            return;
        }
        self.terminated = true;
        #[cfg(target_os = "windows")]
        if let Some(job) = self.job.take() {
            unsafe {
                let handle = windows::Win32::Foundation::HANDLE(job as *mut std::ffi::c_void);
                let _ = windows::Win32::System::JobObjects::TerminateJobObject(handle, 1);
                let _ = windows::Win32::Foundation::CloseHandle(handle);
            }
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for RunningService {
    fn drop(&mut self) {
        self.terminate();
    }
}

#[derive(Default)]
struct ServiceStore {
    processes: HashMap<String, RunningService>,
    errors: HashMap<String, String>,
    starting: HashMap<String, u64>,
    next_start: u64,
}

struct StartupGuard<'a> {
    services: &'a ManagedServices,
    plugin_id: &'a str,
    startup_id: u64,
    message: Option<String>,
    armed: bool,
}

impl<'a> StartupGuard<'a> {
    fn new(services: &'a ManagedServices, plugin_id: &'a str, startup_id: u64) -> Self {
        Self {
            services,
            plugin_id,
            startup_id,
            message: None,
            armed: true,
        }
    }

    fn fail(&mut self, message: impl Into<String>) -> CoreError {
        let message = message.into();
        self.message = Some(message.clone());
        CoreError::Internal(message)
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for StartupGuard<'_> {
    fn drop(&mut self) {
        if self.armed {
            let message = self.message.take().unwrap_or_default();
            self.services
                .finish_start_failure(self.plugin_id, self.startup_id, &message);
        }
    }
}

pub(super) struct ManagedServices {
    root: PathBuf,
    plugins_dir: PathBuf,
    store: Mutex<ServiceStore>,
}

impl ManagedServices {
    pub(super) fn new(services_root: PathBuf, plugins_dir: PathBuf) -> Self {
        Self {
            root: services_root,
            plugins_dir,
            store: Mutex::new(ServiceStore::default()),
        }
    }

    pub(super) fn status(&self, manifest: &PluginManifest) -> Option<PluginServiceStatus> {
        let spec = manifest.service.as_ref()?;
        if let Err(err) = check_managed_service_platform(cfg!(target_os = "android")) {
            return Some(PluginServiceStatus {
                installed: false,
                version: None,
                state: PluginServiceState::Failed,
                running: false,
                health: None,
                error: Some(err.to_string()),
                executable: spec.executable.clone(),
                artifact_count: spec.artifacts.len(),
            });
        }
        let installed = self.installed_dir(manifest).ok().flatten().is_some();
        let installed_version = installed.then(|| manifest.version.clone());
        let mut store = self.store.lock().unwrap_or_else(|p| p.into_inner());
        let starting = store.starting.contains_key(&manifest.id);

        let mut exited = None;
        if let Some(process) = store.processes.get_mut(&manifest.id) {
            let startup_id = process.startup_id;
            match process.child.try_wait() {
                Ok(None) => {
                    return Some(PluginServiceStatus {
                        installed,
                        version: installed_version,
                        state: if starting {
                            PluginServiceState::Starting
                        } else {
                            PluginServiceState::Running
                        },
                        running: true,
                        health: process.health.clone(),
                        error: None,
                        executable: spec.executable.clone(),
                        artifact_count: spec.artifacts.len(),
                    });
                }
                Ok(Some(status)) => {
                    let code = status
                        .code()
                        .map(|code| code.to_string())
                        .unwrap_or_else(|| "desconocido".to_string());
                    exited = Some((
                        format!("El servicio externo se detuvo inesperadamente (código {code})."),
                        startup_id,
                    ));
                }
                Err(err) => {
                    exited = Some((
                        format!("No se pudo consultar el servicio externo: {err}"),
                        startup_id,
                    ));
                }
            }
        }
        if let Some((error, startup_id)) = exited {
            store.processes.remove(&manifest.id);
            store.errors.insert(manifest.id.clone(), error);
            if store.starting.get(&manifest.id) == Some(&startup_id) {
                store.starting.remove(&manifest.id);
            }
        }

        let starting = store.starting.contains_key(&manifest.id);

        let error = store.errors.get(&manifest.id).cloned();
        let state = if starting {
            PluginServiceState::Starting
        } else if error.is_some() {
            PluginServiceState::Failed
        } else if installed {
            PluginServiceState::Stopped
        } else {
            PluginServiceState::NotInstalled
        };
        Some(PluginServiceStatus {
            installed,
            version: installed_version,
            state,
            running: false,
            health: None,
            error,
            executable: spec.executable.clone(),
            artifact_count: spec.artifacts.len(),
        })
    }

    pub(super) fn ensure_installed(
        &self,
        manifest: &PluginManifest,
        internet: Option<InternetLease>,
    ) -> CoreResult<PathBuf> {
        check_managed_service_platform(cfg!(target_os = "android"))?;
        let spec = manifest.service.as_ref().ok_or_else(|| {
            CoreError::InvalidArgument(format!(
                "Plugin '{}' does not declare a managed service",
                manifest.id
            ))
        })?;
        if let Some(dir) = self.installed_dir(manifest)? {
            if spec.artifacts.iter().all(|artifact| {
                managed_file(&dir, &artifact.file)
                    .and_then(|path| check_artifact_hash(&path, &artifact.sha256))
                    .is_ok()
            }) {
                return Ok(dir);
            }
            // Explicit connect repairs an incomplete or changed installation.
            // Keep the prior installation until a new staging tree is verified.
        }

        let base = self.root.join(&manifest.id);
        let versions = base.join("versions");
        fs::create_dir_all(&versions)?;
        let seq = SERVICE_STAGING_SEQ.fetch_add(1, Ordering::Relaxed);
        let staging = base.join(format!(".staging-{}-{seq}", std::process::id()));
        if staging.exists() {
            let _ = fs::remove_dir_all(&staging);
        }
        fs::create_dir_all(&staging)?;

        let result = (|| -> CoreResult<PathBuf> {
            let mut total: u64 = 0;
            let mut hashes = HashMap::new();
            for artifact in &spec.artifacts {
                let bytes = download_artifact(&artifact.url, internet.clone(), MAX_ARTIFACT_BYTES)?;
                total = total.saturating_add(bytes.len() as u64);
                if total > MAX_TOTAL_ARTIFACT_BYTES {
                    return Err(CoreError::InvalidArgument(
                        "El servicio externo supera el límite total de 256 MiB".into(),
                    ));
                }
                let actual = sha256_hex(&bytes);
                if !actual.eq_ignore_ascii_case(&artifact.sha256) {
                    return Err(CoreError::InvalidArgument(format!(
                        "El SHA-256 de '{}' no coincide con el manifiesto",
                        artifact.file
                    )));
                }
                let relative = safe_relative_path(&normalized_path(&artifact.file))?;
                let destination = staging.join(&relative);
                if let Some(parent) = destination.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::write(&destination, &bytes)?;
                #[cfg(unix)]
                if normalized_path(&artifact.file) == normalized_path(&spec.executable) {
                    use std::os::unix::fs::PermissionsExt;
                    fs::set_permissions(&destination, fs::Permissions::from_mode(0o755))?;
                }
                hashes.insert(normalized_path(&artifact.file), actual);
            }

            let _ = managed_executable(&staging, spec)?;

            let receipt = ServiceReceipt {
                version: manifest.version.clone(),
                executable: spec.executable.clone(),
                artifacts: hashes,
            };
            fs::write(
                staging.join(RECEIPT_FILE),
                serde_json::to_vec(&receipt).map_err(|err| CoreError::Internal(err.to_string()))?,
            )?;

            let target = versions.join(version_key(&manifest.version));
            if target.exists() {
                fs::remove_dir_all(&target)?;
            }
            fs::rename(&staging, &target)?;
            if let Ok(entries) = fs::read_dir(&versions) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path != target
                        && path.is_dir()
                        && !entry.file_name().to_string_lossy().starts_with('.')
                    {
                        let _ = fs::remove_dir_all(path);
                    }
                }
            }
            Ok(target)
        })();

        if staging.exists() {
            let _ = fs::remove_dir_all(&staging);
        }
        result
    }

    pub(super) fn start(
        &self,
        manifest: &PluginManifest,
        config: &HashMap<String, Value>,
        internet: &InternetLease,
    ) -> CoreResult<PluginServiceStatus> {
        check_managed_service_platform(cfg!(target_os = "android"))?;
        internet.check()?;
        let spec = manifest.service.as_ref().ok_or_else(|| {
            CoreError::InvalidArgument(format!(
                "Plugin '{}' does not declare a managed service",
                manifest.id
            ))
        })?;
        let install_dir = self.installed_dir(manifest)?.ok_or_else(|| {
            CoreError::Conflict(format!(
                "El servicio externo de '{}' todavía no está instalado. Pulsa Conectar.",
                manifest.id
            ))
        })?;

        let program = managed_executable(&install_dir, spec).inspect_err(|err| {
            self.record_error(&manifest.id, err.to_string());
        })?;

        let startup_id = {
            let mut store = self.store.lock().unwrap_or_else(|p| p.into_inner());
            if store.starting.contains_key(&manifest.id) {
                return Err(CoreError::Conflict(
                    "El servicio externo ya se está iniciando".into(),
                ));
            }
            if let Some(process) = store.processes.get_mut(&manifest.id) {
                if process.child.try_wait()?.is_none() {
                    return Ok(PluginServiceStatus {
                        installed: true,
                        version: Some(manifest.version.clone()),
                        state: PluginServiceState::Running,
                        running: true,
                        health: process.health.clone(),
                        error: None,
                        executable: spec.executable.clone(),
                        artifact_count: spec.artifacts.len(),
                    });
                }
                store.processes.remove(&manifest.id);
            }
            let startup_id = store.next_start.wrapping_add(1);
            store.next_start = startup_id;
            store.starting.insert(manifest.id.clone(), startup_id);
            store.errors.remove(&manifest.id);
            startup_id
        };
        let mut startup = StartupGuard::new(self, &manifest.id, startup_id);

        let base = self.root.join(&manifest.id);
        let data_dir = base.join("data");
        let log_dir = base.join("logs");
        let log_path = log_dir.join("service.log");
        let prepared = (|| -> std::io::Result<(fs::File, fs::File)> {
            fs::create_dir_all(&data_dir)?;
            fs::create_dir_all(&log_dir)?;
            let log = OpenOptions::new()
                .create(true)
                .truncate(true)
                .write(true)
                .open(&log_path)?;
            let stdout_log = log.try_clone()?;
            Ok((log, stdout_log))
        })();
        let (log, stdout_log) = match prepared {
            Ok(logs) => logs,
            Err(err) => {
                return Err(startup.fail(format!("No se pudo preparar el servicio externo: {err}")));
            }
        };

        if let Err(err) = internet.check() {
            drop(self.cancel_start(&manifest.id, startup_id));
            startup.disarm();
            return Err(err);
        }

        let mut command = Command::new(&program);
        command
            .args(&spec.args)
            .current_dir(&install_dir)
            .env("CIACCO_PLUGIN_TOKEN_DIR", &self.plugins_dir)
            .env("CIACCO_PLUGIN_DATA_DIR", &data_dir)
            .env("CIACCO_PLUGIN_DIR", &install_dir)
            .env("CIACCO_PLUGIN_ID", &manifest.id)
            .env("CIACCO_PLUGIN_VERSION", &manifest.version)
            .stdin(Stdio::null())
            .stdout(Stdio::from(stdout_log))
            .stderr(Stdio::from(log));
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }

        let child = match command.spawn() {
            Ok(child) => child,
            Err(err) => {
                return Err(
                    startup.fail(format!("No se pudo iniciar '{}': {err}", program.display()))
                );
            }
        };

        #[cfg(target_os = "windows")]
        let job = match attach_job_object(&child) {
            Ok(job) => job,
            Err(err) => {
                let mut child = child;
                let _ = child.kill();
                let _ = child.wait();
                return Err(
                    startup.fail(format!("No se pudo aislar el proceso del servicio: {err}"))
                );
            }
        };

        let rejected_child;
        #[cfg(target_os = "windows")]
        let rejected_job;
        {
            let mut store = self.store.lock().unwrap_or_else(|p| p.into_inner());
            if store.starting.get(&manifest.id) == Some(&startup_id) {
                store.processes.insert(
                    manifest.id.clone(),
                    RunningService {
                        child,
                        #[cfg(target_os = "windows")]
                        job: Some(job),
                        health: None,
                        terminated: false,
                        startup_id,
                    },
                );
                rejected_child = None;
                #[cfg(target_os = "windows")]
                {
                    rejected_job = None;
                }
            } else {
                rejected_child = Some(child);
                #[cfg(target_os = "windows")]
                {
                    rejected_job = Some(job);
                }
            }
        }
        if let Some(mut child) = rejected_child {
            let _ = child.kill();
            let _ = child.wait();
            #[cfg(target_os = "windows")]
            if let Some(job) = rejected_job {
                unsafe {
                    let handle = windows::Win32::Foundation::HANDLE(job as *mut std::ffi::c_void);
                    let _ = windows::Win32::Foundation::CloseHandle(handle);
                }
            }
            startup.disarm();
            return Err(CoreError::Conflict("Inicio del servicio cancelado".into()));
        }

        enum StartupPoll {
            Running,
            Exited(String),
            Cancelled,
        }
        let deadline = Instant::now() + Duration::from_millis(spec.startup_timeout_ms);
        loop {
            if let Err(err) = internet.check() {
                drop(self.cancel_start(&manifest.id, startup_id));
                startup.disarm();
                return Err(err);
            }

            let poll = {
                let mut store = self.store.lock().unwrap_or_else(|p| p.into_inner());
                if store.starting.get(&manifest.id) != Some(&startup_id)
                    || store
                        .processes
                        .get(&manifest.id)
                        .is_none_or(|process| process.startup_id != startup_id)
                {
                    StartupPoll::Cancelled
                } else {
                    let outcome = {
                        let process = store
                            .processes
                            .get_mut(&manifest.id)
                            .expect("checked managed process");
                        match process.child.try_wait() {
                            Ok(None) => None,
                            Ok(Some(status)) => Some(format!(
                                "El servicio externo se cerró durante el inicio (código {}).",
                                status
                                    .code()
                                    .map(|code| code.to_string())
                                    .unwrap_or_else(|| "desconocido".to_string())
                            )),
                            Err(err) => Some(format!(
                                "No se pudo supervisar el servicio externo durante el inicio: {err}"
                            )),
                        }
                    };
                    match outcome {
                        None => StartupPoll::Running,
                        Some(message) => {
                            store.processes.remove(&manifest.id);
                            StartupPoll::Exited(message)
                        }
                    }
                }
            };
            match poll {
                StartupPoll::Running => {}
                StartupPoll::Exited(message) => {
                    let message = with_log_tail(message, &log_path);
                    return Err(startup.fail(message));
                }
                StartupPoll::Cancelled => {
                    drop(self.cancel_start(&manifest.id, startup_id));
                    startup.disarm();
                    return Err(CoreError::Conflict("Inicio del servicio cancelado".into()));
                }
            }

            if let Ok(health) = probe_health(manifest, config, &self.plugins_dir, internet) {
                let label = match health.status {
                    PluginHealthStatus::Ok => "ok",
                    PluginHealthStatus::Degraded => "degraded",
                };
                if let Err(err) = internet.check() {
                    drop(self.cancel_start(&manifest.id, startup_id));
                    startup.disarm();
                    return Err(err);
                }
                let published = {
                    let mut store = self.store.lock().unwrap_or_else(|p| p.into_inner());
                    if store.starting.get(&manifest.id) == Some(&startup_id)
                        && store
                            .processes
                            .get(&manifest.id)
                            .is_some_and(|process| process.startup_id == startup_id)
                    {
                        store.starting.remove(&manifest.id);
                        store.errors.remove(&manifest.id);
                        if let Some(process) = store.processes.get_mut(&manifest.id) {
                            process.health = Some(label.to_string());
                        }
                        true
                    } else {
                        false
                    }
                };
                if !published {
                    drop(self.cancel_start(&manifest.id, startup_id));
                    startup.disarm();
                    return Err(CoreError::Conflict("Inicio del servicio cancelado".into()));
                }
                startup.disarm();
                return Ok(PluginServiceStatus {
                    installed: true,
                    version: Some(manifest.version.clone()),
                    state: PluginServiceState::Running,
                    running: true,
                    health: Some(label.to_string()),
                    error: None,
                    executable: spec.executable.clone(),
                    artifact_count: spec.artifacts.len(),
                });
            }
            if let Err(err) = internet.check() {
                drop(self.cancel_start(&manifest.id, startup_id));
                startup.disarm();
                return Err(err);
            }
            if Instant::now() >= deadline {
                let message = with_log_tail(
                    format!(
                        "El servicio externo no respondió a tiempo ({} s).",
                        spec.startup_timeout_ms / 1000
                    ),
                    &log_path,
                );
                let removed = {
                    let mut store = self.store.lock().unwrap_or_else(|p| p.into_inner());
                    if store
                        .processes
                        .get(&manifest.id)
                        .is_some_and(|process| process.startup_id == startup_id)
                    {
                        store.processes.remove(&manifest.id)
                    } else {
                        None
                    }
                };
                drop(removed);
                return Err(startup.fail(message));
            }
            std::thread::sleep(HEALTH_POLL_INTERVAL);
        }
    }

    pub(super) fn stop(&self, plugin_id: &str) {
        let removed = {
            let mut store = self.store.lock().unwrap_or_else(|p| p.into_inner());
            store.starting.remove(plugin_id);
            store.errors.remove(plugin_id);
            store.processes.remove(plugin_id)
        };
        if let Some(mut process) = removed {
            process.terminate();
        }
    }

    pub(super) fn record_error(&self, plugin_id: &str, message: impl Into<String>) {
        self.finish_failure(plugin_id, &message.into());
    }

    pub(super) fn remove(&self, plugin_id: &str) {
        self.stop(plugin_id);
        let dir = self.root.join(plugin_id);
        if dir.exists() {
            let _ = fs::remove_dir_all(dir);
        }
    }

    pub(super) fn stop_all(&self) {
        let processes = {
            let mut store = self.store.lock().unwrap_or_else(|p| p.into_inner());
            store.starting.clear();
            store
                .processes
                .drain()
                .map(|(_, process)| process)
                .collect::<Vec<_>>()
        };
        for mut process in processes {
            process.terminate();
        }
    }

    fn finish_start_failure(&self, plugin_id: &str, startup_id: u64, message: &str) {
        let mut store = self.store.lock().unwrap_or_else(|p| p.into_inner());
        if store.starting.get(plugin_id) != Some(&startup_id) {
            return;
        }
        store.starting.remove(plugin_id);
        if !message.trim().is_empty() {
            store
                .errors
                .insert(plugin_id.to_string(), message.to_string());
        }
    }

    fn cancel_start(&self, plugin_id: &str, startup_id: u64) -> Option<RunningService> {
        let mut store = self.store.lock().unwrap_or_else(|p| p.into_inner());
        let removed = if store
            .processes
            .get(plugin_id)
            .is_some_and(|process| process.startup_id == startup_id)
        {
            store.processes.remove(plugin_id)
        } else {
            None
        };
        if store.starting.get(plugin_id) == Some(&startup_id) {
            store.starting.remove(plugin_id);
        }
        removed
    }

    fn finish_failure(&self, plugin_id: &str, message: &str) {
        let mut store = self.store.lock().unwrap_or_else(|p| p.into_inner());
        store.starting.remove(plugin_id);
        if !message.trim().is_empty() {
            store
                .errors
                .insert(plugin_id.to_string(), message.to_string());
        }
    }

    fn installed_dir(&self, manifest: &PluginManifest) -> CoreResult<Option<PathBuf>> {
        let Some(spec) = manifest.service.as_ref() else {
            return Ok(None);
        };
        let dir = self
            .root
            .join(&manifest.id)
            .join("versions")
            .join(version_key(&manifest.version));
        Ok(receipt_matches(&dir, manifest, spec).then_some(dir))
    }
}

impl Drop for ManagedServices {
    fn drop(&mut self) {
        self.stop_all();
    }
}

fn probe_health(
    manifest: &PluginManifest,
    config: &HashMap<String, Value>,
    token_root: &Path,
    internet: &InternetLease,
) -> CoreResult<PluginHealth> {
    HttpPluginAdapter::new(manifest.clone(), config.clone())?
        .with_token_root(token_root.to_path_buf())
        .with_internet(internet.clone())
        .get_health()
}

fn receipt_matches(dir: &Path, manifest: &PluginManifest, spec: &PluginServiceSpec) -> bool {
    let receipt_path = dir.join(RECEIPT_FILE);
    let Ok(meta) = fs::symlink_metadata(&receipt_path) else {
        return false;
    };
    if !meta.is_file() || meta.len() > MAX_RECEIPT_BYTES {
        return false;
    }
    let Ok(raw) = fs::read(&receipt_path) else {
        return false;
    };
    let Ok(receipt) = serde_json::from_slice::<ServiceReceipt>(&raw) else {
        return false;
    };
    if receipt.version != manifest.version
        || receipt.executable != spec.executable
        || receipt.artifacts.len() != spec.artifacts.len()
    {
        return false;
    }
    for artifact in &spec.artifacts {
        let key = normalized_path(&artifact.file);
        if receipt
            .artifacts
            .get(&key)
            .is_none_or(|hash| !hash.eq_ignore_ascii_case(&artifact.sha256))
        {
            return false;
        }
        let Ok(meta) = fs::symlink_metadata(dir.join(normalized_path(&artifact.file))) else {
            return false;
        };
        if !meta.is_file() {
            return false;
        }
    }
    let entry = normalized_path(&spec.executable);
    spec.artifacts
        .iter()
        .any(|artifact| normalized_path(&artifact.file) == entry)
        && managed_file(dir, &spec.executable).is_ok()
}

fn managed_file(dir: &Path, file: &str) -> CoreResult<PathBuf> {
    let relative = safe_relative_path(&normalized_path(file))?;
    let missing = || {
        CoreError::Conflict(format!(
            "Falta o no se puede leer el archivo gestionado '{file}'. Pulsa Reintentar en Fuentes."
        ))
    };
    let root = fs::canonicalize(dir).map_err(|_| missing())?;
    let candidate = root.join(relative);
    let meta = fs::symlink_metadata(&candidate).map_err(|_| missing())?;
    if !meta.is_file() || meta.len() > MAX_ARTIFACT_BYTES {
        return Err(missing());
    }
    let path = fs::canonicalize(&candidate).map_err(|_| missing())?;
    if !path.starts_with(&root) {
        return Err(CoreError::Conflict(
            "El archivo está fuera de la instalación gestionada".into(),
        ));
    }
    Ok(path)
}

fn check_artifact_hash(path: &Path, expected: &str) -> CoreResult<()> {
    let bad = || {
        CoreError::Conflict(
            "El archivo gestionado no coincide con su SHA-256. Pulsa Reintentar en Fuentes.".into(),
        )
    };
    let mut file = fs::File::open(path)
        .map_err(|_| bad())?
        .take(MAX_ARTIFACT_BYTES + 1);
    let mut sha = Sha256::new();
    let used = std::io::copy(&mut file, &mut sha).map_err(|_| bad())?;
    if used > MAX_ARTIFACT_BYTES || !format!("{:x}", sha.finalize()).eq_ignore_ascii_case(expected)
    {
        return Err(bad());
    }
    Ok(())
}

fn managed_executable(dir: &Path, spec: &PluginServiceSpec) -> CoreResult<PathBuf> {
    let entry = normalized_path(&spec.executable);
    let artifact = spec.artifacts.iter().find(|artifact| normalized_path(&artifact.file) == entry)
        .ok_or_else(|| CoreError::Conflict(
            "El servicio no declara su ejecutable entre los artefactos verificados. Actualiza el descriptor del catálogo.".into()
        ))?;
    let path = managed_file(dir, &artifact.file)?;
    check_artifact_hash(&path, &artifact.sha256)?;
    Ok(path)
}

fn safe_relative_path(raw: &str) -> CoreResult<PathBuf> {
    let path = Path::new(raw);
    if raw.trim().is_empty() || path.is_absolute() {
        return Err(CoreError::InvalidArgument(
            "Ruta de artefacto inválida".into(),
        ));
    }
    let mut out = PathBuf::new();
    for component in path.components() {
        let Component::Normal(part) = component else {
            return Err(CoreError::InvalidArgument(format!(
                "Ruta de artefacto insegura: {raw}"
            )));
        };
        out.push(part);
    }
    if out.as_os_str().is_empty() {
        return Err(CoreError::InvalidArgument("Ruta de artefacto vacía".into()));
    }
    Ok(out)
}

fn normalized_path(raw: &str) -> String {
    raw.replace('\\', "/")
}

fn version_key(version: &str) -> String {
    format!("v-{}", &sha256_hex(version.as_bytes())[..24])
}

fn download_artifact(
    url: &str,
    internet: Option<InternetLease>,
    max_bytes: u64,
) -> CoreResult<Vec<u8>> {
    let parsed = reqwest::Url::parse(url)
        .map_err(|err| CoreError::InvalidArgument(format!("URL de artefacto inválida: {err}")))?;
    let loopback =
        matches!(parsed.host_str(), Some("127.0.0.1" | "[::1]")) && parsed.scheme() == "http";
    let url = url.to_string();
    run_plugin_async(crate::network::run_optional(internet, async move {
        let slot = if loopback {
            &SERVICE_LOOPBACK_CLIENT
        } else {
            &SERVICE_HTTP_CLIENT
        };
        let client = slot
            .get_or_init(|| {
                let redirect = Policy::custom(move |attempt| {
                    if attempt.previous().len() >= 5 {
                        return attempt.error("too many redirects");
                    }
                    if redirect_allowed(attempt.url(), loopback) {
                        attempt.follow()
                    } else {
                        attempt.error("redirect not allowed")
                    }
                });
                let builder = reqwest::Client::builder()
                    .connect_timeout(Duration::from_secs(10))
                    .timeout(Duration::from_secs(120))
                    .redirect(redirect);
                let builder = if loopback {
                    builder.no_proxy()
                } else {
                    builder
                };
                builder.build().map_err(|err| err.to_string())
            })
            .as_ref()
            .map_err(|_| {
                CoreError::Internal("No se pudo iniciar la descarga del servicio".into())
            })?;
        let response = client.get(&url).send().await.map_err(|err| {
            CoreError::Internal(format!("No se pudo descargar el servicio externo: {err}"))
        })?;
        if !response.status().is_success() {
            return Err(CoreError::Internal(format!(
                "El servicio externo no está disponible (HTTP {})",
                response.status().as_u16()
            )));
        }
        crate::http_util::body_limited(response, max_bytes as usize)
            .await
            .ok_or_else(|| {
                CoreError::InvalidArgument("Un artefacto del servicio supera 128 MiB".into())
            })
    }))
}

fn redirect_allowed(url: &reqwest::Url, loopback: bool) -> bool {
    if url.scheme() == "https" {
        return true;
    }
    loopback
        && url.scheme() == "http"
        && matches!(url.host_str(), Some("127.0.0.1" | "[::1]"))
        && url.port().is_some()
}

fn with_log_tail(message: String, log_path: &Path) -> String {
    let Ok(bytes) = fs::read(log_path) else {
        return message;
    };
    let start = bytes.len().saturating_sub(400);
    let tail = String::from_utf8_lossy(&bytes[start..])
        .chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .collect::<String>();
    let tail = tail.trim();
    if tail.is_empty() {
        message
    } else {
        format!("{message} Registro: {tail}")
    }
}

#[cfg(target_os = "windows")]
fn attach_job_object(child: &Child) -> Result<usize, String> {
    use std::os::windows::io::AsRawHandle;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };

    unsafe {
        let job =
            CreateJobObjectW(None, PCWSTR(std::ptr::null())).map_err(|err| err.to_string())?;
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if let Err(err) = SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            &info as *const _ as *const std::ffi::c_void,
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        ) {
            let _ = CloseHandle(job);
            return Err(err.to_string());
        }
        let process = HANDLE(child.as_raw_handle());
        if let Err(err) = AssignProcessToJobObject(job, process) {
            let _ = CloseHandle(job);
            return Err(err.to_string());
        }
        Ok(job.0 as usize)
    }
}
