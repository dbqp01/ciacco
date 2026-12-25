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
pub mod library;
#[cfg(any(test, feature = "jam-loopback"))]
mod listening_room;
pub mod ml;
pub mod models;
pub mod network;
#[doc(hidden)]
pub mod playback_timing;
pub mod player;
pub mod plugins;
pub mod settings;
pub mod sync;
pub mod update_check;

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

fn map_lyrics_version_error(error: integrations::lyrics::LyricsVersionError) -> CoreError {
    use integrations::lyrics::LyricsVersionError as Error;
    match error {
        Error::TooLarge
        | Error::InvalidVersion
        | Error::InvalidSource
        | Error::InvalidRemotePath => CoreError::InvalidArgument(error.to_string()),
        Error::TrackNotFound => CoreError::NotFound(error.to_string()),
        Error::TrackChanged { .. } => CoreError::Conflict(error.to_string()),
        Error::Storage(_) => CoreError::Internal(error.to_string()),
    }
}

fn map_playlist_error(error: db::DbError) -> CoreError {
    let message = error.to_string();
    if message.contains("Invalid playlist")
        || message.contains("Not a custom playlist")
        || message.contains("Not a playlist")
    {
        CoreError::InvalidArgument(message)
    } else {
        error.into()
    }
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
    remote_artwork: plugins::artwork::ArtworkCache,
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

        let remote_artwork = plugins::artwork::ArtworkCache::new(paths.cache.join("RemoteArtwork"));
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
            remote_artwork,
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

    pub fn list_plugins(&self) -> CoreResult<Vec<plugins::PluginInfo>> {
        self.plugins.list_plugins()
    }

    pub fn bundled_plugin_catalog(&self) -> CoreResult<Vec<plugins::PluginManifest>> {
        plugins::bundled::catalog()
    }

    pub fn install_bundled_plugin(&self, plugin_id: &str) -> CoreResult<plugins::PluginInfo> {
        let info = self.plugins.install_bundled(plugin_id)?;
        self.sink.emit(CoreEvent::LibraryUpdated);
        Ok(info)
    }

    pub fn install_plugin_from_path(
        &self,
        path: &std::path::Path,
    ) -> CoreResult<plugins::PluginInfo> {
        let info = self.plugins.install_from_path(path)?;
        self.sink.emit(CoreEvent::LibraryUpdated);
        Ok(info)
    }

    pub fn install_plugin_from_url(
        &self,
        url: &str,
        expected_sha256: Option<&str>,
    ) -> CoreResult<plugins::PluginInfo> {
        let info = self.plugins.install_from_url(url, expected_sha256)?;
        self.sink.emit(CoreEvent::LibraryUpdated);
        Ok(info)
    }

    pub fn uninstall_plugin(&self, plugin_id: &str) -> CoreResult<()> {
        self.plugins.uninstall(plugin_id)?;
        self.sink.emit(CoreEvent::LibraryUpdated);
        Ok(())
    }

    pub fn discover_plugin_catalogue(
        &self,
        refresh: plugins::RegistryRefresh,
    ) -> CoreResult<plugins::RegistryCatalogue> {
        self.plugins.discover_plugin_catalogue(refresh)
    }

    pub fn install_catalogue_plugin(
        &self,
        entry: &plugins::RegistryEntry,
    ) -> CoreResult<plugins::PluginInfo> {
        let info = self.plugins.install_catalogue_entry(entry)?;
        self.sink.emit(CoreEvent::LibraryUpdated);
        Ok(info)
    }

    pub fn set_plugin_enabled(
        &self,
        plugin_id: &str,
        enabled: bool,
    ) -> CoreResult<plugins::PluginInfo> {
        let info = self.plugins.set_enabled(plugin_id, enabled)?;
        self.sink.emit(CoreEvent::LibraryUpdated);
        Ok(info)
    }

    pub fn connect_plugin(&self, plugin_id: &str) -> CoreResult<plugins::PluginInfo> {
        let info = self.plugins.connect_plugin(plugin_id)?;
        self.sink.emit(CoreEvent::LibraryUpdated);
        Ok(info)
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

    pub fn add_library_folder(&self, path: &str) -> CoreResult<models::Folder> {
        let trimmed = path.trim();
        if trimmed.is_empty() {
            return Err(CoreError::InvalidArgument(
                "La carpeta no puede estar vacía".into(),
            ));
        }
        if !std::path::Path::new(trimmed).is_dir() {
            return Err(CoreError::InvalidArgument(format!(
                "La carpeta no existe: {trimmed}"
            )));
        }
        let folder = self.db.add_folder(trimmed)?;
        self.sink.emit(CoreEvent::LibraryUpdated);
        Ok(folder)
    }

    pub fn library_folders(&self) -> CoreResult<Vec<models::Folder>> {
        Ok(self.db.get_folders()?)
    }

    pub fn remove_library_folder(&self, folder_id: i64) -> CoreResult<()> {
        self.db.remove_folder(folder_id)?;
        self.sink.emit(CoreEvent::LibraryUpdated);
        Ok(())
    }

    /// Starts the shared indexer in a background worker. Scan progress and
    /// cancellation are exposed through `jobs` and `CoreEvent::JobProgress`.
    pub fn start_library_scan(self: &Arc<Self>, full: bool) -> CoreResult<String> {
        if !self.running.load(Ordering::Acquire) {
            return Err(CoreError::Conflict("La biblioteca se está cerrando".into()));
        }
        if self
            .jobs
            .list()
            .iter()
            .any(|job| job.kind == "library-scan" && !job.state.is_terminal())
        {
            return Err(CoreError::Conflict(
                "Ya hay un escaneo de biblioteca en curso".into(),
            ));
        }
        let (job_id, token) = self.jobs.create("library-scan", None, None);
        let inner = Arc::clone(self);
        let worker_id = job_id.clone();
        let jobs = Arc::clone(&self.jobs);
        match std::thread::Builder::new()
            .name("ciacco-library-scan".into())
            .spawn(move || {
                if !inner.running.load(Ordering::Acquire) || !inner.jobs.start(&worker_id) {
                    return;
                }
                let progress =
                    |fraction, message: &str| inner.jobs.progress(&worker_id, fraction, message);
                let result = inner
                    .indexer
                    .scan_library_sync(&inner.db, full, &token, progress);
                match result {
                    Ok(count) => {
                        inner.sink.emit(CoreEvent::LibraryUpdated);
                        inner.jobs.progress(
                            &worker_id,
                            0.95,
                            &format!("{count} pistas indexadas o actualizadas"),
                        );
                        if !token.is_cancelled() && inner.settings.get().auto_analyze_library {
                            if let Err(error) = inner.analyze_library(false) {
                                log::warn!(
                                    "[Core] no se pudo encolar análisis automático: {error}"
                                );
                            }
                        }
                        inner.jobs.complete(&worker_id);
                    }
                    Err(error) => {
                        if !token.is_cancelled() {
                            inner.jobs.fail(&worker_id, &error.to_string());
                        }
                    }
                }
            }) {
            Ok(_) => Ok(job_id),
            Err(error) => {
                jobs.fail(&job_id, &error.to_string());
                Err(CoreError::Internal(format!(
                    "No se pudo iniciar el escaneo: {error}"
                )))
            }
        }
    }

    pub fn cancel_job(&self, job_id: &str) -> bool {
        self.jobs.cancel(job_id)
    }

    pub fn patch_settings(&self, patch: SettingsPatch) -> CoreResult<AppSettings> {
        let updated = self.settings.patch(patch)?;
        self.player.sync_settings();
        Ok(updated)
    }

    /// Applies a strict partial settings update for shells that render the
    /// confirmed state. Validation and persistence happen before publication;
    /// playback-affecting changes are re-applied before returning.
    pub fn apply_settings_patch(
        &self,
        patch: SettingsPatch,
        capabilities: &settings::SettingsCapabilities,
    ) -> CoreResult<settings::SettingsApplyResult> {
        let result = self.settings.patch_validated(patch, capabilities)?;
        if result.player_changed {
            self.player.sync_settings();
        }
        Ok(result)
    }

    /// Resolves lyrics through the shared provider and integration policy.
    /// This operation may block the calling worker; callers must keep it off
    /// the drawing/UI thread.
    pub fn resolve_lyrics(
        &self,
        track: &models::Track,
        intent: integrations::lyrics::LyricsIntent,
    ) -> integrations::lyrics::LyricsResolution {
        use integrations::lyrics::{
            resolve_integrations_lyrics, LyricsResolution, LyricsTrackIdentity,
        };
        let settings = self.settings.get();
        match self.block_on(resolve_integrations_lyrics(
            &self.integrations,
            track,
            Some(self.db.as_ref()),
            &settings,
            intent,
        )) {
            Ok(resolution) => resolution,
            Err(error) => LyricsResolution::Failed {
                identity: LyricsTrackIdentity::from_track(track),
                intent,
                message: error.to_string(),
                preserved: None,
            },
        }
    }

    pub fn save_lyrics_version(
        &self,
        track_id: i64,
        lrc: &str,
        source: integrations::lyrics::LyricsVersionSource,
        save_sidecar: bool,
    ) -> CoreResult<integrations::lyrics::SavedLyricsVersion> {
        let saved = integrations::lyrics::save_lyrics_version(
            self.db.as_ref(),
            track_id,
            lrc,
            source,
            save_sidecar,
        )
        .map_err(map_lyrics_version_error)?;
        self.sink.emit(CoreEvent::LibraryUpdated);
        Ok(saved)
    }

    pub fn apply_lyrics_version(
        &self,
        track_id: i64,
        expected_path: &str,
        lrc: &str,
        source: integrations::lyrics::LyricsVersionSource,
    ) -> CoreResult<models::LyricsResult> {
        let result = integrations::lyrics::apply_lyrics_version(
            self.db.as_ref(),
            track_id,
            expected_path,
            lrc,
            source,
        )
        .map_err(map_lyrics_version_error)?;
        self.sink.emit(CoreEvent::LibraryUpdated);
        Ok(result)
    }

    pub fn restore_lyrics_version(
        &self,
        track_id: i64,
        expected_path: &str,
    ) -> CoreResult<Option<models::LyricsResult>> {
        let restored =
            integrations::lyrics::restore_lyrics_version(self.db.as_ref(), track_id, expected_path)
                .map_err(map_lyrics_version_error)?;
        if restored.is_some() {
            self.sink.emit(CoreEvent::LibraryUpdated);
        }
        Ok(restored)
    }

    pub fn restore_lyrics_version_explicit(
        &self,
        track_id: i64,
        expected_path: &str,
        options: integrations::lyrics::RestoreLyricsOptions,
    ) -> CoreResult<Option<integrations::lyrics::RestoredLyricsVersion>> {
        let restored = integrations::lyrics::restore_lyrics_version_explicit(
            self.db.as_ref(),
            track_id,
            expected_path,
            options,
        )
        .map_err(map_lyrics_version_error)?;
        if restored.is_some() {
            self.sink.emit(CoreEvent::LibraryUpdated);
        }
        Ok(restored)
    }

    pub fn previous_lyrics_available(
        &self,
        track_id: i64,
        expected_path: &str,
    ) -> CoreResult<bool> {
        integrations::lyrics::previous_lyrics_available(self.db.as_ref(), track_id, expected_path)
            .map_err(map_lyrics_version_error)
    }

    pub fn restore_lyrics_sidecar_needs_confirmation(
        &self,
        track_id: i64,
        expected_path: &str,
        save_sidecar: bool,
    ) -> CoreResult<bool> {
        integrations::lyrics::restore_lyrics_sidecar_needs_confirmation(
            self.db.as_ref(),
            track_id,
            expected_path,
            save_sidecar,
        )
        .map_err(map_lyrics_version_error)
    }

    pub fn restore_lyrics_sidecar_preflight(
        &self,
        track_id: i64,
        expected_path: &str,
        save_sidecar: bool,
    ) -> CoreResult<integrations::lyrics::RestoreLyricsSidecarPreflight> {
        integrations::lyrics::restore_lyrics_sidecar_preflight(
            self.db.as_ref(),
            track_id,
            expected_path,
            save_sidecar,
        )
        .map_err(map_lyrics_version_error)
    }

    pub fn restore_lyrics_version_confirmed(
        &self,
        track_id: i64,
        expected_path: &str,
        options: integrations::lyrics::RestoreLyricsOptions,
        consent: Option<&integrations::lyrics::RestoreLyricsSidecarConsent>,
    ) -> CoreResult<Option<integrations::lyrics::RestoredLyricsVersion>> {
        let restored = integrations::lyrics::restore_lyrics_version_confirmed(
            self.db.as_ref(),
            track_id,
            expected_path,
            options,
            consent,
        )
        .map_err(|error| match error {
            integrations::lyrics::RestoreLyricsConsentError::Version(error) => {
                map_lyrics_version_error(error)
            }
            other => CoreError::Conflict(other.to_string()),
        })?;
        if restored.is_some() {
            self.sink.emit(CoreEvent::LibraryUpdated);
        }
        Ok(restored)
    }

    pub fn queue_local_lyrics_alignment(
        &self,
        track_id: i64,
        audio_hash: Option<String>,
    ) -> integrations::lyrics::LocalLyricsAlignTicket {
        integrations::lyrics::queue_local_lyrics_alignment(&self.jobs, track_id, audio_hash)
    }

    pub fn run_local_lyrics_alignment(
        &self,
        ticket: &integrations::lyrics::LocalLyricsAlignTicket,
        request: integrations::lyrics::LocalLyricsAlignRequest,
    ) -> Result<models::LyricsResult, String> {
        let app_data = self.paths.app_data.clone();
        self.block_on(integrations::lyrics::run_local_lyrics_alignment(
            &self.jobs,
            ticket,
            &app_data,
            self.db.as_ref(),
            request,
        ))
        .map_err(|error| error.to_string())?
    }

    pub fn run_local_lyrics_generation_proposal(
        &self,
        ticket: &integrations::lyrics::LocalLyricsAlignTicket,
        track: models::Track,
        plan: models::LocalSyncPlan,
        selected_whisper_model: &str,
    ) -> Result<models::LyricsResult, String> {
        let app_data = self.paths.app_data.clone();
        self.block_on(integrations::lyrics::run_local_lyrics_generation_proposal(
            &self.jobs,
            ticket,
            &app_data,
            track,
            plan,
            selected_whisper_model,
        ))
        .map_err(|error| error.to_string())?
    }

    pub fn local_align_status(&self) -> models::LocalAlignStatus {
        #[cfg(target_os = "windows")]
        {
            let settings = self.settings.get();
            integrations::local_align::status(
                &self.paths.app_data,
                settings.local_sync_plan,
                &settings.whisper_model_id,
            )
        }
        #[cfg(not(target_os = "windows"))]
        {
            models::LocalAlignStatus {
                supported: false,
                state: "unavailable".to_string(),
                ..Default::default()
            }
        }
    }

    pub fn selectable_whisper_models(&self) -> Vec<String> {
        #[cfg(target_os = "windows")]
        {
            let plan = self.settings.get().local_sync_plan;
            integrations::local_align::selectable_model_ids(plan)
                .into_iter()
                .map(str::to_owned)
                .collect()
        }
        #[cfg(not(target_os = "windows"))]
        {
            Vec::new()
        }
    }

    pub fn prepare_local_align_runtime(&self) -> Result<models::LocalAlignStatus, String> {
        #[cfg(target_os = "windows")]
        {
            let settings = self.settings.get();
            let app_data = self.paths.app_data.clone();
            let plan = settings.local_sync_plan;
            let selected = settings.whisper_model_id.clone();
            let internet = self.settings.internet().clone();
            let result = self
                .block_on(integrations::with_internet_access(
                    &internet,
                    integrations::local_align::prepare_runtime(&app_data, plan, &selected),
                ))
                .map_err(|error| error.to_string())?;
            result
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = self.local_align_status();
            Err("La generación local de letras solo está disponible en Windows.".to_string())
        }
    }

    pub fn cancel_local_align_runtime_download(&self) -> bool {
        #[cfg(target_os = "windows")]
        {
            integrations::local_align::request_cancel();
            true
        }
        #[cfg(not(target_os = "windows"))]
        {
            false
        }
    }

    pub fn cancel_local_lyrics_alignment(&self, job_id: &str) -> bool {
        integrations::lyrics::cancel_local_lyrics_alignment(&self.jobs, job_id)
    }

    pub fn local_lyrics_alignment_job(&self, job_id: &str) -> Option<jobs::Job> {
        integrations::lyrics::local_lyrics_alignment_job(&self.jobs, job_id)
    }

    pub fn custom_playlists(&self) -> CoreResult<Vec<models::CustomPlaylist>> {
        self.db.get_custom_playlists().map_err(map_playlist_error)
    }

    pub fn create_custom_playlist(&self, name: &str) -> CoreResult<models::CustomPlaylist> {
        let playlist = self
            .db
            .create_custom_playlist(name, &[], None)
            .map_err(map_playlist_error)?;
        self.sink.emit(CoreEvent::LibraryUpdated);
        Ok(playlist)
    }

    pub fn create_custom_playlist_with_paths(
        &self,
        name: &str,
        track_paths: &[String],
    ) -> CoreResult<models::CustomPlaylist> {
        let playlist = self
            .db
            .create_custom_playlist(name, track_paths, None)
            .map_err(map_playlist_error)?;
        self.sink.emit(CoreEvent::LibraryUpdated);
        Ok(playlist)
    }

    pub fn rename_custom_playlist(
        &self,
        path: &str,
        name: &str,
    ) -> CoreResult<models::CustomPlaylist> {
        let playlist = self
            .db
            .rename_custom_playlist(path, name)
            .map_err(map_playlist_error)?;
        self.sink.emit(CoreEvent::LibraryUpdated);
        Ok(playlist)
    }

    pub fn delete_custom_playlist(&self, path: &str) -> CoreResult<()> {
        self.db
            .delete_custom_playlist(path)
            .map_err(map_playlist_error)?;
        self.sink.emit(CoreEvent::LibraryUpdated);
        Ok(())
    }

    pub fn add_custom_playlist_track(&self, path: &str, track_path: &str) -> CoreResult<bool> {
        let added = self
            .db
            .add_custom_playlist_track(path, track_path)
            .map_err(map_playlist_error)?;
        if added {
            self.sink.emit(CoreEvent::LibraryUpdated);
        }
        Ok(added)
    }

    pub fn remove_custom_playlist_occurrence(
        &self,
        path: &str,
        occurrence: usize,
    ) -> CoreResult<()> {
        self.db
            .remove_custom_playlist_occurrence(path, occurrence)
            .map_err(map_playlist_error)?;
        self.sink.emit(CoreEvent::LibraryUpdated);
        Ok(())
    }

    pub fn move_custom_playlist_occurrence(
        &self,
        path: &str,
        occurrence: usize,
        direction: db::playlists::PlaylistMoveDirection,
    ) -> CoreResult<bool> {
        let moved = self
            .db
            .move_custom_playlist_occurrence(path, occurrence, direction)
            .map_err(map_playlist_error)?;
        if moved {
            self.sink.emit(CoreEvent::LibraryUpdated);
        }
        Ok(moved)
    }

    pub fn playlist_entries(&self, path: &str) -> CoreResult<Vec<String>> {
        self.db
            .get_playlist_entries(path)
            .map_err(map_playlist_error)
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

    pub fn sync_server_status(&self) -> SyncServerInfo {
        self.sync
            .try_server_status()
            .or_else(|| {
                self.has_runtime()
                    .then(|| self.block_on(self.sync.server_status()).ok())
                    .flatten()
            })
            .unwrap_or_default()
    }

    /// Reads the configured release endpoint without downloading any asset.
    pub fn check_for_updates(
        &self,
        endpoint: &str,
        current_version: &str,
    ) -> CoreResult<models::UpdateInfo> {
        if !self.settings.get().internet_enabled {
            return Err(CoreError::InvalidArgument(
                "El acceso a Internet está desactivado.".into(),
            ));
        }
        let runtime = self.ensure_runtime()?;
        runtime
            .block_on(update_check::fetch_update_info(endpoint, current_version))
            .map_err(CoreError::Internal)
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

    #[test]
    fn core_resolve_lyrics_reads_local_sidecar_through_shared_policy() {
        let paths = isolated_paths("core-lyrics");
        let music = paths.app_data.join("music");
        std::fs::create_dir_all(&music).unwrap();
        let audio_path = music.join("song.flac");
        std::fs::write(&audio_path, b"fixture").unwrap();
        std::fs::write(
            music.join("song.lrc"),
            "[00:01.00]Primero\n[00:04.00]Segundo\n",
        )
        .unwrap();
        let core =
            CiaccoCore::boot_desktop(paths.clone(), silent_config(false), Arc::new(NullEventSink))
                .unwrap();
        let track = models::Track {
            id: 7,
            path: audio_path.to_string_lossy().into_owned(),
            title: "Canción".into(),
            artists: vec!["Artista".into()],
            duration_ms: 8_000,
            ..models::Track::default()
        };
        let resolution = core.resolve_lyrics(&track, integrations::lyrics::LyricsIntent::Playback);
        match resolution {
            integrations::lyrics::LyricsResolution::Synced { lyrics, .. } => {
                assert_eq!(lyrics.source, models::LyricsSource::Lrc);
                assert_eq!(lyrics.lines.len(), 2);
                assert_eq!(lyrics.lines[0].time_ms, 1_000);
                assert_eq!(lyrics.lines[1].time_ms, 4_000);
            }
            other => panic!("se esperaba letra local sincronizada, llegó {other:?}"),
        }
        core.shutdown();
        drop(core);
        let _ = std::fs::remove_dir_all(paths.app_data);
    }

    #[test]
    fn core_settings_patch_preserves_absent_fields_rejects_invalid_and_reloads() {
        let paths = isolated_paths("core-settings-patch");
        let core =
            CiaccoCore::boot_desktop(paths.clone(), silent_config(false), Arc::new(NullEventSink))
                .unwrap();
        let initial = core.settings.get();
        let capabilities = settings::SettingsCapabilities::default();
        let applied = core
            .apply_settings_patch(
                SettingsPatch {
                    theme: Some("light".into()),
                    ..Default::default()
                },
                &capabilities,
            )
            .unwrap();
        assert_eq!(applied.settings.theme, "light");
        assert_eq!(applied.settings.volume, initial.volume);

        let rejected = core
            .apply_settings_patch(
                SettingsPatch {
                    volume: Some(2.0),
                    ..Default::default()
                },
                &capabilities,
            )
            .expect_err("volumen fuera de rango debe rechazarse");
        assert!(matches!(rejected, CoreError::InvalidArgument(_)));
        assert_eq!(core.settings.get().theme, "light");
        assert_eq!(core.settings.get().volume, initial.volume);
        core.shutdown();
        drop(core);

        let reopened =
            CiaccoCore::boot_desktop(paths.clone(), silent_config(false), Arc::new(NullEventSink))
                .unwrap();
        assert_eq!(reopened.settings.get().theme, "light");
        assert_eq!(reopened.settings.get().volume, initial.volume);
        reopened.shutdown();
        drop(reopened);
        let _ = std::fs::remove_dir_all(paths.app_data);
    }

    #[test]
    fn core_playlist_management_rejects_invalid_names_and_outside_paths() {
        let paths = isolated_paths("core-playlists");
        let core =
            CiaccoCore::boot_desktop(paths.clone(), silent_config(false), Arc::new(NullEventSink))
                .unwrap();
        assert!(matches!(
            core.create_custom_playlist("   "),
            Err(CoreError::InvalidArgument(_))
        ));
        assert!(core.custom_playlists().unwrap().is_empty());

        let created = core.create_custom_playlist("Mi lista").unwrap();
        assert_eq!(created.name, "Mi lista");
        assert_eq!(core.custom_playlists().unwrap().len(), 1);
        let renamed = core
            .rename_custom_playlist(&created.path, "Otra lista")
            .unwrap();
        assert_eq!(renamed.name, "Otra lista");
        assert!(core.playlist_entries(&renamed.path).unwrap().is_empty());

        let outside = paths.app_data.join("outside.m3u8");
        std::fs::write(&outside, "#EXTM3U\nC:\\fuera.mp3\n").unwrap();
        assert!(matches!(
            core.playlist_entries(&outside.to_string_lossy()),
            Err(CoreError::InvalidArgument(_))
        ));
        core.delete_custom_playlist(&renamed.path).unwrap();
        assert!(core.custom_playlists().unwrap().is_empty());
        core.shutdown();
        drop(core);
        let _ = std::fs::remove_dir_all(paths.app_data);
    }

    #[test]
    fn core_create_custom_playlist_with_paths_preserves_order_and_duplicates() {
        struct LibraryEventCounter(std::sync::atomic::AtomicUsize);
        impl EventSink for LibraryEventCounter {
            fn emit(&self, event: CoreEvent) {
                if matches!(event, CoreEvent::LibraryUpdated) {
                    self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                }
            }
        }

        let paths = isolated_paths("core-playlists-import");
        let sink = Arc::new(LibraryEventCounter(std::sync::atomic::AtomicUsize::new(0)));
        let core =
            CiaccoCore::boot_desktop(paths.clone(), silent_config(false), sink.clone()).unwrap();
        let events_before = sink.0.load(std::sync::atomic::Ordering::SeqCst);
        let first = paths
            .app_data
            .join("primera.flac")
            .to_string_lossy()
            .into_owned();
        let second = paths
            .app_data
            .join("segunda.mp3")
            .to_string_lossy()
            .into_owned();
        let track_paths = vec![first.clone(), second, first];

        let created = core
            .create_custom_playlist_with_paths("Lista importada", &track_paths)
            .unwrap();
        assert_eq!(created.name, "Lista importada");
        assert_eq!(created.track_paths, track_paths);
        let listed = core.custom_playlists().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].path, created.path);
        assert_eq!(listed[0].track_paths, track_paths);
        assert_eq!(core.playlist_entries(&created.path).unwrap(), track_paths);
        assert_eq!(
            sink.0.load(std::sync::atomic::Ordering::SeqCst),
            events_before + 1
        );

        assert!(matches!(
            core.create_custom_playlist_with_paths("", &track_paths),
            Err(CoreError::InvalidArgument(_))
        ));
        let after_error = core.custom_playlists().unwrap();
        assert_eq!(after_error.len(), 1);
        assert_eq!(after_error[0].path, created.path);
        assert_eq!(
            sink.0.load(std::sync::atomic::Ordering::SeqCst),
            events_before + 1
        );
        core.shutdown();
        drop(core);
        let _ = std::fs::remove_dir_all(paths.app_data);
    }

    #[test]
    fn core_library_folder_scan_reports_terminal_job_and_removes_folder() {
        let paths = isolated_paths("core-library-scan");
        let music = paths.app_data.join("music");
        std::fs::create_dir_all(&music).unwrap();
        let core =
            CiaccoCore::boot_desktop(paths.clone(), silent_config(false), Arc::new(NullEventSink))
                .unwrap();
        let folder = core.add_library_folder(&music.to_string_lossy()).unwrap();
        assert_eq!(core.library_folders().unwrap().len(), 1);
        let job_id = core.start_library_scan(false).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let state = loop {
            let job = core.jobs.get(&job_id).expect("scan job");
            if job.state.is_terminal() {
                break job.state;
            }
            assert!(std::time::Instant::now() < deadline, "scan did not finish");
            std::thread::sleep(std::time::Duration::from_millis(10));
        };
        assert_eq!(state, jobs::JobState::Done);
        core.remove_library_folder(folder.id).unwrap();
        assert!(core.library_folders().unwrap().is_empty());
        core.shutdown();
        drop(core);
        let _ = std::fs::remove_dir_all(paths.app_data);
    }
}
