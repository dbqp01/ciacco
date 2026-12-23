//! Windows desktop FFI crate (`cxx` bridge + `souvlaki`/Discord/updater host).
//!
//! The Qt shell talks to the real `ciacco-core` through JSON envelopes so the
//! C++ side never re-implements library, playback, settings or sync logic.

pub mod discord;
#[cfg(windows)]
mod library_watch_queue;
#[cfg(windows)]
mod library_watch_source;
#[cfg(windows)]
mod library_watch_worker;
pub mod media_controls;
pub mod studio_sidecar;
mod updater;
#[cfg(windows)]
use library_watch_queue::ScanOutcome;
#[cfg(windows)]
use library_watch_worker::{
    LibraryWatchWorker, ManualScanError, ScanLease, WatchCounts, WatchSupport,
};

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use ciacco_core::contracts::QueueItem;
use ciacco_core::db::PluginTrackReaction;
use ciacco_core::models::{AppSettings, EqSettings, Track};
use ciacco_core::player::PluginPlayCancellation;
use ciacco_core::plugins::PluginCapability;
use ciacco_core::{
    AppPaths, CiaccoCore, CoreBootConfig, CoreEvent, EventSink, PlayerCommand, PlayerSnapshot,
    SettingsPatch,
};
use discord::DiscordPresence;
use media_controls::OsMediaControls;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;

const MAX_BUFFERED_EVENTS: usize = 1024;
const MAX_LRC_BYTES: usize = 2 * 1024 * 1024;
const MAX_ANALYSIS_AUDIO_BYTES: u64 = 400 * 1024 * 1024;
const MAX_AUTOEQ_IMPORT_BYTES: usize = 64 * 1024;
const MAX_AUTOEQ_IMPORT_NAME_BYTES: usize = 255;
static ANALYSIS_TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Default)]
struct BufferedEventSink {
    events: Mutex<VecDeque<CoreEvent>>,
}

impl EventSink for BufferedEventSink {
    fn emit(&self, event: CoreEvent) {
        let mut guard = self.events.lock().unwrap_or_else(|p| p.into_inner());
        if guard.len() >= MAX_BUFFERED_EVENTS {
            guard.pop_front();
        }
        guard.push_back(event);
    }
}

impl BufferedEventSink {
    fn drain(&self) -> Vec<CoreEvent> {
        let mut guard = self.events.lock().unwrap_or_else(|p| p.into_inner());
        guard.drain(..).collect()
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AsyncResponse {
    id: u64,
    kind: String,
    data: Option<serde_json::Value>,
    error: Option<String>,
}

/// Opaque desktop FFI handle owning `ciacco-core` plus Windows shell integrations.
pub struct DesktopCore {
    inner: Arc<CiaccoCore>,
    events: Arc<BufferedEventSink>,
    responses: Arc<Mutex<VecDeque<AsyncResponse>>>,
    requests: AtomicU64,
    artist_source_generation: Arc<AtomicU64>,
    artist_route_generation: Arc<AtomicU64>,
    artist_reads: Mutex<BTreeMap<u64, Arc<AtomicBool>>>,
    plugin_play_cancel: Mutex<Option<(u64, PluginPlayCancellation)>>,
    plugin_covers: Mutex<BTreeMap<String, String>>,
    http: OnceLock<reqwest::Client>,
    media_controls: Mutex<Option<OsMediaControls>>,
    discord: Arc<DiscordPresence>,
    library_scans_stopping: Arc<AtomicBool>,
    #[cfg(windows)]
    library_watch_requested: bool,
    #[cfg(windows)]
    library_watch_preferred: bool,
    #[cfg(windows)]
    library_watch: Option<LibraryWatchWorker>,
}

impl DesktopCore {
    fn http_client(&self) -> reqwest::Client {
        self.http
            .get_or_init(|| {
                reqwest::Client::builder()
                    .redirect(reqwest::redirect::Policy::none())
                    .build()
                    .unwrap_or_else(|_| reqwest::Client::new())
            })
            .clone()
    }
}

impl Drop for DesktopCore {
    fn drop(&mut self) {
        shutdown_core(self);
    }
}

#[allow(clippy::too_many_arguments)]
#[cxx::bridge]
mod ffi {
    /// Live audio envelope for the synesthesia layer, read without building JSON.
    struct VisualMeters {
        playing: bool,
        track_id: i64,
        low: f32,
        mid: f32,
        high: f32,
        kick: f32,
        pan: f32,
        mid_level: f32,
        side_level: f32,
        transient: f32,
        centroid: f32,
    }

    extern "Rust" {
        type DesktopCore;

        fn core_version() -> String;
        fn default_app_data_dir() -> String;
        fn default_playlists_dir(app_data: &str) -> String;
        fn boot_core(
            app_data: &str,
            playlists: &str,
            enable_audio: bool,
            enable_agent_api: bool,
            enable_sync: bool,
        ) -> Result<Box<DesktopCore>>;
        fn shutdown_core(core: &mut DesktopCore);
        fn agent_api_running(core: &DesktopCore) -> bool;
        fn dispatch_command_json(core: &DesktopCore, cmd_json: &str) -> String;
        fn player_snapshot_json(core: &DesktopCore) -> String;
        fn player_queue_json(core: &DesktopCore) -> String;
        fn playback_progress_json(core: &DesktopCore) -> String;
        fn visual_meters(core: &DesktopCore) -> VisualMeters;
        fn patch_settings_json(core: &DesktopCore, patch_json: &str) -> String;
        fn replace_settings_json(core: &DesktopCore, settings_json: &str) -> String;
        fn toggle_saved_artist_json(
            core: &DesktopCore,
            name: &str,
            provider: &str,
            remote_id: &str,
        ) -> String;
        fn settings_json(core: &DesktopCore) -> String;
        fn jam_available(core: &DesktopCore) -> bool;
        fn jam_host_json(core: &DesktopCore, action: &str, body: &str) -> String;
        fn library_snapshot_json(core: &DesktopCore) -> String;
        fn library_add_folder_json(core: &DesktopCore, path: &str) -> String;
        fn library_remove_folder_json(core: &DesktopCore, folder_id: i64) -> String;
        fn start_library_scan(core: &DesktopCore, full: bool) -> String;
        fn restore_library_watch_preference(core: &mut DesktopCore, preview: bool);
        fn set_library_watch_preference_json(core: &mut DesktopCore, enabled: bool) -> String;
        fn library_watch_status_json(core: &DesktopCore) -> String;
        fn analyze_library_json(core: &DesktopCore, force: bool) -> String;
        fn start_mood_install(core: &DesktopCore) -> String;
        fn set_track_rating_json(core: &DesktopCore, track_id: i64, rating: i32) -> String;
        fn set_track_love_json(core: &DesktopCore, track_id: i64, love: i32) -> String;
        fn track_eq_override_json(core: &DesktopCore, track_id: i64) -> String;
        fn save_track_eq_override_json(core: &DesktopCore, track_id: i64, eq_json: &str) -> String;
        fn delete_track_eq_override_json(core: &DesktopCore, track_id: i64) -> String;
        fn play_tracks_json(core: &DesktopCore, ids_json: &str, start_index: usize) -> String;
        fn play_local_station_json(
            core: &DesktopCore,
            track_id: i64,
            candidates_json: &str,
        ) -> String;
        fn play_local_context_json(
            core: &DesktopCore,
            ids_json: &str,
            start_index: usize,
            candidates_json: &str,
        ) -> String;
        fn enqueue_tracks_json(core: &DesktopCore, ids_json: &str) -> String;
        fn queue_play_index_json(core: &DesktopCore, index: usize) -> String;
        fn queue_remove_json(core: &DesktopCore, index: usize) -> String;
        fn queue_move_json(core: &DesktopCore, from: usize, to: usize) -> String;
        fn queue_clear_json(core: &DesktopCore) -> String;
        fn queue_clear_except_current_json(core: &DesktopCore) -> String;
        fn play_path_json(core: &DesktopCore, path: &str) -> String;
        fn open_paths_json(core: &DesktopCore, paths_json: &str) -> String;
        fn poll_events_json(core: &DesktopCore) -> String;
        fn poll_responses_json(core: &DesktopCore) -> String;
        fn jobs_json(core: &DesktopCore) -> String;
        fn cancel_job_json(core: &DesktopCore, job_id: &str) -> String;
        fn local_align_status_json(core: &DesktopCore, plan: &str) -> String;
        fn local_align_prepare_request(core: &DesktopCore, plan: &str) -> String;
        fn local_align_cancel_download(core: &DesktopCore) -> bool;
        fn local_align_remove_request(core: &DesktopCore) -> String;
        fn start_local_align_library_json(core: &DesktopCore) -> String;
        fn output_devices_json() -> String;
        fn cover_palette_json(core: &DesktopCore, artwork_path: &str) -> String;
        fn cover_palette_request(core: &DesktopCore, artwork_path: &str) -> String;
        fn similar_tracks_json(core: &DesktopCore, track_id: i64, limit: usize) -> String;
        fn lyrics_request(core: &DesktopCore, track_id: i64, force: bool) -> String;
        fn compare_lyrics_request(core: &DesktopCore, track_id: i64, expected_path: &str)
            -> String;
        fn export_lyrics_copy_json(
            core: &DesktopCore,
            track_id: i64,
            destination: &str,
            lrc: &str,
        ) -> String;
        fn align_lyrics_request(core: &DesktopCore, track_id: i64, options_json: &str) -> String;
        fn save_lyrics_json(
            core: &DesktopCore,
            track_id: i64,
            lrc: &str,
            save_sidecar: bool,
        ) -> String;
        fn apply_lyrics_version_json(
            core: &DesktopCore,
            track_id: i64,
            expected_path: &str,
            lrc: &str,
            source: &str,
        ) -> String;
        fn restore_lyrics_version_json(
            core: &DesktopCore,
            track_id: i64,
            expected_path: &str,
        ) -> String;
        fn saved_remote_lyrics_json(core: &DesktopCore, expected_path: &str) -> String;
        fn save_remote_lyrics_json(
            core: &DesktopCore,
            expected_path: &str,
            lrc: &str,
            source: &str,
        ) -> String;
        fn restore_remote_lyrics_json(core: &DesktopCore, expected_path: &str) -> String;
        fn lyrics_previous_available_json(
            core: &DesktopCore,
            track_id: i64,
            expected_path: &str,
        ) -> String;
        fn artist_info_request(core: &DesktopCore, artist: &str, refresh_days: i32) -> String;
        fn artist_catalog_request(
            core: &DesktopCore,
            artist_name: &str,
            local_albums_json: &str,
            force_refresh: bool,
        ) -> String;
        fn cancel_artist_route(core: &DesktopCore);
        fn cancel_artist_read(core: &DesktopCore, id: u64);
        fn local_artist_for_source_request(
            core: &DesktopCore,
            provider: &str,
            remote_id: &str,
            candidate: &str,
        ) -> String;
        fn set_artist_source_generation(core: &DesktopCore, generation: u64);
        fn artist_source_catalog_request(
            core: &DesktopCore,
            artist: &str,
            provider: &str,
            generation: u64,
        ) -> String;
        fn cached_artist_photos_json(core: &DesktopCore) -> String;
        fn warm_artist_photos_request(
            core: &DesktopCore,
            artist_names_json: &str,
            limit: usize,
        ) -> String;
        fn autoeq_search_request(core: &DesktopCore, query: &str) -> String;
        fn autoeq_profile_request(core: &DesktopCore, model_path: &str) -> String;
        fn autoeq_import_profile_text_json(name: &str, text: &str) -> String;
        fn start_sync_server_json(core: &DesktopCore) -> String;
        fn stop_sync_server_json(core: &DesktopCore) -> String;
        fn sync_status_json(core: &DesktopCore) -> String;
        fn create_playlist_json(core: &DesktopCore, name: &str, ids_json: &str) -> String;
        fn save_queue_playlist_json(core: &DesktopCore, name: &str) -> String;
        fn local_recommendation_exclusions_json(core: &DesktopCore) -> String;
        fn recommendation_excluded_json(
            core: &DesktopCore,
            kind: &str,
            provider: &str,
            target: &str,
        ) -> String;
        fn set_recommendation_exclusion_json(
            core: &DesktopCore,
            kind: &str,
            provider: &str,
            target: &str,
            credit: &str,
            excluded: bool,
        ) -> String;
        fn plugin_track_reaction_json(
            core: &DesktopCore,
            plugin_id: &str,
            remote_id: &str,
        ) -> String;
        fn set_plugin_track_reaction_json(
            core: &DesktopCore,
            plugin_id: &str,
            remote_id: &str,
            reaction: &str,
        ) -> String;
        fn set_plugin_track_reaction_evidence_json(
            core: &DesktopCore,
            plugin_id: &str,
            remote_id: &str,
            reaction: &str,
            hint: &str,
        ) -> String;
        fn save_remote_playlist_track_json(
            core: &DesktopCore,
            playlist_path: &str,
            name: &str,
            plugin_id: &str,
            track_json: &str,
        ) -> String;
        fn remove_remote_playlist_track_json(
            core: &DesktopCore,
            playlist_path: &str,
            uri: &str,
        ) -> String;

        fn add_playlist_track_json(
            core: &DesktopCore,
            playlist_path: &str,
            track_id: i64,
        ) -> String;
        fn remove_playlist_track_json(
            core: &DesktopCore,
            playlist_path: &str,
            track_id: i64,
            expected_track_path: &str,
        ) -> String;
        fn set_playlist_tracks_json(
            core: &DesktopCore,
            playlist_path: &str,
            ids_json: &str,
        ) -> String;
        fn rename_playlist_json(core: &DesktopCore, playlist_path: &str, name: &str) -> String;
        fn delete_playlist_json(core: &DesktopCore, playlist_path: &str) -> String;
        fn playlist_entries_json(core: &DesktopCore, playlist_path: &str) -> String;
        fn init_media_controls_json(core: &DesktopCore, hwnd: usize) -> String;
        fn update_discord_presence(core: &DesktopCore, is_playing: bool, position_ms: u64);
        fn check_for_updates_request(core: &DesktopCore) -> String;
        fn verify_update_signature_json(pubkey_b64: &str, message: &str, signature: &str)
            -> String;
        fn plugins_list_json(core: &DesktopCore) -> String;
        fn plugins_bundled_catalog_json(core: &DesktopCore) -> String;
        fn plugin_install_bundled_request(core: &DesktopCore, plugin_id: &str) -> String;
        fn plugin_install_path_request(core: &DesktopCore, path: &str) -> String;
        fn plugin_set_config_json(
            core: &DesktopCore,
            plugin_id: &str,
            enabled: bool,
            config_json: &str,
        ) -> String;
        fn plugin_set_config_request(
            core: &DesktopCore,
            plugin_id: &str,
            enabled: bool,
            config_json: &str,
        ) -> String;
        fn plugin_connect_request(core: &DesktopCore, plugin_id: &str) -> String;
        fn plugin_disconnect_request(core: &DesktopCore, plugin_id: &str) -> String;
        fn plugin_uninstall_json(core: &DesktopCore, plugin_id: &str) -> String;
        fn plugin_play_request(
            core: &DesktopCore,
            plugin_id: &str,
            remote_id: &str,
            title: &str,
            artist: &str,
            album: &str,
            duration_ms: i64,
            artwork_url: &str,
        ) -> String;
        fn cancel_plugin_play(core: &DesktopCore, request_id: u64) -> bool;
        fn plugins_marketplace_request(core: &DesktopCore) -> String;
        fn plugins_catalogue_request(core: &DesktopCore, mode: &str, address: &str) -> String;
        fn normalize_plugin_registry_json(address: &str) -> String;
        fn plugin_catalogue_install_request(core: &DesktopCore, entry_json: &str) -> String;
        fn plugin_install_request(core: &DesktopCore, url: &str, sha256: &str) -> String;
        fn plugin_play_queue_request(
            core: &DesktopCore,
            plugin_id: &str,
            rows_json: &str,
            start_index: usize,
            preserve_queue: bool,
        ) -> String;
        fn unified_play_queue_request(
            core: &DesktopCore,
            rows_json: &str,
            start_index: usize,
        ) -> String;
        fn unified_enqueue_request(core: &DesktopCore, rows_json: &str) -> String;
        fn plugin_next_request(core: &DesktopCore) -> String;
        fn plugin_previous_request(core: &DesktopCore) -> String;
        fn plugin_play_queue_index_request(
            core: &DesktopCore,
            index: usize,
            entry_id: &str,
        ) -> String;
        fn plugin_search_request(
            core: &DesktopCore,
            plugin_id: &str,
            query: &str,
            kind: &str,
            page: u32,
        ) -> String;
        fn plugin_home_request(core: &DesktopCore, plugin_id: &str) -> String;
        fn plugin_health_request(core: &DesktopCore, plugin_id: &str) -> String;
        fn plugin_auth_status_request(core: &DesktopCore, plugin_id: &str) -> String;
        fn plugin_auth_start_request(core: &DesktopCore, plugin_id: &str) -> String;
        fn plugin_auth_logout_request(core: &DesktopCore, plugin_id: &str) -> String;
        fn plugin_user_library_request(
            core: &DesktopCore,
            plugin_id: &str,
            collection_kind: &str,
            page: u32,
        ) -> String;
        fn plugin_lyrics_request(core: &DesktopCore, plugin_id: &str, remote_id: &str) -> String;
        fn plugin_artist_request(core: &DesktopCore, plugin_id: &str, remote_id: &str) -> String;
        fn plugin_artist_tracks_request(
            core: &DesktopCore,
            plugin_id: &str,
            remote_id: &str,
            page: u32,
            generation: u64,
        ) -> String;
        fn plugin_detail_request(
            core: &DesktopCore,
            plugin_id: &str,
            detail_kind: &str,
            remote_id: &str,
        ) -> String;
        fn plugin_download_request(
            core: &DesktopCore,
            plugin_id: &str,
            remote_id: &str,
            title: &str,
            artist: &str,
            album: &str,
            duration_ms: i64,
            artwork_url: &str,
        ) -> String;
        fn plugin_download_album_request(
            core: &DesktopCore,
            plugin_id: &str,
            remote_id: &str,
        ) -> String;
        fn plugin_import_playlist_request(
            core: &DesktopCore,
            plugin_id: &str,
            remote_id: &str,
        ) -> String;
        fn plugin_import_likes_request(core: &DesktopCore, plugin_id: &str) -> String;
        fn plugin_import_subscriptions_request(core: &DesktopCore, plugin_id: &str) -> String;
    }
}

fn ok_json<T: Serialize>(data: T) -> String {
    serde_json::json!({ "ok": true, "data": data }).to_string()
}

fn err_json(error: impl std::fmt::Display) -> String {
    serde_json::json!({ "ok": false, "error": error.to_string() }).to_string()
}

pub fn core_version() -> String {
    ciacco_core::core_version().to_string()
}

/// Same default the CLI and `Database::open_at` use, so both shells share one profile.
pub fn default_app_data_dir() -> String {
    ciacco_core::db::default_app_data_dir()
        .to_string_lossy()
        .into_owned()
}

pub fn default_playlists_dir(app_data: &str) -> String {
    ciacco_core::db::playlists::default_playlists_dir(Path::new(app_data))
        .to_string_lossy()
        .into_owned()
}

pub fn boot_core(
    app_data: &str,
    playlists: &str,
    enable_audio: bool,
    enable_agent_api: bool,
    enable_sync: bool,
) -> Result<Box<DesktopCore>, String> {
    let app_data_trimmed = app_data.trim();
    if app_data_trimmed.is_empty() {
        return Err("app_data path must not be empty".to_string());
    }
    let app_data_path = PathBuf::from(app_data_trimmed);
    let playlists_path = if playlists.trim().is_empty() {
        app_data_path.join("Playlists")
    } else {
        PathBuf::from(playlists.trim())
    };
    let paths = AppPaths::from_root(app_data_path, playlists_path);
    let config = CoreBootConfig {
        enable_audio,
        enable_agent_api,
        enable_sync,
    };
    let events = Arc::new(BufferedEventSink::default());
    let sink: Arc<dyn EventSink> = events.clone();
    let inner = CiaccoCore::boot_desktop(paths, config, sink).map_err(|e| e.to_string())?;

    let library_scans_stopping = Arc::new(AtomicBool::new(false));
    #[cfg(windows)]
    let library_watch = {
        let weak_inner = Arc::downgrade(&inner);
        let stopping = Arc::clone(&library_scans_stopping);
        match LibraryWatchWorker::start(
            library_watch_exclusions(&inner.paths),
            ciacco_core::db::indexer::is_supported_audio_file,
            move |lease| {
                if let Some(inner) = weak_inner.upgrade() {
                    if spawn_library_scan(inner, Arc::clone(&stopping), false, Some(lease)).is_err()
                        && !stopping.load(Ordering::Acquire)
                    {
                        log::warn!("[DesktopFFI] Could not launch background library scan");
                    }
                }
            },
        ) {
            Ok(worker) => Some(worker),
            Err(_) => {
                log::warn!("[DesktopFFI] Automatic library watching is unavailable");
                None
            }
        }
    };
    #[cfg(windows)]
    let library_watch_preferred = inner.settings.get().library_auto_watch;
    Ok(Box::new(DesktopCore {
        inner,
        events,
        responses: Arc::new(Mutex::new(VecDeque::new())),
        requests: AtomicU64::new(0),
        artist_source_generation: Arc::new(AtomicU64::new(0)),
        artist_route_generation: Arc::new(AtomicU64::new(0)),
        artist_reads: Mutex::default(),
        plugin_play_cancel: Mutex::new(None),
        plugin_covers: Mutex::new(BTreeMap::new()),
        http: OnceLock::new(),
        media_controls: Mutex::new(None),
        discord: Arc::new(DiscordPresence::new()),
        library_scans_stopping,
        #[cfg(windows)]
        library_watch_requested: false,
        #[cfg(windows)]
        library_watch_preferred,
        #[cfg(windows)]
        library_watch,
    }))
}

pub fn agent_api_running(core: &DesktopCore) -> bool {
    core.inner.agent_api_running()
}

pub fn shutdown_core(core: &mut DesktopCore) {
    // The event pump may stop before QML releases its last view. Revoke this
    // owner's work before stopping its services, including lookups waiting for a slot.
    core.artist_source_generation.store(0, Ordering::Release);
    cancel_artist_route(core);
    let reads = core
        .artist_reads
        .get_mut()
        .unwrap_or_else(|p| p.into_inner());
    for live in std::mem::take(reads).into_values() {
        live.store(false, Ordering::Release);
    }
    core.library_scans_stopping.store(true, Ordering::Release);
    #[cfg(windows)]
    if let Some(watch) = &core.library_watch {
        watch.stop();
    }
    if let Some((_, cancellation)) = core
        .plugin_play_cancel
        .get_mut()
        .unwrap_or_else(|p| p.into_inner())
        .take()
    {
        cancellation.cancel();
    }
    let _ = core.discord.clear();
    *core
        .media_controls
        .get_mut()
        .unwrap_or_else(|p| p.into_inner()) = None;
    core.inner.shutdown();
}

pub fn dispatch_command_json(core: &DesktopCore, cmd_json: &str) -> String {
    let cmd = match serde_json::from_str::<PlayerCommand>(cmd_json) {
        Ok(cmd) => cmd,
        Err(err) => return err_json(format!("Invalid player command JSON: {err}")),
    };
    match core.inner.dispatch(cmd) {
        Ok(snapshot) => {
            sync_media_controls(core, &snapshot);
            ok_json(snapshot)
        }
        Err(err) => err_json(err),
    }
}

pub fn player_snapshot_json(core: &DesktopCore) -> String {
    let snapshot = core.inner.snapshot();
    serde_json::to_string(&snapshot).unwrap_or_else(|_| "{}".to_string())
}

pub fn player_queue_json(core: &DesktopCore) -> String {
    let queue = core.inner.player.queue();
    serde_json::to_string(&desktop_queue_rows(core, &queue)).unwrap_or_else(|_| "[]".to_string())
}

/// Desktop's live projection only. The source QueueItem is never edited, so
/// the markers cannot be written by the session or playlist serializers.
#[derive(Serialize)]
struct DesktopQueueRow<'a> {
    #[serde(flatten)]
    item: &'a QueueItem,
    #[serde(rename = "sessionOnly", skip_serializing_if = "Option::is_none")]
    session_only: Option<bool>,
    #[serde(rename = "autoAdded", skip_serializing_if = "Option::is_none")]
    auto_added: Option<bool>,
}

fn desktop_queue_rows<'a>(core: &DesktopCore, queue: &'a [QueueItem]) -> Vec<DesktopQueueRow<'a>> {
    let sources = core.inner.plugins.session_only_sources();
    let radio_entries = core.inner.player.queue_radio_entries();
    queue
        .iter()
        .map(|item| DesktopQueueRow {
            item,
            session_only: ciacco_core::plugins::is_session_only_uri(&item.path, &sources)
                .then_some(true),
            auto_added: radio_entries.contains(&item.entry_id).then_some(true),
        })
        .collect()
}

pub fn playback_progress_json(core: &DesktopCore) -> String {
    match core.inner.audio.get_progress() {
        Ok(progress) => serde_json::to_string(&progress).unwrap_or_else(|_| "{}".to_string()),
        Err(err) => {
            log::warn!("[DesktopFFI] Failed to read playback progress: {err}");
            "{}".to_string()
        }
    }
}

pub fn visual_meters(core: &DesktopCore) -> ffi::VisualMeters {
    match core.inner.audio.get_progress() {
        Ok(progress) => ffi::VisualMeters {
            playing: progress.is_playing && !progress.is_paused,
            track_id: progress.track_id.unwrap_or(-1),
            low: progress.level_low.max(0.0),
            mid: progress.level_mid.max(0.0),
            high: progress.level_high.max(0.0),
            kick: progress.kick_impulse.max(0.0),
            pan: progress.stereo_pan,
            mid_level: progress.meters.mid_level.max(0.0),
            side_level: progress.meters.side_level.max(0.0),
            transient: progress.meters.transient_strength.max(0.0),
            centroid: progress.meters.spectral_centroid.clamp(0.0, 1.0),
        },
        Err(err) => {
            log::warn!("[DesktopFFI] Failed to read visual meters: {err}");
            ffi::VisualMeters {
                playing: false,
                track_id: -1,
                low: 0.0,
                mid: 0.0,
                high: 0.0,
                kick: 0.0,
                pan: 0.0,
                mid_level: 0.0,
                side_level: 0.0,
                transient: 0.0,
                centroid: 0.5,
            }
        }
    }
}

pub fn patch_settings_json(core: &DesktopCore, patch_json: &str) -> String {
    let patch: SettingsPatch = match serde_json::from_str(patch_json) {
        Ok(patch) => patch,
        Err(err) => return err_json(format!("Invalid settings patch JSON: {err}")),
    };
    match core.inner.patch_settings(patch) {
        Ok(updated) => {
            if !updated.enable_discord_rich_presence || !updated.internet_enabled {
                let _ = core.discord.clear();
            }
            ok_json(updated)
        }
        Err(err) => err_json(err),
    }
}

pub fn toggle_saved_artist_json(
    core: &DesktopCore,
    name: &str,
    provider: &str,
    remote_id: &str,
) -> String {
    let artist = ciacco_core::models::SavedArtist {
        name: name.into(),
        provider_id: provider.into(),
        remote_id: remote_id.into(),
    };
    match core.inner.settings.toggle_saved_artist(artist) {
        Ok(updated) => ok_json(updated),
        Err(err) => err_json(err),
    }
}

pub fn replace_settings_json(core: &DesktopCore, settings_json: &str) -> String {
    let next: AppSettings = match serde_json::from_str(settings_json) {
        Ok(settings) => settings,
        Err(err) => return err_json(format!("Invalid settings JSON: {err}")),
    };
    match core.inner.settings.replace(next) {
        Ok(updated) => {
            // `Player::sync_settings` applies the output device and its EQ fallback.
            core.inner.player.sync_settings();
            if !updated.enable_discord_rich_presence || !updated.internet_enabled {
                let _ = core.discord.clear();
            }
            ok_json(updated)
        }
        Err(err) => err_json(err),
    }
}

pub fn jam_available(_core: &DesktopCore) -> bool {
    #[cfg(feature = "jam-loopback")]
    {
        _core.inner.agent_api_running()
    }
    #[cfg(not(feature = "jam-loopback"))]
    {
        false
    }
}

pub fn jam_host_json(_core: &DesktopCore, _action: &str, _body: &str) -> String {
    #[cfg(feature = "jam-loopback")]
    match _core.inner.jam_host(_action, _body.as_bytes()) {
        Ok(value) => ok_json(value),
        Err(err) => err_json(err),
    }
    #[cfg(not(feature = "jam-loopback"))]
    err_json("Sala de laboratorio desactivada")
}

pub fn settings_json(core: &DesktopCore) -> String {
    let settings = core.inner.settings.get();
    serde_json::to_string(&settings).unwrap_or_else(|_| "{}".to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DesktopLibrarySnapshot<'a> {
    #[serde(flatten)]
    snapshot: &'a ciacco_core::models::LibrarySnapshot,
    saved_plugin_tracks: BTreeMap<String, i64>,
}

fn filter_desktop_remote_tracks(
    core: &DesktopCore,
    tracks: &mut Vec<ciacco_core::models::RemoteLibraryTrack>,
) {
    tracks.retain_mut(|track| {
        let Ok(info) = core.inner.plugins.get_plugin(&track.plugin_id) else {
            return false;
        };
        if !info.enabled
            || !info
                .manifest
                .capabilities
                .contains(&PluginCapability::Stream)
        {
            return false;
        }
        let configured_base_url = info.config.get("baseUrl").and_then(|value| value.as_str());
        track.artwork_url = ciacco_core::plugins::public_catalog_artwork_for(
            &info.manifest,
            configured_base_url,
            track.artwork_url.take(),
        );
        !track.title.trim().is_empty() || !track.remote_id.trim().is_empty()
    });
}

pub fn library_snapshot_json(core: &DesktopCore) -> String {
    match core.inner.db.get_library_snapshot() {
        Ok(mut snapshot) => {
            filter_desktop_remote_tracks(core, &mut snapshot.remote_tracks);
            serde_json::to_string(&DesktopLibrarySnapshot {
                snapshot: &snapshot,
                saved_plugin_tracks: core.inner.db.saved_plugin_track_ids().unwrap_or_default(),
            })
            .unwrap_or_else(|_| "{}".to_string())
        }
        Err(err) => {
            log::warn!("[DesktopFFI] Failed to load library snapshot: {err}");
            "{}".to_string()
        }
    }
}

#[cfg(windows)]
fn library_watch_exclusions(paths: &AppPaths) -> Vec<PathBuf> {
    // No blanket Music/Playlists, AppData, profile, or OS temporary directory
    // exclusions: they can contain music that the user explicitly authorized.
    let mut excluded = vec![
        paths.cache.clone(),
        paths.logs.clone(),
        paths.plugins_dir(),
        paths.models_dir(),
        paths.downloads_dir(),
        ciacco_core::db::playlists::custom_playlists_dir(&paths.playlists),
        paths.db_path(),
        paths.settings_path(),
        paths.session_path(),
        paths.agent_info_path(),
    ];
    for suffix in ["-wal", "-shm", "-journal"] {
        let mut path = paths.db_path().into_os_string();
        path.push(suffix);
        excluded.push(PathBuf::from(path));
    }
    excluded
}

#[cfg(windows)]
fn authorized_watch_roots(core: &DesktopCore) -> Option<Vec<PathBuf>> {
    Some(
        core.inner
            .db
            .get_folders()
            .ok()?
            .into_iter()
            .filter(|folder| folder.show_in_collection)
            .map(|folder| PathBuf::from(folder.path))
            .collect(),
    )
}

#[cfg(windows)]
fn refresh_library_watch_roots(core: &DesktopCore) {
    if let Some(watch) = &core.library_watch {
        // Fail closed rather than continuing watches on stale DB authority.
        watch.replace_roots(authorized_watch_roots(core).unwrap_or_default());
    }
}

pub fn restore_library_watch_preference(core: &mut DesktopCore, preview: bool) {
    #[cfg(windows)]
    if !core.library_scans_stopping.load(Ordering::Acquire) {
        if let Some(watch) = &core.library_watch {
            watch.request_platform_probe();
            if core.library_watch_preferred || preview {
                if let Some(roots) = authorized_watch_roots(core) {
                    watch.replace_roots(roots);
                    core.library_watch_requested = true;
                } else {
                    log::warn!("[DesktopFFI] Could not restore automatic library watching");
                }
            }
        }
    }
    #[cfg(not(windows))]
    let _ = (core, preview);
}

#[cfg(windows)]
fn change_library_watch_preference(
    core: &mut DesktopCore,
    enabled: bool,
) -> Result<(), &'static str> {
    if core.library_scans_stopping.load(Ordering::Acquire) {
        return Err("stopping");
    }
    let roots = if enabled {
        let watch = core.library_watch.as_ref().ok_or("worker_unavailable")?;
        match watch.support() {
            WatchSupport::Pending => return Err("pending"),
            WatchSupport::Unsupported => return Err("unsupported"),
            WatchSupport::Failed => return Err("worker_unavailable"),
            WatchSupport::Available => {}
        }
        authorized_watch_roots(core).ok_or("folders_unavailable")?
    } else {
        Vec::new()
    };
    // FFI's exclusive borrow serializes this transaction with shutdown.
    // Nothing changes in the accepted plan if the atomic settings save fails.
    core.inner
        .settings
        .set_library_auto_watch(enabled)
        .map_err(|_| "save_failed")?;
    if let Some(watch) = &core.library_watch {
        watch.replace_roots(roots);
    }
    core.library_watch_requested = enabled;
    core.library_watch_preferred = enabled;
    Ok(())
}

