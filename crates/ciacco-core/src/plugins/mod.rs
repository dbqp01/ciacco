//! Sandboxed JS (`boa_engine`) and external HTTP (`HttpPluginAdapter`) plugin host.

mod album;
mod artist_identity;
mod artist_work;
pub(crate) mod artwork;
pub mod bundled;
pub mod downloader;
pub mod enricher;
pub mod federated_search;
pub mod hybrid_detail;
pub mod importer;
pub mod install_preview;
pub mod manifest;
pub mod playlist_import_match;
pub mod playlist_import_parse;
pub mod registry;
mod registry_catalog;
pub mod runtime_http;
pub mod runtime_js;
pub mod service;
mod stream_warmup;
mod ui_ops;
pub(crate) mod unified_artist;

pub(crate) use album::AlbumWarmupHandoff;
pub(crate) use artist_work::ForegroundPlayback;
pub use stream_warmup::{PluginWarmupCurrent, PluginWarmupOutcome};

use std::collections::{HashMap, HashSet};
use std::fs;
use std::future::Future;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::contracts::{CoreError, CoreResult, SettingsPatch};
use crate::db::{Database, PluginStateRow};
use crate::settings::SettingsStore;

pub use enricher::{
    artist_keys_match, normalize_artist_key, PluginEnricher, ResolvedArtistCatalog,
    ARTIST_CACHE_MAX_ENTRIES, ARTIST_CACHE_TTL_SECS,
};
pub use install_preview::{PluginInstallPreview, PluginInstallSourceKind, PluginInstallUrlPreview};
pub use manifest::{
    is_url_allowed, redact_config, validate_plugin_id, PluginAccountRequirements, PluginCapability,
    PluginConfigField, PluginManifest, PluginRuntimeKind, PluginServiceArtifact, PluginServiceSpec,
};
pub use registry::RegistryEntry;
pub use registry_catalog::{
    add_registry_address, normalize_registry_address, remove_registry_address, RegistryCatalogue,
    RegistryIssue, RegistryRefresh, RegistryReport, RegistryState, MAX_CONFIGURED_REPOSITORIES,
};
pub use service::{PluginServiceState, PluginServiceStatus};

const MAX_LOCAL_PACKAGE_BYTES: u64 = 20 * 1024 * 1024;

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
    #[serde(default)]
    pub mime_type: Option<String>,
    #[serde(default)]
    pub bitrate: Option<u32>,
    #[serde(default)]
    pub lossless: Option<bool>,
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
    pub track_count: Option<u32>,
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
    /// `Some(true)` marks a user-library shelf (saved albums, followed artists,
    /// playlists...). `Some(false)` marks discovery-only content that must not
    /// leak into the unified library. `None` preserves legacy provider behavior.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library: Option<bool>,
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

fn allowed_public_origin(
    manifest: &PluginManifest,
    configured_base_url: Option<&str>,
) -> Option<reqwest::Url> {
    let raw = configured_base_url
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .or(manifest.endpoint.as_deref())?;
    if !is_url_allowed(raw, &manifest.allowed_domains, manifest.allow_localhost) {
        return None;
    }
    let url = reqwest::Url::parse(raw).ok()?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
    {
        return None;
    }
    Some(url)
}

// QML loads cover URLs separately, without the provider's authenticated client.
// Only publish public allowlisted images or the validated effective loopback origin.
fn catalog_artwork_for(
    manifest: &PluginManifest,
    configured_base_url: Option<&str>,
    artwork: &mut Option<String>,
) {
    let Some(raw) = artwork.as_deref() else {
        return;
    };
    // A content-addressed bridge URL may predate a restart. The core cache
    // can resolve it even offline; never give a stale origin to a renderer.
    if manifest.id == "yt-music" && manifest.allow_localhost && artwork::bridge_route(raw).is_some()
    {
        if let Some(rebound) = allowed_public_origin(manifest, configured_base_url)
            .and_then(|base| artwork::rebind_bridge_artwork(raw, &base))
        {
            *artwork = Some(rebound);
            return;
        }
    }
    let permitted = reqwest::Url::parse(raw).is_ok_and(|url| {
        if !url.username().is_empty()
            || url.password().is_some()
            || url.fragment().is_some()
            || url.query_pairs().any(|(key, _)| {
                !matches!(
                    key.as_ref(),
                    "w" | "h"
                        | "width"
                        | "height"
                        | "size"
                        | "quality"
                        | "fit"
                        | "format"
                        | "crop"
                        | "v"
                )
            })
            || !matches!(url.scheme(), "https" | "http")
        {
            return false;
        }
        is_url_allowed(raw, &manifest.allowed_domains, false)
            || (manifest.allow_localhost
                && matches!(url.host_str(), Some("127.0.0.1" | "[::1]" | "localhost"))
                && allowed_public_origin(manifest, configured_base_url)
                    .is_some_and(|base| base.origin() == url.origin()))
    });
    if !permitted {
        *artwork = None;
    }
}

