//! Android UniFFI bridge over `ciacco-core`.
//!
//! The Kotlin shell owns Android lifecycle, permissions, Media3, CameraX and
//! notifications; this crate only translates its commands into `ciacco-core`
//! calls and serializes the returned DTOs as JSON (the same frozen contracts
//! used by the desktop bridge and the CLI).

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use ciacco_core::contracts::QueueItem;
use ciacco_core::db::{Database, PluginTrackMapRow, PluginTrackReaction};
use ciacco_core::integrations::accent::{generate_theme_ramp, ThemeRamp};
use ciacco_core::models::{AppSettings, EqSettings, SavedArtist, Track};
use ciacco_core::plugins::{
    PluginCapability, PluginUserLibraryKind, RegistryEntry, RegistryRefresh,
};
use ciacco_core::sync::{client as sync_client, discovery, pairing_store};
use ciacco_core::{
    AppPaths, CiaccoCore, CoreBootConfig, CoreEvent, EventSink, PlayerCommand, SettingsPatch,
};
use serde::{Deserialize, Serialize};

#[cfg(target_os = "android")]
mod android_context;

uniffi::setup_scaffolding!();

#[cfg(target_os = "android")]
fn playback_log(stage: &'static str, elapsed_ms: u64) {
    use std::ffi::{c_char, c_int, CString};
    #[link(name = "log")]
    extern "C" {
        fn __android_log_write(priority: c_int, tag: *const c_char, text: *const c_char) -> c_int;
    }
    // Only fixed core stage names and a numeric duration are passed to logcat.
    if let Ok(text) = CString::new(format!("stage={stage} elapsed_ms={elapsed_ms}")) {
        // SAFETY: both strings are NUL-terminated and live for the call.
        unsafe { __android_log_write(4, c"CiaccoPlayTiming".as_ptr(), text.as_ptr()) };
    }
}

fn finish_remote_request(
    request: ciacco_core::player::PluginPlayRequest,
    started: Option<std::time::Instant>,
) -> ciacco_core::CoreResult<ciacco_core::PlayerSnapshot> {
    ciacco_core::playback_timing::mark(started, "ffi_remote_open_begin");
    let result = request.finish();
    ciacco_core::playback_timing::mark(started, "ffi_remote_open_returned");
    result
}

#[uniffi::export]
pub fn core_version() -> String {
    ciacco_core::core_version().to_string()
}

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum FfiError {
    // `reason`, not `message`: UniFFI would generate a `message` property that
    // shadows Throwable.message and fails to compile.
    #[error("{reason}")]
    Message { reason: String },
}

#[uniffi::export(callback_interface)]
pub trait AndroidEventSink: Send + Sync {
    fn on_event(&self, event_json: String);
}

struct EventSinkAdapter {
    sink: Arc<dyn AndroidEventSink>,
}

impl EventSink for EventSinkAdapter {
    fn emit(&self, event: CoreEvent) {
        if let Ok(json) = serde_json::to_string(&event) {
            self.sink.on_event(json);
        } else if let CoreEvent::MediaControlAction(action) = event {
            self.sink.on_event(
                serde_json::json!({ "event": "media_control_action", "action": action })
                    .to_string(),
            );
        }
    }
}

#[derive(Serialize)]
struct SearchTracksPage<'a> {
    total: usize,
    offset: usize,
    tracks: Vec<&'a Track>,
}

/// Live queue projection with session-only and radio auto-added markers.
#[derive(Serialize)]
struct AndroidQueueRow<'a> {
    #[serde(flatten)]
    item: &'a QueueItem,
    #[serde(rename = "sessionOnly", skip_serializing_if = "Option::is_none")]
    session_only: Option<bool>,
    #[serde(rename = "autoAdded", skip_serializing_if = "Option::is_none")]
    auto_added: Option<bool>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CoverThemePayload {
    accent: String,
    secondary: Option<String>,
    tertiary: Option<String>,
    ramp: ThemeRamp,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct UnifiedQueueRow {
    #[serde(default)]
    local: bool,
    #[serde(default)]
    track_id: i64,
    #[serde(default)]
    plugin_id: String,
    #[serde(default)]
    remote_id: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    artists: Vec<String>,
    #[serde(default)]
    album: String,
    #[serde(default)]
    duration_ms: i64,
    #[serde(default)]
    artwork_url: Option<String>,
    #[serde(default)]
    mime_type: Option<String>,
    #[serde(default)]
    bitrate: Option<u32>,
    #[serde(default)]
    lossless: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RemotePlaylistMetadata {
    remote_id: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    artists: Vec<String>,
    #[serde(default)]
    album: String,
    #[serde(default)]
    duration_ms: u64,
}

fn to_ffi_err(err: impl std::fmt::Display) -> FfiError {
    FfiError::Message {
        reason: err.to_string(),
    }
}

fn to_json<T: Serialize + ?Sized>(value: &T) -> Result<String, FfiError> {
    serde_json::to_string(value).map_err(to_ffi_err)
}

fn playlist_display_text(text: &str) -> String {
    text.split_whitespace()
        .filter(|word| !word.contains("://"))
        .take(100)
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|c| !c.is_control())
        .take(240)
        .collect()
}

fn safe_playlist_remote_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 1024
        && id.trim() == id
        && !id.contains("://")
        && !id.contains(['?', '#', '&', '=', '%'])
        && !id.contains(char::from(92))
        && !id.chars().any(char::is_control)
}

fn recommendation_target(kind: &str, provider: &str, target: &str) -> Option<String> {
    if target.trim().is_empty() || target.len() > 32768 || provider.len() > 256 {
        return None;
    }
    match kind {
        "track" if provider.is_empty() && !target.contains("://") => Some(target.to_owned()),
        "artist" if provider.is_empty() => Some(target.trim().to_lowercase()),
        "artist" => Some(target.to_owned()),
        _ => None,
    }
}

fn validate_plugin_reaction_reference(
    core: &CiaccoCore,
    plugin_id: &str,
    remote_id: &str,
) -> Result<(), FfiError> {
    if !safe_playlist_remote_id(remote_id) || remote_id.len() > 512 {
        return Err(to_ffi_err("Identificador de pista no válido."));
    }
    let manifest = core
        .plugins
        .get_plugin(plugin_id)
        .map_err(|_| to_ffi_err("La fuente no está instalada."))?
        .manifest;
    if manifest.session_only || !manifest.capabilities.contains(&PluginCapability::Stream) {
        return Err(to_ffi_err("Esta fuente no admite reacciones locales."));
    }
    Ok(())
}

fn plugin_reaction_wire(reaction: PluginTrackReaction) -> &'static str {
    match reaction {
        PluginTrackReaction::Like => "like",
        PluginTrackReaction::Dislike => "dislike",
        PluginTrackReaction::None => "none",
    }
}

fn android_queue_rows<'a>(core: &CiaccoCore, queue: &'a [QueueItem]) -> Vec<AndroidQueueRow<'a>> {
    let sources = core.plugins.session_only_sources();
    let radio_entries = core.player.queue_radio_entries();
    queue
        .iter()
        .map(|item| AndroidQueueRow {
            item,
            session_only: ciacco_core::plugins::is_session_only_uri(&item.path, &sources)
                .then_some(true),
            auto_added: radio_entries.contains(&item.entry_id).then_some(true),
        })
        .collect()
}

fn sanitize_plugin_artwork(
    core: &CiaccoCore,
    plugin_id: &str,
    artwork_url: Option<&str>,
) -> Option<String> {
    let raw = artwork_url
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)?;
    let info = core.plugins.get_plugin(plugin_id).ok()?;
    if !info.enabled {
        return None;
    }
    let configured_base_url = info.config.get("baseUrl").and_then(|v| v.as_str());
    ciacco_core::plugins::public_catalog_artwork_for(&info.manifest, configured_base_url, Some(raw))
}

fn plugin_track_to_model(
    core: &CiaccoCore,
    plugin_id: &str,
    meta: ciacco_core::plugins::PluginTrack,
) -> Result<Track, FfiError> {
    let remote = meta.remote_id.trim();
    if remote.is_empty() {
        return Err(to_ffi_err("remoteId cannot be empty"));
    }
    let uri = ciacco_core::plugins::format_plugin_uri(plugin_id, remote);
    let artwork_url = sanitize_plugin_artwork(core, plugin_id, meta.artwork_url.as_deref());
    Ok(Track {
        id: 0,
        path: uri,
        file_name: remote.to_string(),
        title: if meta.title.trim().is_empty() {
            remote.to_string()
        } else {
            meta.title.trim().to_string()
        },
        artists: meta.artists,
        album_title: meta.album.trim().to_string(),
        duration_ms: meta.duration_ms,
        artwork_url,
        mime_type: meta.mime_type.unwrap_or_default(),
        bit_rate: meta.bitrate.unwrap_or(0),
        lossless: meta.lossless.unwrap_or(false),
        ..Track::default()
    })
}

fn unified_queue_tracks(
    core: &CiaccoCore,
    rows_json: &str,
) -> Result<(Vec<Track>, Vec<bool>), FfiError> {
    if rows_json.len() > 4 * 1024 * 1024 {
        return Err(to_ffi_err("La lista supera el tamaño admitido"));
    }
    let rows: Vec<UnifiedQueueRow> = serde_json::from_str(rows_json)
        .map_err(|_| to_ffi_err("La lista de pistas no es válida"))?;
    if rows.is_empty() {
        return Err(to_ffi_err("No hay pistas que reproducir"));
    }
    if rows.len() > ciacco_core::player::queue::MAX_STORED_QUEUE {
        return Err(to_ffi_err("No se puede iniciar esa posición de la lista"));
    }

    let mut tracks = Vec::with_capacity(rows.len());
    let mut remote_flags = Vec::with_capacity(rows.len());
    for row in rows {
        if row.local {
            if row.track_id <= 0 {
                return Err(to_ffi_err("La pista local no es válida"));
            }
            let track = core
                .db
                .get_track_by_id(row.track_id)
                .map_err(to_ffi_err)?
                .ok_or_else(|| to_ffi_err("La pista local ya no existe en la biblioteca"))?;
            tracks.push(track);
            remote_flags.push(false);
            continue;
        }
        let plugin_id = row.plugin_id.trim();
        ciacco_core::plugins::validate_plugin_id(plugin_id).map_err(to_ffi_err)?;
        let remote_id = row.remote_id.trim();
        if remote_id.is_empty() || remote_id.len() > 512 || remote_id.chars().any(char::is_control)
        {
            return Err(to_ffi_err("Identificador remoto de pista inválido"));
        }
        let title = row.title.trim();
        let meta = ciacco_core::plugins::PluginTrack {
            remote_id: remote_id.to_string(),
            title: if title.is_empty() {
                remote_id.to_string()
            } else {
                title.chars().take(512).collect()
            },
            artists: row
                .artists
                .into_iter()
                .take(16)
                .map(|artist| artist.trim().chars().take(256).collect::<String>())
                .filter(|artist| !artist.is_empty())
                .collect(),
            album: row.album.trim().chars().take(512).collect(),
            duration_ms: u64::try_from(row.duration_ms.max(0)).unwrap_or(0),
            artwork_url: row
                .artwork_url
                .and_then(|url| (!url.trim().is_empty()).then(|| url.trim().to_string())),
            mime_type: row
                .mime_type
                .and_then(|mime| (!mime.trim().is_empty()).then(|| mime.trim().to_string())),
            bitrate: row.bitrate,
            lossless: row.lossless,
        };
        tracks.push(plugin_track_to_model(core, plugin_id, meta)?);
        remote_flags.push(true);
    }
    Ok((tracks, remote_flags))
}

fn cache_playlist_row(
    core: &CiaccoCore,
    uri: &str,
    title: &str,
    artist: &str,
    album: &str,
    duration_ms: u64,
) -> Result<(), ciacco_core::db::DbError> {
    core.db.cache_playlist_remote_track(&PluginTrackMapRow {
        plugin_uri: uri.to_owned(),
        local_track_id: None,
        title: playlist_display_text(title),
        artist: playlist_display_text(artist),
        album: playlist_display_text(album),
        duration_ms: duration_ms.min(24 * 60 * 60 * 1000),
        artwork_url: None,
        mime_type: String::new(),
        bitrate: 0,
        lossless: false,
        updated_at: 0,
    })
}

fn filter_remote_tracks(
    core: &CiaccoCore,
    tracks: &mut Vec<ciacco_core::models::RemoteLibraryTrack>,
) {
    let sources = core.plugins.session_only_sources();
    if !sources.is_empty() {
        tracks.retain(|row| !ciacco_core::plugins::is_session_only_uri(&row.plugin_uri, &sources));
    }
}

