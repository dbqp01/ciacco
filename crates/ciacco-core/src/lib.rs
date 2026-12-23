//! Pure Rust core for Ciacco v5.
//!
//! No Tauri, Qt, HWND, or Android Activity JNI dependencies live here.

pub mod agent_api;
pub mod audio;
pub mod contracts;
pub mod db;
pub(crate) mod http_util;
pub mod integrations;
pub mod jobs;
// In-memory Jam policy is not a shipped transport; keep it in CI only.
#[cfg(any(test, feature = "jam-loopback"))]
mod listening_room;
pub mod ml;
pub mod models;
pub mod network;
pub mod player;
pub mod plugins;
pub mod settings;
pub mod sync;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

pub use contracts::{
    AppPaths, AudioAnalyzer, CoreBootConfig, CoreError, CoreEvent, CoreResult, EventSink,
    LibraryRepository, LoopMode, MoodResult, NullEventSink, PlayerCommand, PlayerSnapshot,
    QueueItem, SettingsPatch, SleepTimerMode,
};

use agent_api::{AgentApiContext, RunningAgentApi};
use audio::AudioEngine;
use db::{Database, Indexer};
use integrations::Integrations;
use jobs::JobManager;
use ml::MoodAnalyzer;
use models::{AppSettings, SyncServerInfo};
use player::Player;
use plugins::PluginManager;
use settings::SettingsStore;
use sync::server::{DelegateJobFn, DelegateJobRequest, DelegateResult};
use sync::SyncManager;

pub fn core_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BootMode {
    Desktop,
    Strict,
    OneShot,
}

// QLockFile + IPC belong to Qt (focus/forward); this separate OS lease also
// covers the daemon and API-disabled launches. Never unlink a live lock file.
// CLI one-shot jobs may coexist; they already serialize playlist edits on disk.
fn claim_profile(paths: &AppPaths, mode: BootMode) -> CoreResult<Option<std::fs::File>> {
    use std::fs::{OpenOptions, TryLockError};
    if cfg!(target_os = "android") && mode != BootMode::Desktop {
        return Ok(None);
    }
    let marker = paths.agent_info_path();
    agent_api::check_profile_owner(&marker)?;
    std::fs::create_dir_all(&paths.app_data)?;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(paths.app_data.join(".ciacco-profile.lock"))?;
    let result = if mode == BootMode::OneShot {
        file.try_lock_shared()
    } else {
        file.try_lock()
    };
    match result {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => {
            return Err(CoreError::Conflict(
                "profile already owned by another instance".into(),
            ))
        }
        Err(TryLockError::Error(err)) => return Err(err.into()),
    }
    // Legacy versions do not know this lease. Check before the first DB write.
    agent_api::check_profile_owner(&marker)?;
    Ok(Some(file))
}

/// Top-level Ciacco v5 core handle shared across Desktop (`cxx`), Android (`UniFFI`), and CLI.
pub struct CiaccoCore {
    pub paths: AppPaths,
    pub config: CoreBootConfig,
    pub sink: Arc<dyn EventSink>,
    pub db: Arc<Database>,
    pub indexer: Arc<Indexer>,
    pub audio: Arc<AudioEngine>,
    pub settings: Arc<SettingsStore>,
    pub player: Arc<Player>,
    pub jobs: Arc<JobManager>,
    pub sync: Arc<SyncManager>,
    pub integrations: Arc<Integrations>,
    pub ml: Arc<MoodAnalyzer>,
    pub plugins: Arc<PluginManager>,
    runtime: OnceLock<tokio::runtime::Runtime>,
    agent_api: Mutex<Option<RunningAgentApi>>,
    running: AtomicBool,
    // Drop the lease last, after the profile's services and database.
    _profile: Option<std::fs::File>,
}

impl CiaccoCore {
    /// Boots the pure-Rust core with platform-provided paths and an event sink.
    ///
    /// Device opening (`cpal`), Tokio runtime creation, loopback HTTP API, and LAN sync
    /// remain lazy/disabled unless requested by `config` (or settings for LAN sync).
    pub fn boot(
        paths: AppPaths,
        config: CoreBootConfig,
        sink: Arc<dyn EventSink>,
    ) -> CoreResult<Arc<Self>> {
        let mode = if !config.enable_audio && !config.enable_agent_api && !config.enable_sync {
            BootMode::OneShot
        } else {
            BootMode::Strict
        };
        Self::boot_inner(paths, config, sink, mode)
    }