fn catalog_artwork(manifest: &PluginManifest, artwork: &mut Option<String>) {
    catalog_artwork_for(manifest, None, artwork);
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

pub fn public_catalog_artwork_for(
    manifest: &PluginManifest,
    configured_base_url: Option<&str>,
    mut artwork: Option<String>,
) -> Option<String> {
    catalog_artwork_for(manifest, configured_base_url, &mut artwork);
    artwork
}

fn catalog_item_artwork(
    manifest: &PluginManifest,
    configured_base_url: Option<&str>,
    item: &mut PluginSearchItem,
) {
    let artwork = match item {
        PluginSearchItem::Track(t) => &mut t.artwork_url,
        PluginSearchItem::Artist(a) => &mut a.artwork_url,
        PluginSearchItem::Album(a) => &mut a.artwork_url,
        PluginSearchItem::Playlist(p) => &mut p.artwork_url,
    };
    catalog_artwork_for(manifest, configured_base_url, artwork);
}

fn catalog_track_artwork(
    manifest: &PluginManifest,
    configured_base_url: Option<&str>,
    tracks: &mut [PluginTrack],
) {
    for track in tracks {
        catalog_artwork_for(manifest, configured_base_url, &mut track.artwork_url);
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
    /// Optional coverage reported by the provider. Do not label a page as an entire release.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub incomplete: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_page: Option<u32>,
}

impl PluginAlbumDetail {
    pub fn is_partial(&self) -> bool {
        self.incomplete || self.next_page.is_some()
    }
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginArtistTracksCoverage {
    Published,
    Popular,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginArtistTracksPage {
    pub tracks: Vec<PluginTrack>,
    pub next_page: Option<u32>,
    pub coverage: PluginArtistTracksCoverage,
    pub incomplete: bool,
}

pub const MAX_ARTIST_TRACKS_PAGE: u32 = 50;

#[derive(Debug, Clone, Copy)]
pub enum PluginUserLibraryKind {
    Playlists,
    Likes,
}

impl PluginUserLibraryKind {
    fn capability(self) -> PluginCapability {
        match self {
            Self::Playlists => PluginCapability::ImportPlaylists,
            Self::Likes => PluginCapability::ImportLikes,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum PluginUserLibraryPage {
    Playlists(PluginPlaylistsPage),
    Likes(PluginTracksPage),
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginSubscriptionsPage {
    #[serde(default)]
    pub artists: Vec<PluginArtist>,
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

/// Account connection state exposed by providers with the `auth` capability.
/// Only public device-flow material is ever carried here; tokens and cookies
/// stay inside the provider process.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginAuthStatus {
    #[serde(default)]
    pub authenticated: bool,
    #[serde(default)]
    pub library_import_available: Option<bool>,
    #[serde(default)]
    pub method: Option<String>,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub verification_url: Option<String>,
    #[serde(default)]
    pub user_code: Option<String>,
    #[serde(default)]
    pub expires_in: Option<u32>,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedStream {
    pub url: String,
    #[serde(default)]
    pub headers: HashMap<String, String>,
    #[serde(default)]
    pub mime: Option<String>,
    #[serde(default)]
    pub bitrate: Option<u32>,
    /// Provider-declared attenuation for loudness normalization, in dB.
    /// Positive values reduce playback gain; downloads stay untouched.
    #[serde(default)]
    pub loudness_db: Option<f32>,
    #[serde(default)]
    pub duration_ms: Option<u64>,
    /// Human-visible origin of the resolved audio when it differs from the
    /// metadata provider, for example a YouTube match for Spotify Free.
    #[serde(default)]
    pub source: Option<String>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service: Option<PluginServiceStatus>,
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
    fn public_base_url(&self) -> Option<&str> {
        None
    }
    fn get_home(&self) -> CoreResult<PluginHomeFeed>;
    fn get_health(&self) -> CoreResult<PluginHealth>;
    fn search(&self, query: &str, kind: &str, page: u32) -> CoreResult<PluginSearchResult>;
    fn resolve_stream(&self, remote_id: &str, quality: Option<&str>) -> CoreResult<ResolvedStream>;
    /// Explicit speculative prefetch only. Legacy providers require no new API.
    fn warmup_stream(
        &self,
        _remote_id: &str,
        _quality: Option<&str>,
        _current: PluginWarmupCurrent,
    ) -> CoreResult<PluginWarmupOutcome> {
        Ok(PluginWarmupOutcome::Unsupported)
    }
    /// Resolve again and ask the provider to evict only this recording/quality.
    /// Older providers still perform a new ordinary resolve.
    fn resolve_stream_fresh(
        &self,
        remote_id: &str,
        quality: Option<&str>,
    ) -> CoreResult<ResolvedStream> {
        self.resolve_stream(remote_id, quality)
    }
    fn get_album(&self, remote_id: &str) -> CoreResult<PluginAlbumDetail>;
    fn get_playlist(&self, remote_id: &str) -> CoreResult<PluginPlaylistDetail>;
    fn get_artist(&self, remote_id: &str) -> CoreResult<PluginArtistDetail>;
    fn get_artist_tracks(&self, remote_id: &str, page: u32) -> CoreResult<PluginArtistTracksPage>;
    fn get_radio(&self, kind: &str, remote_id: &str, page: u32) -> CoreResult<PluginTracksPage>;
    fn get_related(&self, remote_id: &str) -> CoreResult<PluginRelated>;
    fn get_lyrics(&self, remote_id: &str) -> CoreResult<PluginLyrics>;
    fn list_user_playlists(&self, page: u32) -> CoreResult<PluginPlaylistsPage>;
    fn get_likes(&self, page: u32) -> CoreResult<PluginTracksPage>;
    fn get_subscriptions(&self, page: u32) -> CoreResult<PluginSubscriptionsPage>;
    fn get_auth_status(&self) -> CoreResult<PluginAuthStatus> {
        Err(CoreError::Conflict(
            "Esta fuente no permite conectar una cuenta.".into(),
        ))
    }
    fn begin_auth(&self) -> CoreResult<PluginAuthStatus> {
        Err(CoreError::Conflict(
            "Esta fuente no permite conectar una cuenta.".into(),
        ))
    }
    fn logout_auth(&self) -> CoreResult<PluginAuthStatus> {
        Err(CoreError::Conflict(
            "Esta fuente no permite conectar una cuenta.".into(),
        ))
    }
}

pub struct PluginManager {
    plugins_dir: PathBuf,
    registry_cache_dir: PathBuf,
    services: Arc<service::ManagedServices>,
    db: Arc<Database>,
    settings: Arc<SettingsStore>,
    // Sticky for this process. Uninstalling or replacing a provider does not
    // turn already loaded session-only rows into persistable content.
    session_only: Mutex<HashSet<String>>,
    installation: Mutex<()>,
    catalogue_refresh: Mutex<()>,
    active_track_downloads: Mutex<HashSet<String>>,
    artist_source_revision: AtomicU64,
    artist_source_writers: AtomicU64,
    artist_source_slots: Arc<tokio::sync::Semaphore>,
    foreground_playback_epoch: AtomicU64,
    foreground_playback_active: AtomicU64,
    stream_warmup_slot: tokio::sync::Semaphore,
    album_cache: album::AlbumCache,
    album_warmup: album::AlbumWarmup,
}

// Reads inside the final SQLite transaction must not re-enter the plugin DB or
// wait for installation/auth locks. A writer also invalidates an old request
// when revocation is immediately followed by reactivation of identical config.
struct ArtistSourceMutation<'a>(&'a PluginManager);
impl Drop for ArtistSourceMutation<'_> {
    fn drop(&mut self) {
        self.0.artist_source_revision.fetch_add(1, Ordering::SeqCst);
        self.0.artist_source_writers.fetch_sub(1, Ordering::SeqCst);
    }
}

impl PluginManager {
    fn changing_artist_scope(&self) -> ArtistSourceMutation<'_> {
        self.artist_source_writers.fetch_add(1, Ordering::SeqCst);
        self.artist_source_revision.fetch_add(1, Ordering::SeqCst);
        ArtistSourceMutation(self)
    }

    pub(crate) fn artist_source_epoch(&self) -> u64 {
        self.artist_source_revision.load(Ordering::SeqCst)
    }

    pub(crate) fn artist_source_epoch_current(&self, epoch: u64) -> bool {
        self.artist_source_writers.load(Ordering::SeqCst) == 0
            && self.artist_source_epoch() == epoch
    }

    pub fn new(
        plugins_dir: PathBuf,
        registry_cache_dir: PathBuf,
        db: Arc<Database>,
        settings: Arc<SettingsStore>,
    ) -> Self {
        let services_root = plugins_dir
            .parent()
            .map(|parent| parent.join("services"))
            .unwrap_or_else(|| plugins_dir.join(".services"));
        let services = Arc::new(service::ManagedServices::new(
            services_root,
            plugins_dir.clone(),
        ));
        let weak_services = Arc::downgrade(&services);
        settings.on_internet_disabled(move || {
            if let Some(services) = weak_services.upgrade() {
                services.stop_all();
            }
        });
        let manager = Self {
            services,
            plugins_dir,
            registry_cache_dir,
            db,
            settings,
            // Audius was distributed as session-only. Preserve that policy
            // for old queue rows even when its manifest is no longer installed.
            session_only: Mutex::new(HashSet::from(["audius".to_owned()])),
            installation: Mutex::new(()),
            catalogue_refresh: Mutex::new(()),
            active_track_downloads: Mutex::new(HashSet::new()),
            artist_source_revision: AtomicU64::new(0),
            artist_source_writers: AtomicU64::new(0),
            artist_source_slots: Arc::new(tokio::sync::Semaphore::new(artist_work::SLOTS)),
            foreground_playback_epoch: AtomicU64::new(0),
            foreground_playback_active: AtomicU64::new(0),
            stream_warmup_slot: tokio::sync::Semaphore::new(1),
            album_cache: album::AlbumCache::default(),
            album_warmup: album::AlbumWarmup::default(),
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
            let service = self.services.status(&manifest);
            out.push(PluginInfo {
                config: redact_config(&manifest, config_raw),
                manifest,
                enabled,
                installed_at,
                service,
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
        let service = self.services.status(&manifest);
        Ok(PluginInfo {
            config: redact_config(&manifest, config_raw),
            manifest,
            enabled,
            installed_at,
            service,
        })
    }

    // Check before publishing the new files, not after: a newly granted Home
    // capability can otherwise be queried while the old enabled bit is live.
    fn before_publish(
        &self,
        manifest: &PluginManifest,
    ) -> CoreResult<(std::sync::MutexGuard<'_, ()>, ArtistSourceMutation<'_>)> {
        let guard = self.installation.lock().unwrap_or_else(|e| e.into_inner());
        let epoch = self.changing_artist_scope();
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
        self.services.stop(&manifest.id);
        Ok((guard, epoch))
    }

    pub fn install_from_dir(&self, source_dir: &Path) -> CoreResult<PluginInfo> {
        let snapshot = install_preview::read_directory_snapshot(source_dir)?;
        self.install_directory_snapshot(snapshot)
    }

    fn install_directory_snapshot(
        &self,
        snapshot: install_preview::DirectorySnapshot,
    ) -> CoreResult<PluginInfo> {
        fs::create_dir_all(&self.plugins_dir)?;
        let manifest = snapshot.manifest.clone();
        let _guard = self.before_publish(&manifest)?;
        publish_directory_snapshot(&snapshot, &self.plugins_dir, &manifest.id)?;
        self.finish_install(&manifest)
    }

    pub fn install_from_url(
        &self,
        url: &str,
        expected_sha256: Option<&str>,
    ) -> CoreResult<PluginInfo> {
        let internet = self.settings.internet().lease()?;
        let manifest = registry::install_from_url_checked(
            url,
            expected_sha256,
            &self.plugins_dir,
            Some(internet.clone()),
            |new| {
                internet.check()?;
                self.before_publish(new)
            },
        )?;
        self.finish_install(&manifest)
    }

    /// Only the explicit action on a catalogue card calls this. The pinned
    /// artifact and the reviewed scope must match before publishing a plugin.
    /// A freshly installed entry stays off, even if its manifest opts in.
    /// A different installed version is replaced atomically after verification.
    pub fn install_catalogue_entry(&self, entry: &RegistryEntry) -> CoreResult<PluginInfo> {
        if !self.settings.plugin_catalogue_online() {
            return Err(CoreError::Conflict(
                "El catálogo en línea está desactivado".into(),
            ));
        }
        validate_plugin_id(&entry.id)?;
        entry.validate_pinned_download()?;
        let dest = self.plugins_dir.join(&entry.id);
        if dest.exists() {
            let installed = load_manifest(&dest)?;
            if installed.id != entry.id || installed.version == entry.version {
                return Err(CoreError::Conflict("El plugin ya está instalado".into()));
            }
        }
        let internet = self.settings.internet().lease()?;
        let manifest = registry::install_catalogue_from_url(
            entry,
            &self.plugins_dir,
            internet.clone(),
            |manifest| {
                entry.check_reviewed_manifest(manifest)?;
                let guard = self.installation.lock().unwrap_or_else(|e| e.into_inner());
                internet.check()?;
                if !self.settings.plugin_catalogue_online() {
                    return Err(CoreError::Conflict(
                        "El catálogo en línea está desactivado".into(),
                    ));
                }
                let dest = self.plugins_dir.join(&entry.id);
                if dest.exists() {
                    let installed = load_manifest(&dest)?;
                    if installed.id != entry.id {
                        return Err(CoreError::Conflict("El id del plugin no coincide".into()));
                    }
                    if installed.version == manifest.version {
                        return Err(CoreError::Conflict("El plugin ya está instalado".into()));
                    }
                }
                // Write the off bit before the directory becomes visible to
                // concurrent listings, regardless of manifest.default_enabled.
                let epoch = self.changing_artist_scope();
                self.services.stop(&entry.id);
                let previous = self
                    .db
                    .get_plugin_state(&entry.id)
                    .map_err(CoreError::from)?;
                let config = previous
                    .as_ref()
                    .map(|x| x.config_json.as_str())
                    .unwrap_or("{}");
                self.db
                    .upsert_plugin_state(&entry.id, false, config)
                    .map_err(CoreError::from)?;
                Ok((guard, epoch))
            },
        )?;
        self.get_plugin(&manifest.id)
    }

    /// Installs or updates a reviewed catalogue entry and, only after that
    /// succeeds, enables/connects it.
    ///
    /// This does not bypass consent or permission checks: `install_catalogue_entry`
    /// still requires the online catalogue, the pinned SHA-256 and a manifest
    /// matching the reviewed scope. `connect_plugin` then verifies/downloads
    /// declared service artifacts, starts the sidecar, waits for health and
    /// enables the source. If connecting fails, the verified plugin remains
    /// installed but disabled and the error is returned for a later retry.
    pub fn install_catalogue_entry_and_connect(
        &self,
        entry: &RegistryEntry,
    ) -> CoreResult<PluginInfo> {
        let installed = self.install_catalogue_entry(entry)?;
        self.connect_plugin(&installed.manifest.id)
    }

    fn finish_install(&self, manifest: &PluginManifest) -> CoreResult<PluginInfo> {
        let _epoch = self.changing_artist_scope();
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
        let bytes = read_local_package(path)?;
        self.install_local_zip_bytes(&bytes)
    }

    /// Installs a local folder or ZIP only if it still matches the SHA-256
    /// returned by `install_preview::inspect_path`.
    ///
    /// The source is read once into an immutable in-memory snapshot, hashed,
    /// and compared with `expected_sha256` before any publication. A changed
    /// package fails with `CoreError::Conflict` and installs nothing; an
    /// unchanged package is published from those already-read bytes, so no
    /// second read of the original path can introduce other content.
    pub fn install_from_path_verified(
        &self,
        path: &Path,
        expected_sha256: &str,
    ) -> CoreResult<PluginInfo> {
        let expected = expected_sha256.trim();
        if expected.len() != 64 || !expected.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(CoreError::InvalidArgument(
                "El SHA-256 de la vista previa debe tener 64 caracteres hexadecimales".into(),
            ));
        }
        if path.is_dir() {
            let snapshot = install_preview::read_directory_snapshot(path)?;
            if !snapshot.sha256.eq_ignore_ascii_case(expected) {
                return Err(content_changed_since_preview());
            }
            return self.install_directory_snapshot(snapshot);
        }
        if !path.is_file() {
            return Err(CoreError::NotFound(
                "No se encontró el plugin en esa ruta".into(),
            ));
        }
        let bytes = read_local_package(path)?;
        let actual = registry::sha256_hex(&bytes);
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(content_changed_since_preview());
        }
        self.install_local_zip_bytes(&bytes)
    }

    fn install_local_zip_bytes(&self, bytes: &[u8]) -> CoreResult<PluginInfo> {
        install_preview::inspect_zip_bytes(bytes)?;
        let manifest =
            registry::install_zip_bytes(bytes, &self.plugins_dir, |new| self.before_publish(new))?;
        self.finish_install(&manifest)
    }

    pub fn uninstall(&self, plugin_id: &str) -> CoreResult<()> {
        let _epoch = self.changing_artist_scope();
        let _guard = self.installation.lock().unwrap_or_else(|e| e.into_inner());
        validate_plugin_id(plugin_id)?;
        self.services.remove(plugin_id);
        let dir = self.plugins_dir.join(plugin_id);
        if dir.exists() {
            fs::remove_dir_all(&dir)?;
        }
        self.db
            .delete_plugin_state(plugin_id)
            .map_err(CoreError::from)?;
        Ok(())
    }

    pub fn stop_services(&self) {
        self.services.stop_all();
    }

    pub fn set_enabled(&self, plugin_id: &str, enabled: bool) -> CoreResult<PluginInfo> {
        let _epoch = self.changing_artist_scope();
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
        if info.manifest.service.is_some() && enabled {
            let internet = self.settings.internet().lease()?;
            let config: HashMap<String, Value> =
                serde_json::from_str(config_json).unwrap_or_default();
            self.services.start(&info.manifest, &config, &internet)?;
            if let Err(err) = internet.check() {
                self.services.stop(plugin_id);
                return Err(err);
            }
            if let Err(err) = self
                .db
                .upsert_plugin_state(&info.manifest.id, enabled, config_json)
                .map_err(CoreError::from)
            {
                self.services.stop(plugin_id);
                return Err(err);
            }
        } else {
            self.db
                .upsert_plugin_state(&info.manifest.id, enabled, config_json)
                .map_err(CoreError::from)?;
            if info.manifest.service.is_some() {
                self.services.stop(plugin_id);
            }
        }
        self.get_plugin(plugin_id)
    }

    /// Explicit connect action: downloads missing declared artifacts, verifies
    /// their hashes, starts the sidecar, waits for health and only then enables
    /// the provider. No work happens from discovery or list operations.
    pub fn connect_plugin(&self, plugin_id: &str) -> CoreResult<PluginInfo> {
        let _epoch = self.changing_artist_scope();
        let _guard = self.installation.lock().unwrap_or_else(|e| e.into_inner());
        validate_plugin_id(plugin_id)?;
        let info = self.get_plugin(plugin_id)?;
        if info.manifest.service.is_none() {
            return self.enable_plain_plugin(plugin_id);
        }
        let config_json = raw_config_json(self.db.as_ref(), plugin_id)?;
        let config: HashMap<String, Value> = serde_json::from_str(&config_json).unwrap_or_default();
        let internet = self.settings.internet().lease()?;
        if let Err(err) = self
            .services
            .ensure_installed(&info.manifest, Some(internet.clone()))
        {
            if internet.check().is_ok() {
                self.services.record_error(plugin_id, err.to_string());
            }
            return Err(err);
        }
        internet.check()?;
        self.services.start(&info.manifest, &config, &internet)?;
        if let Err(err) = internet.check() {
            self.services.stop(plugin_id);
            return Err(err);
        }
        if let Err(err) = self
            .db
            .upsert_plugin_state(plugin_id, true, &config_json)
            .map_err(CoreError::from)
        {
            self.services.stop(plugin_id);
            return Err(err);
        }
        self.get_plugin(plugin_id)
    }

    pub fn disconnect_plugin(&self, plugin_id: &str) -> CoreResult<PluginInfo> {
        self.set_enabled(plugin_id, false)
    }

    fn enable_plain_plugin(&self, plugin_id: &str) -> CoreResult<PluginInfo> {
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
            .upsert_plugin_state(&info.manifest.id, true, config_json)
            .map_err(CoreError::from)?;
        self.get_plugin(plugin_id)
    }

    pub fn set_config(
        &self,
        plugin_id: &str,
        config: Value,
        enabled: Option<bool>,
    ) -> CoreResult<PluginInfo> {
        let _epoch = self.changing_artist_scope();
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
        let previous_enabled = existing.as_ref().is_some_and(|s| s.enabled);
        let previous_config = existing
            .as_ref()
            .map(|s| s.config_json.as_str())
            .unwrap_or("{}");
        let changed = previous_config != serialized;
        let service_was_running = info.manifest.service.is_some()
            && self
                .services
                .status(&info.manifest)
                .is_some_and(|status| status.state == PluginServiceState::Running);
        let should_start = info.manifest.service.is_some()
            && next_enabled
            && ((changed && service_was_running) || !previous_enabled);
        if should_start {
            let internet = self.settings.internet().lease()?;
            let config: HashMap<String, Value> =
                serde_json::from_str(&serialized).unwrap_or_default();
            if service_was_running {
                self.services.stop(plugin_id);
            }
            if let Err(err) = self.services.start(&info.manifest, &config, &internet) {
                if service_was_running {
                    let previous: HashMap<String, Value> =
                        serde_json::from_str(previous_config).unwrap_or_default();
                    let _ = self.services.start(&info.manifest, &previous, &internet);
                }
                return Err(err);
            }
            if let Err(err) = internet.check() {
                self.services.stop(plugin_id);
                return Err(err);
            }
        }
        if let Err(err) = self
            .db
            .upsert_plugin_state(&info.manifest.id, next_enabled, &serialized)
            .map_err(CoreError::from)
        {
            if should_start {
                self.services.stop(plugin_id);
            }
            return Err(err);
        }
        if info.manifest.service.is_some() && !next_enabled {
            self.services.stop(plugin_id);
        }
        self.get_plugin(plugin_id)
    }

    /// Adds a validated repository address to persisted settings and returns
    /// the canonical configured list. The caller can then query just that
    /// source with `RegistryRefresh::One(address)`.
    pub fn add_plugin_registry(&self, address: &str) -> CoreResult<Vec<String>> {
        let next =
            registry_catalog::add_registry_address(&self.settings.plugin_registries(), address)?;
        self.settings.patch(SettingsPatch {
            plugin_registries: Some(next.clone()),
            ..Default::default()
        })?;
        Ok(next)
    }

    /// Removes a configured repository (accepting an alias that normalizes to
    /// the stored address) and returns the canonical remaining list. Reload
    /// with `RegistryRefresh::Cached` so the removed source disappears without
    /// contacting the remaining repositories.
    pub fn remove_plugin_registry(&self, address: &str) -> CoreResult<Vec<String>> {
        let next =
            registry_catalog::remove_registry_address(&self.settings.plugin_registries(), address)?;
        self.settings.patch(SettingsPatch {
            plugin_registries: Some(next.clone()),
            ..Default::default()
        })?;
        Ok(next)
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

    /// Loads the desktop catalogue: the official source plus configured
    /// repositories. `Cached` reads cache only; `Open` uses fresh cache and
    /// contacts only missing/stale sources; `All` forces every source; `One`
    /// forces one configured/official source.
    pub fn discover_plugin_catalogue(
        &self,
        refresh: RegistryRefresh,
    ) -> CoreResult<RegistryCatalogue> {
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
                official == Some(candidate)
                    || self
                        .settings
                        .plugin_registries()
                        .iter()
                        .any(|url| url == candidate)
            },
            || {
                self.settings
                    .plugin_catalogue_online()
                    .then(|| self.settings.internet().lease().ok())
                    .flatten()
            },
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
                catalog_item_artwork(provider.manifest(), provider.public_base_url(), item);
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
            catalog_item_artwork(provider.manifest(), provider.public_base_url(), item);
        }
        Ok(result)
    }

    pub fn get_artist(&self, plugin_id: &str, remote_id: &str) -> CoreResult<PluginArtistDetail> {
        let provider = self
            .prepare_operation(plugin_id, PluginCapability::Search)?
            .into_provider()?;
        let mut detail = provider.get_artist(remote_id)?;
        let manifest = provider.manifest();
        let base_url = provider.public_base_url();
        catalog_artwork_for(manifest, base_url, &mut detail.artist.artwork_url);
        catalog_track_artwork(manifest, base_url, &mut detail.tracks);
        for album in &mut detail.albums {
            catalog_artwork_for(manifest, base_url, &mut album.artwork_url);
        }
        for playlist in &mut detail.playlists {
            catalog_artwork_for(manifest, base_url, &mut playlist.artwork_url);
        }
        for artist in &mut detail.similar_artists {
            catalog_artwork_for(manifest, base_url, &mut artist.artwork_url);
        }
        Ok(detail)
    }

    pub fn get_artist_tracks(
        &self,
        plugin_id: &str,
        remote_id: &str,
        page: u32,
    ) -> CoreResult<PluginArtistTracksPage> {
        let remote_id = remote_id.trim();
        if remote_id.is_empty() || remote_id.len() > 1024 || page > MAX_ARTIST_TRACKS_PAGE {
            return Err(CoreError::InvalidArgument(
                "Página de artista no válida.".into(),
            ));
        }
        let provider = self
            .prepare_operation(plugin_id, PluginCapability::ArtistTracks)?
            .into_provider()?;
        let mut result = provider.get_artist_tracks(remote_id, page)?;
        if result.coverage == PluginArtistTracksCoverage::Popular
            || result
                .next_page
                .is_some_and(|next| next <= page || next > MAX_ARTIST_TRACKS_PAGE)
        {
            result.next_page = None;
            result.incomplete = true;
        }
        catalog_track_artwork(
            provider.manifest(),
            provider.public_base_url(),
            &mut result.tracks,
        );
        Ok(result)
    }

    pub fn get_album(&self, plugin_id: &str, remote_id: &str) -> CoreResult<PluginAlbumDetail> {
        let current = artist_work::transport_scope().unwrap_or_else(|| Arc::new(|| true));
        self.album_detail(plugin_id, remote_id, current)
            .map(|detail| (*detail).clone())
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
        catalog_artwork_for(
            provider.manifest(),
            provider.public_base_url(),
            &mut detail.playlist.artwork_url,
        );
        catalog_track_artwork(
            provider.manifest(),
            provider.public_base_url(),
            &mut detail.tracks,
        );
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
        catalog_track_artwork(
            provider.manifest(),
            provider.public_base_url(),
            &mut result.tracks,
        );
        Ok(result)
    }

    pub fn get_related(&self, plugin_id: &str, remote_id: &str) -> CoreResult<PluginRelated> {
        let provider = self
            .prepare_operation(plugin_id, PluginCapability::Search)?
            .into_provider()?;
        let mut result = provider.get_related(remote_id)?;
        let manifest = provider.manifest();
        let base_url = provider.public_base_url();
        catalog_track_artwork(manifest, base_url, &mut result.tracks);
        catalog_track_artwork(manifest, base_url, &mut result.other_versions);
        for album in &mut result.albums {
            catalog_artwork_for(manifest, base_url, &mut album.artwork_url);
        }
        for artist in &mut result.artists {
            catalog_artwork_for(manifest, base_url, &mut artist.artwork_url);
        }
        for playlist in &mut result.playlists {
            catalog_artwork_for(manifest, base_url, &mut playlist.artwork_url);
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
        self.resolve_stream_inner(plugin_id, remote_id, quality, false)
    }

    fn resolve_stream_inner(
        &self,
        plugin_id: &str,
        remote_id: &str,
        quality: Option<&str>,
        fresh: bool,
    ) -> CoreResult<ResolvedStream> {
        let provider = self
            .prepare_operation(plugin_id, PluginCapability::Stream)?
            .into_provider()?;
        let mut resolved = if fresh {
            provider.resolve_stream_fresh(remote_id, quality)?
        } else {
            provider.resolve_stream(remote_id, quality)?
        };
        resolved.loudness_db = resolved
            .loudness_db
            .filter(|value| value.is_finite())
            .map(|value| value.clamp(0.0, 24.0))
            .filter(|value| *value >= 0.01);
        resolved.duration_ms = resolved
            .duration_ms
            .filter(|value| *value > 0 && *value <= 7 * 24 * 60 * 60 * 1000);
        resolved.source = resolved.source.and_then(|source| {
            let cleaned = source.trim();
            (!cleaned.is_empty()
                && cleaned.chars().count() <= 120
                && !cleaned.chars().any(char::is_control))
            .then(|| cleaned.to_string())
        });
        Ok(resolved)
    }

    pub fn resolve_uri(
        &self,
        plugin_uri: &str,
        quality: Option<&str>,
    ) -> CoreResult<ResolvedStream> {
        self.resolve_playback_uri(plugin_uri, quality, false)
    }

    pub(crate) fn resolve_playback_uri(
        &self,
        plugin_uri: &str,
        quality: Option<&str>,
        fresh: bool,
    ) -> CoreResult<ResolvedStream> {
        let (plugin_id, remote_id) = parse_plugin_uri(plugin_uri).ok_or_else(|| {
            CoreError::InvalidArgument(format!("Invalid plugin URI '{plugin_uri}'"))
        })?;
        self.resolve_stream_inner(plugin_id, remote_id, quality, fresh)
    }

    pub fn get_auth_status(&self, plugin_id: &str) -> CoreResult<PluginAuthStatus> {
        let provider = self
            .prepare_operation(plugin_id, PluginCapability::Auth)?
            .into_provider()?;
        Ok(sanitize_auth_status(provider.get_auth_status()?))
    }

    /// Read one page from an authenticated account, without importing it.
    pub fn get_user_library_page(
        &self,
        plugin_id: &str,
        kind: PluginUserLibraryKind,
        page: u32,
    ) -> CoreResult<PluginUserLibraryPage> {
        self.check_capability(plugin_id, PluginCapability::Auth)?;
        let operation = self.prepare_operation(plugin_id, kind.capability())?;
        if !operation
            .manifest
            .capabilities
            .contains(&PluginCapability::Auth)
        {
            return Err(CoreError::Conflict(
                "Esta fuente no permite consultar una biblioteca de cuenta.".into(),
            ));
        }
        let provider = operation.into_provider()?;
        let status = provider.get_auth_status().map_err(|_| {
            CoreError::Conflict("No se pudo verificar la cuenta de esta fuente.".into())
        })?;
        // Require an explicit provider grant; a legacy state label alone is not proof.
        if !status.authenticated {
            return Err(CoreError::Conflict(
                "Conecta una cuenta en esta fuente para consultar su biblioteca.".into(),
            ));
        }
        if status.library_import_available != Some(true) {
            return Err(CoreError::Conflict(
                "Esta cuenta no ofrece acceso a su biblioteca en la fuente.".into(),
            ));
        }

        let manifest = provider.manifest();
        let base_url = provider.public_base_url();
        let unavailable = |_| {
            CoreError::Conflict("La fuente no pudo entregar esta página de la biblioteca.".into())
        };
        match kind {
            PluginUserLibraryKind::Playlists => {
                let mut result = provider.list_user_playlists(page).map_err(unavailable)?;
                for playlist in &mut result.playlists {
                    catalog_artwork_for(manifest, base_url, &mut playlist.artwork_url);
                }
                result.next_page = result.next_page.filter(|next| *next > page);
                Ok(PluginUserLibraryPage::Playlists(result))
            }
            PluginUserLibraryKind::Likes => {
                let mut result = provider.get_likes(page).map_err(unavailable)?;
                catalog_track_artwork(manifest, base_url, &mut result.tracks);
                result.next_page = result.next_page.filter(|next| *next > page);
                Ok(PluginUserLibraryPage::Likes(result))
            }
        }
    }

    pub fn begin_auth(&self, plugin_id: &str) -> CoreResult<PluginAuthStatus> {
        let _epoch = self.changing_artist_scope();
        let provider = self
            .prepare_operation(plugin_id, PluginCapability::Auth)?
            .into_provider()?;
        Ok(sanitize_auth_status(provider.begin_auth()?))
    }

    pub fn logout_auth(&self, plugin_id: &str) -> CoreResult<PluginAuthStatus> {
        let _epoch = self.changing_artist_scope();
        let provider = self
            .prepare_operation(plugin_id, PluginCapability::Auth)?
            .into_provider()?;
        Ok(sanitize_auth_status(provider.logout_auth()?))
    }

    /// Early rejection for callers scheduling asynchronous requests. The
    /// operation itself checks again before constructing a provider.
    pub fn check_capability(
        &self,
        plugin_id: &str,
        capability: PluginCapability,
    ) -> CoreResult<()> {
        self.authorize_operation(plugin_id, capability, false)
            .map(|_| ())
    }

    fn prepare_operation(
        &self,
        plugin_id: &str,
        capability: PluginCapability,
    ) -> CoreResult<AuthorizedPlugin> {
        self.authorize_operation(plugin_id, capability, true)
    }

    fn authorize_operation(
        &self,
        plugin_id: &str,
        capability: PluginCapability,
        start_stopped: bool,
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
                    | PluginCapability::ImportSubscriptions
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
        let internet = self.settings.internet().lease()?;
        if manifest.service.is_some() {
            let status = self
                .services
                .status(&manifest)
                .ok_or_else(|| CoreError::Internal("Estado del servicio no disponible".into()))?;
            match status.state {
                PluginServiceState::Running => {}
                PluginServiceState::Starting => {
                    return Err(CoreError::Conflict(
                        "El servicio externo se está iniciando. Inténtalo en unos segundos.".into(),
                    ));
                }
                PluginServiceState::NotInstalled => {
                    return Err(CoreError::Conflict(
                        "El servicio externo aún no está instalado. Pulsa Conectar en Fuentes."
                            .into(),
                    ));
                }
                PluginServiceState::Failed => {
                    return Err(CoreError::Conflict(status.error.unwrap_or_else(|| {
                        "El servicio externo se detuvo. Pulsa Reintentar en Fuentes.".into()
                    })));
                }
                PluginServiceState::Stopped => {
                    if start_stopped {
                        let config: HashMap<String, Value> = state
                            .as_ref()
                            .and_then(|s| serde_json::from_str(&s.config_json).ok())
                            .unwrap_or_default();
                        self.services
                            .start(&manifest, &config, &internet)
                            .map_err(|err| {
                                CoreError::Conflict(format!(
                                    "No se pudo iniciar el servicio externo: {err}"
                                ))
                            })?;
                    }
                }
            }
        }
        Ok(AuthorizedPlugin {
            dir,
            manifest,
            state,
            internet,
            token_root: self.plugins_dir.clone(),
        })
    }
}

fn sanitize_auth_status(mut status: PluginAuthStatus) -> PluginAuthStatus {
    // Keep the legacy connected label for presentation, not for a private read grant.
    if !status.authenticated && status.library_import_available == Some(true) {
        status.library_import_available = Some(false);
    }
    status.authenticated = status.authenticated || status.state.trim() == "connected";
    status.state = if status.authenticated {
        "connected".to_string()
    } else {
        match status.state.trim() {
            "pending" => "pending",
            "failed" => "failed",
            _ => "idle",
        }
        .to_string()
    };
    status.method = status.method.and_then(|method| {
        let cleaned = method
            .trim()
            .chars()
            .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'))
            .take(24)
            .collect::<String>()
            .to_ascii_lowercase();
        (!cleaned.is_empty()).then_some(cleaned)
    });
    status.verification_url = status.verification_url.and_then(|raw| {
        let url = reqwest::Url::parse(raw.trim()).ok()?;
        if url.scheme() != "https" || url.host_str().is_none_or(str::is_empty) {
            return None;
        }
        Some(url.into())
    });
    status.user_code = status.user_code.and_then(|code| {
        let cleaned = code.trim().to_string();
        (!cleaned.is_empty()
            && cleaned.chars().count() <= 48
            && !cleaned.chars().any(char::is_control))
        .then_some(cleaned)
    });
    status.error = status.error.and_then(|message| {
        let cleaned = message.trim();
        (!cleaned.is_empty()).then(|| cleaned.chars().take(500).collect::<String>())
    });
    status
}

/// The manifest and state inspected for this one operation. No runtime or
/// network request exists until the caller explicitly consumes this snapshot.
struct AuthorizedPlugin {
    dir: PathBuf,
    manifest: PluginManifest,
    state: Option<PluginStateRow>,
    internet: crate::network::InternetLease,
    token_root: PathBuf,
}

impl AuthorizedPlugin {
    fn configured_base_url(&self) -> Option<String> {
        if self.manifest.runtime != PluginRuntimeKind::Http {
            return None;
        }
        let config: HashMap<String, Value> = self
            .state
            .as_ref()
            .and_then(|state| serde_json::from_str(&state.config_json).ok())
            .unwrap_or_default();
        config
            .get("baseUrl")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToOwned::to_owned)
    }

    fn into_provider(self) -> CoreResult<Box<dyn PluginProvider>> {
        let Self {
            dir,
            manifest,
            state,
            internet,
            token_root,
        } = self;
        let config: HashMap<String, Value> = state
            .as_ref()
            .and_then(|s| serde_json::from_str(&s.config_json).ok())
            .unwrap_or_default();
        let provider: Box<dyn PluginProvider> = match manifest.runtime {
            PluginRuntimeKind::Js => Box::new(
                runtime_js::JsPluginProvider::new(dir, manifest, config)?.with_internet(internet),
            ),
            PluginRuntimeKind::Http => Box::new(
                runtime_http::HttpPluginAdapter::new(manifest, config)?
                    .with_token_root(token_root)
                    .with_internet(internet),
            ),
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

fn publish_directory_snapshot(
    snapshot: &install_preview::DirectorySnapshot,
    plugins_dir: &Path,
    id: &str,
) -> CoreResult<()> {
    let seq = COPY_STAGING_COUNTER.fetch_add(1, Ordering::Relaxed);
    let staging = plugins_dir.join(format!(".staging-{id}-{}-{seq}", std::process::id()));
    if staging.exists() {
        let _ = fs::remove_dir_all(&staging);
    }
    let write_result = (|| -> CoreResult<()> {
        fs::create_dir_all(&staging)?;
        for directory in &snapshot.directories {
            fs::create_dir_all(staging.join(directory))?;
        }
        for (relative, bytes) in &snapshot.files {
            let target = staging.join(relative);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&target, bytes)?;
        }
        Ok(())
    })();
    if let Err(err) = write_result {
        let _ = fs::remove_dir_all(&staging);
        return Err(err);
    }
    let dest = plugins_dir.join(id);
    let backup = plugins_dir.join(format!(".backup-{id}-{}-{seq}", std::process::id()));
    if backup.exists() {
        let _ = fs::remove_dir_all(&backup);
    }
    let had_dest = dest.exists();
    if had_dest {
        if let Err(err) = fs::rename(&dest, &backup) {
            let _ = fs::remove_dir_all(&staging);
            return Err(err.into());
        }
    }
    if let Err(err) = fs::rename(&staging, &dest) {
        if had_dest && backup.exists() {
            let _ = fs::rename(&backup, &dest);
        }
        let _ = fs::remove_dir_all(&staging);
        return Err(err.into());
    }
    if backup.exists() {
        let _ = fs::remove_dir_all(&backup);
    }
    Ok(())
}

fn read_local_package(path: &Path) -> CoreResult<Vec<u8>> {
    if fs::metadata(path)?.len() > MAX_LOCAL_PACKAGE_BYTES {
        return Err(CoreError::InvalidArgument(
            "El paquete del plugin supera el límite de 20 MiB".into(),
        ));
    }
    let file = fs::File::open(path)?;
    let mut bytes = Vec::new();
    file.take(MAX_LOCAL_PACKAGE_BYTES.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_LOCAL_PACKAGE_BYTES {
        return Err(CoreError::InvalidArgument(
            "El paquete del plugin supera el límite de 20 MiB".into(),
        ));
    }
    Ok(bytes)
}

fn content_changed_since_preview() -> CoreError {
    CoreError::Conflict(
        "El contenido del plugin cambió después de la vista previa; vuelve a revisarlo antes de instalar"
            .into(),
    )
}

fn raw_config_json(db: &Database, plugin_id: &str) -> CoreResult<String> {
    Ok(db
        .get_plugin_state(plugin_id)
        .map_err(CoreError::from)?
        .map(|state| state.config_json)
        .unwrap_or_else(|| "{}".to_string()))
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

fn plugin_http_timeout(loopback: bool) -> Duration {
    Duration::from_secs(if loopback { 30 } else { 15 })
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
            .timeout(plugin_http_timeout(loopback))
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
    let artist = artist_work::transport_scope();
    rt.handle().spawn(async move {
        let result = match artist {
            Some(current) => artist_work::while_current(&current, fut)
                .await
                .and_then(|r| r),
            None => fut.await,
        };
        let _ = tx.send(result);
    });
    rx.recv()
        .map_err(|_| CoreError::Internal("Plugin worker cancelled unexpectedly".into()))?
}

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::{spawn_test_server, MockServer};