fn tracks_from_ids(db: &Database, track_ids: &[i64]) -> Result<Vec<Track>, FfiError> {
    let mut tracks = Vec::with_capacity(track_ids.len());
    for id in track_ids {
        let track = db
            .get_track_by_id(*id)
            .map_err(to_ffi_err)?
            .ok_or_else(|| to_ffi_err(format!("No track with id {id}")))?;
        tracks.push(track);
    }
    Ok(tracks)
}

fn tracks_from_paths(db: &Database, paths: &[String]) -> Result<Vec<Track>, FfiError> {
    let mut tracks = Vec::with_capacity(paths.len());
    for path in paths {
        if let Some(track) = db.get_track_by_path(path).map_err(to_ffi_err)? {
            tracks.push(track);
        }
    }
    Ok(tracks)
}

fn build_plugin_track_model(
    remote_id: &str,
    title: &str,
    artist: &str,
    album: &str,
    duration_ms: i64,
    artwork_url: Option<&str>,
) -> ciacco_core::plugins::PluginTrack {
    let remote = remote_id.trim();
    let clean_title = title.trim();
    let artists: Vec<String> = artist
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    ciacco_core::plugins::PluginTrack {
        remote_id: remote.to_string(),
        title: if clean_title.is_empty() {
            remote.to_string()
        } else {
            clean_title.to_string()
        },
        artists,
        album: album.trim().to_string(),
        duration_ms: u64::try_from(duration_ms.max(0)).unwrap_or(0),
        artwork_url: artwork_url
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        ..Default::default()
    }
}

// Android-only selection travels through the existing JSON endpoint. All other
// commands keep the shared transport contract and generated UniFFI signatures.
#[derive(serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum AndroidCommand {
    PlayQueueIndex {
        index: usize,
        entry_id: String,
    },
    MoveQueueIndex {
        from: usize,
        to: usize,
        entry_id: String,
        target_entry_id: String,
    },
    RemoveQueueIndex {
        index: usize,
        entry_id: String,
    },
    #[serde(untagged)]
    Transport(PlayerCommand),
}

#[derive(uniffi::Object)]
pub struct FederatedSearchHandle {
    search: ciacco_core::plugins::federated_search::FederatedSearch,
}

#[uniffi::export]
impl FederatedSearchHandle {
    pub fn snapshot_json(&self) -> Result<String, FfiError> {
        to_json(&self.search.snapshot())
    }

    pub fn cancel(&self) {
        self.search.cancel();
    }
}

#[derive(uniffi::Object)]
pub struct HybridArtistHandle {
    browse: Arc<ciacco_core::plugins::hybrid_detail::HybridArtistBrowse>,
}

#[uniffi::export]
impl HybridArtistHandle {
    pub fn snapshot_json(&self, revision: u64) -> Result<Option<String>, FfiError> {
        self.browse
            .snapshot_after(revision)
            .map_err(to_ffi_err)?
            .map(|snapshot| to_json(&snapshot))
            .transpose()
    }
    pub fn load_more(&self, provider_id: String) -> Result<(), FfiError> {
        self.browse.load_more(&provider_id).map_err(to_ffi_err)
    }
    pub fn cancel(&self) {
        self.browse.cancel();
    }
}

impl Drop for HybridArtistHandle {
    fn drop(&mut self) {
        self.browse.cancel();
    }
}

#[derive(uniffi::Object)]
pub struct HybridAlbumHandle {
    browse: Arc<ciacco_core::plugins::hybrid_detail::HybridAlbumBrowse>,
}

#[uniffi::export]
impl HybridAlbumHandle {
    pub fn snapshot_json(&self) -> Result<Option<String>, FfiError> {
        self.browse
            .snapshot()
            .map_err(to_ffi_err)?
            .map(|detail| to_json(detail.as_ref()))
            .transpose()
    }
    pub fn cancel(&self) {
        self.browse.cancel();
    }
}

impl Drop for HybridAlbumHandle {
    fn drop(&mut self) {
        self.browse.cancel();
    }
}

#[derive(uniffi::Object)]
pub struct CoreHandle {
    core: Arc<CiaccoCore>,
    queue_changes: std::sync::Mutex<()>,
}

impl CoreHandle {
    // Checking a row's identity and selecting its index are separate calls into
    // the core. Do not let another Android writer replace or reorder it between them.
    fn lock_queue_changes(&self) -> std::sync::MutexGuard<'_, ()> {
        self.queue_changes.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[uniffi::export]
impl CoreHandle {
    #[uniffi::constructor]
    pub fn boot(
        app_data: String,
        cache: String,
        playlists: String,
        logs: String,
        enable_audio: bool,
        sink: Box<dyn AndroidEventSink>,
    ) -> Result<Arc<Self>, FfiError> {
        #[cfg(target_os = "android")]
        if enable_audio && !android_context::ready() {
            return Err(to_ffi_err("Android audio context was not initialized"));
        }

        #[cfg(target_os = "android")]
        ciacco_core::playback_timing::install_sink(playback_log);

        let paths = AppPaths {
            app_data: PathBuf::from(app_data),
            cache: PathBuf::from(cache),
            playlists: PathBuf::from(playlists),
            logs: PathBuf::from(logs),
        };
        let bridge: Arc<dyn EventSink> = Arc::new(EventSinkAdapter {
            sink: Arc::from(sink),
        });
        let core = CiaccoCore::boot(
            paths,
            CoreBootConfig {
                enable_audio,
                enable_agent_api: false,
                enable_sync: false,
            },
            bridge,
        )
        .map_err(to_ffi_err)?;
        Ok(Arc::new(Self {
            core,
            queue_changes: std::sync::Mutex::new(()),
        }))
    }

    pub fn shutdown(&self) {
        self.core.shutdown();
    }

    // --- Player / transport -------------------------------------------------

    pub fn dispatch_command_json(&self, command_json: String) -> Result<String, FfiError> {
        let started = ciacco_core::playback_timing::start();
        let cmd: AndroidCommand = serde_json::from_str(&command_json).map_err(to_ffi_err)?;
        let edit = self.lock_queue_changes();
        let snapshot = match cmd {
            AndroidCommand::Transport(cmd) => {
                let request = match &cmd {
                    PlayerCommand::Next => self.core.player.begin_plugin_next(),
                    PlayerCommand::Previous => self.core.player.begin_plugin_previous(),
                    _ => Ok(None),
                }
                .map_err(to_ffi_err)?;
                if let Some(request) = request {
                    // The core captures generation + occurrence at begin and
                    // revalidates at commit. Do not serialize every Android
                    // transport command behind provider/network I/O.
                    drop(edit);
                    finish_remote_request(request, started)
                } else {
                    self.core.dispatch(cmd)
                }
            }
            AndroidCommand::PlayQueueIndex { index, entry_id } => {
                let queue = self.core.player.queue();
                let Some(row) = queue.get(index) else {
                    return Err(to_ffi_err("La cola cambió. Vuelve a elegir la pista."));
                };
                if entry_id.is_empty() || row.entry_id != entry_id {
                    return Err(to_ffi_err("La cola cambió. Vuelve a elegir la pista."));
                }
                if ciacco_core::plugins::parse_plugin_uri(&row.path).is_some() {
                    let request = self
                        .core
                        .player
                        .begin_plugin_queue_index(index, &entry_id)
                        .map_err(to_ffi_err)?;
                    drop(edit);
                    finish_remote_request(request, started).map_err(to_ffi_err)?;
                    Ok(self.core.snapshot())
                } else {
                    self.core.player.play_queue_entry(index, &entry_id)
                }
            }
            AndroidCommand::MoveQueueIndex {
                from,
                to,
                entry_id,
                target_entry_id,
            } => self
                .core
                .player
                .move_queue_entries(from, &entry_id, to, &target_entry_id),
            AndroidCommand::RemoveQueueIndex { index, entry_id } => {
                self.core.player.remove_queue_entry(index, &entry_id)
            }
        }
        .map_err(to_ffi_err)?;
        to_json(&snapshot)
    }

    pub fn player_snapshot_json(&self) -> Result<String, FfiError> {
        to_json(&self.core.snapshot())
    }

    pub fn progress_json(&self) -> Result<String, FfiError> {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct AndroidProgress {
            #[serde(flatten)]
            progress: ciacco_core::models::PlaybackProgress,
            #[serde(skip_serializing_if = "Option::is_none")]
            queue_entry_id: Option<String>,
        }
        let (progress, queue_entry_id) = self
            .core
            .player
            .progress_with_queue_entry()
            .map_err(to_ffi_err)?;
        to_json(&AndroidProgress {
            progress,
            queue_entry_id,
        })
    }

    /// Replaces the queue with the given library tracks and starts at `start_index`.
    pub fn play_tracks(&self, track_ids: Vec<i64>, start_index: u32) -> Result<String, FfiError> {
        let tracks = tracks_from_ids(&self.core.db, &track_ids)?;
        let _edit = self.lock_queue_changes();
        let snapshot = self
            .core
            .player
            .play_queue(tracks, start_index as usize)
            .map_err(to_ffi_err)?;
        to_json(&snapshot)
    }

    pub fn enqueue_tracks(&self, track_ids: Vec<i64>) -> Result<String, FfiError> {
        let tracks = tracks_from_ids(&self.core.db, &track_ids)?;
        let _edit = self.lock_queue_changes();
        let snapshot = self.core.player.enqueue(tracks).map_err(to_ffi_err)?;
        to_json(&snapshot)
    }

    /// Plays every existing track of one managed `.m3u8` playlist, in file order.
    pub fn play_playlist(&self, playlist_path: String) -> Result<String, FfiError> {
        let entries = self
            .core
            .db
            .get_playlist_entries(&playlist_path)
            .map_err(to_ffi_err)?;
        let tracks = tracks_from_paths(&self.core.db, &entries)?;
        if tracks.is_empty() {
            return Err(to_ffi_err("Playlist has no playable tracks"));
        }
        let _edit = self.lock_queue_changes();
        let snapshot = self.core.player.play_queue(tracks, 0).map_err(to_ffi_err)?;
        to_json(&snapshot)
    }

    /// Starts a single local track as a radio station with infinite continuation.
    pub fn play_local_station(
        &self,
        track_id: i64,
        candidate_ids: Vec<i64>,
    ) -> Result<String, FfiError> {
        if candidate_ids.len() >= ciacco_core::player::LOCAL_STATION_LIMIT {
            return Err(to_ffi_err("Demasiadas pistas para la cola local"));
        }
        let track = self
            .core
            .db
            .get_track_by_id(track_id)
            .map_err(to_ffi_err)?
            .ok_or_else(|| to_ffi_err("La pista seleccionada ya no existe"))?;
        let pool = candidate_ids
            .into_iter()
            .filter_map(|id| self.core.db.get_track_by_id(id).ok().flatten())
            .collect();
        let _edit = self.lock_queue_changes();
        let snapshot = self
            .core
            .player
            .play_local_station(track, pool)
            .map_err(to_ffi_err)?;
        to_json(&snapshot)
    }

    /// Plays a browsed local context row while extending the tail via infinite queue.
    pub fn play_local_context(
        &self,
        track_ids: Vec<i64>,
        start_index: u32,
        candidate_ids: Vec<i64>,
    ) -> Result<String, FfiError> {
        if candidate_ids.len() >= ciacco_core::player::LOCAL_STATION_LIMIT {
            return Err(to_ffi_err("Demasiadas pistas para la cola local"));
        }
        let tracks = tracks_from_ids(&self.core.db, &track_ids)?;
        let pool = candidate_ids
            .into_iter()
            .filter_map(|id| self.core.db.get_track_by_id(id).ok().flatten())
            .collect();
        let _edit = self.lock_queue_changes();
        let snapshot = self
            .core
            .player
            .play_local_station_from_row(tracks, start_index as usize, pool)
            .map_err(to_ffi_err)?;
        to_json(&snapshot)
    }

    pub fn queue_json(&self) -> Result<String, FfiError> {
        let queue = self.core.player.queue();
        to_json(&android_queue_rows(&self.core, &queue))
    }

    pub fn move_in_queue(&self, from: u32, to: u32) -> Result<String, FfiError> {
        let _edit = self.lock_queue_changes();
        let snapshot = self
            .core
            .player
            .move_in_queue(from as usize, to as usize)
            .map_err(to_ffi_err)?;
        to_json(&snapshot)
    }

    pub fn remove_from_queue(&self, index: u32) -> Result<String, FfiError> {
        let _edit = self.lock_queue_changes();
        let snapshot = self
            .core
            .player
            .remove_from_queue(index as usize)
            .map_err(to_ffi_err)?;
        to_json(&snapshot)
    }

    pub fn clear_queue(&self) -> Result<String, FfiError> {
        let _edit = self.lock_queue_changes();
        let snapshot = self.core.player.clear_queue().map_err(to_ffi_err)?;
        to_json(&snapshot)
    }