    /// Desktop owns its profile even in --no-audio / --no-agent-api mode.
    /// Unlike a daemon it can play music when just the local listener is unavailable.
    pub fn boot_desktop(
        paths: AppPaths,
        config: CoreBootConfig,
        sink: Arc<dyn EventSink>,
    ) -> CoreResult<Arc<Self>> {
        Self::boot_inner(paths, config, sink, BootMode::Desktop)
    }

    fn boot_inner(
        paths: AppPaths,
        config: CoreBootConfig,
        sink: Arc<dyn EventSink>,
        mode: BootMode,
    ) -> CoreResult<Arc<Self>> {
        let profile = claim_profile(&paths, mode)?;
        paths.ensure_dirs()?;

        let db = Arc::new(Database::open_with_paths_recovering(&paths).map_err(CoreError::from)?);
        let settings = Arc::new(SettingsStore::load_or_default(&paths, Arc::clone(&sink)));
        let cfg = settings.get();

        let audio = Arc::new(AudioEngine::new_with_options(
            Arc::clone(&sink),
            config.enable_audio,
        ));

        let player = Arc::new(Player::new(
            Arc::clone(&audio),
            Arc::clone(&db),
            Arc::clone(&settings),
            Arc::clone(&sink),
            paths.clone(),
        ));

        let indexer = Arc::new(Indexer::new());
        let jobs = Arc::new(JobManager::with_sink(Arc::clone(&sink)));
        let sync = Arc::new(SyncManager::new());
        let integrations = Arc::new(Integrations::with_app_data_dir(
            &paths.app_data,
            settings.internet().clone(),
        ));
        let ml = Arc::new(MoodAnalyzer::new());
        let plugins = Arc::new(PluginManager::new(
            paths.plugins_dir(),
            paths.plugin_registry_cache_dir(),
            Arc::clone(&db),
            Arc::clone(&settings),
        ));
        player.set_plugins(Arc::clone(&plugins));
        // The provider persistence policy must be loaded before restoration.
        let _ = player.restore_session();

        let core = Arc::new(Self {
            paths,
            config,
            sink,
            db,
            indexer,
            audio,
            settings,
            player,
            jobs,
            sync,
            integrations,
            ml,
            plugins,
            runtime: OnceLock::new(),
            agent_api: Mutex::new(None),
            running: AtomicBool::new(false),
            _profile: profile,
        });

        if config.enable_agent_api {
            let ctx = AgentApiContext {
                token: String::new(),
                #[cfg(feature = "jam-loopback")]
                jam: Default::default(),
                db: Arc::clone(&core.db),
                settings: Arc::clone(&core.settings),
                player: Arc::clone(&core.player),
                sync: Arc::clone(&core.sync),
                jobs: Arc::clone(&core.jobs),
                audio: Arc::clone(&core.audio),
                integrations: Arc::clone(&core.integrations),
                ml: Arc::clone(&core.ml),
                plugins: Arc::clone(&core.plugins),
                paths: core.paths.clone(),
                sink: Arc::clone(&core.sink),
            };
            let rt = core.ensure_runtime()?;
            let running = if mode == BootMode::Desktop {
                rt.block_on(agent_api::spawn_desktop(ctx))?
            } else {
                Some(rt.block_on(agent_api::spawn(ctx))?)
            };
            *core.agent_api.lock().unwrap_or_else(|p| p.into_inner()) = running;
        } else if core._profile.is_some() {
            // There is no publication step to catch a late legacy owner.
            agent_api::check_profile_owner(&core.paths.agent_info_path())?;
        }

        if config.enable_sync && cfg.sync_enabled {
            let _ = core.start_sync_server();
        }

        core.running.store(true, Ordering::Release);
        Ok(core)
    }

    /// Returns whether the lazy Tokio runtime has already been initialized.
    pub fn has_runtime(&self) -> bool {
        self.runtime.get().is_some()
    }

