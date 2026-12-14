//! Sandboxed JS (`boa_engine`) and external HTTP (`HttpPluginAdapter`) plugin host.

pub mod bundled;
pub mod downloader;
pub mod importer;
pub mod manifest;
pub mod registry;
pub mod runtime_http;
pub mod runtime_js;

use std::collections::{HashMap, HashSet};
use std::fs;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::contracts::{CoreError, CoreResult};
use crate::db::{Database, PluginStateRow};
use crate::settings::SettingsStore;

pub use manifest::{
    is_url_allowed, redact_config, validate_plugin_id, PluginCapability, PluginConfigField,
    PluginManifest, PluginRuntimeKind,
};
pub use registry::RegistryEntry;

static PLUGIN_RUNTIME: OnceLock<Result<tokio::runtime::Runtime, String>> = OnceLock::new();
static PLUGIN_HTTP_CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();
static COPY_STAGING_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginTrack {
    pub remote_id: String,
    pub title: String,
    #[serde(default)]
    pub artists: Vec<String>,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub artwork_url: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginAlbum {
    pub remote_id: String,
    pub title: String,
    #[serde(default)]
    pub artists: Vec<String>,
    #[serde(default)]
    pub year: Option<u32>,
    #[serde(default)]
    pub artwork_url: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginPlaylist {
    pub remote_id: String,
    pub title: String,
    #[serde(default)]
    pub track_count: Option<u32>,
    #[serde(default)]
    pub artwork_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PluginSearchItem {
    Track(PluginTrack),
    Album(PluginAlbum),
    Playlist(PluginPlaylist),
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginSearchResult {
    #[serde(default)]
    pub items: Vec<PluginSearchItem>,
    #[serde(default)]
    pub next_page: Option<u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginAlbumDetail {
    pub album: PluginAlbum,
    #[serde(default)]
    pub tracks: Vec<PluginTrack>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginPlaylistDetail {
    pub playlist: PluginPlaylist,
    #[serde(default)]
    pub tracks: Vec<PluginTrack>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginPlaylistsPage {
    #[serde(default)]
    pub playlists: Vec<PluginPlaylist>,
    #[serde(default)]
    pub next_page: Option<u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginTracksPage {
    #[serde(default)]
    pub tracks: Vec<PluginTrack>,
    #[serde(default)]
    pub next_page: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedStream {
    pub url: String,
    #[serde(default)]
    pub headers: HashMap<String, String>,
    #[serde(default)]
    pub mime: Option<String>,
    #[serde(default)]
    pub bitrate: Option<u32>,
    #[serde(default)]
    pub expires_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginInfo {
    pub manifest: PluginManifest,
    /// Whether both the manifest and the runnable source match this build.
    #[serde(default)]
    pub matches_bundled: bool,
    pub enabled: bool,
    pub config: Map<String, Value>,
    pub installed_at: i64,
}

pub fn format_plugin_uri(plugin_id: &str, remote_id: &str) -> String {
    format!("plugin://{plugin_id}/{remote_id}")
}

pub fn parse_plugin_uri(uri: &str) -> Option<(&str, &str)> {
    let rest = uri.strip_prefix("plugin://")?;
    let (plugin_id, remote_id) = rest.split_once('/')?;
    if plugin_id.is_empty() || remote_id.is_empty() {
        return None;
    }
    Some((plugin_id, remote_id))
}

pub fn is_session_only_uri(path: &str, sources: &HashSet<String>) -> bool {
    parse_plugin_uri(path).is_some_and(|(provider, _)| sources.contains(provider))
}

pub trait PluginProvider: Send + Sync {
    fn manifest(&self) -> &PluginManifest;
    fn search(&self, query: &str, kind: &str, page: u32) -> CoreResult<PluginSearchResult>;
    fn resolve_stream(&self, remote_id: &str, quality: Option<&str>) -> CoreResult<ResolvedStream>;
    fn get_album(&self, remote_id: &str) -> CoreResult<PluginAlbumDetail>;
    fn get_playlist(&self, remote_id: &str) -> CoreResult<PluginPlaylistDetail>;
    fn list_user_playlists(&self, page: u32) -> CoreResult<PluginPlaylistsPage>;
    fn get_likes(&self, page: u32) -> CoreResult<PluginTracksPage>;
}

pub struct PluginManager {
    plugins_dir: PathBuf,
    registry_cache_dir: PathBuf,
    db: Arc<Database>,
    settings: Arc<SettingsStore>,
    // Sticky for this process. Uninstalling or replacing a provider does not
    // turn already loaded session-only rows into persistable content.
    session_only: Mutex<HashSet<String>>,
    // Serialize publication and preference changes, never downloads or provider calls.
    publication: Mutex<()>,
}

impl PluginManager {
    pub fn new(
        plugins_dir: PathBuf,
        registry_cache_dir: PathBuf,
        db: Arc<Database>,
        settings: Arc<SettingsStore>,
    ) -> Self {
        let manager = Self {
            plugins_dir,
            registry_cache_dir,
            db,
            settings,
            session_only: Mutex::new(HashSet::new()),
            publication: Mutex::new(()),
        };
        manager.remember_installed_session_only();
        manager
    }

    fn remember_installed_session_only(&self) {
        let Ok(entries) = fs::read_dir(&self.plugins_dir) else {
            return;
        };
        for entry in entries.flatten() {
            let Some(id) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if validate_plugin_id(&id).is_ok() {
                if let Ok(manifest) = load_manifest(&entry.path()) {
                    if manifest.id == id {
                        self.remember_session_only(&manifest);
                    }
                }
            }
        }
    }

    fn remember_session_only(&self, manifest: &PluginManifest) {
        if manifest.session_only {
            self.session_only
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .insert(manifest.id.clone());
        }
    }

    pub fn session_only_sources(&self) -> HashSet<String> {
        self.session_only
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    fn effective_session_only(&self, manifest: &PluginManifest) -> bool {
        self.remember_session_only(manifest);
        manifest.session_only
            || self
                .session_only
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .contains(&manifest.id)
    }

    pub fn plugins_dir(&self) -> &Path {
        &self.plugins_dir
    }

    pub fn list_plugins(&self) -> CoreResult<Vec<PluginInfo>> {
        if !self.plugins_dir.is_dir() {
            return Ok(Vec::new());
        }
        let mut states = HashMap::new();
        for row in self.db.list_plugin_states().map_err(CoreError::from)? {
            states.insert(row.plugin_id.clone(), row);
        }

        let mut out = Vec::new();
        for entry in fs::read_dir(&self.plugins_dir)? {
            let entry = entry?;
            let path = entry.path();
            // Install staging/backup dirs contain a full manifest; skipping dot
            // entries keeps them (and crash leftovers) out of the plugin list.
            if !path.is_dir() || entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let manifest_path = path.join("manifest.json");
            if !manifest_path.is_file() {
                continue;
            }
            let Ok(mut manifest) = load_manifest(&path) else {
                continue;
            };
            if path.file_name() != Some(std::ffi::OsStr::new(&manifest.id)) {
                continue;
            }
            let matches_bundled = bundled::matches_install(&path, &manifest);
            manifest.session_only = self.effective_session_only(&manifest);
            let state = states.get(&manifest.id);
            let enabled = state.map(|s| s.enabled).unwrap_or(!manifest.session_only);
            let config_raw = state.map(|s| s.config_json.as_str()).unwrap_or("{}");
            let installed_at = state.as_ref().map(|s| s.installed_at).unwrap_or(0);
            out.push(PluginInfo {
                matches_bundled,
                config: redact_config(&manifest, config_raw),
                manifest,
                enabled,
                installed_at,
            });
        }
        out.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
        Ok(out)
    }

    pub fn get_plugin(&self, plugin_id: &str) -> CoreResult<PluginInfo> {
        validate_plugin_id(plugin_id)?;
        let dir = self.plugins_dir.join(plugin_id);
        if !dir.join("manifest.json").is_file() {
            return Err(CoreError::NotFound(format!(
                "Plugin '{plugin_id}' is not installed"
            )));
        }
        let mut manifest = load_manifest(&dir)?;
        if manifest.id != plugin_id {
            return Err(CoreError::Conflict("Installed plugin ID mismatch".into()));
        }
        let matches_bundled = bundled::matches_install(&dir, &manifest);
        manifest.session_only = self.effective_session_only(&manifest);
        let state = self
            .db
            .get_plugin_state(&manifest.id)
            .map_err(CoreError::from)?;
        let enabled = state
            .as_ref()
            .map(|s| s.enabled)
            .unwrap_or(!manifest.session_only);
        let config_raw = state
            .as_ref()
            .map(|s| s.config_json.as_str())
            .unwrap_or("{}");
        let installed_at = state.as_ref().map(|s| s.installed_at).unwrap_or(0);
        Ok(PluginInfo {
            matches_bundled,
            config: redact_config(&manifest, config_raw),
            manifest,
            enabled,
            installed_at,
        })
    }

    pub fn install_from_dir(&self, source_dir: &Path) -> CoreResult<PluginInfo> {
        fs::create_dir_all(&self.plugins_dir)?;
        load_manifest(source_dir)?;
        let seq = COPY_STAGING_COUNTER.fetch_add(1, Ordering::Relaxed);
        let staging = self
            .plugins_dir
            .join(format!(".staging-{}-{seq}", std::process::id()));
        fs::create_dir(&staging)?;
        let result = copy_dir_recursive(source_dir, &staging).and_then(|_| self.publish(&staging));
        let _ = fs::remove_dir_all(staging);
        result
    }

    pub fn install_from_url(
        &self,
        url: &str,
        expected_sha256: Option<&str>,
    ) -> CoreResult<PluginInfo> {
        let bytes = registry::download_package(url, expected_sha256)?;
        self.install_zip(&bytes)
    }

    fn install_zip(&self, bytes: &[u8]) -> CoreResult<PluginInfo> {
        registry::with_zip_root(bytes, &self.plugins_dir, |root| self.publish(root))
    }

    /// A new session source must be reviewed after installation, irrespective
    /// of channel. Only an unchanged reinstall inherits an earlier opt-in.
    fn publish(&self, staging: &Path) -> CoreResult<PluginInfo> {
        let manifest = &load_manifest(staging)?;
        let _guard = self.publication.lock().unwrap_or_else(|p| p.into_inner());
        let id = &manifest.id;
        let dest = self.plugins_dir.join(id);
        let existing = self.db.get_plugin_state(id).map_err(CoreError::from)?;
        // Do not taint a working provider if publishing the new package fails.
        let session_only = manifest.session_only
            || self
                .session_only
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .contains(id);
        let reviewed = !session_only
            || (existing.as_ref().is_some_and(|row| row.enabled)
                && load_manifest(&dest).is_ok_and(|previous| previous == *manifest)
                && (manifest.runtime != PluginRuntimeKind::Js
                    || same_entry(&dest.join(&manifest.entry), &staging.join(&manifest.entry))));
        let enabled = reviewed && existing.as_ref().is_none_or(|row| row.enabled);
        let config = existing
            .as_ref()
            .map_or("{}", |row| row.config_json.as_str());

        // Record an inactive replacement before publication, not afterwards.
        // A failed swap restores the old preference and keeps the old package.
        self.db
            .upsert_plugin_state(id, enabled, config)
            .map_err(CoreError::from)?;
        if let Err(err) = publish_dir(staging, &dest, &self.plugins_dir, id) {
            if let Some(previous) = existing {
                self.db
                    .upsert_plugin_state(id, previous.enabled, &previous.config_json)
                    .map_err(CoreError::from)?;
            } else {
                self.db.delete_plugin_state(id).map_err(CoreError::from)?;
            }
            return Err(err);
        }
        self.get_plugin(id)
    }

    pub fn bundled_catalog(&self) -> CoreResult<Vec<PluginManifest>> {
        bundled::catalog()
    }

    pub fn install_bundled(&self, plugin_id: &str) -> CoreResult<PluginInfo> {
        validate_plugin_id(plugin_id)?;
        let plugin = bundled::find(plugin_id)?;
        fs::create_dir_all(&self.plugins_dir)?;
        let seq = COPY_STAGING_COUNTER.fetch_add(1, Ordering::Relaxed);
        let staging = self
            .plugins_dir
            .join(format!(".bundled-staging-{}-{seq}", std::process::id()));
        if staging.exists() {
            let _ = fs::remove_dir_all(&staging);
        }
        let result = (|| -> CoreResult<()> {
            fs::create_dir_all(&staging)?;
            fs::write(staging.join("manifest.json"), plugin.manifest_json)?;
            for file in plugin.files {
                let target = staging.join(file.path);
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::write(target, file.contents)?;
            }
            Ok(())
        })()
        .and_then(|_| self.publish(&staging));
        let _ = fs::remove_dir_all(&staging);
        result
    }

    pub fn install_from_path(&self, path: &Path) -> CoreResult<PluginInfo> {
        if path.is_dir() {
            return self.install_from_dir(path);
        }
        if !path.is_file() {
            return Err(CoreError::NotFound(
                "No se encontró el plugin en esa ruta".into(),
            ));
        }
        const MAX_LOCAL_PACKAGE_BYTES: u64 = 20 * 1024 * 1024;
        if fs::metadata(path)?.len() > MAX_LOCAL_PACKAGE_BYTES {
            return Err(CoreError::InvalidArgument(
                "El paquete del plugin supera el límite de 20 MiB".into(),
            ));
        }
        let bytes = fs::read(path)?;
        self.install_zip(&bytes)
    }

    pub fn uninstall(&self, plugin_id: &str) -> CoreResult<()> {
        let _guard = self.publication.lock().unwrap_or_else(|p| p.into_inner());
        validate_plugin_id(plugin_id)?;
        let dir = self.plugins_dir.join(plugin_id);
        if dir.exists() {
            fs::remove_dir_all(&dir)?;
        }
        self.db
            .delete_plugin_state(plugin_id)
            .map_err(CoreError::from)?;
        Ok(())
    }

    pub fn set_enabled(&self, plugin_id: &str, enabled: bool) -> CoreResult<PluginInfo> {
        let _guard = self.publication.lock().unwrap_or_else(|p| p.into_inner());
        let info = self.get_plugin(plugin_id)?;
        let existing = self
            .db
            .get_plugin_state(&info.manifest.id)
            .map_err(CoreError::from)?;
        let config_json = existing
            .as_ref()
            .map(|s| s.config_json.as_str())
            .unwrap_or("{}");
        self.db
            .upsert_plugin_state(&info.manifest.id, enabled, config_json)
            .map_err(CoreError::from)?;
        self.get_plugin(plugin_id)
    }

    pub fn set_config(
        &self,
        plugin_id: &str,
        config: Value,
        enabled: Option<bool>,
    ) -> CoreResult<PluginInfo> {
        let _guard = self.publication.lock().unwrap_or_else(|p| p.into_inner());
        if !config.is_object() {
            return Err(CoreError::InvalidArgument(
                "Plugin config must be a JSON object".into(),
            ));
        }
        let info = self.get_plugin(plugin_id)?;
        let existing = self
            .db
            .get_plugin_state(&info.manifest.id)
            .map_err(CoreError::from)?;
        let next_enabled = enabled.unwrap_or(info.enabled);
        let mut merged: Map<String, Value> = existing
            .as_ref()
            .and_then(|s| serde_json::from_str(&s.config_json).ok())
            .unwrap_or_default();
        if let Value::Object(patch) = config {
            for (k, v) in patch {
                if v.is_null() {
                    merged.remove(&k);
                } else {
                    merged.insert(k, v);
                }
            }
        }
        let serialized = serde_json::to_string(&Value::Object(merged))
            .map_err(|err| CoreError::Internal(err.to_string()))?;
        self.db
            .upsert_plugin_state(&info.manifest.id, next_enabled, &serialized)
            .map_err(CoreError::from)?;
        self.get_plugin(plugin_id)
    }

    pub fn fetch_marketplace(&self) -> CoreResult<Vec<RegistryEntry>> {
        let urls = self.settings.get().plugin_registries;
        registry::fetch_registries(&urls, &self.registry_cache_dir)
    }

    pub fn search(
        &self,
        plugin_id: &str,
        query: &str,
        kind: &str,
        page: u32,
    ) -> CoreResult<PluginSearchResult> {
        self.prepare_operation(plugin_id, PluginCapability::Search)?
            .into_provider()?
            .search(query, kind, page)
    }

    pub fn resolve_stream(
        &self,
        plugin_id: &str,
        remote_id: &str,
        quality: Option<&str>,
    ) -> CoreResult<ResolvedStream> {
        self.prepare_operation(plugin_id, PluginCapability::Stream)?
            .into_provider()?
            .resolve_stream(remote_id, quality)
    }

    pub fn resolve_uri(
        &self,
        plugin_uri: &str,
        quality: Option<&str>,
    ) -> CoreResult<ResolvedStream> {
        let (plugin_id, remote_id) = parse_plugin_uri(plugin_uri).ok_or_else(|| {
            CoreError::InvalidArgument(format!("Invalid plugin URI '{plugin_uri}'"))
        })?;
        self.resolve_stream(plugin_id, remote_id, quality)
    }

    /// Early rejection for callers scheduling asynchronous requests. The
    /// operation itself checks again before constructing a provider.
    pub fn check_capability(
        &self,
        plugin_id: &str,
        capability: PluginCapability,
    ) -> CoreResult<()> {
        self.prepare_operation(plugin_id, capability).map(|_| ())
    }

    fn prepare_operation(
        &self,
        plugin_id: &str,
        capability: PluginCapability,
    ) -> CoreResult<AuthorizedPlugin> {
        validate_plugin_id(plugin_id)?;
        let dir = self.plugins_dir.join(plugin_id);
        let mut manifest = load_manifest(&dir)?;
        if manifest.id != plugin_id {
            return Err(CoreError::Conflict(format!(
                "Plugin '{plugin_id}' does not match its installed manifest"
            )));
        }
        manifest.session_only = self.effective_session_only(&manifest);
        if manifest.session_only
            && matches!(
                capability,
                PluginCapability::Download
                    | PluginCapability::ImportPlaylists
                    | PluginCapability::ImportLikes
            )
        {
            return Err(CoreError::Conflict(
                "Esta fuente solo funciona durante la sesión: no permite descargar ni importar."
                    .into(),
            ));
        }
        let state = self
            .db
            .get_plugin_state(plugin_id)
            .map_err(CoreError::from)?;
        if !state
            .as_ref()
            .map_or(!manifest.session_only, |row| row.enabled)
        {
            return Err(CoreError::Conflict(format!(
                "Plugin '{plugin_id}' is disabled"
            )));
        }
        if !manifest.capabilities.contains(&capability) {
            return Err(CoreError::Conflict(format!(
                "Plugin '{plugin_id}' must declare '{}' in manifest.json capabilities",
                capability.as_str()
            )));
        }
        Ok(AuthorizedPlugin {
            dir,
            manifest,
            state,
        })
    }
}

/// The manifest and state inspected for this one operation. No runtime or
/// network request exists until the caller explicitly consumes this snapshot.
struct AuthorizedPlugin {
    dir: PathBuf,
    manifest: PluginManifest,
    state: Option<PluginStateRow>,
}

impl AuthorizedPlugin {
    fn into_provider(self) -> CoreResult<Box<dyn PluginProvider>> {
        let Self {
            dir,
            manifest,
            state,
        } = self;
        let config: HashMap<String, Value> = state
            .as_ref()
            .and_then(|s| serde_json::from_str(&s.config_json).ok())
            .unwrap_or_default();
        let provider: Box<dyn PluginProvider> = match manifest.runtime {
            PluginRuntimeKind::Js => {
                Box::new(runtime_js::JsPluginProvider::new(dir, manifest, config)?)
            }
            PluginRuntimeKind::Http => {
                Box::new(runtime_http::HttpPluginAdapter::new(manifest, config)?)
            }
        };
        Ok(provider)
    }
}

pub(crate) fn load_manifest(dir: &Path) -> CoreResult<PluginManifest> {
    let manifest_path = dir.join("manifest.json");
    let raw = fs::read_to_string(&manifest_path).map_err(|err| {
        CoreError::NotFound(format!(
            "Failed reading plugin manifest '{}': {err}",
            manifest_path.display()
        ))
    })?;
    let manifest: PluginManifest = serde_json::from_str(&raw).map_err(|err| {
        CoreError::InvalidArgument(format!(
            "Invalid plugin manifest '{}': {err}",
            manifest_path.display()
        ))
    })?;
    manifest.validate()?;
    if manifest.runtime == PluginRuntimeKind::Js && !dir.join(&manifest.entry).is_file() {
        return Err(CoreError::InvalidArgument(format!(
            "JS plugin entry '{}' missing in '{}'",
            manifest.entry,
            dir.display()
        )));
    }
    Ok(manifest)
}

fn same_entry(old: &Path, new: &Path) -> bool {
    use std::io::Read;
    let (Ok(mut a), Ok(mut b)) = (fs::File::open(old), fs::File::open(new)) else {
        return false;
    };
    let (mut left, mut right) = ([0; 8192], [0; 8192]);
    loop {
        let Ok(n) = a.read(&mut left) else {
            return false;
        };
        if n == 0 {
            return matches!(b.read(&mut right), Ok(0));
        }
        if b.read_exact(&mut right[..n]).is_err() || left[..n] != right[..n] {
            return false;
        }
    }
}

fn publish_dir(staging: &Path, dest: &Path, plugins_dir: &Path, id: &str) -> CoreResult<()> {
    let seq = COPY_STAGING_COUNTER.fetch_add(1, Ordering::Relaxed);
    let backup = plugins_dir.join(format!(".backup-{id}-{}-{seq}", std::process::id()));
    if backup.exists() {
        let _ = fs::remove_dir_all(&backup);
    }
    let had_dest = dest.exists();
    if had_dest {
        fs::rename(dest, &backup)?;
    }
    if let Err(err) = fs::rename(staging, dest) {
        if had_dest && backup.exists() {
            let _ = fs::rename(&backup, dest);
        }
        return Err(err.into());
    }
    if backup.exists() {
        let _ = fs::remove_dir_all(&backup);
    }
    Ok(())
}

fn copy_dir_recursive(src: &Path, dest: &Path) -> CoreResult<()> {
    fs::create_dir_all(dest)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        if file_type.is_symlink() {
            return Err(CoreError::InvalidArgument(
                "Plugin directory cannot contain symlinks".into(),
            ));
        }
        let target = dest.join(entry.file_name());
        if file_type.is_dir() {
            copy_dir_recursive(&entry.path(), &target)?;
        } else if file_type.is_file() {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

pub(crate) fn plugin_runtime() -> CoreResult<&'static tokio::runtime::Runtime> {
    let res = PLUGIN_RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("ciacco-plugins")
            .enable_all()
            .build()
            .map_err(|err| format!("Failed starting plugin runtime: {err}"))
    });
    res.as_ref().map_err(|msg| CoreError::Internal(msg.clone()))
}

pub(crate) fn plugin_http_client() -> CoreResult<&'static reqwest::Client> {
    let res = PLUGIN_HTTP_CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(15))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|err| format!("Failed creating plugin HTTP client: {err}"))
    });
    res.as_ref().map_err(|msg| CoreError::Internal(msg.clone()))
}

pub(crate) fn run_plugin_async<F, T>(fut: F) -> CoreResult<T>
where
    F: Future<Output = CoreResult<T>> + Send + 'static,
    T: Send + 'static,
{
    let rt = plugin_runtime()?;
    let (tx, rx) = mpsc::sync_channel(1);
    rt.handle().spawn(async move {
        let _ = tx.send(fut.await);
    });
    rx.recv()
        .map_err(|_| CoreError::Internal("Plugin worker cancelled unexpectedly".into()))?
}

#[cfg(test)]
mod tests;