    pub fn clear_queue_except_current(&self) -> Result<String, FfiError> {
        let _edit = self.lock_queue_changes();
        let (snapshot, _queue) = self
            .core
            .player
            .clear_queue_except_current()
            .map_err(to_ffi_err)?;
        to_json(&snapshot)
    }

    pub fn save_queue_playlist_json(&self, name: String) -> Result<String, FfiError> {
        let queue = self.core.player.queue();
        let mut seen = HashSet::new();
        let paths: Vec<_> = queue
            .iter()
            .map(|row| row.path.as_str())
            .filter(|path| !path.is_empty() && seen.insert(*path))
            .map(str::to_owned)
            .collect();
        if paths.is_empty() {
            return Err(to_ffi_err("No hay canciones en la cola para guardar."));
        }
        let session_only = self.core.plugins.session_only_sources();
        if paths
            .iter()
            .any(|path| ciacco_core::plugins::is_session_only_uri(path, &session_only))
        {
            return Err(to_ffi_err(
                "La cola incluye pistas de una fuente que solo funciona durante la sesión.",
            ));
        }
        if paths.iter().any(|path| {
            path.as_str() != path.trim()
                || path.starts_with('#')
                || path.contains(['\n', '\r', '\0'])
        }) {
            return Err(to_ffi_err(
                "La cola contiene una ruta que no se puede guardar en una lista M3U.",
            ));
        }
        if paths.iter().any(|path| {
            path.starts_with("plugin://")
                && ciacco_core::plugins::parse_plugin_uri(path)
                    .is_none_or(|(_, id)| !safe_playlist_remote_id(id))
        }) {
            return Err(to_ffi_err(
                "La cola incluye una referencia de plugin que no se puede guardar.",
            ));
        }
        let playlist = self
            .core
            .db
            .create_custom_playlist(&name, &paths, None)
            .map_err(to_ffi_err)?;
        let mut cached = HashSet::new();
        for row in &queue {
            if ciacco_core::plugins::parse_plugin_uri(&row.path)
                .is_some_and(|(_, id)| safe_playlist_remote_id(id))
                && cached.insert(row.path.as_str())
            {
                let _ = cache_playlist_row(
                    &self.core,
                    &row.path,
                    &row.title,
                    &row.artist,
                    &row.album,
                    row.duration_ms,
                );
            }
        }
        self.core.sink.emit(CoreEvent::LibraryUpdated);
        to_json(&playlist)
    }

    /// Plays a mixed queue of local library tracks and plugin tracks.
    pub fn unified_play_queue(
        &self,
        rows_json: String,
        start_index: u32,
    ) -> Result<String, FfiError> {
        let started = ciacco_core::playback_timing::start();
        let (tracks, remote_flags) = unified_queue_tracks(&self.core, &rows_json)?;
        let start = start_index as usize;
        if start >= tracks.len() {
            return Err(to_ffi_err("No se puede iniciar esa posición de la lista"));
        }
        let edit = self.lock_queue_changes();
        let snapshot = if remote_flags[start] {
            let request = self
                .core
                .player
                .begin_plugin_queue(tracks, start)
                .map_err(to_ffi_err)?;
            drop(edit);
            finish_remote_request(request, started).map_err(to_ffi_err)?;
            self.core.snapshot()
        } else {
            self.core
                .player
                .play_queue(tracks, start)
                .map_err(to_ffi_err)?
        };
        to_json(&snapshot)
    }

    /// Appends a mixed list of local and plugin rows to the queue.
    pub fn unified_enqueue(&self, rows_json: String) -> Result<String, FfiError> {
        let started = ciacco_core::playback_timing::start();
        let (tracks, remote_flags) = unified_queue_tracks(&self.core, &rows_json)?;
        let edit = self.lock_queue_changes();
        let queue_empty = self.core.player.snapshot().queue_len == 0;
        let snapshot = if queue_empty && remote_flags.first().copied().unwrap_or(false) {
            let request = self
                .core
                .player
                .begin_plugin_queue(tracks, 0)
                .map_err(to_ffi_err)?;
            drop(edit);
            finish_remote_request(request, started).map_err(to_ffi_err)?;
            self.core.snapshot()
        } else {
            self.core.player.enqueue(tracks).map_err(to_ffi_err)?
        };
        to_json(&snapshot)
    }

    /// Stops per-sample level analysis when no visual effect consumes it.
    pub fn set_meters_enabled(&self, enabled: bool) {
        self.core.audio.set_meter_enabled(enabled);
    }

    // --- Settings -----------------------------------------------------------

    pub fn patch_settings_json(&self, patch_json: String) -> Result<String, FfiError> {
        let patch: SettingsPatch = serde_json::from_str(&patch_json).map_err(to_ffi_err)?;
        let settings = self.core.patch_settings(patch).map_err(to_ffi_err)?;
        to_json(&settings)
    }

    pub fn settings_json(&self) -> Result<String, FfiError> {
        to_json(&self.core.settings.get())
    }

    /// Full-document settings update for fields the mobile shell edits outside
    /// `SettingsPatch` (lyrics/artist toggles, sync port, onboarding version).
    pub fn replace_settings_json(&self, settings_json: String) -> Result<String, FfiError> {
        let settings: AppSettings = serde_json::from_str(&settings_json).map_err(to_ffi_err)?;
        let saved = self.core.settings.replace(settings).map_err(to_ffi_err)?;
        self.core.player.sync_settings();
        to_json(&saved)
    }

    pub fn set_equalizer_json(&self, eq_json: String) -> Result<String, FfiError> {
        let equalizer: EqSettings = serde_json::from_str(&eq_json).map_err(to_ffi_err)?;
        let settings = self
            .core
            .patch_settings(SettingsPatch {
                equalizer: Some(equalizer),
                ..Default::default()
            })
            .map_err(to_ffi_err)?;
        to_json(&settings)
    }

    pub fn list_output_devices_json(&self) -> Result<String, FfiError> {
        to_json(&ciacco_core::audio::list_output_devices())
    }

    // --- Library ------------------------------------------------------------

    pub fn library_snapshot_json(&self) -> Result<String, FfiError> {
        let snapshot = self.core.db.get_library_snapshot().map_err(to_ffi_err)?;
        to_json(&snapshot)
    }

    pub fn search_tracks_json(
        &self,
        query: String,
        limit: u32,
        offset: u32,
    ) -> Result<String, FfiError> {
        let tracks = self.core.db.search_tracks(&query).map_err(to_ffi_err)?;
        let offset = offset as usize;
        let page = SearchTracksPage {
            total: tracks.len(),
            offset,
            tracks: tracks.iter().skip(offset).take(limit as usize).collect(),
        };
        to_json(&page)
    }

    pub fn add_folder(&self, path: String) -> Result<String, FfiError> {
        let folder = self.core.db.add_folder(&path).map_err(to_ffi_err)?;
        self.core.sink.emit(CoreEvent::LibraryUpdated);
        to_json(&folder)
    }

    pub fn remove_folder(&self, folder_id: i64) -> Result<(), FfiError> {
        self.core.db.remove_folder(folder_id).map_err(to_ffi_err)?;
        self.core.sink.emit(CoreEvent::LibraryUpdated);
        Ok(())
    }

    pub fn scan_library(&self) -> Result<u32, FfiError> {
        let count = self
            .core
            .indexer
            .index_all_sync(&self.core.db)
            .map_err(to_ffi_err)?;
        self.core.sink.emit(CoreEvent::LibraryUpdated);
        Ok(u32::try_from(count).unwrap_or(u32::MAX))
    }

    /// Starts background DSP analysis (Mood fallback, tempo/key) and returns the job id.
    pub fn analyze_library(&self, force: bool) -> Result<String, FfiError> {
        self.core.analyze_library(force).map_err(to_ffi_err)
    }

    /// Returns the stored analysis (mood, tempo, key, tags) for a track, if any.
    pub fn track_analysis_json(&self, track_id: i64) -> Result<Option<String>, FfiError> {
        let Some(hash) = self.core.db.get_audio_hash(track_id).map_err(to_ffi_err)? else {
            return Ok(None);
        };
        match self.core.db.get_track_analysis(&hash).map_err(to_ffi_err)? {
            Some(analysis) => Ok(Some(to_json(&analysis)?)),
            None => Ok(None),
        }
    }

    pub fn allow_opened_path(&self, path: String) {
        self.core.db.allow_opened_path(&path);
    }

    pub fn set_track_love(&self, track_id: i64, love: i32) -> Result<(), FfiError> {
        self.core
            .db
            .set_track_love(track_id, love)
            .map_err(to_ffi_err)?;
        self.core.sink.emit(CoreEvent::LibraryUpdated);
        Ok(())
    }

    pub fn set_track_rating(&self, track_id: i64, rating: i32) -> Result<(), FfiError> {
        self.core
            .db
            .set_track_rating(track_id, rating)
            .map_err(to_ffi_err)?;
        self.core.sink.emit(CoreEvent::LibraryUpdated);
        Ok(())
    }

    pub fn similar_tracks_json(&self, track_id: i64, limit: u32) -> Result<String, FfiError> {
        let items = self
            .core
            .db
            .find_similar_tracks(track_id, limit.clamp(1, 50) as usize)
            .map_err(to_ffi_err)?;
        to_json(&items)
    }

    // --- Smart Dislike & Reactions -----------------------------------------

    pub fn local_recommendation_exclusions_json(&self) -> Result<String, FfiError> {
        let (tracks, artists) = self
            .core
            .db
            .recommendation_exclusions("")
            .map_err(to_ffi_err)?;
        to_json(&serde_json::json!({ "tracks": tracks, "artists": artists }))
    }

    pub fn recommendation_excluded(
        &self,
        kind: String,
        provider: String,
        target: String,
    ) -> Result<bool, FfiError> {
        let Some(target) = recommendation_target(&kind, &provider, &target) else {
            return Err(to_ffi_err("Preferencia no válida."));
        };
        self.core
            .db
            .recommendation_excluded(&kind, &provider, &target)
            .map_err(to_ffi_err)
    }

    /// Marks/unmarks a local or provider track/artist exclusion. When excluding
    /// the currently playing local track, core immediately advances past it
    /// while preserving artist affinity.
    pub fn set_recommendation_exclusion(
        &self,
        kind: String,
        provider: String,
        target: String,
        credit: String,
        excluded: bool,
    ) -> Result<(), FfiError> {
        let Some(target) = recommendation_target(&kind, &provider, &target) else {
            return Err(to_ffi_err("Preferencia no válida."));
        };
        let credit = credit.trim().to_lowercase();
        if kind == "artist"
            && (credit.is_empty()
                || credit.len() > 4096
                || (provider.is_empty() && target != credit))
        {
            return Err(to_ffi_err("Crédito no válido."));
        }
        self.core
            .player
            .set_recommendation_exclusion(&kind, &provider, &target, &credit, excluded)
            .map_err(to_ffi_err)
    }

    pub fn plugin_track_reaction(
        &self,
        plugin_id: String,
        remote_id: String,
    ) -> Result<String, FfiError> {
        let plugin_id = plugin_id.trim();
        let remote_id = remote_id.trim();
        validate_plugin_reaction_reference(&self.core, plugin_id, remote_id)?;
        let reactions = self
            .core
            .db
            .plugin_track_reactions(plugin_id, &[remote_id])
            .map_err(to_ffi_err)?;
        let value = reactions.get(remote_id).copied().unwrap_or_default();
        Ok(plugin_reaction_wire(value).to_string())
    }

    pub fn plugin_track_reactions_json(
        &self,
        plugin_id: String,
        remote_ids: Vec<String>,
    ) -> Result<String, FfiError> {
        let plugin_id = plugin_id.trim();
        let manifest = self
            .core
            .plugins
            .get_plugin(plugin_id)
            .map_err(|_| to_ffi_err("La fuente no está instalada."))?
            .manifest;
        if manifest.session_only || !manifest.capabilities.contains(&PluginCapability::Stream) {
            return Err(to_ffi_err("Esta fuente no admite reacciones locales."));
        }
        let clean: Vec<&str> = remote_ids
            .iter()
            .map(String::as_str)
            .map(str::trim)
            .filter(|id| safe_playlist_remote_id(id) && id.len() <= 512)
            .collect();
        let reactions = self
            .core
            .db
            .plugin_track_reactions(plugin_id, &clean)
            .map_err(to_ffi_err)?;
        let map: BTreeMap<&str, &'static str> = reactions
            .iter()
            .map(|(k, v)| (k.as_str(), plugin_reaction_wire(*v)))
            .collect();
        to_json(&map)
    }