    /// Lazily initializes the shared Tokio runtime owned by `ciacco-core`.
    pub fn ensure_runtime(&self) -> CoreResult<&tokio::runtime::Runtime> {
        if let Some(rt) = self.runtime.get() {
            return Ok(rt);
        }
        // Async workers only drive loopback servers and network I/O; CPU-heavy
        // indexing/DSP/ML use dedicated pools or `spawn_blocking`.
        let workers = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(2)
            .clamp(2, 4);
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(workers)
            .enable_all()
            .thread_name("ciacco-core-rt")
            .build()
            .map_err(|err| CoreError::Internal(format!("tokio runtime failed: {err}")))?;
        let _ = self.runtime.set(rt);
        self.runtime
            .get()
            .ok_or_else(|| CoreError::Internal("tokio runtime unavailable".to_string()))
    }

    pub fn block_on<F: std::future::Future>(&self, future: F) -> CoreResult<F::Output> {
        Ok(self.ensure_runtime()?.block_on(future))
    }

    pub fn dispatch(&self, cmd: PlayerCommand) -> CoreResult<PlayerSnapshot> {
        self.player.dispatch(cmd)
    }

    pub fn snapshot(&self) -> PlayerSnapshot {
        self.player.snapshot()
    }

    pub fn download_plugin_track(
        &self,
        plugin_id: &str,
        track: &plugins::PluginTrack,
        quality: Option<&str>,
    ) -> CoreResult<plugins::downloader::DownloadResult> {
        plugins::downloader::download_plugin_track(
            &self.plugins,
            &self.db,
            &self.indexer,
            &self.jobs,
            &self.paths.downloads_dir(),
            plugin_id,
            track,
            quality,
        )
    }

    pub fn download_plugin_album(
        &self,
        plugin_id: &str,
        remote_id: &str,
        quality: Option<&str>,
    ) -> CoreResult<plugins::downloader::AlbumDownloadResult> {
        plugins::downloader::download_plugin_album(
            &self.plugins,
            &self.db,
            &self.indexer,
            &self.jobs,
            &self.paths.downloads_dir(),
            plugin_id,
            remote_id,
            quality,
        )
    }

    pub fn import_plugin_playlist(
        &self,
        plugin_id: &str,
        remote_playlist_id: &str,
        custom_name: Option<&str>,
    ) -> CoreResult<plugins::importer::ImportPlaylistReport> {
        plugins::importer::import_playlist(
            &self.plugins,
            &self.db,
            plugin_id,
            remote_playlist_id,
            custom_name,
        )
    }

    pub fn import_plugin_likes(
        &self,
        plugin_id: &str,
        page: u32,
    ) -> CoreResult<plugins::importer::ImportLikesReport> {
        plugins::importer::import_likes(&self.plugins, &self.db, plugin_id, page)
    }

    /// Interactive shells import every page; the CLI/agent keep explicit pagination.
    pub fn import_plugin_likes_all(
        &self,
        plugin_id: &str,
    ) -> CoreResult<plugins::importer::ImportLikesReport> {
        plugins::importer::import_all_likes(&self.plugins, &self.db, plugin_id)
    }

    pub fn import_plugin_subscriptions(
        &self,
        plugin_id: &str,
        page: u32,
    ) -> CoreResult<plugins::importer::ImportSubscriptionsReport> {
        plugins::importer::import_subscriptions(&self.plugins, &self.db, plugin_id, page)
    }

    pub fn import_plugin_subscriptions_all(
        &self,
        plugin_id: &str,
    ) -> CoreResult<plugins::importer::ImportSubscriptionsReport> {
        plugins::importer::import_all_subscriptions(&self.plugins, &self.db, plugin_id)
    }

    /// Resolve one active source for a *local* artist. Explicit remote
    /// navigation must use the provider and opaque ID directly instead.
    pub async fn resolve_artist_source(
        &self,
        artist_name: &str,
        provider_id: &str,
        still_current: impl Fn() -> bool + Send + Sync + 'static,
    ) -> CoreResult<serde_json::Value> {
        plugins::PluginEnricher::new(self.plugins.clone(), self.db.clone(), self.settings.clone())
            .resolve_artist_source(artist_name, provider_id, still_current)
            .await
    }

    /// Reverse lookup for an explicit remote credit; never infers a local
    /// destination by the provider's display name. No provider requests.
    pub fn local_artist_for_source(
        &self,
        provider: &str,
        remote: &str,
    ) -> CoreResult<Option<String>> {
        plugins::unified_artist::local_artist_for_source(&self.plugins, &self.db, provider, remote)
    }

