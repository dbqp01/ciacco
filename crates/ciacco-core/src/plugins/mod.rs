//! Sandboxed JS (`boa_engine`) and external HTTP (`HttpPluginAdapter`) plugin host.

pub mod bundled;
pub mod downloader;
pub mod importer;
pub mod manifest;
pub mod registry;
mod registry_catalog;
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
pub use registry_catalog::{normalize_registry_address, RegistryCatalogue, RegistryRefresh};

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

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginArtist {
    pub remote_id: String,
    pub name: String,
    #[serde(default)]
    pub artwork_url: Option<String>,
    #[serde(default)]
    pub subscriber_count: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PluginSearchItem {
    Track(PluginTrack),
    Album(PluginAlbum),
    Playlist(PluginPlaylist),
    Artist(PluginArtist),
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginHomeShelf {
    #[serde(default)]
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub subtitle: String,
    #[serde(default)]
    pub items: Vec<PluginSearchItem>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginHomeFeed {
    #[serde(default)]
    pub shelves: Vec<PluginHomeShelf>,
}

/// A successful health check confirms only the provider control plane, not that
/// any particular catalogue item has playable media.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PluginHealthStatus {
    Ok,
    Degraded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginHealth {
    pub status: PluginHealthStatus,
}

// QML loads cover URLs separately, without the provider's authenticated client.
// Only publish public allowlisted images or the declared literal loopback origin.
fn catalog_artwork(manifest: &PluginManifest, artwork: &mut Option<String>) {
    let Some(raw) = artwork.as_deref() else {
        return;
    };
    let permitted = reqwest::Url::parse(raw).is_ok_and(|url| {
        if !url.username().is_empty()
            || url.password().is_some()
            || url.fragment().is_some()
            || url.query_pairs().any(|(key, _)| {
                !matches!(
                    key.as_ref(),
                    "w" | "h" | "width" | "height" | "size" | "quality" | "fit" | "format" | "crop"
                )
            })
            || !matches!(url.scheme(), "https" | "http")
        {
            return false;
        }
        is_url_allowed(raw, &manifest.allowed_domains, false)
            || (manifest.allow_localhost
                && matches!(url.host_str(), Some("127.0.0.1" | "[::1]"))
                && manifest
                    .endpoint
                    .as_deref()
                    .and_then(|s| reqwest::Url::parse(s).ok())
                    .is_some_and(|base| base.origin() == url.origin()))
    });
    if !permitted {
        *artwork = None;
    }
}

/// Recheck candidate artwork provided by a presentation client before giving
/// it a media URL. This URL never carries the sidecar's request headers.
pub fn public_catalog_artwork(
    manifest: &PluginManifest,
    mut artwork: Option<String>,
) -> Option<String> {
    catalog_artwork(manifest, &mut artwork);
    artwork
}

fn catalog_item_artwork(manifest: &PluginManifest, item: &mut PluginSearchItem) {
    let artwork = match item {
        PluginSearchItem::Track(t) => &mut t.artwork_url,
        PluginSearchItem::Artist(a) => &mut a.artwork_url,
        PluginSearchItem::Album(a) => &mut a.artwork_url,
        PluginSearchItem::Playlist(p) => &mut p.artwork_url,
    };
    catalog_artwork(manifest, artwork);
}

fn catalog_track_artwork(manifest: &PluginManifest, tracks: &mut [PluginTrack]) {
    for track in tracks {
        catalog_artwork(manifest, &mut track.artwork_url);
    }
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
    /// The provider hit a page budget or a later page failed; `tracks` is a partial list.
    #[serde(default)]
    pub incomplete: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginArtistDetail {
    pub artist: PluginArtist,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub tracks: Vec<PluginTrack>,
    #[serde(default)]
    pub albums: Vec<PluginAlbum>,
    #[serde(default)]
    pub playlists: Vec<PluginPlaylist>,
    #[serde(default)]
    pub similar_artists: Vec<PluginArtist>,
    #[serde(default)]
    pub radio_id: Option<String>,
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

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginRelated {
    #[serde(default)]
    pub tracks: Vec<PluginTrack>,
    #[serde(default)]
    pub other_versions: Vec<PluginTrack>,
    #[serde(default)]
    pub albums: Vec<PluginAlbum>,
    #[serde(default)]
    pub artists: Vec<PluginArtist>,
    #[serde(default)]
    pub playlists: Vec<PluginPlaylist>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginLyrics {
    #[serde(default)]
    pub remote_id: Option<String>,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub lrc: Option<String>,
    #[serde(default)]
    pub footer: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginLyricDocument {
    pub text: String,
    pub footer: String,
    pub lines: Vec<crate::models::LyricsLine>,
    pub is_synced: bool,
    pub has_word_timing: bool,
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
    fn get_home(&self) -> CoreResult<PluginHomeFeed>;
    fn get_health(&self) -> CoreResult<PluginHealth>;
    fn search(&self, query: &str, kind: &str, page: u32) -> CoreResult<PluginSearchResult>;
    fn resolve_stream(&self, remote_id: &str, quality: Option<&str>) -> CoreResult<ResolvedStream>;
    fn get_album(&self, remote_id: &str) -> CoreResult<PluginAlbumDetail>;
    fn get_playlist(&self, remote_id: &str) -> CoreResult<PluginPlaylistDetail>;
    fn get_artist(&self, remote_id: &str) -> CoreResult<PluginArtistDetail>;
    fn get_radio(&self, kind: &str, remote_id: &str, page: u32) -> CoreResult<PluginTracksPage>;
    fn get_related(&self, remote_id: &str) -> CoreResult<PluginRelated>;
    fn get_lyrics(&self, remote_id: &str) -> CoreResult<PluginLyrics>;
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
    installation: Mutex<()>,
    catalogue_refresh: Mutex<()>,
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
            // Audius was distributed as session-only. Preserve that policy
            // for old queue rows even when its manifest is no longer installed.
            session_only: Mutex::new(HashSet::from(["audius".to_owned()])),
            installation: Mutex::new(()),
            catalogue_refresh: Mutex::new(()),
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
            manifest.session_only = self.effective_session_only(&manifest);
            let state = states.get(&manifest.id);
            let enabled = state
                .map(|s| s.enabled)
                .unwrap_or_else(|| manifest.initially_enabled());
            let config_raw = state.map(|s| s.config_json.as_str()).unwrap_or("{}");
            let installed_at = state.as_ref().map(|s| s.installed_at).unwrap_or(0);
            out.push(PluginInfo {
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
        manifest.session_only = self.effective_session_only(&manifest);
        let state = self
            .db
            .get_plugin_state(&manifest.id)
            .map_err(CoreError::from)?;
        let enabled = state
            .as_ref()
            .map(|s| s.enabled)
            .unwrap_or_else(|| manifest.initially_enabled());
        let config_raw = state
            .as_ref()
            .map(|s| s.config_json.as_str())
            .unwrap_or("{}");
        let installed_at = state.as_ref().map(|s| s.installed_at).unwrap_or(0);
        Ok(PluginInfo {
            config: redact_config(&manifest, config_raw),
            manifest,
            enabled,
            installed_at,
        })
    }

    // Check before publishing the new files, not after: a newly granted Home
    // capability can otherwise be queried while the old enabled bit is live.
    fn before_publish(
        &self,
        manifest: &PluginManifest,
    ) -> CoreResult<std::sync::MutexGuard<'_, ()>> {
        let guard = self.installation.lock().unwrap_or_else(|e| e.into_inner());
        let dest = self.plugins_dir.join(&manifest.id);
        let state = self
            .db
            .get_plugin_state(&manifest.id)
            .map_err(CoreError::from)?;
        let changed = if dest.exists() {
            !load_manifest(&dest).is_ok_and(|old| old.same_access_as(manifest))
        } else {
            state.is_some() // orphaned settings are not proof of consent
        };
        if changed {
            let config = state
                .as_ref()
                .map(|s| s.config_json.as_str())
                .unwrap_or("{}");
            self.db
                .upsert_plugin_state(&manifest.id, false, config)
                .map_err(CoreError::from)?;
        }
        Ok(guard)
    }

    pub fn install_from_dir(&self, source_dir: &Path) -> CoreResult<PluginInfo> {
        fs::create_dir_all(&self.plugins_dir)?;
        let manifest = load_manifest(source_dir)?;
        let dest = self.plugins_dir.join(&manifest.id);
        let _guard = self.before_publish(&manifest)?;
        copy_dir_atomic(source_dir, &dest, &self.plugins_dir, &manifest.id)?;
        self.finish_install(&manifest)
    }

    pub fn install_from_url(
        &self,
        url: &str,
        expected_sha256: Option<&str>,
    ) -> CoreResult<PluginInfo> {
        let manifest =
            registry::install_from_url_checked(url, expected_sha256, &self.plugins_dir, |new| {
                self.before_publish(new)
            })?;
        self.finish_install(&manifest)
    }

    /// Only the explicit action on a catalogue card calls this. The pinned
    /// artifact and the reviewed scope must match before publishing a plugin.
    /// A freshly installed entry stays off, even if its manifest opts in.
    pub fn install_catalogue_entry(&self, entry: &RegistryEntry) -> CoreResult<PluginInfo> {
        if !self.settings.plugin_catalogue_online() {
            return Err(CoreError::Conflict("El catálogo en línea está desactivado".into()));
        }
        validate_plugin_id(&entry.id)?;
        entry.validate_pinned_download()?;
        if self.plugins_dir.join(&entry.id).exists() {
            return Err(CoreError::Conflict("El plugin ya está instalado".into()));
        }
        let manifest = registry::install_catalogue_from_url(
            entry,
            &self.plugins_dir,
            |manifest| {
                entry.check_reviewed_manifest(manifest)?;
                let guard = self.installation.lock().unwrap_or_else(|e| e.into_inner());
                if !self.settings.plugin_catalogue_online() {
                    return Err(CoreError::Conflict("El catálogo en línea está desactivado".into()));
                }
                if self.plugins_dir.join(&entry.id).exists() {
                    return Err(CoreError::Conflict("El plugin ya está instalado".into()));
                }
                // Write the off bit before the directory becomes visible to
                // concurrent listings, regardless of manifest.default_enabled.
                let previous = self.db.get_plugin_state(&entry.id).map_err(CoreError::from)?;
                let config = previous.as_ref().map(|x| x.config_json.as_str()).unwrap_or("{}");
                self.db.upsert_plugin_state(&entry.id, false, config).map_err(CoreError::from)?;
                Ok(guard)
            },
        )?;
        self.get_plugin(&manifest.id)
    }

    fn finish_install(&self, manifest: &PluginManifest) -> CoreResult<PluginInfo> {
        let session_only = self.effective_session_only(manifest);
        let existing = self
            .db
            .get_plugin_state(&manifest.id)
            .map_err(CoreError::from)?;
        let enabled = existing
            .as_ref()
            .map(|s| s.enabled)
            .unwrap_or(manifest.default_enabled && !session_only);
        let config_json = existing
            .as_ref()
            .map(|s| s.config_json.as_str())
            .unwrap_or("{}");
        self.db
            .upsert_plugin_state(&manifest.id, enabled, config_json)
            .map_err(CoreError::from)?;
        self.get_plugin(&manifest.id)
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
        .and_then(|_| self.install_from_dir(&staging));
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
        let manifest =
            registry::install_zip_bytes(&bytes, &self.plugins_dir, |new| self.before_publish(new))?;
        self.finish_install(&manifest)
    }

    pub fn uninstall(&self, plugin_id: &str) -> CoreResult<()> {
        let _guard = self.installation.lock().unwrap_or_else(|e| e.into_inner());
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
        let _guard = self.installation.lock().unwrap_or_else(|e| e.into_inner());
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
        let _guard = self.installation.lock().unwrap_or_else(|e| e.into_inner());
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
        let next_enabled = enabled.unwrap_or_else(|| {
            existing
                .as_ref()
                .map(|s| s.enabled)
                .unwrap_or_else(|| info.manifest.initially_enabled())
        });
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
        self.fetch_marketplace_catalogue(RegistryRefresh::All)
            .map(|catalog| catalog.entries)
    }

    /// Other clients keep their configured registries; the official one is
    /// discovered only when the desktop's catalogue surface is opened.
    pub fn fetch_marketplace_catalogue(
        &self,
        refresh: RegistryRefresh,
    ) -> CoreResult<RegistryCatalogue> {
        self.catalogue_with_default(refresh, None)
    }

    pub fn discover_plugin_catalogue(&self, refresh: RegistryRefresh) -> CoreResult<RegistryCatalogue> {
        self.catalogue_with_default(refresh, Some(registry_catalog::CIACCO_REGISTRY))
    }

    fn catalogue_with_default(
        &self,
        refresh: RegistryRefresh,
        official: Option<&str>,
    ) -> CoreResult<RegistryCatalogue> {
        // A cache preview should never wait for the current HTTP request.
        // Network refreshes are serialized so reopen cannot launch duplicate lookups.
        let _guard = (!matches!(&refresh, RegistryRefresh::Cached)).then(|| {
            self.catalogue_refresh
                .lock()
                .unwrap_or_else(|poison| poison.into_inner())
        });
        let mut urls = self.settings.plugin_registries();
        if let Some(official) = official {
            urls.retain(|url| url != official);
            urls.insert(0, official.to_owned());
        }
        registry_catalog::load_catalogue(
            &urls,
            &self.registry_cache_dir,
            refresh,
            |candidate| {
                official == Some(candidate) || self.settings.plugin_registries().iter().any(|url| url == candidate)
            },
            || self.settings.plugin_catalogue_online(),
        )
    }

    pub fn get_health(&self, plugin_id: &str) -> CoreResult<PluginHealth> {
        self.prepare_operation(plugin_id, PluginCapability::Health)?
            .into_provider()?
            .get_health()
    }

    pub fn get_home(&self, plugin_id: &str) -> CoreResult<PluginHomeFeed> {
        let provider = self
            .prepare_operation(plugin_id, PluginCapability::Home)?
            .into_provider()?;
        let mut feed = provider.get_home()?;
        // This is a preview, not an unbounded import into the scene graph.
        feed.shelves.truncate(16);
        for shelf in &mut feed.shelves {
            shelf.items.truncate(48);
            for item in &mut shelf.items {
                catalog_item_artwork(provider.manifest(), item);
            }
        }
        Ok(feed)
    }

    pub fn search(
        &self,
        plugin_id: &str,
        query: &str,
        kind: &str,
        page: u32,
    ) -> CoreResult<PluginSearchResult> {
        let provider = self
            .prepare_operation(plugin_id, PluginCapability::Search)?
            .into_provider()?;
        let mut result = provider.search(query, kind, page)?;
        for item in &mut result.items {
            catalog_item_artwork(provider.manifest(), item);
        }
        Ok(result)
    }

    pub fn get_artist(&self, plugin_id: &str, remote_id: &str) -> CoreResult<PluginArtistDetail> {
        let provider = self
            .prepare_operation(plugin_id, PluginCapability::Search)?
            .into_provider()?;
        let mut detail = provider.get_artist(remote_id)?;
        let manifest = provider.manifest();
        catalog_artwork(manifest, &mut detail.artist.artwork_url);
        catalog_track_artwork(manifest, &mut detail.tracks);
        for album in &mut detail.albums {
            catalog_artwork(manifest, &mut album.artwork_url);
        }
        for playlist in &mut detail.playlists {
            catalog_artwork(manifest, &mut playlist.artwork_url);
        }
        for artist in &mut detail.similar_artists {
            catalog_artwork(manifest, &mut artist.artwork_url);
        }
        Ok(detail)
    }

    pub fn get_album(&self, plugin_id: &str, remote_id: &str) -> CoreResult<PluginAlbumDetail> {
        let provider = self
            .prepare_operation(plugin_id, PluginCapability::Search)?
            .into_provider()?;
        let mut detail = provider.get_album(remote_id)?;
        catalog_artwork(provider.manifest(), &mut detail.album.artwork_url);
        catalog_track_artwork(provider.manifest(), &mut detail.tracks);
        Ok(detail)
    }

    pub fn get_playlist(
        &self,
        plugin_id: &str,
        remote_id: &str,
    ) -> CoreResult<PluginPlaylistDetail> {
        let provider = self
            .prepare_operation(plugin_id, PluginCapability::Search)?
            .into_provider()?;
        let mut detail = provider.get_playlist(remote_id)?;
        catalog_artwork(provider.manifest(), &mut detail.playlist.artwork_url);
        catalog_track_artwork(provider.manifest(), &mut detail.tracks);
        Ok(detail)
    }

    pub fn get_radio(
        &self,
        plugin_id: &str,
        kind: &str,
        remote_id: &str,
        page: u32,
    ) -> CoreResult<PluginTracksPage> {
        let kind = kind.trim().to_ascii_lowercase();
        if !matches!(kind.as_str(), "track" | "artist" | "playlist") {
            return Err(CoreError::InvalidArgument(format!(
                "tipo de radio no soportado: {kind}"
            )));
        }
        let provider = self
            .prepare_operation(plugin_id, PluginCapability::Search)?
            .into_provider()?;
        let mut result = provider.get_radio(&kind, remote_id, page)?;
        catalog_track_artwork(provider.manifest(), &mut result.tracks);
        Ok(result)
    }

    pub fn get_related(&self, plugin_id: &str, remote_id: &str) -> CoreResult<PluginRelated> {
        let provider = self
            .prepare_operation(plugin_id, PluginCapability::Search)?
            .into_provider()?;
        let mut result = provider.get_related(remote_id)?;
        let manifest = provider.manifest();
        catalog_track_artwork(manifest, &mut result.tracks);
        catalog_track_artwork(manifest, &mut result.other_versions);
        for album in &mut result.albums {
            catalog_artwork(manifest, &mut album.artwork_url);
        }
        for artist in &mut result.artists {
            catalog_artwork(manifest, &mut artist.artwork_url);
        }
        for playlist in &mut result.playlists {
            catalog_artwork(manifest, &mut playlist.artwork_url);
        }
        Ok(result)
    }

    pub fn get_lyrics(&self, plugin_id: &str, remote_id: &str) -> CoreResult<PluginLyricDocument> {
        if remote_id.is_empty() || remote_id.len() > 512 || remote_id.chars().any(char::is_control)
        {
            return Err(CoreError::InvalidArgument(
                "Identificador remoto inválido".into(),
            ));
        }
        let provider = self
            .prepare_operation(plugin_id, PluginCapability::Lyrics)?
            .into_provider()?;
        let lyric = provider.get_lyrics(remote_id)?;
        if lyric.remote_id.as_deref().is_some_and(|id| id != remote_id) {
            return Err(CoreError::Conflict(
                "La letra no corresponde a esta pista".into(),
            ));
        }
        const MAX_LYRIC_BYTES: usize = 128 * 1024;
        const MAX_TIMING_MS: u64 = 24 * 60 * 60 * 1000;
        if lyric.body.len() > MAX_LYRIC_BYTES
            || lyric
                .lrc
                .as_ref()
                .is_some_and(|lrc| lrc.len() > MAX_LYRIC_BYTES)
            || lyric
                .footer
                .as_ref()
                .is_some_and(|footer| footer.len() > 4096)
        {
            return Err(CoreError::InvalidArgument(
                "La letra de la fuente es demasiado larga".into(),
            ));
        }
        let mut lines = lyric
            .lrc
            .as_deref()
            .map(crate::integrations::lyrics::parse_lrc)
            .unwrap_or_default();
        lines.retain(|line| line.time_ms < MAX_TIMING_MS && !line.text.trim().is_empty());
        for line in &mut lines {
            // The shared parser synthesizes word timing for local karaoke.
            // For provider content, use only supplied word cues.
            line.words.retain(|word| {
                !word.synthetic
                    && word.time_ms < MAX_TIMING_MS
                    && word
                        .end_ms
                        .is_none_or(|end| end >= word.time_ms && end < MAX_TIMING_MS)
            });
        }
        let text = if lyric.body.trim().is_empty() {
            lines
                .iter()
                .map(|line| line.text.as_str())
                .collect::<Vec<_>>()
                .join("\n")
        } else {
            lyric.body.trim().to_string()
        };
        Ok(PluginLyricDocument {
            text,
            footer: lyric.footer.unwrap_or_default().trim().to_string(),
            is_synced: !lines.is_empty(),
            has_word_timing: lines.iter().any(|line| !line.words.is_empty()),
            lines,
        })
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
        let enabled = state
            .as_ref()
            .map(|row| row.enabled)
            .unwrap_or_else(|| manifest.initially_enabled());
        if !enabled {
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

fn copy_dir_atomic(src: &Path, dest: &Path, plugins_dir: &Path, id: &str) -> CoreResult<()> {
    let seq = COPY_STAGING_COUNTER.fetch_add(1, Ordering::Relaxed);
    let staging = plugins_dir.join(format!(".staging-{id}-{}-{seq}", std::process::id()));
    if staging.exists() {
        let _ = fs::remove_dir_all(&staging);
    }
    copy_dir_recursive(src, &staging)?;
    let backup = plugins_dir.join(format!(".backup-{id}-{}-{seq}", std::process::id()));
    if backup.exists() {
        let _ = fs::remove_dir_all(&backup);
    }
    let had_dest = dest.exists();
    if had_dest {
        fs::rename(dest, &backup)?;
    }
    if let Err(err) = fs::rename(&staging, dest) {
        if had_dest && backup.exists() {
            let _ = fs::rename(&backup, dest);
        }
        let _ = fs::remove_dir_all(&staging);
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
    plugin_http_client_for(false)
}

fn plugin_http_client_for(loopback: bool) -> CoreResult<&'static reqwest::Client> {
    static DIRECT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();
    let slot = if loopback {
        &DIRECT
    } else {
        &PLUGIN_HTTP_CLIENT
    };
    let res = slot.get_or_init(|| {
        let builder = reqwest::Client::builder();
        let builder = if loopback {
            builder.no_proxy()
        } else {
            builder
        };
        builder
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