    /// Sets `"like"`, `"dislike"`, or `"none"` for a plugin track. Passing
    /// `"dislike"` records `hint_json` evidence, resets the radio cursor, and
    /// immediately skips if it is the current occurrence.
    pub fn set_plugin_track_reaction(
        &self,
        plugin_id: String,
        remote_id: String,
        reaction: String,
        hint_json: String,
    ) -> Result<(), FfiError> {
        let plugin_id = plugin_id.trim();
        let remote_id = remote_id.trim();
        validate_plugin_reaction_reference(&self.core, plugin_id, remote_id)?;
        let reaction = match reaction.trim() {
            "like" => PluginTrackReaction::Like,
            "dislike" => PluginTrackReaction::Dislike,
            "none" => PluginTrackReaction::None,
            _ => return Err(to_ffi_err("Reacción no válida.")),
        };
        let hint = (hint_json.len() <= 16_384 && !hint_json.trim().is_empty())
            .then(|| serde_json::from_str(&hint_json).ok())
            .flatten();
        self.core
            .player
            .set_plugin_track_reaction_with_hint(plugin_id, remote_id, reaction, hint.as_ref())
            .map_err(to_ffi_err)
    }

    pub fn toggle_saved_artist_json(
        &self,
        name: String,
        provider: String,
        remote_id: String,
    ) -> Result<String, FfiError> {
        let artist = SavedArtist {
            name,
            provider_id: provider,
            remote_id,
        };
        let updated = self
            .core
            .settings
            .toggle_saved_artist(artist)
            .map_err(to_ffi_err)?;
        to_json(&updated)
    }

    pub fn library_remote_tracks_json(&self) -> Result<String, FfiError> {
        let mut tracks = self
            .core
            .db
            .get_plugin_track_map_remote()
            .map_err(to_ffi_err)?;
        filter_remote_tracks(&self.core, &mut tracks);
        to_json(&tracks)
    }

    /// Resolves a raw artwork id (album/artist/playlist) to an absolute file path.
    pub fn artwork_path(&self, artwork_id: String) -> Option<String> {
        self.core.db.resolve_cover_art_path(Some(&artwork_id))
    }

    /// Resolves an opaque remote artwork source through the bounded native cache.
    /// The UI receives a local file path, never a rewritten network endpoint.
    pub fn remote_artwork_path(&self, artwork_url: String) -> Option<String> {
        self.core
            .remote_artwork_path(&artwork_url)
            .ok()
            .and_then(|path| path.into_os_string().into_string().ok())
    }

    pub fn accent_palette_json(&self, artwork_path: String) -> Result<String, FfiError> {
        let palette = self
            .core
            .integrations
            .extract_accent_palette(&artwork_path)
            .map_err(to_ffi_err)?;
        to_json(&palette)
    }

    /// Full OKLCH cover palette plus WCAG-AA calibrated `ThemeRamp` for cover bloom.
    pub fn cover_theme_json(&self, artwork_path: String, dark: bool) -> Result<String, FfiError> {
        let palette = self
            .core
            .integrations
            .extract_accent_palette(&artwork_path)
            .map_err(to_ffi_err)?;
        let payload = palette.map(|p| {
            let ramp = generate_theme_ramp(&p.accent, dark);
            CoverThemePayload {
                accent: p.accent,
                secondary: p.secondary,
                tertiary: p.tertiary,
                ramp,
            }
        });
        to_json(&payload)
    }

    /// WCAG-AA OKLCH `ThemeRamp` derived from any hex accent color.
    pub fn theme_ramp_json(&self, accent_hex: String, dark: bool) -> Result<String, FfiError> {
        to_json(&generate_theme_ramp(&accent_hex, dark))
    }

    pub fn local_album_presentation_json(&self, album_key: String) -> Result<String, FfiError> {
        to_json(
            &self
                .core
                .local_album_presentation(&album_key)
                .map_err(to_ffi_err)?,
        )
    }

    pub fn certified_album_copies_json(
        &self,
        provider_id: String,
        remote_ids_json: String,
    ) -> Result<String, FfiError> {
        if remote_ids_json.len() > 4 * 1024 * 1024 {
            return Err(to_ffi_err("Album copy selection is too large"));
        }
        let ids: Vec<String> = serde_json::from_str(&remote_ids_json).map_err(to_ffi_err)?;
        to_json(
            &self
                .core
                .certified_album_copies(&provider_id, &ids)
                .map_err(to_ffi_err)?,
        )
    }

    pub fn begin_hybrid_artist(
        &self,
        name: String,
        provider_id: Option<String>,
        remote_id: Option<String>,
        force_refresh: bool,
    ) -> Result<Arc<HybridArtistHandle>, FfiError> {
        use ciacco_core::plugins::hybrid_detail::ArtistTarget;
        let target = match (provider_id, remote_id) {
            (None, None) => ArtistTarget::Local { name },
            (Some(provider_id), Some(remote_id)) => ArtistTarget::Remote {
                name,
                provider_id,
                remote_id,
            },
            _ => {
                return Err(to_ffi_err(
                    "Artist provider and remote id must be supplied together",
                ))
            }
        };
        let browse = self
            .core
            .begin_hybrid_artist(target, force_refresh)
            .map_err(to_ffi_err)?;
        Ok(Arc::new(HybridArtistHandle { browse }))
    }

    pub fn begin_hybrid_remote_album(
        &self,
        provider_id: String,
        remote_id: String,
    ) -> Result<Arc<HybridAlbumHandle>, FfiError> {
        let browse = self
            .core
            .begin_hybrid_remote_album(provider_id, remote_id)
            .map_err(to_ffi_err)?;
        Ok(Arc::new(HybridAlbumHandle { browse }))
    }

    pub fn artist_info_json(
        &self,
        artist_name: String,
        refresh_days: Option<u32>,
    ) -> Result<String, FfiError> {
        let info = self
            .core
            .block_on(
                self.core
                    .integrations
                    .get_artist_info(&artist_name, refresh_days),
            )
            .map_err(to_ffi_err)?
            .map_err(to_ffi_err)?;
        to_json(&info)
    }

    pub fn resolve_artist_catalog_json(
        &self,
        artist_name: String,
        local_albums_json: String,
        force_refresh: bool,
    ) -> Result<String, FfiError> {
        let local_albums: Vec<String> = if local_albums_json.trim().is_empty() {
            Vec::new()
        } else {
            serde_json::from_str(&local_albums_json).map_err(to_ffi_err)?
        };
        let catalog = self
            .core
            .block_on(self.core.resolve_artist_catalog(
                artist_name.trim(),
                &local_albums,
                force_refresh,
            ))
            .map_err(to_ffi_err)?
            .map_err(to_ffi_err)?;
        to_json(&catalog)
    }

    pub fn resolve_artist_source_json(
        &self,
        artist_name: String,
        provider_id: String,
    ) -> Result<String, FfiError> {
        let value = self
            .core
            .block_on(self.core.resolve_artist_source(
                artist_name.trim(),
                provider_id.trim(),
                || true,
            ))
            .map_err(to_ffi_err)?
            .map_err(to_ffi_err)?;
        to_json(&value)
    }

    pub fn local_artist_for_source(
        &self,
        provider: String,
        remote_id: String,
    ) -> Result<Option<String>, FfiError> {
        self.core
            .local_artist_for_source(provider.trim(), remote_id.trim())
            .map_err(to_ffi_err)
    }

    pub fn cached_artist_photos_json(&self) -> Result<String, FfiError> {
        to_json(&self.core.cached_artist_photos_map())
    }

    pub fn warm_artist_photos(
        &self,
        artist_names_json: String,
        limit: u32,
    ) -> Result<u32, FfiError> {
        let names: Vec<String> = if artist_names_json.trim().is_empty() {
            Vec::new()
        } else {
            serde_json::from_str(&artist_names_json).map_err(to_ffi_err)?
        };
        let warmed = self
            .core
            .block_on(self.core.warm_artist_photos(&names, limit as usize))
            .map_err(to_ffi_err)?;
        Ok(u32::try_from(warmed).unwrap_or(u32::MAX))
    }

    // --- Lyrics -------------------------------------------------------------

    /// Loads DB/sidecar/embedded lyrics and, when allowed, LRCLIB. Mobile has no
    /// ONNX aligner: word alignment is delegated to the paired desktop instead.
    pub fn lyrics_json(
        &self,
        track_id: i64,
        allow_online: bool,
        save_lrc: bool,
        force: bool,
    ) -> Result<String, FfiError> {
        let track = self
            .core
            .db
            .get_track_by_id(track_id)
            .map_err(to_ffi_err)?
            .ok_or_else(|| to_ffi_err(format!("No track with id {track_id}")))?;
        let lyrics = self
            .core
            .block_on(self.core.integrations.get_lyrics(
                &track,
                Some(&self.core.db),
                allow_online,
                save_lrc,
                force,
            ))
            .map_err(to_ffi_err)?
            .map_err(to_ffi_err)?;
        to_json(&lyrics)
    }

    /// Stores manually edited LRC in the app-private lyrics table. Local tracks
    /// may not have an audio hash yet, so compute the same partial hash the sync
    /// manifest uses before saving.
    pub fn save_lyrics_lrc(&self, track_id: i64, lrc: String) -> Result<(), FfiError> {
        let track = self
            .core
            .db
            .get_track_by_id(track_id)
            .map_err(to_ffi_err)?
            .ok_or_else(|| to_ffi_err(format!("No track with id {track_id}")))?;
        let hash = match self.core.db.get_audio_hash(track_id).map_err(to_ffi_err)? {
            Some(hash) => hash,
            None => {
                let hash = ciacco_core::sync::manifest::compute_partial_sha256(
                    std::path::Path::new(&track.path),
                )
                .map_err(to_ffi_err)?;
                self.core
                    .db
                    .set_audio_hash(track_id, &hash)
                    .map_err(to_ffi_err)?;
                hash
            }
        };
        self.core
            .db
            .save_app_lyrics(&hash, &track.path, &lrc, "ciacco")
            .map_err(to_ffi_err)?;
        self.core
            .db
            .set_has_lyrics(track_id, !lrc.trim().is_empty())
            .map_err(to_ffi_err)?;
        self.core.sink.emit(CoreEvent::LibraryUpdated);
        Ok(())
    }

    // --- Playlists ----------------------------------------------------------

    pub fn create_playlist_json(
        &self,
        name: String,
        track_paths: Vec<String>,
    ) -> Result<String, FfiError> {
        let playlist = self
            .core
            .db
            .create_custom_playlist(&name, &track_paths, None)
            .map_err(to_ffi_err)?;
        self.core.sink.emit(CoreEvent::LibraryUpdated);
        to_json(&playlist)
    }

    pub fn set_playlist_tracks(
        &self,
        playlist_path: String,
        track_paths: Vec<String>,
    ) -> Result<(), FfiError> {
        self.core
            .db
            .set_custom_playlist_tracks(&playlist_path, &track_paths)
            .map_err(to_ffi_err)?;
        self.core.sink.emit(CoreEvent::LibraryUpdated);
        Ok(())
    }

    pub fn rename_playlist_json(
        &self,
        playlist_path: String,
        name: String,
    ) -> Result<String, FfiError> {
        let playlist = self
            .core
            .db
            .rename_custom_playlist(&playlist_path, &name)
            .map_err(to_ffi_err)?;
        self.core.sink.emit(CoreEvent::LibraryUpdated);
        to_json(&playlist)
    }

    pub fn delete_playlist(&self, playlist_path: String) -> Result<(), FfiError> {
        self.core
            .db
            .delete_custom_playlist(&playlist_path)
            .map_err(to_ffi_err)?;
        self.core.sink.emit(CoreEvent::LibraryUpdated);
        Ok(())
    }

    pub fn playlist_entries_json(&self, playlist_path: String) -> Result<String, FfiError> {
        let entries = self
            .core
            .db
            .get_playlist_entries(&playlist_path)
            .map_err(to_ffi_err)?;
        to_json(&entries)
    }