pub fn set_library_watch_preference_json(core: &mut DesktopCore, enabled: bool) -> String {
    #[cfg(windows)]
    let result = change_library_watch_preference(core, enabled);
    #[cfg(not(windows))]
    let result: Result<(), &str> = {
        let _ = enabled;
        Err("unsupported")
    };
    serde_json::json!({
        "ok": result.is_ok(),
        "code": result.err().unwrap_or_default(),
        "status": library_watch_status(core),
    })
    .to_string()
}

fn library_watch_status(core: &DesktopCore) -> serde_json::Value {
    #[cfg(windows)]
    {
        let preferred = core.library_watch_preferred;
        let requested =
            core.library_watch_requested && !core.library_scans_stopping.load(Ordering::Acquire);
        let worker = core.library_watch.as_ref();
        let support = worker.map_or(WatchSupport::Failed, LibraryWatchWorker::support);
        let active = requested && support == WatchSupport::Available;
        // Aggregates only: no folder paths or OS error descriptions cross FFI.
        let counts = if active {
            worker.map_or_else(WatchCounts::default, LibraryWatchWorker::counts)
        } else {
            WatchCounts::default()
        };
        let support_name = match support {
            WatchSupport::Pending => "pending",
            WatchSupport::Available => "available",
            WatchSupport::Unsupported => "unsupported",
            WatchSupport::Failed => "failed",
        };
        serde_json::json!({
            "available": worker.is_some(), "preferred": preferred, "active": active,
            "enabled": active, "support": support_name,
            "pending": counts.pending || (requested && support == WatchSupport::Pending),
            "watching": counts.watching, "missing": counts.missing,
            "unsupported": counts.unsupported, "failed": counts.failed,
        })
    }
    #[cfg(not(windows))]
    {
        let _ = core;
        serde_json::json!({
            "available": false, "preferred": false, "active": false, "enabled": false,
            "support": "unsupported", "pending": false,
            "watching": 0, "missing": 0, "unsupported": 0, "failed": 0,
        })
    }
}

pub fn library_watch_status_json(core: &DesktopCore) -> String {
    library_watch_status(core).to_string()
}

pub fn library_add_folder_json(core: &DesktopCore, path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return err_json("La carpeta no puede estar vacía");
    }
    if !Path::new(trimmed).is_dir() {
        return err_json(format!("La carpeta no existe: {trimmed}"));
    }
    match core.inner.db.add_folder(trimmed) {
        Ok(folder) => {
            #[cfg(windows)]
            if core.library_watch_requested {
                refresh_library_watch_roots(core);
            }
            match core.inner.db.get_folders() {
                Ok(folders) => ok_json(serde_json::json!({
                    "folder": folder,
                    "libraryPatch": {"folders": folders},
                })),
                Err(err) => err_json(err),
            }
        }
        Err(err) => err_json(err),
    }
}

pub fn library_remove_folder_json(core: &DesktopCore, folder_id: i64) -> String {
    match core.inner.db.remove_folder(folder_id) {
        Ok(()) => {
            #[cfg(windows)]
            if core.library_watch_requested {
                refresh_library_watch_roots(core);
            }
            // Removing the last owning folder can delete tracks, mappings and aggregates.
            // The bridge must refresh through the canonical, provider-filtered path.
            ok_json(serde_json::json!({"reloadLibrary": true}))
        }
        Err(err) => err_json(err),
    }
}

pub fn start_library_scan(core: &DesktopCore, full: bool) -> String {
    #[cfg(windows)]
    let lease = if let Some(watch) = &core.library_watch {
        match watch.try_start_manual() {
            Ok(lease) => Some(lease),
            Err(ManualScanError::Busy) => {
                return err_json("Ya hay un escaneo de biblioteca en curso")
            }
            Err(ManualScanError::Stopped) => return err_json("La biblioteca se está cerrando"),
        }
    } else {
        None
    };
    match spawn_library_scan(
        Arc::clone(&core.inner),
        Arc::clone(&core.library_scans_stopping),
        full,
        #[cfg(windows)]
        lease,
    ) {
        Ok(job_id) => ok_json(serde_json::json!({ "jobId": job_id })),
        Err(err) => err_json(err),
    }
}

fn spawn_library_scan(
    inner: Arc<CiaccoCore>,
    stopping: Arc<AtomicBool>,
    full: bool,
    #[cfg(windows)] mut lease: Option<ScanLease>,
) -> Result<String, String> {
    if stopping.load(Ordering::Acquire) {
        return Err("La biblioteca se está cerrando".into());
    }
    let (job_id, token) = inner.jobs.create("library-scan", None, None);
    let jobs = Arc::clone(&inner.jobs);
    let jobs_on_failure = Arc::clone(&jobs);
    let worker_job_id = job_id.clone();
    let spawn = std::thread::Builder::new()
        .name("ciacco-library-scan".to_string())
        .spawn(move || {
            // Shutdown can race the job's creation. A late queued job is
            // cancelled before jobs.start or touching the library.
            if stopping.load(Ordering::Acquire) {
                jobs.cancel(&worker_job_id);
                return;
            }
            #[cfg(windows)]
            if lease.as_mut().is_some_and(|lease| !lease.begin()) {
                jobs.cancel(&worker_job_id);
                return;
            }
            #[cfg(windows)]
            let watched = lease.as_ref().and_then(ScanLease::watched_roots);
            #[cfg(windows)]
            if watched.as_ref().is_some_and(|roots| roots.is_empty()) {
                jobs.cancel(&worker_job_id);
                return;
            }
            if stopping.load(Ordering::Acquire) {
                jobs.cancel(&worker_job_id);
                return;
            }
            if !jobs.start(&worker_job_id) {
                return;
            }
            let progress =
                |fraction, message: &str| jobs.progress(&worker_job_id, fraction, message);
            #[cfg(windows)]
            let (automatic, result) = if let Some(roots) = watched {
                (
                    true,
                    inner.indexer.scan_watched_library_sync(
                        &inner.db,
                        &roots,
                        &library_watch_exclusions(&inner.paths),
                        &token,
                        progress,
                    ),
                )
            } else {
                (
                    false,
                    inner
                        .indexer
                        .scan_library_sync(&inner.db, full, &token, progress),
                )
            };
            #[cfg(not(windows))]
            let (automatic, result) = (
                false,
                inner
                    .indexer
                    .scan_library_sync(&inner.db, full, &token, progress),
            );
            match result {
                Ok(count) => {
                    inner.sink.emit(CoreEvent::LibraryUpdated);
                    jobs.progress(
                        &worker_job_id,
                        0.95,
                        &format!("{count} pistas indexadas o actualizadas"),
                    );
                    if !automatic
                        && !stopping.load(Ordering::Acquire)
                        && inner.settings.get().auto_analyze_library
                        && !token.is_cancelled()
                    {
                        match inner.analyze_library(false) {
                            Ok(analysis_job) => {
                                log::info!("[DesktopFFI] Library analysis queued as {analysis_job}")
                            }
                            Err(err) => {
                                log::warn!("[DesktopFFI] Failed to queue library analysis: {err}")
                            }
                        }
                    }
                    jobs.complete(&worker_job_id);
                    #[cfg(windows)]
                    if let Some(lease) = lease.take() {
                        lease.finish(ScanOutcome::Completed);
                    }
                }
                Err(err) => {
                    #[cfg(windows)]
                    drop(lease.take());
                    if automatic {
                        jobs.fail(
                            &worker_job_id,
                            "No se pudo actualizar la biblioteca automáticamente",
                        );
                    } else {
                        jobs.fail(&worker_job_id, &err.to_string());
                    }
                }
            }
        });
    match spawn {
        Ok(_) => Ok(job_id),
        Err(err) => {
            jobs_on_failure.fail(&job_id, &err.to_string());
            Err(format!("No se pudo iniciar el escaneo: {err}"))
        }
    }
}

pub fn analyze_library_json(core: &DesktopCore, force: bool) -> String {
    match core.inner.analyze_library(force) {
        Ok(job_id) => ok_json(job_id),
        Err(err) => err_json(err),
    }
}

#[cfg(target_os = "windows")]
fn install_mood_model(inner: &CiaccoCore) -> Result<(), String> {
    inner.install_mood_model().map_err(|err| err.to_string())
}

#[cfg(not(target_os = "windows"))]
fn install_mood_model(_inner: &CiaccoCore) -> Result<(), String> {
    Err("Mood CLAP solo está disponible en Windows".to_string())
}

pub fn start_mood_install(core: &DesktopCore) -> String {
    let request_id = core.requests.fetch_add(1, Ordering::Relaxed) + 1;
    let inner = Arc::clone(&core.inner);
    let responses = Arc::clone(&core.responses);
    let (job_id, token) = core.inner.jobs.create("mood-install", None, None);
    let worker_job_id = job_id.clone();
    let worker_responses = Arc::clone(&responses);

    let spawn = std::thread::Builder::new()
        .name("ciacco-mood-install".to_string())
        .spawn(move || {
            let jobs = Arc::clone(&inner.jobs);
            jobs.start(&worker_job_id);
            jobs.progress(&worker_job_id, 0.03, "Descargando modelo Mood CLAP");
            let outcome = (|| -> Result<String, String> {
                install_mood_model(&inner)?;
                if token.is_cancelled() {
                    return Err("Instalación cancelada".to_string());
                }
                jobs.progress(&worker_job_id, 0.95, "Modelo listo; análisis en cola");
                inner.analyze_library(true).map_err(|err| err.to_string())
            })();

            let response = match outcome {
                Ok(analysis_job_id) => {
                    jobs.complete(&worker_job_id);
                    AsyncResponse {
                        id: request_id,
                        kind: "moodInstall".to_string(),
                        data: Some(serde_json::json!({
                            "analysisJobId": analysis_job_id,
                        })),
                        error: None,
                    }
                }
                Err(error) => {
                    if token.is_cancelled() {
                        jobs.cancel(&worker_job_id);
                    } else {
                        jobs.fail(&worker_job_id, &error);
                    }
                    AsyncResponse {
                        id: request_id,
                        kind: "moodInstall".to_string(),
                        data: None,
                        error: Some(error),
                    }
                }
            };
            if let Ok(mut guard) = worker_responses.lock() {
                guard.push_back(response);
            }
        });

    match spawn {
        Ok(_) => request_started(request_id, "moodInstall"),
        Err(err) => {
            core.inner.jobs.fail(&job_id, &err.to_string());
            err_json(format!("No se pudo iniciar la instalación de Mood: {err}"))
        }
    }
}

pub fn set_track_rating_json(core: &DesktopCore, track_id: i64, rating: i32) -> String {
    match core.inner.db.set_track_rating(track_id, rating) {
        Ok(()) => track_json_after_update(core, track_id),
        Err(err) => err_json(err),
    }
}

pub fn set_track_love_json(core: &DesktopCore, track_id: i64, love: i32) -> String {
    match core.inner.db.set_track_love(track_id, love) {
        Ok(()) => track_json_after_update(core, track_id),
        Err(err) => err_json(err),
    }
}

pub fn track_eq_override_json(core: &DesktopCore, track_id: i64) -> String {
    let hash = match core.inner.db.get_audio_hash(track_id) {
        Ok(Some(hash)) => hash,
        Ok(None) => {
            return ok_json(serde_json::json!({ "audioHash": null, "eq": null }));
        }
        Err(err) => return err_json(err),
    };
    match core.inner.db.get_track_eq_override(&hash) {
        Ok(eq) => ok_json(serde_json::json!({ "audioHash": hash, "eq": eq })),
        Err(err) => err_json(err),
    }
}

pub fn save_track_eq_override_json(core: &DesktopCore, track_id: i64, eq_json: &str) -> String {
    let mut eq = match serde_json::from_str::<EqSettings>(eq_json) {
        Ok(eq) => eq,
        Err(err) => return err_json(format!("Invalid EQ settings: {err}")),
    };
    ciacco_core::audio::eq::normalize_eq_settings(&mut eq);
    let hash = match core.inner.db.get_audio_hash(track_id) {
        Ok(Some(hash)) => hash,
        Ok(None) => return err_json("La pista no tiene hash de audio"),
        Err(err) => return err_json(err),
    };
    match core.inner.db.save_track_eq_override(&hash, &eq) {
        Ok(()) => {
            core.inner.player.sync_settings();
            ok_json(true)
        }
        Err(err) => err_json(err),
    }
}

pub fn delete_track_eq_override_json(core: &DesktopCore, track_id: i64) -> String {
    let hash = match core.inner.db.get_audio_hash(track_id) {
        Ok(Some(hash)) => hash,
        Ok(None) => return ok_json(true),
        Err(err) => return err_json(err),
    };
    match core.inner.db.delete_track_eq_override(&hash) {
        Ok(()) => {
            core.inner.player.sync_settings();
            ok_json(true)
        }
        Err(err) => err_json(err),
    }
}

fn track_json_after_update(core: &DesktopCore, track_id: i64) -> String {
    core.inner.sink.emit(CoreEvent::LibraryUpdated);
    match core.inner.db.get_track_by_id(track_id) {
        Ok(Some(track)) => ok_json(track),
        Ok(None) => err_json("La pista ya no existe"),
        Err(err) => err_json(err),
    }
}

fn ids_from_json(ids_json: &str) -> Result<Vec<i64>, String> {
    serde_json::from_str::<Vec<i64>>(ids_json)
        .map_err(|err| format!("Invalid track id list: {err}"))
}

fn tracks_for_ids(core: &DesktopCore, ids: &[i64]) -> Vec<Track> {
    let by_id = match core.inner.db.get_tracks_by_ids(ids) {
        Ok(map) => map,
        Err(_) => return Vec::new(),
    };
    ids.iter().filter_map(|id| by_id.get(id).cloned()).collect()
}

fn resolve_playing_rows(
    core: &DesktopCore,
    ids: Vec<i64>,
    start_index: usize,
) -> Result<(Vec<Track>, usize), String> {
    if start_index >= ids.len() {
        return Err("La posición seleccionada no existe".into());
    }
    let by_id = core
        .inner
        .db
        .get_tracks_by_ids(&ids)
        .map_err(|err| err.to_string())?;
    let mut tracks = Vec::with_capacity(ids.len());
    let mut resolved_index = None;
    for (index, id) in ids.into_iter().enumerate() {
        match by_id.get(&id) {
            Some(track) => {
                if index == start_index {
                    resolved_index = Some(tracks.len());
                }
                tracks.push(track.clone());
            }
            None if index == start_index => return Err("La pista seleccionada ya no existe".into()),
            None => {}
        }
    }
    let index = resolved_index.ok_or_else(|| "La pista seleccionada ya no existe".to_string())?;
    Ok((tracks, index))
}

pub fn play_tracks_json(core: &DesktopCore, ids_json: &str, start_index: usize) -> String {
    let (tracks, index) = match ids_from_json(ids_json)
        .and_then(|ids| resolve_playing_rows(core, ids, start_index))
    {
        Ok(result) => result,
        Err(err) => return err_json(err),
    };
    match core.inner.player.play_queue(tracks, index) {
        Ok(snapshot) => ok_json(snapshot),
        Err(err) => err_json(err),
    }
}

fn local_station_candidates(
    core: &DesktopCore,
    candidates_json: &str,
) -> Result<Vec<Track>, String> {
    let ids = ids_from_json(candidates_json)?;
    if ids.len() >= ciacco_core::player::LOCAL_STATION_LIMIT {
        return Err("Demasiadas pistas para la cola local".into());
    }
    Ok(tracks_for_ids(core, &ids))
}

pub fn play_local_station_json(core: &DesktopCore, track_id: i64, candidates_json: &str) -> String {
    let candidates = match local_station_candidates(core, candidates_json) {
        Ok(tracks) => tracks,
        Err(err) => return err_json(err),
    };
    let track = match core.inner.db.get_track_by_id(track_id) {
        Ok(Some(track)) => track,
        Ok(None) => return err_json("La pista seleccionada ya no existe"),
        Err(err) => return err_json(err),
    };
    match core.inner.player.play_local_station(track, candidates) {
        Ok(snapshot) => ok_json(snapshot),
        Err(err) => err_json(err),
    }
}

pub fn play_local_context_json(
    core: &DesktopCore,
    ids_json: &str,
    start_index: usize,
    candidates_json: &str,
) -> String {
    let (tracks, index) = match ids_from_json(ids_json)
        .and_then(|ids| resolve_playing_rows(core, ids, start_index))
    {
        Ok(result) => result,
        Err(err) => return err_json(err),
    };
    let candidates = match local_station_candidates(core, candidates_json) {
        Ok(tracks) => tracks,
        Err(err) => return err_json(err),
    };
    match core
        .inner
        .player
        .play_local_station_from_row(tracks, index, candidates)
    {
        Ok(snapshot) => ok_json(snapshot),
        Err(err) => err_json(err),
    }
}

pub fn enqueue_tracks_json(core: &DesktopCore, ids_json: &str) -> String {
    let ids = match ids_from_json(ids_json) {
        Ok(ids) => ids,
        Err(err) => return err_json(err),
    };
    let tracks = tracks_for_ids(core, &ids);
    if tracks.is_empty() {
        return err_json("No hay pistas que añadir a la cola");
    }
    match core.inner.player.enqueue(tracks) {
        Ok(snapshot) => ok_json(snapshot),
        Err(err) => err_json(err),
    }
}

fn queue_payload(core: &DesktopCore, snapshot: PlayerSnapshot) -> String {
    let queue = core.inner.player.queue();
    queue_payload_with_rows(core, snapshot, &queue)
}

fn queue_payload_with_rows(
    core: &DesktopCore,
    snapshot: PlayerSnapshot,
    queue: &[QueueItem],
) -> String {
    ok_json(serde_json::json!({
        "snapshot": snapshot,
        "queue": desktop_queue_rows(core, queue),
    }))
}

pub fn queue_play_index_json(core: &DesktopCore, index: usize) -> String {
    match core.inner.player.play_queue_index(index) {
        Ok(snapshot) => {
            sync_media_controls(core, &snapshot);
            queue_payload(core, snapshot)
        }
        Err(err) => err_json(err),
    }
}

pub fn queue_remove_json(core: &DesktopCore, index: usize) -> String {
    match core.inner.player.remove_from_queue(index) {
        Ok(snapshot) => queue_payload(core, snapshot),
        Err(err) => err_json(err),
    }
}

pub fn queue_move_json(core: &DesktopCore, from: usize, to: usize) -> String {
    match core.inner.player.move_in_queue(from, to) {
        Ok(snapshot) => queue_payload(core, snapshot),
        Err(err) => err_json(err),
    }
}

pub fn queue_clear_json(core: &DesktopCore) -> String {
    match core.inner.player.clear_queue() {
        Ok(snapshot) => queue_payload(core, snapshot),
        Err(err) => err_json(err),
    }
}

pub fn queue_clear_except_current_json(core: &DesktopCore) -> String {
    match core.inner.player.clear_queue_except_current() {
        Ok((snapshot, queue)) => queue_payload_with_rows(core, snapshot, &queue),
        Err(ciacco_core::CoreError::Conflict(message)) => err_json(message),
        Err(err) => err_json(err),
    }
}

fn track_for_path(core: &DesktopCore, path: &str) -> Result<Track, String> {
    if path.trim().is_empty() {
        return Err("Ruta de archivo vacía".to_string());
    }
    if let Ok(Some(track)) = core.inner.db.get_track_by_path(path) {
        return Ok(track);
    }
    let file_path = Path::new(path);
    if !file_path.is_file() {
        return Err(format!("Archivo no encontrado: {path}"));
    }
    let file_name = file_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_string();
    let title = file_path
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or(&file_name)
        .to_string();
    Ok(Track {
        path: path.to_string(),
        file_name,
        title,
        ..Track::default()
    })
}

pub fn play_path_json(core: &DesktopCore, path: &str) -> String {
    core.inner.db.allow_opened_path(path);
    let track = match track_for_path(core, path) {
        Ok(track) => track,
        Err(err) => return err_json(err),
    };
    match core.inner.player.play_queue(vec![track], 0) {
        Ok(snapshot) => queue_payload(core, snapshot),
        Err(err) => err_json(err),
    }
}

pub fn open_paths_json(core: &DesktopCore, paths_json: &str) -> String {
    let paths = match serde_json::from_str::<Vec<String>>(paths_json) {
        Ok(paths) => paths,
        Err(err) => return err_json(format!("Invalid path list: {err}")),
    };
    let mut tracks = Vec::new();
    for path in paths {
        core.inner.db.allow_opened_path(&path);
        match track_for_path(core, &path) {
            Ok(track) => tracks.push(track),
            Err(err) => log::warn!("[DesktopFFI] Skipping opened file: {err}"),
        }
    }
    let Some(first) = tracks.first().cloned() else {
        return err_json("No se pudo abrir ningún archivo de audio");
    };
    let rest: Vec<Track> = tracks.into_iter().skip(1).collect();
    match core.inner.player.play_queue(vec![first], 0) {
        Ok(_) => {
            if !rest.is_empty() {
                let _ = core.inner.player.enqueue(rest);
            }
            let snapshot = core.inner.snapshot();
            queue_payload(core, snapshot)
        }
        Err(err) => err_json(err),
    }
}

pub fn poll_events_json(core: &DesktopCore) -> String {
    let drained = core.events.drain();
    if drained.is_empty() {
        return "[]".to_string();
    }
    let mut updated_tracks = HashSet::new();
    let values: Vec<serde_json::Value> = drained
        .into_iter()
        .filter_map(|event| match event {
            CoreEvent::TrackStatisticsChanged { track_id } => updated_tracks
                .insert(track_id)
                .then(|| track_statistics_event(core, track_id))
                .flatten(),
            other => serialize_core_event(other),
        })
        .collect();
    serde_json::to_string(&values).unwrap_or_else(|_| "[]".to_string())
}

fn track_statistics_event(core: &DesktopCore, track_id: i64) -> Option<serde_json::Value> {
    // Read the latest row once per poll, not the state at the time of the
    // event. The track may have played again or been removed in the meantime.
    let track = match core.inner.db.get_track_by_id(track_id) {
        Ok(Some(track)) => track,
        Ok(None) => return None,
        Err(err) => {
            log::warn!("[DesktopFFI] Failed to read statistics for track {track_id}: {err}");
            return None;
        }
    };
    Some(serde_json::json!({
        "event": "track_statistics_changed",
        "track": {
            "id": track.id,
            "path": track.path,
            "playCount": track.play_count,
            "skipCount": track.skip_count,
            "dateLastPlayed": track.date_last_played,
        },
    }))
}

fn serialize_core_event(event: CoreEvent) -> Option<serde_json::Value> {
    match event {
        // CoreEvent uses #[serde(tag = "event")], so serde cannot flatten a bare String newtype.
        CoreEvent::MediaControlAction(action) => Some(serde_json::json!({
            "event": "media_control_action",
            "action": action,
        })),
        other => match serde_json::to_value(other) {
            Ok(val) => Some(val),
            Err(err) => {
                log::warn!("[DesktopFFI] Failed to serialize CoreEvent: {err}");
                None
            }
        },
    }
}

pub fn poll_responses_json(core: &DesktopCore) -> String {
    let drained = {
        let mut guard = core.responses.lock().unwrap_or_else(|p| p.into_inner());
        if guard.is_empty() {
            return "[]".to_string();
        }
        guard.drain(..).collect::<Vec<_>>()
    };
    {
        let mut reads = core.artist_reads.lock().unwrap_or_else(|p| p.into_inner());
        for response in &drained {
            reads.remove(&response.id);
        }
    }
    {
        let mut pending = core
            .plugin_play_cancel
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        if pending
            .as_ref()
            .is_some_and(|(id, _)| drained.iter().any(|reply| reply.id == *id))
        {
            pending.take();
        }
    }
    if drained
        .iter()
        .any(|reply| reply.kind == "plugin_play" && reply.error.is_none())
    {
        // Update Windows media metadata on the UI thread from the current
        // snapshot, not from a delayed result that may now be stale.
        sync_media_controls(core, &core.inner.snapshot());
    }
    serde_json::to_string(&drained).unwrap_or_else(|_| "[]".to_string())
}

pub fn jobs_json(core: &DesktopCore) -> String {
    serde_json::to_string(&core.inner.jobs.list()).unwrap_or_else(|_| "[]".to_string())
}

pub fn cancel_job_json(core: &DesktopCore, job_id: &str) -> String {
    let cancelled = core.inner.jobs.cancel(job_id);
    #[cfg(target_os = "windows")]
    if cancelled
        && core
            .inner
            .jobs
            .get(job_id)
            .is_some_and(|job| job.kind == "align-library")
    {
        ciacco_core::integrations::local_align::request_cancel();
    }
    ok_json(serde_json::json!({
        "cancelled": cancelled,
    }))
}

#[cfg(target_os = "windows")]
fn parse_local_sync_plan(
    plan: &str,
    fallback: ciacco_core::models::LocalSyncPlan,
) -> Result<ciacco_core::models::LocalSyncPlan, String> {
    use ciacco_core::models::LocalSyncPlan;
    match plan.trim().to_ascii_lowercase().as_str() {
        "" => Ok(fallback),
        "lite" => Ok(LocalSyncPlan::Lite),
        "basic" => Ok(LocalSyncPlan::Basic),
        "medium" => Ok(LocalSyncPlan::Medium),
        "auto" => Ok(LocalSyncPlan::Auto),
        other => Err(format!("Plan de alineado desconocido: {other}")),
    }
}

pub fn local_align_status_json(core: &DesktopCore, plan: &str) -> String {
    let settings = core.inner.settings.get();
    #[cfg(target_os = "windows")]
    {
        let plan = match parse_local_sync_plan(plan, settings.local_sync_plan) {
            Ok(plan) => plan,
            Err(err) => return err_json(err),
        };
        ok_json(ciacco_core::integrations::local_align::status(
            &core.inner.paths.app_data,
            plan,
            &settings.whisper_model_id,
        ))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (core, plan, settings);
        ok_json(ciacco_core::models::LocalAlignStatus {
            supported: false,
            state: "unavailable".to_string(),
            ..Default::default()
        })
    }
}