    pub async fn resolve_artist_catalog(
        &self,
        artist_name: &str,
        local_albums: &[String],
        force_refresh: bool,
    ) -> CoreResult<plugins::ResolvedArtistCatalog> {
        plugins::PluginEnricher::new(
            Arc::clone(&self.plugins),
            Arc::clone(&self.db),
            Arc::clone(&self.settings),
        )
        .resolve_artist_catalog(artist_name, local_albums, force_refresh)
        .await
    }

    pub fn cached_artist_photo(&self, artist_name: &str) -> Option<String> {
        plugins::PluginEnricher::new(
            Arc::clone(&self.plugins),
            Arc::clone(&self.db),
            Arc::clone(&self.settings),
        )
        .cached_artist_photo(artist_name)
    }

    pub fn cached_artist_photos_map(&self) -> std::collections::BTreeMap<String, String> {
        plugins::PluginEnricher::new(
            Arc::clone(&self.plugins),
            Arc::clone(&self.db),
            Arc::clone(&self.settings),
        )
        .cached_artist_photos_map()
    }

    pub async fn warm_artist_photos(&self, artist_names: &[String], limit: usize) -> usize {
        plugins::PluginEnricher::new(
            Arc::clone(&self.plugins),
            Arc::clone(&self.db),
            Arc::clone(&self.settings),
        )
        .warm_artist_photos(artist_names, limit)
        .await
    }

    /// Explicit user action only; ordinary imports can always run offline with DSP.
    #[cfg(target_os = "windows")]
    pub fn install_mood_model(&self) -> CoreResult<()> {
        self.block_on(integrations::with_internet_access(
            self.settings.internet(),
            integrations::local_align::install_clap(&self.paths.models_dir()),
        ))?
        .map_err(CoreError::Internal)
    }

    /// Invoke from the shell indexing worker, not the UI thread.
    pub fn analyze_library(&self, force: bool) -> CoreResult<String> {
        let tracks = self.db.get_tracks(None).map_err(CoreError::from)?;
        let _runtime = self.ensure_runtime()?.enter();
        Ok(agent_api::start_analysis_job(
            self.db.clone(),
            self.jobs.clone(),
            self.ml.clone(),
            self.paths.models_dir(),
            tracks,
            force,
        ))
    }

    pub fn patch_settings(&self, patch: SettingsPatch) -> CoreResult<AppSettings> {
        let updated = self.settings.patch(patch)?;
        self.player.sync_settings();
        Ok(updated)
    }

    pub fn agent_api_running(&self) -> bool {
        self.agent_api.lock().is_ok_and(|api| api.is_some())
    }

    #[cfg(feature = "jam-loopback")]
    pub fn jam_host(&self, action: &str, body: &[u8]) -> Result<serde_json::Value, String> {
        let api = self
            .agent_api
            .lock()
            .map_err(|_| "Jam no disponible".to_string())?;
        let api = api
            .as_ref()
            .ok_or_else(|| "El agente local no está activo".to_string())?;
        let method = if action == "status" { "GET" } else { "POST" };
        let mut result = api.jam_host(method, action, body)?;
        if action == "status" {
            result["port"] = api.port().into();
        }
        Ok(result)
    }

    #[cfg(feature = "jam-tls-loopback")]
    pub async fn start_jam_tls_loopback(
        &self,
        certificate_der: Vec<u8>,
        private_pkcs8_der: Vec<u8>,
    ) -> CoreResult<agent_api::jam_tls::RunningJamTls> {
        // Drop the core API lock before async bind.
        let context = {
            let api = self
                .agent_api
                .lock()
                .map_err(|_| CoreError::Internal("Jam unavailable".into()))?;
            api.as_ref()
                .ok_or_else(|| CoreError::Conflict("Local agent is not running".into()))?
                .jam_tls_context()
        };
        agent_api::jam_tls::spawn(context, certificate_der, private_pkcs8_der).await
    }

    pub fn agent_endpoint(&self) -> Option<(u16, String)> {
        self.agent_api.lock().ok().and_then(|guard| {
            guard
                .as_ref()
                .map(|api| (api.port(), api.token().to_string()))
        })
    }