    pub fn save_remote_playlist_track_json(
        &self,
        playlist_path: String,
        name: String,
        plugin_id: String,
        track_json: String,
    ) -> Result<String, FfiError> {
        let track: RemotePlaylistMetadata = serde_json::from_str(&track_json)
            .map_err(|_| to_ffi_err("No se pudo leer la pista de la fuente."))?;
        if !safe_playlist_remote_id(&track.remote_id) {
            return Err(to_ffi_err("Identificador de pista no válido."));
        }
        let plugin_id = plugin_id.trim();
        let plugin = self
            .core
            .plugins
            .get_plugin(plugin_id)
            .map_err(to_ffi_err)?
            .manifest;
        if plugin.session_only || !plugin.capabilities.contains(&PluginCapability::Stream) {
            return Err(to_ffi_err(
                "Esta fuente no admite referencias reproducibles en listas locales.",
            ));
        }
        let uri = ciacco_core::plugins::format_plugin_uri(plugin_id, &track.remote_id);
        let artists = track
            .artists
            .iter()
            .take(20)
            .map(|s| playlist_display_text(s))
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        let (playlist, added) = if playlist_path.trim().is_empty() {
            let created = self
                .core
                .db
                .create_custom_playlist(&name, std::slice::from_ref(&uri), None)
                .map_err(to_ffi_err)?;
            (Some(created), true)
        } else {
            let added = self
                .core
                .db
                .add_remote_playlist_reference(&playlist_path, &uri)
                .map_err(to_ffi_err)?;
            (None, added)
        };
        let _ = cache_playlist_row(
            &self.core,
            &uri,
            &track.title,
            &artists,
            &track.album,
            track.duration_ms,
        );
        self.core.sink.emit(CoreEvent::LibraryUpdated);
        match playlist {
            Some(playlist) => to_json(&serde_json::json!({ "playlist": playlist, "added": added })),
            None => to_json(&serde_json::json!({ "added": added })),
        }
    }

    pub fn remove_remote_playlist_track(
        &self,
        playlist_path: String,
        uri: String,
    ) -> Result<bool, FfiError> {
        let Some((_, id)) = ciacco_core::plugins::parse_plugin_uri(&uri) else {
            return Err(to_ffi_err("Identificador de pista no válido."));
        };
        if !safe_playlist_remote_id(id) {
            return Err(to_ffi_err("Identificador de pista no válido."));
        }
        let removed = self
            .core
            .db
            .remove_custom_playlist_track(&playlist_path, &uri)
            .map_err(to_ffi_err)?;
        self.core.sink.emit(CoreEvent::LibraryUpdated);
        Ok(removed)
    }

    // --- Jobs ---------------------------------------------------------------

    pub fn jobs_json(&self) -> Result<String, FfiError> {
        to_json(&self.core.jobs.list())
    }

    pub fn job_json(&self, job_id: String) -> Result<String, FfiError> {
        to_json(&self.core.jobs.get(&job_id))
    }

    pub fn cancel_job(&self, job_id: String) {
        self.core.jobs.cancel(&job_id);
    }

    // --- LAN sync (mobile is the client) ------------------------------------

    pub fn sync_discover_json(&self, timeout_ms: u32) -> Result<String, FfiError> {
        let servers = discovery::discover(Duration::from_millis(u64::from(timeout_ms)));
        to_json(&servers)
    }

    /// Verifies the PC answers with this token before persisting the pairing,
    /// so a wrong token or unreachable host keeps the previous pairing intact.
    pub fn sync_pair_json(
        &self,
        pairing_url: String,
        token: Option<String>,
    ) -> Result<String, FfiError> {
        let pairing = self
            .core
            .block_on(sync_client::pair_and_save(
                &self.core.db,
                &pairing_url,
                token.as_deref(),
            ))
            .map_err(to_ffi_err)?
            .map_err(to_ffi_err)?;
        to_json(&pairing)
    }

    pub fn sync_pairing_json(&self) -> Result<String, FfiError> {
        let pairing = pairing_store::load_pairing(&self.core.db).map_err(to_ffi_err)?;
        to_json(&pairing)
    }

    pub fn sync_forget(&self) -> Result<(), FfiError> {
        pairing_store::forget_pairing(&self.core.db).map_err(to_ffi_err)
    }

    /// Runs one full LAN mirror sync. Call only from a background worker/foreground
    /// service; progress arrives through `CoreEvent::SyncProgress`.
    pub fn sync_library_json(
        &self,
        pairing_url: String,
        token: Option<String>,
    ) -> Result<String, FfiError> {
        let result = self
            .core
            .sync_library(pairing_url, token)
            .map_err(to_ffi_err)?;
        to_json(&result)
    }

    pub fn sync_cancel(&self) {
        self.core.sync.cancel_client();
    }

    pub fn delegate_cancel(&self) {
        self.core.sync.cancel_delegate();
    }

    pub fn sync_mirror_root(&self) -> Result<String, FfiError> {
        let root = sync_client::resolve_mirror_root(&self.core.db, None).map_err(to_ffi_err)?;
        Ok(root.to_string_lossy().into_owned())
    }

    pub fn remote_now_playing_json(&self) -> Result<String, FfiError> {
        let now_playing = self
            .core
            .block_on(sync_client::fetch_remote_now_playing(&self.core.db))
            .map_err(to_ffi_err)?;
        to_json(&now_playing)
    }

    pub fn remote_control(
        &self,
        action: String,
        position_ms: Option<u64>,
        volume: Option<f32>,
    ) -> Result<(), FfiError> {
        self.core
            .block_on(sync_client::send_remote_control(
                &self.core.db,
                &action,
                position_ms,
                volume,
                None,
            ))
            .map_err(to_ffi_err)?
            .map_err(to_ffi_err)
    }

    pub fn remote_play_track(&self, track_path: String) -> Result<(), FfiError> {
        self.core
            .block_on(sync_client::play_track_on_remote(
                &self.core.db,
                &track_path,
            ))
            .map_err(to_ffi_err)?
            .map_err(to_ffi_err)
    }

    /// Waits for the paired desktop to align lyrics (`kind = "align"`) or run
    /// Mood v2 (`kind = "mood"`) and imports the result locally. Returns the
    /// desktop job id once the result is stored.
    pub fn delegate_track_job(&self, kind: String, track_id: i64) -> Result<String, FfiError> {
        let run = self.core.sync.acquire_delegate_run();
        self.core
            .block_on(sync_client::delegate_track_and_import(
                &self.core.db,
                &kind,
                track_id,
                run.cancel_flag(),
            ))
            .map_err(to_ffi_err)?
            .map_err(to_ffi_err)
    }

    // --- Sync server (desktop role; kept for parity/debugging) --------------

    pub fn start_sync_server(&self) -> Result<String, FfiError> {
        let info = self.core.start_sync_server().map_err(to_ffi_err)?;
        to_json(&info)
    }

    pub fn stop_sync_server(&self) {
        self.core.stop_sync_server();
    }

    pub fn sync_status_json(&self) -> Result<String, FfiError> {
        let info = self
            .core
            .block_on(self.core.sync.server_status())
            .map_err(to_ffi_err)?;
        to_json(&info)
    }

    // --- Plugins & Marketplace ---------------------------------------------

    pub fn list_plugins_json(&self) -> Result<String, FfiError> {
        let items = self.core.plugins.list_plugins().map_err(to_ffi_err)?;
        to_json(&items)
    }

    pub fn plugins_bundled_catalog_json(&self) -> Result<String, FfiError> {
        let items = self.core.plugins.bundled_catalog().map_err(to_ffi_err)?;
        to_json(&items)
    }

    pub fn install_bundled_plugin_json(&self, plugin_id: String) -> Result<String, FfiError> {
        let info = self
            .core
            .plugins
            .install_bundled(plugin_id.trim())
            .map_err(to_ffi_err)?;
        to_json(&info)
    }

    pub fn install_plugin_from_path_json(&self, path: String) -> Result<String, FfiError> {
        let trimmed = path.trim();
        if trimmed.is_empty() {
            return Err(to_ffi_err("Elige un archivo .zip o una carpeta de plugin"));
        }
        let info = self
            .core
            .plugins
            .install_from_path(Path::new(trimmed))
            .map_err(to_ffi_err)?;
        to_json(&info)
    }

    pub fn fetch_marketplace_json(&self) -> Result<String, FfiError> {
        let entries = self.core.plugins.fetch_marketplace().map_err(to_ffi_err)?;
        to_json(&entries)
    }

    pub fn plugins_catalogue_json(
        &self,
        mode: String,
        address: String,
    ) -> Result<String, FfiError> {
        let (mode, include_official) = mode
            .strip_prefix("configured:")
            .map_or((mode.as_str(), true), |configured| (configured, false));
        let refresh = match mode {
            "cache" => RegistryRefresh::Cached,
            "open" => RegistryRefresh::Open,
            "refresh" => RegistryRefresh::All,
            "add" => {
                let normalized = ciacco_core::plugins::normalize_registry_address(&address)
                    .map_err(to_ffi_err)?;
                RegistryRefresh::One(normalized)
            }
            _ => return Err(to_ffi_err("Modo de consulta de catálogo no válido")),
        };
        let report = if include_official {
            self.core.plugins.discover_plugin_catalogue(refresh)
        } else {
            self.core.plugins.fetch_marketplace_catalogue(refresh)
        }
        .map_err(to_ffi_err)?;
        to_json(&report)
    }

    pub fn install_catalogue_entry_json(&self, entry_json: String) -> Result<String, FfiError> {
        let entry: RegistryEntry = serde_json::from_str(&entry_json)
            .map_err(|_| to_ffi_err("No se pudo verificar la ficha del catálogo"))?;
        let info = self
            .core
            .plugins
            .install_catalogue_entry(&entry)
            .map_err(to_ffi_err)?;
        to_json(&info)
    }

    pub fn normalize_plugin_registry(&self, address: String) -> Result<String, FfiError> {
        ciacco_core::plugins::normalize_registry_address(&address).map_err(to_ffi_err)
    }

    pub fn connect_plugin_json(&self, plugin_id: String) -> Result<String, FfiError> {
        let plugin_id = plugin_id.trim();
        ciacco_core::plugins::validate_plugin_id(plugin_id).map_err(to_ffi_err)?;
        let info = self
            .core
            .plugins
            .connect_plugin(plugin_id)
            .map_err(to_ffi_err)?;
        to_json(&info)
    }

    pub fn disconnect_plugin_json(&self, plugin_id: String) -> Result<String, FfiError> {
        let plugin_id = plugin_id.trim();
        ciacco_core::plugins::validate_plugin_id(plugin_id).map_err(to_ffi_err)?;
        let info = self
            .core
            .plugins
            .disconnect_plugin(plugin_id)
            .map_err(to_ffi_err)?;
        to_json(&info)
    }

    pub fn plugin_home_json(&self, plugin_id: String) -> Result<String, FfiError> {
        let plugin_id = plugin_id.trim();
        self.core
            .plugins
            .check_capability(plugin_id, PluginCapability::Home)
            .map_err(to_ffi_err)?;
        let feed = self.core.plugins.get_home(plugin_id).map_err(to_ffi_err)?;
        to_json(&feed)
    }

    pub fn plugin_health_json(&self, plugin_id: String) -> Result<String, FfiError> {
        let plugin_id = plugin_id.trim();
        self.core
            .plugins
            .check_capability(plugin_id, PluginCapability::Health)
            .map_err(to_ffi_err)?;
        let health = self
            .core
            .plugins
            .get_health(plugin_id)
            .map_err(to_ffi_err)?;
        to_json(&health)
    }

    pub fn plugin_auth_status_json(&self, plugin_id: String) -> Result<String, FfiError> {
        let plugin_id = plugin_id.trim();
        self.core
            .plugins
            .check_capability(plugin_id, PluginCapability::Auth)
            .map_err(to_ffi_err)?;
        let status = self
            .core
            .plugins
            .get_auth_status(plugin_id)
            .map_err(to_ffi_err)?;
        to_json(&status)
    }

    pub fn plugin_auth_start_json(&self, plugin_id: String) -> Result<String, FfiError> {
        let plugin_id = plugin_id.trim();
        self.core
            .plugins
            .check_capability(plugin_id, PluginCapability::Auth)
            .map_err(to_ffi_err)?;
        let status = self
            .core
            .plugins
            .begin_auth(plugin_id)
            .map_err(to_ffi_err)?;
        to_json(&status)
    }

    pub fn plugin_auth_logout_json(&self, plugin_id: String) -> Result<String, FfiError> {
        let plugin_id = plugin_id.trim();
        self.core
            .plugins
            .check_capability(plugin_id, PluginCapability::Auth)
            .map_err(to_ffi_err)?;
        let status = self
            .core
            .plugins
            .logout_auth(plugin_id)
            .map_err(to_ffi_err)?;
        to_json(&status)
    }

    pub fn plugin_user_library_json(
        &self,
        plugin_id: String,
        collection_kind: String,
        page: u32,
    ) -> Result<String, FfiError> {
        let kind = match collection_kind.trim() {
            "playlists" => PluginUserLibraryKind::Playlists,
            "likes" => PluginUserLibraryKind::Likes,
            _ => return Err(to_ffi_err("Tipo de biblioteca de fuente no válido.")),
        };
        let result = self
            .core
            .plugins
            .get_user_library_page(plugin_id.trim(), kind, page)
            .map_err(to_ffi_err)?;
        to_json(&result)
    }