pub fn local_align_prepare_request(core: &DesktopCore, plan: &str) -> String {
    #[cfg(target_os = "windows")]
    {
        let settings = core.inner.settings.get();
        let plan = match parse_local_sync_plan(plan, settings.local_sync_plan) {
            Ok(plan) => plan,
            Err(err) => return err_json(err),
        };
        let app_data = core.inner.paths.app_data.clone();
        let selected = settings.whisper_model_id.clone();
        let internet = core.inner.settings.internet().clone();
        let result = spawn_async(core, "localAlignPrepare", async move {
            let status = ciacco_core::integrations::with_internet_access(
                &internet,
                ciacco_core::integrations::local_align::prepare_runtime(&app_data, plan, &selected),
            )
            .await?;
            serde_json::to_value(status).map_err(|err| err.to_string())
        });
        match result {
            Ok(id) => request_started(id, "localAlignPrepare"),
            Err(err) => err_json(err),
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (core, plan);
        err_json("El motor de letras local solo está disponible en Windows por ahora")
    }
}

pub fn local_align_cancel_download(core: &DesktopCore) -> bool {
    let _ = core;
    #[cfg(target_os = "windows")]
    {
        ciacco_core::integrations::local_align::request_cancel();
        true
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

pub fn local_align_remove_request(core: &DesktopCore) -> String {
    #[cfg(target_os = "windows")]
    {
        let app_data = core.inner.paths.app_data.clone();
        let result = spawn_async(core, "localAlignRemove", async move {
            let status = ciacco_core::integrations::local_align::remove_runtime(&app_data).await?;
            serde_json::to_value(status).map_err(|err| err.to_string())
        });
        match result {
            Ok(id) => request_started(id, "localAlignRemove"),
            Err(err) => err_json(err),
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = core;
        err_json("El motor de letras local solo está disponible en Windows por ahora")
    }
}

pub fn start_local_align_library_json(core: &DesktopCore) -> String {
    #[cfg(target_os = "windows")]
    {
        let tracks = match core.inner.db.get_tracks(None) {
            Ok(tracks) => tracks,
            Err(err) => return err_json(err),
        };
        if tracks.is_empty() {
            return err_json("La biblioteca todavía no tiene canciones");
        }
        let (job_id, token) = core.inner.jobs.create("align-library", None, None);
        let worker_job_id = job_id.clone();
        let inner = Arc::clone(&core.inner);
        let spawn = std::thread::Builder::new()
            .name("ciacco-align-library".to_string())
            .spawn(move || {
                let jobs = Arc::clone(&inner.jobs);
                jobs.start(&worker_job_id);
                let settings = inner.settings.get();
                let plan = settings.local_sync_plan;
                let total = tracks.len().max(1);
                let mut done = 0usize;
                let mut created = 0usize;
                let mut skipped = 0usize;
                let mut failed = 0usize;
                let outcome: Result<(), String> = (|| {
                    let runtime = inner.ensure_runtime().map_err(|err| err.to_string())?;
                    runtime.block_on(async {
                        for track in tracks {
                            if token.is_cancelled() {
                                break;
                            }
                            let title = if track.title.trim().is_empty() {
                                track.path.clone()
                            } else {
                                track.title.clone()
                            };
                            let reference = match inner
                                .integrations
                                .get_lyrics(
                                    &track,
                                    Some(inner.db.as_ref()),
                                    settings.download_lyrics_online,
                                    false,
                                    false,
                                )
                                .await
                            {
                                Ok(lyrics) => Some(lyrics),
                                Err(err) => {
                                    log::warn!(
                                        "[Lyrics] Library alignment could not load a reference: {err}"
                                    );
                                    None
                                }
                            };
                            match reference {
                                None => failed += 1,
                                Some(reference)
                                    if reference.has_word_timing
                                        || (reference.text.trim().is_empty()
                                            && plan == ciacco_core::models::LocalSyncPlan::Lite) =>
                                {
                                    skipped += 1;
                                }
                                Some(reference) => {
                                    match ciacco_core::integrations::with_internet_access(
                                        inner.settings.internet(), ciacco_core::integrations::align_track_local(
                                        &inner.paths.app_data,
                                        inner.db.as_ref(),
                                        track,
                                        reference.text,
                                        reference.lines,
                                        settings.save_lyrics_to_lrc,
                                        plan,
                                        settings.local_lyrics_repair,
                                        &settings.whisper_model_id,
                                    ))
                                    .await
                                    {
                                        Ok(result) => {
                                            if result.created_lyrics {
                                                created += 1;
                                            }
                                        }
                                        Err(err) => {
                                            log::warn!(
                                                "[Lyrics] Library alignment failed for {title}: {err}"
                                            );
                                            failed += 1;
                                        }
                                    }
                                }
                            }
                            done += 1;
                            if token.is_cancelled() {
                                break;
                            }
                            jobs.progress(
                                &worker_job_id,
                                done as f32 / total as f32,
                                &format!("{done}/{total} · {title}"),
                            );
                        }
                    });
                    Ok(())
                })();
                if token.is_cancelled() {
                    return;
                }
                match outcome {
                    Ok(()) => {
                        jobs.progress(
                            &worker_job_id,
                            1.0,
                            &format!(
                                "Análisis terminado: {done}/{total} · {created} creadas · {skipped} omitidas · {failed} fallos"
                            ),
                        );
                        jobs.complete(&worker_job_id);
                    }
                    Err(err) => {
                        jobs.fail(&worker_job_id, &err);
                    }
                }
            });
        match spawn {
            Ok(_) => ok_json(serde_json::json!({ "jobId": job_id })),
            Err(err) => {
                core.inner.jobs.fail(&job_id, &err.to_string());
                err_json(format!("No se pudo iniciar el análisis de letras: {err}"))
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = core;
        err_json("El motor de letras local solo está disponible en Windows por ahora")
    }
}

pub fn output_devices_json() -> String {
    serde_json::to_string(&ciacco_core::audio::list_output_devices())
        .unwrap_or_else(|_| "[]".to_string())
}

pub fn cover_palette_json(core: &DesktopCore, artwork_path: &str) -> String {
    match core.inner.integrations.extract_accent_palette(artwork_path) {
        Ok(Some(palette)) => ok_json(palette),
        Ok(None) => ok_json(serde_json::Value::Null),
        Err(err) => err_json(err),
    }
}

pub fn cover_palette_request(core: &DesktopCore, artwork_path: &str) -> String {
    let path = artwork_path.trim().to_string();
    if path.is_empty() {
        return err_json("La ruta de portada no puede estar vacía");
    }
    let integrations = Arc::clone(&core.inner.integrations);
    let result = spawn_async(core, "coverPalette", async move {
        let palette =
            tokio::task::spawn_blocking(move || integrations.extract_accent_palette(&path))
                .await
                .map_err(|err| err.to_string())?
                .map_err(|err| err.to_string())?;
        match palette {
            Some(value) => serde_json::to_value(value).map_err(|err| err.to_string()),
            None => Ok(serde_json::Value::Null),
        }
    });
    match result {
        Ok(id) => request_started(id, "coverPalette"),
        Err(err) => err_json(err),
    }
}

pub fn similar_tracks_json(core: &DesktopCore, track_id: i64, limit: usize) -> String {
    match core
        .inner
        .db
        .find_similar_tracks(track_id, limit.clamp(1, 50))
    {
        Ok(items) => ok_json(items),
        Err(err) => err_json(err),
    }
}

fn spawn_async<F>(core: &DesktopCore, kind: &'static str, future: F) -> Result<u64, String>
where
    F: std::future::Future<Output = Result<serde_json::Value, String>> + Send + 'static,
{
    let id = core.requests.fetch_add(1, Ordering::Relaxed) + 1;
    let responses = Arc::clone(&core.responses);
    let runtime = core.inner.ensure_runtime().map_err(|err| err.to_string())?;
    runtime.spawn(async move {
        let response = match future.await {
            Ok(data) => AsyncResponse {
                id,
                kind: kind.to_string(),
                data: Some(data),
                error: None,
            },
            Err(error) => AsyncResponse {
                id,
                kind: kind.to_string(),
                data: None,
                error: Some(error),
            },
        };
        if let Ok(mut guard) = responses.lock() {
            guard.push_back(response);
        }
    });
    Ok(id)
}

fn request_started(id: u64, kind: &str) -> String {
    ok_json(serde_json::json!({
        "requestId": id,
        "kind": kind,
    }))
}

// Each component releases only its own browse ID; two tabs can legitimately
// ask for the exact same provider/artist without sharing cancellation.
fn spawn_artist_read<F>(
    core: &DesktopCore,
    kind: &'static str,
    task: impl FnOnce(Arc<AtomicBool>) -> F,
) -> Result<u64, String>
where
    F: std::future::Future<Output = Result<serde_json::Value, String>> + Send + 'static,
{
    let live = Arc::new(AtomicBool::new(true));
    let mut reads = core.artist_reads.lock().unwrap_or_else(|p| p.into_inner());
    let id = spawn_async(core, kind, task(live.clone()))?;
    reads.insert(id, live);
    Ok(id)
}

pub fn cancel_artist_read(core: &DesktopCore, id: u64) {
    if let Some(live) = core
        .artist_reads
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .remove(&id)
    {
        live.store(false, Ordering::Release);
    }
}

pub fn lyrics_request(core: &DesktopCore, track_id: i64, force: bool) -> String {
    let track = match core.inner.db.get_track_by_id(track_id) {
        Ok(Some(track)) => track,
        Ok(None) => return err_json("La pista no existe"),
        Err(err) => return err_json(err),
    };
    let settings = core.inner.settings.get();
    let integrations = Arc::clone(&core.inner.integrations);
    let db = Arc::clone(&core.inner.db);
    let result = spawn_async(core, "lyrics", async move {
        let lyrics = integrations
            .get_lyrics(
                &track,
                Some(&db),
                settings.download_lyrics_online,
                settings.save_lyrics_to_lrc,
                force,
            )
            .await
            .map_err(|err| err.to_string())?;
        serde_json::to_value(lyrics).map_err(|err| err.to_string())
    });
    match result {
        Ok(id) => request_started(id, "lyrics"),
        Err(err) => err_json(err),
    }
}

pub fn compare_lyrics_request(core: &DesktopCore, track_id: i64, expected_path: &str) -> String {
    let result = (|| {
        core.inner
            .settings
            .internet()
            .lease()
            .map_err(|error| error.to_string())?;
        if !core.inner.settings.get().download_lyrics_online {
            return Err("Activa la búsqueda de letras en línea para comparar versiones.".into());
        }
        let track = if track_id == 0 {
            core.inner.player.current_remote_recording_metadata(expected_path)
                .ok_or_else(|| "La pista cambió o faltan el título, artista o duración para comparar la grabación.".to_string())?
        } else {
            core.inner
                .db
                .get_track_by_id(track_id)
                .map_err(|error| error.to_string())?
                .filter(|track| Path::new(&track.path).is_file())
                .ok_or_else(|| "No se encontró la pista local para comparar.".to_string())?
        };
        let integrations = Arc::clone(&core.inner.integrations);
        spawn_async(core, "compareLyrics", async move {
            let candidates = integrations
                .compare_lyrics(&track)
                .await
                .map_err(|error| error.to_string())?;
            serde_json::to_value(candidates).map_err(|error| error.to_string())
        })
    })();
    match result {
        Ok(id) => request_started(id, "compareLyrics"),
        Err(error) => err_json(error),
    }
}

pub fn export_lyrics_copy_json(
    core: &DesktopCore,
    track_id: i64,
    destination: &str,
    lrc: &str,
) -> String {
    let result = core
        .inner
        .db
        .get_track_by_id(track_id)
        .map_err(|error| error.to_string())
        .and_then(|track| track.ok_or_else(|| "No se encontró la pista para exportar.".into()))
        .and_then(|track| {
            ciacco_core::integrations::lyrics::export_lrc_copy(&track, Path::new(destination), lrc)
        });
    match result {
        Ok(()) => ok_json(serde_json::Value::Null),
        Err(error) => err_json(error),
    }
}

#[derive(Default, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct DesktopAlignmentOptions {
    reference: Option<ciacco_core::models::LyricsResult>,
    repair_timing: bool,
    regenerate: bool,
    proposal: bool,
    expected_path: Option<String>,
}

async fn complete_desktop_alignment_result<F, Fut>(
    reference: Option<ciacco_core::models::LyricsResult>,
    plan: ciacco_core::models::LocalSyncPlan,
    _allow_online: bool,
    repair_timing: bool,
    regenerate: bool,
    align: F,
) -> Result<ciacco_core::models::LyricsResult, String>
where
    F: FnOnce(String, Vec<ciacco_core::models::LyricsLine>) -> Fut,
    Fut: std::future::Future<Output = Result<ciacco_core::models::LyricsResult, String>>,
{
    let reference = if regenerate {
        None
    } else {
        reference.filter(|lyrics| !lyrics.text.trim().is_empty())
    };
    let aligned = match reference {
        Some(lyrics) if lyrics.has_word_timing && !repair_timing => lyrics,
        Some(lyrics) => {
            let lines = if repair_timing {
                Vec::new()
            } else {
                lyrics.lines
            };
            // Plain lyrics are valid input. The aligner gives them timestamps.
            align(lyrics.text, lines).await?
        }
        // Every plan can transcribe without a reference; Lite uses the compact
        // model prepared explicitly by the user.
        None => align(String::new(), Vec::new()).await?,
    };
    if !aligned.is_synced || aligned.lines.is_empty() {
        return Err("El motor local no devolvió una letra sincronizada.".into());
    }
    let _ = plan;
    Ok(aligned)
}

#[cfg(test)]
async fn complete_desktop_alignment<F, Fut>(
    reference: Option<ciacco_core::models::LyricsResult>,
    plan: ciacco_core::models::LocalSyncPlan,
    allow_online: bool,
    repair_timing: bool,
    regenerate: bool,
    align: F,
) -> Result<serde_json::Value, String>
where
    F: FnOnce(String, Vec<ciacco_core::models::LyricsLine>) -> Fut,
    Fut: std::future::Future<Output = Result<ciacco_core::models::LyricsResult, String>>,
{
    let aligned = complete_desktop_alignment_result(
        reference,
        plan,
        allow_online,
        repair_timing,
        regenerate,
        align,
    )
    .await?;
    serde_json::to_value(aligned).map_err(|err| err.to_string())
}

pub fn align_lyrics_request(core: &DesktopCore, track_id: i64, options_json: &str) -> String {
    if options_json.len() > MAX_LRC_BYTES * 4 {
        return err_json("La letra de referencia supera el tamaño máximo");
    }
    let mut options: DesktopAlignmentOptions = match serde_json::from_str(options_json) {
        Ok(options) => options,
        Err(_) => return err_json("No se pudo leer la referencia de la letra"),
    };
    let expected_path = options.expected_path.clone().unwrap_or_default();
    let remote = track_id == 0;
    let track = if remote {
        if ciacco_core::plugins::parse_plugin_uri(&expected_path).is_none() {
            return err_json("La pista remota no es válida");
        }
        match core
            .inner
            .player
            .current_remote_playback_track(&expected_path)
        {
            Some(track) => track,
            None => return err_json("La pista remota cambió o ya no está reproduciéndose"),
        }
    } else {
        match core.inner.db.get_track_by_id(track_id) {
            Ok(Some(track)) => {
                if !expected_path.is_empty() && track.path != expected_path {
                    return err_json("La pista cambió mientras se preparaba la alineación");
                }
                track
            }
            Ok(None) => return err_json("La pista no existe en la biblioteca local"),
            Err(err) => return err_json(err),
        }
    };
    let internet_access = core.inner.settings.internet().clone();
    let internet_lease = if remote {
        match internet_access.lease() {
            Ok(lease) => Some(lease),
            Err(err) => return err_json(err),
        }
    } else {
        None
    };
    let repair_timing = options.repair_timing;
    let regenerate = options.regenerate;
    let proposal = options.proposal;
    let settings = core.inner.settings.get();
    let integrations = Arc::clone(&core.inner.integrations);
    let db = Arc::clone(&core.inner.db);
    let app_data = core.inner.paths.app_data.clone();
    let cache_dir = core.inner.paths.cache.join("LyricsAnalysis");
    let plugins = Arc::clone(&core.inner.plugins);
    let http = core.http_client();
    let sink = Arc::clone(&core.inner.sink);
    let result = spawn_async(core, "align", async move {
        let reference = if regenerate {
            None
        } else if let Some(lyrics) = options
            .reference
            .take()
            .filter(|lyrics| !lyrics.text.trim().is_empty())
        {
            Some(lyrics)
        } else if remote {
            ciacco_core::integrations::lyrics::load_remote_lyrics(&db, &expected_path)
        } else {
            // Use the same source policy as the normal lyrics request, but
            // leave persistence to the aligned output.
            match integrations
                .get_lyrics(
                    &track,
                    Some(&db),
                    settings.download_lyrics_online,
                    false,
                    false,
                )
                .await
            {
                Ok(lyrics) => Some(lyrics),
                Err(err) => {
                    log::warn!("[Lyrics] Could not load the alignment reference: {err}");
                    None
                }
            }
        };
        let plan = settings.local_sync_plan;
        let remote_track = remote.then(|| track.clone());
        let aligned = complete_desktop_alignment_result(
            reference,
            plan,
            settings.download_lyrics_online && internet_access.enabled(),
            repair_timing,
            regenerate,
            |text, lines| {
                let app_data = app_data.clone();
                let db = Arc::clone(&db);
                let settings = settings.clone();
                let expected_path = expected_path.clone();
                let cache_dir = cache_dir.clone();
                let plugins = Arc::clone(&plugins);
                let http = http.clone();
                let internet_access = internet_access.clone();
                async move {
                    if let Some(mut remote_track) = remote_track {
                        let lease = internet_lease
                            .ok_or_else(|| "Internet está desactivado.".to_string())?;
                        let allow_localhost =
                            ciacco_core::plugins::parse_plugin_uri(&expected_path)
                                .and_then(|(plugin_id, _)| plugins.get_plugin(plugin_id).ok())
                                .is_some_and(|info| info.manifest.allow_localhost);
                        let preferred = preferred_remote_stream_quality(&plugins, &expected_path);
                        let resolved = plugins
                            .resolve_uri(&expected_path, preferred)
                            .map_err(|err| err.to_string())?;
                        let audio_path = download_remote_audio_for_alignment(
                            &http,
                            &resolved,
                            allow_localhost,
                            lease,
                            &cache_dir,
                        )
                        .await?;
                        remote_track.path = audio_path.to_string_lossy().into_owned();
                        remote_track.file_name = audio_path
                            .file_name()
                            .and_then(|name| name.to_str())
                            .unwrap_or_default()
                            .to_string();
                        let outcome = ciacco_core::integrations::with_internet_access(
                            &internet_access,
                            ciacco_core::integrations::align_track_local_detached(
                                &app_data,
                                remote_track,
                                text,
                                lines,
                                plan,
                                proposal || settings.local_lyrics_repair,
                                &settings.whisper_model_id,
                            ),
                        )
                        .await;
                        let _ = tokio::fs::remove_file(&audio_path).await;
                        outcome
                    } else if proposal {
                        ciacco_core::integrations::with_internet_access(
                            &internet_access,
                            ciacco_core::integrations::align_track_local_detached(
                                &app_data,
                                track,
                                text,
                                lines,
                                plan,
                                true,
                                &settings.whisper_model_id,
                            ),
                        )
                        .await
                    } else {
                        ciacco_core::integrations::with_internet_access(
                            &internet_access,
                            ciacco_core::integrations::align_track_local(
                                &app_data,
                                &db,
                                track,
                                text,
                                lines,
                                settings.save_lyrics_to_lrc,
                                plan,
                                settings.local_lyrics_repair,
                                &settings.whisper_model_id,
                            ),
                        )
                        .await
                    }
                }
            },
        )
        .await?;
        if remote && !proposal {
            let lrc = ciacco_core::integrations::lyrics::lyrics_result_to_lrc(&aligned)
                .ok_or_else(|| "El motor local no devolvió una letra válida.".to_string())?;
            let saved = ciacco_core::integrations::lyrics::save_remote_lyrics(
                &db,
                &expected_path,
                &lrc,
                "ciacco",
            )?;
            sink.emit(CoreEvent::LibraryUpdated);
            return serde_json::to_value(saved).map_err(|err| err.to_string());
        }
        serde_json::to_value(aligned).map_err(|err| err.to_string())
    });
    match result {
        Ok(id) => request_started(id, "align"),
        Err(err) => err_json(err),
    }
}

fn preferred_remote_stream_quality(
    plugins: &ciacco_core::plugins::PluginManager,
    uri: &str,
) -> Option<&'static str> {
    ciacco_core::plugins::parse_plugin_uri(uri)
        .and_then(|(plugin_id, _)| plugins.get_plugin(plugin_id).ok())
        .filter(|info| info.manifest.lossless)
        .map(|_| "lossless")
}

async fn download_remote_audio_for_alignment(
    http: &reqwest::Client,
    resolved: &ciacco_core::plugins::ResolvedStream,
    allow_localhost: bool,
    lease: ciacco_core::network::InternetLease,
    cache_dir: &Path,
) -> Result<PathBuf, String> {
    if !ciacco_core::plugins::manifest::is_safe_stream_url(&resolved.url, allow_localhost) {
        return Err("La fuente devolvió una URL de audio no permitida".into());
    }
    tokio::fs::create_dir_all(cache_dir)
        .await
        .map_err(|err| format!("No se pudo preparar la caché de análisis: {err}"))?;
    let mut headers = reqwest::header::HeaderMap::new();
    for (name, value) in &resolved.headers {
        let header_name = reqwest::header::HeaderName::from_bytes(name.as_bytes())
            .map_err(|_| "La fuente devolvió una cabecera de audio no válida".to_string())?;
        let header_value = reqwest::header::HeaderValue::from_str(value)
            .map_err(|_| "La fuente devolvió una cabecera de audio no válida".to_string())?;
        headers.insert(header_name, header_value);
    }
    let counter = ANALYSIS_TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let stem = format!("lyrics-{}-{counter}-{nonce}", std::process::id());
    let part = cache_dir.join(format!("{stem}.part"));
    let result = lease
        .run(async {
            let mut current = reqwest::Url::parse(&resolved.url)
                .map_err(|err| format!("URL de audio no válida: {err}"))?;
            let mut response = None;
            for hop in 0..=5 {
                let candidate = http
                    .get(current.clone())
                    .headers(headers.clone())
                    .send()
                    .await
                    .map_err(|err| format!("No se pudo descargar el audio remoto: {err}"))?;
                if candidate.status().is_redirection() {
                    if hop == 5 {
                        return Err(
                            "Demasiadas redirecciones al descargar el audio remoto".to_string()
                        );
                    }
                    let location = candidate
                        .headers()
                        .get(reqwest::header::LOCATION)
                        .and_then(|value| value.to_str().ok())
                        .ok_or_else(|| {
                            "Redirección sin destino al descargar el audio remoto".to_string()
                        })?;
                    let next = current
                        .join(location)
                        .map_err(|err| format!("Redirección de audio no válida: {err}"))?;
                    if !ciacco_core::plugins::manifest::is_safe_stream_url(
                        next.as_str(),
                        allow_localhost,
                    ) {
                        return Err(
                            "La fuente redirigió a una URL de audio no permitida".to_string()
                        );
                    }
                    current = next;
                    continue;
                }
                if !candidate.status().is_success() {
                    return Err(format!(
                        "La fuente de audio respondió {} al preparar la letra",
                        candidate.status().as_u16()
                    ));
                }
                response = Some(candidate);
                break;
            }
            let response =
                response.ok_or_else(|| "No se pudo abrir el audio remoto".to_string())?;
            if response
                .content_length()
                .is_some_and(|len| len > MAX_ANALYSIS_AUDIO_BYTES)
            {
                return Err("El audio remoto es demasiado grande para analizarlo".into());
            }
            let content_type = response
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned);
            let options = ciacco_core::audio::HttpStreamOptions {
                mime_hint: resolved.mime.clone(),
                ..Default::default()
            };
            let extension = ciacco_core::audio::http_source::infer_extension_hint(
                &resolved.url,
                &options,
                content_type.as_deref(),
            )
            .unwrap_or_else(|| "bin".to_string());
            let mut file = tokio::fs::File::create(&part)
                .await
                .map_err(|err| format!("No se pudo crear el audio temporal: {err}"))?;
            let mut response = response;
            let mut written = 0u64;
            loop {
                let next = tokio::time::timeout(Duration::from_secs(30), response.chunk())
                    .await
                    .map_err(|_| "Se agotó el tiempo al descargar el audio remoto".to_string())?
                    .map_err(|err| format!("No se pudo leer el audio remoto: {err}"))?;
                let Some(chunk) = next else {
                    break;
                };
                written = written.saturating_add(chunk.len() as u64);
                if written > MAX_ANALYSIS_AUDIO_BYTES {
                    return Err("El audio remoto es demasiado grande para analizarlo".into());
                }
                file.write_all(&chunk)
                    .await
                    .map_err(|err| format!("No se pudo guardar el audio temporal: {err}"))?;
            }
            if written == 0 {
                return Err("La fuente devolvió un audio vacío".into());
            }
            file.flush()
                .await
                .map_err(|err| format!("No se pudo cerrar el audio temporal: {err}"))?;
            drop(file);
            let final_path = cache_dir.join(format!("{stem}.{extension}"));
            tokio::fs::rename(&part, &final_path)
                .await
                .map_err(|err| format!("No se pudo preparar el audio temporal: {err}"))?;
            Ok(final_path)
        })
        .await;
    match result {
        Ok(Ok(path)) => Ok(path),
        Ok(Err(error)) => {
            let _ = tokio::fs::remove_file(&part).await;
            Err(error)
        }
        Err(error) => {
            let _ = tokio::fs::remove_file(&part).await;
            Err(error.to_string())
        }
    }
}

pub fn save_lyrics_json(
    core: &DesktopCore,
    track_id: i64,
    lrc: &str,
    save_sidecar: bool,
) -> String {
    if lrc.len() > MAX_LRC_BYTES {
        return err_json("La letra supera el tamaño máximo");
    }
    let track = match core.inner.db.get_track_by_id(track_id) {
        Ok(Some(track)) => track,
        Ok(None) => return err_json("La pista no existe"),
        Err(err) => return err_json(err),
    };
    let audio_hash = match track_audio_hash(core, track_id, &track) {
        Ok(hash) => hash,
        Err(error) => return err_json(error),
    };
    let store_in_app = || {
        core.inner
            .db
            .save_app_lyrics(&audio_hash, &track.path, lrc, "manual")
            .map_err(|err| err.to_string())
    };
    let saved_path = save_sidecar
        .then(|| ciacco_core::integrations::lyrics::lrc_path_for_track(&track.path))
        .flatten();
    let result = match &saved_path {
        Some(path) => studio_sidecar::save(Path::new(&track.path), path, lrc, store_in_app),
        None => store_in_app(),
    };
    if let Err(error) = result {
        return err_json(error);
    }
    let _ = core.inner.db.set_has_lyrics(track_id, true);
    let saved_path = saved_path.map(|path| path.to_string_lossy().into_owned());
    core.inner.sink.emit(CoreEvent::LibraryUpdated);
    ok_json(serde_json::json!({
        "audioHash": audio_hash,
        "savedPath": saved_path,
    }))
}

fn track_audio_hash(core: &DesktopCore, track_id: i64, track: &Track) -> Result<String, String> {
    if let Some(hash) = core
        .inner
        .db
        .get_audio_hash(track_id)
        .ok()
        .flatten()
        .filter(|hash| !hash.is_empty())
    {
        return Ok(hash);
    }
    let hash = ciacco_core::sync::manifest::compute_partial_sha256(Path::new(&track.path))?;
    let _ = core.inner.db.set_audio_hash(track_id, &hash);
    Ok(hash)
}

fn validate_remote_lyrics_path(expected_path: &str) -> Result<(), String> {
    if ciacco_core::plugins::parse_plugin_uri(expected_path).is_none() {
        return Err("La pista remota no es válida".into());
    }
    Ok(())
}

pub fn saved_remote_lyrics_json(core: &DesktopCore, expected_path: &str) -> String {
    if let Err(error) = validate_remote_lyrics_path(expected_path) {
        return err_json(error);
    }
    ok_json(ciacco_core::integrations::lyrics::load_remote_lyrics(
        &core.inner.db,
        expected_path,
    ))
}

pub fn save_remote_lyrics_json(
    core: &DesktopCore,
    expected_path: &str,
    lrc: &str,
    source: &str,
) -> String {
    if lrc.len() > MAX_LRC_BYTES {
        return err_json("La letra supera el tamaño máximo");
    }
    match ciacco_core::integrations::lyrics::save_remote_lyrics(
        &core.inner.db,
        expected_path,
        lrc,
        source,
    ) {
        Ok(result) => {
            core.inner.sink.emit(CoreEvent::LibraryUpdated);
            ok_json(result)
        }
        Err(error) => err_json(error),
    }
}

pub fn restore_remote_lyrics_json(core: &DesktopCore, expected_path: &str) -> String {
    if let Err(error) = validate_remote_lyrics_path(expected_path) {
        return err_json(error);
    }
    let key = ciacco_core::integrations::lyrics::remote_lyrics_key(expected_path);
    match core
        .inner
        .db
        .restore_previous_app_lyrics(&key, expected_path)
    {
        Ok(Some(stored)) => {
            core.inner.sink.emit(CoreEvent::LibraryUpdated);
            ok_json(
                ciacco_core::integrations::lyrics::lyrics_result_from_content(
                    &stored.lrc,
                    &stored.source,
                ),
            )
        }
        Ok(None) => ok_json(serde_json::Value::Null),
        Err(error) => err_json(error.to_string()),
    }
}

pub fn apply_lyrics_version_json(
    core: &DesktopCore,
    track_id: i64,
    expected_path: &str,
    lrc: &str,
    source: &str,
) -> String {
    if lrc.len() > MAX_LRC_BYTES || lrc.trim().is_empty() {
        return err_json("La versión de letra no es válida");
    }
    let parsed = ciacco_core::integrations::lyrics::lyrics_result_from_content(lrc, source);
    let Some(parsed) = parsed else {
        return err_json("La versión de letra no es válida");
    };
    if track_id == 0 {
        if let Err(error) = validate_remote_lyrics_path(expected_path) {
            return err_json(error);
        }
        match ciacco_core::integrations::lyrics::save_remote_lyrics(
            &core.inner.db,
            expected_path,
            lrc,
            source,
        ) {
            Ok(result) => {
                core.inner.sink.emit(CoreEvent::LibraryUpdated);
                ok_json(result)
            }
            Err(error) => err_json(error),
        }
    } else {
        let track = match core.inner.db.get_track_by_id(track_id) {
            Ok(Some(track)) => track,
            Ok(None) => return err_json("La pista no existe"),
            Err(err) => return err_json(err),
        };
        if !expected_path.is_empty() && track.path != expected_path {
            return err_json("La pista cambió mientras se aplicaba la letra");
        }
        let audio_hash = match track_audio_hash(core, track_id, &track) {
            Ok(hash) => hash,
            Err(error) => return err_json(error),
        };
        if let Err(error) = core
            .inner
            .db
            .save_app_lyrics(&audio_hash, &track.path, lrc, source)
        {
            return err_json(error.to_string());
        }
        let _ = core.inner.db.set_has_lyrics(track_id, true);
        core.inner.sink.emit(CoreEvent::LibraryUpdated);
        ok_json(parsed)
    }
}

pub fn restore_lyrics_version_json(
    core: &DesktopCore,
    track_id: i64,
    expected_path: &str,
) -> String {
    if track_id == 0 {
        if let Err(error) = validate_remote_lyrics_path(expected_path) {
            return err_json(error);
        }
        let key = ciacco_core::integrations::lyrics::remote_lyrics_key(expected_path);
        return match core
            .inner
            .db
            .restore_previous_app_lyrics(&key, expected_path)
        {
            Ok(Some(stored)) => {
                core.inner.sink.emit(CoreEvent::LibraryUpdated);
                ok_json(
                    ciacco_core::integrations::lyrics::lyrics_result_from_content(
                        &stored.lrc,
                        &stored.source,
                    ),
                )
            }
            Ok(None) => ok_json(serde_json::Value::Null),
            Err(error) => err_json(error.to_string()),
        };
    }
    let track = match core.inner.db.get_track_by_id(track_id) {
        Ok(Some(track)) => track,
        Ok(None) => return err_json("La pista no existe"),
        Err(err) => return err_json(err),
    };
    if !expected_path.is_empty() && track.path != expected_path {
        return err_json("La pista cambió mientras se restauraba la letra");
    }
    let audio_hash = match track_audio_hash(core, track_id, &track) {
        Ok(hash) => hash,
        Err(error) => return err_json(error),
    };
    match core
        .inner
        .db
        .restore_previous_app_lyrics(&audio_hash, &track.path)
    {
        Ok(Some(stored)) => {
            let _ = core.inner.db.set_has_lyrics(track_id, true);
            core.inner.sink.emit(CoreEvent::LibraryUpdated);
            ok_json(
                ciacco_core::integrations::lyrics::lyrics_result_from_content(
                    &stored.lrc,
                    &stored.source,
                ),
            )
        }
        Ok(None) => ok_json(serde_json::Value::Null),
        Err(error) => err_json(error.to_string()),
    }
}

pub fn lyrics_previous_available_json(
    core: &DesktopCore,
    track_id: i64,
    expected_path: &str,
) -> String {
    let hash = if track_id == 0 {
        if let Err(error) = validate_remote_lyrics_path(expected_path) {
            return err_json(error);
        }
        ciacco_core::integrations::lyrics::remote_lyrics_key(expected_path)
    } else {
        let track = match core.inner.db.get_track_by_id(track_id) {
            Ok(Some(track)) => track,
            Ok(None) => return err_json("La pista no existe"),
            Err(err) => return err_json(err),
        };
        if !expected_path.is_empty() && track.path != expected_path {
            return err_json("La pista cambió mientras se consultaba la letra");
        }
        match track_audio_hash(core, track_id, &track) {
            Ok(hash) => hash,
            Err(error) => return err_json(error),
        }
    };
    match core.inner.db.get_previous_app_lyrics(&hash) {
        Ok(previous) => ok_json(serde_json::json!({
            "available": previous.is_some(),
        })),
        Err(error) => err_json(error.to_string()),
    }
}

pub fn artist_info_request(core: &DesktopCore, artist: &str, refresh_days: i32) -> String {
    let name = artist.trim().to_string();
    if name.is_empty() {
        return err_json("El artista no puede estar vacío");
    }
    let integrations = Arc::clone(&core.inner.integrations);
    let result = spawn_async(core, "artistInfo", async move {
        let refresh = if refresh_days < 0 {
            None
        } else {
            Some(refresh_days as u32)
        };
        let info = integrations
            .get_artist_info(&name, refresh)
            .await
            .map_err(|err| err.to_string())?;
        serde_json::to_value(info).map_err(|err| err.to_string())
    });
    match result {
        Ok(id) => request_started(id, "artistInfo"),
        Err(err) => err_json(err),
    }
}

pub fn artist_catalog_request(
    core: &DesktopCore,
    artist_name: &str,
    local_albums_json: &str,
    force_refresh: bool,
) -> String {
    let name = artist_name.trim().to_string();
    if name.is_empty() {
        return err_json("El artista no puede estar vacío");
    }
    let local_albums: Vec<String> = if local_albums_json.trim().is_empty() {
        Vec::new()
    } else {
        match serde_json::from_str(local_albums_json) {
            Ok(albums) => albums,
            Err(err) => return err_json(format!("Lista de álbumes locales inválida: {err}")),
        }
    };
    let inner = Arc::clone(&core.inner);
    let result = spawn_async(core, "artistCatalog", async move {
        let catalog = inner
            .resolve_artist_catalog(&name, &local_albums, force_refresh)
            .await
            .map_err(|err| err.to_string())?;
        serde_json::to_value(catalog).map_err(|err| err.to_string())
    });
    match result {
        Ok(id) => request_started(id, "artistCatalog"),
        Err(err) => err_json(err),
    }
}

pub fn cancel_artist_route(core: &DesktopCore) {
    core.artist_route_generation.fetch_add(1, Ordering::AcqRel);
}

pub fn local_artist_for_source_request(
    core: &DesktopCore,
    provider: &str,
    remote_id: &str,
    candidate: &str,
) -> String {
    let inner = Arc::clone(&core.inner);
    let clock = Arc::clone(&core.artist_route_generation);
    let generation = clock.fetch_add(1, Ordering::AcqRel) + 1;
    let provider = provider.to_owned();
    let remote_id = remote_id.to_owned();
    let candidate = candidate.to_owned();
    match spawn_async(core, "localArtistForSource", async move {
        let current = move || clock.load(Ordering::Acquire) == generation;
        let reverse = inner
            .local_artist_for_source(&provider, &remote_id)
            .map_err(|e| e.to_string())?;
        if reverse.is_some() || candidate.is_empty() || !current() {
            return Ok(serde_json::json!(reverse));
        }
        // Auth-capable adapters are live-only: a spelling may nominate a candidate
        // but joining requires fresh core evidence for this exact source ID.
        let proof = inner
            .resolve_artist_source(&candidate, &provider, current)
            .await
            .map_err(|e| e.to_string())?;
        let same = proof["status"].as_str() == Some("fresh")
            && proof["remoteArtistId"].as_str() == Some(remote_id.as_str())
            && matches!(
                proof["evidence"].as_str(),
                Some("exactMap" | "releases" | "tracks")
            );
        Ok(serde_json::json!(same.then_some(candidate)))
    }) {
        Ok(id) => request_started(id, "localArtistForSource"),
        Err(err) => err_json(err),
    }
}

pub fn set_artist_source_generation(core: &DesktopCore, generation: u64) {
    core.artist_source_generation
        .store(generation, Ordering::Release);
}

pub fn artist_source_catalog_request(
    core: &DesktopCore,
    artist: &str,
    provider: &str,
    generation: u64,
) -> String {
    if generation == 0
        || generation != core.artist_source_generation.load(Ordering::Acquire)
        || artist.trim().is_empty()
        || provider.is_empty()
    {
        return err_json("Consulta de artista inactiva");
    }
    let current = Arc::clone(&core.artist_source_generation);
    let inner = Arc::clone(&core.inner);
    let artist = artist.to_owned();
    let provider = provider.to_owned();
    match spawn_async(core, "artistSourceCatalog", async move {
        inner
            .resolve_artist_source(&artist, &provider, move || {
                current.load(Ordering::Acquire) == generation
            })
            .await
            .map_err(|err| err.to_string())
    }) {
        Ok(id) => request_started(id, "artistSourceCatalog"),
        Err(err) => err_json(err),
    }
}

pub fn cached_artist_photos_json(core: &DesktopCore) -> String {
    serde_json::to_string(&core.inner.cached_artist_photos_map())
        .unwrap_or_else(|_| "{}".to_string())
}

pub fn warm_artist_photos_request(
    core: &DesktopCore,
    artist_names_json: &str,
    limit: usize,
) -> String {
    let artist_names: Vec<String> = if artist_names_json.trim().is_empty() {
        Vec::new()
    } else {
        match serde_json::from_str(artist_names_json) {
            Ok(names) => names,
            Err(err) => return err_json(format!("Lista de artistas inválida: {err}")),
        }
    };
    let inner = Arc::clone(&core.inner);
    let result = spawn_async(core, "warmArtistPhotos", async move {
        let warmed = inner.warm_artist_photos(&artist_names, limit).await;
        let photos = inner.cached_artist_photos_map();
        Ok(serde_json::json!({
            "warmed": warmed,
            "photos": photos,
        }))
    });
    match result {
        Ok(id) => request_started(id, "warmArtistPhotos"),
        Err(err) => err_json(err),
    }
}

pub fn autoeq_search_request(core: &DesktopCore, query: &str) -> String {
    let query = query.trim().to_string();
    let integrations = Arc::clone(&core.inner.integrations);
    let result = spawn_async(core, "autoeqSearch", async move {
        let models = integrations
            .search_autoeq_models(&query)
            .await
            .map_err(|err| err.to_string())?;
        serde_json::to_value(models).map_err(|err| err.to_string())
    });
    match result {
        Ok(id) => request_started(id, "autoeqSearch"),
        Err(err) => err_json(err),
    }
}

pub fn autoeq_profile_request(core: &DesktopCore, model_path: &str) -> String {
    let model_path = model_path.trim().to_string();
    if model_path.is_empty() {
        return err_json("El perfil AutoEQ no puede estar vacío");
    }
    let integrations = Arc::clone(&core.inner.integrations);
    let result = spawn_async(core, "autoeqProfile", async move {
        let profile = integrations
            .get_autoeq_profile(&model_path)
            .await
            .map_err(|err| err.to_string())?;
        serde_json::to_value(profile).map_err(|err| err.to_string())
    });
    match result {
        Ok(id) => request_started(id, "autoeqProfile"),
        Err(err) => err_json(err),
    }
}

/// Parse an import preview. The caller supplies UTF-8 text and a file name
/// without a path; this does not open a file, use a Core, or apply a profile.
pub fn autoeq_import_profile_text_json(name: &str, text: &str) -> String {
    // Count the original bytes, including an optional UTF-8 BOM.
    if text.len() > MAX_AUTOEQ_IMPORT_BYTES {
        return err_json("El perfil AutoEQ supera los 64 KiB.");
    }
    if name.len() > MAX_AUTOEQ_IMPORT_NAME_BYTES
        || matches!(name.trim(), "" | "." | "..")
        || name.contains(['/', '\\', ':', '<', '>', '"', '|', '?', '*'])
        || name.chars().any(char::is_control)
    {
        return err_json("Usa un nombre de archivo válido, sin ruta y de hasta 255 bytes.");
    }
    let invalid = "El texto no contiene un perfil AutoEQ válido.";
    if text.as_bytes().contains(&0) {
        return err_json(invalid);
    }
    let source = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Ok(profile) = ciacco_core::integrations::autoeq::import_profile_text(source, name) else {
        return err_json(invalid);
    };
    // JSON would otherwise turn some non-finite parsed values into null.
    if !profile.preamp_db.is_finite()
        || profile.filters.iter().any(|filter| {
            !filter.frequency.is_finite() || !filter.gain_db.is_finite() || !filter.q.is_finite()
        })
    {
        return err_json(invalid);
    }
    ok_json(serde_json::json!({ "profile": profile }))
}

pub fn start_sync_server_json(core: &DesktopCore) -> String {
    match core.inner.start_sync_server() {
        Ok(info) => ok_json(info),
        Err(err) => err_json(err),
    }
}

pub fn stop_sync_server_json(core: &DesktopCore) -> String {
    core.inner.stop_sync_server();
    ok_json(serde_json::Value::Null)
}

pub fn sync_status_json(core: &DesktopCore) -> String {
    let status = core
        .inner
        .sync
        .try_server_status()
        .or_else(|| {
            core.inner
                .has_runtime()
                .then(|| core.inner.block_on(core.inner.sync.server_status()).ok())
                .flatten()
        })
        .unwrap_or_default();
    serde_json::to_string(&status).unwrap_or_else(|_| "{}".to_string())
}

// Playlist writes must be all-or-nothing. In particular, a stale ID is not
// permission to replace a non-empty playlist with the surviving subset.
fn playlist_track_path(core: &DesktopCore, id: i64) -> Result<String, String> {
    core.inner
        .db
        .get_track_by_id(id)
        .map_err(|err| err.to_string())?
        .map(|track| track.path)
        .ok_or_else(|| format!("La pista {id} ya no existe en la biblioteca"))
}

fn playlist_paths(core: &DesktopCore, ids_json: &str) -> Result<Vec<String>, String> {
    ids_from_json(ids_json)?
        .into_iter()
        .map(|id| playlist_track_path(core, id))
        .collect()
}

pub fn create_playlist_json(core: &DesktopCore, name: &str, ids_json: &str) -> String {
    let paths = match playlist_paths(core, ids_json) {
        Ok(paths) => paths,
        Err(err) => return err_json(err),
    };
    create_playlist_from_paths(core, name, &paths)
}

#[derive(serde::Deserialize)]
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

fn playlist_display_text(text: &str) -> String {
    // A media URL is not portable metadata. Strip whole URL-like words and
    // bound the size/shape of values stored for offline display.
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

fn validate_plugin_reaction_reference(
    core: &DesktopCore,
    plugin_id: &str,
    remote_id: &str,
) -> Result<(), &'static str> {
    if !safe_playlist_remote_id(remote_id) || remote_id.len() > 512 {
        return Err("Identificador de pista no válido.");
    }
    let manifest = core
        .inner
        .plugins
        .get_plugin(plugin_id)
        .map_err(|_| "La fuente no está instalada.")?
        .manifest;
    if manifest.session_only || !manifest.capabilities.contains(&PluginCapability::Stream) {
        return Err("Esta fuente no admite reacciones locales.");
    }
    Ok(())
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

pub fn local_recommendation_exclusions_json(core: &DesktopCore) -> String {
    match core.inner.db.recommendation_exclusions("") {
        Ok((tracks, artists)) => {
            ok_json(serde_json::json!({ "tracks": tracks, "artists": artists }))
        }
        Err(_) => err_json("No se pudieron leer las preferencias."),
    }
}

pub fn recommendation_excluded_json(
    core: &DesktopCore,
    kind: &str,
    provider: &str,
    target: &str,
) -> String {
    let Some(target) = recommendation_target(kind, provider, target) else {
        return err_json("Preferencia no válida.");
    };
    match core
        .inner
        .db
        .recommendation_excluded(kind, provider, &target)
    {
        Ok(value) => ok_json(value),
        Err(_) => err_json("No se pudo leer la preferencia."),
    }
}

pub fn set_recommendation_exclusion_json(
    core: &DesktopCore,
    kind: &str,
    provider: &str,
    target: &str,
    credit: &str,
    excluded: bool,
) -> String {
    let Some(target) = recommendation_target(kind, provider, target) else {
        return err_json("Preferencia no válida.");
    };
    let credit = credit.trim().to_lowercase();
    if kind == "artist"
        && (credit.is_empty() || credit.len() > 4096 || (provider.is_empty() && target != credit))
    {
        return err_json("Crédito no válido.");
    }
    match core
        .inner
        .player
        .set_recommendation_exclusion(kind, provider, &target, &credit, excluded)
    {
        Ok(()) => ok_json(serde_json::Value::Null),
        Err(_) => err_json("No se pudo guardar la preferencia."),
    }
}

pub fn plugin_track_reaction_json(core: &DesktopCore, plugin_id: &str, remote_id: &str) -> String {
    if let Err(error) = validate_plugin_reaction_reference(core, plugin_id, remote_id) {
        return err_json(error);
    }
    match core
        .inner
        .db
        .plugin_track_reactions(plugin_id, &[remote_id])
    {
        Ok(reactions) => ok_json(
            match reactions.get(remote_id).copied().unwrap_or_default() {
                PluginTrackReaction::Like => "like",
                PluginTrackReaction::Dislike => "dislike",
                PluginTrackReaction::None => "none",
            },
        ),
        Err(_) => err_json("No se pudo leer la reacción local."),
    }
}

pub fn set_plugin_track_reaction_json(
    core: &DesktopCore,
    plugin_id: &str,
    remote_id: &str,
    reaction: &str,
) -> String {
    set_plugin_track_reaction_evidence_json(core, plugin_id, remote_id, reaction, "")
}

pub fn set_plugin_track_reaction_evidence_json(
    core: &DesktopCore,
    plugin_id: &str,
    remote_id: &str,
    reaction: &str,
    hint: &str,
) -> String {
    if let Err(error) = validate_plugin_reaction_reference(core, plugin_id, remote_id) {
        return err_json(error);
    }
    let reaction = match reaction {
        "like" => PluginTrackReaction::Like,
        "dislike" => PluginTrackReaction::Dislike,
        "none" => PluginTrackReaction::None,
        _ => return err_json("Reacción no válida."),
    };
    match core.inner.player.set_plugin_track_reaction_with_hint(
        plugin_id,
        remote_id,
        reaction,
        (hint.len() <= 16_384)
            .then(|| serde_json::from_str(hint).ok())
            .flatten()
            .as_ref(),
    ) {
        Ok(()) => ok_json(serde_json::Value::Null),
        Err(_) => err_json("No se pudo guardar la reacción local."),
    }
}

fn cache_playlist_row(
    core: &DesktopCore,
    uri: &str,
    title: &str,
    artist: &str,
    album: &str,
    duration_ms: u64,
) -> Result<(), ciacco_core::db::DbError> {
    core.inner
        .db
        .cache_playlist_remote_track(&ciacco_core::db::PluginTrackMapRow {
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

pub fn save_remote_playlist_track_json(
    core: &DesktopCore,
    playlist_path: &str,
    name: &str,
    plugin_id: &str,
    track_json: &str,
) -> String {
    let Ok(track) = serde_json::from_str::<RemotePlaylistMetadata>(track_json) else {
        return err_json("No se pudo leer la pista de la fuente.");
    };
    if !safe_playlist_remote_id(&track.remote_id) {
        return err_json("Identificador de pista no válido.");
    }
    let plugin = match core.inner.plugins.get_plugin(plugin_id) {
        Ok(info) => info.manifest,
        Err(err) => return err_json(err),
    };
    if plugin.session_only || !plugin.capabilities.contains(&PluginCapability::Stream) {
        return err_json("Esta fuente no admite referencias reproducibles en listas locales.");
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
    // The playlist is authoritative on membership. Only cache after a valid,
    // successful edit, and retain the durable reference if optional metadata fails.
    let (playlist, added) = if playlist_path.is_empty() {
        match core
            .inner
            .db
            .create_custom_playlist(name, std::slice::from_ref(&uri), None)
        {
            Ok(new) => (Some(new), true),
            Err(err) => return err_json(err),
        }
    } else {
        match core
            .inner
            .db
            .add_remote_playlist_reference(playlist_path, &uri)
        {
            Ok(added) => (None, added),
            Err(err) => return err_json(err),
        }
    };
    if let Err(error) = cache_playlist_row(
        core,
        &uri,
        &track.title,
        &artists,
        &track.album,
        track.duration_ms,
    ) {
        log::warn!("Could not cache saved playlist metadata: {error}");
    }
    match playlist {
        Some(playlist) => playlist_response(core, serde_json::json!({"playlist": playlist}), true),
        None => playlist_response(core, serde_json::json!({"added": added}), true),
    }
}

/// Mutating a managed M3U cannot change indexed tracks, albums, artists or exact
/// download mappings. Include remote catalog rows only when display metadata was cached.
fn playlist_response(
    core: &DesktopCore,
    mut result: serde_json::Value,
    remote_metadata: bool,
) -> String {
    let custom = match core.inner.db.get_custom_playlists() {
        Ok(custom) => custom,
        Err(err) => return err_json(err),
    };
    let mut patch = serde_json::json!({"customPlaylists": custom});
    if remote_metadata {
        let mut remote = match core.inner.db.get_plugin_track_map_remote() {
            Ok(remote) => remote,
            Err(err) => return err_json(err),
        };
        filter_desktop_remote_tracks(core, &mut remote);
        patch["remoteTracks"] = serde_json::json!(remote);
    }
    result["libraryPatch"] = patch;
    ok_json(result)
}

pub fn remove_remote_playlist_track_json(
    core: &DesktopCore,
    playlist_path: &str,
    uri: &str,
) -> String {
    let Some((_, id)) = ciacco_core::plugins::parse_plugin_uri(uri) else {
        return err_json("Identificador de pista no válido.");
    };
    if !safe_playlist_remote_id(id) {
        return err_json("Identificador de pista no válido.");
    }
    match core
        .inner
        .db
        .remove_custom_playlist_track(playlist_path, uri)
    {
        Ok(removed) => playlist_response(core, serde_json::json!({"removed": removed}), false),
        Err(err) => err_json(err),
    }
}

pub fn save_queue_playlist_json(core: &DesktopCore, name: &str) -> String {
    // Clone the queue under the Player's state lock once; then let edits and
    // playback continue while we save the displayed order under the DB lock.
    let queue = core.inner.player.queue();
    // Saving a queue keeps the first occurrence of each exact path. Ordinary
    // playlists and imported track lists may intentionally contain repeats.
    let mut seen = HashSet::new();
    let paths: Vec<_> = queue
        .iter()
        .map(|row| row.path.as_str())
        .filter(|path| !path.is_empty() && seen.insert(*path))
        .map(str::to_owned)
        .collect();
    if paths.is_empty() {
        return err_json("No hay canciones en la cola para guardar.");
    }
    let session_only = core.inner.plugins.session_only_sources();
    if paths
        .iter()
        .any(|path| ciacco_core::plugins::is_session_only_uri(path, &session_only))
    {
        return err_json("La cola incluye pistas de una fuente que solo funciona durante la sesión. No se guardó ninguna pista.");
    }
    if paths.iter().any(|path| {
        path.as_str() != path.trim() || path.starts_with('#') || path.contains(['\n', '\r', '\0'])
    }) {
        return err_json("La cola contiene una ruta que no se puede guardar en una lista M3U.");
    }
    if paths.iter().any(|path| {
        path.starts_with("plugin://")
            && ciacco_core::plugins::parse_plugin_uri(path)
                .is_none_or(|(_, id)| !safe_playlist_remote_id(id))
    }) {
        return err_json("La cola incluye una referencia de plugin que no se puede guardar.");
    }
    // No TrackID lookup: local unindexed tracks and durable plugin URIs stay in the list.
    let playlist = match core.inner.db.create_custom_playlist(name, &paths, None) {
        Ok(playlist) => playlist,
        Err(err) => return err_json(err),
    };
    let mut cached = std::collections::HashSet::new();
    for row in &queue {
        if ciacco_core::plugins::parse_plugin_uri(&row.path)
            .is_some_and(|(_, id)| safe_playlist_remote_id(id))
            && cached.insert(row.path.as_str())
        {
            if let Err(error) = cache_playlist_row(
                core,
                &row.path,
                &row.title,
                &row.artist,
                &row.album,
                row.duration_ms,
            ) {
                log::warn!("Could not cache saved playlist metadata: {error}");
            }
        }
    }
    playlist_response(
        core,
        serde_json::json!({"playlist": playlist}),
        !cached.is_empty(),
    )
}

fn create_playlist_from_paths(core: &DesktopCore, name: &str, paths: &[String]) -> String {
    match core.inner.db.create_custom_playlist(name, paths, None) {
        Ok(playlist) => playlist_response(core, serde_json::json!({"playlist": playlist}), false),
        Err(err) => err_json(err),
    }
}

pub fn add_playlist_track_json(core: &DesktopCore, playlist_path: &str, track_id: i64) -> String {
    let path = match playlist_track_path(core, track_id) {
        Ok(path) => path,
        Err(err) => return err_json(err),
    };
    match core
        .inner
        .db
        .add_custom_playlist_track(playlist_path, &path)
    {
        Ok(added) => playlist_response(core, serde_json::json!({"added": added}), false),
        Err(err) => err_json(err),
    }
}

pub fn remove_playlist_track_json(
    core: &DesktopCore,
    playlist_path: &str,
    track_id: i64,
    expected_track_path: &str,
) -> String {
    let path = match playlist_track_path(core, track_id) {
        Ok(path) => path,
        Err(err) => return err_json(err),
    };
    // The row might come from an old snapshot. IDs can be reused after a
    // library rescan; the current row must still have the path the user saw.
    if path != expected_track_path {
        return err_json("La pista cambió. Vuelve a abrir la lista antes de quitarla.");
    }
    match core
        .inner
        .db
        .remove_custom_playlist_track(playlist_path, &path)
    {
        Ok(removed) => playlist_response(core, serde_json::json!({"removed": removed}), false),
        Err(err) => err_json(err),
    }
}

pub fn set_playlist_tracks_json(core: &DesktopCore, playlist_path: &str, ids_json: &str) -> String {
    let paths = match playlist_paths(core, ids_json) {
        Ok(paths) => paths,
        Err(err) => return err_json(err),
    };
    match core
        .inner
        .db
        .set_custom_playlist_tracks(playlist_path, &paths)
    {
        Ok(()) => playlist_response(core, serde_json::json!({}), false),
        Err(err) => err_json(err),
    }
}

pub fn rename_playlist_json(core: &DesktopCore, playlist_path: &str, name: &str) -> String {
    match core.inner.db.rename_custom_playlist(playlist_path, name) {
        Ok(playlist) => playlist_response(core, serde_json::json!({"playlist": playlist}), false),
        Err(err) => err_json(err),
    }
}

pub fn delete_playlist_json(core: &DesktopCore, playlist_path: &str) -> String {
    match core.inner.db.delete_custom_playlist(playlist_path) {
        Ok(()) => playlist_response(core, serde_json::json!({}), false),
        Err(err) => err_json(err),
    }
}

pub fn playlist_entries_json(core: &DesktopCore, playlist_path: &str) -> String {
    match core.inner.db.get_playlist_entries(playlist_path) {
        Ok(paths) => {
            let mut tracks = Vec::with_capacity(paths.len());
            for path in &paths {
                let track = if let Some((_, id)) = ciacco_core::plugins::parse_plugin_uri(path) {
                    if !safe_playlist_remote_id(id) {
                        continue;
                    }
                    match core.inner.db.get_plugin_track_map(path) {
                        Ok(Some(info)) => Track {
                            path: path.clone(),
                            title: if info.title.is_empty() {
                                id.to_owned()
                            } else {
                                info.title
                            },
                            artists: info
                                .artist
                                .split(',')
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                                .map(str::to_owned)
                                .collect(),
                            album_title: info.album,
                            duration_ms: info.duration_ms,
                            ..Track::default()
                        },
                        Ok(None) => Track {
                            path: path.clone(),
                            title: id.to_owned(),
                            ..Track::default()
                        },
                        Err(err) => return err_json(err),
                    }
                } else {
                    match core.inner.db.get_track_by_path(path) {
                        Ok(Some(track)) => track,
                        Ok(None) => continue,
                        Err(err) => return err_json(err),
                    }
                };
                tracks.push(track);
            }
            ok_json(serde_json::json!({
                "paths": paths,
                "tracks": tracks,
            }))
        }
        Err(err) => err_json(err),
    }
}

pub fn init_media_controls_json(core: &DesktopCore, hwnd: usize) -> String {
    let already_active = core
        .media_controls
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .as_ref()
        .is_some_and(OsMediaControls::is_active);
    if already_active {
        return ok_json(serde_json::Value::Null);
    }

    let hwnd_opt = (hwnd != 0).then_some(hwnd);
    let mc = OsMediaControls::try_new_with_hwnd(
        Arc::clone(&core.inner.player),
        Arc::clone(&core.inner.sink),
        hwnd_opt,
    );
    {
        let mut guard = core
            .media_controls
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        *guard = Some(mc);
    }
    let snapshot = core.inner.snapshot();
    sync_media_controls(core, &snapshot);
    ok_json(serde_json::Value::Null)
}

/// Stamp the update synchronously at dispatch so a late-finishing track lookup
/// can never outrank a newer update in the worker.
#[allow(clippy::too_many_arguments)]
fn spawn_discord_presence_update<F>(
    rt: &tokio::runtime::Runtime,
    discord: Arc<DiscordPresence>,
    http: reqwest::Client,
    settings: AppSettings,
    internet: Option<ciacco_core::network::InternetLease>,
    track_id: Option<i64>,
    lookup: F,
    is_playing: bool,
    position_ms: u64,
) where
    F: FnOnce(i64) -> Option<Track> + Send + 'static,
{
    let captured_at = std::time::SystemTime::now();
    rt.spawn(async move {
        let track = match track_id {
            Some(id) => tokio::task::spawn_blocking(move || lookup(id))
                .await
                .ok()
                .flatten(),
            None => None,
        };
        if track.is_none() && !settings.discord_idle_presence {
            let _ = discord.clear();
            return;
        }
        let update = discord.sync_with_settings(
            &http,
            &settings,
            track.as_ref(),
            is_playing,
            position_ms,
            None,
            captured_at,
        );
        let outcome = match internet {
            Some(lease) => lease.run(update).await.ok(),
            None => Some(update.await),
        };
        if let Some(Err(err)) = outcome {
            log::warn!("[Discord] Failed to update presence: {err}");
        }
    });
}

pub fn update_discord_presence(core: &DesktopCore, is_playing: bool, position_ms: u64) {
    let settings = core.inner.settings.get();
    if !settings.enable_discord_rich_presence {
        let _ = core.discord.clear();
        return;
    }
    let Ok(internet) = core.inner.settings.internet().lease() else {
        let _ = core.discord.clear();
        return;
    };
    let snap = core.inner.snapshot();
    let track_id = snap.track_id;
    if track_id.is_none() && !settings.discord_idle_presence {
        let _ = core.discord.clear();
        return;
    }
    let rt = match core.inner.ensure_runtime() {
        Ok(rt) => rt,
        Err(err) => {
            log::warn!("[Discord] Core runtime unavailable: {err}");
            return;
        }
    };
    let db = Arc::clone(&core.inner.db);
    spawn_discord_presence_update(
        rt,
        Arc::clone(&core.discord),
        core.http_client(),
        settings,
        Some(internet),
        track_id,
        move |id| db.get_track_by_id(id).ok().flatten(),
        is_playing,
        position_ms,
    );
}

pub fn check_for_updates_request(core: &DesktopCore) -> String {
    let result = core
        .inner
        .settings
        .internet()
        .lease()
        .map_err(|err| err.to_string())
        .and_then(|lease| {
            spawn_async(core, "checkUpdates", async move {
                let info = lease
                    .run(updater::check_for_updates(ciacco_core::core_version()))
                    .await
                    .map_err(|err| err.to_string())??;
                serde_json::to_value(info).map_err(|err| err.to_string())
            })
        });
    match result {
        Ok(id) => request_started(id, "checkUpdates"),
        Err(err) => err_json(err),
    }
}

pub fn verify_update_signature_json(pubkey_b64: &str, message: &str, signature: &str) -> String {
    match updater::verify_minisign_manifest(pubkey_b64, message.as_bytes(), signature) {
        Ok(()) => ok_json(serde_json::Value::Null),
        Err(err) => err_json(err),
    }
}

fn build_plugin_track_model(
    remote_id: &str,
    title: &str,
    artist: &str,
    album: &str,
    duration_ms: i64,
    artwork_url: &str,
) -> ciacco_core::plugins::PluginTrack {
    let remote = remote_id.trim();
    let clean_title = title.trim();
    let artists: Vec<String> = artist
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    let artwork = artwork_url.trim();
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
        artwork_url: (!artwork.is_empty()).then(|| artwork.to_string()),
        ..Default::default()
    }
}

pub fn plugins_list_json(core: &DesktopCore) -> String {
    match core.inner.plugins.list_plugins() {
        Ok(items) => ok_json(items),
        Err(err) => err_json(err),
    }
}

pub fn plugins_bundled_catalog_json(core: &DesktopCore) -> String {
    match core.inner.plugins.bundled_catalog() {
        Ok(items) => ok_json(items),
        Err(err) => err_json(err),
    }
}

pub fn plugin_install_bundled_request(core: &DesktopCore, plugin_id: &str) -> String {
    let plugin_id = plugin_id.trim().to_string();
    let inner = Arc::clone(&core.inner);
    let result = spawn_async(core, "plugin_install", async move {
        let info = tokio::task::spawn_blocking(move || inner.plugins.install_bundled(&plugin_id))
            .await
            .map_err(|err| err.to_string())?
            .map_err(|err| err.to_string())?;
        serde_json::to_value(info).map_err(|err| err.to_string())
    });
    match result {
        Ok(id) => request_started(id, "plugin_install"),
        Err(err) => err_json(err),
    }
}

pub fn plugin_install_path_request(core: &DesktopCore, path: &str) -> String {
    let path = path.trim().to_string();
    if path.is_empty() {
        return err_json("Elige un archivo .zip o una carpeta de plugin");
    }
    let inner = Arc::clone(&core.inner);
    let result = spawn_async(core, "plugin_install", async move {
        let info =
            tokio::task::spawn_blocking(move || inner.plugins.install_from_path(Path::new(&path)))
                .await
                .map_err(|err| err.to_string())?
                .map_err(|err| err.to_string())?;
        serde_json::to_value(info).map_err(|err| err.to_string())
    });
    match result {
        Ok(id) => request_started(id, "plugin_install"),
        Err(err) => err_json(err),
    }
}

pub fn plugin_set_config_json(
    core: &DesktopCore,
    plugin_id: &str,
    enabled: bool,
    config_json: &str,
) -> String {
    let config: serde_json::Value = if config_json.trim().is_empty() {
        serde_json::json!({})
    } else {
        match serde_json::from_str(config_json) {
            Ok(v) => v,
            Err(err) => return err_json(format!("Configuración JSON inválida: {err}")),
        }
    };
    let result = core
        .inner
        .plugins
        .set_config(plugin_id, config, Some(enabled));
    forget_plugin_covers(core, plugin_id);
    match result {
        Ok(info) => ok_json(info),
        Err(err) => err_json(err),
    }
}

pub fn plugin_set_config_request(
    core: &DesktopCore,
    plugin_id: &str,
    enabled: bool,
    config_json: &str,
) -> String {
    let config: serde_json::Value = if config_json.trim().is_empty() {
        serde_json::json!({})
    } else {
        match serde_json::from_str(config_json) {
            Ok(value) => value,
            Err(err) => return err_json(format!("Configuración JSON inválida: {err}")),
        }
    };
    let plugin_id = plugin_id.trim().to_string();
    forget_plugin_covers(core, &plugin_id);
    let inner = Arc::clone(&core.inner);
    let result = spawn_async(core, "plugin_config", async move {
        let info = tokio::task::spawn_blocking(move || {
            inner.plugins.set_config(&plugin_id, config, Some(enabled))
        })
        .await
        .map_err(|_| "No se pudo guardar la configuración del plugin".to_string())?
        .map_err(|err| err.to_string())?;
        serde_json::to_value(info).map_err(|err| err.to_string())
    });
    match result {
        Ok(id) => request_started(id, "plugin_config"),
        Err(err) => err_json(err),
    }
}

pub fn plugin_connect_request(core: &DesktopCore, plugin_id: &str) -> String {
    let plugin_id = plugin_id.trim().to_string();
    if let Err(err) = ciacco_core::plugins::validate_plugin_id(&plugin_id) {
        return err_json(err);
    }
    let inner = Arc::clone(&core.inner);
    let result = spawn_async(core, "plugin_connect", async move {
        let info = tokio::task::spawn_blocking(move || inner.plugins.connect_plugin(&plugin_id))
            .await
            .map_err(|_| "No se pudo iniciar la conexión con la fuente".to_string())?
            .map_err(|err| err.to_string())?;
        serde_json::to_value(info).map_err(|err| err.to_string())
    });
    match result {
        Ok(id) => request_started(id, "plugin_connect"),
        Err(err) => err_json(err),
    }
}

pub fn plugin_disconnect_request(core: &DesktopCore, plugin_id: &str) -> String {
    let plugin_id = plugin_id.trim().to_string();
    if let Err(err) = ciacco_core::plugins::validate_plugin_id(&plugin_id) {
        return err_json(err);
    }
    forget_plugin_covers(core, &plugin_id);
    let inner = Arc::clone(&core.inner);
    let result = spawn_async(core, "plugin_disconnect", async move {
        let info = tokio::task::spawn_blocking(move || inner.plugins.disconnect_plugin(&plugin_id))
            .await
            .map_err(|_| "No se pudo detener la fuente".to_string())?
            .map_err(|err| err.to_string())?;
        serde_json::to_value(info).map_err(|err| err.to_string())
    });
    match result {
        Ok(id) => request_started(id, "plugin_disconnect"),
        Err(err) => err_json(err),
    }
}

pub fn plugin_uninstall_json(core: &DesktopCore, plugin_id: &str) -> String {
    forget_plugin_covers(core, plugin_id);
    match core.inner.plugins.uninstall(plugin_id) {
        Ok(()) => ok_json(serde_json::Value::Null),
        Err(err) => err_json(err),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn plugin_play_request(
    core: &DesktopCore,
    plugin_id: &str,
    remote_id: &str,
    title: &str,
    artist: &str,
    album: &str,
    duration_ms: i64,
    artwork_url: &str,
) -> String {
    if let Err(err) = ciacco_core::plugins::validate_plugin_id(plugin_id) {
        return err_json(err);
    }
    let trimmed_remote = remote_id.trim();
    if trimmed_remote.is_empty() {
        return err_json("remoteId de pista vacío");
    }
    let mut meta = build_plugin_track_model(
        trimmed_remote,
        title,
        artist,
        album,
        duration_ms,
        artwork_url,
    );
    let covers = native_plugin_covers(core, plugin_id, std::slice::from_ref(&meta));
    meta.artwork_url = covers
        .get(&ciacco_core::plugins::format_plugin_uri(
            plugin_id,
            meta.remote_id.trim(),
        ))
        .cloned();
    remember_plugin_covers(core, &covers);
    let track = match native_plugin_track(plugin_id, meta) {
        Ok(track) => track,
        Err(err) => return err_json(err),
    };
    let request = core.inner.player.begin_plugin_play(track);
    schedule_plugin_play(core, request, Some(covers))
}

/// Select the chosen occurrence only if its first packet can be decoded. No
/// list metadata is written to the local library; queue order follows input.
pub fn plugin_play_queue_request(
    core: &DesktopCore,
    plugin_id: &str,
    rows_json: &str,
    start_index: usize,
    preserve_queue: bool,
) -> String {
    if let Err(err) = ciacco_core::plugins::validate_plugin_id(plugin_id) {
        return err_json(err);
    }
    if rows_json.len() > 4 * 1024 * 1024 {
        return err_json("La lista remota supera el tamaño admitido");
    }
    let mut rows: Vec<ciacco_core::plugins::PluginTrack> = match serde_json::from_str(rows_json) {
        Ok(rows) => rows,
        Err(_) => return err_json("La fuente no entregó una lista de pistas válida"),
    };
    if rows.len() > ciacco_core::player::queue::MAX_STORED_QUEUE || start_index >= rows.len() {
        return err_json("No se puede iniciar esa posición de la lista");
    }
    let covers = native_plugin_covers(core, plugin_id, &rows);
    for row in &mut rows {
        row.artwork_url = covers
            .get(&ciacco_core::plugins::format_plugin_uri(
                plugin_id,
                row.remote_id.trim(),
            ))
            .cloned();
    }
    remember_plugin_covers(core, &covers);
    let tracks = rows
        .into_iter()
        .map(|row| native_plugin_track(plugin_id, row))
        .collect::<Result<Vec<_>, _>>();
    let tracks = match tracks {
        Ok(tracks) => tracks,
        Err(err) => return err_json(err),
    };
    let request = if preserve_queue {
        let [track]: [Track; 1] = match tracks.try_into() {
            Ok(track) => track,
            Err(_) => return err_json("Solo se puede insertar una pista de búsqueda"),
        };
        core.inner.player.begin_plugin_play_now(track)
    } else {
        core.inner.player.begin_plugin_queue(tracks, start_index)
    };
    schedule_plugin_play(core, request, Some(covers))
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

enum UnifiedQueueTrack {
    Local(Box<Track>),
    Remote {
        plugin_id: String,
        meta: ciacco_core::plugins::PluginTrack,
    },
}

type UnifiedQueueResult = (Vec<Track>, Vec<bool>, BTreeMap<String, String>);

fn unified_queue_tracks(core: &DesktopCore, rows_json: &str) -> Result<UnifiedQueueResult, String> {
    if rows_json.len() > 4 * 1024 * 1024 {
        return Err("La lista supera el tamaño admitido".to_string());
    }
    let rows: Vec<UnifiedQueueRow> = serde_json::from_str(rows_json)
        .map_err(|_| "La lista de pistas no es válida".to_string())?;
    if rows.is_empty() {
        return Err("No hay pistas que reproducir".to_string());
    }
    if rows.len() > ciacco_core::player::queue::MAX_STORED_QUEUE {
        return Err("No se puede iniciar esa posición de la lista".to_string());
    }

    let mut resolved = Vec::with_capacity(rows.len());
    let mut remote_by_plugin: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for row in rows {
        let title = row.title.trim();
        if row.local {
            if row.track_id <= 0 {
                return Err("La pista local no es válida".to_string());
            }
            let track = core
                .inner
                .db
                .get_track_by_id(row.track_id)
                .map_err(|err| err.to_string())?
                .ok_or_else(|| "La pista local ya no existe en la biblioteca".to_string())?;
            resolved.push(UnifiedQueueTrack::Local(Box::new(track)));
            continue;
        }

        let plugin_id = row.plugin_id.trim();
        ciacco_core::plugins::validate_plugin_id(plugin_id).map_err(|err| err.to_string())?;
        let remote_id = row.remote_id.trim();
        if remote_id.is_empty() || remote_id.len() > 512 || remote_id.chars().any(char::is_control)
        {
            return Err("Identificador remoto de pista inválido".to_string());
        }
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
        let index = resolved.len();
        remote_by_plugin
            .entry(plugin_id.to_string())
            .or_default()
            .push(index);
        resolved.push(UnifiedQueueTrack::Remote {
            plugin_id: plugin_id.to_string(),
            meta,
        });
    }

    let mut covers_by_plugin: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for (plugin_id, indices) in &remote_by_plugin {
        let metas = indices
            .iter()
            .filter_map(|&index| match &resolved[index] {
                UnifiedQueueTrack::Remote { meta, .. } => Some(meta.clone()),
                UnifiedQueueTrack::Local(_) => None,
            })
            .collect::<Vec<_>>();
        let covers = native_plugin_covers(core, plugin_id, &metas);
        remember_plugin_covers(core, &covers);
        covers_by_plugin.insert(plugin_id.clone(), covers);
    }

    let mut tracks = Vec::with_capacity(resolved.len());
    let mut remote_flags = Vec::with_capacity(resolved.len());
    for row in resolved {
        match row {
            UnifiedQueueTrack::Local(track) => {
                tracks.push(*track);
                remote_flags.push(false);
            }
            UnifiedQueueTrack::Remote {
                plugin_id,
                mut meta,
            } => {
                let uri =
                    ciacco_core::plugins::format_plugin_uri(&plugin_id, meta.remote_id.trim());
                meta.artwork_url = covers_by_plugin
                    .get(&plugin_id)
                    .and_then(|covers| covers.get(&uri))
                    .cloned();
                tracks.push(native_plugin_track(&plugin_id, meta)?);
                remote_flags.push(true);
            }
        }
    }
    let covers = covers_by_plugin.into_values().flatten().collect();
    Ok((tracks, remote_flags, covers))
}

pub fn unified_play_queue_request(
    core: &DesktopCore,
    rows_json: &str,
    start_index: usize,
) -> String {
    let (tracks, remote_flags, covers) = match unified_queue_tracks(core, rows_json) {
        Ok(result) => result,
        Err(err) => return err_json(err),
    };
    if start_index >= tracks.len() {
        return err_json("No se puede iniciar esa posición de la lista");
    }
    if remote_flags[start_index] {
        let request = core.inner.player.begin_plugin_queue(tracks, start_index);
        return schedule_plugin_play(core, request, Some(covers));
    }
    match core.inner.player.play_queue(tracks, start_index) {
        Ok(snapshot) => ok_json(snapshot),
        Err(err) => err_json(err),
    }
}

pub fn unified_enqueue_request(core: &DesktopCore, rows_json: &str) -> String {
    let (tracks, remote_flags, covers) = match unified_queue_tracks(core, rows_json) {
        Ok(result) => result,
        Err(err) => return err_json(err),
    };
    let queue_empty = core.inner.player.snapshot().queue_len == 0;
    if queue_empty && remote_flags.first().copied().unwrap_or(false) {
        let request = core.inner.player.begin_plugin_queue(tracks, 0);
        return schedule_plugin_play(core, request, Some(covers));
    }
    match core.inner.player.enqueue(tracks) {
        Ok(snapshot) => ok_json(snapshot),
        Err(err) => err_json(err),
    }
}

/// A blank reply means the ordinary local/stop path must be used. The
/// request contains no resolved media URL or authentication metadata.
pub fn plugin_next_request(core: &DesktopCore) -> String {
    match core.inner.player.begin_plugin_next() {
        Ok(Some(request)) => {
            let covers = plugin_cover_snapshot(core);
            schedule_plugin_play(core, Ok(request), Some(covers))
        }
        Ok(None) => String::new(),
        Err(err) => err_json(err),
    }
}

/// Like Next, a blank reply means Previous should use ordinary local transport.
pub fn plugin_previous_request(core: &DesktopCore) -> String {
    match core.inner.player.begin_plugin_previous() {
        Ok(Some(request)) => {
            schedule_plugin_play(core, Ok(request), Some(plugin_cover_snapshot(core)))
        }
        Ok(None) => String::new(),
        Err(err) => err_json(err),
    }
}

/// Play an existing remote occurrence without blocking the Qt event loop or
/// replacing the queue. An out-of-date index must never start a different row.
pub fn plugin_play_queue_index_request(core: &DesktopCore, index: usize, entry_id: &str) -> String {
    let request = core.inner.player.begin_plugin_queue_index(index, entry_id);
    let covers = plugin_cover_snapshot(core);
    schedule_plugin_play(core, request, Some(covers))
}

fn native_plugin_covers(
    core: &DesktopCore,
    plugin_id: &str,
    rows: &[ciacco_core::plugins::PluginTrack],
) -> std::collections::BTreeMap<String, String> {
    let Ok(info) = core.inner.plugins.get_plugin(plugin_id) else {
        return Default::default();
    };
    if !info.enabled {
        return Default::default();
    }
    let configured_base_url = info.config.get("baseUrl").and_then(|v| v.as_str());
    rows.iter()
        .filter_map(|row| {
            let cover = ciacco_core::plugins::public_catalog_artwork_for(
                &info.manifest,
                configured_base_url,
                row.artwork_url.clone(),
            )?;
            Some((
                ciacco_core::plugins::format_plugin_uri(plugin_id, row.remote_id.trim()),
                cover,
            ))
        })
        .collect()
}

const MAX_PLUGIN_COVER_CACHE: usize = 8192;

fn remember_plugin_covers(core: &DesktopCore, covers: &BTreeMap<String, String>) {
    if covers.is_empty() {
        return;
    }
    let mut cache = core
        .plugin_covers
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    if cache.len().saturating_add(covers.len()) > MAX_PLUGIN_COVER_CACHE {
        cache.clear();
    }
    for (uri, url) in covers {
        cache.insert(uri.clone(), url.clone());
    }
}

fn plugin_cover_snapshot(core: &DesktopCore) -> BTreeMap<String, String> {
    core.plugin_covers
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .clone()
}

fn forget_plugin_covers(core: &DesktopCore, plugin_id: &str) {
    let prefix = format!("plugin://{plugin_id}/");
    core.plugin_covers
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .retain(|uri, _| !uri.starts_with(&prefix));
}

fn native_plugin_track(
    plugin_id: &str,
    meta: ciacco_core::plugins::PluginTrack,
) -> Result<Track, &'static str> {
    let remote_id = meta.remote_id.trim();
    if remote_id.is_empty() || remote_id.len() > 512 || remote_id.chars().any(char::is_control) {
        return Err("Identificador remoto de pista inválido");
    }
    let title = meta.title.trim();
    let title = if title.is_empty() { remote_id } else { title };
    Ok(Track {
        id: 0,
        path: ciacco_core::plugins::format_plugin_uri(plugin_id, remote_id),
        file_name: remote_id.to_string(),
        title: title.chars().take(512).collect(),
        artists: meta
            .artists
            .into_iter()
            .take(16)
            .map(|artist| artist.trim().chars().take(256).collect::<String>())
            .filter(|artist| !artist.is_empty())
            .collect(),
        album_title: meta.album.trim().chars().take(512).collect(),
        duration_ms: meta.duration_ms,
        artwork_url: meta.artwork_url,
        mime_type: meta.mime_type.unwrap_or_default(),
        bit_rate: meta.bitrate.unwrap_or(0),
        lossless: meta.lossless.unwrap_or(false),
        ..Track::default()
    })
}

fn schedule_plugin_play(
    core: &DesktopCore,
    request: ciacco_core::contracts::CoreResult<ciacco_core::player::PluginPlayRequest>,
    covers: Option<std::collections::BTreeMap<String, String>>,
) -> String {
    let request = match request {
        Ok(request) => request,
        Err(err) => return err_json(err),
    };
    let plugin_id = request.source_id().to_string();
    let cancellation = request.cancellation();
    let result = spawn_async(core, "plugin_play", async move {
        tokio::task::spawn_blocking(move || request.finish())
            .await
            .map_err(|_| "No se pudo preparar la pista de la fuente".to_string())?
            .map_err(|err| match err {
                ciacco_core::contracts::CoreError::Conflict(_) => err.to_string(),
                ciacco_core::contracts::CoreError::NotFound(_) => {
                    "No se encuentra el manifiesto de esta fuente".to_string()
                }
                _ => "La fuente no pudo reproducir esta pista".to_string(),
            })?;
        Ok(serde_json::json!({"covers": covers}))
    });
    match result {
        Ok(id) => {
            let mut pending = core
                .plugin_play_cancel
                .lock()
                .unwrap_or_else(|p| p.into_inner());
            if let Some((_, previous)) = pending.replace((id, cancellation)) {
                previous.cancel();
            }
            ok_json(
                serde_json::json!({"requestId": id, "kind": "plugin_play", "pluginId": plugin_id}),
            )
        }
        Err(err) => err_json(err),
    }
}

pub fn cancel_plugin_play(core: &DesktopCore, request_id: u64) -> bool {
    let mut pending = core
        .plugin_play_cancel
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    if pending
        .as_ref()
        .is_some_and(|(id, cancellation)| *id == request_id && cancellation.cancel())
    {
        pending.take();
        true
    } else {
        false
    }
}

pub fn plugins_marketplace_request(core: &DesktopCore) -> String {
    let inner = Arc::clone(&core.inner);
    let result = spawn_async(core, "plugins_marketplace", async move {
        let entries = tokio::task::spawn_blocking(move || inner.plugins.fetch_marketplace())
            .await
            .map_err(|err| err.to_string())?
            .map_err(|err| err.to_string())?;
        serde_json::to_value(entries).map_err(|err| err.to_string())
    });
    match result {
        Ok(id) => request_started(id, "plugins_marketplace"),
        Err(err) => err_json(err),
    }
}

pub fn normalize_plugin_registry_json(address: &str) -> String {
    match ciacco_core::plugins::normalize_registry_address(address) {
        Ok(address) => ok_json(address),
        Err(err) => err_json(err),
    }
}

pub fn plugins_catalogue_request(core: &DesktopCore, mode: &str, address: &str) -> String {
    use ciacco_core::plugins::RegistryRefresh;
    let (mode, include_official) = mode
        .strip_prefix("configured:")
        .map_or((mode, true), |configured| (configured, false));
    let refresh = match mode {
        "cache" => RegistryRefresh::Cached,
        "open" => RegistryRefresh::Open,
        "refresh" => RegistryRefresh::All,
        "add" => match ciacco_core::plugins::normalize_registry_address(address) {
            Ok(address) => RegistryRefresh::One(address),
            Err(err) => return err_json(err),
        },
        _ => return err_json("Modo de consulta de catálogo no válido"),
    };
    let inner = Arc::clone(&core.inner);
    let result = spawn_async(core, "plugins_catalogue", async move {
        let report = tokio::task::spawn_blocking(move || {
            if include_official {
                inner.plugins.discover_plugin_catalogue(refresh)
            } else {
                inner.plugins.fetch_marketplace_catalogue(refresh)
            }
        })
        .await
        .map_err(|_| "No se pudo iniciar la consulta del catálogo".to_string())?
        .map_err(|err| err.to_string())?;
        serde_json::to_value(report).map_err(|err| err.to_string())
    });
    match result {
        Ok(id) => request_started(id, "plugins_catalogue"),
        Err(err) => err_json(err),
    }
}

pub fn plugin_catalogue_install_request(core: &DesktopCore, entry_json: &str) -> String {
    let entry: ciacco_core::plugins::RegistryEntry = match serde_json::from_str(entry_json) {
        Ok(entry) => entry,
        Err(_) => return err_json("No se pudo verificar la ficha del catálogo"),
    };
    let inner = Arc::clone(&core.inner);
    let result = spawn_async(core, "plugin_install", async move {
        let info =
            tokio::task::spawn_blocking(move || inner.plugins.install_catalogue_entry(&entry))
                .await
                .map_err(|_| "No se pudo iniciar la instalación del plugin".to_string())?
                .map_err(|err| err.to_string())?;
        serde_json::to_value(info).map_err(|err| err.to_string())
    });
    match result {
        Ok(id) => request_started(id, "plugin_install"),
        Err(err) => err_json(err),
    }
}

pub fn plugin_install_request(core: &DesktopCore, url: &str, sha256: &str) -> String {
    let url_trimmed = url.trim().to_string();
    if url_trimmed.is_empty() {
        return err_json("La URL del plugin no puede estar vacía");
    }
    let sha_trimmed = sha256.trim().to_string();
    let inner = Arc::clone(&core.inner);
    let result = spawn_async(core, "plugin_install", async move {
        let info = tokio::task::spawn_blocking(move || {
            let expected = (!sha_trimmed.is_empty()).then_some(sha_trimmed.as_str());
            inner.plugins.install_from_url(&url_trimmed, expected)
        })
        .await
        .map_err(|err| err.to_string())?
        .map_err(|err| err.to_string())?;
        serde_json::to_value(info).map_err(|err| err.to_string())
    });
    match result {
        Ok(id) => request_started(id, "plugin_install"),
        Err(err) => err_json(err),
    }
}

pub fn plugin_home_request(core: &DesktopCore, plugin_id: &str) -> String {
    if let Err(err) = core
        .inner
        .plugins
        .check_capability(plugin_id, PluginCapability::Home)
    {
        return err_json(err);
    }
    let plugin_id = plugin_id.to_string();
    let inner = Arc::clone(&core.inner);
    let result = spawn_async(core, "plugin_home", async move {
        let feed = tokio::task::spawn_blocking(move || inner.plugins.get_home(&plugin_id))
            .await
            .map_err(|err| err.to_string())?
            .map_err(|err| err.to_string())?;
        serde_json::to_value(feed).map_err(|err| err.to_string())
    });
    match result {
        Ok(id) => request_started(id, "plugin_home"),
        Err(err) => err_json(err),
    }
}

pub fn plugin_health_request(core: &DesktopCore, plugin_id: &str) -> String {
    if let Err(err) = core
        .inner
        .plugins
        .check_capability(plugin_id, PluginCapability::Health)
    {
        return err_json(err);
    }
    let plugin_id = plugin_id.to_string();
    let inner = Arc::clone(&core.inner);
    let result = spawn_async(core, "plugin_health", async move {
        let health = tokio::task::spawn_blocking(move || inner.plugins.get_health(&plugin_id))
            .await
            .map_err(|err| err.to_string())?
            .map_err(|err| err.to_string())?;
        serde_json::to_value(health).map_err(|err| err.to_string())
    });
    match result {
        Ok(id) => request_started(id, "plugin_health"),
        Err(err) => err_json(err),
    }
}

fn plugin_auth_request(
    core: &DesktopCore,
    plugin_id: &str,
    kind: &'static str,
    action: fn(
        &ciacco_core::plugins::PluginManager,
        &str,
    ) -> ciacco_core::contracts::CoreResult<ciacco_core::plugins::PluginAuthStatus>,
) -> String {
    if let Err(err) = core
        .inner
        .plugins
        .check_capability(plugin_id, PluginCapability::Auth)
    {
        return err_json(err);
    }
    let plugin_id = plugin_id.to_string();
    let inner = Arc::clone(&core.inner);
    let result = spawn_async(core, kind, async move {
        let status = tokio::task::spawn_blocking(move || action(&inner.plugins, &plugin_id))
            .await
            .map_err(|err| err.to_string())?
            .map_err(|err| err.to_string())?;
        serde_json::to_value(status).map_err(|err| err.to_string())
    });
    match result {
        Ok(id) => request_started(id, kind),
        Err(err) => err_json(err),
    }
}

pub fn plugin_auth_status_request(core: &DesktopCore, plugin_id: &str) -> String {
    plugin_auth_request(core, plugin_id, "plugin_auth_status", |plugins, id| {
        plugins.get_auth_status(id)
    })
}

pub fn plugin_auth_start_request(core: &DesktopCore, plugin_id: &str) -> String {
    plugin_auth_request(core, plugin_id, "plugin_auth_start", |plugins, id| {
        plugins.begin_auth(id)
    })
}

pub fn plugin_auth_logout_request(core: &DesktopCore, plugin_id: &str) -> String {
    plugin_auth_request(core, plugin_id, "plugin_auth_logout", |plugins, id| {
        plugins.logout_auth(id)
    })
}

pub fn plugin_user_library_request(
    core: &DesktopCore,
    plugin_id: &str,
    collection_kind: &str,
    page: u32,
) -> String {
    use ciacco_core::plugins::PluginUserLibraryKind;

    let kind = match collection_kind {
        "playlists" => PluginUserLibraryKind::Playlists,
        "likes" => PluginUserLibraryKind::Likes,
        _ => return err_json("Tipo de biblioteca de fuente no válido."),
    };
    let plugin_id = plugin_id.to_owned();
    let inner = Arc::clone(&core.inner);
    let request = spawn_async(core, "plugin_user_library", async move {
        let result = tokio::task::spawn_blocking(move || {
            inner.plugins.get_user_library_page(&plugin_id, kind, page)
        })
        .await
        .map_err(|_| "No se pudo consultar la biblioteca de la fuente.".to_string())?
        .map_err(|err| match err {
            ciacco_core::contracts::CoreError::Conflict(message) => message,
            _ => "No se pudo consultar la biblioteca de la fuente.".to_string(),
        })?;
        serde_json::to_value(result).map_err(|err| err.to_string())
    });
    match request {
        Ok(id) => request_started(id, "plugin_user_library"),
        Err(err) => err_json(err),
    }
}

pub fn plugin_lyrics_request(core: &DesktopCore, plugin_id: &str, remote_id: &str) -> String {
    if let Err(err) = core
        .inner
        .plugins
        .check_capability(plugin_id, PluginCapability::Lyrics)
    {
        return err_json(err);
    }
    let plugin_id = plugin_id.to_string();
    let remote_id = remote_id.to_string();
    let inner = Arc::clone(&core.inner);
    let result = spawn_async(core, "plugin_lyrics", async move {
        let lyric =
            tokio::task::spawn_blocking(move || inner.plugins.get_lyrics(&plugin_id, &remote_id))
                .await
                .map_err(|_| "No se pudo preparar la letra de la fuente".to_string())?
                .map_err(|err| match err {
                    ciacco_core::contracts::CoreError::Conflict(_) => err.to_string(),
                    _ => "La letra no está disponible en esta fuente".to_string(),
                })?;
        serde_json::to_value(lyric).map_err(|err| err.to_string())
    });
    match result {
        Ok(id) => request_started(id, "plugin_lyrics"),
        Err(err) => err_json(err),
    }
}

pub fn plugin_search_request(
    core: &DesktopCore,
    plugin_id: &str,
    query: &str,
    kind: &str,
    page: u32,
) -> String {
    if let Err(err) = core
        .inner
        .plugins
        .check_capability(plugin_id, PluginCapability::Search)
    {
        return err_json(err);
    }
    let plugin_id = plugin_id.to_string();
    let query = query.trim().to_string();
    if query.len() > 512 {
        return err_json("La búsqueda de fuente admite hasta 512 bytes");
    }
    if query.is_empty()
        && core
            .inner
            .plugins
            .check_capability(plugin_id.as_str(), PluginCapability::Home)
            .is_ok()
    {
        return err_json("Abre el catálogo de inicio de la fuente o escribe qué buscar");
    }
    let kind_trimmed = kind.trim();
    let kind = if kind_trimmed.is_empty() {
        "track".to_string()
    } else {
        kind_trimmed.to_string()
    };
    let inner = Arc::clone(&core.inner);
    let result = spawn_async(core, "plugin_search", async move {
        let res = tokio::task::spawn_blocking(move || {
            inner.plugins.search(&plugin_id, &query, &kind, page)
        })
        .await
        .map_err(|err| err.to_string())?
        .map_err(|err| err.to_string())?;
        serde_json::to_value(res).map_err(|err| err.to_string())
    });
    match result {
        Ok(id) => request_started(id, "plugin_search"),
        Err(err) => err_json(err),
    }
}

pub fn plugin_artist_request(core: &DesktopCore, plugin_id: &str, remote_id: &str) -> String {
    if let Err(err) = core
        .inner
        .plugins
        .check_capability(plugin_id, PluginCapability::Search)
    {
        return err_json(err);
    }
    let remote_id = remote_id.trim().to_string();
    if remote_id.is_empty() {
        return err_json("remoteId de artista vacío");
    }
    let plugin_id = plugin_id.to_string();
    let inner = Arc::clone(&core.inner);
    let result = start_remote_artist(core, "plugin_artist", inner, plugin_id, remote_id);
    match result {
        Ok(id) => request_started(id, "plugin_artist"),
        Err(err) => err_json(err),
    }
}

pub fn plugin_artist_tracks_request(
    core: &DesktopCore,
    plugin_id: &str,
    remote_id: &str,
    page: u32,
    generation: u64,
) -> String {
    let clock = Arc::clone(&core.artist_source_generation);
    let plugin_id = plugin_id.to_owned();
    let remote_id = remote_id.to_owned();
    let inner = Arc::clone(&core.inner);
    let request = spawn_artist_read(core, "plugin_artist_tracks", |live| async move {
        let result = inner
            .plugins
            .browse_artist_tracks(plugin_id, remote_id, page, move || {
                live.load(Ordering::Acquire)
                    && (generation == 0 || clock.load(Ordering::Acquire) == generation)
            })
            .await
            .map_err(|err| err.to_string())?;
        serde_json::to_value(result).map_err(|err| err.to_string())
    });
    match request {
        Ok(id) => request_started(id, "plugin_artist_tracks"),
        Err(err) => err_json(err),
    }
}

fn start_remote_artist(
    core: &DesktopCore,
    kind: &'static str,
    inner: Arc<CiaccoCore>,
    plugin_id: String,
    remote_id: String,
) -> Result<u64, String> {
    spawn_artist_read(core, kind, |live| async move {
        let detail = inner
            .plugins
            .browse_artist(plugin_id, remote_id, move || live.load(Ordering::Acquire))
            .await
            .map_err(|err| err.to_string())?;
        serde_json::to_value(detail).map_err(|err| err.to_string())
    })
}

pub fn plugin_detail_request(
    core: &DesktopCore,
    plugin_id: &str,
    detail_kind: &str,
    remote_id: &str,
) -> String {
    if let Err(err) = core
        .inner
        .plugins
        .check_capability(plugin_id, PluginCapability::Search)
    {
        return err_json(err);
    }
    let plugin_id = plugin_id.to_string();
    let detail_kind = detail_kind.trim().to_ascii_lowercase();
    let remote_id = remote_id.trim().to_string();
    if remote_id.is_empty() {
        return err_json("identificador remoto vacío");
    }
    if !matches!(
        detail_kind.as_str(),
        "album"
            | "playlist"
            | "artist"
            | "related"
            | "radio-track"
            | "radio-artist"
            | "radio-playlist"
    ) {
        return err_json(format!("tipo de detalle no soportado: {detail_kind}"));
    }
    let inner = Arc::clone(&core.inner);
    if detail_kind == "artist" {
        return match start_remote_artist(core, "plugin_detail", inner, plugin_id, remote_id) {
            Ok(id) => request_started(id, "plugin_detail"),
            Err(err) => err_json(err),
        };
    }
    let result = spawn_async(core, "plugin_detail", async move {
        tokio::task::spawn_blocking(move || -> Result<serde_json::Value, String> {
            let json = match detail_kind.as_str() {
                "album" => serde_json::to_value(
                    inner
                        .plugins
                        .get_album(&plugin_id, &remote_id)
                        .map_err(|err| err.to_string())?,
                ),
                "playlist" => serde_json::to_value(
                    inner
                        .plugins
                        .get_playlist(&plugin_id, &remote_id)
                        .map_err(|err| err.to_string())?,
                ),
                "related" => serde_json::to_value(
                    inner
                        .plugins
                        .get_related(&plugin_id, &remote_id)
                        .map_err(|err| err.to_string())?,
                ),
                other => {
                    let page = inner
                        .plugins
                        .get_radio(
                            &plugin_id,
                            other.trim_start_matches("radio-"),
                            &remote_id,
                            0,
                        )
                        .map_err(|err| err.to_string())?;
                    serde_json::to_value(page)
                }
            };
            json.map_err(|err| err.to_string())
        })
        .await
        .map_err(|err| err.to_string())?
    });
    match result {
        Ok(id) => request_started(id, "plugin_detail"),
        Err(err) => err_json(err),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn plugin_download_request(
    core: &DesktopCore,
    plugin_id: &str,
    remote_id: &str,
    title: &str,
    artist: &str,
    album: &str,
    duration_ms: i64,
    artwork_url: &str,
) -> String {
    if let Err(err) = core
        .inner
        .plugins
        .check_capability(plugin_id, PluginCapability::Download)
    {
        return err_json(err);
    }
    let remote = remote_id.trim();
    if remote.is_empty() {
        return err_json("remoteId de pista vacío");
    }
    let plugin_id = plugin_id.to_string();
    let sanitized_artwork = core
        .inner
        .plugins
        .get_plugin(plugin_id.as_str())
        .ok()
        .filter(|info| info.enabled)
        .and_then(|info| {
            let configured_base_url = info.config.get("baseUrl").and_then(|value| value.as_str());
            ciacco_core::plugins::public_catalog_artwork_for(
                &info.manifest,
                configured_base_url,
                (!artwork_url.trim().is_empty()).then(|| artwork_url.trim().to_string()),
            )
        })
        .unwrap_or_default();
    let track = build_plugin_track_model(
        remote,
        title,
        artist,
        album,
        duration_ms,
        &sanitized_artwork,
    );
    let inner = Arc::clone(&core.inner);
    let result = spawn_async(core, "plugin_download", async move {
        let worker = Arc::clone(&inner);
        let outcome = tokio::task::spawn_blocking(move || {
            worker.download_plugin_track(&plugin_id, &track, None)
        })
        .await
        .map_err(|err| err.to_string())?
        .map_err(|err| err.to_string())?;
        inner.sink.emit(CoreEvent::LibraryUpdated);
        serde_json::to_value(outcome).map_err(|err| err.to_string())
    });
    match result {
        Ok(id) => request_started(id, "plugin_download"),
        Err(err) => err_json(err),
    }
}

pub fn plugin_download_album_request(
    core: &DesktopCore,
    plugin_id: &str,
    remote_id: &str,
) -> String {
    if let Err(err) = core
        .inner
        .plugins
        .check_capability(plugin_id, PluginCapability::Download)
    {
        return err_json(err);
    }
    if let Err(err) = core
        .inner
        .plugins
        .check_capability(plugin_id, PluginCapability::Search)
    {
        return err_json(err);
    }
    let remote = remote_id.trim();
    if remote.is_empty() {
        return err_json("remoteId de álbum vacío");
    }
    let plugin_id = plugin_id.to_string();
    let remote = remote.to_string();
    let inner = Arc::clone(&core.inner);
    let result = spawn_async(core, "plugin_album_download", async move {
        let worker = Arc::clone(&inner);
        let outcome = tokio::task::spawn_blocking(move || {
            worker.download_plugin_album(&plugin_id, &remote, None)
        })
        .await
        .map_err(|err| err.to_string())?
        .map_err(|err| err.to_string())?;
        inner.sink.emit(CoreEvent::LibraryUpdated);
        serde_json::to_value(outcome).map_err(|err| err.to_string())
    });
    match result {
        Ok(id) => request_started(id, "plugin_album_download"),
        Err(err) => err_json(err),
    }
}

pub fn plugin_import_playlist_request(
    core: &DesktopCore,
    plugin_id: &str,
    remote_id: &str,
) -> String {
    if let Err(err) = core
        .inner
        .plugins
        .check_capability(plugin_id, PluginCapability::ImportPlaylists)
    {
        return err_json(err);
    }
    let remote = remote_id.trim().to_string();
    if remote.is_empty() {
        return err_json("remoteId de playlist vacío");
    }
    let plugin_id = plugin_id.to_string();
    let inner = Arc::clone(&core.inner);
    let result = spawn_async(core, "plugin_import_playlist", async move {
        let worker = Arc::clone(&inner);
        let report = tokio::task::spawn_blocking(move || {
            worker.import_plugin_playlist(&plugin_id, &remote, None)
        })
        .await
        .map_err(|err| err.to_string())?
        .map_err(|err| err.to_string())?;
        inner.sink.emit(CoreEvent::LibraryUpdated);
        serde_json::to_value(report).map_err(|err| err.to_string())
    });
    match result {
        Ok(id) => request_started(id, "plugin_import_playlist"),
        Err(err) => err_json(err),
    }
}

pub fn plugin_import_likes_request(core: &DesktopCore, plugin_id: &str) -> String {
    if let Err(err) = core
        .inner
        .plugins
        .check_capability(plugin_id, PluginCapability::ImportLikes)
    {
        return err_json(err);
    }
    let plugin_id = plugin_id.to_string();
    let inner = Arc::clone(&core.inner);
    let result = spawn_async(core, "plugin_import_likes", async move {
        let worker = Arc::clone(&inner);
        let report =
            tokio::task::spawn_blocking(move || worker.import_plugin_likes_all(&plugin_id))
                .await
                .map_err(|err| err.to_string())?
                .map_err(|err| err.to_string())?;
        inner.sink.emit(CoreEvent::LibraryUpdated);
        serde_json::to_value(report).map_err(|err| err.to_string())
    });
    match result {
        Ok(id) => request_started(id, "plugin_import_likes"),
        Err(err) => err_json(err),
    }
}

pub fn plugin_import_subscriptions_request(core: &DesktopCore, plugin_id: &str) -> String {
    if let Err(err) = core
        .inner
        .plugins
        .check_capability(plugin_id, PluginCapability::ImportSubscriptions)
    {
        return err_json(err);
    }
    let plugin_id = plugin_id.to_string();
    let inner = Arc::clone(&core.inner);
    let result = spawn_async(core, "plugin_import_subscriptions", async move {
        let worker = Arc::clone(&inner);
        let report =
            tokio::task::spawn_blocking(move || worker.import_plugin_subscriptions_all(&plugin_id))
                .await
                .map_err(|err| err.to_string())?
                .map_err(|err| err.to_string())?;
        inner.sink.emit(CoreEvent::LibraryUpdated);
        serde_json::to_value(report).map_err(|err| err.to_string())
    });
    match result {
        Ok(id) => request_started(id, "plugin_import_subscriptions"),
        Err(err) => err_json(err),
    }
}

fn sync_media_controls(core: &DesktopCore, snapshot: &PlayerSnapshot) {
    let mut guard = core
        .media_controls
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    let Some(mc) = guard.as_mut() else {
        return;
    };
    if !mc.is_active() {
        return;
    }
    let cover_path = core
        .inner
        .db
        .resolve_cover_art_path(snapshot.artwork_id.as_deref());
    mc.update_from_snapshot(snapshot, cover_path.as_deref());
}

async fn read_json_limited<T: DeserializeOwned>(
    response: reqwest::Response,
    max_bytes: usize,
) -> Result<T, String> {
    if let Some(len) = response.content_length() {
        if len > max_bytes as u64 {
            return Err(format!(
                "Response too large: {len} bytes (limit {max_bytes})"
            ));
        }
    }
    let mut body = Vec::new();
    let mut response = response;
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|err| format!("Failed to read response body: {err}"))?
    {
        if body.len() + chunk.len() > max_bytes {
            return Err(format!("Response exceeds {max_bytes} byte limit"));
        }
        body.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&body).map_err(|err| format!("Invalid JSON response: {err}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::io::Write;
    use std::time::{Instant, SystemTime, UNIX_EPOCH};

    fn temp_root(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("ciacco-desktop-ffi-{label}-{nanos}"))
    }

    fn ok_envelope(json: &str) -> serde_json::Value {
        let value: serde_json::Value = serde_json::from_str(json).expect("valid envelope JSON");
        assert_eq!(value["ok"], true, "envelope failed: {json}");
        value["data"].clone()
    }

    #[test]
    fn shutdown_invalidates_queued_and_active_artist_browse_work() {
        let tmp = temp_root("artist-browse-shutdown");
        let mut core = boot_core(tmp.to_str().unwrap(), "", false, false, false).unwrap();
        set_artist_source_generation(&core, 14);
        let route = core.artist_route_generation.load(Ordering::Acquire);
        let (release, wait) = tokio::sync::oneshot::channel();
        let id = spawn_artist_read(&core, "plugin_artist", |_| async move {
            let _ = wait.await;
            Ok(serde_json::Value::Null)
        })
        .unwrap();
        let live = core.artist_reads.lock().unwrap()[&id].clone();
        shutdown_core(&mut core);
        let stopped = !live.load(Ordering::Acquire)
            && core.artist_reads.lock().unwrap().is_empty()
            && core.artist_source_generation.load(Ordering::Acquire) != 14
            && core.artist_route_generation.load(Ordering::Acquire) != route;
        let _ = release.send(());
        assert!(stopped, "closing the owner must revoke artist browse work");
        drop(core);
        let _ = std::fs::remove_dir_all(tmp);
    }

    #[test]
    fn artist_browse_cancels_only_its_request_id_and_reaps_finished_requests() {
        let tmp = temp_root("artist-browse-ids");
        let core = boot_core(tmp.to_str().unwrap(), "", false, false, false).unwrap();
        let (send, mut recv) = tokio::sync::oneshot::channel();
        let a = spawn_artist_read(&core, "plugin_artist", |live| async move {
            while live.load(Ordering::Acquire) {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            let _ = send.send(());
            Err("cancelled".into())
        })
        .unwrap();
        let (release, wait) = tokio::sync::oneshot::channel();
        let b = spawn_artist_read(&core, "plugin_artist", |live| async move {
            wait.await.unwrap();
            Ok(serde_json::json!(live.load(Ordering::Acquire)))
        })
        .unwrap();
        cancel_artist_read(&core, a);
        assert_ne!(a, b);
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while recv.try_recv().is_err() {
            assert!(
                std::time::Instant::now() < deadline,
                "first owner was not cancelled"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(core
            .artist_reads
            .lock()
            .unwrap()
            .get(&b)
            .unwrap()
            .load(Ordering::Acquire));
        release.send(()).unwrap();
        loop {
            let replies: serde_json::Value =
                serde_json::from_str(&poll_responses_json(&core)).unwrap();
            if let Some(reply) = replies.as_array().unwrap().iter().find(|r| r["id"] == b) {
                assert_eq!(reply["data"], true);
                break;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(core.artist_reads.lock().unwrap().is_empty());
        drop(core);
        let _ = std::fs::remove_dir_all(tmp);
    }

    #[cfg(windows)]
    #[test]
    fn library_watch_preference_rejects_unavailable_backend_shutdown_and_failed_writes() {
        let tmp = temp_root("watch-preference-errors");
        let path = tmp.to_str().unwrap();
        let mut core = boot_core(path, "", false, false, false).unwrap();
        for (support, code) in [
            (WatchSupport::Pending, "pending"),
            (WatchSupport::Unsupported, "unsupported"),
            (WatchSupport::Failed, "worker_unavailable"),
        ] {
            core.library_watch = Some(LibraryWatchWorker::with_test_support(support));
            assert_eq!(change_library_watch_preference(&mut core, true), Err(code));
            assert!(!core.inner.settings.get().library_auto_watch);
            assert_eq!(library_watch_status(&core)["active"], false);
        }
        core.library_watch = None;
        assert_eq!(
            change_library_watch_preference(&mut core, true),
            Err("worker_unavailable")
        );

        core.library_watch = Some(LibraryWatchWorker::with_test_support(
            WatchSupport::Available,
        ));
        let settings = core.inner.paths.settings_path();
        let saved = std::fs::read(&settings).ok();
        if saved.is_some() {
            std::fs::remove_file(&settings).unwrap();
        }
        // A directory cannot be replaced by the atomic settings-file rename.
        std::fs::create_dir(&settings).unwrap();
        assert_eq!(
            change_library_watch_preference(&mut core, true),
            Err("save_failed")
        );
        assert_eq!(library_watch_status(&core)["preferred"], false);
        assert_eq!(library_watch_status(&core)["active"], false);
        std::fs::remove_dir(&settings).unwrap();
        if let Some(saved) = saved {
            std::fs::write(&settings, saved).unwrap();
        }

        change_library_watch_preference(&mut core, true).unwrap();
        let saved = std::fs::read(&settings).unwrap();
        std::fs::remove_file(&settings).unwrap();
        std::fs::create_dir(&settings).unwrap();
        assert_eq!(
            change_library_watch_preference(&mut core, false),
            Err("save_failed")
        );
        assert_eq!(library_watch_status(&core)["preferred"], true);
        assert_eq!(library_watch_status(&core)["active"], true);
        std::fs::remove_dir(&settings).unwrap();
        std::fs::write(&settings, saved).unwrap();

        shutdown_core(&mut core);
        assert_eq!(
            change_library_watch_preference(&mut core, false),
            Err("stopping")
        );
        assert!(core.inner.settings.get().library_auto_watch);
        assert_eq!(library_watch_status(&core)["active"], false);
        drop(core);
        let _ = std::fs::remove_dir_all(tmp);
    }

    #[cfg(windows)]
    #[test]
    fn library_watch_preference_survives_restart_only_when_explicitly_enabled() {
        fn wait_for_probe(core: &DesktopCore) {
            let until = std::time::Instant::now() + Duration::from_secs(5);
            while library_watch_status(core)["support"] == "pending" {
                assert!(
                    std::time::Instant::now() < until,
                    "Windows probe did not finish"
                );
                std::thread::sleep(Duration::from_millis(15));
            }
        }

        let tmp = temp_root("watch-preference-restore");
        let path = tmp.to_str().unwrap();
        let mut core = boot_core(path, "", false, false, false).unwrap();
        assert_eq!(library_watch_status(&core)["preferred"], false);
        assert_eq!(library_watch_status(&core)["active"], false);
        restore_library_watch_preference(&mut core, true);
        wait_for_probe(&core);
        if library_watch_status(&core)["support"] == "unsupported" {
            assert_eq!(
                change_library_watch_preference(&mut core, true),
                Err("unsupported")
            );
            drop(core);
            let _ = std::fs::remove_dir_all(tmp);
            return;
        }
        assert_eq!(library_watch_status(&core)["support"], "available");
        assert_eq!(library_watch_status(&core)["active"], true);
        assert!(
            !core.inner.settings.get().library_auto_watch,
            "preview is transient"
        );
        change_library_watch_preference(&mut core, true).unwrap();
        assert_eq!(library_watch_status(&core)["preferred"], true);
        drop(core);

        let mut reopened = boot_core(path, "", false, false, false).unwrap();
        // Boot alone (smoke/route/CLI path) must not restore the preference.
        assert_eq!(library_watch_status(&reopened)["preferred"], true);
        assert_eq!(library_watch_status(&reopened)["active"], false);
        assert_eq!(library_watch_status(&reopened)["support"], "pending");
        restore_library_watch_preference(&mut reopened, false);
        wait_for_probe(&reopened);
        assert_eq!(library_watch_status(&reopened)["active"], true);

        change_library_watch_preference(&mut reopened, false).unwrap();
        assert_eq!(library_watch_status(&reopened)["preferred"], false);
        assert_eq!(library_watch_status(&reopened)["active"], false);
        let mut manual = reopened
            .library_watch
            .as_ref()
            .unwrap()
            .try_start_manual()
            .unwrap();
        assert!(manual.begin());
        manual.finish(ScanOutcome::Completed);
        drop(reopened);
        let reopened = boot_core(path, "", false, false, false).unwrap();
        assert_eq!(library_watch_status(&reopened)["preferred"], false);
        drop(reopened);
        let _ = std::fs::remove_dir_all(tmp);
    }

    // Run explicitly on a Windows NTFS temporary root. Real profiles are
    // never opened, and stores used by Qt/CLI startup fixtures stay manual.
    #[cfg(windows)]
    #[test]
    #[ignore = "Windows NTFS fixture with a synthetic directory junction"]
    fn watched_library_reconciles_incrementally_and_never_follows_a_junction() {
        use std::os::windows::process::CommandExt;
        use std::time::Instant;

        let scratch = temp_root("library-watch");
        let music = scratch.join("music");
        let profile = scratch.join("profile");
        let external = scratch.join("outside");
        let linked = music.join("legacy-folder");
        std::fs::create_dir_all(&linked).unwrap();
        std::fs::create_dir_all(&external).unwrap();

        let retained = write_test_wav(&linked, "saved-before-junction.wav");
        let removable = write_test_wav(&music, "retired.wav");
        write_test_wav(&external, "never-index-from-junction.wav");

        let mut core = boot_core(profile.to_str().unwrap(), "", false, false, false).unwrap();
        let initial: serde_json::Value =
            serde_json::from_str(&library_watch_status_json(&core)).unwrap();
        assert_eq!(initial["enabled"], false);
        ok_envelope(&library_add_folder_json(&core, music.to_str().unwrap()));
        let manual = ok_envelope(&start_library_scan(&core, false))["jobId"]
            .as_str()
            .unwrap()
            .to_owned();
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(job) = core.inner.jobs.get(&manual) {
                if job.state.is_terminal() {
                    assert_eq!(
                        job.state,
                        ciacco_core::jobs::JobState::Done,
                        "{:?}",
                        job.error
                    );
                    break;
                }
            }
            assert!(
                Instant::now() < deadline,
                "manual fixture scan did not finish"
            );
            std::thread::sleep(Duration::from_millis(15));
        }
        let rows = core.inner.db.get_tracks(None).unwrap();
        assert_eq!(rows.len(), 2);
        let old_id = rows
            .iter()
            .find(|track| track.file_name == "saved-before-junction.wav")
            .unwrap()
            .id;

        std::fs::remove_file(retained).unwrap();
        std::fs::remove_dir(&linked).unwrap();
        std::fs::remove_file(removable).unwrap();
        let junction = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command",
                "$ErrorActionPreference='Stop'; New-Item -ItemType Junction -Path $env:CIACCO_QA_LINK -Target $env:CIACCO_QA_TARGET | Out-Null"])
            .creation_flags(0x08000000)
            .env("CIACCO_QA_LINK", &linked)
            .env("CIACCO_QA_TARGET", &external)
            .status().unwrap();
        assert!(
            junction.success(),
            "temporary junction could not be created"
        );

        let nested = music.join("new").join("disc");
        std::fs::create_dir_all(&nested).unwrap();
        write_test_wav(&nested, "arrived-while-closed.wav");
        // An automatic scan must not queue analysis even if the user enabled
        // analysis for explicitly requested scans.
        core.inner
            .settings
            .patch(SettingsPatch {
                auto_analyze_library: Some(true),
                ..SettingsPatch::default()
            })
            .unwrap();
        restore_library_watch_preference(&mut core, true);
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            let tracks = core.inner.db.get_tracks(None).unwrap();
            if tracks
                .iter()
                .any(|track| track.file_name == "arrived-while-closed.wav")
            {
                assert!(!tracks.iter().any(|track| track.file_name == "retired.wav"));
                assert!(!tracks
                    .iter()
                    .any(|track| track.file_name == "never-index-from-junction.wav"));
                assert!(tracks.iter().any(|track| track.id == old_id));
                break;
            }
            assert!(
                Instant::now() < until,
                "initial background reconciliation did not finish"
            );
            std::thread::sleep(Duration::from_millis(15));
        }

        let later = music.join("after-watch");
        std::fs::create_dir_all(&later).unwrap();
        write_test_wav(&later, "fresh-notification.wav");
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            let tracks = core.inner.db.get_tracks(None).unwrap();
            if tracks
                .iter()
                .any(|track| track.file_name == "fresh-notification.wav")
            {
                break;
            }
            assert!(
                Instant::now() < until,
                "new nested folder event did not reach the indexer"
            );
            std::thread::sleep(Duration::from_millis(15));
        }

        std::fs::rename(
            later.join("fresh-notification.wav"),
            later.join("renamed-notification.wav"),
        )
        .unwrap();
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            let tracks = core.inner.db.get_tracks(None).unwrap();
            let jobs = core.inner.jobs.list();
            if tracks
                .iter()
                .any(|track| track.file_name == "renamed-notification.wav")
                && jobs.iter().all(|job| job.state.is_terminal())
            {
                assert!(!tracks
                    .iter()
                    .any(|track| track.file_name == "fresh-notification.wav"));
                assert!(
                    jobs.iter().all(|job| job.kind == "library-scan"),
                    "{jobs:?}"
                );
                break;
            }
            assert!(
                Instant::now() < until,
                "authorized rename was not reconciled"
            );
            std::thread::sleep(Duration::from_millis(15));
        }
        let summary = library_watch_status_json(&core);
        assert!(!summary.contains(&music.to_string_lossy()[..]));
        shutdown_core(&mut core);
        let rejected = set_library_watch_preference_json(&mut core, true);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&rejected).unwrap()["code"],
            "stopping"
        );
        let rejected: serde_json::Value =
            serde_json::from_str(&start_library_scan(&core, false)).unwrap();
        assert_eq!(rejected["ok"], false);
        let queued_before = core.inner.jobs.list().len();
        write_test_wav(&later, "after-shutdown.wav");
        std::thread::sleep(Duration::from_millis(1200));
        assert_eq!(core.inner.jobs.list().len(), queued_before);
        // No recursive teardown through the synthetic junction. The fixture
        // is disposable; remove the link itself after the watcher was stopped.
        std::fs::remove_dir(linked).unwrap();
    }

    fn alignment_fixture() -> ciacco_core::models::LyricsResult {
        use ciacco_core::models::{LyricsResult, LyricsSource};
        LyricsResult {
            source: LyricsSource::Lrc,
            text: "Hola mundo".into(),
            is_synced: true,
            lines: ciacco_core::integrations::lyrics::parse_lrc(
                "[00:00.10]<00:00.10>Hola <00:00.70>mundo",
            ),
            has_word_timing: true,
            ..LyricsResult::default()
        }
    }

    // These tests replace the engine at its call boundary. No models or
    // network access are needed; the same request policy and JSON are used.
    #[test]
    fn desktop_alignment_accepts_plain_reference_and_returns_word_times() {
        use ciacco_core::models::{LocalSyncPlan, LyricsResult};
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let result = runtime
            .block_on(complete_desktop_alignment(
                Some(LyricsResult {
                    text: "Hola mundo".into(),
                    ..LyricsResult::default()
                }),
                LocalSyncPlan::Lite,
                false,
                false,
                false,
                |text, lines| {
                    assert_eq!(text, "Hola mundo");
                    assert!(lines.is_empty());
                    std::future::ready(Ok(alignment_fixture()))
                },
            ))
            .unwrap();
        assert_eq!(result["isSynced"], true);
        assert_eq!(result["hasWordTiming"], true);
        assert_eq!(result["lines"][0]["words"][0]["timeMs"], 100);
        assert_eq!(result["lines"][0]["words"][1]["timeMs"], 700);
    }

    #[test]
    fn desktop_alignment_without_reference_generates_with_every_plan() {
        use ciacco_core::models::LocalSyncPlan;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        for plan in [
            LocalSyncPlan::Lite,
            LocalSyncPlan::Basic,
            LocalSyncPlan::Medium,
            LocalSyncPlan::Auto,
        ] {
            let mut called = false;
            let result = runtime
                .block_on(complete_desktop_alignment(
                    None,
                    plan,
                    false,
                    false,
                    false,
                    |text, lines| {
                        called = true;
                        assert!(text.is_empty() && lines.is_empty());
                        std::future::ready(Ok(alignment_fixture()))
                    },
                ))
                .unwrap();
            assert!(called);
            assert_eq!(result["hasWordTiming"], true);
        }
        for plan in [
            LocalSyncPlan::Auto,
            LocalSyncPlan::Basic,
            LocalSyncPlan::Medium,
        ] {
            let result = runtime
                .block_on(complete_desktop_alignment(
                    Some(alignment_fixture()),
                    plan,
                    false,
                    false,
                    true,
                    |text, lines| {
                        assert!(text.is_empty() && lines.is_empty());
                        std::future::ready(Ok(alignment_fixture()))
                    },
                ))
                .unwrap();
            assert_eq!(result["hasWordTiming"], true);
        }
    }

    fn panic_engine_called() -> std::future::Ready<Result<ciacco_core::models::LyricsResult, String>>
    {
        panic!("unexpected call to the alignment engine")
    }

    #[test]
    fn desktop_alignment_preserves_ready_words_and_repair_ignores_old_timings() {
        use ciacco_core::models::LocalSyncPlan;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let result = runtime
            .block_on(complete_desktop_alignment(
                Some(alignment_fixture()),
                LocalSyncPlan::Lite,
                false,
                false,
                false,
                |_, _| panic_engine_called(),
            ))
            .unwrap();
        assert_eq!(result["lines"][0]["words"][1]["timeMs"], 700);
        let err = runtime
            .block_on(complete_desktop_alignment(
                Some(alignment_fixture()),
                LocalSyncPlan::Lite,
                false,
                true,
                false,
                |text, lines| {
                    assert_eq!(text, "Hola mundo");
                    assert!(lines.is_empty());
                    std::future::ready(Err("fixture engine failed".into()))
                },
            ))
            .unwrap_err();
        assert_eq!(err, "fixture engine failed");
    }

    #[test]
    fn desktop_alignment_ffi_preserves_request_id_and_uses_compact_plan_when_models_are_missing() {
        let root = temp_root("align-preflight");
        let music = root.join("music");
        fs::create_dir_all(&music).unwrap();
        let wav = write_test_wav(&music, "Sin letra.wav");
        let core = boot_core(root.to_str().unwrap(), "", false, false, false).unwrap();
        let mut settings = core.inner.settings.get();
        settings.download_lyrics_online = false;
        settings.local_sync_plan = ciacco_core::models::LocalSyncPlan::Lite;
        core.inner.settings.replace(settings).unwrap();

        ok_envelope(&library_add_folder_json(&core, music.to_str().unwrap()));
        let scan = ok_envelope(&start_library_scan(&core, false));
        let scan_id = scan["jobId"].as_str().unwrap();
        let deadline = Instant::now() + std::time::Duration::from_secs(10);
        let track = loop {
            let jobs: Vec<serde_json::Value> = serde_json::from_str(&jobs_json(&core)).unwrap();
            if jobs
                .iter()
                .any(|job| job["id"] == scan_id && job["state"] == "done")
            {
                break core
                    .inner
                    .db
                    .get_track_by_path(wav.to_str().unwrap())
                    .unwrap()
                    .unwrap();
            }
            assert!(Instant::now() < deadline, "fixture scan did not finish");
            std::thread::sleep(std::time::Duration::from_millis(20));
        };

        let response_for = |options: &str| {
            let started = ok_envelope(&align_lyrics_request(&core, track.id, options));
            assert_eq!(started["kind"], "align");
            let request_id = started["requestId"].as_u64().unwrap();
            let deadline = Instant::now() + std::time::Duration::from_secs(5);
            loop {
                let responses: Vec<serde_json::Value> =
                    serde_json::from_str(&poll_responses_json(&core)).unwrap();
                if let Some(reply) = responses
                    .into_iter()
                    .find(|reply| reply["id"].as_u64() == Some(request_id))
                {
                    assert_eq!(reply["kind"], "align");
                    break reply;
                }
                assert!(
                    Instant::now() < deadline,
                    "alignment response did not arrive"
                );
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        };

        let expected_error = if cfg!(target_os = "windows") {
            "Prepara el motor de sincronización"
        } else {
            "Local lyric alignment is only available on Windows"
        };
        for options in ["{}", r#"{"proposal":true}"#] {
            let failure = response_for(options);
            assert!(failure["data"].is_null());
            let message = failure["error"].as_str().unwrap();
            assert!(message.contains(expected_error), "{options}: {message}");
        }
        let options = serde_json::json!({"reference": alignment_fixture()}).to_string();
        let ready = response_for(&options);
        assert!(ready["error"].is_null());
        assert_eq!(ready["data"]["hasWordTiming"], true);
        assert_eq!(ready["data"]["lines"][0]["words"][1]["timeMs"], 700);
        assert_eq!(
            fs::read_dir(core.inner.paths.models_dir()).unwrap().count(),
            0
        );
        drop(core);
        let _ = fs::remove_dir_all(root);
    }

    fn write_test_wav(dir: &Path, name: &str) -> PathBuf {
        let sample_rate = 8_000u32;
        let channels = 1u16;
        let bits_per_sample = 16u16;
        let num_frames = 800u32;
        let byte_rate = sample_rate * channels as u32 * (bits_per_sample as u32 / 8);
        let block_align = channels * (bits_per_sample / 8);
        let data_size = num_frames * block_align as u32;
        let path = dir.join(name);
        let mut file = fs::File::create(&path).unwrap();
        file.write_all(b"RIFF").unwrap();
        file.write_all(&(36 + data_size).to_le_bytes()).unwrap();
        file.write_all(b"WAVE").unwrap();
        file.write_all(b"fmt ").unwrap();
        file.write_all(&16u32.to_le_bytes()).unwrap();
        file.write_all(&1u16.to_le_bytes()).unwrap();
        file.write_all(&channels.to_le_bytes()).unwrap();
        file.write_all(&sample_rate.to_le_bytes()).unwrap();
        file.write_all(&byte_rate.to_le_bytes()).unwrap();
        file.write_all(&block_align.to_le_bytes()).unwrap();
        file.write_all(&bits_per_sample.to_le_bytes()).unwrap();
        file.write_all(b"data").unwrap();
        file.write_all(&data_size.to_le_bytes()).unwrap();
        for i in 0..num_frames {
            let sample = ((i as f32 * 0.08).sin() * 2_000.0) as i16;
            file.write_all(&sample.to_le_bytes()).unwrap();
        }
        path
    }

    // f32 settings serialize with long tails (0.05000000074505806) while the
    // patch envelope rebuilds them from f64 JSON, so compare at 1e-6 precision.
    fn round_numbers(value: &mut serde_json::Value) {
        match value {
            serde_json::Value::Number(number) => {
                if let Some(f) = number.as_f64() {
                    if let Some(rounded) = serde_json::Number::from_f64((f * 1e6).round() / 1e6) {
                        *number = rounded;
                    }
                }
            }
            serde_json::Value::Array(items) => items.iter_mut().for_each(round_numbers),
            serde_json::Value::Object(map) => map.values_mut().for_each(round_numbers),
            _ => {}
        }
    }

    #[test]
    fn autoeq_import_preview_preserves_unicode_crlf_and_the_first_preamp_after_bom() {
        let text = "\u{feff}Preamp: -6.25 dB\r\n\
                    Filter 1: ON LSC Fc 105 Hz Gain 6.5 dB Q 0.75\r\n\
                    Filter 2: ON PK Fc 8800 Hz Gain 5.25 dB Q 1.5\r\n\
                    Filter 3: OFF PK Fc 900 Hz Gain 19 dB Q 1.0\r\n";
        let result = ok_envelope(&autoeq_import_profile_text_json(
            "Écoute 音 🎧 ParametricEQ.txt",
            text,
        ));
        let profile = &result["profile"];
        assert_eq!(profile["name"], "Écoute 音 🎧");
        assert_eq!(profile["preampDb"], -6.25);
        let filters = profile["filters"].as_array().unwrap();
        assert_eq!(filters.len(), 2);
        assert_eq!(filters[0]["kind"], "lowShelf");
        assert_eq!(filters[0]["frequency"], 105.0);
        assert_eq!(filters[0]["q"], 0.75);
        assert_eq!(filters[1]["kind"], "peak");
        assert_eq!(filters[1]["gainDb"], 5.25);
    }

    #[test]
    fn autoeq_import_preview_supports_graphic_eq_and_preserves_finite_values() {
        let result = ok_envelope(&autoeq_import_profile_text_json(
            "Mi curva GraphicEQ.txt",
            "\u{feff}GraphicEQ: 20 6; 100 3; 1000 -2; 10000 0; 20000 -6;\r\n",
        ));
        assert_eq!(result["profile"]["name"], "Mi curva");
        assert!(result["profile"]["preampDb"].as_f64().unwrap() < 0.0);
        let filters = result["profile"]["filters"].as_array().unwrap();
        assert!(!filters.is_empty());
        assert!((filters[0]["frequency"].as_f64().unwrap() - 20.0).abs() < 0.001);

        let parser_text = "Preamp: -3 dB\nFilter 1: ON PK Fc 25000 Hz Gain -18 dB Q 2.0";
        let expected = ciacco_core::integrations::autoeq::import_profile_text(
            parser_text,
            "Finite profile.txt",
        )
        .unwrap();
        let actual = ok_envelope(&autoeq_import_profile_text_json(
            "Finite profile.txt",
            parser_text,
        ));
        assert_eq!(actual["profile"], serde_json::to_value(expected).unwrap());
    }

    #[test]
    fn autoeq_import_preview_checks_exact_utf8_byte_limit_before_stripping_bom() {
        let mut text = String::from("\u{feff}Filter 1: ON PK Fc 1000 Hz Gain 3 dB Q 1.0\n#");
        let remaining = MAX_AUTOEQ_IMPORT_BYTES - text.len();
        text.push_str(&"é".repeat(remaining / 2));
        if remaining % 2 == 1 {
            text.push('x');
        }
        assert_eq!(text.len(), 65_536);
        let longest_name = format!("{}.txt", "x".repeat(MAX_AUTOEQ_IMPORT_NAME_BYTES - 4));
        let result = ok_envelope(&autoeq_import_profile_text_json(&longest_name, &text));
        assert_eq!(result["profile"]["name"].as_str().unwrap().len(), 251);
        text.push('x');
        assert_eq!(text.len(), 65_537);
        assert!(text.chars().count() < MAX_AUTOEQ_IMPORT_BYTES);
        let error: serde_json::Value =
            serde_json::from_str(&autoeq_import_profile_text_json("Demo.txt", &text)).unwrap();
        assert_eq!(
            error,
            serde_json::json!({ "ok": false, "error": "El perfil AutoEQ supera los 64 KiB." })
        );
    }

    #[test]
    fn autoeq_import_preview_rejects_unsafe_names_invalid_text_and_non_finite_filters() {
        let valid = "Filter 1: ON PK Fc 1000 Hz Gain 3 dB Q 1.0";
        let too_long = format!("{}.txt", "é".repeat(126));
        assert!(too_long.len() > MAX_AUTOEQ_IMPORT_NAME_BYTES);
        for name in [
            "",
            "  ..  ",
            "../Demo.txt",
            r"C:\private\Demo.txt",
            r"music\Demo.txt",
            "label:Demo.txt",
            "Demo\nextra.txt",
            "Demo\0.txt",
            "<b>Demo.txt",
            &too_long,
        ] {
            let error: serde_json::Value =
                serde_json::from_str(&autoeq_import_profile_text_json(name, valid)).unwrap();
            assert_eq!(error["ok"], false, "invalid file name was accepted");
            assert!(error.get("data").is_none());
        }
        let overflow = format!("Filter 1: ON PK Fc {} Hz Gain 3 dB Q 1.0", "9".repeat(96));
        let parsed =
            ciacco_core::integrations::autoeq::import_profile_text(&overflow, "Overflow.txt")
                .unwrap();
        assert!(
            !parsed.filters[0].frequency.is_finite(),
            "fixture must overflow in the parser"
        );
        let with_nul = format!("{valid}\n# comment\0");
        for invalid in [
            "",
            "Preamp: -3 dB",
            "Not an EQ profile",
            "GraphicEQ: 100 2;",
            overflow.as_str(),
            with_nul.as_str(),
        ] {
            let error: serde_json::Value =
                serde_json::from_str(&autoeq_import_profile_text_json("Demo.txt", invalid))
                    .unwrap();
            assert_eq!(
                error,
                serde_json::json!({
                    "ok": false, "error": "El texto no contiene un perfil AutoEQ válido.",
                })
            );
        }
    }

    #[test]
    fn autoeq_import_preview_never_changes_active_eq_saved_settings_or_cache() {
        let root = temp_root("autoeq-preview-isolation");
        let core = boot_core(root.to_str().unwrap(), "", false, false, false).unwrap();
        let active = "Preamp: -4 dB\nFilter 1: ON PK Fc 300 Hz Gain 1 dB Q 1.0";
        let mut equalizer = core.inner.settings.get().equalizer;
        equalizer.enabled = true;
        equalizer.auto_eq = Some(
            ciacco_core::integrations::autoeq::import_profile_text(active, "Existing.txt").unwrap(),
        );
        core.inner
            .settings
            .patch(SettingsPatch {
                equalizer: Some(equalizer),
                ..Default::default()
            })
            .unwrap();
        let cache = core.inner.paths.cache.join("AutoEq");
        let settings = core.inner.paths.settings_path();
        let settings_before = settings_json(&core);
        let disk_before = fs::read(&settings).unwrap();
        let events: Vec<serde_json::Value> =
            serde_json::from_str(&poll_events_json(&core)).unwrap();
        assert!(events
            .iter()
            .any(|event| event["event"] == "settings_changed"));
        assert!(!cache.exists());

        let pending = ok_envelope(&autoeq_import_profile_text_json(
            "Pending.txt",
            "Filter 1: ON PK Fc 900 Hz Gain 2 dB Q 0.7",
        ));
        assert_eq!(pending["profile"]["name"], "Pending");
        let error: serde_json::Value =
            serde_json::from_str(&autoeq_import_profile_text_json("Pending.txt", "bad")).unwrap();
        assert_eq!(error["ok"], false);
        assert_eq!(
            core.inner.settings.get().equalizer.auto_eq.unwrap().name,
            "Existing"
        );
        assert_eq!(settings_json(&core), settings_before);
        assert_eq!(fs::read(settings).unwrap(), disk_before);
        assert_eq!(poll_events_json(&core), "[]");
        assert!(!cache.exists());
        drop(core);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn boot_dispatch_settings_events_and_shutdown() {
        let root = temp_root("boot");
        let root_str = root.to_str().expect("utf8 temp path");

        assert_eq!(core_version(), ciacco_core::core_version());
        let mut core = boot_core(root_str, "", false, false, false).expect("boot headless");

        let lib_json = library_snapshot_json(&core);
        let lib_val: serde_json::Value =
            serde_json::from_str(&lib_json).expect("valid library snapshot JSON");
        assert!(lib_val["tracks"].is_array());

        let snap_env = dispatch_command_json(&core, r#"{"kind":"set_volume","volume":0.42}"#);
        let snap_val = ok_envelope(&snap_env);
        assert!((snap_val["volume"].as_f64().unwrap() - 0.42).abs() < 0.01);
        assert!(dispatch_command_json(&core, r#"{"kind":"unknown"}"#).contains("\"ok\":false"));

        let patched_json = patch_settings_json(&core, r#"{"theme":"light","discordRpc":false}"#);
        let patched_val = ok_envelope(&patched_json);
        assert_eq!(patched_val["theme"], "light");
        assert_eq!(patched_val["enableDiscordRichPresence"], false);
        // `settings_json` is the plain snapshot the C++ side parses directly;
        // patch/replace answer with the {ok,data} envelope used by applyEnvelope.
        let mut stored_val: serde_json::Value =
            serde_json::from_str(&settings_json(&core)).expect("valid plain settings JSON");
        let mut patched_cmp = patched_val.clone();
        round_numbers(&mut stored_val);
        round_numbers(&mut patched_cmp);
        assert_eq!(stored_val, patched_cmp);
        assert!(patch_settings_json(&core, "not-json").contains("\"ok\":false"));

        core.inner
            .sink
            .emit(CoreEvent::MediaControlAction("play".to_string()));
        let events_json = poll_events_json(&core);
        let events: Vec<serde_json::Value> =
            serde_json::from_str(&events_json).expect("valid events JSON array");
        assert!(events.iter().any(|ev| ev["event"] == "playback_changed"));
        assert!(events.iter().any(|ev| ev["event"] == "settings_changed"));
        assert!(events
            .iter()
            .any(|ev| ev["event"] == "media_control_action" && ev["action"] == "play"));
        assert_eq!(poll_events_json(&core), "[]");

        assert!(init_media_controls_json(&core, 0).contains("\"ok\":true"));
        update_discord_presence(&core, false, 0);
        assert_eq!(poll_responses_json(&core), "[]");

        shutdown_core(&mut core);
        drop(core);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn stale_discord_update_completing_last_keeps_newer_track() {
        let root = temp_root("discord-order");
        let core = boot_core(
            root.to_str().expect("utf8 temp path"),
            "",
            false,
            false,
            false,
        )
        .expect("boot headless");
        let rt = core.inner.ensure_runtime().expect("runtime");
        let lease = core
            .inner
            .settings
            .internet()
            .lease()
            .expect("internet lease");
        let mut settings = AppSettings::default();
        settings.enable_discord_rich_presence = true;
        settings.discord_show_cover = false;
        let discord = Arc::new(DiscordPresence::new());
        let http = core.http_client();
        let (started_tx, started_rx) = std::sync::mpsc::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        spawn_discord_presence_update(
            rt,
            Arc::clone(&discord),
            http.clone(),
            settings.clone(),
            Some(lease),
            Some(1),
            move |_| {
                let _ = started_tx.send(());
                let _ = release_rx.recv();
                let _ = done_tx.send(());
                Some(Track {
                    title: "Pista anterior".to_string(),
                    ..Track::default()
                })
            },
            false,
            0,
        );
        started_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("older lookup began");
        // The newer update is dispatched while the older lookup is still blocked.
        spawn_discord_presence_update(
            rt,
            Arc::clone(&discord),
            http,
            settings,
            None,
            Some(2),
            |_| {
                Some(Track {
                    title: "Pista nueva".to_string(),
                    ..Track::default()
                })
            },
            false,
            0,
        );
        let deadline = Instant::now() + Duration::from_secs(5);
        while discord.observed_applied_details().as_deref() != Some("Pista nueva") {
            assert!(Instant::now() < deadline, "newer update never applied");
            std::thread::sleep(Duration::from_millis(5));
        }
        release_tx.send(()).unwrap();
        done_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("older lookup released");
        let deadline = Instant::now() + Duration::from_secs(5);
        while discord.observed_rejected_count() == 0 {
            assert!(Instant::now() < deadline, "stale update was never rejected");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(
            discord.observed_applied_details().as_deref(),
            Some("Pista nueva")
        );
        drop(core);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn playlist_patches_preserve_the_canonical_desktop_catalog() {
        let root = temp_root("section-patch");
        let music = root.join("music");
        fs::create_dir_all(&music).unwrap();
        write_test_wav(&music, "Local.wav");
        let mut core = boot_core(root.to_str().unwrap(), "", false, false, false).unwrap();
        let folder = ok_envelope(&library_add_folder_json(&core, music.to_str().unwrap()));
        assert!(folder["libraryPatch"]["folders"].is_array());
        let folder_id = folder["folder"]["id"].as_i64().unwrap();
        run_scan(&core, true);
        let track_id = core.inner.db.get_tracks(None).unwrap()[0].id;
        for (id, enabled) in [("active-source", true), ("disabled-source", false)] {
            let source = root.join(id);
            fs::create_dir_all(&source).unwrap();
            fs::write(
                source.join("manifest.json"),
                serde_json::json!({
                    "id": id, "name": id, "version": "1", "apiVersion": 1,
                    "entry": "index.js", "capabilities": ["stream"],
                })
                .to_string(),
            )
            .unwrap();
            fs::write(source.join("index.js"), "globalThis.plugin = {};").unwrap();
            core.inner.plugins.install_from_dir(&source).unwrap();
            core.inner.plugins.set_enabled(id, enabled).unwrap();
        }
        let saved_uri = "plugin://active-source/Exact";
        for (uri, local) in [
            (saved_uri, Some(track_id)),
            ("plugin://disabled-source/Hidden", None),
        ] {
            let row = ciacco_core::db::PluginTrackMapRow {
                plugin_uri: uri.into(),
                local_track_id: local,
                title: "Same title".into(),
                artist: "Same credit".into(),
                album: String::new(),
                duration_ms: 300,
                artwork_url: None,
                mime_type: String::new(),
                bitrate: 0,
                lossless: false,
                updated_at: 0,
            };
            if let Some(id) = local {
                let file = core.inner.db.get_track_by_id(id).unwrap().unwrap().path;
                core.inner.db.record_plugin_download(&row, &file).unwrap();
            } else {
                core.inner.db.upsert_plugin_track_map(&row).unwrap();
            }
        }
        let canonical =
            || serde_json::from_str::<serde_json::Value>(&library_snapshot_json(&core)).unwrap();
        let mut displayed = canonical();
        assert_eq!(displayed["savedPluginTracks"][saved_uri], track_id);
        assert_eq!(displayed["remoteTracks"], serde_json::json!([]));
        let mut apply = |wire: String, remote: bool| {
            let data = ok_envelope(&wire);
            assert!(data.get("library").is_none());
            let patch = data["libraryPatch"].as_object().unwrap();
            assert_eq!(patch.len(), if remote { 2 } else { 1 });
            assert!(patch["customPlaylists"].is_array());
            assert_eq!(patch.contains_key("remoteTracks"), remote);
            for (key, rows) in patch {
                displayed[key] = rows.clone();
            }
            assert_eq!(displayed, canonical());
            assert_eq!(displayed["savedPluginTracks"][saved_uri], track_id);
            data
        };
        let created = apply(create_playlist_json(&core, "Local list", "[]"), false);
        let path = created["playlist"]["id"].as_str().unwrap();
        assert_eq!(
            apply(add_playlist_track_json(&core, path, track_id), false)["added"],
            true
        );
        assert_eq!(
            apply(add_playlist_track_json(&core, path, track_id), false)["added"],
            false
        );
        let remote = r#"{"remoteId":"exact","title":"Same title","artists":["Same credit"]}"#;
        let saved = apply(
            save_remote_playlist_track_json(&core, path, "", "active-source", remote),
            true,
        );
        let rows = saved["libraryPatch"]["remoteTracks"].as_array().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["pluginUri"], "plugin://active-source/exact");
        let local_path = core
            .inner
            .db
            .get_track_by_id(track_id)
            .unwrap()
            .unwrap()
            .path;
        apply(
            remove_playlist_track_json(&core, path, track_id, &local_path),
            false,
        );
        apply(
            remove_remote_playlist_track_json(&core, path, "plugin://active-source/exact"),
            false,
        );
        apply(
            set_playlist_tracks_json(&core, path, &format!("[{track_id}]")),
            false,
        );
        let renamed = apply(rename_playlist_json(&core, path, "New name"), false);
        apply(
            delete_playlist_json(&core, renamed["playlist"]["id"].as_str().unwrap()),
            false,
        );
        let removed = ok_envelope(&library_remove_folder_json(&core, folder_id));
        assert_eq!(removed, serde_json::json!({"reloadLibrary": true}));
        let after = canonical();
        assert!(!after["savedPluginTracks"]
            .as_object()
            .unwrap()
            .contains_key(saved_uri));
        assert_eq!(after["tracks"], serde_json::json!([]));
        shutdown_core(&mut core);
        drop(core);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn playlist_edits_keep_offline_entries_and_reject_stale_ids() {
        let root = temp_root("playlist-edits");
        let music = root.join("Música #50% con espacios");
        fs::create_dir_all(&music).unwrap();
        let wav = write_test_wav(&music, "Nueva.wav");
        let core = boot_core(root.to_str().unwrap(), "", false, false, false).unwrap();
        ok_envelope(&library_add_folder_json(&core, music.to_str().unwrap()));
        core.inner.indexer.index_all_sync(&core.inner.db).unwrap();
        let track = core
            .inner
            .db
            .get_track_by_path(wav.to_str().unwrap())
            .unwrap()
            .unwrap();
        let created = ok_envelope(&create_playlist_json(&core, "Mix", "[]"));
        let path = created["playlist"]["id"].as_str().unwrap();
        let original = "\u{feff}#EXTM3U\r\n#EXTINF:40,Fuera de línea\r\n../offline.wav\r\n#Comentario\r\nplugin://fixture/Song";
        fs::write(path, original).unwrap();
        let stale = format!("[{},{}]", track.id, i64::MAX);
        assert!(set_playlist_tracks_json(&core, path, &stale).contains("\"ok\":false"));
        assert!(create_playlist_json(&core, "No parcial", &stale).contains("\"ok\":false"));
        assert!(add_playlist_track_json(&core, path, i64::MAX).contains("\"ok\":false"));
        assert_eq!(fs::read_to_string(path).unwrap(), original);
        assert_eq!(core.inner.db.get_custom_playlists().unwrap().len(), 1);

        let added = ok_envelope(&add_playlist_track_json(&core, path, track.id));
        assert_eq!(added["added"], true);
        assert!(added["libraryPatch"].is_object());
        let saved = fs::read_to_string(path).unwrap();
        assert_eq!(saved, format!("{original}\r\n{}\r\n", track.path));
        let again = ok_envelope(&add_playlist_track_json(&core, path, track.id));
        assert_eq!(again["added"], false);
        assert_eq!(fs::read_to_string(path).unwrap(), saved);
        let entries = ok_envelope(&playlist_entries_json(&core, path));
        assert_eq!(entries["paths"].as_array().unwrap().len(), 3);
        assert_eq!(entries["tracks"].as_array().unwrap().len(), 2);
        assert_eq!(entries["tracks"][0]["path"], "plugin://fixture/Song");
        assert_eq!(entries["tracks"][0]["title"], "Song");
        ok_envelope(&set_playlist_tracks_json(&core, path, "[]"));
        assert!(core.inner.db.get_playlist_entries(path).unwrap().is_empty());
        drop(core);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn queue_clear_except_current_preserves_the_selected_duplicate_and_legacy_clear() {
        let root = temp_root("queue-clear-except-current");
        let music = root.join("music");
        fs::create_dir_all(&music).unwrap();
        write_test_wav(&music, "First.wav");
        write_test_wav(&music, "Second.wav");
        let core = boot_core(root.to_str().unwrap(), "", false, false, false).unwrap();
        ok_envelope(&library_add_folder_json(&core, music.to_str().unwrap()));
        assert_eq!(
            core.inner.indexer.index_all_sync(&core.inner.db).unwrap(),
            2
        );
        let tracks = core.inner.db.get_tracks(None).unwrap();
        let (first, second) = (tracks[0].id, tracks[1].id);
        ok_envelope(&play_tracks_json(
            &core,
            &format!("[{first},{second},{first},{second}]"),
            2,
        ));
        ok_envelope(&dispatch_command_json(
            &core,
            r#"{"kind":"seek","position_ms":70}"#,
        ));
        ok_envelope(&dispatch_command_json(&core, r#"{"kind":"pause"}"#));
        let before: serde_json::Value = serde_json::from_str(&player_queue_json(&core)).unwrap();
        assert_ne!(before[0]["entryId"], before[2]["entryId"]);

        let kept = ok_envelope(&queue_clear_except_current_json(&core));
        assert_eq!(kept["queue"], serde_json::json!([before[2]]));
        assert_eq!(kept["snapshot"]["queueIndex"], 0);
        assert_eq!(kept["snapshot"]["queueLen"], 1);
        assert_eq!(kept["snapshot"]["trackId"], first);
        assert_eq!(kept["snapshot"]["positionMs"], 70);
        assert_eq!(kept["snapshot"]["paused"], true);
        assert_eq!(kept["snapshot"]["playing"], false);
        assert!(core.inner.paths.session_path().is_file());

        let cleared = ok_envelope(&queue_clear_json(&core));
        assert_eq!(cleared["queue"], serde_json::json!([]));
        assert_eq!(cleared["snapshot"]["trackId"], serde_json::Value::Null);
        assert!(!core.inner.paths.session_path().exists());
        drop(core);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn playlist_remove_keeps_other_rows_and_rejects_obsolete_identity() {
        let root = temp_root("playlist-remove");
        let music = root.join("Música");
        fs::create_dir_all(&music).unwrap();
        write_test_wav(&music, "First.wav");
        write_test_wav(&music, "Second.wav");
        let core = boot_core(root.to_str().unwrap(), "", false, false, false).unwrap();
        ok_envelope(&library_add_folder_json(&core, music.to_str().unwrap()));
        core.inner.indexer.index_all_sync(&core.inner.db).unwrap();
        let tracks = core.inner.db.get_tracks(None).unwrap();
        let (target, keep) = (&tracks[0], &tracks[1]);
        let created = ok_envelope(&create_playlist_json(&core, "Mix", "[]"));
        let path = created["playlist"]["id"].as_str().unwrap();
        let retained = format!(
            "#EXTINF:20,Keep\r\n{}\r\n#Comentario\r\n../offline.wav\r\n{}",
            keep.path, keep.path
        );
        let original = format!(
            "\u{feff}#EXTM3U\r\n#EXTINF:1,Remove\r\n{}\r\n{}\r\n{retained}",
            target.path, target.path
        );
        fs::write(path, original.as_bytes()).unwrap();
        let external = core.inner.paths.playlists.join("Mix.m3u8");
        fs::write(&external, original.as_bytes()).unwrap();

        for reply in [
            remove_playlist_track_json(&core, path, i64::MAX, &target.path),
            remove_playlist_track_json(&core, path, keep.id, &target.path),
            remove_playlist_track_json(&core, external.to_str().unwrap(), target.id, &target.path),
        ] {
            let reply: serde_json::Value = serde_json::from_str(&reply).unwrap();
            assert_eq!(reply["ok"], false, "{reply}");
        }
        assert_eq!(fs::read(path).unwrap(), original.as_bytes());
        assert_eq!(fs::read(&external).unwrap(), original.as_bytes());

        let reply = ok_envelope(&remove_playlist_track_json(
            &core,
            path,
            target.id,
            &target.path,
        ));
        assert_eq!(reply["removed"], true);
        assert_eq!(reply["libraryPatch"]["customPlaylists"][0]["id"], path);
        let entries = ok_envelope(&playlist_entries_json(&core, path));
        assert_eq!(entries["paths"].as_array().unwrap().len(), 3);
        assert_eq!(entries["tracks"].as_array().unwrap().len(), 2);
        assert_eq!(entries["tracks"][0]["id"], keep.id);
        assert_eq!(entries["tracks"][1]["id"], keep.id);
        let expected = format!("\u{feff}#EXTM3U\r\n{retained}");
        let repeat = ok_envelope(&remove_playlist_track_json(
            &core,
            path,
            target.id,
            &target.path,
        ));
        assert_eq!(repeat["removed"], false);
        assert_eq!(fs::read(path).unwrap(), expected.as_bytes());
        assert_eq!(fs::read(&external).unwrap(), original.as_bytes());
        drop(core);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn guest_reactions_are_local_offline_and_validate_persistent_references() {
        let root = temp_root("guest-reactions");
        let core = boot_core(root.to_str().unwrap(), "", false, false, false).unwrap();
        for (id, temporary) in [("guest-reactions", false), ("guest-temporary", true)] {
            let source = root.join(id);
            fs::create_dir_all(&source).unwrap();
            fs::write(
                source.join("manifest.json"),
                serde_json::json!({
                    "id": id, "name": id, "version": "1", "apiVersion": 1,
                    "entry": "index.js", "capabilities": ["stream"], "sessionOnly": temporary,
                })
                .to_string(),
            )
            .unwrap();
            // No authentication or provider operation may run while reacting.
            fs::write(source.join("index.js"), "globalThis.plugin = {};").unwrap();
            core.inner.plugins.install_from_dir(&source).unwrap();
        }
        ok_envelope(&patch_settings_json(&core, r#"{"internetEnabled":false}"#));
        let state = |remote_id| {
            ok_envelope(&plugin_track_reaction_json(
                &core,
                "guest-reactions",
                remote_id,
            ))
        };
        assert_eq!(state("Track"), "none");
        ok_envelope(&set_plugin_track_reaction_json(
            &core,
            "guest-reactions",
            "Track",
            "dislike",
        ));
        assert_eq!(state("Track"), "dislike");
        assert_eq!(state("track"), "none");
        ok_envelope(&set_plugin_track_reaction_json(
            &core,
            "guest-reactions",
            "Track",
            "like",
        ));
        assert_eq!(state("Track"), "like");
        ok_envelope(&set_plugin_track_reaction_json(
            &core,
            "guest-reactions",
            "Track",
            "none",
        ));
        assert_eq!(state("Track"), "none");
        for (plugin_id, remote_id, value) in [
            ("unknown-source", "Track", "like"),
            ("guest-temporary", "Track", "like"),
            ("guest-reactions", "Track?token=test", "like"),
            ("guest-reactions", " Track ", "like"),
            ("guest-reactions", "Track", "unknown"),
        ] {
            assert!(
                !set_plugin_track_reaction_json(&core, plugin_id, remote_id, value)
                    .contains("\"ok\":true")
            );
        }
        assert!(core.inner.player.queue().is_empty());
        drop(core);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn guest_playlist_resolves_case_sensitive_metadata_after_reopening_without_login() {
        let root = temp_root("guest-remote-playlist");
        let profile = root.to_str().unwrap();
        let mut core = boot_core(profile, "", false, false, false).unwrap();
        for (id, temporary) in [("guest-fixture", false), ("guest-session", true)] {
            let source = root.join(id);
            fs::create_dir_all(&source).unwrap();
            fs::write(
                source.join("manifest.json"),
                serde_json::json!({
                    "id": id, "name": id, "version": "1", "apiVersion": 1,
                    "entry": "index.js", "capabilities": ["stream"], "sessionOnly": temporary,
                })
                .to_string(),
            )
            .unwrap();
            fs::write(source.join("index.js"), "globalThis.plugin = {};").unwrap();
            core.inner.plugins.install_from_dir(&source).unwrap();
        }

        let first = r#"{"remoteId":"Track","title":"Pista A","artists":["Artista A"],"durationMs":8000,
                        "artworkUrl":"https://example.invalid/?token=secret","streamUrl":"https://example.invalid/?signed=secret"}"#;
        let second = r#"{"remoteId":"track","title":"Pista B","artists":["Artista B"]}"#;
        let created = ok_envelope(&save_remote_playlist_track_json(
            &core,
            "",
            "Invitada",
            "guest-fixture",
            first,
        ));
        let path = created["playlist"]["id"].as_str().unwrap().to_owned();
        assert_eq!(
            ok_envelope(&save_remote_playlist_track_json(
                &core,
                &path,
                "",
                "guest-fixture",
                second
            ))["added"],
            true
        );
        assert_eq!(
            ok_envelope(&save_remote_playlist_track_json(
                &core,
                &path,
                "",
                "guest-fixture",
                second
            ))["added"],
            false
        );
        assert!(
            save_remote_playlist_track_json(&core, &path, "", "guest-session", first)
                .contains("\"ok\":false")
        );
        let unsafe_id = r#"{"remoteId":"track?token=secret","title":"No guardar"}"#;
        assert!(
            save_remote_playlist_track_json(&core, &path, "", "guest-fixture", unsafe_id)
                .contains("\"ok\":false")
        );
        assert!(!fs::read_to_string(&path).unwrap().contains("secret"));
        shutdown_core(&mut core);
        drop(core);

        let mut core = boot_core(profile, "", false, false, false).unwrap();
        assert!(core.inner.db.get_tracks(None).unwrap().is_empty());
        let opened = ok_envelope(&playlist_entries_json(&core, &path));
        assert_eq!(opened["tracks"].as_array().unwrap().len(), 2);
        assert_eq!(opened["tracks"][0]["path"], "plugin://guest-fixture/Track");
        assert_eq!(opened["tracks"][0]["artists"][0], "Artista A");
        assert_eq!(opened["tracks"][1]["path"], "plugin://guest-fixture/track");
        assert_eq!(opened["tracks"][1]["title"], "Pista B");
        assert!(opened["tracks"][0]["artworkUrl"].is_null());
        assert!(core
            .inner
            .db
            .get_plugin_track_map("plugin://guest-fixture/Track")
            .unwrap()
            .unwrap()
            .artwork_url
            .is_none());
        assert_eq!(
            ok_envelope(&remove_remote_playlist_track_json(
                &core,
                &path,
                "plugin://guest-fixture/track"
            ))["removed"],
            true
        );
        assert_eq!(
            core.inner.db.get_playlist_entries(&path).unwrap(),
            ["plugin://guest-fixture/Track"]
        );
        shutdown_core(&mut core);
        drop(core);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn save_queue_playlist_uses_shuffled_paths_including_unindexed_and_duplicate_rows() {
        let root = temp_root("save-live-queue");
        let music = root.join("music");
        let other = root.join("unindexed");
        fs::create_dir_all(&music).unwrap();
        fs::create_dir_all(&other).unwrap();
        let indexed = write_test_wav(&music, "Indexed.wav");
        let external = write_test_wav(&other, "Música aparte.wav");
        let core = boot_core(root.to_str().unwrap(), "", false, false, false).unwrap();
        assert!(!core.inner.db.custom_playlists_dir().exists());
        let empty: serde_json::Value =
            serde_json::from_str(&save_queue_playlist_json(&core, "Empty")).unwrap();
        assert_eq!(empty["ok"], false);
        assert!(
            !core.inner.db.custom_playlists_dir().exists(),
            "no writes for an empty queue"
        );

        ok_envelope(&library_add_folder_json(&core, music.to_str().unwrap()));
        assert_eq!(
            core.inner.indexer.index_all_sync(&core.inner.db).unwrap(),
            1
        );
        let files = serde_json::json!([external, indexed, external]);
        let opened = ok_envelope(&open_paths_json(&core, &files.to_string()));
        assert_eq!(opened["queue"].as_array().unwrap().len(), 3);
        assert_eq!(opened["queue"][0]["trackId"], 0);
        core.inner
            .player
            .enqueue(vec![
                Track {
                    path: "plugin://fixture/Track".into(),
                    ..Track::default()
                },
                Track {
                    path: "plugin://fixture/track".into(),
                    ..Track::default()
                },
            ])
            .unwrap();
        ok_envelope(&dispatch_command_json(
            &core,
            r#"{"kind":"set_shuffle","enabled":true}"#,
        ));
        let before = core.inner.player.queue();
        let before_session = fs::read(core.inner.paths.session_path()).unwrap();
        let mut expected = Vec::new();
        for item in &before {
            if !expected.contains(&item.path) {
                expected.push(item.path.clone());
            }
        }
        assert_eq!(expected.len(), 4);
        assert_eq!(expected[0], external.to_str().unwrap());
        let invalid: serde_json::Value =
            serde_json::from_str(&save_queue_playlist_json(&core, " ... ")).unwrap();
        assert_eq!(invalid["ok"], false);
        assert!(core.inner.db.get_custom_playlists().unwrap().is_empty());

        let saved = ok_envelope(&save_queue_playlist_json(&core, "  Cola actual  "));
        let id = saved["playlist"]["id"].as_str().unwrap();
        assert_eq!(saved["playlist"]["name"], "Cola actual");
        assert_eq!(saved["libraryPatch"]["customPlaylists"][0]["id"], id);
        assert_eq!(core.inner.db.get_playlist_entries(id).unwrap(), expected);
        assert_eq!(core.inner.player.queue(), before);
        assert_eq!(
            fs::read(core.inner.paths.session_path()).unwrap(),
            before_session
        );
        assert!(core.inner.snapshot().shuffle);
        drop(core);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn save_queue_playlist_rejects_session_only_sources_without_partial_output() {
        let root = temp_root("volatile_playlist");
        let mut core = boot_core(root.to_str().unwrap(), "", false, false, false).unwrap();
        let source = root.join("fixture_source");
        fs::create_dir_all(&source).unwrap();
        fs::write(
            source.join("manifest.json"),
            r#"{"id":"temporary-fixture","name":"Temporary","apiVersion":1,
                "version":"1","entry":"index.js","capabilities":["stream"],"sessionOnly":true}"#,
        )
        .unwrap();
        fs::write(source.join("index.js"), "globalThis.plugin = {};").unwrap();
        core.inner.plugins.install_from_dir(&source).unwrap();
        let local = Track {
            path: root.join("unindexed.wav").to_string_lossy().into_owned(),
            title: "Local fixture".into(),
            ..Track::default()
        };
        let transient = Track {
            path: "plugin://temporary-fixture/live".into(),
            title: "Session fixture".into(),
            ..Track::default()
        };
        core.inner
            .player
            .play_queue(vec![local, transient], 0)
            .unwrap();
        let expected_queue = core.inner.player.queue();
        for uninstall in [false, true] {
            if uninstall {
                core.inner.plugins.uninstall("temporary-fixture").unwrap();
            }
            let refused: serde_json::Value =
                serde_json::from_str(&save_queue_playlist_json(&core, "Mixed fixture")).unwrap();
            assert_eq!(refused["ok"], false);
            assert!(refused["error"].as_str().unwrap().contains("sesión"));
            assert!(core.inner.db.get_custom_playlists().unwrap().is_empty());
            assert_eq!(core.inner.player.queue(), expected_queue);
        }
        shutdown_core(&mut core);
        drop(core);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn desktop_queue_marks_only_session_rows_and_keeps_the_flag_after_uninstall() {
        let root = temp_root("volatile_projection");
        let mut core = boot_core(root.to_str().unwrap(), "", false, false, false).unwrap();
        let source = root.join("fixture_source");
        fs::create_dir_all(&source).unwrap();
        fs::write(
            source.join("manifest.json"),
            r#"{"id":"projection-fixture","name":"Temporary","apiVersion":1,
                "version":"1","entry":"index.js","capabilities":["stream"],
                "allowLocalhost":true,"sessionOnly":true}"#,
        )
        .unwrap();
        fs::write(
            source.join("index.js"),
            r#"globalThis.plugin = {
                resolveStream() { return { url: "http://127.0.0.1:9/synthetic.wav" }; }
            };"#,
        )
        .unwrap();
        let installed = core.inner.plugins.install_from_dir(&source).unwrap();
        assert!(!installed.enabled);
        core.inner
            .plugins
            .set_enabled("projection-fixture", true)
            .unwrap();

        let tracks: Vec<_> = [
            root.join("unindexed.wav").to_string_lossy().into_owned(),
            "plugin://projection-fixture/Sample".into(),
            "plugin://internet-radio/station".into(),
        ]
        .into_iter()
        .map(|path| Track {
            path,
            ..Track::default()
        })
        .collect();
        core.inner.player.play_queue(tracks, 1).unwrap();
        assert!(core.inner.player.snapshot().playing);
        let before: serde_json::Value = serde_json::from_str(&player_queue_json(&core)).unwrap();
        assert!(before[0].get("sessionOnly").is_none());
        assert_eq!(before[1]["sessionOnly"], true);
        assert!(before[2].get("sessionOnly").is_none());
        let entry_id = before[1]["entryId"].clone();

        core.inner.plugins.uninstall("projection-fixture").unwrap();
        let moved = ok_envelope(&queue_move_json(&core, 2, 0));
        assert!(moved["queue"][0].get("sessionOnly").is_none());
        assert!(moved["queue"][1].get("sessionOnly").is_none());
        assert_eq!(moved["queue"][2]["sessionOnly"], true);
        let live: serde_json::Value = serde_json::from_str(&player_queue_json(&core)).unwrap();
        assert_eq!(live, moved["queue"]);
        let stored = fs::read_to_string(core.inner.paths.session_path()).unwrap();
        assert!(!stored.contains("sessionOnly"));
        assert!(!stored.contains("projection-fixture"));
        let kept = ok_envelope(&queue_clear_except_current_json(&core));
        assert_eq!(kept["queue"][0]["entryId"], entry_id);
        assert_eq!(kept["queue"][0]["sessionOnly"], true);
        assert!(!core.inner.paths.session_path().exists());
        shutdown_core(&mut core);
        drop(core);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn save_queue_playlist_rejects_unrepresentable_m3u_paths_without_partial_output() {
        let root = temp_root("save-invalid-queue");
        fs::create_dir_all(&root).unwrap();
        let wav = write_test_wav(&root, "Fixture.wav");
        let core = boot_core(root.to_str().unwrap(), "", false, false, false).unwrap();
        ok_envelope(&play_path_json(&core, wav.to_str().unwrap()));
        core.inner
            .player
            .enqueue(vec![Track {
                path: "bad\n#EXTINF:2,Metadata.wav".into(),
                ..Track::default()
            }])
            .unwrap();
        let before = core.inner.player.queue();
        let session = fs::read(core.inner.paths.session_path()).unwrap();
        let result: serde_json::Value =
            serde_json::from_str(&save_queue_playlist_json(&core, "No parcial")).unwrap();
        assert_eq!(result["ok"], false);
        assert!(!core.inner.db.custom_playlists_dir().exists());
        assert_eq!(core.inner.player.queue(), before);
        assert_eq!(fs::read(core.inner.paths.session_path()).unwrap(), session);
        drop(core);
        let _ = fs::remove_dir_all(root);
    }

    fn run_scan(core: &DesktopCore, full: bool) {
        let scan = ok_envelope(&start_library_scan(core, full));
        let id = scan["jobId"].as_str().unwrap();
        let deadline = Instant::now() + std::time::Duration::from_secs(10);
        loop {
            let jobs: Vec<serde_json::Value> = serde_json::from_str(&jobs_json(core)).unwrap();
            let job = jobs.iter().find(|job| job["id"] == id).unwrap();
            match job["state"].as_str() {
                Some("done") => return,
                Some("failed" | "cancelled") => panic!("library scan failed: {job}"),
                _ => assert!(Instant::now() < deadline, "scan timeout: {job}"),
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
    }

    #[test]
    fn desktop_scan_indexes_without_analysis_for_new_and_existing_profiles() {
        let root = temp_root("analysis-default-off");
        let music = root.join("music");
        fs::create_dir_all(&music).unwrap();

        for legacy in [false, true] {
            let core = boot_core(root.to_str().unwrap(), "", false, false, false).unwrap();
            assert!(!core.inner.settings.get().auto_analyze_library);
            assert!(!core
                .inner
                .jobs
                .list()
                .iter()
                .any(|job| job.kind == "analyze"));
            if !legacy {
                ok_envelope(&library_add_folder_json(&core, music.to_str().unwrap()));
            }
            let wav = write_test_wav(
                &music,
                if legacy {
                    "Old profile.wav"
                } else {
                    "New profile.wav"
                },
            );
            run_scan(&core, false);
            run_scan(&core, true);
            assert!(core
                .inner
                .db
                .get_track_by_path(wav.to_str().unwrap())
                .unwrap()
                .is_some());
            assert!(!core
                .inner
                .jobs
                .list()
                .iter()
                .any(|job| job.kind == "analyze"));

            if !legacy {
                let mut old = serde_json::to_value(core.inner.settings.get()).unwrap();
                old.as_object_mut().unwrap().remove("autoAnalyzeLibrary");
                old["theme"] = serde_json::json!("light");
                fs::write(core.inner.paths.settings_path(), old.to_string()).unwrap();
            } else {
                assert_eq!(core.inner.settings.get().theme, "light");
            }
            drop(core);
        }
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn desktop_analysis_is_manual_or_explicit_opt_in_and_stays_cancellable() {
        // Empty synthetic library: exercises the real FFI and job manager
        // without decoding tracks or running an audio model.
        let root = temp_root("analysis-opt-in");
        let music = root.join("music");
        fs::create_dir_all(&music).unwrap();
        let core = boot_core(root.to_str().unwrap(), "", false, false, false).unwrap();
        ok_envelope(&library_add_folder_json(&core, music.to_str().unwrap()));
        for force in [false, true] {
            let id = ok_envelope(&analyze_library_json(&core, force));
            let job = core.inner.jobs.get(id.as_str().unwrap()).unwrap();
            assert_eq!(job.kind, "analyze");
            assert_eq!(serde_json::to_value(job).unwrap()["state"], "done");
        }

        let enabled = ok_envelope(&patch_settings_json(
            &core,
            r#"{"autoAnalyzeLibrary":true}"#,
        ));
        assert_eq!(enabled["autoAnalyzeLibrary"], true);
        drop(core);

        let core = boot_core(root.to_str().unwrap(), "", false, false, false).unwrap();
        assert!(core.inner.settings.get().auto_analyze_library);
        assert!(!core
            .inner
            .jobs
            .list()
            .iter()
            .any(|job| job.kind == "analyze"));
        run_scan(&core, false);
        assert_eq!(
            core.inner
                .jobs
                .list()
                .iter()
                .filter(|job| job.kind == "analyze")
                .count(),
            1
        );

        // A held test job makes cancellation deterministic without
        // depending on the speed of a real decoder.
        let (running, running_token) = core.inner.jobs.create("analyze", None, None);
        assert!(core.inner.jobs.start(&running));
        let disabled = ok_envelope(&patch_settings_json(
            &core,
            r#"{"autoAnalyzeLibrary":false}"#,
        ));
        assert_eq!(disabled["autoAnalyzeLibrary"], false);
        assert!(!running_token.is_cancelled());
        let result = ok_envelope(&cancel_job_json(&core, &running));
        assert_eq!(result["cancelled"], true);
        assert!(running_token.is_cancelled());
        assert_eq!(
            serde_json::to_value(core.inner.jobs.get(&running).unwrap()).unwrap()["state"],
            "cancelled"
        );
        run_scan(&core, false);
        assert_eq!(
            core.inner
                .jobs
                .list()
                .iter()
                .filter(|job| job.kind == "analyze")
                .count(),
            2
        );
        drop(core);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn desktop_full_scan_refreshes_a_new_sidecar_for_an_unchanged_file() {
        let root = temp_root("full-rescan");
        let music = root.join("Música");
        fs::create_dir_all(&music).unwrap();
        let wav = write_test_wav(&music, "Demo.wav");
        let core = boot_core(root.to_str().unwrap(), "", false, false, false).unwrap();
        ok_envelope(&library_add_folder_json(&core, music.to_str().unwrap()));
        core.inner.indexer.index_all_sync(&core.inner.db).unwrap();
        let track = core
            .inner
            .db
            .get_track_by_path(wav.to_str().unwrap())
            .unwrap()
            .unwrap();
        assert!(!track.has_lyrics);
        fs::write(wav.with_extension("lrc"), "[00:00.00]Demo\n").unwrap();
        run_scan(&core, true);
        assert!(
            core.inner
                .db
                .get_track_by_id(track.id)
                .unwrap()
                .unwrap()
                .has_lyrics
        );
        drop(core);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn playback_statistics_publish_current_rows_without_an_index_refresh() {
        let root = temp_root("playback-statistics");
        let music = root.join("music");
        fs::create_dir_all(&music).unwrap();
        write_test_wav(&music, "First.wav");
        write_test_wav(&music, "Second.wav");
        let core = boot_core(root.to_str().unwrap(), "", false, false, false).unwrap();
        let folder = core.inner.db.add_folder(music.to_str().unwrap()).unwrap();
        assert_eq!(
            core.inner.indexer.index_all_sync(&core.inner.db).unwrap(),
            2
        );
        let tracks = core.inner.db.get_tracks(None).unwrap();
        let (first, second) = (&tracks[0], &tracks[1]);
        ok_envelope(&play_tracks_json(
            &core,
            &format!("[{},{},{}]", first.id, second.id, first.id),
            0,
        ));
        let _ = poll_events_json(&core);
        assert_eq!(
            core.inner.player.handle_eof().unwrap().track_id,
            Some(second.id)
        );
        let after_skip = ok_envelope(&dispatch_command_json(&core, r#"{"kind":"next"}"#));
        assert_eq!(after_skip["trackId"], first.id);
        core.inner.player.handle_eof().unwrap();

        let db = &core.inner.db;
        assert_eq!(db.get_track_by_id(first.id).unwrap().unwrap().play_count, 2);
        assert_eq!(
            db.get_track_by_id(second.id).unwrap().unwrap().skip_count,
            1
        );
        // A consumed notification must use the latest committed stats, not a
        // stale copy of the track captured before the next write.
        db.record_track_play(first.id).unwrap();
        let events: Vec<serde_json::Value> =
            serde_json::from_str(&poll_events_json(&core)).unwrap();
        assert!(events
            .iter()
            .all(|event| event["event"] != "library_updated"));
        let rows: Vec<_> = events
            .iter()
            .filter(|event| event["event"] == "track_statistics_changed")
            .map(|event| &event["track"])
            .collect();
        assert_eq!(rows.len(), 2, "{events:?}");
        let played = db.get_track_by_id(first.id).unwrap().unwrap();
        assert!(played.date_last_played > 0);
        assert_eq!(
            *rows[0],
            serde_json::json!({
                "id": first.id, "path": first.path, "playCount": 3,
                "skipCount": 0, "dateLastPlayed": played.date_last_played,
            })
        );
        assert_eq!(
            *rows[1],
            serde_json::json!({
                "id": second.id, "path": second.path, "playCount": 0,
                "skipCount": 1, "dateLastPlayed": 0,
            })
        );

        // If the track vanishes before the polling tick, the delayed event
        // must not reinsert a cached copy of the deleted row.
        ok_envelope(&play_tracks_json(&core, &format!("[{}]", first.id), 0));
        core.inner.player.handle_eof().unwrap();
        db.remove_folder(folder.id).unwrap();
        assert!(db.get_track_by_id(first.id).unwrap().is_none());
        let events: Vec<serde_json::Value> =
            serde_json::from_str(&poll_events_json(&core)).unwrap();
        assert!(events
            .iter()
            .all(|event| event["event"] != "track_statistics_changed"));
        drop(core);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn library_scan_playback_queue_stats_playlist_and_lyrics_roundtrip() {
        let root = temp_root("roundtrip");
        let music = root.join("music");
        fs::create_dir_all(&music).unwrap();
        let wav = write_test_wav(&music, "Prueba Uno.wav");
        let root_str = root.to_str().expect("utf8 temp path");
        let mut core = boot_core(root_str, "", false, false, false).expect("boot headless");

        let added = library_add_folder_json(&core, music.to_str().unwrap());
        assert!(added.contains("\"ok\":true"), "{added}");

        run_scan(&core, false);

        let library = ok_envelope(&library_snapshot_json_fixed(&core));
        let tracks = library["tracks"].as_array().unwrap();
        assert_eq!(tracks.len(), 1, "library snapshot: {library}");
        let track_id = tracks[0]["id"].as_i64().unwrap();
        assert_eq!(tracks[0]["title"], "Prueba Uno");
        assert!(wav.is_file());

        let played = ok_envelope(&play_tracks_json(&core, &format!("[{track_id}]"), 0));
        assert_eq!(played["trackId"], track_id);
        let queue: Vec<serde_json::Value> =
            serde_json::from_str(&player_queue_json(&core)).unwrap();
        assert_eq!(queue.len(), 1);
        assert!(queue_move_json(&core, 0, 0).contains("\"ok\":true"));
        assert!(queue_play_index_json(&core, 1).contains("\"ok\":false"));
        let selected = ok_envelope(&queue_play_index_json(&core, 0));
        assert_eq!(selected["snapshot"]["trackId"], track_id);
        assert_eq!(selected["queue"].as_array().unwrap().len(), 1);

        // Missing rows before the selected item must not shift playback to the
        // next row; selecting the missing row must not replace the live queue.
        let missing = i64::MAX;
        let duplicate_ids = format!("[{missing},{track_id},{track_id}]");
        let selected = ok_envelope(&play_tracks_json(&core, &duplicate_ids, 1));
        assert_eq!(selected["queueIndex"], 0);
        assert_eq!(selected["queueLen"], 2);
        assert!(play_tracks_json(&core, &duplicate_ids, 0).contains("\"ok\":false"));
        assert_eq!(core.inner.snapshot().queue_len, 2);

        let loved = ok_envelope(&set_track_love_json(&core, track_id, 1));
        assert_eq!(loved["love"], 1);
        let rated = ok_envelope(&set_track_rating_json(&core, track_id, 8));
        assert_eq!(rated["rating"], 8);

        let create = ok_envelope(&create_playlist_json(
            &core,
            "Favoritas",
            &format!("[{track_id}]"),
        ));
        let playlist_path = create["playlist"]["id"].as_str().unwrap().to_string();
        let entries = ok_envelope(&playlist_entries_json(&core, &playlist_path));
        assert_eq!(entries["tracks"].as_array().unwrap().len(), 1);
        let renamed = ok_envelope(&rename_playlist_json(&core, &playlist_path, "Favoritas v2"));
        assert_eq!(renamed["playlist"]["name"], "Favoritas v2");
        let new_path = renamed["playlist"]["id"].as_str().unwrap().to_string();
        assert!(delete_playlist_json(&core, &new_path).contains("\"ok\":true"));

        let lrc = "[00:00.50]Hola\n[00:01.00]Mundo\n";
        let saved = ok_envelope(&save_lyrics_json(&core, track_id, lrc, true));
        let saved_path = saved["savedPath"].as_str().expect("sidecar path saved");
        assert_eq!(fs::read_to_string(saved_path).unwrap(), lrc);
        let hash = saved["audioHash"].as_str().unwrap();
        assert!(hash.len() > 10);

        let edited = "[00:00.60]<00:00.60>Hola <00:00.80>mundo\n";
        let rewritten = ok_envelope(&save_lyrics_json(&core, track_id, edited, true));
        assert_eq!(rewritten["savedPath"], saved_path);
        assert_eq!(fs::read_to_string(saved_path).unwrap(), edited);
        let backup = wav.with_extension("lrc.bak");
        assert_eq!(fs::read(&backup).unwrap(), lrc.as_bytes());
        assert_eq!(
            core.inner.db.get_app_lyrics(hash).unwrap().unwrap().lrc,
            edited
        );

        let neighbor = wav.with_extension("flac");
        fs::write(&neighbor, b"other local audio path").unwrap();
        let refused: serde_json::Value =
            serde_json::from_str(&save_lyrics_json(&core, track_id, lrc, true)).unwrap();
        assert_eq!(refused["ok"], false);
        assert_eq!(fs::read_to_string(saved_path).unwrap(), edited);
        assert_eq!(fs::read(&backup).unwrap(), lrc.as_bytes());
        assert_eq!(fs::read(&neighbor).unwrap(), b"other local audio path");
        assert_eq!(
            core.inner.db.get_app_lyrics(hash).unwrap().unwrap().lrc,
            edited
        );

        let mut settings: AppSettings = serde_json::from_str(&settings_json(&core)).unwrap();
        settings.equalizer.enabled = true;
        settings.equalizer.bands[0] = 4.0;
        let replaced = replace_settings_json(&core, &serde_json::to_string(&settings).unwrap());
        let replaced_val = ok_envelope(&replaced);
        assert_eq!(replaced_val["equalizer"]["enabled"], true);
        assert_eq!(replaced_val["equalizer"]["bands"][0], 4.0);

        assert!(queue_clear_json(&core).contains("\"ok\":true"));
        shutdown_core(&mut core);
        drop(core);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn remote_lyrics_versions_persist_and_restore() {
        let root = temp_root("remote-lyrics");
        let mut core =
            boot_core(root.to_str().unwrap(), "", false, false, false).expect("boot headless");
        let path = "plugin://yt-music/dQw4w9WgXcQ";
        let provider = "[00:01.00]Proveedor\n";
        let chosen = "[00:01.50]<00:01.50>Hola <00:01.80>mundo\n";

        let saved = ok_envelope(&save_remote_lyrics_json(&core, path, provider, "plugin"));
        assert_eq!(saved["isSynced"], true);
        assert_eq!(saved["text"], "Proveedor");
        assert_eq!(
            ok_envelope(&saved_remote_lyrics_json(&core, path))["text"],
            "Proveedor"
        );
        assert_eq!(
            ok_envelope(&lyrics_previous_available_json(&core, 0, path))["available"],
            false
        );

        let applied = ok_envelope(&apply_lyrics_version_json(&core, 0, path, chosen, "lrclib"));
        assert_eq!(applied["hasWordTiming"], true);
        assert_eq!(applied["text"], "Hola mundo");
        assert_eq!(
            ok_envelope(&saved_remote_lyrics_json(&core, path))["text"],
            "Hola mundo"
        );
        assert_eq!(
            ok_envelope(&lyrics_previous_available_json(&core, 0, path))["available"],
            true
        );

        let restored = ok_envelope(&restore_lyrics_version_json(&core, 0, path));
        assert_eq!(restored["text"], "Proveedor");
        assert_eq!(
            ok_envelope(&saved_remote_lyrics_json(&core, path))["text"],
            "Proveedor"
        );
        let swapped = ok_envelope(&restore_remote_lyrics_json(&core, path));
        assert_eq!(swapped["text"], "Hola mundo");

        let invalid: serde_json::Value =
            serde_json::from_str(&saved_remote_lyrics_json(&core, "https://example.com/x"))
                .unwrap();
        assert_eq!(invalid["ok"], false);

        let parsed =
            ciacco_core::integrations::lyrics::lyrics_result_from_content(chosen, "lrclib")
                .unwrap();
        let lrc = ciacco_core::integrations::lyrics::lyrics_result_to_lrc(&parsed).unwrap();
        assert!(lrc.contains("<00:01.50>Hola"));
        assert!(lrc.contains("<00:01.80>mundo"));

        shutdown_core(&mut core);
        drop(core);
        let _ = fs::remove_dir_all(root);
    }

    // Library snapshots are plain JSON (no envelope), so wrap them for the shared helper.
    fn library_snapshot_json_fixed(core: &DesktopCore) -> String {
        ok_json(
            serde_json::from_str::<serde_json::Value>(&library_snapshot_json(core))
                .unwrap_or(serde_json::Value::Null),
        )
    }

    #[test]
    fn verify_update_signature_accepts_valid_and_rejects_tampered() {
        const PUBKEY: &str = "RWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3";
        const SIG: &str = "untrusted comment: signature from minisign secret key\n\
RUQf6LRCGA9i559r3g7V1qNyJDApGip8MfqcadIgT9CuhV3EMhHoN1mGTkUidF/z7SrlQgXdy8ofjb7bNJJylDOocrCo8KLzZwo=\n\
trusted comment: timestamp:1556193335\tfile:test\n\
y/rUw2y8/hOUYjZU71eHp/Wo1KZ40fGy2VJEDl34XMJM+TX48Ss/17u3IvIfbVR1FkZZSNCisQbuQY+bHwhEBg==";

        assert!(verify_update_signature_json(PUBKEY, "test", SIG).contains("\"ok\":true"));
        assert!(verify_update_signature_json(PUBKEY, "tampered", SIG).contains("\"ok\":false"));
        let bad_sig = SIG.replacen("y/rUw", "z/rUw", 1);
        assert!(verify_update_signature_json(PUBKEY, "test", &bad_sig).contains("\"ok\":false"));
    }

    #[test]
    fn plugins_config_search_and_uninstall_roundtrip() {
        let root = temp_root("plugins");
        let root_str = root.to_str().expect("utf8 temp path");
        let mut core = boot_core(root_str, "", false, false, false).expect("boot headless");

        let sample_dir = root.join("sample-plugin");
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
                "capabilities": ["home", "search", "stream"],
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
                getHome() {
                    return {
                        shelves: [{
                            id: "demo",
                            title: "Demo shelf",
                            items: [{
                                kind: "track",
                                remoteId: "t1",
                                title: "Home track",
                                artists: ["Demo"],
                                album: "Live",
                                durationMs: 0,
                                artworkUrl: null
                            }]
                        }]
                    };
                },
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
                },
                resolveStream(id) {
                    return { url: "https://example.com/" + id + ".mp3" };
                }
            };
            "#,
        )
        .unwrap();

        core.inner
            .plugins
            .install_from_dir(&sample_dir)
            .expect("install from dir");

        let list = ok_envelope(&plugins_list_json(&core));
        assert_eq!(list.as_array().unwrap().len(), 1);
        assert_eq!(list[0]["manifest"]["id"], "demo-radio");

        let configured = ok_envelope(&plugin_set_config_json(
            &core,
            "demo-radio",
            true,
            r#"{"apiKey":"s3cr3t"}"#,
        ));
        assert_eq!(
            configured["config"]["apiKey"],
            serde_json::json!("********")
        );

        let search_req = ok_envelope(&plugin_search_request(
            &core,
            "demo-radio",
            "ambient",
            "track",
            0,
        ));
        let req_id = search_req["requestId"].as_u64().unwrap();
        let deadline = Instant::now() + std::time::Duration::from_secs(5);
        let search_data = loop {
            let responses: Vec<serde_json::Value> =
                serde_json::from_str(&poll_responses_json(&core)).unwrap_or_default();
            if let Some(found) = responses.into_iter().find(|r| r["id"] == req_id) {
                assert!(found["error"].is_null(), "search failed: {found}");
                break found["data"].clone();
            }
            assert!(
                Instant::now() < deadline,
                "plugin_search response timed out"
            );
            std::thread::sleep(std::time::Duration::from_millis(20));
        };
        assert_eq!(search_data["items"][0]["title"], "Station ambient");

        let home_req = ok_envelope(&plugin_home_request(&core, "demo-radio"));
        let home_id = home_req["requestId"].as_u64().unwrap();
        let deadline = Instant::now() + std::time::Duration::from_secs(5);
        let home_data = loop {
            let responses: Vec<serde_json::Value> =
                serde_json::from_str(&poll_responses_json(&core)).unwrap_or_default();
            if let Some(found) = responses.into_iter().find(|r| r["id"] == home_id) {
                assert!(found["error"].is_null(), "home failed: {found}");
                break found["data"].clone();
            }
            assert!(Instant::now() < deadline, "plugin_home response timed out");
            std::thread::sleep(std::time::Duration::from_millis(20));
        };
        assert_eq!(home_data["shelves"][0]["title"], "Demo shelf");
        assert_eq!(home_data["shelves"][0]["items"][0]["title"], "Home track");

        let requests_before = core.requests.load(Ordering::Relaxed);
        for (raw, capability) in [
            (
                plugin_download_request(&core, "demo-radio", "ambient", "", "", "", 0, ""),
                "download",
            ),
            (
                plugin_import_playlist_request(&core, "demo-radio", "album"),
                "import_playlists",
            ),
            (
                plugin_import_likes_request(&core, "demo-radio"),
                "import_likes",
            ),
            (
                plugin_import_subscriptions_request(&core, "demo-radio"),
                "import_subscriptions",
            ),
        ] {
            let denied: serde_json::Value = serde_json::from_str(&raw).unwrap();
            assert_eq!(denied["ok"], false);
            assert!(denied["error"].as_str().unwrap().contains(capability));
        }
        assert_eq!(core.requests.load(Ordering::Relaxed), requests_before);
        assert!(core.inner.jobs.list().is_empty());
        assert_eq!(poll_responses_json(&core), "[]");

        assert!(plugin_uninstall_json(&core, "demo-radio").contains("\"ok\":true"));
        assert_eq!(
            ok_envelope(&plugins_list_json(&core))
                .as_array()
                .unwrap()
                .len(),
            0
        );

        shutdown_core(&mut core);
        drop(core);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn plugin_user_library_preserves_each_async_request_id_on_denial() {
        let root = temp_root("plugin-account-library-errors");
        let mut core = boot_core(root.to_str().unwrap(), "", false, false, false).unwrap();
        let src = root.join("library_fixture");
        fs::create_dir_all(&src).unwrap();
        fs::write(
            src.join("manifest.json"),
            r#"{"id":"library-fixture","name":"Library fixture","version":"1.0.0",
                "apiVersion":1,"entry":"index.js","capabilities":["auth","import_likes"]}"#,
        )
        .unwrap();
        fs::write(src.join("index.js"), "globalThis.plugin = {};").unwrap();
        core.inner.plugins.install_from_dir(&src).unwrap();

        let denied = |kind, page| {
            let request = ok_envelope(&plugin_user_library_request(
                &core,
                "library-fixture",
                kind,
                page,
            ));
            request["requestId"].as_u64().unwrap()
        };
        let playlists = denied("playlists", 0);
        let likes = denied("likes", 3);
        assert_ne!(playlists, likes);
        let mut pending = std::collections::HashMap::from([
            (playlists, "'import_playlists'"),
            (likes, "No se pudo verificar la cuenta"),
        ]);
        let deadline = Instant::now() + std::time::Duration::from_secs(5);
        while !pending.is_empty() {
            let responses: Vec<serde_json::Value> =
                serde_json::from_str(&poll_responses_json(&core)).unwrap();
            for response in responses {
                let id = response["id"].as_u64().unwrap();
                let expected = pending.remove(&id).expect("unique matching request");
                assert_eq!(response["kind"], "plugin_user_library");
                assert!(response["data"].is_null());
                assert!(response["error"].as_str().unwrap().contains(expected));
            }
            assert!(Instant::now() < deadline || pending.is_empty());
            if !pending.is_empty() {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
        assert_eq!(poll_responses_json(&core), "[]");
        assert!(core.inner.db.get_loved_tracks().unwrap().is_empty());
        assert!(core.inner.db.get_custom_playlists().unwrap().is_empty());

        shutdown_core(&mut core);
        drop(core);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn plugin_play_async_delivers_one_error_without_a_new_selection() {
        let root = temp_root("plugin-play-errors");
        let mut core = boot_core(root.to_str().unwrap(), "", false, false, false).unwrap();
        let local = Track {
            path: root
                .join("headless-local.wav")
                .to_string_lossy()
                .into_owned(),
            title: "Existing local selection".into(),
            duration_ms: 6_000,
            ..Track::default()
        };
        core.inner
            .player
            .play_queue(vec![local.clone(), local], 1)
            .unwrap();
        core.inner.player.dispatch(PlayerCommand::Pause).unwrap();
        core.inner
            .player
            .dispatch(PlayerCommand::Seek { position_ms: 1350 })
            .unwrap();
        let queue = core.inner.player.queue();
        let session = fs::read(core.inner.paths.session_path()).unwrap();
        let _ = poll_events_json(&core);

        let src = root.join("catalog_only");
        fs::create_dir_all(&src).unwrap();
        fs::write(
            src.join("manifest.json"),
            r#"{"id":"catalog-only","name":"Catalog fixture","version":"1",
                "apiVersion":1,"entry":"index.js","capabilities":["search"]}"#,
        )
        .unwrap();
        fs::write(src.join("index.js"), "globalThis.plugin = {};").unwrap();
        core.inner.plugins.install_from_dir(&src).unwrap();
        for (provider, expected) in [
            ("missing-fixture", "manifiesto"),
            ("catalog-only", "'stream'"),
        ] {
            let started = ok_envelope(&plugin_play_request(
                &core,
                provider,
                "sample",
                "Remote sample",
                "",
                "",
                5_000,
                "",
            ));
            let id = started["requestId"].as_u64().unwrap();
            let start = Instant::now();
            loop {
                let responses: Vec<serde_json::Value> =
                    serde_json::from_str(&poll_responses_json(&core)).unwrap();
                if !responses.is_empty() {
                    assert_eq!(responses.len(), 1);
                    assert_eq!(responses[0]["id"], id);
                    assert_eq!(responses[0]["kind"], "plugin_play");
                    assert!(responses[0]["data"].is_null());
                    let notice = responses[0]["error"].as_str().unwrap();
                    assert!(notice.contains(expected));
                    assert!(!notice.contains(root.to_str().unwrap()));
                    break;
                }
                assert!(start.elapsed() < std::time::Duration::from_secs(4));
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            assert!(!cancel_plugin_play(&core, id));
            assert_eq!(core.inner.player.queue(), queue);
            assert_eq!(core.inner.player.snapshot().position_ms, 1350);
            assert_eq!(fs::read(core.inner.paths.session_path()).unwrap(), session);
            assert!(!poll_events_json(&core).contains("playback_changed"));
            assert_eq!(poll_responses_json(&core), "[]");
        }
        shutdown_core(&mut core);
        drop(core);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn unified_queue_keeps_local_and_remote_rows_in_order() {
        let root = temp_root("unified-queue");
        let music = root.join("music");
        fs::create_dir_all(&music).unwrap();
        write_test_wav(&music, "Local Uno.wav");
        write_test_wav(&music, "Local Dos.wav");
        let mut core = boot_core(root.to_str().unwrap(), "", false, false, false).unwrap();
        core.inner.db.add_folder(music.to_str().unwrap()).unwrap();
        core.inner.indexer.index_all_sync(&core.inner.db).unwrap();
        let tracks = core.inner.db.get_tracks(None).unwrap();
        assert_eq!(tracks.len(), 2);
        let first_id = tracks[0].id;
        let second_id = tracks[1].id;

        let local_one = serde_json::json!({"local": true, "trackId": first_id});
        let local_two = serde_json::json!({"local": true, "trackId": second_id});
        let remote_one = serde_json::json!({
            "local": false, "pluginId": "demo-radio", "remoteId": "r1",
            "title": "Remota Uno", "artists": ["A", "B"], "album": "Álbum remoto",
            "durationMs": 123000, "artworkUrl": "",
            "mimeType": "audio/flac", "bitrate": 900, "lossless": true
        });
        let remote_two = serde_json::json!({
            "local": false, "pluginId": "demo-radio", "remoteId": "r2",
            "title": "Remota Dos", "artists": ["C"], "album": "",
            "durationMs": 90000, "artworkUrl": "",
            "mimeType": "audio/mp4", "bitrate": 131, "lossless": false
        });

        let mixed =
            serde_json::to_string(&serde_json::json!([local_one, remote_one, local_two])).unwrap();
        let started = ok_envelope(&unified_play_queue_request(&core, &mixed, 0));
        assert_eq!(started["trackId"], first_id);
        assert_eq!(started["queueLen"], 3);
        let queue = core.inner.player.queue();
        assert_eq!(queue.len(), 3);
        assert_eq!(queue[0].track_id, first_id);
        assert_eq!(queue[1].path, "plugin://demo-radio/r1");
        assert_eq!(queue[1].title, "Remota Uno");
        assert_eq!(queue[1].artist, "A, B");
        assert_eq!(queue[1].album, "Álbum remoto");
        assert_eq!(queue[1].mime_type, "audio/flac");
        assert_eq!(queue[1].bit_rate, 900);
        assert!(queue[1].lossless);
        assert_eq!(queue[2].track_id, second_id);

        let additions = serde_json::to_string(&serde_json::json!([local_two, remote_two])).unwrap();
        let extended = ok_envelope(&unified_enqueue_request(&core, &additions));
        assert_eq!(extended["queueLen"], 5);
        let queue = core.inner.player.queue();
        assert_eq!(queue[3].track_id, second_id);
        assert_eq!(queue[4].path, "plugin://demo-radio/r2");
        assert_eq!(queue[4].title, "Remota Dos");
        assert_eq!(queue[4].mime_type, "audio/mp4");
        assert_eq!(queue[4].bit_rate, 131);
        assert!(!queue[4].lossless);

        let async_start = ok_envelope(&unified_play_queue_request(&core, &mixed, 1));
        assert!(async_start["requestId"].as_u64().is_some());
        assert_eq!(async_start["kind"], "plugin_play");
        assert_eq!(async_start["pluginId"], "demo-radio");
        let _ = poll_responses_json(&core);

        let bad_local = unified_play_queue_request(
            &core,
            &serde_json::json!([{"local": true, "trackId": i64::MAX}]).to_string(),
            0,
        );
        assert!(bad_local.contains("\"ok\":false"));
        let bad_remote = unified_play_queue_request(
            &core,
            &serde_json::json!([{
                "local": false, "pluginId": "", "remoteId": "r1", "title": "Bad"
            }])
            .to_string(),
            0,
        );
        assert!(bad_remote.contains("\"ok\":false"));
        let out_of_range = unified_play_queue_request(&core, &mixed, 99);
        assert!(out_of_range.contains("\"ok\":false"));

        shutdown_core(&mut core);
        drop(core);
        let _ = fs::remove_dir_all(root);
    }
}