    /// Runs on a shell worker. Only portable playback and appearance preferences are mirrored.
    pub fn sync_library(
        &self,
        pairing_url: String,
        token: Option<String>,
    ) -> CoreResult<models::SyncResult> {
        let run = self
            .sync
            .acquire_client_run()
            .map_err(CoreError::Internal)?;
        let result = self
            .block_on(sync::client::sync_with_settings(
                self.db.as_ref().clone(),
                &self.indexer,
                self.sink.clone(),
                pairing_url,
                token,
                None,
                run.cancel_flag(),
                Some(&self.settings),
            ))?
            .map_err(CoreError::Internal)?;
        self.player.sync_settings();
        Ok(result)
    }

    /// Starts (or restarts) the LAN sync server using `SettingsStore` port/token/profile.
    pub fn start_sync_server(&self) -> CoreResult<SyncServerInfo> {
        let cfg = self.settings.ensure_sync_token()?;
        let player_np = Arc::clone(&self.player);
        let device = sync::discovery::device_name();
        let now_playing = Arc::new(move || player_np.sync_now_playing(&device));

        let player_ctrl = Arc::clone(&self.player);
        let control = Arc::new(move |cmd| {
            player_ctrl
                .apply_sync_control(cmd)
                .map(|_| ())
                .map_err(|err| err.to_string())
        });

        let delegate = self.build_delegate_job_fn();
        let rt = self.ensure_runtime()?;
        rt.block_on(self.sync.start_server_with_delegate(
            &self.db,
            cfg.sync_profile,
            now_playing,
            control,
            Some(delegate),
            cfg.sync_token,
            cfg.sync_port,
        ))
        .map_err(CoreError::Internal)
    }

    pub fn stop_sync_server(&self) {
        if let Some(rt) = self.runtime.get() {
            rt.block_on(self.sync.stop_server());
        }
    }

    fn build_delegate_job_fn(&self) -> DelegateJobFn {
        let db = Arc::clone(&self.db);
        let jobs = Arc::clone(&self.jobs);
        let ml = Arc::clone(&self.ml);
        let paths = self.paths.clone();
        #[cfg(target_os = "windows")]
        let settings = Arc::clone(&self.settings);

        #[cfg(target_os = "windows")]
        let integrations = self.integrations.clone();
        Arc::new(move |req: DelegateJobRequest, slot| {
            let kind = req.kind.trim().to_ascii_lowercase();
            let track = db
                .get_track_by_audio_hash(&req.audio_hash)
                .map_err(|err| err.to_string())?
                .ok_or_else(|| format!("Track not found for audioHash {}", req.audio_hash))?;

            let (job_id, token) = jobs.create(&kind, Some(track.id), Some(req.audio_hash.clone()));
            let job_id_bg = job_id.clone();
            let jobs_bg = Arc::clone(&jobs);
            let db_bg = Arc::clone(&db);
            let ml_bg = Arc::clone(&ml);
            let paths_bg = paths.clone();
            #[cfg(target_os = "windows")]
            let settings_bg = Arc::clone(&settings);
            #[cfg(target_os = "windows")]
            let integrations = integrations.clone();

            tokio::spawn(async move {
                jobs_bg.start(&job_id_bg);
                let result: Result<DelegateResult, String> = async {
                    if token.is_cancelled() {
                        return Err("Cancelled".into());
                    }
                    match kind.as_str() {
                        "mood" => {
                            let mut analysis = tokio::task::spawn_blocking(move || {
                                let meta =
                                    std::fs::metadata(&track.path).map_err(|e| e.to_string())?;
                                let mtime = meta
                                    .modified()
                                    .ok()
                                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                                    .map(|d| d.as_millis() as i64)
                                    .unwrap_or(0);
                                ml_bg
                                    .analyze_to_track_analysis(
                                        std::path::Path::new(&track.path),
                                        &paths_bg.models_dir(),
                                        &req.audio_hash,
                                        meta.len() as i64,
                                        mtime,
                                    )
                                    .map_err(|e| e.to_string())
                            })
                            .await
                            .map_err(|e| e.to_string())??;
                            if token.is_cancelled() {
                                return Err("Cancelled".into());
                            }
                            db_bg
                                .save_track_analysis(&analysis)
                                .map_err(|e| e.to_string())?;
                            analysis.track_path.clear();
                            Ok(DelegateResult::Mood(Box::new(analysis)))
                        }
                        #[cfg(target_os = "windows")]
                        "align" => {
                            let cfg = settings_bg.get();
                            let local = integrations
                                .get_lyrics(&track, Some(&db_bg), false, false, false)
                                .await
                                .map_err(|e| e.to_string())?;
                            let (_, lrc) = crate::integrations::with_internet_access(
                                settings_bg.internet(),
                                integrations::local_align::align_with_lrc(
                                    &paths_bg.app_data,
                                    Some(&db_bg),
                                    track,
                                    local.text,
                                    local.lines,
                                    false,
                                    cfg.local_sync_plan,
                                    cfg.local_lyrics_repair,
                                    &cfg.whisper_model_id,
                                ),
                            )
                            .await?;
                            if lrc.len() as u64 > integrations::lyrics::MAX_LRC_BYTES {
                                return Err("Lyrics too large".into());
                            }
                            Ok(DelegateResult::Align(lrc))
                        }
                        other => Err(format!("Unsupported delegated job kind: {other}")),
                    }
                }
                .await;

                match result {
                    Ok(output) if jobs_bg.complete(&job_id_bg) => {
                        let _ = slot.set(output);
                    }
                    Ok(_) => {
                        let _ = slot.set(DelegateResult::Failed);
                    }
                    Err(err) => {
                        let _ = slot.set(DelegateResult::Failed);
                        jobs_bg.fail(&job_id_bg, &err);
                    }
                }
            });

            Ok(job_id)
        })
    }