    pub fn plugin_lyrics_json(
        &self,
        plugin_id: String,
        remote_id: String,
    ) -> Result<String, FfiError> {
        let plugin_id = plugin_id.trim();
        self.core
            .plugins
            .check_capability(plugin_id, PluginCapability::Lyrics)
            .map_err(to_ffi_err)?;
        let lyric = self
            .core
            .plugins
            .get_lyrics(plugin_id, remote_id.trim())
            .map_err(to_ffi_err)?;
        to_json(&lyric)
    }

    pub fn plugin_artist_json(
        &self,
        plugin_id: String,
        remote_id: String,
    ) -> Result<String, FfiError> {
        let plugin_id = plugin_id.trim();
        let remote_id = remote_id.trim();
        self.core
            .plugins
            .check_capability(plugin_id, PluginCapability::Search)
            .map_err(to_ffi_err)?;
        if remote_id.is_empty() {
            return Err(to_ffi_err("remoteId de artista vacío"));
        }
        let detail = self
            .core
            .block_on(self.core.plugins.browse_artist(
                plugin_id.to_string(),
                remote_id.to_string(),
                || true,
            ))
            .map_err(to_ffi_err)?
            .map_err(to_ffi_err)?;
        to_json(&detail)
    }

    pub fn plugin_artist_tracks_json(
        &self,
        plugin_id: String,
        remote_id: String,
        page: u32,
    ) -> Result<String, FfiError> {
        let result = self
            .core
            .block_on(self.core.plugins.browse_artist_tracks(
                plugin_id.trim().to_string(),
                remote_id.trim().to_string(),
                page,
                || true,
            ))
            .map_err(to_ffi_err)?
            .map_err(to_ffi_err)?;
        to_json(&result)
    }

    pub fn plugin_detail_json(
        &self,
        plugin_id: String,
        detail_kind: String,
        remote_id: String,
    ) -> Result<String, FfiError> {
        let plugin_id = plugin_id.trim();
        let detail_kind = detail_kind.trim().to_ascii_lowercase();
        let remote_id = remote_id.trim();
        self.core
            .plugins
            .check_capability(plugin_id, PluginCapability::Search)
            .map_err(to_ffi_err)?;
        if remote_id.is_empty() {
            return Err(to_ffi_err("identificador remoto vacío"));
        }
        match detail_kind.as_str() {
            "album" => {
                let detail = self
                    .core
                    .plugins
                    .get_album(plugin_id, remote_id)
                    .map_err(to_ffi_err)?;
                to_json(&detail)
            }
            "playlist" => {
                let detail = self
                    .core
                    .plugins
                    .get_playlist(plugin_id, remote_id)
                    .map_err(to_ffi_err)?;
                to_json(&detail)
            }
            "artist" => self.plugin_artist_json(plugin_id.to_string(), remote_id.to_string()),
            "related" => {
                let related = self
                    .core
                    .plugins
                    .get_related(plugin_id, remote_id)
                    .map_err(to_ffi_err)?;
                to_json(&related)
            }
            "radio-track" | "radio-artist" | "radio-playlist" => {
                let page = self
                    .core
                    .plugins
                    .get_radio(
                        plugin_id,
                        detail_kind.trim_start_matches("radio-"),
                        remote_id,
                        0,
                    )
                    .map_err(to_ffi_err)?;
                to_json(&page)
            }
            _ => Err(to_ffi_err(format!(
                "tipo de detalle no soportado: {detail_kind}"
            ))),
        }
    }

    pub fn install_plugin_from_url_json(
        &self,
        url: String,
        expected_sha256: Option<String>,
    ) -> Result<String, FfiError> {
        let sha = expected_sha256
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let info = self
            .core
            .plugins
            .install_from_url(url.trim(), sha)
            .map_err(to_ffi_err)?;
        to_json(&info)
    }

    pub fn uninstall_plugin(&self, plugin_id: String) -> Result<(), FfiError> {
        self.core
            .plugins
            .uninstall(plugin_id.trim())
            .map_err(to_ffi_err)
    }

    pub fn set_plugin_config_json(
        &self,
        plugin_id: String,
        enabled: bool,
        config_json: String,
    ) -> Result<String, FfiError> {
        let config: serde_json::Value = if config_json.trim().is_empty() {
            serde_json::json!({})
        } else {
            serde_json::from_str(&config_json).map_err(to_ffi_err)?
        };
        let info = self
            .core
            .plugins
            .set_config(plugin_id.trim(), config, Some(enabled))
            .map_err(to_ffi_err)?;
        to_json(&info)
    }

    pub fn federated_local_search_json(&self, query: String) -> Result<String, FfiError> {
        to_json(
            &self
                .core
                .federated_local_search(&query)
                .map_err(to_ffi_err)?,
        )
    }

    pub fn begin_federated_search(
        &self,
        query: String,
        filter: String,
        kind: String,
        page: u32,
        visible_providers: Vec<String>,
    ) -> Result<Arc<FederatedSearchHandle>, FfiError> {
        let search = self
            .core
            .plugins
            .begin_federated_search(&query, &filter, &kind, page, Some(&visible_providers))
            .map_err(to_ffi_err)?;
        Ok(Arc::new(FederatedSearchHandle { search }))
    }