    /// Gracefully stops the agent HTTP API and LAN sync server and removes `agent.json`.
    pub fn shutdown(&self) {
        // Drop also runs on rejected boots, and FFI may explicitly shut down
        // before releasing its handle. Only the accepted owner persists once.
        if !self.running.swap(false, Ordering::AcqRel) {
            return;
        }
        // Quitting never pauses playback, so the live position must be saved here.
        self.player.save_session();
        self.sync.cancel_client();
        self.sync.cancel_delegate();
        self.plugins.stop_services();
        for job in self.jobs.list() {
            if !job.state.is_terminal() {
                self.jobs.cancel(&job.id);
            }
        }
        if let Some(rt) = self.runtime.get() {
            if let Ok(mut guard) = self.agent_api.lock() {
                if let Some(api) = guard.take() {
                    rt.block_on(api.stop());
                }
            }
            rt.block_on(self.sync.stop_server());
        }
    }
}

impl Drop for CiaccoCore {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn isolated_paths(label: &str) -> AppPaths {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("ciacco-{label}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        AppPaths::from_root(&root, root.join("Playlists"))
    }

    fn silent_config(enable_agent_api: bool) -> CoreBootConfig {
        CoreBootConfig {
            enable_audio: false,
            enable_agent_api,
            enable_sync: false,
        }
    }

    fn synthetic_owner() -> (std::net::TcpListener, String) {
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let marker = serde_json::json!({
            "pid": std::process::id(),
            "port": listener.local_addr().unwrap().port()
        })
        .to_string();
        (listener, marker)
    }

    #[cfg(not(target_os = "android"))]
    #[test]
    fn profile_live_owner_is_rejected_before_any_writes() {
        let paths = isolated_paths("live-owner");
        let (_server, marker) = synthetic_owner();
        std::fs::write(paths.agent_info_path(), &marker).unwrap();
        std::fs::write(paths.session_path(), "owner-session").unwrap();
        for config in [silent_config(true), silent_config(false)] {
            let launch = CiaccoCore::boot_desktop(paths.clone(), config, Arc::new(NullEventSink));
            assert!(
                matches!(launch, Err(CoreError::Conflict(ref msg)) if msg.starts_with("agent.json"))
            );
        }
        let daemon = CiaccoCore::boot(paths.clone(), silent_config(true), Arc::new(NullEventSink));
        assert!(matches!(daemon, Err(CoreError::Conflict(_))));
        assert_eq!(
            std::fs::read_to_string(paths.agent_info_path()).unwrap(),
            marker
        );
        assert_eq!(
            std::fs::read_to_string(paths.session_path()).unwrap(),
            "owner-session"
        );
        assert_eq!(std::fs::read_dir(&paths.app_data).unwrap().count(), 2);
        assert!(!paths.db_path().exists());
        assert!(!paths.settings_path().exists());
        assert!(!paths.playlists.exists());
        let _ = std::fs::remove_dir_all(paths.app_data);
    }

    #[cfg(not(target_os = "android"))]
    #[test]
    fn profile_allows_parallel_one_shots_but_excludes_desktop_and_daemon() {
        let paths = isolated_paths("profile-lease");
        let cli = || CiaccoCore::boot(paths.clone(), silent_config(false), Arc::new(NullEventSink));
        let desktop = || {
            CiaccoCore::boot_desktop(paths.clone(), silent_config(false), Arc::new(NullEventSink))
        };
        let one = cli().unwrap();
        let two = cli().unwrap();
        assert!(matches!(desktop(), Err(CoreError::Conflict(_))));
        drop(one);
        let daemon = CiaccoCore::boot(paths.clone(), silent_config(true), Arc::new(NullEventSink));
        assert!(matches!(daemon, Err(CoreError::Conflict(_))));
        drop(two);
        let owner = desktop().unwrap();
        assert!(!owner.agent_api_running());
        assert!(matches!(cli(), Err(CoreError::Conflict(_))));
        assert!(matches!(desktop(), Err(CoreError::Conflict(_))));
        drop(owner);
        drop(cli().unwrap());
        let _ = std::fs::remove_dir_all(paths.app_data);
    }

    #[cfg(not(target_os = "android"))]
    #[test]
    fn profile_only_a_completed_boot_saves_the_session_once() {
        let paths = isolated_paths("session-owner");
        let core =
            CiaccoCore::boot_desktop(paths.clone(), silent_config(false), Arc::new(NullEventSink))
                .unwrap();
        let track = paths.app_data.join("Fixture.wav");
        std::fs::write(&track, b"test").unwrap();
        core.player
            .play_queue(
                vec![models::Track {
                    path: track.to_string_lossy().into_owned(),
                    duration_ms: 20_000,
                    ..Default::default()
                }],
                0,
            )
            .unwrap();
        std::fs::remove_file(paths.session_path()).unwrap();
        core.shutdown();
        let mut saved = std::fs::read(paths.session_path()).unwrap();
        // Valid JSON with different bytes detects an unwanted second serialization.
        saved.push(b'\n');
        std::fs::write(paths.session_path(), &saved).unwrap();
        core.shutdown();
        drop(core);
        assert_eq!(std::fs::read(paths.session_path()).unwrap(), saved);

        // The legacy shell can appear after preflight but before publication.
        // Simulate that race as soon as the player restores its session.
        struct LateOwner(std::path::PathBuf, String);
        impl EventSink for LateOwner {
            fn emit(&self, event: CoreEvent) {
                if matches!(event, CoreEvent::PlaybackChanged(_)) {
                    std::fs::write(&self.0, &self.1).unwrap();
                }
            }
        }
        let (_server, marker) = synthetic_owner();
        for enabled in [true, false] {
            let sink = Arc::new(LateOwner(paths.agent_info_path(), marker.clone()));
            let rejected = CiaccoCore::boot_desktop(paths.clone(), silent_config(enabled), sink);
            assert!(matches!(rejected, Err(CoreError::Conflict(_))));
            assert_eq!(
                std::fs::read_to_string(paths.agent_info_path()).unwrap(),
                marker
            );
            assert_eq!(std::fs::read(paths.session_path()).unwrap(), saved);
            std::fs::remove_file(paths.agent_info_path()).unwrap();
        }
        let _ = std::fs::remove_dir_all(paths.app_data);
    }

    #[test]
    fn boot_headless_with_agent_api_and_shutdown_cleans_agent_json() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("ciacco-core-boot-{nanos}"));
        let paths = AppPaths::from_root(&root, root.join("Playlists"));
        let agent_path = paths.agent_info_path();

        let core = CiaccoCore::boot(
            paths,
            CoreBootConfig {
                enable_audio: false,
                enable_agent_api: true,
                enable_sync: false,
            },
            Arc::new(NullEventSink),
        )
        .expect("core boot");

        assert!(agent_path.is_file());
        assert!(core.agent_endpoint().is_some());
        let empty = core.analyze_library(false).unwrap();
        assert!(core.jobs.get(&empty).unwrap().state.is_terminal());
        let (_, token) = core.jobs.create("analyze", None, None);
        core.shutdown();
        assert!(token.is_cancelled());
        assert!(!agent_path.exists());
        drop(core);
        let _ = std::fs::remove_dir_all(root);
    }
}