    pub fn search_plugin_json(
        &self,
        plugin_id: String,
        query: String,
        kind: String,
        page: u32,
    ) -> Result<String, FfiError> {
        let started = ciacco_core::playback_timing::start();
        ciacco_core::playback_timing::mark(started, "ffi_search_begin");
        let trimmed_kind = kind.trim();
        let kind_arg = if trimmed_kind.is_empty() {
            "track"
        } else {
            trimmed_kind
        };
        let res = self
            .core
            .plugins
            .search(plugin_id.trim(), query.trim(), kind_arg, page);
        ciacco_core::playback_timing::mark(started, "ffi_search_returned");
        to_json(&res.map_err(to_ffi_err)?)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn play_plugin_track(
        &self,
        plugin_id: String,
        remote_id: String,
        title: String,
        artist: String,
        album: String,
        duration_ms: i64,
        artwork_url: Option<String>,
    ) -> Result<String, FfiError> {
        let started = ciacco_core::playback_timing::start();
        let plugin_id = plugin_id.trim();
        ciacco_core::plugins::validate_plugin_id(plugin_id).map_err(to_ffi_err)?;
        let remote = remote_id.trim();
        if remote.is_empty() {
            return Err(to_ffi_err("remoteId cannot be empty"));
        }
        let meta = build_plugin_track_model(
            remote,
            &title,
            &artist,
            &album,
            duration_ms,
            artwork_url.as_deref(),
        );
        let track = plugin_track_to_model(&self.core, plugin_id, meta)?;
        let request = {
            let _edit = self.lock_queue_changes();
            self.core
                .player
                .begin_plugin_play(track)
                .map_err(to_ffi_err)?
        };
        finish_remote_request(request, started).map_err(to_ffi_err)?;
        to_json(&self.core.snapshot())
    }

    pub fn play_plugin_queue(
        &self,
        plugin_id: String,
        rows_json: String,
        start_index: u32,
        preserve_queue: bool,
    ) -> Result<String, FfiError> {
        let started = ciacco_core::playback_timing::start();
        let plugin_id = plugin_id.trim();
        ciacco_core::plugins::validate_plugin_id(plugin_id).map_err(to_ffi_err)?;
        if rows_json.len() > 4 * 1024 * 1024 {
            return Err(to_ffi_err("La lista remota supera el tamaño admitido"));
        }
        let rows: Vec<ciacco_core::plugins::PluginTrack> = serde_json::from_str(&rows_json)
            .map_err(|_| to_ffi_err("La fuente no entregó una lista de pistas válida"))?;
        let start = start_index as usize;
        if rows.len() > ciacco_core::player::queue::MAX_STORED_QUEUE || start >= rows.len() {
            return Err(to_ffi_err("No se puede iniciar esa posición de la lista"));
        }
        let tracks = rows
            .into_iter()
            .map(|row| plugin_track_to_model(&self.core, plugin_id, row))
            .collect::<Result<Vec<_>, _>>()?;
        let edit = self.lock_queue_changes();
        let request = if preserve_queue {
            let [track]: [Track; 1] = tracks
                .try_into()
                .map_err(|_| to_ffi_err("Solo se puede insertar una pista de búsqueda"))?;
            self.core
                .player
                .begin_plugin_play_now(track)
                .map_err(to_ffi_err)?
        } else {
            self.core
                .player
                .begin_plugin_queue(tracks, start)
                .map_err(to_ffi_err)?
        };
        drop(edit);
        finish_remote_request(request, started).map_err(to_ffi_err)?;
        to_json(&self.core.snapshot())
    }

    /// Start an exact provider album without materializing all tracks in the shell.
    pub fn play_plugin_album(
        &self,
        plugin_id: String,
        remote_id: String,
        start_index: u32,
        expected_track_id: Option<String>,
    ) -> Result<String, FfiError> {
        let started = ciacco_core::playback_timing::start();
        let request = {
            let _edit = self.lock_queue_changes();
            self.core
                .player
                .begin_plugin_album_with_expected_track(
                    plugin_id.trim(),
                    remote_id.trim(),
                    start_index as usize,
                    expected_track_id.as_deref(),
                )
                .map_err(to_ffi_err)?
        };
        ciacco_core::playback_timing::mark(started, "ffi_remote_open_begin");
        let result = request.finish();
        ciacco_core::playback_timing::mark(started, "ffi_remote_open_returned");
        result.map_err(to_ffi_err)?;
        to_json(&self.core.snapshot())
    }

    /// Reserve a background album warmup token before dispatching its work.
    pub fn begin_plugin_album_warmup(
        &self,
        plugin_id: String,
        remote_id: String,
    ) -> Result<u64, FfiError> {
        self.core
            .plugins
            .begin_album_warmup(plugin_id.trim(), remote_id.trim())
            .map_err(to_ffi_err)
    }

    pub fn finish_plugin_album_warmup(&self, token: u64) -> Result<(), FfiError> {
        self.core
            .plugins
            .finish_album_warmup(token)
            .map(|_| ())
            .map_err(to_ffi_err)
    }

    pub fn cancel_plugin_album_warmup(&self, token: u64) {
        self.core.plugins.cancel_album_warmup(token);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn download_plugin_track_json(
        &self,
        plugin_id: String,
        remote_id: String,
        title: String,
        artist: String,
        album: String,
        duration_ms: i64,
        artwork_url: Option<String>,
    ) -> Result<String, FfiError> {
        let plugin_id = plugin_id.trim();
        let sanitized_artwork =
            sanitize_plugin_artwork(&self.core, plugin_id, artwork_url.as_deref());
        let meta = build_plugin_track_model(
            &remote_id,
            &title,
            &artist,
            &album,
            duration_ms,
            sanitized_artwork.as_deref(),
        );
        let outcome = self
            .core
            .download_plugin_track(plugin_id, &meta, None)
            .map_err(to_ffi_err)?;
        self.core.sink.emit(CoreEvent::LibraryUpdated);
        to_json(&outcome)
    }

    pub fn download_plugin_album_json(
        &self,
        plugin_id: String,
        remote_id: String,
    ) -> Result<String, FfiError> {
        let outcome = self
            .core
            .download_plugin_album(plugin_id.trim(), remote_id.trim(), None)
            .map_err(to_ffi_err)?;
        self.core.sink.emit(CoreEvent::LibraryUpdated);
        to_json(&outcome)
    }

    pub fn import_plugin_playlist_json(
        &self,
        plugin_id: String,
        remote_id: String,
    ) -> Result<String, FfiError> {
        let report = self
            .core
            .import_plugin_playlist(plugin_id.trim(), remote_id.trim(), None)
            .map_err(to_ffi_err)?;
        self.core.sink.emit(CoreEvent::LibraryUpdated);
        to_json(&report)
    }

    pub fn import_plugin_likes_json(&self, plugin_id: String) -> Result<String, FfiError> {
        let report = self
            .core
            .import_plugin_likes_all(plugin_id.trim())
            .map_err(to_ffi_err)?;
        self.core.sink.emit(CoreEvent::LibraryUpdated);
        to_json(&report)
    }

    pub fn import_plugin_subscriptions_json(&self, plugin_id: String) -> Result<String, FfiError> {
        let report = self
            .core
            .import_plugin_subscriptions_all(plugin_id.trim())
            .map_err(to_ffi_err)?;
        self.core.sink.emit(CoreEvent::LibraryUpdated);
        to_json(&report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    use std::fs;
    use std::io::{Read, Write};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Mutex;
    use std::time::{SystemTime, UNIX_EPOCH};

    static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(label: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
            let pid = std::process::id();
            let path = std::env::temp_dir().join(format!("ciacco-{label}-{pid}-{nanos}-{seq}"));
            fs::create_dir_all(&path).expect("create temp dir");
            Self { path }
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    struct RecordingSink {
        events: Arc<Mutex<Vec<String>>>,
    }

    impl AndroidEventSink for RecordingSink {
        fn on_event(&self, event_json: String) {
            self.events
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push(event_json);
        }
    }

    fn parsed_events(events: &Mutex<Vec<String>>) -> Vec<Value> {
        events
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .iter()
            .map(|raw| serde_json::from_str(raw).expect("valid CoreEvent json"))
            .collect()
    }

    /// Minimal loopback `/server-info` responder for pairing verification tests.
    fn spawn_server_info_server(expected_token: &'static str, requests: usize) -> u16 {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind server-info");
        let port = listener.local_addr().expect("server-info addr").port();
        std::thread::spawn(move || {
            for _ in 0..requests {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                let mut request = Vec::new();
                let mut chunk = [0u8; 2048];
                loop {
                    match stream.read(&mut chunk) {
                        Ok(0) => break,
                        Ok(n) => {
                            request.extend_from_slice(&chunk[..n]);
                            if request.windows(4).any(|w| w == b"\r\n\r\n") {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
                let request = String::from_utf8_lossy(&request);
                let lower = request.to_ascii_lowercase();
                let first = request.lines().next().unwrap_or("");
                let expected_auth = format!(
                    "authorization: bearer {}",
                    expected_token.to_ascii_lowercase()
                );
                let valid = first.starts_with("GET /server-info ")
                    && lower.contains(&expected_auth)
                    && lower.contains("x-ciacco-sync-version: 5");
                let (status, body) = if valid {
                    ("200 OK", r#"{"version":5,"trackCount":0}"#)
                } else if first.starts_with("GET /server-info ") {
                    ("401 Unauthorized", r#"{"error":"unauthorized"}"#)
                } else {
                    ("404 Not Found", r#"{"error":"not found"}"#)
                };
                let response = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(response.as_bytes());
                let _ = stream.flush();
            }
        });
        port
    }

    fn write_test_wav(dir: &std::path::Path, name: &str) -> PathBuf {
        let sample_rate = 8_000u32;
        let channels = 1u16;
        let path = dir.join(name);
        let num_frames = sample_rate / 2;
        let bits_per_sample: u16 = 16;
        let byte_rate = sample_rate * channels as u32 * (bits_per_sample as u32 / 8);
        let block_align = channels * (bits_per_sample / 8);
        let data_size = num_frames * block_align as u32;
        let mut f = fs::File::create(&path).unwrap();
        f.write_all(b"RIFF").unwrap();
        f.write_all(&(36 + data_size).to_le_bytes()).unwrap();
        f.write_all(b"WAVE").unwrap();
        f.write_all(b"fmt ").unwrap();
        f.write_all(&16u32.to_le_bytes()).unwrap();
        f.write_all(&1u16.to_le_bytes()).unwrap();
        f.write_all(&channels.to_le_bytes()).unwrap();
        f.write_all(&sample_rate.to_le_bytes()).unwrap();
        f.write_all(&byte_rate.to_le_bytes()).unwrap();
        f.write_all(&block_align.to_le_bytes()).unwrap();
        f.write_all(&bits_per_sample.to_le_bytes()).unwrap();
        f.write_all(b"data").unwrap();
        f.write_all(&data_size.to_le_bytes()).unwrap();
        f.write_all(&vec![0u8; data_size as usize]).unwrap();
        path
    }

    fn boot_handle(dir: &TempDir, events: Arc<Mutex<Vec<String>>>) -> Arc<CoreHandle> {
        CoreHandle::boot(
            dir.path.join("app_data").to_string_lossy().into_owned(),
            dir.path.join("cache").to_string_lossy().into_owned(),
            dir.path.join("playlists").to_string_lossy().into_owned(),
            dir.path.join("logs").to_string_lossy().into_owned(),
            false,
            Box::new(RecordingSink { events }),
        )
        .expect("CoreHandle::boot")
    }

    #[test]
    fn boot_patch_settings_and_dispatch_command_emit_events() {
        let dir = TempDir::new("android-ffi");
        let events = Arc::new(Mutex::new(Vec::new()));
        let handle = boot_handle(&dir, Arc::clone(&events));

        assert_eq!(core_version(), ciacco_core::core_version());

        let patched = handle
            .patch_settings_json(r#"{"theme":"light","volume":0.5}"#.to_string())
            .expect("patch_settings_json");
        let patched_val: Value = serde_json::from_str(&patched).expect("parse patched settings");
        assert_eq!(patched_val["theme"], "light");
        assert_eq!(patched_val["volume"], 0.5);

        let dispatched = handle
            .dispatch_command_json(r#"{"kind":"set_loop","mode":"all"}"#.to_string())
            .expect("dispatch_command_json");
        let dispatched_val: Value =
            serde_json::from_str(&dispatched).expect("parse dispatched snapshot");
        assert_eq!(dispatched_val["loopMode"], "all");

        assert!(handle
            .dispatch_command_json("{not valid json".to_string())
            .is_err());

        let recorded = parsed_events(&events);
        assert!(recorded.iter().any(|ev| ev["event"] == "settings_changed"));
        assert!(recorded
            .iter()
            .any(|ev| ev["event"] == "playback_changed" && ev["loopMode"] == "all"));

        handle.shutdown();
    }

    #[test]
    fn picks_a_live_occurrence_without_rebuilding_or_trusting_stale_indices() {
        let dir = TempDir::new("android-ffi-queue");
        let handle = boot_handle(&dir, Arc::new(Mutex::new(Vec::new())));
        let music = dir.path.join("music");
        fs::create_dir_all(&music).unwrap();
        write_test_wav(&music, "one.wav");
        handle
            .add_folder(music.to_string_lossy().into_owned())
            .unwrap();
        assert_eq!(handle.scan_library().unwrap(), 1);
        let library: Value =
            serde_json::from_str(&handle.library_snapshot_json().unwrap()).unwrap();
        let id = library["tracks"][0]["id"].as_i64().unwrap();
        let first: Value =
            serde_json::from_str(&handle.play_tracks(vec![id, id, id], 0).unwrap()).unwrap();
        assert_eq!(first["activePlayback"]["entryId"], first["queueEntryId"]);
        assert_eq!(first["activePlayback"]["recording"]["kind"], "local");
        assert_eq!(
            first["activePlayback"]["lyricsTarget"]["recording"]["trackId"],
            id
        );
        handle
            .dispatch_command_json(r#"{"kind":"set_shuffle","enabled":true}"#.into())
            .unwrap();
        let before = handle.queue_json().unwrap();
        let rows: Value = serde_json::from_str(&before).unwrap();
        let pick = |index: i64, occurrence: &Value| {
            handle.dispatch_command_json(
                serde_json::json!({
                    "kind": "play_queue_index", "index": index, "entry_id": occurrence
                })
                .to_string(),
            )
        };
        assert_ne!(rows[0]["entryId"], rows[1]["entryId"]);
        let result: Value = serde_json::from_str(&pick(1, &rows[1]["entryId"]).unwrap()).unwrap();
        assert_eq!(result["queueIndex"], 1);
        assert_eq!(result["queueEntryId"], rows[1]["entryId"]);
        assert_eq!(result["activePlayback"]["entryId"], rows[1]["entryId"]);
        assert_ne!(
            result["activePlayback"]["lyricsTarget"]["key"],
            first["activePlayback"]["lyricsTarget"]["key"]
        );
        let fresh: Value = serde_json::from_str(&handle.player_snapshot_json().unwrap()).unwrap();
        assert_eq!(fresh["activePlayback"], result["activePlayback"]);
        assert_eq!(result["shuffle"], true);
        assert_eq!(handle.queue_json().unwrap(), before);
        assert!(pick(-1, &rows[0]["entryId"]).is_err());
        assert!(pick(3, &rows[0]["entryId"]).is_err());
        assert!(pick(0, &rows[1]["entryId"]).is_err());
        assert!(pick(0, &Value::String(String::new())).is_err());
        assert_eq!(handle.core.snapshot().queue_index, 1);
        let move_row = |source: &Value, target: &Value| {
            handle.dispatch_command_json(
                serde_json::json!({"kind":"move_queue_index", "from":0, "to":2,
                "entry_id":source, "target_entry_id":target})
                .to_string(),
            )
        };
        assert!(move_row(&rows[0]["entryId"], &rows[1]["entryId"]).is_err());
        assert_eq!(handle.queue_json().unwrap(), before);
        move_row(&rows[0]["entryId"], &rows[2]["entryId"]).unwrap();
        let moved: Value = serde_json::from_str(&handle.queue_json().unwrap()).unwrap();
        assert_eq!(moved[2]["entryId"], rows[0]["entryId"]);
        assert!(handle
            .dispatch_command_json(
                serde_json::json!({
                    "kind":"remove_queue_index", "index":0, "entry_id":rows[0]["entryId"]
                })
                .to_string()
            )
            .is_err());
        handle
            .dispatch_command_json(
                serde_json::json!({
                    "kind":"remove_queue_index", "index":2, "entry_id":rows[0]["entryId"]
                })
                .to_string(),
            )
            .unwrap();
        let after = handle.queue_json().unwrap();
        assert!(pick(0, &rows[0]["entryId"]).is_err());
        assert_eq!(handle.queue_json().unwrap(), after);
        handle.shutdown();
    }

    #[test]
    fn library_queue_playlist_and_lyrics_roundtrip() {
        let dir = TempDir::new("android-ffi-library");
        let events = Arc::new(Mutex::new(Vec::new()));
        let handle = boot_handle(&dir, Arc::clone(&events));
        handle
            .patch_settings_json(r#"{"infiniteQueue":false}"#.to_string())
            .expect("disable infinite queue for exact queue roundtrip");
        let music = dir.path.join("music");
        fs::create_dir_all(&music).expect("create music dir");
        write_test_wav(&music, "one.wav");
        write_test_wav(&music, "two.wav");

        let folder = handle
            .add_folder(music.to_string_lossy().into_owned())
            .expect("add folder");
        let folder_val: Value = serde_json::from_str(&folder).unwrap();
        assert_eq!(folder_val["path"], music.to_string_lossy().as_ref());

        assert_eq!(handle.scan_library().expect("scan library"), 2);
        let library: Value =
            serde_json::from_str(&handle.library_snapshot_json().expect("library snapshot"))
                .unwrap();
        let tracks = library["tracks"].as_array().unwrap();
        assert_eq!(tracks.len(), 2);
        let ids: Vec<i64> = tracks
            .iter()
            .map(|track| track["id"].as_i64().unwrap())
            .collect();

        let played: Value =
            serde_json::from_str(&handle.play_tracks(ids.clone(), 1).unwrap()).unwrap();
        assert_eq!(played["queueLen"], 2);
        assert_eq!(played["queueIndex"], 1);

        let queue: Value = serde_json::from_str(&handle.queue_json().unwrap()).unwrap();
        assert_eq!(queue.as_array().unwrap().len(), 2);

        let moved: Value = serde_json::from_str(&handle.move_in_queue(0, 1).unwrap()).unwrap();
        assert_eq!(moved["queueIndex"], 0);
        let removed: Value = serde_json::from_str(&handle.remove_from_queue(1).unwrap()).unwrap();
        assert_eq!(removed["queueLen"], 1);

        let playlist: Value = serde_json::from_str(
            &handle
                .create_playlist_json(
                    "Viaje".to_string(),
                    tracks
                        .iter()
                        .map(|track| track["path"].as_str().unwrap().to_string())
                        .collect(),
                )
                .unwrap(),
        )
        .unwrap();
        let playlist_path = playlist["id"].as_str().unwrap();
        let entries: Value =
            serde_json::from_str(&handle.playlist_entries_json(playlist_path.into()).unwrap())
                .unwrap();
        assert_eq!(entries.as_array().unwrap().len(), 2);
        let playing: Value =
            serde_json::from_str(&handle.play_playlist(playlist_path.into()).unwrap()).unwrap();
        assert_eq!(playing["queueLen"], 2);
        assert_eq!(playing["queueIndex"], 0);

        let love = handle.set_track_love(ids[0], 1);
        assert!(love.is_ok());
        let reloaded: Value = serde_json::from_str(
            &handle
                .search_tracks_json(String::new(), 10, 0)
                .expect("search tracks"),
        )
        .unwrap();
        assert_eq!(reloaded["total"], 2);

        // Offline lyrics return an empty result, never fake content.
        let lyrics: Value = serde_json::from_str(
            &handle
                .lyrics_json(ids[0], false, false, false)
                .expect("lyrics"),
        )
        .unwrap();
        assert_eq!(lyrics["text"], "");
        assert_eq!(lyrics["isSynced"], false);

        handle
            .save_lyrics_lrc(ids[0], "[00:01.00]Uno\n[00:03.50]Dos".to_string())
            .expect("save lyrics");
        let edited: Value = serde_json::from_str(
            &handle
                .lyrics_json(ids[0], false, false, false)
                .expect("edited lyrics"),
        )
        .unwrap();
        assert_eq!(edited["isSynced"], true);
        assert_eq!(edited["lines"].as_array().unwrap().len(), 2);

        assert!(handle.track_analysis_json(ids[0]).unwrap().is_none());
        let hash = handle
            .core
            .db
            .get_audio_hash(ids[0])
            .unwrap()
            .expect("scan stores audio hash");
        let analysis: ciacco_core::models::TrackAnalysis =
            serde_json::from_value(serde_json::json!({
                "audioHash": hash,
                "trackPath": tracks[0]["path"],
                "fileSize": 1,
                "fileMtime": 1,
                "bpm": 92.0,
                "keyRoot": 9,
                "mode": "minor",
                "key": "Am",
                "energy": 0.4,
                "valence": 0.3,
                "arousal": 0.5,
                "moodLabel": "melancólico",
                "moodSource": "dsp",
                "moodConfidence": 0.4,
                "sampled": true,
                "analyzerVersion": 1,
                "analyzedAt": 1,
                "features": {
                    "spectralCentroid": 0.0,
                    "spectralRolloff": 0.0,
                    "spectralFlux": 0.0,
                    "zeroCrossingRate": 0.0,
                    "rmsDb": 0.0,
                    "tempoConfidence": 0.0,
                    "keyConfidence": 0.0,
                    "analyzedMs": 0
                }
            }))
            .unwrap();
        handle.core.db.save_track_analysis(&analysis).unwrap();
        let stored: Value =
            serde_json::from_str(&handle.track_analysis_json(ids[0]).unwrap().unwrap()).unwrap();
        assert_eq!(stored["moodLabel"], "melancólico");
        assert_eq!(stored["key"], "A minor");
        assert_eq!(stored["bpm"], 92.0);

        assert!(handle.jobs_json().is_ok());
        assert!(handle.progress_json().is_ok());
        assert!(handle.delegate_track_job("align".into(), ids[0]).is_err());

        let recorded = parsed_events(&events);
        assert!(recorded.iter().any(|ev| ev["event"] == "library_updated"));

        handle.shutdown();
    }

    #[test]
    fn settings_eq_and_sync_pairing_roundtrip() {
        let dir = TempDir::new("android-ffi-settings");
        let events = Arc::new(Mutex::new(Vec::new()));
        let handle = boot_handle(&dir, Arc::clone(&events));

        let eq = serde_json::json!({
            "enabled": true,
            "preset": "Mobile",
            "bands": [3.0, 2.0, 1.0, 0.0, -1.0, -2.0, -3.0, 0.0, 1.0, 2.0],
            "bassGainDb": 2.0,
            "bassFrequencyHz": 105.0,
            "balance": 0.1,
            "loudness": true
        });
        let saved: Value =
            serde_json::from_str(&handle.set_equalizer_json(eq.to_string()).unwrap()).unwrap();
        assert_eq!(saved["equalizer"]["enabled"], true);
        assert_eq!(saved["equalizer"]["preset"], "Mobile");
        assert_eq!(saved["equalizer"]["bands"][0], 3.0);

        let pairing_port = spawn_server_info_server("abc", 1);
        let pairing = handle
            .sync_pair_json(format!("http://127.0.0.1:{pairing_port}?token=abc"), None)
            .expect("pairing");
        let pairing_val: Value = serde_json::from_str(&pairing).unwrap();
        assert_eq!(
            pairing_val["url"],
            format!("http://127.0.0.1:{pairing_port}")
        );
        assert_eq!(pairing_val["token"], "abc");

        let loaded: Value = serde_json::from_str(&handle.sync_pairing_json().unwrap()).unwrap();
        assert_eq!(loaded["token"], "abc");

        assert!(handle.sync_mirror_root().unwrap().contains("Sync"));
        handle.sync_forget().expect("forget pairing");
        assert_eq!(handle.sync_pairing_json().unwrap(), "null");

        assert!(handle.sync_pair_json("not a url".into(), None).is_err());

        handle.shutdown();
    }

    #[test]
    fn sync_pair_json_rejects_wrong_token_and_unreachable_host_keeping_pairing() {
        let dir = TempDir::new("android-ffi-pairing-keep");
        let events = Arc::new(Mutex::new(Vec::new()));
        let handle = boot_handle(&dir, Arc::clone(&events));
        let port = spawn_server_info_server("tok-new", 2);
        pairing_store::save_pairing(
            &handle.core.db,
            "http://192.168.1.10:47823",
            Some("tok-old"),
        )
        .expect("seed pairing");

        let wrong_token =
            handle.sync_pair_json(format!("http://127.0.0.1:{port}?token=tok-bad"), None);
        assert!(wrong_token.is_err());
        let saved: Value = serde_json::from_str(&handle.sync_pairing_json().unwrap()).unwrap();
        assert_eq!(saved["url"], "http://192.168.1.10:47823");
        assert_eq!(saved["token"], "tok-old");
        assert_eq!(saved["pendingSync"], false);

        let dead_port = {
            let probe = std::net::TcpListener::bind("127.0.0.1:0").expect("probe bind");
            probe.local_addr().unwrap().port()
        };
        let unreachable =
            handle.sync_pair_json(format!("http://127.0.0.1:{dead_port}?token=tok-new"), None);
        assert!(unreachable.is_err());
        let saved: Value = serde_json::from_str(&handle.sync_pairing_json().unwrap()).unwrap();
        assert_eq!(saved["url"], "http://192.168.1.10:47823");
        assert_eq!(saved["token"], "tok-old");

        let paired = handle
            .sync_pair_json(
                format!("ciacco-sync://127.0.0.1:{port}?token=tok-new"),
                None,
            )
            .expect("verified pairing");
        let paired: Value = serde_json::from_str(&paired).unwrap();
        assert_eq!(paired["url"], format!("http://127.0.0.1:{port}"));
        assert_eq!(paired["token"], "tok-new");
        let saved: Value = serde_json::from_str(&handle.sync_pairing_json().unwrap()).unwrap();
        assert_eq!(saved["token"], "tok-new");
        assert_eq!(saved["pendingSync"], false);

        handle.shutdown();
    }

    #[test]
    fn remote_preparation_does_not_hold_android_queue_lock() {
        // Test both row and collection entrypoints. The resolver deliberately
        // cannot finish until the concurrent Stop has returned; no real media
        // or provider is involved.
        for collection in [false, true] {
            let dir = TempDir::new("android-ffi-remote-queue-unblocked");
            let handle = boot_handle(&dir, Arc::new(Mutex::new(Vec::new())));
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let (entered_tx, entered_rx) = std::sync::mpsc::channel();
            let (release_tx, release_rx) = std::sync::mpsc::channel();
            let server = std::thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let mut request = Vec::new();
                let mut chunk = [0; 2048];
                while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                    let n = stream.read(&mut chunk).unwrap();
                    assert_ne!(n, 0);
                    request.extend_from_slice(&chunk[..n]);
                }
                assert!(request.starts_with(b"POST /v1/streams/resolve "));
                entered_tx.send(()).unwrap();
                let _ = release_rx.recv_timeout(Duration::from_secs(6));
                let body = serde_json::json!({
                    "url": format!("http://{addr}/never-opened.wav"),
                    "mime": "audio/wav",
                })
                .to_string();
                write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            });
            let fixture = dir.path.join("fixture");
            fs::create_dir_all(&fixture).unwrap();
            fs::write(
                fixture.join("manifest.json"),
                serde_json::json!({
                    "id": "queue-lock-fixture", "name": "Queue lock fixture",
                    "version": "1.0.0", "apiVersion": 1,
                    "runtime": "http", "endpoint": format!("http://{addr}"),
                    "allowLocalhost": true, "capabilities": ["stream"],
                })
                .to_string(),
            )
            .unwrap();
            handle.core.plugins.install_from_dir(&fixture).unwrap();
            handle
                .core
                .plugins
                .set_enabled("queue-lock-fixture", true)
                .unwrap();
            let playing = Arc::clone(&handle);
            let play = std::thread::spawn(move || {
                if collection {
                    playing.play_plugin_queue(
                        "queue-lock-fixture".into(),
                        r#"[{"remoteId":"fixture","title":"Fixture"}]"#.into(),
                        0,
                        false,
                    )
                } else {
                    playing.play_plugin_track(
                        "queue-lock-fixture".into(),
                        "fixture".into(),
                        "Fixture".into(),
                        String::new(),
                        String::new(),
                        0,
                        None,
                    )
                }
            });
            entered_rx
                .recv_timeout(Duration::from_secs(3))
                .expect("resolver entered");
            let stop = Arc::clone(&handle);
            let (stopped_tx, stopped_rx) = std::sync::mpsc::channel();
            let stop_thread = std::thread::spawn(move || {
                let _ = stopped_tx.send(stop.dispatch_command_json(r#"{"kind":"stop"}"#.into()));
            });
            let stopped = stopped_rx.recv_timeout(Duration::from_secs(2));
            release_tx.send(()).unwrap();
            server.join().unwrap();
            stop_thread.join().unwrap();
            let result = play.join().unwrap();
            stopped
                .expect("Stop must not wait for the network resolver")
                .unwrap();
            assert!(result.unwrap_err().to_string().contains("cambió"));
            assert!(!handle.core.snapshot().playing);
            assert_eq!(handle.core.snapshot().queue_len, 0);
            handle.shutdown();
        }
    }

    #[test]
    fn remote_artwork_ffi_never_returns_arbitrary_local_paths() {
        let dir = TempDir::new("android-ffi-remote-artwork");
        let handle = boot_handle(&dir, Arc::new(Mutex::new(Vec::new())));
        for source in [
            "file:///private/artwork.png",
            "../artwork.png",
            "http://127.0.0.1:41033/v1/audio/private",
            "http://user@127.0.0.1:41033/v1/artwork/a1234567890abcdef",
            "http://127.0.0.1:41033/v1/artwork/a1234567890abcdef?token=secret",
        ] {
            assert!(handle.remote_artwork_path(source.into()).is_none());
        }
        handle.shutdown();
    }

    #[test]
    fn plugins_config_search_and_uninstall_roundtrip() {
        let dir = TempDir::new("android-ffi-plugins");
        let events = Arc::new(Mutex::new(Vec::new()));
        let handle = boot_handle(&dir, Arc::clone(&events));

        let sample_dir = dir.path.join("sample-plugin");
        fs::create_dir_all(&sample_dir).unwrap();
        fs::write(
            sample_dir.join("manifest.json"),
            r#"{
                "id": "demo-radio",
                "name": "Demo Radio",
                "version": "0.1.0",
                "apiVersion": 1,
                "runtime": "js",
                "entry": "index.js",
                "capabilities": ["search", "stream"],
                "allowedDomains": ["example.com"],
                "configSchema": [
                    { "key": "apiKey", "label": "API Key", "type": "string", "secret": true }
                ]
            }"#,
        )
        .unwrap();
        fs::write(
            sample_dir.join("index.js"),
            r#"
            globalThis.plugin = {
                search(q) {
                    return {
                        items: [{
                            kind: "track",
                            remoteId: "t1",
                            title: "Station " + q,
                            artists: ["Demo"],
                            album: "Live",
                            durationMs: 0,
                            artworkUrl: null
                        }],
                        nextPage: null
                    };
                }
            };
            "#,
        )
        .unwrap();

        handle
            .core
            .plugins
            .install_from_dir(&sample_dir)
            .expect("install from dir");

        let list: Value = serde_json::from_str(&handle.list_plugins_json().unwrap()).unwrap();
        assert_eq!(list.as_array().unwrap().len(), 1);
        assert_eq!(list[0]["manifest"]["id"], "demo-radio");

        let configured: Value = serde_json::from_str(
            &handle
                .set_plugin_config_json("demo-radio".into(), true, r#"{"apiKey":"abc"}"#.into())
                .unwrap(),
        )
        .unwrap();
        assert_eq!(
            configured["config"]["apiKey"],
            Value::String("********".into())
        );

        let searched: Value = serde_json::from_str(
            &handle
                .search_plugin_json("demo-radio".into(), "jazz".into(), "track".into(), 0)
                .unwrap(),
        )
        .unwrap();
        assert_eq!(searched["items"][0]["title"], "Station jazz");

        handle.uninstall_plugin("demo-radio".into()).unwrap();
        let after: Value = serde_json::from_str(&handle.list_plugins_json().unwrap()).unwrap();
        assert_eq!(after.as_array().unwrap().len(), 0);

        handle.shutdown();
    }
}
