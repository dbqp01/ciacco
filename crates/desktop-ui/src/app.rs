use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use ciacco_core::contracts::{
    AppPaths, CoreBootConfig, CoreEvent, EventSink, LoopMode, PlayerCommand, PlayerSnapshot,
    QueueItem, SettingsPatch,
};
use ciacco_core::integrations::lyrics::{
    LyricsIntent, LyricsRequestToken, LyricsRequestTracker, LyricsResolution, LyricsRestriction,
    LyricsTrackIdentity, RestoreLyricsSidecarConsent,
};
use ciacco_core::jobs::{Job, JobState};
use ciacco_core::models::{
    AccentPalette, AppSettings, AudioMeters, BloomIntensity, LyricsLine, LyricsResult,
    PlaybackProgress, SyncServerInfo, Track, UpdateInfo,
};
use ciacco_core::plugins::{
    PluginAuthStatus, PluginHomeFeed, PluginSearchItem, PluginSearchResult, PluginTrack,
    RegistryRefresh,
};
use ciacco_core::CiaccoCore;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};
use winit::window::{CursorIcon, ResizeDirection, Window, WindowId};

use crate::clipboard::UiClipboard;
use crate::gfx::{EffectKind, EffectUniforms, Renderer, MAX_ORBS};
use crate::layout::{Rect, ShellLayout, MIN_HEIGHT, MIN_WIDTH};
use crate::lyrics_editor::{
    Clipboard, EditorKey, EditorModifiers, EditorRequest, LyricsEditor, Motion,
};
use crate::state::{
    LibraryData, PendingPluginInstall, PlaylistDialogFocus, PlaylistDialogKind, PluginBrowserRetry,
    PluginBrowserState, PluginBrowserTab, PluginCatalogueReport, PluginDetailKind,
    PluginDetailState, PluginDownloadState, PluginDownloadStatus, PluginSearchKind, Route,
    TrackRow, UiState,
};
use crate::synesthesia::{
    EffectFrame, EffectMode, MeterInput, OrbKind, Palette, Synesthesia, Tuning, VisualConfig,
};
use crate::theme::{parse_hex_color, Color, Theme};
use crate::views::{
    self, artist_detail, collection, home, now_playing, queue, search, settings, sidebar,
    ControlId, EffectLayer, ScrollState, ViewModel,
};

const COVER_BUDGET_BYTES: u64 = 32 * 1024 * 1024;
const EFFECT_INTERVAL_IMMERSIVE_MS: u64 = 22;
const EFFECT_INTERVAL_SHELL_MS: u64 = 33;
const MAX_SEARCH_CHARS: usize = 160;
const HEX_COLOR_ERROR: &str = "Color hexadecimal inválido. Usa el formato #RRGGBB.";
const UPDATE_ENDPOINT_ENV: &str = "CIACCO_UI_UPDATE_ENDPOINT";

type EffectContext = (EffectKind, bool, bool, i64, bool, bool);

#[derive(Clone, Debug)]
struct Args {
    profile: Option<PathBuf>,
    playlists: Option<PathBuf>,
    width: f64,
    height: f64,
    no_audio: bool,
    smoke_ms: Option<u64>,
}

impl Args {
    fn parse() -> Result<Self, String> {
        let mut args = Self {
            profile: None,
            playlists: None,
            width: 1280.0,
            height: 800.0,
            no_audio: false,
            smoke_ms: None,
        };
        let mut iter = std::env::args().skip(1);
        while let Some(arg) = iter.next() {
            match arg.as_str() {
                "--profile" => {
                    args.profile = Some(PathBuf::from(
                        iter.next().ok_or("--profile requiere una ruta")?,
                    ));
                }
                "--playlists" => {
                    args.playlists = Some(PathBuf::from(
                        iter.next().ok_or("--playlists requiere una ruta")?,
                    ));
                }
                "--width" => {
                    args.width = iter
                        .next()
                        .ok_or("--width requiere un número")?
                        .parse()
                        .map_err(|_| "--width inválido".to_string())?;
                }
                "--height" => {
                    args.height = iter
                        .next()
                        .ok_or("--height requiere un número")?
                        .parse()
                        .map_err(|_| "--height inválido".to_string())?;
                }
                "--no-audio" => args.no_audio = true,
                "--smoke-ms" => {
                    args.smoke_ms = Some(
                        iter.next()
                            .ok_or("--smoke-ms requiere milisegundos")?
                            .parse()
                            .map_err(|_| "--smoke-ms inválido".to_string())?,
                    );
                }
                "-h" | "--help" => {
                    return Err(
                        "uso: ciacco-desktop-rs [--profile DIR] [--playlists DIR] [--width N] [--height N] [--no-audio] [--smoke-ms N]"
                            .into(),
                    );
                }
                other => return Err(format!("argumento desconocido: {other}")),
            }
        }
        if !args.width.is_finite()
            || !args.height.is_finite()
            || args.width < f64::from(MIN_WIDTH)
            || args.height < f64::from(MIN_HEIGHT)
            || args.width > 7680.0
            || args.height > 4320.0
        {
            return Err("dimensiones fuera de rango".into());
        }
        Ok(args)
    }
}

type LibraryLoaderResult = (
    Vec<TrackRow>,
    Vec<ciacco_core::models::Playlist>,
    Vec<ciacco_core::models::CustomPlaylist>,
    Vec<ciacco_core::plugins::PluginInfo>,
    Vec<ciacco_core::models::Folder>,
    Option<String>,
);

struct PluginDetailPayload {
    title: String,
    subtitle: String,
    items: Vec<PluginSearchItem>,
    next_page: Option<u32>,
    partial: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PluginBrowserImportKind {
    Playlists,
    Likes,
    Subscriptions,
}

enum UserEvent {
    Core(CoreEvent),
    LibraryLoaded {
        generation: u64,
        rows: Vec<TrackRow>,
        playlists: Vec<ciacco_core::models::Playlist>,
        custom_playlists: Vec<ciacco_core::models::CustomPlaylist>,
        plugins: Vec<ciacco_core::plugins::PluginInfo>,
        folders: Vec<ciacco_core::models::Folder>,
        plugin_error: Option<String>,
        error: Option<String>,
    },
    LyricsResolved {
        generation: u64,
        resolution: LyricsResolution,
    },
    LyricsAligned {
        job_id: String,
        track_id: i64,
        track_path: String,
        proposal: bool,
        result: Result<LyricsResult, String>,
    },
    LocalAlignPrepared {
        result: Result<ciacco_core::models::LocalAlignStatus, String>,
    },
    PluginCatalogueLoaded {
        result: Result<ciacco_core::plugins::RegistryCatalogue, String>,
    },
    PluginOperationFinished {
        plugin_id: String,
        action: String,
        result: Box<Result<ciacco_core::plugins::PluginInfo, String>>,
    },
    PluginUninstallFinished {
        plugin_id: String,
        result: Result<(), String>,
    },
    PluginPreviewReady {
        generation: u64,
        result: Result<PendingPluginInstall, String>,
    },
    PluginBrowserHome {
        generation: u64,
        plugin_id: String,
        result: Result<PluginHomeFeed, String>,
    },
    PluginBrowserSearch {
        generation: u64,
        plugin_id: String,
        kind: crate::state::PluginSearchKind,
        page: u32,
        append: bool,
        result: Result<PluginSearchResult, String>,
    },
    PluginBrowserDetail {
        generation: u64,
        plugin_id: String,
        request: u64,
        page: u32,
        append: bool,
        result: Result<PluginDetailPayload, String>,
    },
    PluginBrowserDownload {
        request: u64,
        plugin_id: String,
        result: Result<String, String>,
        reload_library: bool,
    },
    PluginBrowserAuth {
        generation: u64,
        request: u64,
        plugin_id: String,
        background: bool,
        action: &'static str,
        result: Result<PluginAuthStatus, String>,
    },
    PluginBrowserTask {
        generation: u64,
        plugin_id: String,
        kind: &'static str,
        result: Result<String, String>,
        reload_library: bool,
    },
    PluginBrowserPlayed {
        generation: u64,
        plugin_id: String,
        result: Result<(), String>,
    },
    UpdateCheckFinished {
        generation: u64,
        manual: bool,
        result: Result<UpdateInfo, String>,
    },
    SyncServerFinished {
        generation: u64,
        enabled: bool,
        manual: bool,
        result: Result<SyncServerInfo, String>,
    },
    CoverReady {
        key: String,
        path: String,
        size: u32,
        rgba: Vec<u8>,
        palette: Option<AccentPalette>,
        effect_palettes: Option<(Palette, Palette)>,
    },
    CoverFailed {
        key: String,
        error: String,
    },
}

struct LyricsJob {
    generation: u64,
    track: Track,
    intent: LyricsIntent,
}

struct UiEventBus {
    proxy: EventLoopProxy<UserEvent>,
    _events: AtomicU64,
}

impl EventSink for UiEventBus {
    fn emit(&self, event: CoreEvent) {
        self._events.fetch_add(1, Ordering::Relaxed);
        let _ = self.proxy.send_event(UserEvent::Core(event));
    }
}

struct CoverRequest {
    key: String,
    path: String,
    size: u32,
}

type CoverWorkerPayload = (Vec<u8>, Option<AccentPalette>, Option<(Palette, Palette)>);

struct CoverState {
    id: u64,
    bytes: u64,
    loaded: bool,
    failed: bool,
}

#[derive(Clone, Copy, Debug)]
struct KeyboardFocus {
    control: ControlId,
    point: (f32, f32),
    rect: Rect,
    zone: u8,
    order: (f32, f32),
}

#[derive(Clone, PartialEq, Eq)]
struct OverlayKey {
    route: Route,
    search_open: bool,
    now_playing_open: bool,
    queue_open: bool,
    queue_save_open: bool,
    playlist_dialog: bool,
    plugin_consent: bool,
    plugin_browser: bool,
    plugin_browser_detail: Option<(&'static str, String)>,
    plugin_install_url: bool,
    lyrics_editor: bool,
    sleep_anchor: bool,
    settings_colors_open: bool,
    settings_section: usize,
    settings_hex_focus: Option<usize>,
}

struct App {
    args: Args,
    core: Arc<CiaccoCore>,
    proxy: EventLoopProxy<UserEvent>,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    ui: UiState,
    library: LibraryData,
    custom_playlists: Vec<ciacco_core::models::CustomPlaylist>,
    managed_playlist_tracks: Vec<collection::ManagedPlaylistTrack>,
    managed_playlist_candidates: Vec<collection::ManagedPlaylistCandidate>,
    managed_playlist_notice: Option<String>,
    pending_managed_playlist_path: Option<String>,
    plugins: Vec<ciacco_core::plugins::PluginInfo>,
    bundled_plugins: Vec<ciacco_core::plugins::PluginManifest>,
    plugin_catalogue: Vec<ciacco_core::plugins::RegistryEntry>,
    plugin_catalogue_thread: Option<JoinHandle<()>>,
    plugin_operation_thread: Option<JoinHandle<()>>,
    plugin_preview_thread: Option<JoinHandle<()>>,
    plugin_preview_generation: u64,
    plugin_busy: Option<String>,
    plugin_resume_checked: bool,
    plugin_resume_queue: VecDeque<String>,
    plugin_browser_generation: u64,
    plugin_auth_request: u64,
    plugin_detail_request: u64,
    plugin_browser_thread: Option<JoinHandle<()>>,
    plugin_auth_poll_thread: Option<JoinHandle<()>>,
    plugin_auth_poll_at: Option<Instant>,
    plugin_download_request: u64,
    plugin_download_thread: Option<JoinHandle<()>>,
    plugin_download_poll_at: Option<Instant>,
    plugin_download_cancel_pending: bool,
    plugin_download_known_jobs: Vec<String>,
    plugin_download_orphan_until: Option<Instant>,
    sync_operation_generation: u64,
    sync_operation_thread: Option<JoinHandle<()>>,
    update_check_generation: u64,
    update_check_thread: Option<JoinHandle<()>>,
    startup_operations_started: bool,
    loading: bool,
    library_generation: u64,
    library_thread: Option<JoinHandle<()>>,
    lyrics_tx: Option<Sender<LyricsJob>>,
    lyrics_thread: Option<JoinHandle<()>>,
    lyrics_tracker: LyricsRequestTracker,
    lyrics_pending_token: Option<LyricsRequestToken>,
    lyrics_last_request: Option<(LyricsTrackIdentity, LyricsIntent)>,
    lyrics_editor: Option<LyricsEditor>,
    lyrics_editor_drag_anchor: Option<usize>,
    clipboard: UiClipboard,
    lyrics_restore_consent: Option<RestoreLyricsSidecarConsent>,
    restored_lyrics_override: Option<(LyricsTrackIdentity, LyricsResult)>,
    lyrics_resolution: Option<LyricsResolution>,
    lyrics_policy: (bool, bool, bool),
    lyrics_align_thread: Option<JoinHandle<()>>,
    lyrics_align_job: Option<String>,
    local_align_status: ciacco_core::models::LocalAlignStatus,
    local_align_preparing: bool,
    local_align_preparing_thread: Option<JoinHandle<()>>,
    local_align_error: Option<String>,
    last_local_align_poll: Instant,
    library_scan_job: Option<String>,
    output_devices: Vec<String>,
    notice: Option<(String, Instant)>,
    player: PlayerSnapshot,
    queue: Vec<QueueItem>,
    progress: PlaybackProgress,
    settings: AppSettings,
    theme: Theme,
    palettes: HashMap<String, Option<AccentPalette>>,
    effect_palettes: HashMap<String, (Palette, Palette)>,
    covers: HashMap<String, CoverState>,
    cover_order: VecDeque<String>,
    cover_tx: Option<Sender<CoverRequest>>,
    cover_thread: Option<JoinHandle<()>>,
    current_cover_path: Option<String>,
    current_disliked: bool,
    scroll: ScrollState,
    artist_grid_scroll: f32,
    hover: Option<ControlId>,
    keyboard_focus: Option<KeyboardFocus>,
    focus_candidates_cache: Option<(u64, Vec<KeyboardFocus>)>,
    quiet_progress: f32,
    quiet_target: f32,
    quiet_transition: Option<(Instant, f32, f32, Duration)>,
    quiet_rest_deadline: Option<Instant>,
    cursor: (f32, f32),
    search_focused: bool,
    now_tab: usize,
    synesthesia: Option<Synesthesia>,
    effect_context: Option<EffectContext>,
    effect_rendered_size: Option<(EffectKind, u32, u32)>,
    effect_clock_base: Option<Instant>,
    effect_next_tick: Option<Instant>,
    settings_preview_started: Option<Instant>,
    effect_dirty: bool,
    dragging_seek: Option<Rect>,
    dragging_volume: Option<Rect>,
    volume_before_mute: f32,
    modifiers: ModifiersState,
    occluded: bool,
    refresh_hz: u32,
    next_frame: Instant,
    sync_info_poll_at: Option<Instant>,
    smoke_deadline: Option<Instant>,
    last_titlebar_click: Option<Instant>,
    cleaned: bool,
}

pub fn run() -> Result<(), String> {
    let args = Args::parse()?;
    let event_loop = EventLoop::<UserEvent>::with_user_event()
        .build()
        .map_err(|error| format!("EventLoop: {error}"))?;
    let proxy = event_loop.create_proxy();
    let sink = Arc::new(UiEventBus {
        proxy: proxy.clone(),
        _events: AtomicU64::new(0),
    });

    let root = args
        .profile
        .clone()
        .unwrap_or_else(ciacco_core::db::default_app_data_dir);
    let playlists = args
        .playlists
        .clone()
        .unwrap_or_else(|| root.join("Playlists"));
    let paths = AppPaths::from_root(root, playlists);
    let config = CoreBootConfig {
        enable_audio: !args.no_audio,
        enable_agent_api: false,
        enable_sync: false,
    };
    let sink_dyn: Arc<dyn EventSink> = sink.clone();
    let core = CiaccoCore::boot_desktop(paths, config, sink_dyn)
        .map_err(|error| format!("boot_desktop: {error}"))?;
    let mut app = App::new(args, core, proxy)?;
    let result = event_loop
        .run_app(&mut app)
        .map_err(|error| format!("run_app: {error}"));
    app.cleanup();
    result
}

impl App {
    fn new(
        args: Args,
        core: Arc<CiaccoCore>,
        proxy: EventLoopProxy<UserEvent>,
    ) -> Result<Self, String> {
        let (cover_tx, cover_rx) = mpsc::channel::<CoverRequest>();
        let cover_proxy = proxy.clone();
        let cover_thread = thread::Builder::new()
            .name("ciacco-ui-covers".into())
            .spawn(move || cover_worker(cover_rx, cover_proxy))
            .map_err(|error| format!("worker de portadas: {error}"))?;
        let (lyrics_tx, lyrics_rx) = mpsc::channel::<LyricsJob>();
        let lyrics_core = Arc::clone(&core);
        let lyrics_proxy = proxy.clone();
        let lyrics_thread = thread::Builder::new()
            .name("ciacco-ui-lyrics".into())
            .spawn(move || lyrics_worker(lyrics_rx, lyrics_core, lyrics_proxy))
            .map_err(|error| format!("worker de letras: {error}"))?;
        let player = core.snapshot();
        let progress = core
            .audio
            .get_progress()
            .unwrap_or_else(|_| empty_progress());
        let queue = core.player.queue();
        let settings = core.settings.get();
        let theme = build_theme(&settings, None, None);
        let library_folder_count = core
            .library_folders()
            .map(|folders| folders.len())
            .unwrap_or(0);
        let volume_before_mute = if player.volume > 0.001 {
            player.volume
        } else {
            1.0
        };
        let now = Instant::now();
        let smoke_deadline = args
            .smoke_ms
            .map(|milliseconds| now + Duration::from_millis(milliseconds));
        let local_align_status = core.local_align_status();
        let bundled_plugins = core.bundled_plugin_catalog().unwrap_or_default();
        let sync_port_draft = settings.sync_port.to_string();
        Ok(Self {
            args,
            core,
            proxy,
            window: None,
            renderer: None,
            ui: UiState {
                library_folder_count,
                sync_port_draft,
                ..UiState::default()
            },
            library: LibraryData::default(),
            custom_playlists: Vec::new(),
            managed_playlist_tracks: Vec::new(),
            managed_playlist_candidates: Vec::new(),
            managed_playlist_notice: None,
            pending_managed_playlist_path: None,
            plugins: Vec::new(),
            bundled_plugins,
            plugin_catalogue: Vec::new(),
            plugin_catalogue_thread: None,
            plugin_operation_thread: None,
            plugin_preview_thread: None,
            plugin_preview_generation: 0,
            plugin_busy: None,
            plugin_resume_checked: false,
            plugin_resume_queue: VecDeque::new(),
            plugin_browser_generation: 0,
            plugin_auth_request: 0,
            plugin_detail_request: 0,
            plugin_browser_thread: None,
            plugin_auth_poll_thread: None,
            plugin_auth_poll_at: None,
            plugin_download_request: 0,
            plugin_download_thread: None,
            plugin_download_poll_at: None,
            plugin_download_cancel_pending: false,
            plugin_download_known_jobs: Vec::new(),
            plugin_download_orphan_until: None,
            sync_operation_generation: 0,
            sync_operation_thread: None,
            update_check_generation: 0,
            update_check_thread: None,
            startup_operations_started: false,
            loading: false,
            library_generation: 0,
            library_thread: None,
            lyrics_tx: Some(lyrics_tx),
            lyrics_thread: Some(lyrics_thread),
            lyrics_tracker: LyricsRequestTracker::default(),
            lyrics_pending_token: None,
            lyrics_last_request: None,
            lyrics_editor: None,
            lyrics_editor_drag_anchor: None,
            clipboard: UiClipboard::from_env(),
            lyrics_restore_consent: None,
            restored_lyrics_override: None,
            lyrics_resolution: None,
            lyrics_policy: lyrics_policy_key(&settings),
            lyrics_align_thread: None,
            lyrics_align_job: None,
            local_align_status,
            local_align_preparing: false,
            local_align_preparing_thread: None,
            local_align_error: None,
            last_local_align_poll: now,
            library_scan_job: None,
            output_devices: Vec::new(),
            notice: None,
            player,
            queue,
            progress,
            settings,
            theme,
            palettes: HashMap::new(),
            effect_palettes: HashMap::new(),
            covers: HashMap::new(),
            cover_order: VecDeque::new(),
            cover_tx: Some(cover_tx),
            cover_thread: Some(cover_thread),
            current_cover_path: None,
            current_disliked: false,
            scroll: ScrollState::default(),
            artist_grid_scroll: 0.0,
            hover: None,
            keyboard_focus: None,
            focus_candidates_cache: None,
            quiet_progress: 0.0,
            quiet_target: 0.0,
            quiet_transition: None,
            quiet_rest_deadline: None,
            cursor: (-1.0, -1.0),
            search_focused: false,
            now_tab: 0,
            synesthesia: None,
            effect_context: None,
            effect_rendered_size: None,
            effect_clock_base: None,
            effect_next_tick: None,
            settings_preview_started: None,
            effect_dirty: false,
            dragging_seek: None,
            dragging_volume: None,
            volume_before_mute,
            modifiers: ModifiersState::empty(),
            occluded: false,
            refresh_hz: 60,
            next_frame: now,
            sync_info_poll_at: None,
            smoke_deadline,
            last_titlebar_click: None,
            cleaned: false,
        })
    }

    fn rebuild_theme(&mut self) {
        let accent = if self.settings.follow_album_cover_color {
            self.current_cover_path
                .as_deref()
                .and_then(|path| self.palettes.get(path))
                .and_then(|palette| palette.as_ref())
                .and_then(|palette| parse_hex_color(&palette.accent))
                .or_else(|| parse_hex_color(&self.settings.fallback_accent_color))
        } else {
            parse_hex_color(&self.settings.accent_color)
        };
        self.theme = build_theme(
            &self.settings,
            accent,
            self.window.as_ref().and_then(|w| w.theme()),
        );
        self.bump_visual();
        self.effect_context = None;
        self.effect_dirty = true;
    }

    fn bump_visual(&mut self) {
        self.ui.visual_revision = self.ui.visual_revision.wrapping_add(1);
    }

    fn logical_size(&self) -> (f32, f32) {
        let Some(window) = &self.window else {
            return (self.args.width as f32, self.args.height as f32);
        };
        let scale = window.scale_factor() as f32;
        let size = window.inner_size();
        (
            (size.width as f32 / scale).max(1.0),
            (size.height as f32 / scale).max(1.0),
        )
    }

    fn current_layout(&self) -> ShellLayout {
        let (width, height) = self.logical_size();
        ShellLayout::compute(width, height, self.ui.queue_open, self.ui.now_playing_open)
    }

    fn redraw(&self) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    fn ui_suspended(&self) -> bool {
        self.occluded
            || self
                .window
                .as_ref()
                .and_then(|window| window.is_minimized())
                .unwrap_or(false)
    }

    fn animation_period(&self) -> Option<Duration> {
        if self.settings_preview_started.is_some() && self.theme.motion && !self.ui_suspended() {
            return Some(Duration::from_millis(EFFECT_INTERVAL_IMMERSIVE_MS));
        }
        let playing = self.player.playing || self.progress.is_playing;
        let karaoke_visible = self.ui.now_playing_open
            && self.now_tab == 0
            && !self.ui.search_open
            && !self.ui.lyrics_editor_open
            && self.synced_lyrics_result().is_some();
        animation_wake_period(
            playing,
            self.ui_suspended(),
            self.ui.now_playing_open,
            self.quiet_transition.is_some(),
            self.dragging_seek.is_some() || self.dragging_volume.is_some(),
            self.theme.motion,
            karaoke_visible,
            self.refresh_hz,
        )
    }

    fn set_notice(&mut self, message: impl Into<String>) {
        self.notice = Some((message.into(), Instant::now() + Duration::from_secs(6)));
        self.redraw();
    }

    fn start_deferred_operations(&mut self) {
        if self.startup_operations_started {
            return;
        }
        self.startup_operations_started = true;
        if self.settings.sync_enabled {
            self.request_sync_server(true, false);
        } else {
            let status = self.core.sync_server_status();
            self.ui.sync_server_running = status.running;
            self.ui.sync_server_info = status.running.then(|| status.clone());
            self.ui.sync_server_status = Some(if status.running {
                sync_server_summary(&status)
            } else {
                "Desactivada".to_owned()
            });
        }
        self.schedule_automatic_update_check();
    }

    fn sync_info_polling_active(&self) -> bool {
        sync_info_polling_needed(
            self.ui.route,
            self.ui.settings_section,
            self.ui_suspended(),
            self.ui.sync_server_busy,
            self.settings.sync_enabled,
            self.ui.sync_server_running,
            self.ui
                .sync_server_info
                .as_ref()
                .is_some_and(|info| info.running),
        )
    }

    fn poll_sync_server_info(&mut self, now: Instant) -> Option<Instant> {
        if !self.sync_info_polling_active() {
            self.sync_info_poll_at = None;
            return None;
        }
        if let Some(deadline) = self.sync_info_poll_at {
            if now < deadline {
                return Some(deadline);
            }
        }
        let layout = self.current_layout();
        let status = self.core.sync_server_status();
        let next_info = status.running.then(|| status.clone());
        let next_summary = Some(if status.running {
            sync_server_summary(&status)
        } else {
            "Desactivada".to_owned()
        });
        let changed = self.ui.sync_server_running != status.running
            || self.ui.sync_server_info != next_info
            || self.ui.sync_server_status != next_summary;
        if changed {
            self.ui.sync_server_running = status.running;
            self.ui.sync_server_status = next_summary;
            self.ui.sync_server_info = next_info;
            if !status.running {
                self.ui.sync_pairing_visible = false;
            }
            self.refresh_scroll_limits(layout);
            self.redraw();
        }
        if !self.sync_info_polling_active() {
            self.sync_info_poll_at = None;
            return None;
        }
        let deadline = now + SYNC_INFO_POLL_INTERVAL;
        self.sync_info_poll_at = Some(deadline);
        Some(deadline)
    }

    fn schedule_automatic_update_check(&mut self) {
        if !self.settings.internet_enabled {
            self.ui.update_available_version = None;
            self.ui.update_release_notes = None;
            self.ui.update_release_url = None;
            self.ui.update_check_error = None;
            self.ui.update_check_status = Some("Bloqueada: Internet desactivado".into());
        } else if !self.settings.auto_check_updates {
            self.ui.update_available_version = None;
            self.ui.update_release_notes = None;
            self.ui.update_release_url = None;
            self.ui.update_check_error = None;
            self.ui.update_check_status = Some("Desactivada".into());
        } else if self.args.smoke_ms.is_some() && !Self::has_update_endpoint_override() {
            self.ui.update_available_version = None;
            self.ui.update_release_notes = None;
            self.ui.update_release_url = None;
            self.ui.update_check_error = None;
            self.ui.update_check_status = Some("Omitida en smoke sin endpoint local".into());
        } else {
            self.start_update_check(false);
        }
    }

    fn has_update_endpoint_override() -> bool {
        std::env::var(UPDATE_ENDPOINT_ENV)
            .ok()
            .is_some_and(|value| !value.trim().is_empty())
    }

    fn invalidate_update_check(&mut self) {
        self.update_check_generation = self.update_check_generation.wrapping_add(1);
        self.ui.update_check_busy = false;
        self.ui.update_check_error = None;
        self.ui.update_check_status = Some("Bloqueada: Internet desactivado".into());
        self.ui.update_available_version = None;
        self.ui.update_release_notes = None;
        self.ui.update_release_url = None;
    }

    fn toggle_sync_server(&mut self) {
        let enabled = !self.settings.sync_enabled;
        self.request_sync_server(enabled, true);
    }

    fn request_sync_server(&mut self, enabled: bool, manual: bool) {
        if self.ui.sync_server_busy.is_some() {
            if manual {
                self.set_settings_error(
                    "Ya hay una operación de sincronización LAN en curso.",
                    None,
                );
                self.redraw();
            }
            return;
        }
        self.sync_operation_generation = self.sync_operation_generation.wrapping_add(1);
        let generation = self.sync_operation_generation;
        self.ui.sync_server_busy = Some(enabled);
        self.ui.sync_server_error = None;
        self.ui.sync_server_status = None;
        if manual {
            self.clear_settings_error();
        }
        let core = Arc::clone(&self.core);
        let proxy = self.proxy.clone();
        let label = if enabled {
            "ciacco-ui-sync-start"
        } else {
            "ciacco-ui-sync-stop"
        };
        match thread::Builder::new().name(label.into()).spawn(move || {
            let result = if enabled {
                core.start_sync_server().map_err(|error| error.to_string())
            } else {
                core.stop_sync_server();
                Ok(core.sync_server_status())
            };
            let _ = proxy.send_event(UserEvent::SyncServerFinished {
                generation,
                enabled,
                manual,
                result,
            });
        }) {
            Ok(handle) => self.sync_operation_thread = Some(handle),
            Err(error) => {
                self.ui.sync_server_busy = None;
                let message = format!("No se pudo iniciar la operación LAN: {error}");
                if enabled && self.settings.sync_enabled {
                    self.apply_settings_patch(
                        SettingsPatch {
                            sync_enabled: Some(false),
                            ..Default::default()
                        },
                        ciacco_core::settings::SettingsCapabilities::default(),
                    );
                }
                self.ui.sync_server_error = Some(message.clone());
                if manual {
                    self.set_settings_error(message, Some(112));
                }
            }
        }
        self.redraw();
    }

    fn toggle_auto_check_updates(&mut self) {
        let enabled = !self.core.settings.get().auto_check_updates;
        self.ui.settings_error_retry = Some(113);
        self.apply_settings_patch(
            SettingsPatch {
                auto_check_updates: Some(enabled),
                ..Default::default()
            },
            ciacco_core::settings::SettingsCapabilities::default(),
        );
        if self.settings.auto_check_updates != enabled {
            return;
        }
        if enabled {
            if self.settings.internet_enabled {
                self.ui.update_check_error = None;
                self.start_update_check(true);
            } else {
                self.ui.update_check_status = Some("Bloqueada: Internet desactivado".into());
                self.ui.update_check_error = None;
                self.ui.update_release_notes = None;
                self.ui.update_release_url = None;
                self.redraw();
            }
        } else {
            self.update_check_generation = self.update_check_generation.wrapping_add(1);
            self.ui.update_check_busy = false;
            self.ui.update_available_version = None;
            self.ui.update_release_notes = None;
            self.ui.update_release_url = None;
            self.ui.update_check_status = Some("Desactivada".into());
            self.ui.update_check_error = None;
            self.redraw();
        }
    }

    fn start_update_check(&mut self, manual: bool) {
        if self.ui.update_check_busy {
            if manual {
                self.set_settings_error(
                    "Ya hay una comprobación de actualizaciones en curso.",
                    None,
                );
                self.redraw();
            }
            return;
        }
        if !self.settings.internet_enabled {
            self.ui.update_check_status = Some("Bloqueada: Internet desactivado".into());
            self.ui.update_check_error = None;
            self.ui.update_available_version = None;
            self.ui.update_release_notes = None;
            self.ui.update_release_url = None;
            if manual {
                self.set_settings_error(
                    "Activa el acceso a Internet para comprobar actualizaciones.",
                    Some(126),
                );
            }
            self.redraw();
            return;
        }
        if self.args.smoke_ms.is_some() && !Self::has_update_endpoint_override() {
            self.ui.update_check_busy = false;
            self.ui.update_check_status = Some("Omitida en smoke sin endpoint local".into());
            self.ui.update_check_error = None;
            self.ui.update_available_version = None;
            self.ui.update_release_notes = None;
            self.ui.update_release_url = None;
            if manual {
                self.set_settings_error(
                    "La comprobación de actualizaciones requiere un endpoint local en smoke.",
                    None,
                );
            }
            self.redraw();
            return;
        }
        self.update_check_generation = self.update_check_generation.wrapping_add(1);
        let generation = self.update_check_generation;
        let endpoint = resolve_update_endpoint(std::env::var(UPDATE_ENDPOINT_ENV).ok().as_deref());
        let current_version = ciacco_core::core_version().to_owned();
        self.ui.update_check_busy = true;
        self.ui.update_check_error = None;
        self.ui.update_check_status = Some("Comprobando…".into());
        self.ui.update_release_notes = None;
        self.ui.update_release_url = None;
        if manual {
            self.clear_settings_error();
            self.ui.settings_error_retry = Some(126);
        }
        let core = Arc::clone(&self.core);
        let proxy = self.proxy.clone();
        match thread::Builder::new()
            .name("ciacco-ui-update-check".into())
            .spawn(move || {
                let result = core
                    .check_for_updates(&endpoint, &current_version)
                    .map_err(|error| error.to_string());
                let _ = proxy.send_event(UserEvent::UpdateCheckFinished {
                    generation,
                    manual,
                    result,
                });
            }) {
            Ok(handle) => self.update_check_thread = Some(handle),
            Err(error) => {
                self.ui.update_check_busy = false;
                let message = format!("No se pudo iniciar la comprobación: {error}");
                self.ui.update_check_error = Some(message.clone());
                if manual {
                    self.set_settings_error(message, Some(126));
                }
            }
        }
        self.redraw();
    }

    fn open_update_release_url(&mut self) {
        let Some(url) = self.ui.update_release_url.clone() else {
            self.set_settings_error(
                "No hay una actualización disponible con página publicada.",
                None,
            );
            self.redraw();
            return;
        };
        if !is_safe_verification_url(&url) {
            self.set_settings_error(
                "La página de la versión no tiene una URL permitida; no se abrió.",
                None,
            );
            self.redraw();
            return;
        }
        let memory_mode = std::env::var("CIACCO_UI_OPEN_URL")
            .is_ok_and(|value| value.eq_ignore_ascii_case("memory"));
        if memory_mode {
            self.clear_settings_error();
            self.set_notice(format!("URL de la versión (modo QA): {url}"));
            return;
        }
        match open_external_url(&url) {
            Ok(()) => {
                self.clear_settings_error();
                self.set_notice("Página de la versión abierta en el navegador.");
            }
            Err(error) => {
                self.set_settings_error(
                    format!("No se pudo abrir la página de la versión: {error}"),
                    Some(127),
                );
                self.redraw();
            }
        }
    }

    fn start_library_load(&mut self) {
        self.loading = true;
        self.bump_visual();
        self.library_generation = self.library_generation.wrapping_add(1);
        let generation = self.library_generation;
        let proxy = self.proxy.clone();
        let core = Arc::clone(&self.core);
        let handle = thread::Builder::new()
            .name("ciacco-ui-library".into())
            .spawn(move || {
                let result = (|| -> Result<LibraryLoaderResult, String> {
                    let tracks = core
                        .db
                        .get_tracks(None)
                        .map_err(|error| format!("get_tracks: {error}"))?;
                    let rows = tracks
                        .into_iter()
                        .map(|track| {
                            let artwork_path =
                                core.db.resolve_cover_art_path(track.artwork_id.as_deref());
                            TrackRow::new(track, artwork_path)
                        })
                        .collect();
                    let mut playlists = core
                        .db
                        .get_playlists()
                        .map_err(|error| format!("get_playlists: {error}"))?;
                    let custom_playlists = core
                        .custom_playlists()
                        .map_err(|error| format!("get_custom_playlists: {error}"))?;
                    for playlist in &custom_playlists {
                        playlists.push(ciacco_core::models::Playlist {
                            name: playlist.name.clone(),
                            path: playlist.path.clone(),
                            folder_name: "Mis listas".into(),
                            track_count: playlist.track_paths.len() as u32,
                        });
                    }
                    let (plugins, plugin_error) = match core.plugins.list_plugins() {
                        Ok(plugins) => (plugins, None),
                        Err(error) => (Vec::new(), Some(error.to_string())),
                    };
                    let folders = core
                        .library_folders()
                        .map_err(|error| format!("library_folders: {error}"))?;
                    Ok((
                        rows,
                        playlists,
                        custom_playlists,
                        plugins,
                        folders,
                        plugin_error,
                    ))
                })();
                match result {
                    Ok((rows, playlists, custom_playlists, plugins, folders, plugin_error)) => {
                        let _ = proxy.send_event(UserEvent::LibraryLoaded {
                            generation,
                            rows,
                            playlists,
                            custom_playlists,
                            plugins,
                            folders,
                            plugin_error,
                            error: None,
                        });
                    }
                    Err(error) => {
                        let _ = proxy.send_event(UserEvent::LibraryLoaded {
                            generation,
                            rows: Vec::new(),
                            playlists: Vec::new(),
                            custom_playlists: Vec::new(),
                            plugins: Vec::new(),
                            folders: Vec::new(),
                            plugin_error: None,
                            error: Some(error),
                        });
                    }
                }
            });
        match handle {
            Ok(handle) => self.library_thread = Some(handle),
            Err(error) => {
                self.loading = false;
                self.ui.library_error = Some(error.to_string());
                eprintln!("no se pudo iniciar loader de biblioteca: {error}");
                self.redraw();
            }
        }
    }

    fn request_lyrics(&mut self, track_id: i64, intent: LyricsIntent, force: bool) {
        let track = if track_id > 0 {
            self.library
                .tracks
                .iter()
                .find(|row| row.track.id == track_id)
                .map(|row| row.track.clone())
        } else {
            self.current_track_for_lyrics()
                .filter(|track| track.id == 0 && track.path.starts_with("plugin://"))
        };
        let Some(track) = track else {
            self.ui.lyrics_restore_notice = None;
            self.ui.lyrics_review_open = false;
            self.clear_lyrics_restore_state();
            self.restored_lyrics_override = None;
            return;
        };
        let identity = LyricsTrackIdentity::from_track(&track);
        if self
            .ui
            .lyrics_restore_confirm
            .as_ref()
            .is_some_and(|(track_id, path)| {
                *track_id != identity.track_id || path != &identity.path
            })
        {
            self.clear_lyrics_restore_state();
        }
        if let Some((overridden_identity, lyrics)) = self.restored_lyrics_override.clone() {
            if overridden_identity == identity && intent == LyricsIntent::Playback {
                if force {
                    self.lyrics_pending_token = None;
                    self.lyrics_tracker.cancel();
                    self.lyrics_last_request = Some((identity.clone(), intent));
                    self.lyrics_resolution = Some(lyrics_resolution_from(identity, lyrics));
                    self.redraw();
                }
                return;
            }
            self.restored_lyrics_override = None;
            self.ui.lyrics_restore_notice = None;
            self.ui.lyrics_review_open = false;
        }
        if self
            .lyrics_last_request
            .as_ref()
            .is_some_and(|(prior, _)| prior != &identity)
        {
            self.ui.lyrics_restore_notice = None;
            self.ui.lyrics_review_open = false;
        }
        if !force
            && self
                .lyrics_last_request
                .as_ref()
                .is_some_and(|(prior, prior_intent)| prior == &identity && *prior_intent == intent)
        {
            return;
        }
        let (token, loading) = self.lyrics_tracker.begin(identity.clone(), intent);
        let generation = token.generation();
        let failed_identity = identity.clone();
        self.lyrics_last_request = Some((identity, intent));
        self.lyrics_pending_token = Some(token);
        self.lyrics_resolution = Some(loading);
        let sent = self.lyrics_tx.as_ref().is_some_and(|sender| {
            sender
                .send(LyricsJob {
                    generation,
                    track,
                    intent,
                })
                .is_ok()
        });
        if !sent {
            self.lyrics_pending_token = None;
            self.lyrics_tracker.cancel();
            self.lyrics_resolution = Some(LyricsResolution::Failed {
                identity: failed_identity,
                intent,
                message: "El servicio de letras no está disponible".into(),
                preserved: None,
            });
        }
        self.redraw();
    }

    fn cancel_lyrics(&mut self) {
        self.lyrics_tracker.cancel();
        self.lyrics_pending_token = None;
        self.lyrics_last_request = None;
        self.restored_lyrics_override = None;
        self.ui.lyrics_restore_notice = None;
        self.clear_lyrics_restore_state();
        self.lyrics_resolution = None;
    }

    fn clear_lyrics_restore_state(&mut self) {
        self.ui.lyrics_restore_confirm = None;
        self.lyrics_restore_consent = None;
    }

    fn set_editor_keyboard_focus(&mut self, control: Option<ControlId>) {
        self.keyboard_focus = control.map(|control| KeyboardFocus {
            control,
            point: (0.0, 0.0),
            rect: Rect {
                x: 0.0,
                y: 0.0,
                w: 0.0,
                h: 0.0,
            },
            zone: 0,
            order: (0.0, 0.0),
        });
    }

    fn editor_focus_candidates(&self) -> Vec<ControlId> {
        let align = if self.ui.lyrics_alignment_active {
            ControlId::LyricsAlignCancel
        } else {
            ControlId::LyricsAlign
        };
        if self.ui.lyrics_editor_discard_confirm {
            return vec![ControlId::LyricsEditorCancel, ControlId::LyricsEditorSave];
        }
        let mut candidates = vec![align];
        if self.lyrics_editor_export_track().is_some() {
            candidates.push(ControlId::LyricsEditorExport);
        }
        candidates.push(ControlId::LyricsEditorSave);
        if self.ui.lyrics_editor_restore_available {
            candidates.push(ControlId::LyricsRestore);
        }
        candidates.push(ControlId::LyricsEditorCancel);
        candidates
    }

    fn lyrics_retry_intent(&self) -> LyricsIntent {
        match self.lyrics_resolution.as_ref() {
            Some(
                LyricsResolution::Failed { intent, .. }
                | LyricsResolution::Restricted { intent, .. }
                | LyricsResolution::Empty { intent, .. },
            ) => *intent,
            _ => LyricsIntent::Playback,
        }
    }

    fn synced_lyrics_result(&self) -> Option<&ciacco_core::models::LyricsResult> {
        match self.lyrics_resolution.as_ref() {
            Some(LyricsResolution::Synced { lyrics, .. })
                if lyrics.is_synced && !lyrics.lines.is_empty() =>
            {
                Some(lyrics)
            }
            Some(
                LyricsResolution::Restricted {
                    preserved: Some(lyrics),
                    ..
                }
                | LyricsResolution::Failed {
                    preserved: Some(lyrics),
                    ..
                },
            ) if lyrics.is_synced && !lyrics.lines.is_empty() => Some(lyrics),
            _ => None,
        }
    }

    fn lyrics_lines(&self) -> &[LyricsLine] {
        self.synced_lyrics_result()
            .map(|lyrics| lyrics.lines.as_slice())
            .unwrap_or(&[])
    }

    fn has_displayed_lyrics(&self) -> bool {
        let lyrics = match self.lyrics_resolution.as_ref() {
            Some(LyricsResolution::Synced { lyrics, .. })
            | Some(LyricsResolution::Plain { lyrics, .. }) => Some(lyrics),
            Some(
                LyricsResolution::Restricted {
                    preserved: Some(lyrics),
                    ..
                }
                | LyricsResolution::Failed {
                    preserved: Some(lyrics),
                    ..
                },
            ) => Some(lyrics),
            _ => None,
        };
        lyrics.is_some_and(|lyrics| !lyrics.lines.is_empty() || !lyrics.text.trim().is_empty())
    }

    fn current_track_for_lyrics(&self) -> Option<Track> {
        if let Some(track_id) = self.player.track_id {
            if track_id != 0 {
                if let Some(row) = self
                    .library
                    .tracks
                    .iter()
                    .find(|row| row.track.id == track_id)
                {
                    return Some(row.track.clone());
                }
            }
        }
        let item = self.queue.get(self.player.queue_index)?;
        Some(Track {
            id: item.track_id,
            path: item.path.clone(),
            title: item.title.clone(),
            artists: if item.artist.trim().is_empty() {
                Vec::new()
            } else {
                vec![item.artist.clone()]
            },
            album_title: item.album.clone(),
            duration_ms: item.duration_ms,
            artwork_id: item.artwork_id.clone(),
            ..Track::default()
        })
    }

    fn lyrics_result_draft(result: &LyricsResult) -> String {
        if result.is_synced && !result.lines.is_empty() {
            ciacco_core::integrations::lyrics::lyrics_result_to_lrc(result)
                .unwrap_or_else(|| result.text.clone())
        } else {
            result.text.clone()
        }
    }

    fn current_lyrics_draft(&self) -> String {
        match self.lyrics_resolution.as_ref() {
            Some(LyricsResolution::Synced { lyrics, .. })
            | Some(LyricsResolution::Plain { lyrics, .. }) => Self::lyrics_result_draft(lyrics),
            Some(
                LyricsResolution::Restricted {
                    preserved: Some(lyrics),
                    ..
                }
                | LyricsResolution::Failed {
                    preserved: Some(lyrics),
                    ..
                },
            ) => Self::lyrics_result_draft(lyrics),
            _ => String::new(),
        }
    }

    fn open_lyrics_editor(&mut self) {
        let Some(track) = self.current_track_for_lyrics() else {
            self.set_notice("No hay una pista activa que editar.");
            return;
        };
        let draft = self.current_lyrics_draft();
        self.reset_lyrics_editor(draft, false);
        self.ui.lyrics_editor_track = Some((track.id, track.path.clone()));
        self.ui.lyrics_editor_error = None;
        self.ui.lyrics_editor_export_notice = None;
        self.ui.lyrics_editor_discard_confirm = false;
        self.ui.lyrics_editor_restore_available = self
            .core
            .previous_lyrics_available(track.id, &track.path)
            .unwrap_or(false);
        self.clear_lyrics_restore_state();
        self.set_editor_keyboard_focus(None);
        self.ui.lyrics_editor_open = true;
        self.lyrics_editor_drag_anchor = None;
        self.now_tab = 0;
        self.search_focused = false;
        self.redraw();
    }

    fn sync_lyrics_editor_ui(&mut self) {
        let Some(editor) = self.lyrics_editor.as_ref() else {
            return;
        };
        self.ui.lyrics_editor_draft = editor.text().to_owned();
        self.ui.lyrics_editor_cursor = editor.cursor_byte();
        self.ui.lyrics_editor_selection = editor.selection();
        self.ui.lyrics_editor_scroll = editor.scroll_line();
    }

    fn reset_lyrics_editor(&mut self, draft: String, generated: bool) {
        let viewport = now_playing::lyrics_editor_viewport_rows(self.current_layout());
        let editor = LyricsEditor::with_viewport_rows(draft, viewport);
        self.ui.lyrics_editor_draft = editor.text().to_owned();
        self.ui.lyrics_editor_cursor = editor.cursor_byte();
        self.ui.lyrics_editor_selection = editor.selection();
        self.ui.lyrics_editor_scroll = editor.scroll_line();
        self.ui.lyrics_editor_generated = generated;
        self.lyrics_editor = Some(editor);
        self.lyrics_editor_drag_anchor = None;
    }

    fn save_lyrics_editor(&mut self) {
        self.sync_lyrics_editor_ui();
        if self.ui.lyrics_alignment_active {
            self.ui.lyrics_editor_error =
                Some("Espera a que termine el alineado o cancélalo.".into());
            self.redraw();
            return;
        }
        let Some(track) = self.current_track_for_lyrics() else {
            self.ui.lyrics_editor_error = Some("No hay una pista activa.".into());
            self.redraw();
            return;
        };
        let Some(editor_track) = self.ui.lyrics_editor_track.as_ref() else {
            self.ui.lyrics_editor_error =
                Some("Vuelve a abrir el editor para fijar la pista.".into());
            self.redraw();
            return;
        };
        if !lyrics_editor_track_matches(editor_track, &track) {
            self.close_lyrics_editor_for_track_change();
            return;
        }
        let draft = self.ui.lyrics_editor_draft.clone();
        if let Err(error) = crate::lyrics_editor::validate_lyrics_for_save(&draft) {
            self.ui.lyrics_editor_error = Some(error.to_string());
            self.redraw();
            return;
        }
        let save_sidecar = self.settings.save_lyrics_to_lrc && track.id > 0;
        let generated = self.ui.lyrics_editor_generated;
        let source = if generated {
            ciacco_core::integrations::lyrics::LyricsVersionSource::Ciacco
        } else {
            ciacco_core::integrations::lyrics::LyricsVersionSource::Manual
        };
        let result = if track.id > 0 {
            self.core
                .save_lyrics_version(track.id, &draft, source, save_sidecar)
                .map(|_| ())
        } else {
            self.core
                .apply_lyrics_version(0, &track.path, &draft, source)
                .map(|_| ())
        };
        match result {
            Ok(_) => {
                self.ui.close_lyrics_editor();
                self.lyrics_editor = None;
                self.lyrics_editor_drag_anchor = None;
                self.clear_lyrics_restore_state();
                self.set_editor_keyboard_focus(None);
                self.ui.lyrics_restore_notice = None;
                self.restored_lyrics_override = None;
                self.set_notice(if generated {
                    "Letra generada guardada."
                } else {
                    "Letra guardada."
                });
                self.request_lyrics(track.id, LyricsIntent::Playback, true);
            }
            Err(error) => {
                self.ui.lyrics_editor_error = Some(error.to_string());
                self.redraw();
            }
        }
    }

    fn lyrics_editor_export_track(&self) -> Option<Track> {
        let track = self.current_track_for_lyrics()?;
        let identity = self.ui.lyrics_editor_track.as_ref()?;
        if track.id <= 0
            || !lyrics_editor_track_matches(identity, &track)
            || track.path.contains("://")
        {
            return None;
        }
        Some(track)
    }

    fn export_lyrics_editor_copy(&mut self) {
        let Some(track) = self.lyrics_editor_export_track() else {
            self.ui.lyrics_editor_error = Some("La copia requiere una pista local activa.".into());
            self.redraw();
            return;
        };
        let active = self.core.snapshot().active_playback;
        let Some(target) = active.as_ref().map(|active| active.lyrics_target.clone()) else {
            self.ui.lyrics_editor_error = Some("La pista activa cambió.".into());
            self.redraw();
            return;
        };
        if target.recording
            != (ciacco_core::contracts::PlaybackRecording::Local { track_id: track.id })
        {
            self.ui.lyrics_editor_error = Some("La pista activa cambió.".into());
            self.redraw();
            return;
        }
        self.sync_lyrics_editor_ui();
        let draft = self.ui.lyrics_editor_draft.clone();
        if let Err(error) = crate::lyrics_editor::validate_lyrics_for_save(&draft) {
            self.ui.lyrics_editor_error = Some(error.to_string());
            self.redraw();
            return;
        }
        let Some(window) = self.window.clone() else {
            return;
        };
        // Existing native folder picker; the copy's suggested name is sanitized,
        // and the core atomically refuses overwriting either an active sidecar or
        // an existing file.
        let name = crate::lyrics_editor::suggested_lyrics_export_filename(&format!(
            "{} copia",
            track.title
        ));
        let result = match pick_folder_dialog(&window) {
            Ok(Some(folder)) => {
                let destination = folder.join(&name);
                if self
                    .core
                    .snapshot()
                    .active_playback
                    .as_ref()
                    .is_some_and(|current| current.lyrics_target == target)
                {
                    ciacco_core::integrations::lyrics::export_lrc_copy(&track, &destination, &draft)
                } else {
                    Err("La pista cambió; no se exportó ninguna copia.".into())
                }
            }
            Ok(None) => return,
            Err(error) => Err(error),
        };
        match result {
            Ok(()) => {
                self.ui.lyrics_editor_error = None;
                self.ui.lyrics_editor_export_notice = Some(format!("Copia exportada: {name}"));
            }
            Err(error) => self.ui.lyrics_editor_error = Some(error),
        }
        self.redraw();
    }

    fn close_lyrics_editor_after_discard(&mut self) {
        if self.ui.lyrics_alignment_active {
            self.ui.lyrics_editor_error =
                Some("Espera a que termine el alineado o cancélalo.".into());
            self.redraw();
            return;
        }
        self.ui.close_lyrics_editor();
        self.lyrics_editor = None;
        self.lyrics_editor_drag_anchor = None;
        self.clear_lyrics_restore_state();
        self.set_editor_keyboard_focus(None);
        self.redraw();
    }

    fn request_lyrics_editor_close(&mut self) {
        match lyrics_editor_close_action(
            self.ui.lyrics_editor_discard_confirm,
            self.ui.lyrics_alignment_active,
            self.ui.lyrics_editor_generated,
            self.lyrics_editor.as_ref().is_some_and(LyricsEditor::dirty),
        ) {
            LyricsEditorCloseAction::KeepEditing => {
                self.ui.lyrics_editor_discard_confirm = false;
                self.set_editor_keyboard_focus(None);
                self.redraw();
            }
            LyricsEditorCloseAction::WaitForAlignment => {
                self.ui.lyrics_editor_error =
                    Some("Espera a que termine el alineado o cancélalo.".into());
                self.redraw();
            }
            LyricsEditorCloseAction::ConfirmDiscard => {
                self.ui.lyrics_editor_discard_confirm = true;
                self.lyrics_editor_drag_anchor = None;
                self.set_editor_keyboard_focus(None);
                self.redraw();
            }
            LyricsEditorCloseAction::Close => self.close_lyrics_editor_after_discard(),
        }
    }

    fn restore_previous_lyrics(&mut self) {
        let Some(track) = self.current_track_for_lyrics() else {
            self.ui.lyrics_editor_error = Some("No hay una pista activa.".into());
            self.redraw();
            return;
        };
        match self.core.previous_lyrics_available(track.id, &track.path) {
            Ok(false) => {
                self.ui.lyrics_editor_error =
                    Some("No hay una versión anterior para restaurar.".into());
                self.redraw();
                return;
            }
            Err(error) => {
                self.ui.lyrics_editor_error = Some(error.to_string());
                self.redraw();
                return;
            }
            Ok(true) => {}
        }
        let save_sidecar = self.settings.save_lyrics_to_lrc && track.id > 0;
        match self
            .core
            .restore_lyrics_sidecar_preflight(track.id, &track.path, save_sidecar)
        {
            Ok(preflight) if preflight.requires_confirmation() => {
                let Some(consent) = preflight.into_consent() else {
                    self.clear_lyrics_restore_state();
                    self.ui.lyrics_editor_error =
                        Some("No se pudo registrar la confirmación del .lrc.".into());
                    self.redraw();
                    return;
                };
                self.lyrics_restore_consent = Some(consent);
                self.ui.lyrics_restore_confirm = Some((track.id, track.path.clone()));
                self.set_editor_keyboard_focus(None);
                self.ui.lyrics_editor_error = None;
                self.redraw();
            }
            Ok(_) => {
                self.clear_lyrics_restore_state();
                self.finish_restore_previous_lyrics(false);
            }
            Err(error) => {
                self.clear_lyrics_restore_state();
                self.ui.lyrics_editor_error = Some(error.to_string());
                self.redraw();
            }
        }
    }

    fn finish_restore_previous_lyrics(&mut self, confirm_sidecar_overwrite: bool) {
        let Some(track) = self.current_track_for_lyrics() else {
            self.clear_lyrics_restore_state();
            self.set_editor_keyboard_focus(None);
            self.ui.lyrics_editor_error = Some("No hay una pista activa.".into());
            self.redraw();
            return;
        };
        if let Some((expected_id, expected_path)) = self.ui.lyrics_restore_confirm.clone() {
            if expected_id != track.id || expected_path != track.path {
                self.clear_lyrics_restore_state();
                self.set_editor_keyboard_focus(None);
                self.ui.lyrics_editor_error =
                    Some("La pista cambió; la restauración se canceló sin cambios.".into());
                self.redraw();
                return;
            }
        }
        let save_sidecar = self.settings.save_lyrics_to_lrc && track.id > 0;
        let options = ciacco_core::integrations::lyrics::RestoreLyricsOptions::from_save_setting(
            save_sidecar,
        );
        let consent = if confirm_sidecar_overwrite {
            let Some(consent) = self.lyrics_restore_consent.take() else {
                self.clear_lyrics_restore_state();
                self.set_editor_keyboard_focus(None);
                self.ui.lyrics_editor_error =
                    Some("La confirmación expiró; vuelve a pulsar Restaurar.".into());
                self.redraw();
                return;
            };
            Some(consent)
        } else {
            self.lyrics_restore_consent = None;
            None
        };
        match self.core.restore_lyrics_version_confirmed(
            track.id,
            &track.path,
            options,
            consent.as_ref(),
        ) {
            Ok(Some(restored)) => {
                self.clear_lyrics_restore_state();
                self.set_editor_keyboard_focus(None);
                self.ui.close_lyrics_editor();
                self.lyrics_editor = None;
                self.lyrics_editor_drag_anchor = None;
                let notice = restore_lyrics_notice(&restored);
                self.ui.lyrics_restore_notice = Some(notice.clone());
                let identity = LyricsTrackIdentity::from_track(&track);
                self.lyrics_pending_token = None;
                self.lyrics_tracker.cancel();
                self.lyrics_last_request = Some((identity.clone(), LyricsIntent::Playback));
                let lyrics = restored.lyrics;
                self.restored_lyrics_override = Some((identity.clone(), lyrics.clone()));
                self.lyrics_resolution = Some(lyrics_resolution_from(identity, lyrics));
                self.set_notice(notice);
            }
            Ok(None) => {
                self.clear_lyrics_restore_state();
                self.set_editor_keyboard_focus(None);
                self.ui.lyrics_editor_error =
                    Some("No hay una versión anterior para restaurar.".into());
                self.redraw();
            }
            Err(error) => {
                self.clear_lyrics_restore_state();
                self.set_editor_keyboard_focus(None);
                self.ui.lyrics_editor_error = Some(error.to_string());
                self.redraw();
            }
        }
    }

    fn confirm_restore_previous_lyrics(&mut self) {
        if self.ui.lyrics_restore_confirm.is_some() {
            self.finish_restore_previous_lyrics(true);
        }
    }

    fn cancel_restore_previous_lyrics(&mut self) {
        if self.ui.lyrics_restore_confirm.take().is_some() {
            self.clear_lyrics_restore_state();
            self.set_editor_keyboard_focus(None);
            self.ui.lyrics_editor_error = None;
            self.set_notice("Restauración cancelada; no se modificó ningún archivo.");
        }
    }

    fn current_alignment_reference(&self) -> Option<(String, Vec<LyricsLine>)> {
        let result = match self.lyrics_resolution.as_ref()? {
            LyricsResolution::Synced { lyrics, .. } | LyricsResolution::Plain { lyrics, .. } => {
                lyrics
            }
            LyricsResolution::Restricted {
                preserved: Some(lyrics),
                ..
            }
            | LyricsResolution::Failed {
                preserved: Some(lyrics),
                ..
            } => lyrics,
            _ => return None,
        };
        if result.text.trim().is_empty() && result.lines.is_empty() {
            return None;
        }
        let text = if result.is_synced && !result.lines.is_empty() {
            ciacco_core::integrations::lyrics::lyrics_result_to_lrc(result)
                .unwrap_or_else(|| result.text.clone())
        } else {
            result.text.clone()
        };
        Some((text, result.lines.clone()))
    }

    fn start_plugin_catalogue_load(&mut self, refresh: ciacco_core::plugins::RegistryRefresh) {
        if self.ui.plugin_catalogue_loading {
            return;
        }
        if !self.settings.internet_enabled
            && !matches!(refresh, ciacco_core::plugins::RegistryRefresh::Cached)
        {
            self.ui.plugin_catalogue_error =
                Some("Activa el acceso a Internet en Ajustes para consultar repositorios.".into());
            self.redraw();
            return;
        }
        self.ui.plugin_catalogue_loading = true;
        self.ui.plugin_catalogue_error = None;
        let core = Arc::clone(&self.core);
        let proxy = self.proxy.clone();
        match thread::Builder::new()
            .name("ciacco-ui-plugins".into())
            .spawn(move || {
                let result = core
                    .discover_plugin_catalogue(refresh)
                    .map_err(|error| error.to_string());
                let _ = proxy.send_event(UserEvent::PluginCatalogueLoaded { result });
            }) {
            Ok(handle) => self.plugin_catalogue_thread = Some(handle),
            Err(error) => {
                self.ui.plugin_catalogue_loading = false;
                self.ui.plugin_catalogue_error = Some(error.to_string());
            }
        }
        self.redraw();
    }

    fn refresh_plugins_list(&mut self) {
        match self.core.list_plugins() {
            Ok(plugins) => self.plugins = plugins,
            Err(error) => self.set_notice(format!("No se pudieron leer los plugins: {error}")),
        }
    }

    fn apply_plugin_catalogue(&mut self, catalogue: ciacco_core::plugins::RegistryCatalogue) {
        let ciacco_core::plugins::RegistryCatalogue {
            entries,
            repositories,
        } = catalogue;
        self.plugin_catalogue = entries;
        self.ui.plugin_catalogue_reports = repositories
            .into_iter()
            .map(|report| PluginCatalogueReport {
                address: report.address,
                title: report.title,
                state: plugin_registry_state_label(report.state).to_owned(),
                count: report.count,
                issue: report
                    .issue
                    .map(|issue| plugin_registry_issue_label(issue).to_owned()),
            })
            .collect();
        self.ui.plugin_catalogue_error = None;
    }

    fn start_plugin_catalogue_retry(&mut self, index: usize) {
        let Some(report) = self.ui.plugin_catalogue_reports.get(index) else {
            return;
        };
        let address = report.address.clone();
        if address.trim().is_empty() {
            return;
        }
        self.start_plugin_catalogue_load(RegistryRefresh::One(address));
    }

    fn start_plugin_preview_from_path(&mut self, path: PathBuf, label: &'static str) {
        if self.plugin_busy.is_some() {
            self.ui.plugin_operation_error =
                Some("Ya hay una operación de plugins en curso.".into());
            self.redraw();
            return;
        }
        self.ui.plugin_operation_error = None;
        self.ui.plugin_install_error = None;
        self.plugin_busy = Some(label.to_owned());
        self.plugin_preview_generation = self.plugin_preview_generation.wrapping_add(1);
        let generation = self.plugin_preview_generation;
        let proxy = self.proxy.clone();
        let worker_path = path.clone();
        match thread::Builder::new()
            .name("ciacco-ui-plugin-preview".into())
            .spawn(move || {
                let result = ciacco_core::plugins::install_preview::inspect_path(&worker_path)
                    .map(|preview| PendingPluginInstall::Path {
                        path: worker_path.to_string_lossy().into_owned(),
                        sha256: preview.sha256,
                        manifest: preview.manifest,
                    })
                    .map_err(|error| error.to_string());
                let _ = proxy.send_event(UserEvent::PluginPreviewReady { generation, result });
            }) {
            Ok(handle) => self.plugin_preview_thread = Some(handle),
            Err(error) => {
                self.plugin_busy = None;
                self.ui.plugin_operation_error =
                    Some(format!("No se pudo inspeccionar el paquete: {error}"));
            }
        }
        self.redraw();
    }

    fn start_plugin_preview_from_url(&mut self) {
        if self.plugin_busy.is_some() {
            self.ui.plugin_install_error = Some("Ya hay una operación de plugins en curso.".into());
            self.redraw();
            return;
        }
        let url = self.ui.plugin_install_url.trim().to_owned();
        let sha = self.ui.plugin_install_sha.trim().to_owned();
        if url.is_empty() {
            self.ui.plugin_install_error = Some("Escribe la URL del paquete ZIP.".into());
            self.redraw();
            return;
        }
        if !is_safe_verification_url(&url) {
            self.ui.plugin_install_error =
                Some("La URL debe usar HTTPS (o HTTP solo en loopback para pruebas).".into());
            self.redraw();
            return;
        }
        if !sha.is_empty() && (sha.len() != 64 || !sha.chars().all(|ch| ch.is_ascii_hexdigit())) {
            self.ui.plugin_install_error =
                Some("El SHA-256 debe tener 64 caracteres hexadecimales.".into());
            self.redraw();
            return;
        }
        self.ui.plugin_install_error = Some("Descargando y verificando el paquete…".into());
        self.plugin_busy = Some("Descargando y verificando el paquete".into());
        self.plugin_preview_generation = self.plugin_preview_generation.wrapping_add(1);
        let generation = self.plugin_preview_generation;
        self.set_notice("Descargando y verificando el paquete…");
        let core = Arc::clone(&self.core);
        let proxy = self.proxy.clone();
        let worker_url = url.clone();
        let worker_sha = (!sha.is_empty()).then_some(sha);
        match thread::Builder::new()
            .name("ciacco-ui-plugin-preview-url".into())
            .spawn(move || {
                let result = core
                    .preview_plugin_from_url(&worker_url, worker_sha.as_deref())
                    .map(|preview| PendingPluginInstall::Url {
                        url: worker_url,
                        sha256: preview.sha256,
                        manifest: preview.manifest,
                    })
                    .map_err(|error| error.to_string());
                let _ = proxy.send_event(UserEvent::PluginPreviewReady { generation, result });
            }) {
            Ok(handle) => self.plugin_preview_thread = Some(handle),
            Err(error) => {
                self.plugin_busy = None;
                self.ui.plugin_install_url_open = true;
                self.ui.plugin_install_error = Some(format!(
                    "No se pudo iniciar la descarga de vista previa: {error}"
                ));
            }
        }
        self.redraw();
    }

    fn cancel_plugin_consent(&mut self) {
        if self.ui.plugin_consent.take().is_some() {
            self.ui.plugin_consent_accept_focused = true;
            self.set_notice("Instalación cancelada; no se modificó nada.");
        }
        self.redraw();
    }

    fn accept_plugin_consent(&mut self) {
        let Some(pending) = self.ui.plugin_consent.take() else {
            return;
        };
        self.ui.plugin_consent_accept_focused = true;
        if self.plugin_busy.is_some() {
            self.ui.plugin_consent = Some(pending);
            self.set_notice("Ya hay una operación de plugins en curso.");
            return;
        }
        let plugin_id = match &pending {
            PendingPluginInstall::Bundled { manifest }
            | PendingPluginInstall::Path { manifest, .. }
            | PendingPluginInstall::Url { manifest, .. } => manifest.id.clone(),
            PendingPluginInstall::Catalogue { entry } => entry.id.clone(),
        };
        let already_installed = self
            .plugins
            .iter()
            .any(|plugin| plugin.manifest.id == plugin_id);
        let was_enabled = self
            .plugins
            .iter()
            .find(|plugin| plugin.manifest.id == plugin_id)
            .is_some_and(|plugin| plugin.enabled);
        let action = if already_installed {
            "Plugin actualizado"
        } else {
            "Plugin instalado"
        };
        self.plugin_busy = Some(plugin_id.clone());
        self.ui.plugin_operation_error = None;
        let core = Arc::clone(&self.core);
        let proxy = self.proxy.clone();
        let worker_id = plugin_id.clone();
        match thread::Builder::new()
            .name("ciacco-ui-plugin-consent".into())
            .spawn(move || {
                let result = match pending {
                    PendingPluginInstall::Bundled { manifest } => core
                        .install_bundled_plugin(&manifest.id)
                        .and_then(|plugin| {
                            if !already_installed || was_enabled {
                                core.connect_plugin(&plugin.manifest.id)
                            } else {
                                Ok(plugin)
                            }
                        }),
                    PendingPluginInstall::Catalogue { entry } => {
                        core.install_catalogue_plugin_and_connect(&entry)
                    }
                    PendingPluginInstall::Path { path, sha256, .. } => core
                        .install_plugin_from_path_verified(std::path::Path::new(&path), &sha256)
                        .and_then(|plugin| {
                            if !already_installed || was_enabled {
                                core.connect_plugin(&plugin.manifest.id)
                            } else {
                                Ok(plugin)
                            }
                        }),
                    PendingPluginInstall::Url { url, sha256, .. } => core
                        .install_plugin_from_url(&url, Some(sha256.as_str()))
                        .and_then(|plugin| {
                            if !already_installed || was_enabled {
                                core.connect_plugin(&plugin.manifest.id)
                            } else {
                                Ok(plugin)
                            }
                        }),
                }
                .map_err(|error| error.to_string());
                let _ = proxy.send_event(UserEvent::PluginOperationFinished {
                    plugin_id: worker_id,
                    action: action.to_owned(),
                    result: Box::new(result),
                });
            }) {
            Ok(handle) => self.plugin_operation_thread = Some(handle),
            Err(error) => {
                self.plugin_busy = None;
                self.ui.plugin_operation_error =
                    Some(format!("No se pudo iniciar la instalación: {error}"));
            }
        }
        self.redraw();
    }

    fn close_plugin_browser(&mut self) {
        self.cancel_plugin_download_on_close();
        self.plugin_browser_generation = self.plugin_browser_generation.wrapping_add(1);
        self.plugin_auth_request = self.plugin_auth_request.wrapping_add(1);
        self.plugin_detail_request = self.plugin_detail_request.wrapping_add(1);
        self.ui.plugin_browser = None;
        for handle in [
            self.plugin_browser_thread.take(),
            self.plugin_auth_poll_thread.take(),
        ]
        .into_iter()
        .flatten()
        {
            if handle.is_finished() {
                let _ = handle.join();
            }
        }
        if let Some(handle) = self.plugin_download_thread.take() {
            if handle.is_finished() {
                let _ = handle.join();
            } else {
                self.plugin_download_thread = Some(handle);
            }
        }
        self.plugin_auth_poll_at = None;
        self.redraw();
    }

    fn cancel_plugin_download_on_close(&mut self) {
        let Some(download) = self
            .ui
            .plugin_browser
            .as_ref()
            .and_then(|browser| browser.download.as_ref())
            .filter(|download| download.is_active())
            .cloned()
        else {
            return;
        };
        let now = Instant::now();
        self.plugin_download_cancel_pending = true;
        if let Some(job_id) = download.job_id {
            self.core.cancel_job(&job_id);
            if !self.plugin_download_known_jobs.contains(&job_id) {
                self.plugin_download_known_jobs.push(job_id);
            }
            self.plugin_download_poll_at = None;
            self.plugin_download_orphan_until = None;
        } else {
            self.plugin_download_orphan_until = Some(now + Duration::from_secs(5));
            self.plugin_download_poll_at = Some(now + Duration::from_millis(60));
        }
    }

    fn navigate_route(&mut self, route: Route) {
        if self.ui.plugin_browser.is_some() {
            self.close_plugin_browser();
        }
        let entering_plugins = route == Route::Plugins && self.ui.route != Route::Plugins;
        if self.ui.route == Route::Plugins && route != Route::Plugins {
            self.plugin_preview_generation = self.plugin_preview_generation.wrapping_add(1);
            self.ui.close_plugin_install_url();
            self.ui.plugin_install_error = None;
        }
        self.ui.navigate(route);
        self.ui.sync_port_draft = self.settings.sync_port.to_string();
        self.sync_info_poll_at = None;
        if entering_plugins && !self.ui.plugin_catalogue_loading {
            let refresh = if self.settings.internet_enabled {
                ciacco_core::plugins::RegistryRefresh::Open
            } else {
                ciacco_core::plugins::RegistryRefresh::Cached
            };
            self.start_plugin_catalogue_load(refresh);
        }
    }

    fn normalize_genre_album_selection(&mut self) {
        let Some(selection) = self.ui.selected_genre.as_ref() else {
            self.ui.selected_genre_album = None;
            return;
        };
        let Some(key) = self.ui.selected_genre_album.as_deref() else {
            return;
        };
        let still_visible = self
            .library
            .genre_album_indices(selection, &self.ui.collection_filter)
            .into_iter()
            .any(|index| {
                self.library
                    .albums
                    .get(index)
                    .is_some_and(|album| album.key == key)
            });
        if !still_visible {
            self.ui.selected_genre_album = None;
        }
    }

    fn open_plugin_browser(&mut self, index: usize) {
        let Some(plugin) = self.plugins.get(index) else {
            return;
        };
        if !views::settings::plugin_connected(plugin) {
            self.set_notice("Conecta el plugin antes de explorar su fuente remota.");
            return;
        }
        let Some(tab) = plugin_browser_initial_tab(plugin) else {
            self.set_notice("El plugin no ofrece inicio, búsqueda ni cuenta remota.");
            return;
        };
        let plugin_id = plugin.manifest.id.clone();
        if self.ui.plugin_browser.is_some() {
            self.close_plugin_browser();
        }
        self.plugin_browser_generation = self.plugin_browser_generation.wrapping_add(1);
        self.plugin_auth_request = self.plugin_auth_request.wrapping_add(1);
        self.plugin_detail_request = self.plugin_detail_request.wrapping_add(1);
        self.plugin_browser_thread = None;
        self.plugin_auth_poll_thread = None;
        self.plugin_auth_poll_at = None;
        self.ui.plugin_browser = Some(PluginBrowserState {
            plugin_id,
            tab,
            query_focused: tab == PluginBrowserTab::Search,
            ..Default::default()
        });
        self.ui.plugin_operation_error = None;
        self.scroll.reset_stage();
        match tab {
            PluginBrowserTab::Home => self.start_plugin_browser_home(),
            PluginBrowserTab::Search => self.redraw(),
            PluginBrowserTab::Account => self.start_plugin_auth_action("status", false),
        }
    }

    fn start_plugin_browser_home(&mut self) {
        let Some(browser) = self.ui.plugin_browser.as_ref() else {
            return;
        };
        let plugin_id = browser.plugin_id.clone();
        let has_home = self
            .plugin_browser_capability(&plugin_id, ciacco_core::plugins::PluginCapability::Home);
        if !has_home {
            if let Some(browser) = self.ui.plugin_browser.as_mut() {
                browser.loading = false;
                browser.busy = None;
                browser.error = Some("Esta fuente no anuncia la capacidad de inicio.".into());
                browser.retry = None;
            }
            self.redraw();
            return;
        }
        if browser.busy.is_some() {
            self.set_notice("Espera a que termine la operación actual de la fuente.");
            return;
        }
        let generation = self.plugin_browser_generation;
        if let Some(browser) = self.ui.plugin_browser.as_mut() {
            browser.loading = true;
            browser.busy = Some("Cargando inicio".into());
            browser.error = None;
            browser.notice = None;
            browser.retry = None;
        }
        let core = Arc::clone(&self.core);
        let proxy = self.proxy.clone();
        let worker_id = plugin_id.clone();
        match thread::Builder::new()
            .name("ciacco-ui-plugin-home".into())
            .spawn(move || {
                let result = core
                    .plugin_home(&worker_id)
                    .map_err(|error| error.to_string());
                let _ = proxy.send_event(UserEvent::PluginBrowserHome {
                    generation,
                    plugin_id: worker_id,
                    result,
                });
            }) {
            Ok(handle) => self.plugin_browser_thread = Some(handle),
            Err(error) => {
                if let Some(browser) = self.ui.plugin_browser.as_mut() {
                    browser.loading = false;
                    browser.busy = None;
                    browser.error = Some(format!("No se pudo iniciar la consulta: {error}"));
                    browser.retry = Some(PluginBrowserRetry::Home);
                }
            }
        }
        self.redraw();
    }

    fn start_plugin_browser_search(&mut self) {
        let Some(browser) = self.ui.plugin_browser.as_ref() else {
            return;
        };
        let query = browser.query.trim().to_owned();
        let kind = browser.search_kind;
        if query.is_empty() {
            if let Some(browser) = self.ui.plugin_browser.as_mut() {
                browser.error = Some("Escribe qué quieres buscar en esta fuente.".into());
                browser.query_focused = true;
                browser.retry = None;
                browser.items.clear();
                browser.next_page = None;
                browser.submitted_query.clear();
                browser.page = 0;
                browser.scroll = 0;
            }
            self.redraw();
            return;
        }
        self.start_plugin_browser_search_page(query, kind, 0, false);
    }

    fn start_plugin_browser_search_page(
        &mut self,
        query: String,
        kind: PluginSearchKind,
        page: u32,
        append: bool,
    ) {
        let Some(browser) = self.ui.plugin_browser.as_ref() else {
            return;
        };
        let plugin_id = browser.plugin_id.clone();
        if !self
            .plugin_browser_capability(&plugin_id, ciacco_core::plugins::PluginCapability::Search)
        {
            if let Some(browser) = self.ui.plugin_browser.as_mut() {
                browser.error = Some("Esta fuente no anuncia búsqueda remota.".into());
            }
            self.redraw();
            return;
        }
        if browser.busy.is_some() {
            self.set_notice("Espera a que termine la operación actual de la fuente.");
            return;
        }
        let generation = self.plugin_browser_generation;
        if let Some(browser) = self.ui.plugin_browser.as_mut() {
            browser.query = query.clone();
            browser.submitted_query = query.clone();
            browser.search_kind = kind;
            browser.page = page;
            browser.query_focused = false;
            browser.loading = !append;
            browser.loading_more = append;
            browser.busy = Some(if append {
                "Cargando más resultados".into()
            } else {
                "Buscando".into()
            });
            browser.error = None;
            browser.notice = None;
            browser.retry = None;
            browser.detail = None;
            browser.detail_history.clear();
            browser.scroll = 0;
            if !append {
                browser.next_page = None;
            }
        }
        let core = Arc::clone(&self.core);
        let proxy = self.proxy.clone();
        let worker_id = plugin_id.clone();
        let worker_query = query.clone();
        let worker_kind = kind.api_value();
        match thread::Builder::new()
            .name("ciacco-ui-plugin-search".into())
            .spawn(move || {
                let result = core
                    .plugin_search(&worker_id, &worker_query, worker_kind, page)
                    .map_err(|error| error.to_string());
                let _ = proxy.send_event(UserEvent::PluginBrowserSearch {
                    generation,
                    plugin_id: worker_id,
                    kind,
                    page,
                    append,
                    result,
                });
            }) {
            Ok(handle) => self.plugin_browser_thread = Some(handle),
            Err(error) => {
                if let Some(browser) = self.ui.plugin_browser.as_mut() {
                    browser.loading = false;
                    browser.loading_more = false;
                    browser.busy = None;
                    browser.error = Some(format!("No se pudo iniciar la búsqueda: {error}"));
                    browser.retry = Some(PluginBrowserRetry::Search {
                        query,
                        kind,
                        page,
                        append,
                    });
                }
            }
        }
        self.redraw();
    }

    fn start_plugin_browser_more(&mut self) {
        let Some((busy, loading_more)) = self
            .ui
            .plugin_browser
            .as_ref()
            .map(|browser| (browser.busy.is_some(), browser.loading_more))
        else {
            return;
        };
        if busy {
            self.set_notice("Espera a que termine la operación actual de la fuente.");
            return;
        }
        if loading_more {
            return;
        }
        let Some(browser) = self.ui.plugin_browser.as_ref() else {
            return;
        };
        let Some(page) = browser.next_page else {
            return;
        };
        let query = if browser.submitted_query.trim().is_empty() {
            browser.query.trim().to_owned()
        } else {
            browser.submitted_query.clone()
        };
        if query.is_empty() {
            return;
        }
        let kind = browser.search_kind;
        self.start_plugin_browser_search_page(query, kind, page, true);
    }

    fn retry_plugin_browser(&mut self) {
        let Some(retry) = self
            .ui
            .plugin_browser
            .as_ref()
            .and_then(|browser| browser.retry.clone())
        else {
            return;
        };
        match retry {
            PluginBrowserRetry::Home => self.start_plugin_browser_home(),
            PluginBrowserRetry::Search {
                query,
                kind,
                page,
                append,
            } => self.start_plugin_browser_search_page(query, kind, page, append),
        }
    }

    fn set_plugin_browser_search_kind(&mut self, index: usize) {
        if self
            .ui
            .plugin_browser
            .as_ref()
            .is_some_and(|browser| browser.busy.is_some())
        {
            self.set_notice("Espera a que termine la operación actual de la fuente.");
            return;
        }
        if let Some(browser) = self.ui.plugin_browser.as_mut() {
            browser.search_kind = PluginSearchKind::from_index(index);
            browser.items.clear();
            browser.next_page = None;
            browser.submitted_query.clear();
            browser.page = 0;
            browser.scroll = 0;
            browser.detail = None;
            browser.detail_history.clear();
            browser.error = None;
            browser.retry = None;
            browser.notice = None;
        }
        self.redraw();
    }

    fn start_plugin_auth_action(&mut self, action: &'static str, background: bool) {
        let Some(browser) = self.ui.plugin_browser.as_ref() else {
            return;
        };
        if background {
            if browser.busy.is_some() {
                return;
            }
            if self
                .plugin_auth_poll_thread
                .as_ref()
                .is_some_and(|handle| !handle.is_finished())
            {
                return;
            }
            if let Some(handle) = self.plugin_auth_poll_thread.take() {
                let _ = handle.join();
            }
            self.plugin_auth_poll_at = None;
        } else if browser.busy.is_some() {
            self.set_notice("Espera a que termine la operación actual de la fuente.");
            return;
        } else {
            self.plugin_auth_poll_at = None;
            if self
                .plugin_auth_poll_thread
                .as_ref()
                .is_some_and(|handle| handle.is_finished())
            {
                if let Some(handle) = self.plugin_auth_poll_thread.take() {
                    let _ = handle.join();
                }
            }
        }
        let plugin_id = browser.plugin_id.clone();
        let generation = self.plugin_browser_generation;
        self.plugin_auth_request = self.plugin_auth_request.wrapping_add(1);
        let request = self.plugin_auth_request;
        let label = match action {
            "start" => "Iniciando sesión",
            "logout" => "Actualizando sesión",
            _ => "Consultando cuenta",
        };
        if !background {
            if let Some(browser) = self.ui.plugin_browser.as_mut() {
                browser.busy = Some(label.into());
                browser.error = None;
                browser.notice = None;
            }
        }
        let core = Arc::clone(&self.core);
        let proxy = self.proxy.clone();
        let worker_id = plugin_id.clone();
        let result = thread::Builder::new()
            .name("ciacco-ui-plugin-auth".into())
            .spawn(move || {
                let result = match action {
                    "start" => core.begin_plugin_auth(&worker_id),
                    "logout" => core.logout_plugin_auth(&worker_id),
                    _ => core.plugin_auth_status(&worker_id),
                }
                .map_err(|error| error.to_string());
                let _ = proxy.send_event(UserEvent::PluginBrowserAuth {
                    generation,
                    request,
                    plugin_id: worker_id,
                    background,
                    action,
                    result,
                });
            });
        match result {
            Ok(handle) => {
                if background {
                    self.plugin_auth_poll_thread = Some(handle);
                } else {
                    self.plugin_browser_thread = Some(handle);
                }
            }
            Err(error) => {
                if !background {
                    if let Some(browser) = self.ui.plugin_browser.as_mut() {
                        browser.busy = None;
                        browser.error = Some(format!("No se pudo consultar la cuenta: {error}"));
                    }
                } else if let Some(browser) = self.ui.plugin_browser.as_mut() {
                    browser.error = Some(format!("No se pudo consultar la cuenta: {error}"));
                }
            }
        }
        self.redraw();
    }

    fn set_plugin_browser_tab(&mut self, index: usize) {
        let tab = match index {
            0 => PluginBrowserTab::Home,
            1 => PluginBrowserTab::Search,
            _ => PluginBrowserTab::Account,
        };
        let Some(browser) = self.ui.plugin_browser.as_ref() else {
            return;
        };
        if browser.busy.is_some() {
            self.set_notice("Espera a que termine la operación actual de la fuente.");
            return;
        }
        if tab == PluginBrowserTab::Home
            && !self.plugin_browser_capability(
                &browser.plugin_id,
                ciacco_core::plugins::PluginCapability::Home,
            )
        {
            self.set_notice("Esta fuente no ofrece un catálogo de inicio.");
            return;
        }
        if tab == PluginBrowserTab::Search
            && !self.plugin_browser_capability(
                &browser.plugin_id,
                ciacco_core::plugins::PluginCapability::Search,
            )
        {
            self.set_notice("Esta fuente no anuncia búsqueda remota.");
            return;
        }
        if tab == PluginBrowserTab::Account
            && !self.plugin_browser_capability(
                &browser.plugin_id,
                ciacco_core::plugins::PluginCapability::Auth,
            )
        {
            self.set_notice("Esta fuente no ofrece inicio de sesión.");
            return;
        }
        if browser.tab == tab {
            if tab == PluginBrowserTab::Search {
                if let Some(browser) = self.ui.plugin_browser.as_mut() {
                    browser.query_focused = true;
                }
                self.redraw();
            }
            return;
        }
        self.plugin_browser_generation = self.plugin_browser_generation.wrapping_add(1);
        self.plugin_auth_request = self.plugin_auth_request.wrapping_add(1);
        self.plugin_detail_request = self.plugin_detail_request.wrapping_add(1);
        self.plugin_browser_thread = None;
        self.plugin_auth_poll_thread = None;
        self.plugin_auth_poll_at = None;
        if let Some(browser) = self.ui.plugin_browser.as_mut() {
            browser.tab = tab;
            browser.items.clear();
            browser.next_page = None;
            browser.retry = None;
            browser.detail = None;
            browser.detail_history.clear();
            browser.scroll = 0;
            browser.submitted_query.clear();
            browser.page = 0;
            browser.loading_more = false;
            browser.error = None;
            browser.notice = None;
            browser.busy = None;
            browser.loading = false;
            browser.query.clear();
            browser.query_focused = tab == PluginBrowserTab::Search;
        }
        match tab {
            PluginBrowserTab::Home => self.start_plugin_browser_home(),
            PluginBrowserTab::Search => self.redraw(),
            PluginBrowserTab::Account => self.start_plugin_auth_action("status", false),
        }
    }

    fn plugin_browser_capability(
        &self,
        plugin_id: &str,
        capability: ciacco_core::plugins::PluginCapability,
    ) -> bool {
        self.plugins
            .iter()
            .find(|plugin| {
                plugin.manifest.id == plugin_id && views::settings::plugin_connected(plugin)
            })
            .is_some_and(|plugin| plugin.manifest.capabilities.contains(&capability))
    }

    fn plugin_browser_download_allowed(&self, plugin_id: &str) -> bool {
        self.plugins
            .iter()
            .find(|plugin| {
                plugin.manifest.id == plugin_id && views::settings::plugin_connected(plugin)
            })
            .is_some_and(|plugin| {
                plugin
                    .manifest
                    .capabilities
                    .contains(&ciacco_core::plugins::PluginCapability::Download)
                    && !plugin.manifest.session_only
            })
    }

    fn plugin_browser_item(&self, index: usize) -> Option<PluginSearchItem> {
        let browser = self.ui.plugin_browser.as_ref()?;
        let items = browser
            .detail
            .as_ref()
            .map(|detail| detail.items.as_slice())
            .unwrap_or(browser.items.as_slice());
        items.get(index).cloned()
    }

    fn plugin_browser_import_guard(
        &self,
        plugin_id: &str,
        kind: PluginBrowserImportKind,
    ) -> Result<(), String> {
        let Some(plugin) = self.plugins.iter().find(|plugin| {
            plugin.manifest.id == plugin_id && views::settings::plugin_connected(plugin)
        }) else {
            return Err("Conecta el plugin antes de importar.".into());
        };
        let capability = match kind {
            PluginBrowserImportKind::Playlists => {
                ciacco_core::plugins::PluginCapability::ImportPlaylists
            }
            PluginBrowserImportKind::Likes => ciacco_core::plugins::PluginCapability::ImportLikes,
            PluginBrowserImportKind::Subscriptions => {
                ciacco_core::plugins::PluginCapability::ImportSubscriptions
            }
        };
        if !plugin.manifest.capabilities.contains(&capability) {
            return Err("Esta fuente no permite este tipo de importación.".into());
        }
        let Some(browser) = self.ui.plugin_browser.as_ref() else {
            return Err("El navegador de la fuente no está abierto.".into());
        };
        let Some(auth) = browser.auth.as_ref() else {
            return Err("Consulta primero el estado de la cuenta en esta fuente.".into());
        };
        if !auth.authenticated {
            return Err("Inicia sesión en la fuente antes de importar.".into());
        }
        if auth.library_import_available != Some(true) {
            return Err(
                "La fuente no ofrece acceso a tu biblioteca de cuenta para importar.".into(),
            );
        }
        Ok(())
    }

    fn start_plugin_browser_import(&mut self, kind: PluginBrowserImportKind) {
        let Some(browser) = self.ui.plugin_browser.as_ref() else {
            return;
        };
        let plugin_id = browser.plugin_id.clone();
        if let Err(error) = self.plugin_browser_import_guard(&plugin_id, kind) {
            if let Some(browser) = self.ui.plugin_browser.as_mut() {
                browser.error = Some(error);
            }
            self.redraw();
            return;
        }
        if browser.busy.is_some() {
            self.set_notice("Espera a que termine la operación actual de la fuente.");
            return;
        }
        let generation = self.plugin_browser_generation;
        let (busy, action_kind) = match kind {
            PluginBrowserImportKind::Playlists => ("Importando listas", "Importación de listas"),
            PluginBrowserImportKind::Likes => ("Importando gustos", "Importación de gustos"),
            PluginBrowserImportKind::Subscriptions => {
                ("Importando suscripciones", "Importación de suscripciones")
            }
        };
        if let Some(browser) = self.ui.plugin_browser.as_mut() {
            browser.busy = Some(busy.into());
            browser.error = None;
            browser.notice = None;
        }
        let core = Arc::clone(&self.core);
        let proxy = self.proxy.clone();
        let worker_id = plugin_id.clone();
        match thread::Builder::new()
            .name("ciacco-ui-plugin-import".into())
            .spawn(move || {
                let result = (|| -> Result<String, String> {
                    match kind {
                        PluginBrowserImportKind::Likes => {
                            let report = core
                                .import_plugin_likes_all(&worker_id)
                                .map_err(|error| error.to_string())?;
                            let mut message = format!(
                                "Gustos importados: {} pistas ({} locales, {} solo remotas).",
                                report.total_tracks, report.loved_local, report.remote_only
                            );
                            if report.incomplete {
                                message.push_str(" La fuente no entregó todas las páginas.");
                            }
                            return Ok(message);
                        }
                        PluginBrowserImportKind::Subscriptions => {
                            let report = core
                                .import_plugin_subscriptions_all(&worker_id)
                                .map_err(|error| error.to_string())?;
                            let mut message = format!(
                                "Suscripciones importadas: {} artistas, {} pistas ({} locales, {} solo remotas). Lista: {}.",
                                report.artist_count,
                                report.total_tracks,
                                report.matched_local,
                                report.remote_only,
                                report.playlist_name
                            );
                            if report.incomplete {
                                message.push_str(" La fuente no entregó todas las páginas.");
                            }
                            return Ok(message);
                        }
                        PluginBrowserImportKind::Playlists => {}
                    }
                    let mut page = 0_u32;
                    let mut imported = 0_usize;
                    let mut total_tracks = 0_usize;
                    let mut incomplete = false;
                    let mut limit_reached = false;
                    loop {
                        let library = core
                            .plugin_user_library_page(
                                &worker_id,
                                ciacco_core::plugins::PluginUserLibraryKind::Playlists,
                                page,
                            )
                            .map_err(|error| error.to_string())?;
                        let ciacco_core::plugins::PluginUserLibraryPage::Playlists(playlists) =
                            library
                        else {
                            break;
                        };
                        for playlist in &playlists.playlists {
                            let report = core
                                .import_plugin_playlist(&worker_id, &playlist.remote_id, None)
                                .map_err(|error| error.to_string())?;
                            imported += 1;
                            total_tracks += report.total_tracks;
                            incomplete |= report.incomplete;
                        }
                        match playlists.next_page {
                            Some(next) if next > page => {
                                if imported >= 200 || page >= 50 {
                                    limit_reached = true;
                                    break;
                                }
                                page = next;
                            }
                            _ => break,
                        }
                    }
                    let mut message =
                        format!("Listas importadas: {} ({} pistas).", imported, total_tracks);
                    if incomplete {
                        message.push_str(" Alguna lista quedó incompleta en la fuente.");
                    }
                    if limit_reached {
                        message.push_str(
                            " La importación se detuvo en el límite de 200 listas o 50 páginas.",
                        );
                    }
                    Ok(message)
                })();
                let reload_library = true;
                let _ = proxy.send_event(UserEvent::PluginBrowserTask {
                    generation,
                    plugin_id: worker_id,
                    kind: action_kind,
                    result,
                    reload_library,
                });
            }) {
            Ok(handle) => self.plugin_browser_thread = Some(handle),
            Err(error) => {
                if let Some(browser) = self.ui.plugin_browser.as_mut() {
                    browser.busy = None;
                    browser.error = Some(format!("No se pudo iniciar la importación: {error}"));
                }
            }
        }
        self.redraw();
    }

    fn begin_plugin_download_state(&mut self, label: String) -> Option<(String, u64, u64)> {
        let browser = self.ui.plugin_browser.as_ref()?;
        let plugin_id = browser.plugin_id.clone();
        let generation = self.plugin_browser_generation;
        self.plugin_download_request = self.plugin_download_request.wrapping_add(1);
        let request = self.plugin_download_request;
        self.plugin_download_known_jobs = self
            .core
            .jobs
            .list()
            .into_iter()
            .map(|job| job.id)
            .collect();
        self.plugin_download_cancel_pending = false;
        self.plugin_download_orphan_until = None;
        if let Some(browser) = self.ui.plugin_browser.as_mut() {
            browser.download = Some(PluginDownloadState {
                request,
                label,
                job_id: None,
                progress_permille: 0,
                message: "Preparando descarga…".into(),
                status: PluginDownloadStatus::Running,
                error: None,
            });
            browser.error = None;
            browser.notice = None;
        }
        Some((plugin_id, generation, request))
    }

    fn start_plugin_browser_download(&mut self, index: usize) {
        let Some(PluginSearchItem::Track(track)) = self.plugin_browser_item(index) else {
            return;
        };
        let Some(browser) = self.ui.plugin_browser.as_ref() else {
            return;
        };
        if browser.busy.is_some()
            || browser
                .download
                .as_ref()
                .is_some_and(PluginDownloadState::is_active)
            || self.plugin_download_orphan_until.is_some()
        {
            self.set_notice("Espera a que termine la operación actual de la fuente.");
            return;
        }
        let plugin_id = browser.plugin_id.clone();
        if !self.plugin_browser_download_allowed(&plugin_id) {
            if let Some(browser) = self.ui.plugin_browser.as_mut() {
                browser.error =
                    Some("Esta fuente no permite descargas persistentes desde la interfaz.".into());
                browser.retry = None;
            }
            self.redraw();
            return;
        }
        let label = if track.title.trim().is_empty() {
            track.remote_id.clone()
        } else {
            track.title.trim().to_owned()
        };
        let Some((plugin_id, _generation, request)) =
            self.begin_plugin_download_state(label.clone())
        else {
            return;
        };
        if let Some(handle) = self.plugin_download_thread.take() {
            if handle.is_finished() {
                let _ = handle.join();
            }
        }
        let core = Arc::clone(&self.core);
        let proxy = self.proxy.clone();
        let worker_id = plugin_id.clone();
        match thread::Builder::new()
            .name("ciacco-ui-plugin-download".into())
            .spawn(move || {
                let result = core
                    .download_plugin_track(&worker_id, &track, None)
                    .map(|report| {
                        format!(
                            "Descarga completada: {} ({:.1} KiB).",
                            label,
                            report.bytes_written as f64 / 1024.0
                        )
                    })
                    .map_err(|error| error.to_string());
                let reload_library = result.is_ok();
                let _ = proxy.send_event(UserEvent::PluginBrowserDownload {
                    request,
                    plugin_id: worker_id,
                    result,
                    reload_library,
                });
            }) {
            Ok(handle) => {
                self.plugin_download_thread = Some(handle);
                self.plugin_download_poll_at = Some(Instant::now() + Duration::from_millis(80));
            }
            Err(error) => {
                let message = format!("No se pudo iniciar la descarga: {error}");
                if let Some(browser) = self.ui.plugin_browser.as_mut() {
                    browser.error = Some(message.clone());
                    browser.retry = None;
                    if let Some(download) = browser.download.as_mut() {
                        download.status = PluginDownloadStatus::Failed;
                        download.message = "Descarga fallida.".into();
                        download.error = Some(message);
                    }
                }
            }
        }
        self.redraw();
    }

    fn start_plugin_browser_album_download(&mut self) {
        if self
            .ui
            .plugin_browser
            .as_ref()
            .and_then(|browser| browser.detail.as_ref())
            .is_some_and(|detail| detail.kind == PluginDetailKind::Album && detail.partial)
        {
            if let Some(browser) = self.ui.plugin_browser.as_mut() {
                browser.error = Some(
                    "El álbum está incompleto; no se puede guardar como álbum completo.".into(),
                );
                browser.retry = None;
            }
            self.redraw();
            return;
        }
        let Some((remote_id, label)) = self
            .ui
            .plugin_browser
            .as_ref()
            .and_then(|browser| browser.detail.as_ref())
            .filter(|detail| detail.kind == PluginDetailKind::Album)
            .map(|detail| {
                (
                    detail.remote_id.clone(),
                    if detail.title.trim().is_empty() {
                        detail.remote_id.clone()
                    } else {
                        detail.title.clone()
                    },
                )
            })
        else {
            return;
        };
        let Some(browser) = self.ui.plugin_browser.as_ref() else {
            return;
        };
        if browser.busy.is_some()
            || browser
                .download
                .as_ref()
                .is_some_and(PluginDownloadState::is_active)
            || self.plugin_download_orphan_until.is_some()
        {
            self.set_notice("Espera a que termine la operación actual de la fuente.");
            return;
        }
        let plugin_id = browser.plugin_id.clone();
        if !self.plugin_browser_download_allowed(&plugin_id) {
            if let Some(browser) = self.ui.plugin_browser.as_mut() {
                browser.error =
                    Some("Esta fuente no permite guardar álbumes desde la interfaz.".into());
                browser.retry = None;
            }
            self.redraw();
            return;
        }
        let Some((plugin_id, _generation, request)) =
            self.begin_plugin_download_state(label.clone())
        else {
            return;
        };
        if let Some(handle) = self.plugin_download_thread.take() {
            if handle.is_finished() {
                let _ = handle.join();
            }
        }
        let core = Arc::clone(&self.core);
        let proxy = self.proxy.clone();
        let worker_id = plugin_id.clone();
        match thread::Builder::new()
            .name("ciacco-ui-plugin-album-download".into())
            .spawn(move || {
                let result = core
                    .download_plugin_album(&worker_id, &remote_id, None)
                    .map_err(|error| error.to_string())
                    .and_then(|report| {
                        if report.cancelled {
                            Err("Descarga cancelada.".into())
                        } else {
                            let mut message = format!(
                                "Álbum guardado: {} ({}/{} pistas; {} reutilizadas).",
                                label,
                                report.downloaded + report.reused,
                                report.requested,
                                report.reused
                            );
                            if report.failed > 0 {
                                message.push_str(&format!(" {} pistas fallaron.", report.failed));
                            }
                            Ok(message)
                        }
                    });
                let reload_library = result.is_ok();
                let _ = proxy.send_event(UserEvent::PluginBrowserDownload {
                    request,
                    plugin_id: worker_id,
                    result,
                    reload_library,
                });
            }) {
            Ok(handle) => {
                self.plugin_download_thread = Some(handle);
                self.plugin_download_poll_at = Some(Instant::now() + Duration::from_millis(80));
            }
            Err(error) => {
                let message = format!("No se pudo iniciar la descarga del álbum: {error}");
                if let Some(browser) = self.ui.plugin_browser.as_mut() {
                    browser.error = Some(message.clone());
                    if let Some(download) = browser.download.as_mut() {
                        download.status = PluginDownloadStatus::Failed;
                        download.message = "Descarga fallida.".into();
                        download.error = Some(message);
                    }
                }
            }
        }
        self.redraw();
    }

    fn cancel_plugin_browser_download(&mut self) {
        let Some(browser) = self.ui.plugin_browser.as_ref() else {
            return;
        };
        let Some(download) = browser.download.as_ref().filter(|d| d.is_active()) else {
            return;
        };
        let job_id = download.job_id.clone();
        let now = Instant::now();
        self.plugin_download_cancel_pending = true;
        if let Some(job_id) = job_id {
            self.core.cancel_job(&job_id);
            if !self.plugin_download_known_jobs.contains(&job_id) {
                self.plugin_download_known_jobs.push(job_id);
            }
        }
        if let Some(download) = self
            .ui
            .plugin_browser
            .as_mut()
            .and_then(|browser| browser.download.as_mut())
        {
            download.message = "Cancelando descarga…".into();
        }
        self.plugin_download_poll_at = Some(now + Duration::from_millis(60));
        self.redraw();
    }

    fn dismiss_plugin_browser_download(&mut self) {
        if let Some(browser) = self.ui.plugin_browser.as_mut() {
            if browser
                .download
                .as_ref()
                .is_some_and(PluginDownloadState::is_active)
            {
                return;
            }
            browser.download = None;
        }
        self.redraw();
    }

    fn adopt_plugin_download_job(&mut self) {
        let Some(browser) = self.ui.plugin_browser.as_ref() else {
            return;
        };
        if browser
            .download
            .as_ref()
            .is_none_or(|download| !download.is_active() || download.job_id.is_some())
        {
            return;
        }
        let candidate = self.core.jobs.list().into_iter().find(|job| {
            matches!(
                job.kind.as_str(),
                "plugin_download" | "plugin_album_download"
            ) && !self.plugin_download_known_jobs.contains(&job.id)
        });
        let Some(job) = candidate else {
            return;
        };
        self.plugin_download_known_jobs.push(job.id.clone());
        let cancel_pending = self.plugin_download_cancel_pending;
        if cancel_pending {
            self.core.cancel_job(&job.id);
        }
        let terminal = job.state.is_terminal();
        if let Some(download) = self
            .ui
            .plugin_browser
            .as_mut()
            .and_then(|browser| browser.download.as_mut())
        {
            download.job_id = Some(job.id.clone());
            download.progress_permille = (job.progress.clamp(0.0, 1.0) * 1000.0).round() as u16;
            if !job.message.trim().is_empty() {
                download.message = job.message.clone();
            } else if cancel_pending && !terminal {
                download.message = "Cancelando descarga…".into();
            }
        }
        if terminal {
            self.apply_plugin_download_job(job);
        }
    }

    fn apply_plugin_download_job(&mut self, job: Job) {
        let Some(download) = self
            .ui
            .plugin_browser
            .as_mut()
            .and_then(|browser| browser.download.as_mut())
        else {
            return;
        };
        if download.job_id.as_deref() != Some(job.id.as_str()) {
            return;
        }
        download.progress_permille = (job.progress.clamp(0.0, 1.0) * 1000.0).round() as u16;
        if !job.message.trim().is_empty() {
            download.message = job.message;
        }
        match job.state {
            JobState::Queued | JobState::Running => {}
            JobState::Done => {
                download.status = PluginDownloadStatus::Done;
                download.progress_permille = 1000;
                download.error = None;
            }
            JobState::Failed => {
                download.status = PluginDownloadStatus::Failed;
                download.error = Some(
                    job.error
                        .unwrap_or_else(|| "La descarga terminó con error.".into()),
                );
                download.message = "Descarga fallida.".into();
            }
            JobState::Cancelled => {
                download.status = PluginDownloadStatus::Cancelled;
                download.error = None;
                download.message = "Descarga cancelada.".into();
            }
        }
    }

    fn poll_plugin_browser_download(&mut self, now: Instant) {
        if self.plugin_download_orphan_until.is_some() {
            self.poll_plugin_download_orphan(now);
            return;
        }
        let active = self
            .ui
            .plugin_browser
            .as_ref()
            .and_then(|browser| browser.download.as_ref())
            .is_some_and(PluginDownloadState::is_active);
        if !active {
            self.plugin_download_poll_at = None;
            return;
        }
        self.adopt_plugin_download_job();
        let job_id = self
            .ui
            .plugin_browser
            .as_ref()
            .and_then(|browser| browser.download.as_ref())
            .and_then(|download| download.job_id.clone());
        if let Some(job_id) = job_id.as_deref() {
            if self.plugin_download_cancel_pending {
                self.core.cancel_job(job_id);
            }
            if let Some(job) = self.core.jobs.get(job_id) {
                self.apply_plugin_download_job(job);
            }
        }
        let still_active = self
            .ui
            .plugin_browser
            .as_ref()
            .and_then(|browser| browser.download.as_ref())
            .is_some_and(PluginDownloadState::is_active);
        if still_active {
            let delay = if job_id.is_some() { 250 } else { 80 };
            self.plugin_download_poll_at = Some(now + Duration::from_millis(delay));
        } else {
            self.plugin_download_poll_at = None;
        }
    }

    fn poll_plugin_download_orphan(&mut self, now: Instant) {
        let Some(deadline) = self.plugin_download_orphan_until else {
            return;
        };
        let unknown: Vec<String> = self
            .core
            .jobs
            .list()
            .into_iter()
            .filter(|job| {
                matches!(
                    job.kind.as_str(),
                    "plugin_download" | "plugin_album_download"
                ) && !self.plugin_download_known_jobs.contains(&job.id)
            })
            .map(|job| job.id)
            .collect();
        if !unknown.is_empty() {
            for job_id in unknown {
                self.plugin_download_known_jobs.push(job_id.clone());
                self.core.cancel_job(&job_id);
            }
            self.plugin_download_orphan_until = None;
            self.plugin_download_poll_at = None;
            self.plugin_download_cancel_pending = false;
            self.plugin_download_known_jobs.clear();
            self.redraw();
            return;
        }
        let worker_running = self
            .plugin_download_thread
            .as_ref()
            .is_some_and(|handle| !handle.is_finished());
        if now >= deadline && !worker_running {
            self.plugin_download_orphan_until = None;
            self.plugin_download_poll_at = None;
            self.plugin_download_cancel_pending = false;
            self.plugin_download_known_jobs.clear();
        } else {
            self.plugin_download_poll_at = Some(now + Duration::from_millis(80));
        }
    }

    fn start_plugin_browser_play(&mut self, index: usize) {
        let Some(PluginSearchItem::Track(track)) = self.plugin_browser_item(index) else {
            return;
        };
        self.spawn_plugin_browser_play(vec![track], false);
    }

    fn start_plugin_browser_play_all(&mut self) {
        let tracks: Vec<PluginTrack> = self
            .ui
            .plugin_browser
            .as_ref()
            .and_then(|browser| browser.detail.as_ref())
            .map(|detail| {
                detail
                    .items
                    .iter()
                    .filter_map(|item| match item {
                        PluginSearchItem::Track(track) => Some(track.clone()),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        if tracks.is_empty() {
            if let Some(browser) = self.ui.plugin_browser.as_mut() {
                browser.error = Some("Este detalle no contiene pistas reproducibles.".into());
                browser.retry = None;
            }
            self.redraw();
            return;
        }
        self.spawn_plugin_browser_play(tracks, true);
    }

    fn spawn_plugin_browser_play(&mut self, tracks: Vec<PluginTrack>, queue: bool) {
        let Some(browser) = self.ui.plugin_browser.as_ref() else {
            return;
        };
        if browser.busy.is_some() {
            self.set_notice("Espera a que termine la operación actual de la fuente.");
            return;
        }
        let plugin_id = browser.plugin_id.clone();
        if !self
            .plugin_browser_capability(&plugin_id, ciacco_core::plugins::PluginCapability::Stream)
        {
            if let Some(browser) = self.ui.plugin_browser.as_mut() {
                browser.error = Some("Esta fuente no permite reproducir audio.".into());
                browser.retry = None;
            }
            self.redraw();
            return;
        }
        let models: Vec<Track> = tracks
            .iter()
            .map(|track| plugin_track_model(&plugin_id, track))
            .collect();
        let generation = self.plugin_browser_generation;
        if let Some(browser) = self.ui.plugin_browser.as_mut() {
            browser.busy = Some("Preparando reproducción".into());
            browser.error = None;
            browser.notice = None;
        }
        let core = Arc::clone(&self.core);
        let proxy = self.proxy.clone();
        let worker_id = plugin_id.clone();
        match thread::Builder::new()
            .name("ciacco-ui-plugin-play".into())
            .spawn(move || {
                let result = if queue {
                    core.player
                        .begin_plugin_queue(models, 0)
                        .and_then(|request| request.finish())
                        .map(|_| ())
                } else {
                    let Some(model) = models.into_iter().next() else {
                        let _ = proxy.send_event(UserEvent::PluginBrowserPlayed {
                            generation,
                            plugin_id: worker_id,
                            result: Err("No hay pista para reproducir.".into()),
                        });
                        return;
                    };
                    core.player
                        .begin_plugin_play_now(model)
                        .and_then(|request| request.finish())
                        .map(|_| ())
                }
                .map_err(|error| error.to_string());
                let _ = proxy.send_event(UserEvent::PluginBrowserPlayed {
                    generation,
                    plugin_id: worker_id,
                    result,
                });
            }) {
            Ok(handle) => self.plugin_browser_thread = Some(handle),
            Err(error) => {
                if let Some(browser) = self.ui.plugin_browser.as_mut() {
                    browser.busy = None;
                    browser.error = Some(format!("No se pudo iniciar la reproducción: {error}"));
                    browser.retry = None;
                }
            }
        }
        self.redraw();
    }

    fn open_plugin_browser_detail(
        &mut self,
        kind: PluginDetailKind,
        remote_id: String,
        radio_kind: &'static str,
        title: String,
        subtitle: String,
    ) {
        let Some(browser) = self.ui.plugin_browser.as_ref() else {
            return;
        };
        let plugin_id = browser.plugin_id.clone();
        if !self
            .plugin_browser_capability(&plugin_id, ciacco_core::plugins::PluginCapability::Search)
        {
            if let Some(browser) = self.ui.plugin_browser.as_mut() {
                browser.error = Some("Esta fuente no permite abrir detalles remotos.".into());
                browser.retry = None;
            }
            self.redraw();
            return;
        }
        if browser.busy.is_some() {
            self.set_notice("Espera a que termine la operación actual de la fuente.");
            return;
        }
        if let Some(browser) = self.ui.plugin_browser.as_mut() {
            if let Some(previous) = browser.detail.take() {
                browser.detail_history.push(previous);
            } else {
                browser.detail_history.clear();
            }
            browser.detail = Some(PluginDetailState {
                kind,
                remote_id,
                radio_kind: radio_kind.to_owned(),
                title,
                subtitle,
                loading: true,
                ..Default::default()
            });
            browser.scroll = 0;
            browser.retry = None;
            browser.error = None;
            browser.notice = None;
            browser.query_focused = false;
        }
        self.request_plugin_detail_page(0, false);
    }

    fn close_plugin_browser_detail(&mut self) {
        self.plugin_detail_request = self.plugin_detail_request.wrapping_add(1);
        if let Some(browser) = self.ui.plugin_browser.as_mut() {
            browser.detail = browser.detail_history.pop();
            browser.scroll = 0;
            browser.retry = None;
            browser.busy = None;
            browser.error = None;
            browser.notice = None;
        }
        self.redraw();
    }

    fn request_plugin_detail_page(&mut self, page: u32, append: bool) {
        let Some(browser) = self.ui.plugin_browser.as_ref() else {
            return;
        };
        let Some(detail) = browser.detail.as_ref() else {
            return;
        };
        let plugin_id = browser.plugin_id.clone();
        let kind = detail.kind;
        let remote_id = detail.remote_id.clone();
        let radio_kind = detail.radio_kind.clone();
        let fallback_title = detail.title.clone();
        let fallback_subtitle = detail.subtitle.clone();
        let generation = self.plugin_browser_generation;
        let artist_tracks = self.plugin_browser_capability(
            &plugin_id,
            ciacco_core::plugins::PluginCapability::ArtistTracks,
        );
        self.plugin_detail_request = self.plugin_detail_request.wrapping_add(1);
        let request = self.plugin_detail_request;
        if let Some(browser) = self.ui.plugin_browser.as_mut() {
            if let Some(detail) = browser.detail.as_mut() {
                detail.error = None;
                detail.retry_page = None;
                detail.retry_append = false;
                if append {
                    detail.loading_more = true;
                } else {
                    detail.loading = true;
                    detail.loading_more = false;
                    detail.next_page = None;
                }
            }
            browser.busy = Some(if append {
                "Cargando más del detalle".into()
            } else {
                "Cargando detalle".into()
            });
            browser.error = None;
            browser.notice = None;
        }
        let core = Arc::clone(&self.core);
        let proxy = self.proxy.clone();
        let worker_id = plugin_id.clone();
        match thread::Builder::new()
            .name("ciacco-ui-plugin-detail".into())
            .spawn(move || {
                let result = fetch_plugin_detail(
                    &core,
                    &worker_id,
                    kind,
                    &remote_id,
                    &radio_kind,
                    page,
                    append,
                    artist_tracks,
                    &fallback_title,
                    &fallback_subtitle,
                );
                let _ = proxy.send_event(UserEvent::PluginBrowserDetail {
                    generation,
                    plugin_id: worker_id,
                    request,
                    page,
                    append,
                    result,
                });
            }) {
            Ok(handle) => self.plugin_browser_thread = Some(handle),
            Err(error) => {
                if let Some(browser) = self.ui.plugin_browser.as_mut() {
                    browser.busy = None;
                    if let Some(detail) = browser.detail.as_mut() {
                        detail.loading = false;
                        detail.loading_more = false;
                        detail.error = Some(format!("No se pudo iniciar el detalle: {error}"));
                        detail.retry_page = Some(page);
                        detail.retry_append = append;
                    }
                }
            }
        }
        self.redraw();
    }

    fn retry_plugin_browser_detail(&mut self) {
        let Some((page, append)) = self
            .ui
            .plugin_browser
            .as_ref()
            .and_then(|browser| browser.detail.as_ref())
            .and_then(|detail| detail.retry_page.map(|page| (page, detail.retry_append)))
        else {
            return;
        };
        let busy = self.ui.plugin_browser.as_ref().is_some_and(|browser| {
            browser.busy.is_some()
                || browser
                    .detail
                    .as_ref()
                    .is_some_and(|detail| detail.loading || detail.loading_more)
        });
        if busy {
            self.set_notice("Espera a que termine la operación actual de la fuente.");
            return;
        }
        self.request_plugin_detail_page(page, append);
    }

    fn start_plugin_browser_detail_more(&mut self) {
        let Some(page) = self
            .ui
            .plugin_browser
            .as_ref()
            .and_then(|browser| browser.detail.as_ref())
            .and_then(|detail| detail.next_page)
        else {
            return;
        };
        let busy = self.ui.plugin_browser.as_ref().is_some_and(|browser| {
            browser.busy.is_some()
                || browser
                    .detail
                    .as_ref()
                    .is_some_and(|detail| detail.loading || detail.loading_more)
        });
        if busy {
            self.set_notice("Espera a que termine la operación actual de la fuente.");
            return;
        }
        self.request_plugin_detail_page(page, true);
    }

    fn open_plugin_browser_item(&mut self, index: usize) {
        let Some(item) = self.plugin_browser_item(index) else {
            return;
        };
        match item {
            PluginSearchItem::Track(_) => self.start_plugin_browser_play(index),
            PluginSearchItem::Album(album) => {
                let subtitle = album.artists.join(", ");
                self.open_plugin_browser_detail(
                    PluginDetailKind::Album,
                    album.remote_id,
                    "",
                    nonempty_or(album.title, "Álbum remoto".into()),
                    if subtitle.is_empty() {
                        "Álbum remoto".into()
                    } else {
                        subtitle
                    },
                );
            }
            PluginSearchItem::Artist(artist) => self.open_plugin_browser_detail(
                PluginDetailKind::Artist,
                artist.remote_id,
                "artist",
                nonempty_or(artist.name, "Artista remoto".into()),
                "Artista remoto".into(),
            ),
            PluginSearchItem::Playlist(playlist) => {
                let subtitle = playlist
                    .track_count
                    .map(|count| format!("Lista remota · {count} pistas"))
                    .unwrap_or_else(|| "Lista remota".into());
                self.open_plugin_browser_detail(
                    PluginDetailKind::Playlist,
                    playlist.remote_id,
                    "playlist",
                    nonempty_or(playlist.title, "Lista remota".into()),
                    subtitle,
                );
            }
        }
    }

    fn open_plugin_browser_track_related(&mut self, index: usize) {
        let Some(PluginSearchItem::Track(track)) = self.plugin_browser_item(index) else {
            return;
        };
        let title = nonempty_or(track.title, track.remote_id.clone());
        self.open_plugin_browser_detail(
            PluginDetailKind::Related,
            track.remote_id,
            "",
            format!("Relacionados · {title}"),
            "Pistas, versiones y colecciones relacionadas".into(),
        );
    }

    fn open_plugin_browser_track_radio(&mut self, index: usize) {
        let Some(PluginSearchItem::Track(track)) = self.plugin_browser_item(index) else {
            return;
        };
        let title = nonempty_or(track.title, track.remote_id.clone());
        self.open_plugin_browser_detail(
            PluginDetailKind::Radio,
            track.remote_id,
            "track",
            format!("Radio · {title}"),
            "Pistas de radio de la fuente".into(),
        );
    }

    fn open_plugin_browser_detail_related(&mut self) {
        let Some((kind, remote_id, title)) = self
            .ui
            .plugin_browser
            .as_ref()
            .and_then(|browser| browser.detail.as_ref())
            .map(|detail| (detail.kind, detail.remote_id.clone(), detail.title.clone()))
        else {
            return;
        };
        if matches!(kind, PluginDetailKind::Related | PluginDetailKind::Radio) {
            return;
        }
        self.open_plugin_browser_detail(
            PluginDetailKind::Related,
            remote_id,
            "",
            format!(
                "Relacionados · {}",
                nonempty_or(title, "Fuente remota".into())
            ),
            "Pistas, versiones y colecciones relacionadas".into(),
        );
    }

    fn open_plugin_browser_detail_radio(&mut self) {
        let Some(browser) = self.ui.plugin_browser.as_ref() else {
            return;
        };
        let Some(detail) = browser.detail.as_ref() else {
            return;
        };
        let (remote_id, radio_kind) = match detail.kind {
            PluginDetailKind::Artist => (detail.remote_id.clone(), "artist"),
            PluginDetailKind::Playlist => (detail.remote_id.clone(), "playlist"),
            PluginDetailKind::Album | PluginDetailKind::Related => {
                let Some(track_id) = detail.items.iter().find_map(|item| match item {
                    PluginSearchItem::Track(track) => Some(track.remote_id.clone()),
                    _ => None,
                }) else {
                    return;
                };
                (track_id, "track")
            }
            PluginDetailKind::Radio => return,
        };
        let title = detail.title.clone();
        self.open_plugin_browser_detail(
            PluginDetailKind::Radio,
            remote_id,
            radio_kind,
            format!("Radio · {}", nonempty_or(title, "Fuente remota".into())),
            "Pistas de radio de la fuente".into(),
        );
    }

    fn copy_plugin_auth_code(&mut self) {
        let Some(code) = self
            .ui
            .plugin_browser
            .as_ref()
            .and_then(|browser| browser.auth.as_ref())
            .and_then(|auth| auth.user_code.clone())
        else {
            return;
        };
        match self.clipboard.write_text(&code) {
            Ok(()) => {
                if let Some(browser) = self.ui.plugin_browser.as_mut() {
                    browser.notice = Some("Código copiado al portapapeles.".into());
                    browser.error = None;
                }
            }
            Err(error) => {
                if let Some(browser) = self.ui.plugin_browser.as_mut() {
                    browser.error = Some(format!("No se pudo copiar el código: {error}"));
                    browser.retry = None;
                }
            }
        }
        self.redraw();
    }

    fn open_plugin_auth_url(&mut self) {
        let Some(url) = self
            .ui
            .plugin_browser
            .as_ref()
            .and_then(|browser| browser.auth.as_ref())
            .and_then(|auth| auth.verification_url.clone())
        else {
            return;
        };
        if !is_safe_verification_url(&url) {
            if let Some(browser) = self.ui.plugin_browser.as_mut() {
                browser.error = Some(
                    "La fuente entregó una URL de verificación no permitida; no se abrió.".into(),
                );
            }
            self.redraw();
            return;
        }
        let memory_mode = std::env::var("CIACCO_UI_OPEN_URL")
            .is_ok_and(|value| value.eq_ignore_ascii_case("memory"));
        if memory_mode {
            if let Some(browser) = self.ui.plugin_browser.as_mut() {
                browser.notice = Some(format!("URL de verificación (modo QA): {url}"));
                browser.error = None;
            }
            self.redraw();
            return;
        }
        match open_external_url(&url) {
            Ok(()) => {
                if let Some(browser) = self.ui.plugin_browser.as_mut() {
                    browser.notice = Some("URL de verificación abierta en el navegador.".into());
                    browser.error = None;
                }
            }
            Err(error) => {
                if let Some(browser) = self.ui.plugin_browser.as_mut() {
                    browser.error = Some(format!("No se pudo abrir la URL: {error}"));
                    browser.retry = None;
                }
            }
        }
        self.redraw();
    }

    fn start_plugin_connection(&mut self, plugin_id: &str, connect: bool, action: &str) {
        if self.plugin_busy.is_some() {
            self.set_notice("Ya hay una operación de plugins en curso.");
            return;
        }
        self.plugin_busy = Some(plugin_id.to_owned());
        let core = Arc::clone(&self.core);
        let proxy = self.proxy.clone();
        let worker_id = plugin_id.to_owned();
        let worker_action = action.to_owned();
        match thread::Builder::new()
            .name("ciacco-ui-plugin-connection".into())
            .spawn(move || {
                let result = if connect {
                    core.connect_plugin(&worker_id)
                        .map_err(|error| error.to_string())
                } else {
                    core.set_plugin_enabled(&worker_id, false)
                        .map_err(|error| error.to_string())
                };
                let _ = proxy.send_event(UserEvent::PluginOperationFinished {
                    plugin_id: worker_id,
                    action: worker_action,
                    result: Box::new(result),
                });
            }) {
            Ok(handle) => self.plugin_operation_thread = Some(handle),
            Err(error) => {
                self.plugin_busy = None;
                self.set_notice(format!(
                    "No se pudo iniciar la operación del plugin: {error}"
                ));
            }
        }
        self.redraw();
    }

    fn queue_plugin_service_resume(&mut self) {
        if !self.settings.internet_enabled {
            self.plugin_resume_checked = false;
            self.plugin_resume_queue.clear();
            return;
        }
        if self.plugin_resume_checked {
            self.drain_plugin_service_resume();
            return;
        }
        self.plugin_resume_checked = true;
        let pending: Vec<String> = self
            .plugins
            .iter()
            .filter(|plugin| {
                plugin.enabled
                    && plugin.manifest.service.is_some()
                    && plugin.service.as_ref().is_some_and(|service| {
                        service.installed
                            && service.state != ciacco_core::plugins::PluginServiceState::Running
                    })
            })
            .map(|plugin| plugin.manifest.id.clone())
            .collect();
        for plugin_id in pending {
            if !self.plugin_resume_queue.contains(&plugin_id) {
                self.plugin_resume_queue.push_back(plugin_id);
            }
        }
        self.drain_plugin_service_resume();
    }

    fn drain_plugin_service_resume(&mut self) {
        if self.plugin_busy.is_some() {
            return;
        }
        while let Some(plugin_id) = self.plugin_resume_queue.pop_front() {
            let eligible = self
                .plugins
                .iter()
                .find(|plugin| plugin.manifest.id == plugin_id)
                .is_some_and(|plugin| {
                    plugin.enabled
                        && plugin.manifest.service.is_some()
                        && plugin.service.as_ref().is_some_and(|service| {
                            service.installed
                                && service.state
                                    != ciacco_core::plugins::PluginServiceState::Running
                        })
                });
            if eligible {
                self.start_plugin_connection(&plugin_id, true, "Plugin reconectado");
                return;
            }
        }
    }

    fn queue_plugin_service_resume_for(&mut self, plugin_id: &str) {
        if !self.settings.internet_enabled {
            return;
        }
        let eligible = self.plugins.iter().any(|plugin| {
            plugin.manifest.id == plugin_id
                && plugin.enabled
                && plugin.manifest.service.is_some()
                && plugin.service.as_ref().is_some_and(|service| {
                    service.installed
                        && service.state != ciacco_core::plugins::PluginServiceState::Running
                })
        });
        if !eligible {
            return;
        }
        if !self
            .plugin_resume_queue
            .iter()
            .any(|queued| queued == plugin_id)
        {
            self.plugin_resume_queue.push_back(plugin_id.to_owned());
        }
        if self.plugin_resume_checked {
            self.drain_plugin_service_resume();
        }
    }

    fn uninstall_plugin_action(&mut self, plugin_id: &str) {
        if self.plugin_busy.is_some() {
            self.ui.plugin_operation_error =
                Some("Ya hay una operación de plugins en curso.".into());
            self.redraw();
            return;
        }
        self.ui.plugin_operation_error = None;
        self.ui.plugin_uninstall_confirm = None;
        self.plugin_busy = Some(format!("Desinstalando {plugin_id}"));
        let core = Arc::clone(&self.core);
        let proxy = self.proxy.clone();
        let worker_id = plugin_id.to_owned();
        match thread::Builder::new()
            .name("ciacco-ui-plugin-uninstall".into())
            .spawn(move || {
                let result = core
                    .uninstall_plugin(&worker_id)
                    .map_err(|error| error.to_string());
                let _ = proxy.send_event(UserEvent::PluginUninstallFinished {
                    plugin_id: worker_id,
                    result,
                });
            }) {
            Ok(handle) => self.plugin_operation_thread = Some(handle),
            Err(error) => {
                self.plugin_busy = None;
                self.ui.plugin_operation_error =
                    Some(format!("No se pudo iniciar la desinstalación: {error}"));
            }
        }
        self.redraw();
    }

    fn start_local_alignment(&mut self) {
        if self.ui.lyrics_alignment_active {
            return;
        }
        let Some(track) = self.current_track_for_lyrics() else {
            self.ui.lyrics_editor_error = Some("No hay una pista activa para alinear.".into());
            self.redraw();
            return;
        };
        if track.id <= 0 {
            self.ui.lyrics_editor_error =
                Some("El alineado local solo está disponible para pistas locales.".into());
            self.redraw();
            return;
        }
        let Some((reference_text, reference_lines)) = self.current_alignment_reference() else {
            self.ui.lyrics_editor_error =
                Some("Abre o escribe una letra antes de alinearla.".into());
            self.redraw();
            return;
        };
        let ticket = self.core.queue_local_lyrics_alignment(track.id, None);
        let job_id = ticket.job_id.clone();
        let track_id = track.id;
        let track_path = track.path.clone();
        let request = ciacco_core::integrations::lyrics::LocalLyricsAlignRequest {
            track,
            reference_text,
            reference_lines,
            save_sidecar: self.settings.save_lyrics_to_lrc,
            plan: self.settings.local_sync_plan,
            repair: self.settings.local_lyrics_repair,
            selected_whisper_model: self.settings.whisper_model_id.clone(),
        };
        let core = Arc::clone(&self.core);
        let proxy = self.proxy.clone();
        let worker_job_id = job_id.clone();
        let worker_path = track_path.clone();
        match thread::Builder::new()
            .name("ciacco-ui-align".into())
            .spawn(move || {
                let result = core.run_local_lyrics_alignment(&ticket, request);
                let _ = proxy.send_event(UserEvent::LyricsAligned {
                    job_id: worker_job_id,
                    track_id,
                    track_path: worker_path,
                    proposal: false,
                    result,
                });
            }) {
            Ok(handle) => {
                self.lyrics_align_thread = Some(handle);
                self.lyrics_align_job = Some(job_id);
                self.ui.lyrics_alignment_active = true;
                self.ui.lyrics_editor_error = None;
                self.set_notice("Alineando letra localmente…");
            }
            Err(error) => {
                self.core.cancel_local_lyrics_alignment(&job_id);
                self.ui.lyrics_alignment_active = false;
                self.lyrics_align_job = None;
                self.ui.lyrics_editor_error =
                    Some(format!("No se pudo iniciar el alineado: {error}"));
                self.redraw();
            }
        }
    }

    fn cancel_local_alignment(&mut self) {
        if let Some(job_id) = self.lyrics_align_job.as_deref() {
            self.core.cancel_local_lyrics_alignment(job_id);
            self.ui.lyrics_editor_error = Some("Cancelando alineado…".into());
            self.set_notice("Cancelando alineado local…");
        }
    }

    fn refresh_local_align_status(&mut self) {
        let mut status = self.core.local_align_status();
        if self.local_align_preparing
            && !matches!(
                status.state.to_ascii_lowercase().as_str(),
                "downloading" | "extracting"
            )
        {
            status.state = "downloading".into();
        }
        self.local_align_status = status;
    }

    fn start_local_generation(&mut self) {
        if self.ui.lyrics_alignment_active {
            self.set_notice("Ya hay una generación o alineado en curso.");
            return;
        }
        let Some(track) = self.current_track_for_lyrics() else {
            self.set_notice("No hay una pista activa para generar la letra.");
            return;
        };
        if track.id <= 0 {
            self.set_notice("La generación local solo está disponible para pistas locales.");
            return;
        }
        if !self.local_align_status.supported {
            self.set_notice("La generación local de letras solo está disponible en Windows.");
            return;
        }
        let ticket = self.core.queue_local_lyrics_alignment(track.id, None);
        let job_id = ticket.job_id.clone();
        let track_id = track.id;
        let track_path = track.path.clone();
        let plan = self.settings.local_sync_plan;
        let selected_model = self.settings.whisper_model_id.clone();
        let core = Arc::clone(&self.core);
        let proxy = self.proxy.clone();
        let worker_job_id = job_id.clone();
        let worker_path = track_path.clone();
        match thread::Builder::new()
            .name("ciacco-ui-generate".into())
            .spawn(move || {
                let result = core.run_local_lyrics_generation_proposal(
                    &ticket,
                    track,
                    plan,
                    &selected_model,
                );
                let _ = proxy.send_event(UserEvent::LyricsAligned {
                    job_id: worker_job_id,
                    track_id,
                    track_path: worker_path,
                    proposal: true,
                    result,
                });
            }) {
            Ok(handle) => {
                self.lyrics_align_thread = Some(handle);
                self.lyrics_align_job = Some(job_id);
                self.ui.lyrics_alignment_active = true;
                self.ui.lyrics_editor_error = None;
                self.ui.lyrics_review_open = false;
                self.ui.lyrics_restore_notice = None;
                self.restored_lyrics_override = None;
                self.set_notice("Generando letra desde el audio…");
            }
            Err(error) => {
                self.core.cancel_local_lyrics_alignment(&job_id);
                self.ui.lyrics_alignment_active = false;
                self.lyrics_align_job = None;
                self.set_notice(format!("No se pudo iniciar la generación: {error}"));
            }
        }
    }

    fn start_local_align_prepare(&mut self) {
        if self.local_align_preparing {
            return;
        }
        if !self.local_align_status.supported {
            self.set_notice("El motor de letras local solo está disponible en Windows.");
            return;
        }
        self.local_align_preparing = true;
        self.local_align_error = None;
        self.local_align_status.state = "downloading".into();
        self.local_align_status.downloaded_bytes = 0;
        self.local_align_status.total_bytes = 0;
        self.last_local_align_poll = Instant::now();
        let core = Arc::clone(&self.core);
        let proxy = self.proxy.clone();
        match thread::Builder::new()
            .name("ciacco-ui-models".into())
            .spawn(move || {
                let result = core.prepare_local_align_runtime();
                let _ = proxy.send_event(UserEvent::LocalAlignPrepared { result });
            }) {
            Ok(handle) => {
                self.local_align_preparing_thread = Some(handle);
                self.set_notice("Descargando el motor de letras local…");
            }
            Err(error) => {
                self.local_align_preparing = false;
                self.local_align_error = Some(error.to_string());
                self.refresh_local_align_status();
                self.set_notice(format!("No se pudo iniciar la descarga del motor: {error}"));
            }
        }
        self.redraw();
    }

    fn lyrics_generate_action(&mut self) {
        if self.ui.lyrics_alignment_active {
            self.set_notice("Ya hay una generación o alineado en curso.");
            return;
        }
        if !self.local_align_status.supported {
            self.set_notice("La generación local de letras solo está disponible en Windows.");
            return;
        }
        if self.local_align_status.ready {
            self.start_local_generation();
            return;
        }
        let state = self.local_align_status.state.to_ascii_lowercase();
        if state == "downloading" || state == "extracting" {
            if self.core.cancel_local_align_runtime_download() {
                self.set_notice("Cancelando la descarga del motor local…");
            }
            return;
        }
        if !self.settings.internet_enabled {
            self.ui.open_settings(4);
            self.search_focused = false;
            self.scroll.reset_stage();
            self.redraw();
            return;
        }
        if let Some(selected) = self
            .local_align_status
            .whisper_models
            .iter()
            .find(|model| model.selected)
        {
            if !selected.allowed {
                self.set_notice(selected.reason.clone().unwrap_or_else(|| {
                    "El modelo elegido no es compatible con este equipo.".into()
                }));
                self.ui.open_settings(4);
                self.search_focused = false;
                self.scroll.reset_stage();
                self.redraw();
                return;
            }
        }
        self.ui.lyrics_review_open = false;
        self.start_local_align_prepare();
    }

    fn toggle_local_align_model(&mut self) {
        let state = self.local_align_status.state.to_ascii_lowercase();
        if self.local_align_preparing || state == "downloading" || state == "extracting" {
            if self.core.cancel_local_align_runtime_download() {
                self.set_notice("Cancelando la descarga del motor local…");
            }
            return;
        }
        if self.local_align_status.ready {
            self.refresh_local_align_status();
            self.set_notice("El motor local ya está preparado.");
            return;
        }
        if !self.settings.internet_enabled {
            self.set_notice("Activa Internet en Ajustes para descargar el motor de letras local.");
            return;
        }
        self.start_local_align_prepare();
    }

    fn cycle_whisper_model(&mut self) {
        let selectable = self.core.selectable_whisper_models();
        let options: Vec<(String, String)> = self
            .local_align_status
            .whisper_models
            .iter()
            .filter(|model| {
                model.allowed && selectable.iter().any(|candidate| candidate == &model.id)
            })
            .map(|model| (model.id.clone(), model.label.clone()))
            .collect();
        if options.len() < 2 {
            self.set_notice("No hay otro modelo de voz compatible disponible.");
            return;
        }
        let selected_id = self
            .local_align_status
            .whisper_models
            .iter()
            .find(|model| model.selected)
            .map(|model| model.id.as_str());
        let current = options
            .iter()
            .position(|(id, _)| Some(id.as_str()) == selected_id)
            .unwrap_or(0)
            .min(options.len() - 1);
        let next = options[(current + 1) % options.len()].clone();
        self.ui.settings_error_retry = Some(123);
        self.apply_settings_patch(
            SettingsPatch {
                whisper_model_id: Some(next.0.clone()),
                ..Default::default()
            },
            ciacco_core::settings::SettingsCapabilities::default(),
        );
        if self.ui.settings_error.is_none() {
            self.refresh_local_align_status();
            self.set_notice(format!("Modelo de voz: {}", next.1));
        }
    }

    fn cycle_sync_plan(&mut self) {
        use ciacco_core::models::LocalSyncPlan;
        let current = self.core.settings.get().local_sync_plan;
        let (next, label) = match current {
            LocalSyncPlan::Lite => (LocalSyncPlan::Basic, "Básico · Whisper"),
            LocalSyncPlan::Basic => (LocalSyncPlan::Auto, "Automático"),
            LocalSyncPlan::Auto => (LocalSyncPlan::Medium, "Medio · GPU"),
            LocalSyncPlan::Medium => (LocalSyncPlan::Lite, "Lite · compacto"),
        };
        self.ui.settings_error_retry = Some(125);
        self.apply_settings_patch(
            SettingsPatch {
                local_sync_plan: Some(next),
                ..Default::default()
            },
            ciacco_core::settings::SettingsCapabilities::default(),
        );
        if self.ui.settings_error.is_none() {
            self.refresh_local_align_status();
            self.set_notice(format!("Plan de transcripción: {label}"));
        }
    }

    fn apply_lyrics_candidate(&mut self, index: usize) {
        let Some(candidate) =
            self.lyrics_resolution
                .as_ref()
                .and_then(|resolution| match resolution {
                    LyricsResolution::Comparison { candidates, .. } => {
                        candidates.get(index).cloned()
                    }
                    _ => None,
                })
        else {
            return;
        };
        let Some(track) = self.current_track_for_lyrics() else {
            self.set_notice("La pista cambió antes de aplicar la versión.");
            return;
        };
        let lrc = candidate
            .lrc
            .clone()
            .or_else(|| ciacco_core::integrations::lyrics::lyrics_result_to_lrc(&candidate.lyrics));
        let Some(lrc) = lrc else {
            self.set_notice("La versión elegida no contiene tiempos utilizables.");
            return;
        };
        let source = match candidate.lyrics.source {
            ciacco_core::models::LyricsSource::Embedded => {
                ciacco_core::integrations::lyrics::LyricsVersionSource::Embedded
            }
            ciacco_core::models::LyricsSource::Lrc => {
                ciacco_core::integrations::lyrics::LyricsVersionSource::Lrc
            }
            ciacco_core::models::LyricsSource::Lrclib => {
                ciacco_core::integrations::lyrics::LyricsVersionSource::Lrclib
            }
            ciacco_core::models::LyricsSource::Plugin => {
                ciacco_core::integrations::lyrics::LyricsVersionSource::Plugin
            }
            ciacco_core::models::LyricsSource::None => {
                ciacco_core::integrations::lyrics::LyricsVersionSource::Manual
            }
        };
        let source = if track.id == 0 && !source.remote_storable() {
            ciacco_core::integrations::lyrics::LyricsVersionSource::Manual
        } else {
            source
        };
        match self
            .core
            .apply_lyrics_version(track.id, &track.path, &lrc, source)
        {
            Ok(_) => {
                self.ui.lyrics_restore_notice = None;
                self.restored_lyrics_override = None;
                self.set_notice("Versión de letra aplicada.");
                self.request_lyrics(track.id, LyricsIntent::Playback, true);
            }
            Err(error) => self.set_notice(error.to_string()),
        }
    }

    fn handle_lyrics_editor_key(&mut self, event: &winit::event::KeyEvent) {
        let code = match event.physical_key {
            PhysicalKey::Code(code) => code,
            _ => return,
        };
        let ctrl = self.modifiers.control_key();
        let shift = self.modifiers.shift_key();
        let alt = self.modifiers.alt_key();
        if self.ui.lyrics_restore_confirm.is_some() {
            match code {
                KeyCode::Escape => self.cancel_restore_previous_lyrics(),
                KeyCode::Tab => {
                    let next = match self.keyboard_focus.map(|focus| focus.control) {
                        Some(ControlId::LyricsRestoreConfirm) if !shift => {
                            ControlId::LyricsRestoreCancel
                        }
                        Some(ControlId::LyricsRestoreConfirm) => ControlId::LyricsRestoreConfirm,
                        Some(ControlId::LyricsRestoreCancel) if shift => {
                            ControlId::LyricsRestoreConfirm
                        }
                        Some(ControlId::LyricsRestoreCancel) => ControlId::LyricsRestoreCancel,
                        _ if shift => ControlId::LyricsRestoreConfirm,
                        _ => ControlId::LyricsRestoreCancel,
                    };
                    self.set_editor_keyboard_focus(Some(next));
                    self.redraw();
                }
                KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space
                    if !event.repeat && !ctrl && !alt =>
                {
                    match self.keyboard_focus.map(|focus| focus.control) {
                        Some(ControlId::LyricsRestoreConfirm) => {
                            self.finish_restore_previous_lyrics(true)
                        }
                        _ => self.cancel_restore_previous_lyrics(),
                    }
                }
                _ => {}
            }
            return;
        }
        if self.ui.lyrics_editor_discard_confirm {
            match code {
                KeyCode::Escape => self.request_lyrics_editor_close(),
                KeyCode::Tab => {
                    let next = match self.keyboard_focus.map(|focus| focus.control) {
                        Some(ControlId::LyricsEditorCancel) => ControlId::LyricsEditorSave,
                        Some(ControlId::LyricsEditorSave) => ControlId::LyricsEditorCancel,
                        _ => ControlId::LyricsEditorCancel,
                    };
                    self.set_editor_keyboard_focus(Some(next));
                    self.redraw();
                }
                KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space
                    if !event.repeat && !ctrl && !alt =>
                {
                    if self.keyboard_focus.map(|focus| focus.control)
                        == Some(ControlId::LyricsEditorSave)
                    {
                        self.close_lyrics_editor_after_discard();
                    } else {
                        self.request_lyrics_editor_close();
                    }
                }
                _ => {}
            }
            return;
        }
        if code == KeyCode::Tab {
            let candidates = self.editor_focus_candidates();
            let current = self
                .keyboard_focus
                .and_then(|focus| candidates.iter().position(|item| *item == focus.control));
            let next = match (current, shift) {
                (Some(0), true) => candidates.len() - 1,
                (Some(index), true) => index - 1,
                (Some(index), false) => (index + 1) % candidates.len(),
                (None, true) => candidates.len() - 1,
                (None, false) => 0,
            };
            if let Some(control) = candidates.get(next).copied() {
                self.set_editor_keyboard_focus(Some(control));
                self.redraw();
            }
            return;
        }
        if matches!(code, KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space)
            && !event.repeat
            && !ctrl
            && !alt
            && !shift
        {
            if let Some(
                control @ (ControlId::LyricsAlign
                | ControlId::LyricsAlignCancel
                | ControlId::LyricsEditorSave
                | ControlId::LyricsEditorExport
                | ControlId::LyricsRestore
                | ControlId::LyricsEditorCancel),
            ) = self.keyboard_focus.map(|focus| focus.control)
            {
                self.activate_lyrics_editor_control(control);
                return;
            }
        }
        if ctrl && code == KeyCode::KeyS {
            self.save_lyrics_editor();
            return;
        }
        if matches!(code, KeyCode::PageUp | KeyCode::PageDown) && !ctrl && !alt {
            let viewport = now_playing::lyrics_editor_viewport_rows(self.current_layout());
            if self.lyrics_editor.is_none() {
                let draft = self.ui.lyrics_editor_draft.clone();
                self.reset_lyrics_editor(draft, self.ui.lyrics_editor_generated);
            }
            let motion = if code == KeyCode::PageUp {
                Motion::Up
            } else {
                Motion::Down
            };
            let steps = viewport.saturating_sub(1).max(1);
            let mut moved = false;
            if let Some(editor) = self.lyrics_editor.as_mut() {
                editor.set_viewport_rows(viewport);
                for _ in 0..steps {
                    moved |= editor.move_cursor(motion, shift);
                }
            }
            if moved {
                self.sync_lyrics_editor_ui();
                self.ui.lyrics_editor_error = None;
                self.redraw();
            }
            return;
        }
        let viewport = now_playing::lyrics_editor_viewport_rows(self.current_layout());
        if self.lyrics_editor.is_none() {
            let draft = self.ui.lyrics_editor_draft.clone();
            self.reset_lyrics_editor(draft, self.ui.lyrics_editor_generated);
        }
        let key = match event.physical_key {
            PhysicalKey::Code(code) => Self::editor_key(code),
            _ => None,
        };
        let mut handled = false;
        let mut changed = false;
        let mut focus_after_typing = false;
        let mut request = EditorRequest::None;
        let mut clipboard_error = None;
        if let Some(editor) = self.lyrics_editor.as_mut() {
            editor.set_viewport_rows(viewport);
            if let Some(key) = key {
                let outcome = editor.handle_key(
                    key,
                    EditorModifiers { ctrl, shift, alt },
                    &mut self.clipboard,
                );
                handled = outcome.handled;
                changed = outcome.changed;
                request = outcome.request;
                clipboard_error = outcome.clipboard_error;
            }
            if !handled && !ctrl && !alt {
                if let Some(text) = event.text.as_deref() {
                    let edit = editor.insert_text(text);
                    changed = edit.changed;
                    if edit.changed {
                        focus_after_typing = true;
                    }
                    if edit.truncated {
                        clipboard_error = Some("La letra alcanzó el límite de 2 MiB.".to_owned());
                    }
                }
            }
        }
        self.sync_lyrics_editor_ui();
        if focus_after_typing {
            self.set_editor_keyboard_focus(None);
        }
        if let Some(error) = clipboard_error {
            self.ui.lyrics_editor_error = Some(error);
        } else if changed {
            self.ui.lyrics_editor_error = None;
        }
        match request {
            EditorRequest::Save => {
                self.save_lyrics_editor();
                return;
            }
            EditorRequest::Cancel => {
                self.request_lyrics_editor_close();
                return;
            }
            EditorRequest::None => {}
        }
        if changed || handled {
            self.redraw();
        }
    }

    fn editor_key(code: KeyCode) -> Option<EditorKey> {
        match code {
            KeyCode::ArrowLeft => Some(EditorKey::ArrowLeft),
            KeyCode::ArrowRight => Some(EditorKey::ArrowRight),
            KeyCode::ArrowUp => Some(EditorKey::ArrowUp),
            KeyCode::ArrowDown => Some(EditorKey::ArrowDown),
            KeyCode::Home => Some(EditorKey::Home),
            KeyCode::End => Some(EditorKey::End),
            KeyCode::Backspace => Some(EditorKey::Backspace),
            KeyCode::Delete => Some(EditorKey::Delete),
            KeyCode::Enter | KeyCode::NumpadEnter => Some(EditorKey::Enter),
            KeyCode::Escape => Some(EditorKey::Escape),
            KeyCode::KeyA => Some(EditorKey::A),
            KeyCode::KeyC => Some(EditorKey::C),
            KeyCode::KeyX => Some(EditorKey::X),
            KeyCode::KeyV => Some(EditorKey::V),
            KeyCode::KeyZ => Some(EditorKey::Undo),
            KeyCode::KeyY => Some(EditorKey::Redo),
            _ => None,
        }
    }

    fn activate_lyrics_editor_control(&mut self, control: ControlId) {
        match control {
            ControlId::LyricsAlign => self.start_local_alignment(),
            ControlId::LyricsAlignCancel => self.cancel_local_alignment(),
            ControlId::LyricsEditorSave => {
                if self.ui.lyrics_editor_discard_confirm {
                    self.close_lyrics_editor_after_discard();
                } else if self.ui.lyrics_alignment_active {
                    self.ui.lyrics_editor_error =
                        Some("Espera a que termine el alineado o cancélalo.".into());
                    self.redraw();
                } else {
                    self.save_lyrics_editor();
                }
            }
            ControlId::LyricsEditorCancel => self.request_lyrics_editor_close(),
            ControlId::LyricsEditorExport => self.export_lyrics_editor_copy(),
            ControlId::LyricsRestore => {
                if self.ui.lyrics_alignment_active {
                    self.ui.lyrics_editor_error =
                        Some("Espera a que termine el alineado o cancélalo.".into());
                    self.redraw();
                } else {
                    self.restore_previous_lyrics();
                }
            }
            _ => {}
        }
    }

    fn refresh_current_cover(&mut self) {
        let next = self.player.track_id.and_then(|track_id| {
            self.library
                .tracks
                .iter()
                .find(|row| row.track.id == track_id)
                .and_then(|row| row.artwork_path.clone())
        });
        if next != self.current_cover_path {
            self.current_cover_path = next;
            self.rebuild_theme();
        }
        self.current_disliked = self
            .player
            .track_id
            .and_then(|track_id| {
                self.library
                    .tracks
                    .iter()
                    .find(|row| row.track.id == track_id)
            })
            .and_then(|row| {
                self.core
                    .db
                    .recommendation_excluded("track", "", &row.track.path)
                    .ok()
            })
            .unwrap_or(false);
    }

    fn sync_playback_state(&mut self) {
        self.queue = self.core.player.queue();
        self.progress = self
            .core
            .audio
            .get_progress()
            .unwrap_or_else(|_| empty_progress());
        self.refresh_current_cover();
    }

    fn poll_live_progress(&mut self) {
        let progress = self
            .core
            .audio
            .get_progress()
            .unwrap_or_else(|_| empty_progress());
        if progress.track_id.is_some() && progress.track_id != self.player.track_id {
            self.player = self.core.snapshot();
            self.queue = self.core.player.queue();
            self.refresh_current_cover();
            if let Some(track_id) = self.player.track_id {
                self.request_lyrics(track_id, LyricsIntent::Playback, false);
            }
        }
        self.player.playing = progress.is_playing;
        self.player.paused = progress.is_paused;
        self.player.position_ms = progress.position_ms;
        if progress.duration_ms > 0 {
            self.player.duration_ms = progress.duration_ms;
        }
        self.progress = progress;
        self.close_lyrics_editor_if_track_changed();
    }

    fn close_lyrics_editor_if_track_changed(&mut self) -> bool {
        if !self.ui.lyrics_editor_open {
            return false;
        }
        let changed = match (
            self.ui.lyrics_editor_track.as_ref(),
            self.current_track_for_lyrics(),
        ) {
            (Some(editor_track), Some(track)) => !lyrics_editor_track_matches(editor_track, &track),
            (Some(_), None) => true,
            (None, _) => false,
        };
        if !changed {
            return false;
        }
        self.close_lyrics_editor_for_track_change();
        true
    }

    fn close_lyrics_editor_for_track_change(&mut self) {
        self.ui.close_lyrics_editor();
        self.lyrics_editor = None;
        self.lyrics_editor_drag_anchor = None;
        self.clear_lyrics_restore_state();
        self.set_editor_keyboard_focus(None);
        self.set_notice("Editor cerrado porque cambió la pista; no se guardó el borrador.");
        self.redraw();
    }

    fn cover_key(path: &str, size: u32) -> String {
        format!("{size}|{path}")
    }

    fn texture_id(key: &str) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for byte in key.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        if hash == 0 {
            hash = 0x9e37_79b9_7f4a_7c15;
        }
        hash
    }

    fn cache_bytes(&self) -> u64 {
        self.covers.values().map(|state| state.bytes).sum()
    }

    fn ensure_cover(&mut self, path: &str, size: u32) {
        let key = Self::cover_key(path, size);
        if self.covers.contains_key(&key) {
            return;
        }
        let bytes = u64::from(size) * u64::from(size) * 4;
        while self.cache_bytes().saturating_add(bytes) > COVER_BUDGET_BYTES {
            let Some(oldest) = self.cover_order.pop_front() else {
                return;
            };
            if let Some(state) = self.covers.remove(&oldest) {
                if let Some(renderer) = self.renderer.as_mut() {
                    renderer.remove_texture(state.id);
                }
            }
        }
        let id = Self::texture_id(&key);
        self.covers.insert(
            key.clone(),
            CoverState {
                id,
                bytes: 0,
                loaded: false,
                failed: false,
            },
        );
        self.cover_order.push_back(key.clone());
        if let Some(sender) = &self.cover_tx {
            let _ = sender.send(CoverRequest {
                key,
                path: path.to_owned(),
                size,
            });
        }
    }

    fn view_model<'a>(&'a self, layout: ShellLayout, effect: Option<EffectLayer>) -> ViewModel<'a> {
        ViewModel {
            palettes: Some(&self.palettes),
            theme: &self.theme,
            layout,
            ui: &self.ui,
            library: &self.library,
            plugins: &self.plugins,
            player: &self.player,
            queue: &self.queue,
            progress: &self.progress,
            settings: &self.settings,
            loading: self.loading,
            scroll: &self.scroll,
            hover: self
                .hover
                .or_else(|| self.keyboard_focus.map(|focus| focus.control)),
            now_tab: self.now_tab,
            now_quiet: self.quiet_progress,
            current_disliked: self.current_disliked,
            lyrics: self.lyrics_lines(),
            lyrics_resolution: self.lyrics_resolution.as_ref(),
            current_cover_path: self.current_cover_path.as_deref(),
            effect,
            single_click_play: true,
            dpr: self
                .window
                .as_ref()
                .map(|window| window.scale_factor() as f32)
                .filter(|scale| scale.is_finite() && *scale > 0.0)
                .unwrap_or(1.0),
            managed_playlist: self.managed_playlist_view(),
            local_align_status: Some(&self.local_align_status),
            bundled_plugins: &self.bundled_plugins,
            plugin_catalogue: &self.plugin_catalogue,
        }
    }

    fn refresh_scroll_limits(&mut self, layout: ShellLayout) {
        let (max_sidebar, max_stage, max_queue) = {
            let model = self.view_model(layout, None);
            let max_sidebar = sidebar::sidebar_scroll_max(layout);
            let content = if self.ui.search_open {
                search::content_height(&model)
            } else {
                match self.ui.route {
                    Route::Home => home::content_height(&model),
                    Route::Settings => settings::content_height(&model),
                    Route::Plugins => settings::plugins_content_height(&model),
                    Route::Artists if self.ui.selected_artist.is_some() => {
                        artist_detail::content_height(&model)
                    }
                    _ => collection::content_height(&model),
                }
            };
            let max_stage = (content - layout.stage.h).max(0.0);
            let max_queue = queue::scroll_max(&model).max(now_playing::queue_scroll_max(&model));
            (max_sidebar, max_stage, max_queue)
        };
        self.scroll.max_sidebar = max_sidebar;
        self.scroll.max_stage = max_stage;
        self.scroll.max_queue = max_queue;
        self.scroll.clamp();
    }

    fn handle_primary_scroll_key(&mut self, code: KeyCode) -> bool {
        if self.ui.search_open {
            return false;
        }
        let layout = self.current_layout();
        self.refresh_scroll_limits(layout);
        let page = (layout.stage.h * 0.8).max(160.0);
        if self.ui.route == Route::Playlists && !self.ui.now_playing_open {
            let limits = {
                let model = self.view_model(layout, None);
                model
                    .managed_playlist
                    .as_ref()
                    .map(|view| collection::managed_playlist_scroll_limits(&model, view))
            };
            if let Some((track_max, add_max)) = limits {
                let is_add = self.ui.playlist_add_open;
                let (current, max) = if is_add {
                    (self.ui.playlist_add_scroll, add_max)
                } else {
                    (self.ui.playlist_track_scroll, track_max)
                };
                let step = 260.0;
                let max = max.max(0.0);
                let next = match code {
                    KeyCode::PageUp => (current - step).max(0.0),
                    KeyCode::PageDown => (current + step).min(max),
                    KeyCode::Home => 0.0,
                    KeyCode::End => max,
                    _ => return false,
                };
                if is_add {
                    self.ui.playlist_add_scroll = next;
                } else {
                    self.ui.playlist_track_scroll = next;
                }
                self.redraw();
                return true;
            }
        }
        if self.ui.now_playing_open && self.now_tab == 1 {
            let max = self.scroll.max_queue.max(0.0);
            let current = self.scroll.queue;
            let next = match code {
                KeyCode::PageUp => (current - page).max(0.0),
                KeyCode::PageDown => (current + page).min(max),
                KeyCode::Home => 0.0,
                KeyCode::End => max,
                _ => return false,
            };
            self.scroll.queue = next;
            self.redraw();
            return true;
        }
        if self.ui.route == Route::Settings
            && matches!(code, KeyCode::Home | KeyCode::End)
            && matches!(
                self.keyboard_focus.map(|focus| focus.control),
                Some(ControlId::SettingsCategory(_))
            )
        {
            let last = settings::CATEGORIES.len().saturating_sub(1);
            self.ui.close_custom_colors();
            self.ui.sync_port_focused = false;
            self.ui.settings_query.clear();
            self.ui.settings_section = if code == KeyCode::Home { 0 } else { last };
            self.sync_info_poll_at = None;
            self.scroll.reset_stage();
            self.redraw();
            return true;
        }
        let max = self.scroll.max_stage.max(0.0);
        let current = self.scroll.stage;
        let next = match code {
            KeyCode::PageUp => (current - page).max(0.0),
            KeyCode::PageDown => (current + page).min(max),
            KeyCode::Home => 0.0,
            KeyCode::End => max,
            _ => return false,
        };
        self.scroll.stage = next;
        self.redraw();
        true
    }

    fn control_at(&self, x: f32, y: f32) -> Option<ControlId> {
        let layout = self.current_layout();
        let model = self.view_model(layout, None);
        if self.ui.plugin_browser.is_some() {
            if let Some(control) = settings::plugin_overlay_hit_test(&model, x, y) {
                return Some(control);
            }
            if y < layout.titlebar.bottom() {
                return views::hit_test(&model, x, y).filter(|control| {
                    matches!(
                        control,
                        ControlId::WindowMinimize
                            | ControlId::WindowMaximize
                            | ControlId::WindowClose
                    )
                });
            }
            return None;
        }
        views::hit_test(&model, x, y)
    }

    fn overlay_key(&self) -> OverlayKey {
        OverlayKey {
            route: self.ui.route,
            search_open: self.ui.search_open,
            now_playing_open: self.ui.now_playing_open,
            queue_open: self.ui.queue_open,
            queue_save_open: self.ui.queue_save_open,
            playlist_dialog: self.ui.playlist_dialog.is_some(),
            plugin_consent: self.ui.plugin_consent.is_some(),
            plugin_browser: self.ui.plugin_browser.is_some(),
            plugin_browser_detail: self
                .ui
                .plugin_browser
                .as_ref()
                .and_then(|browser| browser.detail.as_ref())
                .map(|detail| (detail.kind.label(), detail.remote_id.clone())),
            plugin_install_url: self.ui.plugin_install_url_open,
            lyrics_editor: self.ui.lyrics_editor_open,
            sleep_anchor: self.ui.sleep_anchor.is_some(),
            settings_colors_open: self.ui.settings_colors_open,
            settings_section: self.ui.settings_section,
            settings_hex_focus: self.ui.settings_hex_focus,
        }
    }

    fn keyboard_focus_fingerprint(&self, layout: ShellLayout) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        layout.width.to_bits().hash(&mut hasher);
        layout.height.to_bits().hash(&mut hasher);
        self.ui.route.hash(&mut hasher);
        self.ui.search_open.hash(&mut hasher);
        self.ui.search_tab.hash(&mut hasher);
        self.ui.now_playing_open.hash(&mut hasher);
        self.now_tab.hash(&mut hasher);
        self.ui.queue_open.hash(&mut hasher);
        self.ui.queue_save_open.hash(&mut hasher);
        self.ui
            .playlist_dialog
            .as_ref()
            .map(|kind| match kind {
                PlaylistDialogKind::Create => 0u8,
                PlaylistDialogKind::Rename { .. } => 1,
                PlaylistDialogKind::Delete { .. } => 2,
            })
            .hash(&mut hasher);
        self.ui.playlist_add_open.hash(&mut hasher);
        self.ui.plugin_consent.is_some().hash(&mut hasher);
        self.ui.plugin_install_url_open.hash(&mut hasher);
        if let Some(browser) = self.ui.plugin_browser.as_ref() {
            (
                match browser.tab {
                    PluginBrowserTab::Home => 0u8,
                    PluginBrowserTab::Search => 1,
                    PluginBrowserTab::Account => 2,
                },
                browser.items.len(),
                browser.submitted_query.as_str(),
                browser.search_kind.label(),
                browser.next_page,
                browser.loading,
                browser.loading_more,
                browser.busy.is_some(),
                browser.retry.as_ref().map(|retry| match retry {
                    PluginBrowserRetry::Home => (0u8, "", 0u8, 0u32, 0u8),
                    PluginBrowserRetry::Search {
                        query,
                        kind,
                        page,
                        append,
                    } => (
                        1,
                        query.as_str(),
                        kind.index() as u8,
                        *page,
                        u8::from(*append),
                    ),
                }),
                browser.detail_history.len(),
                browser.scroll,
            )
                .hash(&mut hasher);
            browser
                .auth
                .as_ref()
                .map(|auth| {
                    (
                        auth.authenticated,
                        auth.state.as_str(),
                        auth.error.as_deref(),
                        auth.library_import_available,
                        auth.method.as_deref(),
                        auth.user_code.as_deref(),
                        auth.verification_url.as_deref(),
                        auth.expires_in,
                    )
                })
                .hash(&mut hasher);
            hash_plugin_search_items(&browser.items, &mut hasher);
            browser
                .detail
                .as_ref()
                .map(|detail| {
                    (
                        detail.kind.label(),
                        detail.remote_id.as_str(),
                        detail.radio_kind.as_str(),
                        detail.items.len(),
                        detail.partial,
                        detail.loading,
                        detail.loading_more,
                        detail.next_page,
                        detail.retry_page,
                        detail.error.is_some(),
                    )
                })
                .hash(&mut hasher);
            if let Some(detail) = browser.detail.as_ref() {
                hash_plugin_search_items(&detail.items, &mut hasher);
            }
            browser
                .download
                .as_ref()
                .map(|download| {
                    (
                        match download.status {
                            PluginDownloadStatus::Running => 0u8,
                            PluginDownloadStatus::Done => 1,
                            PluginDownloadStatus::Failed => 2,
                            PluginDownloadStatus::Cancelled => 3,
                        },
                        download.job_id.as_deref(),
                        download.progress_permille,
                        download.is_active(),
                    )
                })
                .hash(&mut hasher);
        } else {
            None::<u8>.hash(&mut hasher);
        }
        self.ui.lyrics_editor_open.hash(&mut hasher);
        self.ui.lyrics_editor_error.hash(&mut hasher);
        self.ui.lyrics_editor_export_notice.hash(&mut hasher);
        self.ui.lyrics_editor_discard_confirm.hash(&mut hasher);
        self.ui.lyrics_editor_restore_available.hash(&mut hasher);
        self.ui.lyrics_editor_draft.hash(&mut hasher);
        self.ui.sleep_anchor.is_some().hash(&mut hasher);
        self.ui.sleep_index.hash(&mut hasher);
        self.ui.settings_section.hash(&mut hasher);
        self.ui.settings_colors_open.hash(&mut hasher);
        self.ui.selected_album_key.hash(&mut hasher);
        self.ui.selected_artist.hash(&mut hasher);
        self.ui.selected_genre.hash(&mut hasher);
        self.ui.selected_genre_album.hash(&mut hasher);
        self.ui.selected_folder.hash(&mut hasher);
        self.ui.folder_remove_confirm.hash(&mut hasher);
        self.ui.songs_root_scope.hash(&mut hasher);
        self.ui.selected_playlist_path.hash(&mut hasher);
        self.ui.playlist_entries.len().hash(&mut hasher);
        self.ui.playlist_add_open.hash(&mut hasher);
        self.ui.playlist_add_query.hash(&mut hasher);
        self.ui.playlist_add_focused.hash(&mut hasher);
        (self.ui.playlist_track_scroll * 4.0)
            .round()
            .to_bits()
            .hash(&mut hasher);
        (self.ui.playlist_add_scroll * 4.0)
            .round()
            .to_bits()
            .hash(&mut hasher);
        self.ui.managed_playlist_error.hash(&mut hasher);
        self.managed_playlist_notice.hash(&mut hasher);
        self.managed_playlist_tracks.len().hash(&mut hasher);
        self.managed_playlist_candidates.len().hash(&mut hasher);
        self.custom_playlists.len().hash(&mut hasher);
        for playlist in &self.custom_playlists {
            playlist.path.to_ascii_lowercase().hash(&mut hasher);
        }
        self.ui.collection_filter.hash(&mut hasher);
        self.ui.settings_query.hash(&mut hasher);
        self.ui.settings_error.hash(&mut hasher);
        self.ui.settings_error_retry.hash(&mut hasher);
        self.ui.settings_hex_focus.hash(&mut hasher);
        self.settings.internet_enabled.hash(&mut hasher);
        self.settings.auto_check_updates.hash(&mut hasher);
        self.ui.update_check_busy.hash(&mut hasher);
        self.ui.update_check_status.hash(&mut hasher);
        self.ui.update_check_error.hash(&mut hasher);
        self.ui.update_available_version.hash(&mut hasher);
        self.ui.update_release_notes.hash(&mut hasher);
        self.ui.update_release_url.hash(&mut hasher);
        self.ui.sync_server_busy.hash(&mut hasher);
        self.ui.sync_server_running.hash(&mut hasher);
        self.ui.sync_server_error.hash(&mut hasher);
        self.ui.sync_port_focused.hash(&mut hasher);
        self.ui.sync_pairing_visible.hash(&mut hasher);
        self.ui.sync_advanced_open.hash(&mut hasher);
        self.settings.sync_enabled.hash(&mut hasher);
        self.settings.sync_port.hash(&mut hasher);
        (self.settings.sync_profile as u8).hash(&mut hasher);
        self.settings.sync_token.trim().is_empty().hash(&mut hasher);
        if let Some(info) = self.ui.sync_server_info.as_ref() {
            info.running.hash(&mut hasher);
            info.port.hash(&mut hasher);
            (info.profile as u8).hash(&mut hasher);
            info.url.is_some().hash(&mut hasher);
            info.token.is_some().hash(&mut hasher);
            info.qr_svg
                .as_deref()
                .is_some_and(|svg| !svg.trim().is_empty())
                .hash(&mut hasher);
            info.wan_url.is_some().hash(&mut hasher);
            info.wan_qr_svg
                .as_deref()
                .is_some_and(|svg| !svg.trim().is_empty())
                .hash(&mut hasher);
            info.gateway.available.hash(&mut hasher);
            info.gateway.url.is_some().hash(&mut hasher);
            info.gateway.external_ip.is_some().hash(&mut hasher);
            info.gateway.external_port.hash(&mut hasher);
            info.gateway.local_port.hash(&mut hasher);
            info.gateway
                .error
                .as_deref()
                .is_some_and(|error| !error.trim().is_empty())
                .hash(&mut hasher);
        } else {
            None::<u8>.hash(&mut hasher);
        }
        self.ui.library_error.is_some().hash(&mut hasher);
        self.ui.lyrics_restore_notice.is_some().hash(&mut hasher);
        self.ui.plugin_uninstall_confirm.is_some().hash(&mut hasher);
        self.library.tracks.len().hash(&mut hasher);
        self.library.playlists.len().hash(&mut hasher);
        self.plugins.len().hash(&mut hasher);
        self.bundled_plugins.len().hash(&mut hasher);
        self.plugin_catalogue.len().hash(&mut hasher);
        self.ui.plugin_catalogue_loading.hash(&mut hasher);
        self.ui.plugin_catalogue_error.hash(&mut hasher);
        self.ui.plugin_catalogue_reports.len().hash(&mut hasher);
        (self.scroll.stage * 4.0)
            .round()
            .to_bits()
            .hash(&mut hasher);
        (self.scroll.sidebar * 4.0)
            .round()
            .to_bits()
            .hash(&mut hasher);
        (self.scroll.queue * 4.0)
            .round()
            .to_bits()
            .hash(&mut hasher);
        (self.artist_grid_scroll * 4.0)
            .round()
            .to_bits()
            .hash(&mut hasher);
        hasher.finish()
    }

    fn focus_candidates(&mut self, layout: ShellLayout) -> Vec<KeyboardFocus> {
        let fingerprint = self.keyboard_focus_fingerprint(layout);
        if let Some((cached, list)) = self.focus_candidates_cache.as_ref() {
            if *cached == fingerprint {
                return list.clone();
            }
        }
        #[derive(Clone, Copy)]
        struct Probe {
            control: ControlId,
            min_x: f32,
            min_y: f32,
            max_x: f32,
            max_y: f32,
        }
        const STEP: f32 = 12.0;
        let mut probes: Vec<Probe> = Vec::new();
        {
            let model = self.view_model(layout, None);
            let mut y = STEP * 0.25;
            while y < layout.height {
                let mut x = STEP * 0.25;
                while x < layout.width {
                    let hit = if self.ui.plugin_browser.is_some() {
                        settings::plugin_overlay_hit_test(&model, x, y)
                    } else {
                        views::hit_test(&model, x, y)
                    };
                    if let Some(control) = hit {
                        if focusable_control(control) {
                            if let Some(probe) =
                                probes.iter_mut().find(|probe| probe.control == control)
                            {
                                probe.min_x = probe.min_x.min(x);
                                probe.min_y = probe.min_y.min(y);
                                probe.max_x = probe.max_x.max(x);
                                probe.max_y = probe.max_y.max(y);
                            } else {
                                probes.push(Probe {
                                    control,
                                    min_x: x,
                                    min_y: y,
                                    max_x: x,
                                    max_y: y,
                                });
                            }
                        }
                    }
                    x += STEP;
                }
                y += STEP;
            }
        }
        let mut candidates: Vec<KeyboardFocus> = probes
            .into_iter()
            .map(|probe| {
                let rect = Rect {
                    x: (probe.min_x - 2.0).max(0.0),
                    y: (probe.min_y - 2.0).max(0.0),
                    w: (probe.max_x - probe.min_x) + STEP + 4.0,
                    h: (probe.max_y - probe.min_y) + STEP + 4.0,
                };
                let point = (rect.x + rect.w * 0.5, rect.y + rect.h * 0.5);
                let zone = if point.0 < layout.sidebar.right()
                    && !self.ui.now_playing_open
                    && !self.ui.search_open
                {
                    0
                } else if point.1 < layout.titlebar.bottom() {
                    1
                } else if point.1 >= layout.height - 110.0 {
                    3
                } else {
                    2
                };
                KeyboardFocus {
                    control: probe.control,
                    point,
                    rect,
                    zone,
                    order: (point.1, point.0),
                }
            })
            .collect();
        candidates.sort_by(|left, right| {
            left.zone
                .cmp(&right.zone)
                .then(left.order.0.total_cmp(&right.order.0))
                .then(left.order.1.total_cmp(&right.order.1))
        });
        self.focus_candidates_cache = Some((fingerprint, candidates.clone()));
        candidates
    }

    fn move_keyboard_focus(&mut self, reverse: bool) {
        let layout = self.current_layout();
        let candidates = self.focus_candidates(layout);
        if candidates.is_empty() {
            self.keyboard_focus = None;
            return;
        }
        let current = self.keyboard_focus.and_then(|focus| {
            candidates
                .iter()
                .position(|candidate| candidate.control == focus.control)
        });
        let next = match (current, reverse) {
            (Some(0), true) => candidates.len() - 1,
            (Some(index), true) => index - 1,
            (Some(index), false) => (index + 1) % candidates.len(),
            (None, true) => candidates.len() - 1,
            (None, false) => 0,
        };
        self.keyboard_focus = Some(candidates[next]);
    }

    fn activate_keyboard_focus(&mut self, window: &Window) -> bool {
        let Some(focus) = self.keyboard_focus else {
            return false;
        };
        let layout = self.current_layout();
        let candidates = self.focus_candidates(layout);
        let Some(entry) = candidates
            .iter()
            .copied()
            .find(|candidate| candidate.control == focus.control)
        else {
            self.keyboard_focus = None;
            self.redraw();
            return true;
        };
        let before = self.overlay_key();
        self.keyboard_focus = Some(entry);
        self.execute_control(entry.control, entry.point.0, window);
        if self.overlay_key() != before {
            self.keyboard_focus = None;
        }
        self.redraw();
        true
    }

    fn adjust_keyboard_focus(&mut self, code: KeyCode) -> bool {
        let Some(focus) = self.keyboard_focus else {
            return false;
        };
        match focus.control {
            ControlId::DockVolume | ControlId::NowVolume => {
                let step = match code {
                    KeyCode::ArrowLeft | KeyCode::ArrowDown => -0.05,
                    KeyCode::ArrowRight | KeyCode::ArrowUp => 0.05,
                    _ => return false,
                };
                let volume = (self.player.volume + step).clamp(0.0, 1.0);
                self.dispatch(PlayerCommand::SetVolume { volume });
                self.redraw();
                true
            }
            ControlId::DockSeek | ControlId::NowSeek => {
                let duration = self.player.duration_ms.max(self.progress.duration_ms);
                let step_ms = 5_000u64;
                let target = match code {
                    KeyCode::ArrowLeft | KeyCode::ArrowDown => {
                        self.progress.position_ms.saturating_sub(step_ms)
                    }
                    KeyCode::ArrowRight | KeyCode::ArrowUp => {
                        self.progress.position_ms.saturating_add(step_ms)
                    }
                    KeyCode::Home => 0,
                    KeyCode::End => duration,
                    _ => return false,
                };
                if duration == 0 {
                    return true;
                }
                self.dispatch(PlayerCommand::Seek {
                    position_ms: target.min(duration),
                });
                self.redraw();
                true
            }
            _ => false,
        }
    }

    fn now_chrome_held(&self, layout: ShellLayout) -> bool {
        if self.dragging_seek.is_some()
            || self.dragging_volume.is_some()
            || self.ui.queue_open
            || self.ui.sleep_anchor.is_some()
        {
            return true;
        }
        let (x, y) = self.cursor;
        if x < 0.0 || y < 0.0 {
            return false;
        }
        let model = self.view_model(layout, None);
        control_holds_now_chrome(views::hit_test(&model, x, y))
    }

    /// Mirrors NowPlayingView.qml's `resting` timer and `quiet` transition.
    /// Returns whether a redraw is needed and the next instant the shell must
    /// wake even while playback is paused.
    fn update_now_rest(&mut self, now: Instant, layout: ShellLayout) -> (bool, Option<Instant>) {
        let mut changed = false;
        let can_rest = self.ui.now_playing_open
            && self.player.track_id.is_some()
            && self.theme.motion
            && !self.settings.lite_mode;
        if !can_rest {
            if self.quiet_progress != 0.0
                || self.quiet_target != 0.0
                || self.quiet_transition.is_some()
                || self.quiet_rest_deadline.is_some()
            {
                self.quiet_progress = 0.0;
                self.quiet_target = 0.0;
                self.quiet_transition = None;
                self.quiet_rest_deadline = None;
                changed = true;
            }
            return (changed, None);
        }

        let held = self.now_chrome_held(layout);
        let target = if held {
            self.quiet_rest_deadline = None;
            0.0
        } else if self.quiet_target >= 0.5 {
            self.quiet_rest_deadline = None;
            1.0
        } else if self.quiet_transition.is_some() {
            // Finish an exit transition before starting a new 1600 ms wait.
            0.0
        } else {
            match self.quiet_rest_deadline {
                None => {
                    self.quiet_rest_deadline = Some(now + Duration::from_millis(1600));
                    0.0
                }
                Some(deadline) if now >= deadline => {
                    self.quiet_rest_deadline = None;
                    1.0
                }
                Some(_) => 0.0,
            }
        };
        if (target - self.quiet_target).abs() > f32::EPSILON {
            let from = self.quiet_progress;
            let duration = if target > from {
                Duration::from_millis(295)
            } else {
                Duration::from_millis(210)
            };
            self.quiet_target = target;
            self.quiet_transition = Some((now, from, target, duration));
            changed = true;
        }
        if let Some((started, from, to, duration)) = self.quiet_transition {
            let elapsed = now.saturating_duration_since(started);
            let t = if duration.is_zero() {
                1.0
            } else {
                (elapsed.as_secs_f32() / duration.as_secs_f32()).clamp(0.0, 1.0)
            };
            let eased = t * t * (3.0 - 2.0 * t);
            let next = if t >= 1.0 {
                to
            } else {
                from + (to - from) * eased
            };
            if (next - self.quiet_progress).abs() > 0.0005 {
                self.quiet_progress = next;
                changed = true;
            }
            if t >= 1.0 {
                self.quiet_progress = to;
                self.quiet_transition = None;
                changed = true;
            }
        }
        let wake = self
            .quiet_transition
            .map(|(started, _, _, duration)| started + duration)
            .or(self.quiet_rest_deadline);
        (changed, wake)
    }

    fn dispatch(&mut self, command: PlayerCommand) {
        if self.settings.ambient_mode && matches!(command, PlayerCommand::SetVolume { .. }) {
            return;
        }
        match self.core.dispatch(command) {
            Ok(snapshot) => {
                self.player = snapshot;
                self.sync_playback_state();
                if let Some(track_id) = self.player.track_id {
                    self.request_lyrics(track_id, LyricsIntent::Playback, false);
                }
                self.next_frame = Instant::now();
            }
            Err(error) => {
                eprintln!("player command: {error}");
                self.set_notice(error.to_string());
            }
        }
        self.redraw();
    }

    fn play_indices(&mut self, indices: &[usize], start_row: usize) {
        let tracks: Vec<Track> = indices
            .iter()
            .filter_map(|index| self.library.tracks.get(*index))
            .map(|row| row.track.clone())
            .collect();
        if tracks.is_empty() || start_row >= tracks.len() {
            return;
        }
        match self.core.player.play_queue(tracks, start_row) {
            Ok(snapshot) => {
                self.player = snapshot;
                self.sync_playback_state();
                if let Some(track_id) = self.player.track_id {
                    self.request_lyrics(track_id, LyricsIntent::Playback, false);
                }
                self.next_frame = Instant::now();
            }
            Err(error) => eprintln!("play_queue: {error}"),
        }
        self.redraw();
    }

    fn play_selection(&mut self, indices: &[usize], shuffle: bool) {
        if indices.is_empty() {
            return;
        }
        if self.player.shuffle != shuffle {
            self.dispatch(PlayerCommand::SetShuffle { enabled: shuffle });
        }
        self.play_indices(indices, 0);
    }

    fn rebuild_managed_playlist_cache(&mut self) {
        self.managed_playlist_tracks.clear();
        self.managed_playlist_candidates.clear();
        let Some(path) = self.ui.selected_playlist_path.as_deref() else {
            return;
        };
        if !self
            .custom_playlists
            .iter()
            .any(|playlist| playlist.path.eq_ignore_ascii_case(path))
        {
            return;
        }
        for entry in &self.ui.playlist_entries {
            let key = playlist_path_key(entry);
            if let Some(row) = self
                .library
                .tracks
                .iter()
                .find(|row| playlist_path_key(&row.track.path) == key)
            {
                self.managed_playlist_tracks
                    .push(collection::ManagedPlaylistTrack::new(
                        row.track.title.clone(),
                        row.artist_label.clone(),
                        true,
                    ));
            } else {
                let title = std::path::Path::new(entry)
                    .file_name()
                    .map(|value| value.to_string_lossy().into_owned())
                    .unwrap_or_else(|| entry.clone());
                self.managed_playlist_tracks
                    .push(collection::ManagedPlaylistTrack::new(
                        title,
                        "No disponible",
                        false,
                    ));
            }
        }
        let mut used: std::collections::HashSet<String> = self
            .ui
            .playlist_entries
            .iter()
            .map(|entry| playlist_path_key(entry))
            .collect();
        let needle = ciacco_core::library::fold_text(self.ui.playlist_add_query.trim());
        for (index, row) in self.library.tracks.iter().enumerate() {
            if self.managed_playlist_candidates.len() >= 60 {
                break;
            }
            if !used.insert(playlist_path_key(&row.track.path)) {
                continue;
            }
            if !needle.is_empty() {
                let searchable = format!(
                    "{} {} {}",
                    row.track.title, row.artist_label, row.track.album_title
                );
                if !ciacco_core::library::fold_text(&searchable).contains(&needle) {
                    continue;
                }
            }
            self.managed_playlist_candidates
                .push(collection::ManagedPlaylistCandidate::new(
                    index,
                    row.track.title.clone(),
                    row.artist_label.clone(),
                ));
        }
    }

    fn refresh_managed_playlist_filter(&mut self) {
        self.rebuild_managed_playlist_cache();
        self.ui.playlist_add_scroll = 0.0;
        self.clamp_managed_playlist_scroll();
        self.redraw();
    }

    fn reload_selected_playlist_entries(&mut self) {
        let Some(path) = self.ui.selected_playlist_path.clone() else {
            return;
        };
        match self.core.playlist_entries(&path) {
            Ok(entries) => {
                self.ui.playlist_entries = entries;
                self.ui.managed_playlist_error = None;
            }
            Err(error) => {
                self.ui.managed_playlist_error = Some(error.to_string());
            }
        }
        self.rebuild_managed_playlist_cache();
        self.clamp_managed_playlist_scroll();
    }

    fn clamp_managed_playlist_scroll(&mut self) {
        let layout = self.current_layout();
        let limits = {
            let model = self.view_model(layout, None);
            model
                .managed_playlist
                .as_ref()
                .map(|view| collection::managed_playlist_scroll_limits(&model, view))
        };
        if let Some((track_max, add_max)) = limits {
            self.ui.playlist_track_scroll =
                self.ui.playlist_track_scroll.clamp(0.0, track_max.max(0.0));
            self.ui.playlist_add_scroll = self.ui.playlist_add_scroll.clamp(0.0, add_max.max(0.0));
        }
    }

    fn select_managed_playlist(&mut self, path: String) {
        if self
            .ui
            .selected_playlist_path
            .as_deref()
            .is_none_or(|current| !current.eq_ignore_ascii_case(&path))
        {
            self.ui.playlist_entries.clear();
        }
        self.ui.selected_playlist_path = Some(path);
        self.ui.playlist_add_open = false;
        self.ui.playlist_add_query.clear();
        self.ui.playlist_add_focused = false;
        self.ui.playlist_track_scroll = 0.0;
        self.ui.playlist_add_scroll = 0.0;
        self.ui.managed_playlist_error = None;
        self.managed_playlist_notice = None;
        self.reload_selected_playlist_entries();
    }

    fn managed_playlist_view(&self) -> Option<collection::ManagedPlaylistView<'_>> {
        if self.ui.route != Route::Playlists || self.ui.playlist_dialog.is_some() {
            return None;
        }
        let path = self.ui.selected_playlist_path.as_deref()?;
        let name = self
            .custom_playlists
            .iter()
            .find(|playlist| playlist.path.eq_ignore_ascii_case(path))
            .map(|playlist| playlist.name.as_str())?;
        Some(collection::ManagedPlaylistView {
            name,
            tracks: &self.managed_playlist_tracks,
            error: self.ui.managed_playlist_error.as_deref(),
            notice: self.managed_playlist_notice.as_deref(),
            add_open: self.ui.playlist_add_open,
            add_candidates: &self.managed_playlist_candidates,
            add_query: &self.ui.playlist_add_query,
            add_query_focused: self.ui.playlist_add_focused,
            track_scroll: self.ui.playlist_track_scroll,
            add_scroll: self.ui.playlist_add_scroll,
            hover: self.hover.and_then(managed_playlist_control_for),
            playing_index: None,
        })
    }

    fn keep_managed_playlist_row_visible(&mut self, target: usize) {
        let layout = self.current_layout();
        let (max_track_scroll, _) = {
            let model = self.view_model(layout, None);
            let Some(view) = model.managed_playlist.clone() else {
                return;
            };
            collection::managed_playlist_scroll_limits(&model, &view)
        };
        let row_height = 52.0;
        let visible = ((layout.stage.h - 140.0) / row_height).floor().max(1.0);
        let first = (self.ui.playlist_track_scroll.max(0.0) / row_height).floor();
        let target_row = target as f32;
        if target_row < first {
            self.ui.playlist_track_scroll = target_row * row_height;
        } else if target_row >= first + visible {
            self.ui.playlist_track_scroll = (target_row - visible + 1.0) * row_height;
        }
        self.ui.playlist_track_scroll = self
            .ui
            .playlist_track_scroll
            .clamp(0.0, max_track_scroll.max(0.0));
    }

    fn play_managed_playlist_occurrence(&mut self, occurrence: usize) -> Option<usize> {
        let entries = self.ui.playlist_entries.clone();
        let mut indices = Vec::new();
        let mut start = None;
        for (position, entry) in entries.iter().enumerate() {
            let key = playlist_path_key(entry);
            if let Some(row_index) = self
                .library
                .tracks
                .iter()
                .position(|row| playlist_path_key(&row.track.path) == key)
            {
                if position == occurrence {
                    start = Some(indices.len());
                }
                indices.push(row_index);
            }
        }
        let start = start?;
        self.play_indices(&indices, start);
        Some(start)
    }

    fn play_track_from_route(&mut self, library_index: usize) {
        let indices: Vec<usize> = if self.ui.search_open {
            self.library
                .search_results(&self.ui.search_query)
                .track_indices()
        } else {
            match self.ui.route {
                Route::Songs | Route::Favorites | Route::Genres | Route::Folders => {
                    collection::list_indices(&self.view_model(self.current_layout(), None))
                }
                Route::Albums => {
                    collection::selected_album_index(&self.view_model(self.current_layout(), None))
                        .and_then(|index| self.library.albums.get(index))
                        .map(|album| album.track_indices.clone())
                        .unwrap_or_default()
                }
                Route::Artists => self
                    .ui
                    .selected_artist
                    .as_deref()
                    .and_then(|key| self.library.artist_detail(key))
                    .map(|detail| detail.tracks.indices)
                    .unwrap_or_default(),
                _ => (0..self.library.tracks.len()).collect(),
            }
        };
        if let Some(start) = indices.iter().position(|index| *index == library_index) {
            self.play_indices(&indices, start);
        }
    }

    fn open_artist_key(&mut self, key: String) {
        if self.ui.route == Route::Artists && self.ui.selected_artist.is_none() {
            self.artist_grid_scroll = self.scroll.stage.max(0.0);
        }
        self.navigate_route(Route::Artists);
        self.ui.selected_artist = Some(key);
        self.search_focused = false;
        self.scroll.reset_stage();
        self.redraw();
    }

    fn show_artist_overview(&mut self) {
        self.ui.selected_artist = None;
        self.ui.close_playlist_dialog();
        self.scroll.stage = self.artist_grid_scroll.max(0.0);
        self.redraw();
    }

    fn escape_navigation(&mut self) {
        if self.ui.lyrics_editor_open {
            if self.ui.lyrics_restore_confirm.is_some() {
                self.cancel_restore_previous_lyrics();
            } else {
                self.request_lyrics_editor_close();
            }
            return;
        }
        let overlay_generation = self.plugin_browser_generation;
        let browser_open = self.ui.plugin_browser.is_some();
        let was_artist_detail =
            self.ui.route == Route::Artists && self.ui.selected_artist.is_some();
        if browser_open {
            self.cancel_plugin_download_on_close();
            self.plugin_detail_request = self.plugin_detail_request.wrapping_add(1);
            self.keyboard_focus = None;
        }
        self.ui.escape();
        self.clear_lyrics_restore_state();
        if self.ui.lyrics_editor_open {
            self.set_editor_keyboard_focus(None);
        }
        if browser_open && self.ui.plugin_browser.is_none() {
            self.plugin_browser_generation = overlay_generation.wrapping_add(1);
            self.plugin_auth_poll_at = None;
            for handle in [
                self.plugin_browser_thread.take(),
                self.plugin_auth_poll_thread.take(),
                self.plugin_download_thread.take(),
            ]
            .into_iter()
            .flatten()
            {
                if handle.is_finished() {
                    let _ = handle.join();
                }
            }
        }
        if !self.ui.lyrics_editor_open {
            self.lyrics_editor = None;
            self.lyrics_editor_drag_anchor = None;
            self.set_editor_keyboard_focus(None);
        }
        if was_artist_detail {
            if self.ui.route == Route::Artists && self.ui.selected_artist.is_none() {
                self.scroll.stage = self.artist_grid_scroll.max(0.0);
            } else if self.ui.route != Route::Artists {
                self.scroll.reset_stage();
            }
        } else {
            self.scroll.reset_stage();
        }
    }

    fn toggle_love(&mut self) {
        let Some(index) = self.player.track_id.and_then(|track_id| {
            self.library
                .tracks
                .iter()
                .position(|row| row.track.id == track_id)
        }) else {
            return;
        };
        self.toggle_love_index(index);
    }

    fn toggle_love_index(&mut self, library_index: usize) {
        let Some(row) = self.library.tracks.get(library_index) else {
            return;
        };
        let track_id = row.track.id;
        let new_value = if row.track.love > 0 { 0 } else { 1 };
        if let Err(error) = self.core.db.set_track_love(track_id, new_value) {
            eprintln!("set_track_love: {error}");
            return;
        }
        for row in &mut self.library.tracks {
            if row.track.id == track_id {
                row.track.love = new_value;
            }
        }
        self.redraw();
    }

    /// Mirrors `Store.setLocalTrackDisliked`: persist a recommendation
    /// exclusion without changing the live queue or the current playback.
    fn toggle_dislike(&mut self) {
        let Some(path) = self
            .player
            .track_id
            .and_then(|track_id| {
                self.library
                    .tracks
                    .iter()
                    .find(|row| row.track.id == track_id)
            })
            .map(|row| row.track.path.clone())
            .filter(|path| !path.is_empty())
        else {
            return;
        };
        let next = !self.current_disliked;
        match self
            .core
            .db
            .set_recommendation_exclusion("track", "", &path, "", next)
        {
            Ok(_) => self.current_disliked = next,
            Err(error) => eprintln!("set_recommendation_exclusion: {error}"),
        }
        self.redraw();
    }

    /// Saves the live queue as an M3U playlist without changing playback.
    /// This mirrors the queue drawer's "Guardar" action: duplicate paths keep
    /// their first occurrence, blank names get a stable fallback, and values
    /// that cannot be represented safely on disk are rejected before creation.
    fn save_queue(&mut self) {
        let name = self.ui.queue_save_name.trim().to_owned();
        match self.core.player.save_queue_as_playlist(&name) {
            Ok(_) => {
                self.ui.queue_save_open = false;
                self.ui.queue_save_name.clear();
                self.start_library_load();
                self.set_notice("Cola guardada como lista.");
            }
            Err(error) => {
                eprintln!("save_queue_as_playlist: {error}");
                self.set_notice(error.to_string());
            }
        }
        self.redraw();
    }

    fn add_library_folder_with_picker(&mut self, window: &Window) {
        if self.ui.library_scan_active {
            self.set_notice(
                "Espera a que termine el escaneo o cancélalo antes de añadir una carpeta raíz.",
            );
            return;
        }
        match pick_folder_dialog(window) {
            Ok(Some(path)) => match self.core.add_library_folder(&path.to_string_lossy()) {
                Ok(folder) => {
                    self.ui.library_folder_count = self
                        .core
                        .library_folders()
                        .map(|folders| folders.len())
                        .unwrap_or(self.ui.library_folder_count.saturating_add(1));
                    self.set_notice(format!("Carpeta añadida: {}", folder.path));
                    self.start_library_scan_action();
                }
                Err(error) => self.set_notice(error.to_string()),
            },
            Ok(None) => {}
            Err(error) => {
                self.set_notice(format!("No se pudo abrir el selector de carpetas: {error}"))
            }
        }
    }

    fn start_library_scan_action(&mut self) {
        match self.core.start_library_scan(false) {
            Ok(job_id) => {
                self.library_scan_job = Some(job_id);
                self.ui.library_scan_active = true;
                self.ui.library_scan_status = "Iniciando escaneo…".into();
                self.set_notice("Escaneo de biblioteca iniciado.");
            }
            Err(error) => self.set_notice(error.to_string()),
        }
    }

    fn cancel_library_scan_action(&mut self) {
        if let Some(job_id) = self.library_scan_job.as_deref() {
            if self.core.cancel_job(job_id) {
                self.ui.library_scan_status = "Cancelando escaneo…".into();
                self.set_notice("Cancelando escaneo de biblioteca…");
            } else {
                self.library_scan_job = None;
                self.ui.library_scan_active = false;
                self.redraw();
            }
        }
    }

    fn custom_playlist_for_index(
        &self,
        index: usize,
    ) -> Option<ciacco_core::models::CustomPlaylist> {
        let path = self.library.playlists.get(index)?.path.clone();
        self.custom_playlists
            .iter()
            .find(|playlist| playlist.path == path)
            .cloned()
    }

    fn submit_playlist_dialog(&mut self) {
        let Some(kind) = self.ui.playlist_dialog.clone() else {
            return;
        };
        let mut created_playlist: Option<ciacco_core::models::CustomPlaylist> = None;
        let mut renamed_path: Option<(String, ciacco_core::models::CustomPlaylist)> = None;
        let mut deleted_path: Option<String> = None;
        let result = match kind {
            PlaylistDialogKind::Create => {
                let name = self.ui.playlist_draft.trim().to_owned();
                self.core.create_custom_playlist(&name).map(|playlist| {
                    let message = format!("Lista «{}» creada.", playlist.name);
                    created_playlist = Some(playlist);
                    message
                })
            }
            PlaylistDialogKind::Rename { path } => {
                let name = self.ui.playlist_draft.trim().to_owned();
                self.core
                    .rename_custom_playlist(&path, &name)
                    .map(|playlist| {
                        let message = format!("Lista renombrada a «{}».", playlist.name);
                        renamed_path = Some((path.clone(), playlist));
                        message
                    })
            }
            PlaylistDialogKind::Delete { path, name } => {
                self.core.delete_custom_playlist(&path).map(|_| {
                    deleted_path = Some(path.clone());
                    format!("Lista «{name}» eliminada.")
                })
            }
        };
        match result {
            Ok(message) => {
                self.ui.close_playlist_dialog();
                if let Some(playlist) = created_playlist {
                    let path = playlist.path.clone();
                    let listed = ciacco_core::models::Playlist {
                        name: playlist.name.clone(),
                        path: playlist.path.clone(),
                        folder_name: "Mis listas".into(),
                        track_count: playlist.track_paths.len() as u32,
                    };
                    if let Some(existing) = self
                        .custom_playlists
                        .iter_mut()
                        .find(|current| current.path.eq_ignore_ascii_case(&path))
                    {
                        *existing = playlist;
                    } else {
                        self.custom_playlists.push(playlist);
                    }
                    if !self
                        .library
                        .playlists
                        .iter()
                        .any(|existing| existing.path.eq_ignore_ascii_case(&path))
                    {
                        self.library.playlists.push(listed);
                    }
                    self.ui.custom_playlist_paths.insert(path.clone());
                    self.select_managed_playlist(path);
                }
                if let Some((old, playlist)) = renamed_path {
                    let new = playlist.path.clone();
                    if let Some(existing) = self
                        .custom_playlists
                        .iter_mut()
                        .find(|current| current.path.eq_ignore_ascii_case(&old))
                    {
                        *existing = playlist.clone();
                    }
                    self.ui
                        .custom_playlist_paths
                        .retain(|candidate| !candidate.eq_ignore_ascii_case(&old));
                    self.ui.custom_playlist_paths.insert(new.clone());
                    if let Some(listed) = self
                        .library
                        .playlists
                        .iter_mut()
                        .find(|current| current.path.eq_ignore_ascii_case(&old))
                    {
                        listed.name = playlist.name.clone();
                        listed.path = new.clone();
                        listed.track_count = playlist.track_paths.len() as u32;
                    }
                    if self
                        .ui
                        .selected_playlist_path
                        .as_deref()
                        .is_some_and(|selected| selected.eq_ignore_ascii_case(&old))
                    {
                        self.ui.selected_playlist_path = Some(new);
                        self.reload_selected_playlist_entries();
                    }
                }
                if let Some(path) = deleted_path {
                    self.custom_playlists
                        .retain(|current| !current.path.eq_ignore_ascii_case(&path));
                    self.library
                        .playlists
                        .retain(|current| !current.path.eq_ignore_ascii_case(&path));
                    self.ui
                        .custom_playlist_paths
                        .retain(|current| !current.eq_ignore_ascii_case(&path));
                    if self
                        .ui
                        .selected_playlist_path
                        .as_deref()
                        .is_some_and(|selected| selected.eq_ignore_ascii_case(&path))
                    {
                        self.ui.selected_playlist_path = None;
                        self.ui.playlist_entries.clear();
                        self.ui.playlist_add_open = false;
                        self.ui.playlist_track_scroll = 0.0;
                        self.ui.playlist_add_scroll = 0.0;
                        self.ui.managed_playlist_error = None;
                        self.managed_playlist_tracks.clear();
                        self.managed_playlist_candidates.clear();
                    }
                }
                self.start_library_load();
                self.set_notice(message);
            }
            Err(error) => {
                self.ui.playlist_error = Some(error.to_string());
                self.redraw();
            }
        }
    }

    fn handle_playlist_dialog_key(&mut self, event: &winit::event::KeyEvent) {
        let Some(kind) = self.ui.playlist_dialog.clone() else {
            return;
        };
        let code = match event.physical_key {
            PhysicalKey::Code(code) => code,
            _ => return,
        };
        let ctrl = self.modifiers.control_key();
        let shift = self.modifiers.shift_key();
        let alt = self.modifiers.alt_key();
        if code == KeyCode::Escape {
            self.ui.close_playlist_dialog();
            self.redraw();
            return;
        }
        if code == KeyCode::Tab {
            self.ui.playlist_dialog_focus = kind.cycle_focus(self.ui.playlist_dialog_focus, shift);
            self.redraw();
            return;
        }
        let enter = matches!(code, KeyCode::Enter | KeyCode::NumpadEnter);
        let space = code == KeyCode::Space && !ctrl && !alt;
        let activate =
            enter || (space && self.ui.playlist_dialog_focus != PlaylistDialogFocus::Field);
        if activate {
            match playlist_enter_activation(&kind, self.ui.playlist_dialog_focus) {
                PlaylistActivation::Submit => self.submit_playlist_dialog(),
                PlaylistActivation::Close => {
                    self.ui.close_playlist_dialog();
                    self.redraw();
                }
            }
            return;
        }
        if self.ui.playlist_dialog_focus != PlaylistDialogFocus::Field || !kind.has_field() {
            return;
        }
        self.edit_playlist_draft_key(event, code, ctrl, shift, alt);
        self.redraw();
    }

    fn handle_playlist_add_search_key(&mut self, window: &Window, event: &winit::event::KeyEvent) {
        let code = match event.physical_key {
            PhysicalKey::Code(code) => code,
            _ => return,
        };
        let ctrl = self.modifiers.control_key();
        let shift = self.modifiers.shift_key();
        let alt = self.modifiers.alt_key();
        let mut query_changed = false;
        let mut scroll_amount = 0.0_f32;
        let mut scroll_to_end = false;
        let mut close = false;
        match code {
            KeyCode::Escape => close = true,
            KeyCode::Tab => {
                self.ui.playlist_add_focused = false;
                self.move_keyboard_focus(shift);
                self.redraw();
                return;
            }
            KeyCode::Enter | KeyCode::NumpadEnter => {
                if !self.managed_playlist_candidates.is_empty() {
                    self.execute_control(ControlId::PlaylistAddCandidate(0), 0.0, window);
                }
                return;
            }
            KeyCode::Backspace => {
                query_changed = self.ui.playlist_add_query.pop().is_some();
            }
            KeyCode::KeyA if ctrl => {
                query_changed = !self.ui.playlist_add_query.is_empty();
                self.ui.playlist_add_query.clear();
            }
            KeyCode::KeyC if ctrl => {
                let query = self.ui.playlist_add_query.clone();
                if let Err(error) = self.clipboard.write_text(&query) {
                    self.managed_playlist_notice =
                        Some(format!("No se pudo copiar el filtro: {error}"));
                }
            }
            KeyCode::KeyX if ctrl => {
                let query = self.ui.playlist_add_query.clone();
                match self.clipboard.write_text(&query) {
                    Ok(()) => {
                        query_changed = !query.is_empty();
                        self.ui.playlist_add_query.clear();
                    }
                    Err(error) => {
                        self.managed_playlist_notice =
                            Some(format!("No se pudo cortar el filtro: {error}"));
                    }
                }
            }
            KeyCode::KeyV if ctrl => match self.clipboard.read_text() {
                Ok(text) => {
                    let remaining =
                        MAX_SEARCH_CHARS.saturating_sub(self.ui.playlist_add_query.chars().count());
                    let addition: String = sanitize_playlist_name_input(&text)
                        .chars()
                        .take(remaining)
                        .collect();
                    if !addition.is_empty() {
                        self.ui.playlist_add_query.push_str(&addition);
                        query_changed = true;
                    }
                }
                Err(error) => {
                    self.managed_playlist_notice =
                        Some(format!("No se pudo pegar del portapapeles: {error}"));
                }
            },
            KeyCode::PageUp => scroll_amount = -126.0,
            KeyCode::PageDown => scroll_amount = 126.0,
            KeyCode::ArrowUp => scroll_amount = -42.0,
            KeyCode::ArrowDown => scroll_amount = 42.0,
            KeyCode::Home => scroll_to_end = false,
            KeyCode::End => scroll_to_end = true,
            _ if !ctrl && !alt => {
                if let Some(text) = event.text.as_deref() {
                    let remaining =
                        MAX_SEARCH_CHARS.saturating_sub(self.ui.playlist_add_query.chars().count());
                    let addition: String = sanitize_playlist_name_input(text)
                        .chars()
                        .take(remaining)
                        .collect();
                    if !addition.is_empty() {
                        self.ui.playlist_add_query.push_str(&addition);
                        query_changed = true;
                    }
                }
            }
            _ => {}
        }
        if close {
            self.ui.playlist_add_open = false;
            self.ui.playlist_add_scroll = 0.0;
            self.ui.playlist_add_query.clear();
            self.ui.playlist_add_focused = false;
            self.redraw();
            return;
        }
        if query_changed {
            self.refresh_managed_playlist_filter();
            return;
        }
        if code == KeyCode::Home || code == KeyCode::End || scroll_amount != 0.0 {
            let layout = self.current_layout();
            let add_max = {
                let model = self.view_model(layout, None);
                model
                    .managed_playlist
                    .as_ref()
                    .map(|view| collection::managed_playlist_scroll_limits(&model, view).1)
                    .unwrap_or(0.0)
            };
            self.ui.playlist_add_scroll = if scroll_to_end {
                add_max
            } else if code == KeyCode::Home {
                0.0
            } else {
                (self.ui.playlist_add_scroll + scroll_amount).clamp(0.0, add_max.max(0.0))
            };
            self.redraw();
        }
    }

    fn edit_playlist_draft_key(
        &mut self,
        event: &winit::event::KeyEvent,
        code: KeyCode,
        ctrl: bool,
        shift: bool,
        alt: bool,
    ) {
        let draft = std::mem::take(&mut self.ui.playlist_draft);
        let mut editor = LyricsEditor::new(draft);
        let anchor = self.ui.playlist_selection_anchor;
        let cursor = self.ui.playlist_cursor.min(editor.len());
        if anchor.is_some() || editor.cursor_byte() != cursor {
            editor.set_selection(anchor.unwrap_or(cursor).min(editor.len()), cursor);
        }
        let before = editor.text().to_owned();
        let mut handled = false;
        let mut clipboard_error = None;
        if ctrl && code == KeyCode::KeyV {
            handled = true;
            match self.clipboard.read_text() {
                Ok(text) => {
                    let addition = bounded_playlist_addition(&editor, &text);
                    if !addition.is_empty() {
                        editor.insert_text(&addition);
                    }
                }
                Err(error) => {
                    clipboard_error = Some(format!("No se pudo pegar del portapapeles: {error}"));
                }
            }
        } else if matches!(code, KeyCode::Enter | KeyCode::NumpadEnter) {
            handled = true;
        } else if let Some(key) = Self::editor_key(code) {
            let outcome = editor.handle_key(
                key,
                EditorModifiers { ctrl, shift, alt },
                &mut self.clipboard,
            );
            handled = outcome.handled;
            clipboard_error = outcome.clipboard_error;
        }
        if !handled && !ctrl && !alt {
            if let Some(text) = event.text.as_deref() {
                let addition = bounded_playlist_addition(&editor, text);
                if !addition.is_empty() {
                    editor.insert_text(&addition);
                }
            }
        }
        let changed = editor.text() != before;
        let selection_anchor = editor.selection().map(|range| {
            if editor.cursor_byte() == range.start {
                range.end
            } else {
                range.start
            }
        });
        self.ui.playlist_draft = editor.text().to_owned();
        self.ui.playlist_cursor = editor.cursor_byte();
        self.ui.playlist_selection_anchor = selection_anchor;
        if let Some(error) = clipboard_error {
            self.ui.playlist_error = Some(error);
        } else if changed {
            self.ui.playlist_error = None;
        }
    }

    /// `Vaciar` removes everything after the current song and leaves the
    /// playback snapshot and current item untouched.
    fn clear_queue_rest(&mut self) {
        let entry = self
            .queue
            .get(self.player.queue_index)
            .map(|item| item.entry_id.clone());
        if let Some(entry_id) = entry {
            match self.core.player.clear_queue_except_entry(&entry_id) {
                Ok((snapshot, _removed)) => {
                    self.player = snapshot;
                    self.sync_playback_state();
                    self.ui.queue_save_open = false;
                    self.ui.queue_save_name.clear();
                    self.scroll.queue = 0.0;
                }
                Err(error) => eprintln!("clear_queue_except_entry: {error}"),
            }
        }
        self.redraw();
    }

    fn seek_fraction(&mut self, rect: Rect, x: f32) {
        let duration = self.player.duration_ms.max(self.progress.duration_ms);
        if duration == 0 || rect.w <= 0.0 {
            return;
        }
        let ratio = ((x - rect.x) / rect.w).clamp(0.0, 1.0);
        let position = (duration as f64 * f64::from(ratio)).round() as u64;
        self.dispatch(PlayerCommand::Seek {
            position_ms: position.min(duration),
        });
    }

    fn set_volume_fraction(&mut self, rect: Rect, x: f32) {
        if rect.w <= 0.0 {
            return;
        }
        let volume = ((x - rect.x) / rect.w).clamp(0.0, 1.0);
        if volume > 0.001 {
            self.volume_before_mute = volume;
        }
        self.dispatch(PlayerCommand::SetVolume { volume });
    }

    fn toggle_mute(&mut self) {
        if self.player.volume > 0.001 {
            self.volume_before_mute = self.player.volume;
            self.dispatch(PlayerCommand::SetVolume { volume: 0.0 });
        } else {
            let volume = self.volume_before_mute.clamp(0.05, 1.0);
            self.dispatch(PlayerCommand::SetVolume { volume });
        }
    }

    fn sync_pairing_available(&self) -> bool {
        self.settings.sync_enabled
            || self.ui.sync_server_running
            || self.ui.sync_server_busy.is_some()
            || self
                .ui
                .sync_server_info
                .as_ref()
                .is_some_and(|info| info.running || info.token.is_some())
            || !self.settings.sync_token.trim().is_empty()
    }

    fn toggle_sync_pairing(&mut self) {
        if !self.ui.sync_pairing_visible && !self.sync_pairing_available() {
            self.set_settings_error(
                "Activa Sincronización LAN para generar el enlace y el QR de emparejamiento."
                    .to_owned(),
                None,
            );
            self.redraw();
            return;
        }
        self.ui.sync_pairing_visible = !self.ui.sync_pairing_visible;
        self.sync_info_poll_at = None;
        self.clear_settings_error();
        let layout = self.current_layout();
        self.refresh_scroll_limits(layout);
        self.redraw();
    }

    fn toggle_sync_advanced(&mut self) {
        self.ui.sync_advanced_open = !self.ui.sync_advanced_open;
        self.clear_settings_error();
        if self.ui.sync_advanced_open {
            self.ui.sync_port_draft = self.settings.sync_port.to_string();
        } else {
            self.ui.sync_port_focused = false;
        }
        let layout = self.current_layout();
        self.refresh_scroll_limits(layout);
        self.redraw();
    }

    fn focus_sync_port(&mut self) {
        if self.ui.sync_server_busy.is_some() {
            self.set_settings_error(
                "Espera a que termine la operación LAN en curso antes de editar el puerto.",
                Some(132),
            );
            self.redraw();
            return;
        }
        if !self.ui.sync_port_focused {
            self.ui.sync_port_draft = self.settings.sync_port.to_string();
        }
        self.ui.sync_port_focused = true;
        self.clear_settings_error();
        self.redraw();
    }

    fn apply_sync_port(&mut self) {
        if self.ui.sync_server_busy.is_some() {
            self.set_settings_error(
                "Espera a que termine la operación LAN en curso antes de cambiar el puerto.",
                Some(133),
            );
            self.redraw();
            return;
        }
        let parsed = self
            .ui
            .sync_port_draft
            .trim()
            .parse::<u16>()
            .ok()
            .filter(|port| (1024..=65535).contains(port));
        let Some(port) = parsed else {
            self.set_settings_error(
                "El puerto LAN debe ser un número entero entre 1024 y 65535.",
                Some(133),
            );
            self.ui.sync_port_focused = true;
            self.redraw();
            return;
        };
        let was_running = self.settings.sync_enabled || self.ui.sync_server_running;
        self.ui.settings_error_retry = Some(133);
        self.apply_settings_patch(
            SettingsPatch {
                sync_port: Some(port),
                ..Default::default()
            },
            ciacco_core::settings::SettingsCapabilities::default(),
        );
        if self.settings.sync_port != port {
            self.ui.sync_port_focused = true;
            return;
        }
        self.ui.sync_port_draft = port.to_string();
        self.ui.sync_port_focused = false;
        if was_running {
            self.request_sync_server(true, false);
            self.set_notice(format!(
                "Puerto LAN actualizado a {port}; reiniciando el servidor."
            ));
        } else {
            self.set_notice(format!("Puerto LAN actualizado a {port}."));
        }
    }

    fn copy_sync_field(&mut self, kind: u8) {
        let info = self
            .ui
            .sync_server_info
            .as_ref()
            .filter(|info| info.running);
        let value = match kind {
            0 => info.and_then(|info| info.url.as_deref()),
            1 => info
                .and_then(|info| info.token.as_deref())
                .or_else(|| Some(self.settings.sync_token.as_str())),
            _ => info.and_then(|info| info.wan_url.as_deref()),
        }
        .filter(|value| !value.trim().is_empty());
        let Some(value) = value else {
            self.set_settings_error(
                "Ese dato de emparejamiento no está disponible; inicia o actualiza el servidor LAN."
                    .to_owned(),
                None,
            );
            self.redraw();
            return;
        };
        let label = match kind {
            0 => "El enlace de emparejamiento se copió al portapapeles.",
            1 => "El token de emparejamiento se copió al portapapeles.",
            _ => "La URL WAN se copió al portapapeles.",
        };
        match self.clipboard.write_text(value) {
            Ok(()) => {
                self.clear_settings_error();
                self.set_notice(label);
            }
            Err(error) => {
                self.set_settings_error(
                    format!("No se pudo copiar el dato de emparejamiento: {error}"),
                    Some(137 + kind as usize),
                );
                self.redraw();
            }
        }
    }

    fn clear_settings_error(&mut self) {
        self.ui.settings_error = None;
        self.ui.settings_error_retry = None;
    }

    fn set_settings_error(&mut self, message: impl Into<String>, retry: Option<usize>) {
        self.ui.settings_error = Some(message.into());
        self.ui.settings_error_retry = retry;
    }

    fn apply_setting(&mut self, action: settings::SettingAction) {
        use settings::SettingAction as Action;
        self.clear_settings_error();
        self.ui.settings_error_retry = setting_retry_id(action);
        if self.ui.sync_server_busy.is_some()
            && matches!(
                action,
                Action::ToggleSync
                    | Action::FocusSyncPort
                    | Action::ApplySyncPort
                    | Action::SetSyncProfile(_)
            )
        {
            self.set_settings_error(
                "Espera a que termine la operación LAN en curso antes de cambiar su configuración."
                    .to_owned(),
                setting_retry_id(action),
            );
            self.redraw();
            return;
        }
        if matches!(action, Action::JumpMotion | Action::JumpTheme) {
            let layout = self.current_layout();
            let to_motion = matches!(action, Action::JumpMotion);
            let target = {
                let model = self.view_model(layout, None);
                settings::appearance_jump_scroll(&model, to_motion)
            };
            self.scroll.stage = target;
            self.refresh_scroll_limits(layout);
            self.redraw();
            return;
        }
        if matches!(
            action,
            Action::ToggleCustomColors
                | Action::FocusAccentHex
                | Action::ApplyAccentHex
                | Action::FocusFallbackHex
                | Action::ApplyFallbackHex
        ) {
            self.apply_custom_colors_action(action);
            return;
        }
        if matches!(action, Action::CycleWhisperModel) {
            self.cycle_whisper_model();
            return;
        }
        if matches!(action, Action::ToggleLocalAlignRuntime) {
            self.toggle_local_align_model();
            return;
        }
        if matches!(action, Action::CycleSyncPlan) {
            self.cycle_sync_plan();
            return;
        }
        if matches!(action, Action::ToggleSync) {
            self.toggle_sync_server();
            return;
        }
        if matches!(action, Action::ToggleAutoCheckUpdates) {
            self.toggle_auto_check_updates();
            return;
        }
        if matches!(action, Action::CheckUpdatesNow) {
            self.start_update_check(true);
            return;
        }
        if matches!(action, Action::OpenUpdateRelease) {
            self.open_update_release_url();
            return;
        }
        if matches!(action, Action::SyncPairingToggle) {
            self.toggle_sync_pairing();
            return;
        }
        if matches!(action, Action::SyncAdvancedToggle) {
            self.toggle_sync_advanced();
            return;
        }
        if matches!(action, Action::FocusSyncPort) {
            self.focus_sync_port();
            return;
        }
        if matches!(action, Action::ApplySyncPort) {
            self.apply_sync_port();
            return;
        }
        if let Action::SetSyncProfile(value) = action {
            let profile = match value {
                "compact192" => ciacco_core::models::SyncProfile::Compact192,
                "compact256" => ciacco_core::models::SyncProfile::Compact256,
                _ => ciacco_core::models::SyncProfile::Original,
            };
            let was_running = self.settings.sync_enabled || self.ui.sync_server_running;
            self.apply_settings_patch(
                SettingsPatch {
                    sync_profile: Some(profile),
                    ..Default::default()
                },
                ciacco_core::settings::SettingsCapabilities::default(),
            );
            if self.settings.sync_profile == profile && self.ui.settings_error.is_none() {
                let label = match profile {
                    ciacco_core::models::SyncProfile::Original => "Original",
                    ciacco_core::models::SyncProfile::Compact192 => "192 kbps",
                    ciacco_core::models::SyncProfile::Compact256 => "256 kbps",
                };
                self.set_notice(format!("Perfil de sincronización LAN: {label}."));
                if was_running {
                    self.request_sync_server(true, false);
                }
            }
            return;
        }
        if matches!(action, Action::SyncCopyUrl) {
            self.copy_sync_field(0);
            return;
        }
        if matches!(action, Action::SyncCopyToken) {
            self.copy_sync_field(1);
            return;
        }
        if matches!(action, Action::SyncCopyWanUrl) {
            self.copy_sync_field(2);
            return;
        }
        let current = self.core.settings.get();
        let mut capabilities = ciacco_core::settings::SettingsCapabilities::default();
        let mut patch = match action {
            Action::SetTheme(mode) => SettingsPatch {
                theme: Some(mode.to_owned()),
                ..Default::default()
            },
            Action::SetAccent(value) => SettingsPatch {
                accent_color: Some(value.to_owned()),
                follow_album_cover_color: Some(false),
                ..Default::default()
            },
            Action::SetFallback(value) => SettingsPatch {
                fallback_accent_color: Some(value.to_owned()),
                ..Default::default()
            },
            Action::ToggleAlbumColor => SettingsPatch {
                follow_album_cover_color: Some(!current.follow_album_cover_color),
                ..Default::default()
            },
            Action::ToggleLiteMode => SettingsPatch {
                lite_mode: Some(!current.lite_mode),
                ..Default::default()
            },
            Action::SetBloomStyle(value) => SettingsPatch {
                bloom_style: Some(value.to_owned()),
                ..Default::default()
            },
            Action::SetBloomIntensity(value) => SettingsPatch {
                bloom_intensity: Some(match value {
                    "off" => BloomIntensity::Off,
                    "subtle" => BloomIntensity::Subtle,
                    _ => BloomIntensity::Intense,
                }),
                ..Default::default()
            },
            Action::ToggleTheme => SettingsPatch {
                theme: Some(
                    if current.theme == "light" {
                        "dark"
                    } else {
                        "light"
                    }
                    .to_owned(),
                ),
                ..SettingsPatch::default()
            },
            Action::ToggleReducedMotion => SettingsPatch {
                reduced_motion: Some(!current.reduced_motion),
                ..SettingsPatch::default()
            },
            Action::ToggleGapless => SettingsPatch {
                gapless_playback: Some(!current.gapless_playback),
                ..SettingsPatch::default()
            },
            Action::ToggleInfiniteQueue => SettingsPatch {
                infinite_queue: Some(!current.infinite_queue),
                ..SettingsPatch::default()
            },
            Action::ToggleEqualizer => SettingsPatch {
                eq_enabled: Some(!current.equalizer.enabled),
                ..SettingsPatch::default()
            },
            Action::ToggleInternet => SettingsPatch {
                internet_enabled: Some(!current.internet_enabled),
                ..SettingsPatch::default()
            },
            Action::ToggleAutoAnalyze => SettingsPatch {
                auto_analyze_library: Some(!current.auto_analyze_library),
                ..Default::default()
            },
            Action::ToggleAmbient => SettingsPatch {
                ambient_mode: Some(!current.ambient_mode),
                ..Default::default()
            },
            Action::ToggleOnlineLyrics => SettingsPatch {
                download_lyrics_online: Some(!current.download_lyrics_online),
                ..Default::default()
            },
            Action::ToggleSaveLyrics => SettingsPatch {
                save_lyrics_to_lrc: Some(!current.save_lyrics_to_lrc),
                ..Default::default()
            },
            Action::ToggleLocalLyricsRepair => SettingsPatch {
                local_lyrics_repair: Some(!current.local_lyrics_repair),
                ..Default::default()
            },
            Action::ToggleKaraokeHeuristic => SettingsPatch {
                karaoke_heuristic: Some(!current.karaoke_heuristic),
                ..Default::default()
            },
            Action::CycleCrossfade => {
                const OPTIONS: [u32; 5] = [0, 3, 5, 8, 10];
                let next = OPTIONS
                    .iter()
                    .copied()
                    .find(|value| *value > current.crossfade_seconds)
                    .unwrap_or(OPTIONS[0]);
                SettingsPatch {
                    crossfade_ms: Some(next * 1_000),
                    ..Default::default()
                }
            }
            Action::CycleVolume => {
                let current = current.playback_volume().clamp(0.0, 1.0);
                let step = (current * 20.0).round() as i32;
                let next = ((step + 1).rem_euclid(21)) as f32 / 20.0;
                SettingsPatch {
                    volume: Some(next),
                    ..Default::default()
                }
            }
            Action::CycleOutputDevice => {
                if self.output_devices.is_empty() {
                    self.output_devices = ciacco_core::audio::list_output_devices();
                }
                capabilities = ciacco_core::settings::SettingsCapabilities::from_output_devices(
                    self.output_devices.iter().cloned(),
                );
                let next = match current.output_device.as_deref() {
                    None => self.output_devices.first().cloned(),
                    Some(selected) => self
                        .output_devices
                        .iter()
                        .position(|device| device == selected)
                        .and_then(|index| self.output_devices.get(index + 1).cloned()),
                };
                if current.output_device.is_none() && next.is_none() {
                    self.set_settings_error(
                        "No se enumeraron salidas de audio disponibles",
                        Some(105),
                    );
                    self.redraw();
                    return;
                }
                SettingsPatch {
                    output_device: Some(next),
                    ..Default::default()
                }
            }
            Action::CycleReplayGain => {
                use ciacco_core::models::ReplayGainMode;
                let next = match current.replay_gain_mode {
                    ReplayGainMode::Off => ReplayGainMode::Track,
                    ReplayGainMode::Track => ReplayGainMode::Album,
                    ReplayGainMode::Album => ReplayGainMode::Off,
                };
                SettingsPatch {
                    replaygain_mode: Some(next),
                    ..Default::default()
                }
            }
            Action::CycleBassBand => {
                const OPTIONS: [f32; 5] = [-6.0, -3.0, 0.0, 3.0, 6.0];
                let current_gain = current.equalizer.bands[0];
                let next = OPTIONS
                    .iter()
                    .copied()
                    .find(|value| *value > current_gain + 0.01)
                    .unwrap_or(OPTIONS[0]);
                let mut equalizer = current.equalizer.clone();
                equalizer.bands[0] = next;
                equalizer.preset = "Personalizado".into();
                SettingsPatch {
                    equalizer: Some(equalizer),
                    ..Default::default()
                }
            }
            Action::ToggleMultiband => {
                let mut equalizer = current.equalizer.clone();
                equalizer.multiband.enabled = !equalizer.multiband.enabled;
                SettingsPatch {
                    equalizer: Some(equalizer),
                    ..Default::default()
                }
            }
            Action::JumpMotion
            | Action::JumpTheme
            | Action::ToggleCustomColors
            | Action::FocusAccentHex
            | Action::ApplyAccentHex
            | Action::FocusFallbackHex
            | Action::ApplyFallbackHex
            | Action::CycleWhisperModel
            | Action::ToggleLocalAlignRuntime
            | Action::CycleSyncPlan
            | Action::ToggleSync
            | Action::ToggleAutoCheckUpdates
            | Action::CheckUpdatesNow
            | Action::OpenUpdateRelease
            | Action::SyncPairingToggle
            | Action::SyncAdvancedToggle
            | Action::FocusSyncPort
            | Action::ApplySyncPort
            | Action::SetSyncProfile(_)
            | Action::SyncCopyUrl
            | Action::SyncCopyToken
            | Action::SyncCopyWanUrl
            | Action::AddLibraryFolder
            | Action::ToggleLibraryScan => {
                unreachable!("handled before patching")
            }
        };
        if matches!(action, Action::CycleOutputDevice)
            && patch.output_device.as_ref().is_some_and(Option::is_some)
            && !capabilities
                .output_devices
                .as_ref()
                .is_some_and(|devices| !devices.is_empty())
        {
            self.set_settings_error("No se enumeraron salidas de audio disponibles", Some(105));
            self.redraw();
            return;
        }
        self.apply_settings_patch(std::mem::take(&mut patch), capabilities);
    }

    fn apply_settings_patch(
        &mut self,
        patch: SettingsPatch,
        capabilities: ciacco_core::settings::SettingsCapabilities,
    ) {
        match self.core.apply_settings_patch(patch, &capabilities) {
            Ok(result) => {
                let next_policy = lyrics_policy_key(&result.settings);
                let lyrics_policy_changed = next_policy != self.lyrics_policy;
                let previous_internet = self.settings.internet_enabled;
                let internet_enabled = result.settings.internet_enabled;
                let auto_check_updates = result.settings.auto_check_updates;
                self.settings = result.settings;
                self.lyrics_policy = next_policy;
                self.clear_settings_error();
                if result.player_changed {
                    self.player = self.core.snapshot();
                }
                self.rebuild_theme();
                self.effect_context = None;
                self.effect_dirty = true;
                self.refresh_local_align_status();
                self.queue_plugin_service_resume();
                if lyrics_policy_changed {
                    if let Some(track_id) = self.player.track_id {
                        self.request_lyrics(track_id, LyricsIntent::Playback, true);
                    }
                }
                if !internet_enabled {
                    self.invalidate_update_check();
                } else if !previous_internet && auto_check_updates {
                    self.schedule_automatic_update_check();
                }
                self.redraw();
            }
            Err(error) => {
                self.ui.settings_error = Some(error.to_string());
                eprintln!("settings patch: {error}");
                self.redraw();
            }
        }
    }

    fn apply_custom_colors_action(&mut self, action: settings::SettingAction) {
        use settings::SettingAction;
        match action {
            SettingAction::ToggleCustomColors => {
                let open = !self.ui.settings_colors_open;
                self.ui.settings_colors_open = open;
                self.ui.settings_hex_focus = None;
                self.ui.settings_hex_error = None;
                if open {
                    self.ui.settings_hex_accent = self.settings.accent_color.to_ascii_lowercase();
                    self.ui.settings_hex_fallback =
                        self.settings.fallback_accent_color.to_ascii_lowercase();
                }
            }
            SettingAction::FocusAccentHex => {
                self.ui.settings_hex_focus = Some(0);
                self.ui.settings_hex_error = None;
            }
            SettingAction::FocusFallbackHex => {
                self.ui.settings_hex_focus = Some(1);
                self.ui.settings_hex_error = None;
            }
            SettingAction::ApplyAccentHex => {
                self.commit_custom_color(false);
                return;
            }
            SettingAction::ApplyFallbackHex => {
                self.commit_custom_color(true);
                return;
            }
            _ => {}
        }
        self.redraw();
    }

    fn commit_custom_color(&mut self, backup: bool) {
        let field = usize::from(backup);
        let draft = if backup {
            self.ui.settings_hex_fallback.trim().to_owned()
        } else {
            self.ui.settings_hex_accent.trim().to_owned()
        };
        if !settings::valid_hex_color(&draft) {
            self.ui.settings_hex_error = Some(field);
            self.set_settings_error(
                HEX_COLOR_ERROR.to_owned(),
                Some(if backup { 274 } else { 272 }),
            );
            self.redraw();
            return;
        }
        let normalized = draft.to_ascii_lowercase();
        let current = self.core.settings.get();
        let unchanged = if backup {
            normalized.eq_ignore_ascii_case(&current.fallback_accent_color)
        } else {
            !current.follow_album_cover_color
                && normalized.eq_ignore_ascii_case(&current.accent_color)
        };
        if !unchanged {
            let patch = if backup {
                SettingsPatch {
                    fallback_accent_color: Some(normalized),
                    ..Default::default()
                }
            } else {
                SettingsPatch {
                    accent_color: Some(normalized),
                    follow_album_cover_color: Some(false),
                    ..Default::default()
                }
            };
            self.ui.settings_error_retry = Some(if backup { 274 } else { 272 });
            self.apply_settings_patch(
                patch,
                ciacco_core::settings::SettingsCapabilities::default(),
            );
            if self.ui.settings_error.is_some() {
                self.ui.settings_hex_error = Some(field);
                self.redraw();
                return;
            }
        }
        self.ui.settings_hex_accent = self.settings.accent_color.to_ascii_lowercase();
        self.ui.settings_hex_fallback = self.settings.fallback_accent_color.to_ascii_lowercase();
        self.ui.settings_hex_focus = None;
        self.ui.settings_hex_error = None;
        if self.ui.settings_error.as_deref() == Some(HEX_COLOR_ERROR) {
            self.clear_settings_error();
        }
        self.redraw();
    }

    fn execute_control(&mut self, control: ControlId, x: f32, window: &Window) {
        let layout = self.current_layout();
        let keep_hex_focus = matches!(
            control,
            ControlId::SettingsToggle(271) | ControlId::SettingsToggle(273)
        );
        if !keep_hex_focus && self.ui.settings_hex_focus.take().is_some() {
            self.redraw();
        }
        let keep_sync_port_focus =
            matches!(control, ControlId::SettingsToggle(132)) && self.ui.sync_server_busy.is_none();
        let keep_sync_port_draft =
            matches!(control, ControlId::SettingsToggle(133)) && self.ui.sync_server_busy.is_none();
        if self.ui.sync_port_focused && !keep_sync_port_focus {
            self.ui.sync_port_focused = false;
            if !keep_sync_port_draft {
                self.ui.sync_port_draft = self.settings.sync_port.to_string();
            }
        }
        if !matches!(control, ControlId::PluginUninstall(_)) {
            self.ui.plugin_uninstall_confirm = None;
        }
        if !matches!(control, ControlId::CollectionFolderRemove(_))
            && self.ui.folder_remove_confirm.take().is_some()
        {
            self.redraw();
        }
        if !matches!(control, ControlId::PlaylistAddSearch) && self.ui.playlist_add_focused {
            self.ui.playlist_add_focused = false;
            self.redraw();
        }
        match control {
            ControlId::WindowMinimize => window.set_minimized(true),
            ControlId::WindowMaximize => window.set_maximized(!window.is_maximized()),
            ControlId::WindowClose => {
                self.cleanup();
                std::process::exit(0);
            }
            ControlId::WindowBack => {
                self.search_focused = false;
                self.escape_navigation();
            }
            ControlId::SearchField => {
                self.ui.open_search();
                self.search_focused = true;
                self.scroll.reset_stage();
            }
            ControlId::SearchTab(tab) => {
                self.ui.search_tab = tab;
                self.scroll.reset_stage();
            }
            ControlId::SearchClear => {
                self.ui.search_tab = 0;
                self.ui.search_query.clear();
                self.search_focused = true;
                self.scroll.reset_stage();
            }
            ControlId::SidebarRoute(route) => {
                self.ui.selected_artist = None;
                if route == Route::Genres {
                    self.ui.selected_genre = None;
                    self.ui.selected_genre_album = None;
                }
                if route == Route::Folders {
                    self.ui.selected_folder = None;
                }
                if route == Route::Artists {
                    let grid_scroll = if self.ui.route == Route::Artists {
                        self.artist_grid_scroll.max(0.0)
                    } else {
                        0.0
                    };
                    self.scroll.stage = grid_scroll;
                } else {
                    self.scroll.reset_stage();
                }
                self.navigate_route(route);
                self.search_focused = false;
                if route == Route::Plugins && self.plugin_catalogue.is_empty() {
                    self.start_plugin_catalogue_load(ciacco_core::plugins::RegistryRefresh::Cached);
                }
            }
            ControlId::SidebarPinned(route) => {
                self.ui.selected_artist = None;
                if route == Route::Genres {
                    self.ui.selected_genre = None;
                    self.ui.selected_genre_album = None;
                }
                if route == Route::Folders {
                    self.ui.selected_folder = None;
                }
                if route == Route::Artists {
                    self.scroll.stage = 0.0;
                } else {
                    self.scroll.reset_stage();
                }
                self.navigate_route(route);
                self.search_focused = false;
                if route == Route::Plugins && self.plugin_catalogue.is_empty() {
                    self.start_plugin_catalogue_load(ciacco_core::plugins::RegistryRefresh::Cached);
                }
            }
            ControlId::DockShuffle | ControlId::NowShuffle => {
                self.dispatch(PlayerCommand::SetShuffle {
                    enabled: !self.player.shuffle,
                });
            }
            ControlId::DockPrevious | ControlId::NowPrevious => {
                self.dispatch(PlayerCommand::Previous);
            }
            ControlId::DockPlayPause | ControlId::NowPlayPause | ControlId::HomePlayHero => {
                if control == ControlId::HomePlayHero
                    && self.player.track_id != self.library.tracks.first().map(|row| row.track.id)
                {
                    let indices: Vec<usize> = (0..self.library.tracks.len()).collect();
                    self.play_indices(&indices, 0);
                } else {
                    self.dispatch(PlayerCommand::Toggle);
                }
            }
            ControlId::DockNext | ControlId::NowNext => self.dispatch(PlayerCommand::Next),
            ControlId::DockRepeat | ControlId::NowRepeat => {
                let mode = match self.player.loop_mode {
                    LoopMode::Off => LoopMode::All,
                    LoopMode::All => LoopMode::One,
                    LoopMode::One => LoopMode::Off,
                };
                self.dispatch(PlayerCommand::SetLoop { mode });
            }
            ControlId::DockHeart | ControlId::NowHeart => self.toggle_love(),
            ControlId::NowDislike => self.toggle_dislike(),
            ControlId::DockSeek | ControlId::NowSeek => {
                let slider = if control == ControlId::DockSeek {
                    layout.dock_seek_slider()
                } else {
                    now_playing::geometry(layout).seek
                };
                self.dragging_seek = Some(slider);
                self.seek_fraction(slider, x);
            }
            ControlId::DockVolume | ControlId::NowVolume => {
                let slider = if control == ControlId::NowVolume {
                    now_playing::geometry(layout).volume_slider
                } else {
                    layout.dock_volume_slider()
                };
                self.dragging_volume = Some(slider);
                self.set_volume_fraction(slider, x);
            }
            ControlId::DockMute | ControlId::NowMute => self.toggle_mute(),
            ControlId::DockSleep => {
                let current = self.player.sleep_timer_mode;
                self.ui.sleep_index = views::sleep::OPTIONS
                    .iter()
                    .position(|(mode, _)| *mode == current)
                    .unwrap_or(0);
                self.ui.sleep_anchor = Some((x.round() as i32, self.cursor.1.round() as i32));
            }
            ControlId::SleepDismiss => {
                self.ui.sleep_anchor = None;
                self.ui.sleep_index = 0;
            }
            ControlId::SleepChoice(index) => {
                self.ui.sleep_anchor = None;
                self.ui.sleep_index = 0;
                if let Some(&(mode, _)) = views::sleep::OPTIONS.get(index) {
                    self.dispatch(PlayerCommand::SetSleepTimer { mode });
                }
            }
            ControlId::DockAmbient => {
                let patch = SettingsPatch {
                    ambient_mode: Some(!self.settings.ambient_mode),
                    ..Default::default()
                };
                self.ui.settings_error_retry = Some(106);
                self.apply_settings_patch(
                    patch,
                    ciacco_core::settings::SettingsCapabilities::default(),
                );
            }
            ControlId::DockQueue => {
                self.ui.queue_open = !self.ui.queue_open;
                if !self.ui.queue_open {
                    self.ui.close_queue();
                }
                self.scroll.queue = 0.0;
            }
            ControlId::DockEqualizer => {
                self.ui.open_settings(3);
                self.search_focused = false;
                self.scroll.reset_stage();
            }
            ControlId::DockLyrics => {
                self.ui.open_now_playing();
                self.ui.lyrics_review_open = false;
                self.refresh_local_align_status();
                self.now_tab = 0;
            }
            ControlId::LyricsReviewMenu => {
                self.ui.lyrics_review_open = !self.ui.lyrics_review_open;
            }
            ControlId::LyricsGenerate => {
                self.ui.lyrics_review_open = false;
                self.lyrics_generate_action();
            }
            ControlId::LyricsModels => {
                self.ui.lyrics_review_open = false;
                self.ui.open_settings(4);
                self.search_focused = false;
                self.scroll.reset_stage();
                self.refresh_local_align_status();
                let layout = self.current_layout();
                self.scroll.stage = f32::MAX;
                self.refresh_scroll_limits(layout);
            }
            ControlId::LyricsOnlineSearch => {
                self.ui.lyrics_review_open = false;
                self.ui.lyrics_restore_notice = None;
                self.restored_lyrics_override = None;
                if let Some(track_id) = self.player.track_id {
                    self.request_lyrics(track_id, LyricsIntent::Refresh, true);
                }
            }
            ControlId::LyricsRetry => {
                let intent = self.lyrics_retry_intent();
                if let Some(track_id) = self.player.track_id {
                    self.request_lyrics(track_id, intent, true);
                }
            }
            ControlId::LibraryRetry => {
                if !self.loading {
                    self.start_library_load();
                }
            }
            ControlId::LyricsRefresh => {
                self.ui.lyrics_restore_notice = None;
                self.restored_lyrics_override = None;
                if let Some(track_id) = self.player.track_id {
                    self.request_lyrics(track_id, LyricsIntent::Refresh, true);
                }
            }
            ControlId::LyricsCompare => {
                self.ui.lyrics_restore_notice = None;
                self.restored_lyrics_override = None;
                if let Some(track_id) = self.player.track_id {
                    self.request_lyrics(track_id, LyricsIntent::Compare, true);
                }
            }
            ControlId::LyricsEdit => self.open_lyrics_editor(),
            ControlId::LyricsVersion(index) => self.apply_lyrics_candidate(index),
            ControlId::LyricsEditorSave
            | ControlId::LyricsEditorCancel
            | ControlId::LyricsEditorExport
            | ControlId::LyricsRestore => self.activate_lyrics_editor_control(control),
            ControlId::LyricsRestoreConfirm => {
                self.confirm_restore_previous_lyrics();
            }
            ControlId::LyricsRestoreCancel => {
                self.cancel_restore_previous_lyrics();
            }
            ControlId::LyricsRestoreDismiss => {
                self.ui.lyrics_restore_notice = None;
            }
            ControlId::LyricsAlign => self.start_local_alignment(),
            ControlId::LyricsAlignCancel => self.cancel_local_alignment(),
            ControlId::DockNowPlaying => {
                self.ui.open_now_playing();
                self.ui.lyrics_review_open = false;
                self.refresh_local_align_status();
                self.scroll.queue = 0.0;
            }
            ControlId::DockCover => {
                self.ui.open_now_playing();
                self.ui.lyrics_review_open = false;
                self.refresh_local_align_status();
                self.scroll.queue = 0.0;
            }
            ControlId::QueueDismiss | ControlId::QueueClose => {
                self.ui.close_queue();
            }
            ControlId::QueueSave => {
                if self.queue.is_empty() {
                    return;
                }
                self.ui.queue_save_open = !self.ui.queue_save_open;
                self.ui.queue_save_name.clear();
                self.scroll.queue = 0.0;
            }
            ControlId::QueueSaveSubmit => self.save_queue(),
            ControlId::QueueClear => {
                self.clear_queue_rest();
            }
            ControlId::QueueRow(index) => {
                if let Some(entry_id) = self.queue.get(index).map(|item| item.entry_id.clone()) {
                    match self.core.player.play_queue_entry(index, &entry_id) {
                        Ok(snapshot) => {
                            self.player = snapshot;
                            self.sync_playback_state();
                            if let Some(track_id) = self.player.track_id {
                                self.request_lyrics(track_id, LyricsIntent::Playback, false);
                            }
                            self.next_frame = Instant::now();
                        }
                        Err(error) => {
                            eprintln!("play_queue_entry: {error}");
                            self.set_notice(error.to_string());
                        }
                    }
                }
            }
            ControlId::QueueRemove(index) => {
                if let Some(entry_id) = self.queue.get(index).map(|item| item.entry_id.clone()) {
                    match self.core.player.remove_queue_entry(index, &entry_id) {
                        Ok(snapshot) => {
                            let previous_track = self.player.track_id;
                            self.player = snapshot;
                            self.sync_playback_state();
                            if self.player.track_id != previous_track {
                                if let Some(track_id) = self.player.track_id {
                                    self.request_lyrics(track_id, LyricsIntent::Playback, false);
                                } else {
                                    self.cancel_lyrics();
                                }
                            }
                            self.next_frame = Instant::now();
                        }
                        Err(error) => {
                            eprintln!("remove_queue_entry: {error}");
                            self.set_notice(error.to_string());
                        }
                    }
                }
            }
            ControlId::QueueMoveUp(index) => {
                if index > 0 {
                    if let Some(entry_id) = self.queue.get(index).map(|item| item.entry_id.clone())
                    {
                        match self
                            .core
                            .player
                            .move_queue_entry(index, &entry_id, index - 1)
                        {
                            Ok(snapshot) => {
                                self.player = snapshot;
                                self.sync_playback_state();
                            }
                            Err(error) => {
                                eprintln!("move_queue_entry: {error}");
                                self.set_notice(error.to_string());
                            }
                        }
                    }
                }
            }
            ControlId::QueueMoveDown(index) => {
                if index + 1 < self.queue.len() {
                    if let Some(entry_id) = self.queue.get(index).map(|item| item.entry_id.clone())
                    {
                        match self
                            .core
                            .player
                            .move_queue_entry(index, &entry_id, index + 1)
                        {
                            Ok(snapshot) => {
                                self.player = snapshot;
                                self.sync_playback_state();
                            }
                            Err(error) => {
                                eprintln!("move_queue_entry: {error}");
                                self.set_notice(error.to_string());
                            }
                        }
                    }
                }
            }
            ControlId::NowBack => self.ui.now_playing_open = false,
            ControlId::NowTab(index) => {
                self.now_tab = index.min(2);
                self.scroll.queue = 0.0;
            }
            ControlId::NowQueue => {
                self.ui.queue_open = !self.ui.queue_open;
                if !self.ui.queue_open {
                    self.ui.close_queue();
                }
                self.scroll.queue = 0.0;
            }
            ControlId::NowSettings => {
                self.ui.open_settings(3);
                self.scroll.reset_stage();
            }
            ControlId::ContentTrack(index) => self.play_track_from_route(index),
            ControlId::ContentHeart(index) => self.toggle_love_index(index),
            ControlId::HomeShuffle => {
                let indices: Vec<_> = (0..self.library.tracks.len()).collect();
                self.play_selection(&indices, true);
            }
            ControlId::HomeAlbumStep(step) => {
                let max = views::home::last_album_start(&self.view_model(layout, None));
                self.scroll.home_album = self
                    .scroll
                    .home_album
                    .saturating_add_signed(step as isize)
                    .min(max);
            }
            ControlId::HomeRecentMore => {
                self.ui.selected_artist = None;
                self.navigate_route(Route::Songs);
                self.search_focused = false;
                self.scroll.reset_stage();
            }
            ControlId::HomeRecentTrack(index) => self.play_track_from_route(index),
            ControlId::HomeLibraryRoute(route) => {
                self.ui.selected_artist = None;
                self.navigate_route(route);
                self.search_focused = false;
                self.scroll.reset_stage();
            }
            ControlId::SettingsSearch => {
                self.ui.sync_port_focused = false;
                self.ui.sync_port_draft = self.settings.sync_port.to_string();
                self.search_focused = true;
                self.ui.close_custom_colors();
            }
            ControlId::CollectionFilter => {
                self.search_focused = true;
            }
            ControlId::CollectionPlay(shuffle) => {
                let indices = collection::list_indices(&self.view_model(layout, None));
                self.play_selection(&indices, shuffle);
            }
            ControlId::SelectAlbum(index) => {
                self.ui.select_album(&self.library, index);
            }
            ControlId::CollectionAlbum(index) | ControlId::AlbumShuffle(index) => {
                if let Some(indices) = self
                    .library
                    .albums
                    .get(index)
                    .map(|album| album.track_indices.clone())
                {
                    self.play_selection(&indices, matches!(control, ControlId::AlbumShuffle(_)));
                }
            }
            ControlId::SearchOpenAlbum(index) => {
                if let Some(key) = self
                    .library
                    .albums
                    .get(index)
                    .map(|album| album.key.clone())
                {
                    self.navigate_route(Route::Albums);
                    self.ui.selected_album_key = Some(key);
                    self.ui.selected_album = None;
                    self.scroll.reset_stage();
                }
            }
            ControlId::CollectionArtist(index) => {
                if let Some(key) = self
                    .library
                    .artists
                    .get(index)
                    .map(|artist| artist.key.clone())
                {
                    self.open_artist_key(key);
                }
            }
            ControlId::ArtistBack => self.show_artist_overview(),
            ControlId::ArtistPlay(shuffle) => {
                if let Some(detail) = self
                    .ui
                    .selected_artist
                    .as_deref()
                    .and_then(|key| self.library.artist_detail(key))
                {
                    self.play_selection(&detail.tracks.indices, shuffle);
                }
            }
            ControlId::ArtistAlbum(index) => {
                if self.library.albums.get(index).is_some() {
                    self.navigate_route(Route::Albums);
                    self.ui.select_album(&self.library, index);
                    self.scroll.reset_stage();
                }
            }
            ControlId::CollectionGenre(index) => {
                if let Some(choice) = self
                    .library
                    .genre_choices(&self.ui.collection_filter)
                    .get(index)
                    .cloned()
                {
                    self.ui.selected_genre = Some(choice.selection);
                    self.ui.selected_genre_album = None;
                    self.scroll.reset_stage();
                    self.search_focused = false;
                    self.redraw();
                    return;
                }
            }
            ControlId::CollectionGenreAlbum(album_index) => {
                let Some(selection) = self.ui.selected_genre.clone() else {
                    return;
                };
                let visible = self
                    .library
                    .genre_album_indices(&selection, &self.ui.collection_filter);
                if !visible.contains(&album_index) {
                    return;
                }
                let Some(key) = self
                    .library
                    .albums
                    .get(album_index)
                    .map(|album| album.key.clone())
                else {
                    return;
                };
                self.ui.selected_genre_album =
                    if self.ui.selected_genre_album.as_deref() == Some(key.as_str()) {
                        None
                    } else {
                        Some(key)
                    };
                self.scroll.reset_stage();
                self.search_focused = false;
                self.redraw();
                return;
            }
            ControlId::CollectionCrumb(index) => {
                let path = self.ui.selected_folder.as_deref().and_then(|selected| {
                    self.library
                        .folder_browser_at(&selected, self.ui.folder_include_subfolders, "")
                        .and_then(|browser| {
                            browser.crumbs.get(index).map(|crumb| crumb.path.clone())
                        })
                });
                if let Some(path) = path {
                    self.ui.selected_folder = Some(path);
                    self.scroll.reset_stage();
                    self.search_focused = false;
                    self.redraw();
                    return;
                }
            }
            ControlId::CollectionUp => {
                let path = self.ui.selected_folder.as_deref().and_then(|selected| {
                    self.library
                        .folder_browser_at(&selected, self.ui.folder_include_subfolders, "")
                        .and_then(|browser| browser.up.map(|up| up.path))
                });
                if let Some(path) = path {
                    self.ui.selected_folder = Some(path);
                    self.scroll.reset_stage();
                    self.search_focused = false;
                    self.redraw();
                    return;
                }
            }
            ControlId::CollectionSubfolder(index) => {
                let path = self.ui.selected_folder.as_deref().and_then(|selected| {
                    self.library
                        .folder_browser_at(
                            &selected,
                            self.ui.folder_include_subfolders,
                            &self.ui.collection_filter,
                        )
                        .and_then(|browser| {
                            browser
                                .subfolders
                                .get(index)
                                .map(|entry| entry.path.clone())
                        })
                });
                if let Some(path) = path {
                    self.ui.selected_folder = Some(path);
                    self.scroll.reset_stage();
                    self.search_focused = false;
                    self.redraw();
                    return;
                }
            }
            ControlId::CollectionFolder(index) => {
                if let Some(path) = self
                    .library
                    .folder_choices(&self.ui.collection_filter)
                    .get(index)
                    .map(|choice| choice.path.clone())
                {
                    self.ui.selected_folder = Some(path);
                    self.scroll.reset_stage();
                    self.search_focused = false;
                    self.redraw();
                    return;
                }
            }
            ControlId::CollectionFolderRemove(root_index) => {
                if self.ui.library_scan_active {
                    self.ui.folder_remove_confirm = None;
                    self.set_notice(
                        "Espera a que termine el escaneo o cancélalo antes de quitar una carpeta raíz.",
                    );
                    return;
                }
                let Some(folder) = self.library.folder_roots.get(root_index).cloned() else {
                    return;
                };
                if self.ui.folder_remove_confirm != Some(folder.id) {
                    self.ui.folder_remove_confirm = Some(folder.id);
                    self.set_notice(
                        "Pulsa «Quitar» otra vez para confirmar la retirada de la carpeta raíz.",
                    );
                    return;
                }
                self.ui.folder_remove_confirm = None;
                match self.core.remove_library_folder(folder.id) {
                    Ok(()) => {
                        if self.ui.selected_folder.as_deref().is_some_and(|selected| {
                            ciacco_core::library::folder_paths_equal(selected, &folder.path)
                        }) {
                            self.ui.selected_folder = None;
                        }
                        if self.ui.songs_root_scope.as_deref().is_some_and(|scope| {
                            ciacco_core::library::folder_paths_equal(scope, &folder.path)
                        }) {
                            self.ui.songs_root_scope = None;
                        }
                        self.set_notice("Carpeta raíz retirada de la biblioteca.");
                        self.start_library_load();
                    }
                    Err(error) => {
                        self.set_notice(format!("No se pudo quitar la carpeta raíz: {error}"));
                    }
                }
            }
            ControlId::CollectionFolderReveal(root_index) => {
                let Some(folder) = self.library.folder_roots.get(root_index) else {
                    return;
                };
                match reveal_folder_in_explorer(&folder.path) {
                    Ok(()) => {}
                    Err(error) => {
                        self.set_notice(format!("No se pudo abrir la carpeta: {error}"));
                    }
                }
            }
            ControlId::CollectionFolderSongs(root_index) => {
                let Some(folder) = self.library.folder_roots.get(root_index).cloned() else {
                    return;
                };
                self.navigate_route(Route::Songs);
                self.ui.songs_root_scope = Some(folder.path);
                self.ui.collection_filter.clear();
                self.search_focused = false;
                self.scroll.reset_stage();
                self.redraw();
                return;
            }
            ControlId::CollectionBack => {
                if self.ui.route == Route::Genres {
                    self.ui.selected_genre = None;
                    self.ui.selected_genre_album = None;
                } else if self.ui.route == Route::Folders {
                    self.ui.selected_folder = None;
                }
                self.ui.collection_filter.clear();
                self.scroll.reset_stage();
                self.search_focused = false;
                self.redraw();
                return;
            }
            ControlId::CollectionFolderToggle => {
                if self.ui.route == Route::Folders && self.ui.selected_folder.is_some() {
                    self.ui.folder_include_subfolders = !self.ui.folder_include_subfolders;
                    self.scroll.reset_stage();
                    self.redraw();
                    return;
                }
            }
            ControlId::SongsScopeClear => {
                if self.ui.route == Route::Songs && self.ui.songs_root_scope.take().is_some() {
                    self.scroll.reset_stage();
                    self.redraw();
                    return;
                }
            }
            ControlId::SongsSubfoldersToggle => {
                if self.ui.route == Route::Songs && self.ui.songs_root_scope.is_some() {
                    self.ui.folder_include_subfolders = !self.ui.folder_include_subfolders;
                    self.scroll.reset_stage();
                    self.redraw();
                    return;
                }
            }
            ControlId::CollectionPlaylist(index) => {
                if let Some(playlist) = self.library.playlists.get(index).cloned() {
                    if self
                        .custom_playlists
                        .iter()
                        .any(|custom| custom.path.eq_ignore_ascii_case(&playlist.path))
                    {
                        self.select_managed_playlist(playlist.path);
                        self.redraw();
                        return;
                    }
                    match self.core.playlist_entries(&playlist.path) {
                        Ok(entries) => {
                            let indices: Vec<usize> = entries
                                .iter()
                                .filter_map(|path| {
                                    let key = playlist_path_key(path);
                                    self.library
                                        .tracks
                                        .iter()
                                        .position(|row| playlist_path_key(&row.track.path) == key)
                                })
                                .collect();
                            if indices.is_empty() {
                                self.set_notice(if entries.is_empty() {
                                    "La lista externa no contiene canciones."
                                } else {
                                    "La lista externa no tiene canciones disponibles en la biblioteca local."
                                });
                            } else {
                                self.play_indices(&indices, 0);
                            }
                        }
                        Err(error) => {
                            self.set_notice(format!("No se pudo leer la lista externa: {error}"));
                        }
                    }
                }
            }
            ControlId::PlaylistImport(index) => {
                let Some(playlist) = self.library.playlists.get(index).cloned() else {
                    return;
                };
                if self
                    .custom_playlists
                    .iter()
                    .any(|custom| custom.path.eq_ignore_ascii_case(&playlist.path))
                {
                    return;
                }
                let entries = match self.core.playlist_entries(&playlist.path) {
                    Ok(entries) if !entries.is_empty() => entries,
                    Ok(_) => {
                        self.set_notice("La lista externa no contiene canciones.");
                        return;
                    }
                    Err(error) => {
                        self.set_notice(format!("No se pudo leer la lista externa: {error}"));
                        return;
                    }
                };
                let mut resolved = Vec::with_capacity(entries.len());
                for entry in &entries {
                    let key = playlist_path_key(entry);
                    let Some(row) = self
                        .library
                        .tracks
                        .iter()
                        .find(|row| playlist_path_key(&row.track.path) == key)
                    else {
                        self.set_notice(
                            "No se puede importar: la lista contiene pistas que no están en la biblioteca local.",
                        );
                        return;
                    };
                    resolved.push(row.track.path.clone());
                }
                match self
                    .core
                    .create_custom_playlist_with_paths(&playlist.name, &resolved)
                {
                    Ok(created) => {
                        self.pending_managed_playlist_path = Some(created.path.clone());
                        self.set_notice(format!(
                            "Lista importada «{}» ({} canciones).",
                            created.name,
                            resolved.len()
                        ));
                    }
                    Err(error) => {
                        self.set_notice(format!("No se pudo importar la lista: {error}"));
                    }
                }
            }
            ControlId::SearchOpenPlaylist(index) => {
                if let Some(playlist) = self.library.playlists.get(index).cloned() {
                    self.navigate_route(Route::Playlists);
                    self.scroll.reset_stage();
                    if self
                        .custom_playlists
                        .iter()
                        .any(|custom| custom.path.eq_ignore_ascii_case(&playlist.path))
                    {
                        self.select_managed_playlist(playlist.path);
                    }
                }
            }
            ControlId::PlaylistNew => {
                self.ui.open_create_playlist();
                self.redraw();
            }
            ControlId::PlaylistEdit(index) => {
                if let Some(playlist) = self.custom_playlist_for_index(index) {
                    self.ui
                        .open_rename_playlist(playlist.path.clone(), playlist.name.clone());
                    self.redraw();
                }
            }
            ControlId::PlaylistDelete(index) => {
                if let Some(playlist) = self.custom_playlist_for_index(index) {
                    self.ui
                        .open_delete_playlist(playlist.path.clone(), playlist.name.clone());
                    self.redraw();
                }
            }
            ControlId::PlaylistDialogSubmit => self.submit_playlist_dialog(),
            ControlId::PlaylistDialogCancel => {
                self.ui.close_playlist_dialog();
                self.redraw();
            }
            ControlId::PlaylistDialogField => {
                if self
                    .ui
                    .playlist_dialog
                    .as_ref()
                    .is_some_and(PlaylistDialogKind::has_field)
                {
                    self.ui.playlist_dialog_focus = PlaylistDialogFocus::Field;
                    self.ui.playlist_selection_anchor = None;
                    self.ui.playlist_cursor = self.ui.playlist_draft.len();
                    self.redraw();
                }
            }
            ControlId::PlaylistAddToggle => {
                if self.ui.selected_playlist_path.is_some() {
                    let opening = !self.ui.playlist_add_open;
                    self.ui.playlist_add_open = opening;
                    self.ui.playlist_add_scroll = 0.0;
                    self.ui.playlist_add_query.clear();
                    self.ui.playlist_add_focused = opening;
                    self.ui.managed_playlist_error = None;
                    self.managed_playlist_notice = None;
                    if opening {
                        self.search_focused = false;
                        self.ui.sync_port_focused = false;
                        self.rebuild_managed_playlist_cache();
                        self.clamp_managed_playlist_scroll();
                    }
                }
            }
            ControlId::PlaylistAddClose => {
                self.ui.playlist_add_open = false;
                self.ui.playlist_add_scroll = 0.0;
                self.ui.playlist_add_query.clear();
                self.ui.playlist_add_focused = false;
            }
            ControlId::PlaylistAddSearch => {
                if self.ui.selected_playlist_path.is_some() && self.ui.playlist_add_open {
                    self.ui.playlist_add_focused = true;
                    self.search_focused = false;
                    self.ui.sync_port_focused = false;
                    self.ui.sync_port_draft = self.settings.sync_port.to_string();
                }
            }
            ControlId::PlaylistAddCandidate(candidate) => {
                let Some(path) = self.ui.selected_playlist_path.clone() else {
                    return;
                };
                let Some(row_index) = self
                    .managed_playlist_candidates
                    .get(candidate)
                    .map(|entry| entry.track_index)
                else {
                    return;
                };
                let Some(track_path) = self
                    .library
                    .tracks
                    .get(row_index)
                    .map(|row| row.track.path.clone())
                else {
                    return;
                };
                match self.core.add_custom_playlist_track(&path, &track_path) {
                    Ok(true) => {
                        self.managed_playlist_notice = Some("Canción añadida a la lista.".into());
                        self.reload_selected_playlist_entries();
                    }
                    Ok(false) => {
                        self.managed_playlist_notice =
                            Some("Esta canción ya está en la lista.".into());
                    }
                    Err(error) => {
                        self.ui.managed_playlist_error = Some(error.to_string());
                    }
                }
            }
            ControlId::PlaylistRetry => {
                self.reload_selected_playlist_entries();
                self.redraw();
            }
            ControlId::PlaylistRemoveTrack(occurrence) => {
                let Some(path) = self.ui.selected_playlist_path.clone() else {
                    return;
                };
                match self
                    .core
                    .remove_custom_playlist_occurrence(&path, occurrence)
                {
                    Ok(()) => {
                        self.managed_playlist_notice = Some("Canción quitada de la lista.".into());
                        self.reload_selected_playlist_entries();
                    }
                    Err(error) => {
                        self.ui.managed_playlist_error = Some(error.to_string());
                    }
                }
            }
            ControlId::PlaylistMoveTrackUp(occurrence)
            | ControlId::PlaylistMoveTrackDown(occurrence) => {
                let Some(path) = self.ui.selected_playlist_path.clone() else {
                    return;
                };
                let direction = if matches!(control, ControlId::PlaylistMoveTrackUp(_)) {
                    ciacco_core::db::playlists::PlaylistMoveDirection::Up
                } else {
                    ciacco_core::db::playlists::PlaylistMoveDirection::Down
                };
                match self
                    .core
                    .move_custom_playlist_occurrence(&path, occurrence, direction)
                {
                    Ok(true) => {
                        let target =
                            if direction == ciacco_core::db::playlists::PlaylistMoveDirection::Up {
                                occurrence.saturating_sub(1)
                            } else {
                                occurrence.saturating_add(1)
                            };
                        self.reload_selected_playlist_entries();
                        self.keep_managed_playlist_row_visible(target);
                        self.ui.managed_playlist_error = None;
                        self.managed_playlist_notice = None;
                    }
                    Ok(false) => {}
                    Err(error) => {
                        self.ui.managed_playlist_error = Some(error.to_string());
                    }
                }
            }
            ControlId::PlaylistPlayTrack(occurrence) => {
                if let Some(start) = self.play_managed_playlist_occurrence(occurrence) {
                    let _ = start;
                }
            }
            ControlId::PluginToggle(index) => {
                if let Some(plugin) = self.plugins.get(index).cloned() {
                    let connected = views::settings::plugin_connected(&plugin);
                    let connect = !connected;
                    let service = plugin.manifest.service.is_some();
                    let action = if connected {
                        if service {
                            "Plugin desconectado"
                        } else {
                            "Plugin desactivado"
                        }
                    } else if plugin.enabled {
                        "Plugin reconectado"
                    } else if service {
                        "Plugin conectado"
                    } else {
                        "Plugin activado"
                    };
                    self.start_plugin_connection(&plugin.manifest.id, connect, action);
                }
            }
            ControlId::PluginUninstall(index) => {
                if let Some(plugin_id) = self
                    .plugins
                    .get(index)
                    .map(|plugin| plugin.manifest.id.clone())
                {
                    if self.ui.plugin_uninstall_confirm.as_deref() == Some(plugin_id.as_str()) {
                        self.uninstall_plugin_action(&plugin_id);
                    } else {
                        self.ui.plugin_uninstall_confirm = Some(plugin_id);
                    }
                }
            }
            ControlId::PluginInstallBundled(index) => {
                if let Some(manifest) = self.bundled_plugins.get(index).cloned() {
                    self.ui.plugin_consent = Some(PendingPluginInstall::Bundled { manifest });
                    self.ui.plugin_consent_accept_focused = true;
                }
            }
            ControlId::PluginInstallRegistry(index) => {
                if let Some(entry) = self.plugin_catalogue.get(index).cloned() {
                    self.ui.plugin_consent = Some(PendingPluginInstall::Catalogue { entry });
                    self.ui.plugin_consent_accept_focused = true;
                }
            }
            ControlId::PluginCatalogueRefresh => {
                self.start_plugin_catalogue_load(ciacco_core::plugins::RegistryRefresh::All);
            }
            ControlId::PluginCatalogueRetry(index) => {
                self.start_plugin_catalogue_retry(index);
            }
            ControlId::PluginInstallPath => match pick_folder_dialog(window) {
                Ok(Some(path)) => {
                    self.start_plugin_preview_from_path(path, "Inspeccionando plugin local");
                }
                Ok(None) => {}
                Err(error) => {
                    self.ui.plugin_operation_error =
                        Some(format!("No se pudo abrir el selector de carpetas: {error}"));
                }
            },
            ControlId::PluginInstallZip => match pick_zip_dialog(window) {
                Ok(Some(path)) => {
                    self.start_plugin_preview_from_path(path, "Inspeccionando paquete ZIP");
                }
                Ok(None) => {}
                Err(error) => {
                    self.ui.plugin_operation_error =
                        Some(format!("No se pudo abrir el selector de ZIP: {error}"));
                }
            },
            ControlId::PluginInstallUrl => {
                self.ui.close_plugin_install_url();
                self.ui.plugin_install_url_open = true;
                self.ui.plugin_install_url_focus = Some(0);
            }
            ControlId::PluginConsentAccept => self.accept_plugin_consent(),
            ControlId::PluginConsentCancel => self.cancel_plugin_consent(),
            ControlId::PluginUrlField(index) => {
                self.ui.plugin_install_url_focus = Some(index.min(1));
            }
            ControlId::PluginUrlSubmit => self.start_plugin_preview_from_url(),
            ControlId::PluginUrlCancel => {
                if self.plugin_busy.is_some() {
                    self.ui.plugin_install_error =
                        Some("Espera a que termine la verificación del paquete.".into());
                } else {
                    self.ui.close_plugin_install_url();
                }
            }
            ControlId::PluginExplore(index) => self.open_plugin_browser(index),
            ControlId::PluginBrowserBack => self.close_plugin_browser(),
            ControlId::PluginBrowserTab(index) => self.set_plugin_browser_tab(index),
            ControlId::PluginBrowserSearchField => {
                if let Some(browser) = self.ui.plugin_browser.as_mut() {
                    if browser.tab == PluginBrowserTab::Search {
                        browser.query_focused = true;
                    }
                }
            }
            ControlId::PluginBrowserSearchSubmit => self.start_plugin_browser_search(),
            ControlId::PluginBrowserHome => {
                let already_home = self
                    .ui
                    .plugin_browser
                    .as_ref()
                    .is_some_and(|browser| browser.tab == PluginBrowserTab::Home);
                if already_home {
                    self.start_plugin_browser_home();
                } else {
                    self.set_plugin_browser_tab(0);
                }
            }
            ControlId::PluginBrowserAuthStart => self.start_plugin_auth_action("start", false),
            ControlId::PluginBrowserAuthRefresh => self.start_plugin_auth_action("status", false),
            ControlId::PluginBrowserAuthLogout => self.start_plugin_auth_action("logout", false),
            ControlId::PluginBrowserCopyCode => self.copy_plugin_auth_code(),
            ControlId::PluginBrowserOpenUrl => self.open_plugin_auth_url(),
            ControlId::PluginBrowserImportPlaylists => {
                self.start_plugin_browser_import(PluginBrowserImportKind::Playlists)
            }
            ControlId::PluginBrowserImportLikes => {
                self.start_plugin_browser_import(PluginBrowserImportKind::Likes)
            }
            ControlId::PluginBrowserImportSubscriptions => {
                self.start_plugin_browser_import(PluginBrowserImportKind::Subscriptions)
            }
            ControlId::PluginBrowserRetry => self.retry_plugin_browser(),
            ControlId::PluginBrowserSearchKind(index) => self.set_plugin_browser_search_kind(index),
            ControlId::PluginBrowserMore => self.start_plugin_browser_more(),
            ControlId::PluginBrowserRow(index) => self.open_plugin_browser_item(index),
            ControlId::PluginBrowserDetailBack => self.close_plugin_browser_detail(),
            ControlId::PluginBrowserDetailRetry => self.retry_plugin_browser_detail(),
            ControlId::PluginBrowserDetailMore => self.start_plugin_browser_detail_more(),
            ControlId::PluginBrowserPlayAll => self.start_plugin_browser_play_all(),
            ControlId::PluginBrowserAlbumDownload => self.start_plugin_browser_album_download(),
            ControlId::PluginBrowserRelated => self.open_plugin_browser_detail_related(),
            ControlId::PluginBrowserRadio => self.open_plugin_browser_detail_radio(),
            ControlId::PluginBrowserTrackRadio(index) => {
                self.open_plugin_browser_track_radio(index)
            }
            ControlId::PluginBrowserTrackRelated(index) => {
                self.open_plugin_browser_track_related(index)
            }
            ControlId::PluginBrowserDownloadCancel => self.cancel_plugin_browser_download(),
            ControlId::PluginBrowserDownloadDismiss => self.dismiss_plugin_browser_download(),
            ControlId::PluginBrowserPlay(index) => self.start_plugin_browser_play(index),
            ControlId::PluginBrowserDownload(index) => self.start_plugin_browser_download(index),
            ControlId::HomeOpenAlbum(index) => {
                self.navigate_route(Route::Albums);
                self.ui.select_album(&self.library, index);
                self.scroll.reset_stage();
            }
            ControlId::HomeOpenArtist(index) => {
                if let Some(key) = self
                    .library
                    .artists
                    .get(index)
                    .map(|artist| artist.key.clone())
                {
                    self.open_artist_key(key);
                }
            }
            ControlId::SettingsCategory(index) => {
                self.ui.close_custom_colors();
                self.ui.sync_port_focused = false;
                self.ui.settings_query.clear();
                self.ui.settings_section = index.min(settings::CATEGORIES.len() - 1);
                self.sync_info_poll_at = None;
                self.scroll.reset_stage();
            }
            ControlId::SettingsToggle(id) => {
                if let Some(action) = settings::action_for(id) {
                    if self.ui.sync_server_busy.is_some()
                        && matches!(id, 112 | 132 | 133 | 134 | 135 | 136)
                    {
                        self.set_settings_error(
                            "Espera a que termine la operación LAN en curso antes de cambiar su configuración."
                                .to_owned(),
                            Some(id),
                        );
                    } else {
                        match action {
                            settings::SettingAction::AddLibraryFolder => {
                                self.add_library_folder_with_picker(window);
                            }
                            settings::SettingAction::ToggleLibraryScan => {
                                if self.ui.library_scan_active {
                                    self.cancel_library_scan_action();
                                } else {
                                    self.start_library_scan_action();
                                }
                            }
                            _ => self.apply_setting(action),
                        }
                    }
                }
            }
            ControlId::SettingsErrorRetry => {
                let retry = self.ui.settings_error_retry.take();
                self.clear_settings_error();
                if let Some(id) = retry {
                    if let Some(action) = settings::action_for(id) {
                        match action {
                            settings::SettingAction::AddLibraryFolder => {
                                self.add_library_folder_with_picker(window);
                            }
                            settings::SettingAction::ToggleLibraryScan => {
                                if self.ui.library_scan_active {
                                    self.cancel_library_scan_action();
                                } else {
                                    self.start_library_scan_action();
                                }
                            }
                            _ => self.apply_setting(action),
                        }
                    }
                }
            }
            ControlId::SettingsErrorDismiss => {
                self.clear_settings_error();
            }
        }
        self.redraw();
    }

    fn on_cursor_moved(&mut self, window: &Window, x: f32, y: f32) {
        self.cursor = (x, y);
        let hover = self.control_at(x, y);
        let changed = hover != self.hover;
        self.hover = hover;
        if let Some(anchor) = self.lyrics_editor_drag_anchor {
            let layout = self.current_layout();
            if let Some(offset) = now_playing::lyrics_editor_cursor_at(
                layout,
                &self.ui.lyrics_editor_draft,
                self.ui.lyrics_editor_scroll,
                x,
                y,
            ) {
                let mut selection_changed = false;
                if let Some(editor) = self.lyrics_editor.as_mut() {
                    selection_changed = editor.set_selection(anchor, offset);
                }
                if selection_changed {
                    self.sync_lyrics_editor_ui();
                    self.redraw();
                }
            }
        }
        let editor_text = self.ui.lyrics_editor_open
            && self.ui.lyrics_restore_confirm.is_none()
            && !self.ui.lyrics_editor_discard_confirm
            && now_playing::lyrics_editor_text_contains(self.current_layout(), x, y);
        let icon = if self.resize_direction(x, y).is_some() {
            CursorIcon::Default
        } else if editor_text {
            CursorIcon::Text
        } else if matches!(
            hover,
            Some(ControlId::SearchField)
                | Some(ControlId::PlaylistDialogField)
                | Some(ControlId::PluginUrlField(_))
                | Some(ControlId::PluginBrowserSearchField)
                | Some(ControlId::SettingsToggle(271))
                | Some(ControlId::SettingsToggle(273))
                | Some(ControlId::SettingsToggle(132))
        ) {
            CursorIcon::Text
        } else if hover.is_some() {
            CursorIcon::Pointer
        } else {
            CursorIcon::Default
        };
        window.set_cursor(icon);
        if let Some(rect) = self.dragging_seek {
            self.seek_fraction(rect, x);
        }
        if let Some(rect) = self.dragging_volume {
            self.set_volume_fraction(rect, x);
        }
        if changed {
            self.redraw();
        }
    }

    fn resize_direction(&self, x: f32, y: f32) -> Option<ResizeDirection> {
        let (width, height) = self.logical_size();
        let edge = 6.0;
        let left = x <= edge;
        let right = x >= width - edge;
        let top = y <= edge;
        let bottom = y >= height - edge;
        match (left, right, top, bottom) {
            (true, _, true, _) => Some(ResizeDirection::NorthWest),
            (_, true, true, _) => Some(ResizeDirection::NorthEast),
            (true, _, _, true) => Some(ResizeDirection::SouthWest),
            (_, true, _, true) => Some(ResizeDirection::SouthEast),
            (true, _, _, _) => Some(ResizeDirection::West),
            (_, true, _, _) => Some(ResizeDirection::East),
            (_, _, true, _) => Some(ResizeDirection::North),
            (_, _, _, true) => Some(ResizeDirection::South),
            _ => None,
        }
    }

    fn on_mouse_pressed(&mut self, window: &Window, button: MouseButton) {
        if button != MouseButton::Left {
            return;
        }
        if self.keyboard_focus.take().is_some() {
            self.redraw();
        }
        let (x, y) = self.cursor;
        if let Some(direction) = self.resize_direction(x, y) {
            let _ = window.drag_resize_window(direction);
            return;
        }
        if let Some(control) = self.control_at(x, y) {
            if !matches!(control, ControlId::SearchField) {
                self.search_focused = false;
            }
            self.execute_control(control, x, window);
            return;
        }
        if self.ui.sync_port_focused {
            self.ui.sync_port_focused = false;
            self.ui.sync_port_draft = self.settings.sync_port.to_string();
            self.redraw();
        }
        if self.ui.playlist_add_focused {
            self.ui.playlist_add_focused = false;
            self.redraw();
        }
        self.lyrics_editor_drag_anchor = None;
        if self.ui.lyrics_editor_open
            && self.ui.lyrics_restore_confirm.is_none()
            && !self.ui.lyrics_editor_discard_confirm
        {
            let layout = self.current_layout();
            if let Some(offset) = now_playing::lyrics_editor_cursor_at(
                layout,
                &self.ui.lyrics_editor_draft,
                self.ui.lyrics_editor_scroll,
                x,
                y,
            ) {
                if self.lyrics_editor.is_none() {
                    let draft = self.ui.lyrics_editor_draft.clone();
                    self.reset_lyrics_editor(draft, self.ui.lyrics_editor_generated);
                }
                let extend = self.modifiers.shift_key();
                let mut selection_changed = false;
                let mut anchor = offset;
                if let Some(editor) = self.lyrics_editor.as_mut() {
                    anchor = if extend { editor.cursor_byte() } else { offset };
                    selection_changed = editor.set_selection(anchor, offset);
                }
                self.lyrics_editor_drag_anchor = Some(anchor);
                if selection_changed {
                    self.sync_lyrics_editor_ui();
                }
                self.redraw();
                return;
            }
        }
        if self.ui.settings_hex_focus.take().is_some() {
            self.redraw();
        }
        if y < 20.0 {
            let double_click = self
                .last_titlebar_click
                .is_some_and(|last| last.elapsed() <= Duration::from_millis(350));
            if double_click {
                self.last_titlebar_click = None;
                window.set_maximized(!window.is_maximized());
            } else {
                self.last_titlebar_click = Some(Instant::now());
                let _ = window.drag_window();
            }
        }
    }

    fn on_mouse_released(&mut self, button: MouseButton) {
        if button == MouseButton::Left {
            self.dragging_seek = None;
            self.dragging_volume = None;
            self.lyrics_editor_drag_anchor = None;
        }
    }

    fn on_mouse_wheel(&mut self, delta: MouseScrollDelta) {
        if self.keyboard_focus.take().is_some() {
            self.redraw();
        }
        if self.ui.lyrics_editor_open {
            if self.ui.lyrics_restore_confirm.is_none() && !self.ui.lyrics_editor_discard_confirm {
                let steps = match delta {
                    MouseScrollDelta::LineDelta(_, lines) => (-lines * 3.0).round() as isize,
                    MouseScrollDelta::PixelDelta(position) => {
                        if position.y < 0.0 {
                            1
                        } else if position.y > 0.0 {
                            -1
                        } else {
                            0
                        }
                    }
                };
                let viewport = now_playing::lyrics_editor_viewport_rows(self.current_layout());
                if let Some(editor) = self.lyrics_editor.as_mut() {
                    editor.set_viewport_rows(viewport);
                    if editor.scroll_by(steps) {
                        self.sync_lyrics_editor_ui();
                        self.redraw();
                    }
                }
            }
            return;
        }
        if self.ui.plugin_browser.is_some() {
            let layout = self.current_layout();
            let limit = {
                let model = self.view_model(layout, None);
                settings::plugin_browser_scroll_limit(&model)
            };
            let step = match delta {
                MouseScrollDelta::LineDelta(_, lines) => (-lines * 3.0).round() as isize,
                MouseScrollDelta::PixelDelta(position) => {
                    if position.y < 0.0 {
                        3
                    } else if position.y > 0.0 {
                        -3
                    } else {
                        0
                    }
                }
            };
            let mut changed = false;
            if let Some(browser) = self.ui.plugin_browser.as_mut() {
                let current = browser.scroll.min(limit);
                let next = if step < 0 {
                    current.saturating_sub(step.unsigned_abs())
                } else {
                    current.saturating_add(step as usize).min(limit)
                };
                if next != browser.scroll {
                    browser.scroll = next;
                    changed = true;
                }
            }
            if changed {
                self.redraw();
            }
            return;
        }
        let layout = self.current_layout();
        self.refresh_scroll_limits(layout);
        let dy = match delta {
            MouseScrollDelta::LineDelta(_, lines) => lines * 52.0,
            MouseScrollDelta::PixelDelta(position) => position.y as f32,
        };
        if layout.now_playing {
            if self.now_tab == 1 {
                self.scroll.queue -= dy;
                self.scroll.clamp();
                self.redraw();
            }
            return;
        }
        let (x, y) = self.cursor;
        let managed_wheel = {
            let model = self.view_model(layout, None);
            model.managed_playlist.as_ref().and_then(|view| {
                let editor = collection::managed_playlist_editor_rect(&model);
                if !editor.contains(x, y) {
                    return None;
                }
                let picker = collection::managed_playlist_picker_contains(&model, view, x, y);
                let limits = collection::managed_playlist_scroll_limits(&model, view);
                Some((picker, limits))
            })
        };
        if let Some((picker, (track_max, add_max))) = managed_wheel {
            if picker {
                self.ui.playlist_add_scroll =
                    (self.ui.playlist_add_scroll - dy).clamp(0.0, add_max);
            } else {
                self.ui.playlist_track_scroll =
                    (self.ui.playlist_track_scroll - dy).clamp(0.0, track_max);
            }
            self.redraw();
            return;
        }
        if layout.queue_open.is_some_and(|rect| rect.contains(x, y)) {
            self.scroll.queue -= dy;
        } else if layout.sidebar.contains(x, y) {
            self.scroll.sidebar -= dy;
        } else if layout.stage.contains(x, y) {
            self.scroll.stage -= dy;
        }
        self.scroll.clamp();
        self.redraw();
    }

    fn handle_plugin_url_key(&mut self, event: &winit::event::KeyEvent) {
        let ctrl = self.modifiers.control_key();
        let alt = self.modifiers.alt_key();
        match event.physical_key {
            PhysicalKey::Code(KeyCode::Escape) => {
                if self.plugin_busy.is_some() {
                    self.ui.plugin_install_error =
                        Some("Espera a que termine la verificación del paquete.".into());
                } else {
                    self.ui.close_plugin_install_url();
                }
            }
            PhysicalKey::Code(KeyCode::Tab) => {
                let next = if self.ui.plugin_install_url_focus == Some(0) {
                    1
                } else {
                    0
                };
                self.ui.plugin_install_url_focus = Some(next);
                self.ui.plugin_install_error = None;
            }
            PhysicalKey::Code(KeyCode::Enter) => {
                self.start_plugin_preview_from_url();
                return;
            }
            PhysicalKey::Code(KeyCode::Backspace) => {
                let target = if self.ui.plugin_install_url_focus == Some(1) {
                    &mut self.ui.plugin_install_sha
                } else {
                    &mut self.ui.plugin_install_url
                };
                target.pop();
                self.ui.plugin_install_error = None;
            }
            PhysicalKey::Code(KeyCode::KeyA) if ctrl => {
                let target = if self.ui.plugin_install_url_focus == Some(1) {
                    &mut self.ui.plugin_install_sha
                } else {
                    &mut self.ui.plugin_install_url
                };
                target.clear();
                self.ui.plugin_install_error = None;
            }
            PhysicalKey::Code(KeyCode::KeyV) if ctrl => {
                let pasted = self.clipboard.read_text().ok();
                if let Some(text) = pasted {
                    let target = if self.ui.plugin_install_url_focus == Some(1) {
                        &mut self.ui.plugin_install_sha
                    } else {
                        &mut self.ui.plugin_install_url
                    };
                    let max: usize = if self.ui.plugin_install_url_focus == Some(1) {
                        64
                    } else {
                        2048
                    };
                    let remaining = max.saturating_sub(target.chars().count());
                    if self.ui.plugin_install_url_focus == Some(1) {
                        target.extend(
                            text.chars()
                                .filter(|ch| ch.is_ascii_hexdigit())
                                .take(remaining),
                        );
                    } else {
                        target.extend(
                            text.chars()
                                .filter(|ch| !ch.is_control() && !ch.is_whitespace())
                                .take(remaining),
                        );
                    }
                    self.ui.plugin_install_error = None;
                }
            }
            _ if !ctrl && !alt => {
                if let Some(text) = event.text.as_deref() {
                    let target = if self.ui.plugin_install_url_focus == Some(1) {
                        &mut self.ui.plugin_install_sha
                    } else {
                        &mut self.ui.plugin_install_url
                    };
                    let max: usize = if self.ui.plugin_install_url_focus == Some(1) {
                        64
                    } else {
                        2048
                    };
                    let remaining = max.saturating_sub(target.chars().count());
                    if self.ui.plugin_install_url_focus == Some(1) {
                        target.extend(
                            text.chars()
                                .filter(|ch| ch.is_ascii_hexdigit())
                                .take(remaining),
                        );
                    } else {
                        target.extend(
                            text.chars()
                                .filter(|ch| !ch.is_control() && !ch.is_whitespace())
                                .take(remaining),
                        );
                    }
                    self.ui.plugin_install_error = None;
                }
            }
            _ => {}
        }
        self.redraw();
    }

    fn plugin_browser_scroll_limit_now(&self) -> usize {
        let layout = self.current_layout();
        let model = self.view_model(layout, None);
        settings::plugin_browser_scroll_limit(&model)
    }

    fn handle_plugin_browser_key(&mut self, window: &Window, event: &winit::event::KeyEvent) {
        let ctrl = self.modifiers.control_key();
        let alt = self.modifiers.alt_key();
        let shift = self.modifiers.shift_key();
        let tab = self.ui.plugin_browser.as_ref().map(|browser| browser.tab);
        let query_focused = self
            .ui
            .plugin_browser
            .as_ref()
            .is_some_and(|browser| browser.query_focused);
        if event.physical_key == PhysicalKey::Code(KeyCode::Escape) {
            if query_focused {
                if let Some(browser) = self.ui.plugin_browser.as_mut() {
                    browser.query_focused = false;
                }
                self.keyboard_focus = None;
                self.redraw();
            } else if self
                .ui
                .plugin_browser
                .as_ref()
                .is_some_and(|browser| browser.detail.is_some())
            {
                self.keyboard_focus = None;
                self.close_plugin_browser_detail();
            } else {
                self.keyboard_focus = None;
                self.close_plugin_browser();
            }
            return;
        }
        if tab != Some(PluginBrowserTab::Search) || !query_focused {
            match event.physical_key {
                PhysicalKey::Code(KeyCode::Tab) => {
                    self.move_keyboard_focus(shift);
                    self.redraw();
                }
                PhysicalKey::Code(KeyCode::Enter) | PhysicalKey::Code(KeyCode::NumpadEnter) => {
                    if self.keyboard_focus.is_some() {
                        self.activate_keyboard_focus(window);
                    } else if tab == Some(PluginBrowserTab::Search) {
                        if let Some(browser) = self.ui.plugin_browser.as_mut() {
                            browser.query_focused = true;
                        }
                        self.redraw();
                    }
                }
                PhysicalKey::Code(KeyCode::Space) if self.keyboard_focus.is_some() => {
                    self.activate_keyboard_focus(window);
                }
                PhysicalKey::Code(KeyCode::KeyF)
                    if ctrl && tab == Some(PluginBrowserTab::Search) =>
                {
                    self.keyboard_focus = None;
                    if let Some(browser) = self.ui.plugin_browser.as_mut() {
                        browser.query_focused = true;
                    }
                    self.redraw();
                }
                PhysicalKey::Code(KeyCode::ArrowDown) | PhysicalKey::Code(KeyCode::ArrowRight) => {
                    self.move_keyboard_focus(false);
                    self.redraw();
                }
                PhysicalKey::Code(KeyCode::ArrowUp) | PhysicalKey::Code(KeyCode::ArrowLeft) => {
                    self.move_keyboard_focus(true);
                    self.redraw();
                }
                PhysicalKey::Code(KeyCode::PageUp) => {
                    let limit = self.plugin_browser_scroll_limit_now();
                    let mut changed = false;
                    if let Some(browser) = self.ui.plugin_browser.as_mut() {
                        let next = browser.scroll.min(limit).saturating_sub(5);
                        if next != browser.scroll {
                            browser.scroll = next;
                            changed = true;
                        }
                    }
                    if changed {
                        self.redraw();
                    }
                }
                PhysicalKey::Code(KeyCode::PageDown) => {
                    let limit = self.plugin_browser_scroll_limit_now();
                    let mut changed = false;
                    if let Some(browser) = self.ui.plugin_browser.as_mut() {
                        let next = browser.scroll.min(limit).saturating_add(5).min(limit);
                        if next != browser.scroll {
                            browser.scroll = next;
                            changed = true;
                        }
                    }
                    if changed {
                        self.redraw();
                    }
                }
                PhysicalKey::Code(KeyCode::Home) => {
                    let mut changed = false;
                    if let Some(browser) = self.ui.plugin_browser.as_mut() {
                        if browser.scroll != 0 {
                            browser.scroll = 0;
                            changed = true;
                        }
                    }
                    if changed {
                        self.redraw();
                    }
                }
                PhysicalKey::Code(KeyCode::End) => {
                    let limit = self.plugin_browser_scroll_limit_now();
                    let mut changed = false;
                    if let Some(browser) = self.ui.plugin_browser.as_mut() {
                        if browser.scroll != limit {
                            browser.scroll = limit;
                            changed = true;
                        }
                    }
                    if changed {
                        self.redraw();
                    }
                }
                _ => {}
            }
            return;
        }
        match event.physical_key {
            PhysicalKey::Code(KeyCode::Enter) => {
                self.keyboard_focus = None;
                self.start_plugin_browser_search();
                return;
            }
            PhysicalKey::Code(KeyCode::Tab) => {
                if let Some(browser) = self.ui.plugin_browser.as_mut() {
                    browser.query_focused = false;
                }
                self.keyboard_focus = None;
                self.move_keyboard_focus(shift);
            }
            PhysicalKey::Code(KeyCode::Backspace) => {
                if let Some(browser) = self.ui.plugin_browser.as_mut() {
                    browser.query.pop();
                    browser.error = None;
                }
            }
            PhysicalKey::Code(KeyCode::KeyA) if ctrl => {
                if let Some(browser) = self.ui.plugin_browser.as_mut() {
                    browser.query.clear();
                    browser.error = None;
                }
            }
            PhysicalKey::Code(KeyCode::KeyV) if ctrl => {
                let pasted = self.clipboard.read_text().ok();
                if let (Some(text), Some(browser)) = (pasted, self.ui.plugin_browser.as_mut()) {
                    let remaining = MAX_SEARCH_CHARS.saturating_sub(browser.query.chars().count());
                    browser.query.extend(
                        text.chars()
                            .map(|ch| if ch.is_control() { ' ' } else { ch })
                            .filter(|ch| !ch.is_control())
                            .take(remaining),
                    );
                    browser.error = None;
                }
            }
            _ if !ctrl && !alt => {
                if let (Some(text), Some(browser)) =
                    (event.text.as_deref(), self.ui.plugin_browser.as_mut())
                {
                    let remaining = MAX_SEARCH_CHARS.saturating_sub(browser.query.chars().count());
                    browser
                        .query
                        .extend(text.chars().filter(|ch| !ch.is_control()).take(remaining));
                    browser.error = None;
                }
            }
            _ => {}
        }
        self.redraw();
    }

    fn on_keyboard(&mut self, window: &Window, event: &winit::event::KeyEvent) {
        if event.state != ElementState::Pressed {
            return;
        }
        if self.ui.plugin_consent.is_some() {
            match event.physical_key {
                PhysicalKey::Code(KeyCode::Escape) => {
                    self.cancel_plugin_consent();
                }
                PhysicalKey::Code(KeyCode::Tab) => {
                    self.ui.plugin_consent_accept_focused = !self.ui.plugin_consent_accept_focused;
                    self.redraw();
                }
                PhysicalKey::Code(KeyCode::Enter)
                | PhysicalKey::Code(KeyCode::NumpadEnter)
                | PhysicalKey::Code(KeyCode::Space) => {
                    if self.ui.plugin_consent_accept_focused {
                        self.accept_plugin_consent();
                    } else {
                        self.cancel_plugin_consent();
                    }
                }
                _ => {}
            }
            return;
        }
        if self.ui.plugin_install_url_open {
            self.handle_plugin_url_key(event);
            return;
        }
        if self.ui.plugin_browser.is_some() {
            self.handle_plugin_browser_key(window, event);
            return;
        }
        if self.ui.playlist_dialog.is_some() {
            self.handle_playlist_dialog_key(event);
            return;
        }
        if self.ui.lyrics_editor_open {
            self.handle_lyrics_editor_key(event);
            return;
        }
        if self.ui.sleep_anchor.is_some() {
            let count = views::sleep::OPTIONS.len();
            let shift = self.modifiers.shift_key();
            match event.physical_key {
                PhysicalKey::Code(KeyCode::Escape) => {
                    self.ui.sleep_anchor = None;
                    self.ui.sleep_index = 0;
                    self.redraw();
                }
                PhysicalKey::Code(KeyCode::ArrowDown) | PhysicalKey::Code(KeyCode::ArrowRight) => {
                    self.ui.sleep_index = (self.ui.sleep_index + 1) % count;
                    self.redraw();
                }
                PhysicalKey::Code(KeyCode::ArrowUp) | PhysicalKey::Code(KeyCode::ArrowLeft) => {
                    self.ui.sleep_index = (self.ui.sleep_index + count - 1) % count;
                    self.redraw();
                }
                PhysicalKey::Code(KeyCode::Tab) => {
                    self.ui.sleep_index = if shift {
                        (self.ui.sleep_index + count - 1) % count
                    } else {
                        (self.ui.sleep_index + 1) % count
                    };
                    self.redraw();
                }
                PhysicalKey::Code(KeyCode::Home) => {
                    self.ui.sleep_index = 0;
                    self.redraw();
                }
                PhysicalKey::Code(KeyCode::End) => {
                    self.ui.sleep_index = count - 1;
                    self.redraw();
                }
                PhysicalKey::Code(KeyCode::Enter)
                | PhysicalKey::Code(KeyCode::NumpadEnter)
                | PhysicalKey::Code(KeyCode::Space) => {
                    let index = self.ui.sleep_index.min(count - 1);
                    self.ui.sleep_anchor = None;
                    self.ui.sleep_index = 0;
                    if let Some(&(mode, _)) = views::sleep::OPTIONS.get(index) {
                        self.dispatch(PlayerCommand::SetSleepTimer { mode });
                    }
                    self.redraw();
                }
                _ => {}
            }
            return;
        }
        let ctrl = self.modifiers.control_key();
        let shift = self.modifiers.shift_key();
        let alt = self.modifiers.alt_key();
        if self.ui.queue_save_open && self.ui.queue_open {
            match event.physical_key {
                PhysicalKey::Code(KeyCode::Escape) => {
                    self.ui.queue_save_open = false;
                    self.ui.queue_save_name.clear();
                }
                PhysicalKey::Code(KeyCode::Backspace) => {
                    self.ui.queue_save_name.pop();
                }
                PhysicalKey::Code(KeyCode::Enter) => {
                    self.save_queue();
                    return;
                }
                _ if !ctrl && !alt => {
                    if let Some(text) = event.text.as_deref() {
                        let remaining = MAX_SEARCH_CHARS
                            .saturating_sub(self.ui.queue_save_name.chars().count());
                        self.ui
                            .queue_save_name
                            .extend(text.chars().filter(|ch| !ch.is_control()).take(remaining));
                    }
                }
                _ => {}
            }
            self.redraw();
            return;
        }
        if self.ui.playlist_add_focused {
            if self.ui.route != Route::Playlists
                || !self.ui.playlist_add_open
                || self.ui.selected_playlist_path.is_none()
            {
                self.ui.playlist_add_focused = false;
            } else {
                self.handle_playlist_add_search_key(window, event);
                return;
            }
        }
        if let Some(field) = self.ui.settings_hex_focus {
            if self.ui.route != Route::Settings
                || !self.ui.settings_colors_open
                || self.ui.settings_section != 0
                || self.ui.search_open
            {
                self.ui.settings_hex_focus = None;
            } else {
                let saved = if field == 0 {
                    self.settings.accent_color.to_ascii_lowercase()
                } else {
                    self.settings.fallback_accent_color.to_ascii_lowercase()
                };
                let mut commit = false;
                let mut cancel = false;
                let mut clear_error = false;
                {
                    let draft = if field == 0 {
                        &mut self.ui.settings_hex_accent
                    } else {
                        &mut self.ui.settings_hex_fallback
                    };
                    match event.physical_key {
                        PhysicalKey::Code(KeyCode::Escape) => {
                            *draft = saved;
                            cancel = true;
                        }
                        PhysicalKey::Code(KeyCode::Enter) => commit = true,
                        PhysicalKey::Code(KeyCode::Backspace) => {
                            draft.pop();
                            clear_error = true;
                        }
                        PhysicalKey::Code(KeyCode::KeyA) if ctrl => {
                            draft.clear();
                            clear_error = true;
                        }
                        _ if !ctrl && !alt => {
                            if let Some(text) = event.text.as_deref() {
                                for ch in text.chars() {
                                    if ch == '#' {
                                        if draft.is_empty() {
                                            draft.push('#');
                                        }
                                        clear_error = true;
                                    } else if ch.is_ascii_hexdigit() && draft.len() < 7 {
                                        if draft.is_empty() {
                                            draft.push('#');
                                        }
                                        if draft.len() < 7 {
                                            draft.push(ch.to_ascii_lowercase());
                                        }
                                        clear_error = true;
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
                if clear_error {
                    self.ui.settings_hex_error = None;
                    if self.ui.settings_error.as_deref() == Some(HEX_COLOR_ERROR) {
                        self.clear_settings_error();
                    }
                }
                if cancel {
                    self.ui.settings_hex_focus = None;
                }
                if commit {
                    self.commit_custom_color(field == 1);
                    return;
                }
                self.redraw();
                return;
            }
        }
        if ctrl
            && matches!(
                event.physical_key,
                PhysicalKey::Code(KeyCode::KeyK | KeyCode::KeyF)
            )
        {
            self.ui.sync_port_focused = false;
            self.ui.sync_port_draft = self.settings.sync_port.to_string();
            self.search_focused = true;
            self.ui.open_search();
            self.scroll.reset_stage();
            self.redraw();
            return;
        }
        if self.search_focused && self.ui.sync_port_focused {
            self.ui.sync_port_focused = false;
            self.ui.sync_port_draft = self.settings.sync_port.to_string();
        }
        if self.ui.sync_port_focused {
            if self.ui.route != Route::Settings
                || self.ui.settings_section != 4
                || self.ui.search_open
                || self.ui.sync_server_busy.is_some()
            {
                self.ui.sync_port_focused = false;
                self.ui.sync_port_draft = self.settings.sync_port.to_string();
            } else {
                match event.physical_key {
                    PhysicalKey::Code(KeyCode::Escape) => {
                        self.ui.sync_port_draft = self.settings.sync_port.to_string();
                        self.ui.sync_port_focused = false;
                        self.clear_settings_error();
                    }
                    PhysicalKey::Code(KeyCode::Enter | KeyCode::NumpadEnter) => {
                        self.apply_setting(settings::SettingAction::ApplySyncPort);
                        return;
                    }
                    PhysicalKey::Code(KeyCode::Tab) => {
                        self.ui.sync_port_focused = false;
                        self.ui.sync_port_draft = self.settings.sync_port.to_string();
                        self.move_keyboard_focus(shift);
                    }
                    PhysicalKey::Code(KeyCode::Backspace) => {
                        self.ui.sync_port_draft.pop();
                        self.clear_settings_error();
                    }
                    PhysicalKey::Code(KeyCode::KeyA) if ctrl => {
                        self.ui.sync_port_draft.clear();
                        self.clear_settings_error();
                    }
                    PhysicalKey::Code(KeyCode::KeyC) if ctrl => {
                        let draft = self.ui.sync_port_draft.clone();
                        match self.clipboard.write_text(&draft) {
                            Ok(()) => self.set_notice("Puerto LAN copiado."),
                            Err(error) => {
                                self.set_settings_error(
                                    format!("No se pudo copiar el puerto: {error}"),
                                    None,
                                );
                            }
                        }
                    }
                    PhysicalKey::Code(KeyCode::KeyX) if ctrl => {
                        let draft = self.ui.sync_port_draft.clone();
                        match self.clipboard.write_text(&draft) {
                            Ok(()) => {
                                self.ui.sync_port_draft.clear();
                                self.clear_settings_error();
                            }
                            Err(error) => {
                                self.set_settings_error(
                                    format!("No se pudo cortar el puerto: {error}"),
                                    None,
                                );
                            }
                        }
                    }
                    PhysicalKey::Code(KeyCode::KeyV) if ctrl => {
                        if let Ok(text) = self.clipboard.read_text() {
                            let remaining = 5usize.saturating_sub(self.ui.sync_port_draft.len());
                            self.ui.sync_port_draft.extend(
                                text.chars()
                                    .filter(|ch| ch.is_ascii_digit())
                                    .take(remaining),
                            );
                            self.clear_settings_error();
                        }
                    }
                    _ if !ctrl && !alt => {
                        if let Some(text) = event.text.as_deref() {
                            let remaining = 5usize.saturating_sub(self.ui.sync_port_draft.len());
                            let before = self.ui.sync_port_draft.len();
                            self.ui.sync_port_draft.extend(
                                text.chars()
                                    .filter(|ch| ch.is_ascii_digit())
                                    .take(remaining),
                            );
                            if self.ui.sync_port_draft.len() != before {
                                self.clear_settings_error();
                            }
                        }
                    }
                    _ => {}
                }
                self.redraw();
                return;
            }
        }
        if self.search_focused {
            if event.physical_key == PhysicalKey::Code(KeyCode::Tab) && !ctrl && !alt {
                self.search_focused = false;
                self.move_keyboard_focus(shift);
                self.redraw();
                return;
            }
            let query = if self.ui.search_open {
                &mut self.ui.search_query
            } else if self.ui.route == Route::Settings {
                &mut self.ui.settings_query
            } else {
                &mut self.ui.collection_filter
            };
            match event.physical_key {
                PhysicalKey::Code(KeyCode::Escape) => {
                    self.search_focused = false;
                    query.clear();
                    self.ui.close_search();
                    self.scroll.reset_stage();
                }
                PhysicalKey::Code(KeyCode::Backspace) => {
                    query.pop();
                    self.scroll.reset_stage();
                }
                PhysicalKey::Code(KeyCode::Enter) => {
                    self.search_focused = false;
                }
                _ => {
                    if !ctrl && !alt {
                        if let Some(text) = event.text.as_deref() {
                            let remaining = MAX_SEARCH_CHARS.saturating_sub(query.chars().count());
                            let old_len = query.len();
                            query
                                .extend(text.chars().filter(|ch| !ch.is_control()).take(remaining));
                            if query.len() != old_len {
                                self.scroll.reset_stage();
                            }
                        }
                    }
                }
            }
            self.redraw();
            return;
        }
        if event.physical_key == PhysicalKey::Code(KeyCode::Tab) && !ctrl && !alt {
            self.search_focused = false;
            self.move_keyboard_focus(shift);
            self.redraw();
            return;
        }
        if self.keyboard_focus.is_some() {
            let activate = matches!(
                event.physical_key,
                PhysicalKey::Code(KeyCode::Enter | KeyCode::NumpadEnter)
            ) || (matches!(event.physical_key, PhysicalKey::Code(KeyCode::Space))
                && !event.repeat);
            if activate {
                self.activate_keyboard_focus(window);
                return;
            }
            if let PhysicalKey::Code(code) = event.physical_key {
                if self.adjust_keyboard_focus(code) {
                    return;
                }
            }
        }
        if !ctrl && !alt {
            if let PhysicalKey::Code(code) = event.physical_key {
                if matches!(
                    code,
                    KeyCode::PageUp | KeyCode::PageDown | KeyCode::Home | KeyCode::End
                ) && self.handle_primary_scroll_key(code)
                {
                    return;
                }
            }
        }
        if ctrl {
            match event.physical_key {
                PhysicalKey::Code(KeyCode::ArrowRight) => self.dispatch(PlayerCommand::Next),
                PhysicalKey::Code(KeyCode::ArrowLeft) => self.dispatch(PlayerCommand::Previous),
                PhysicalKey::Code(KeyCode::ArrowUp) => {
                    let volume = (self.player.volume + 0.05).clamp(0.0, 1.0);
                    self.dispatch(PlayerCommand::SetVolume { volume });
                }
                PhysicalKey::Code(KeyCode::ArrowDown) => {
                    let volume = (self.player.volume - 0.05).clamp(0.0, 1.0);
                    self.dispatch(PlayerCommand::SetVolume { volume });
                }
                _ => {}
            }
            return;
        }
        if shift {
            let duration = self.player.duration_ms.max(self.progress.duration_ms);
            match event.physical_key {
                PhysicalKey::Code(KeyCode::ArrowRight) if duration > 0 => {
                    self.dispatch(PlayerCommand::Seek {
                        position_ms: (self.progress.position_ms + 10_000).min(duration),
                    });
                }
                PhysicalKey::Code(KeyCode::ArrowLeft) if duration > 0 => {
                    self.dispatch(PlayerCommand::Seek {
                        position_ms: self.progress.position_ms.saturating_sub(10_000),
                    });
                }
                _ => {}
            }
            return;
        }
        match event.physical_key {
            PhysicalKey::Code(KeyCode::Escape) => {
                self.keyboard_focus = None;
                self.escape_navigation();
                self.redraw();
            }
            PhysicalKey::Code(KeyCode::Space) if !event.repeat => {
                self.dispatch(PlayerCommand::Toggle);
            }
            PhysicalKey::Code(KeyCode::KeyF) if !event.repeat => {
                if self.ui.now_playing_open {
                    self.ui.now_playing_open = false;
                } else {
                    self.ui.open_now_playing();
                    self.now_tab = 0;
                    self.scroll.queue = 0.0;
                }
                self.redraw();
            }
            PhysicalKey::Code(KeyCode::KeyL) if !event.repeat => {
                self.ui.open_now_playing();
                self.now_tab = 0;
                self.scroll.queue = 0.0;
                self.redraw();
            }
            PhysicalKey::Code(KeyCode::KeyE) if !event.repeat => {
                if self.ui.route == Route::Settings && self.ui.settings_section == 3 {
                    self.ui.escape();
                } else {
                    self.ui.open_settings(3);
                }
                self.redraw();
            }
            _ => {
                let _ = window;
            }
        }
    }

    fn current_effect(&self, settings_preview: bool) -> Option<(EffectKind, EffectMode, bool)> {
        let now_playing_over_settings =
            self.ui.route == Route::Settings && self.ui.now_playing_open && !self.ui.search_open;
        if (self.ui.route == Route::Settings && !settings_preview && !now_playing_over_settings)
            || !self.theme.motion
            || self.settings.lite_mode
            || self.settings.reduced_motion
            || self.settings.bloom_intensity == BloomIntensity::Off
        {
            return None;
        }
        let style = self.settings.bloom_style.to_lowercase();
        let (kind, mode) = match style.as_str() {
            "lava" | "aurora" => (EffectKind::Lava, EffectMode::Lava),
            "rorschach" => (EffectKind::Rorschach, EffectMode::Rorschach),
            _ => (EffectKind::Bokeh, EffectMode::Bokeh),
        };
        let subtle = self.settings.bloom_intensity == BloomIntensity::Subtle;
        Some((kind, mode, subtle))
    }

    fn theme_effect_palette(&self) -> Palette {
        Palette::theme(
            [
                self.theme.bloom_low.r,
                self.theme.bloom_low.g,
                self.theme.bloom_low.b,
            ],
            [
                self.theme.bloom_mid.r,
                self.theme.bloom_mid.g,
                self.theme.bloom_mid.b,
            ],
            [
                self.theme.bloom_high.r,
                self.theme.bloom_high.g,
                self.theme.bloom_high.b,
            ],
        )
    }

    fn effect_palette(&self) -> Palette {
        if self.settings.follow_album_cover_color {
            if let Some((dark, light)) = self
                .current_cover_path
                .as_deref()
                .and_then(|path| self.effect_palettes.get(path))
            {
                return if self.theme.light { *light } else { *dark };
            }
        }
        // `SynesthesiaField` uses the theme-derived instrumental palette until
        // the current artwork's 44 px sampler has produced its own palette.
        self.theme_effect_palette()
    }

    fn meter_input(progress: &PlaybackProgress) -> MeterInput {
        MeterInput::new(
            progress.level_low,
            progress.level_mid,
            progress.level_high,
            progress.kick_impulse,
            progress.stereo_pan,
            progress.meters.mid_level,
            progress.meters.side_level,
            progress.meters.transient_strength,
            progress.meters.spectral_centroid,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn prepare_effect(
        &mut self,
        renderer: &mut Renderer,
        now: Instant,
        layout: ShellLayout,
        physical_width: u32,
        physical_height: u32,
        progress: &PlaybackProgress,
    ) -> Option<EffectLayer> {
        let preview_rect = if self.ui.route == Route::Settings
            && !self.ui.search_open
            && !self.ui.now_playing_open
            && self.ui.settings_section == 0
        {
            let model = self.view_model(layout, None);
            views::settings::motion_preview_rect(&model)
        } else {
            None
        };
        let preview = preview_rect.is_some();
        let Some((kind, mode, subtle)) = self.current_effect(preview) else {
            self.settings_preview_started = None;
            self.effect_context = None;
            self.effect_dirty = false;
            self.effect_next_tick = None;
            return None;
        };
        let immersive = self.ui.now_playing_open;
        let scene_immersive = preview || immersive;
        let playing = preview || (progress.is_playing && !progress.is_paused);
        let track_id = if preview {
            -2
        } else {
            self.player.track_id.unwrap_or(-1)
        };
        let key: EffectContext = (
            kind,
            scene_immersive,
            playing,
            track_id,
            subtle,
            self.theme.light,
        );
        let interval = Duration::from_millis(if scene_immersive {
            EFFECT_INTERVAL_IMMERSIVE_MS
        } else {
            EFFECT_INTERVAL_SHELL_MS
        });
        if preview {
            let _ = self.settings_preview_started.get_or_insert(now);
        } else {
            self.settings_preview_started = None;
        }
        let rect = preview_rect.unwrap_or_else(|| layout.window());
        let palette = if preview {
            self.theme_effect_palette()
        } else {
            self.effect_palette()
        };
        let preview_input = preview.then(|| {
            let started = self.settings_preview_started.unwrap_or(now);
            let part = (now.saturating_duration_since(started).as_secs_f64() % 3.4) / 3.4;
            crate::synesthesia::demo_meters(part as f32)
        });
        let syn = self.synesthesia.get_or_insert_with(Synesthesia::new);
        syn.set_palette(palette);
        syn.set_config(VisualConfig {
            light: self.theme.light,
            subtle,
            immersive: scene_immersive,
            reduced: false,
            use_gpu: true,
        });
        syn.set_tuning(Tuning::default());
        syn.set_mode(mode);
        if self.effect_context != Some(key) {
            if playing {
                let input = preview_input.unwrap_or_else(|| Self::meter_input(progress));
                syn.reset_entry();
                syn.begin(0.0, true);
                let _ = syn.step(0.0, Some(&input), true, mode);
                self.effect_clock_base = Some(now);
                self.effect_next_tick = Some(now + interval);
            } else {
                syn.begin(0.0, false);
                syn.still(mode);
                self.effect_clock_base = Some(now);
                self.effect_next_tick = None;
            }
            self.effect_context = Some(key);
            self.effect_dirty = true;
        } else if playing {
            if let Some(tick) = self.effect_next_tick.filter(|tick| now >= *tick) {
                let elapsed_ms = self
                    .effect_clock_base
                    .map(|base| now.saturating_duration_since(base).as_secs_f64() * 1000.0)
                    .unwrap_or(0.0);
                let input = preview_input.unwrap_or_else(|| Self::meter_input(progress));
                if syn.step(elapsed_ms, Some(&input), true, mode) {
                    self.effect_dirty = true;
                }
                let next = tick + interval;
                self.effect_next_tick = Some(if next <= now { now + interval } else { next });
            }
        }
        let (effect_width, effect_height) = if let Some(rect) = preview_rect {
            let scale = self
                .window
                .as_ref()
                .map(|window| window.scale_factor() as f32)
                .filter(|scale| scale.is_finite() && *scale > 0.0)
                .unwrap_or(1.0);
            let width = (rect.w * scale).round().clamp(240.0, 720.0) as u32;
            let height = ((width as f32 * rect.h / rect.w.max(1.0)).round() as u32).clamp(48, 360);
            (width, height)
        } else {
            kind.resolution(physical_width, physical_height, immersive)
        };
        if self.effect_dirty
            || self.effect_rendered_size != Some((kind, effect_width, effect_height))
        {
            let frame = *syn.frame();
            let uniforms = Self::effect_uniforms(
                &frame,
                kind,
                rect,
                layout,
                !preview && immersive && self.now_tab == 0 && self.has_displayed_lyrics(),
            );
            let started = Instant::now();
            renderer.render_effect(kind, effect_width, effect_height, &uniforms);
            crate::profile::add(crate::profile::EFFECT_RENDER, started.elapsed());
            self.effect_dirty = false;
            self.effect_rendered_size = Some((kind, effect_width, effect_height));
        }
        Some(EffectLayer { kind, rect })
    }

    fn effect_uniforms(
        frame: &EffectFrame,
        kind: EffectKind,
        rect: Rect,
        layout: ShellLayout,
        protect_lyrics: bool,
    ) -> EffectUniforms {
        let mut uniforms = EffectUniforms::new();
        let width = rect.w.max(1.0);
        let height = rect.h.max(1.0);
        let aspect = (width / height).max(0.5);
        let geometry = now_playing::geometry(layout);
        let (reading_x, reading_y) = if protect_lyrics {
            (
                (geometry.lyrics.x + 6.0 - rect.x) / width,
                (geometry.lyrics.y - rect.y) / height,
            )
        } else {
            (-1.0, -1.0)
        };
        let sleeve = if kind == EffectKind::Lava && layout.now_playing {
            let cover = geometry.cover;
            [
                (cover.x - rect.x) / width,
                (cover.y - rect.y) / height,
                cover.w / width,
                cover.h / height,
            ]
        } else {
            [0.0; 4]
        };
        uniforms.params[0] = [frame.time, aspect, frame.bass_duck, frame.organic];
        uniforms.params[1] = [frame.timbre, frame.power, 0.0, frame.opacity_scale];
        uniforms.params[2] = [
            frame.ceiling,
            frame.vibrance,
            frame.aurora_opacity,
            frame.lava_motion.phase,
        ];
        uniforms.params[3] = [frame.low, frame.mid, frame.high, frame.lava_motion.air];
        uniforms.params[4] = [reading_x, reading_y, frame.score.width, 0.0];
        uniforms.params[5] = sleeve;
        uniforms.params[6] = [
            frame.ink_motion.phase,
            frame.ink_motion.grain,
            frame.score.width,
            frame.ink_motion.breadth,
        ];
        uniforms.params[7] = [
            frame.lava_motion.pulse,
            frame.lava_motion.lift,
            frame.lava_motion.phrase,
            frame.lava_motion.tone,
        ];
        uniforms.params[8] = [
            frame.lava_motion.energy,
            frame.lava_motion.pan,
            0.0,
            frame.ambient_gain,
        ];
        uniforms.params[9] = [
            match kind {
                EffectKind::Bokeh => 0.0,
                EffectKind::Lava => 1.0,
                EffectKind::Rorschach => 2.0,
            },
            width,
            height,
            0.0,
        ];
        for (index, color) in frame.aurora_cur.iter().enumerate() {
            uniforms.colors[index] = [color[0], color[1], color[2], 1.0];
        }
        for (index, lens) in frame.lenses.iter().take(6).enumerate() {
            uniforms.lenses[index] = lens.to_array();
        }
        uniforms.lenses[6] = frame.ink_slit.to_array();

        let mut active = 0usize;
        for orb in frame.orbs.iter().flatten() {
            if active >= MAX_ORBS {
                break;
            }
            let ambient = orb.kind == OrbKind::Ambient;
            let alpha = orb.alpha * if ambient { frame.ambient_gain } else { 1.0 };
            uniforms.orb_pos[active] = [orb.x, orb.y, orb.radius, orb.softness];
            uniforms.orb_col[active] = [orb.color[0], orb.color[1], orb.color[2], alpha];
            uniforms.orb_meta[active] = [
                f32::from(orb.band),
                if ambient { 1.0 } else { 0.0 },
                orb.seed,
                orb.focus_z,
            ];
            active += 1;
        }
        uniforms.params[1][2] = active as f32;
        uniforms
    }

    fn render(&mut self) {
        let Some(window) = self.window.clone() else {
            return;
        };
        if self.ui_suspended() {
            return;
        }
        let Some(mut renderer) = self.renderer.take() else {
            return;
        };
        let physical = window.inner_size();
        if physical.width == 0 || physical.height == 0 {
            self.renderer = Some(renderer);
            return;
        }
        let profile_start = Instant::now();
        let scale = window.scale_factor() as f32;
        let logical_width = (physical.width as f32 / scale).max(1.0);
        let logical_height = (physical.height as f32 / scale).max(1.0);
        let layout = ShellLayout::compute(
            logical_width,
            logical_height,
            self.ui.queue_open,
            self.ui.now_playing_open,
        );
        let started = Instant::now();
        self.poll_live_progress();
        crate::profile::add(crate::profile::POLL_PROGRESS, started.elapsed());
        let now = Instant::now();
        self.update_now_rest(now, layout);
        let progress_snapshot = self.progress.clone();
        let started = Instant::now();
        let effect = self.prepare_effect(
            &mut renderer,
            now,
            layout,
            physical.width,
            physical.height,
            &progress_snapshot,
        );
        crate::profile::add(crate::profile::PREPARE_EFFECT, started.elapsed());
        let notice = self
            .notice
            .as_ref()
            .filter(|(_, deadline)| now < *deadline)
            .map(|(text, _)| text.clone());
        let pre_start = Instant::now();
        self.refresh_scroll_limits(layout);
        let pending: Vec<(String, u32)> = {
            let mut pending = Vec::new();
            {
                let model = self.view_model(layout, effect);
                let covers = &self.covers;
                let mut lookup = |path: Option<&str>, size: u32| -> Option<u64> {
                    let path = path?;
                    let key = App::cover_key(path, size);
                    if let Some(state) = covers.get(&key) {
                        if state.loaded {
                            return Some(state.id);
                        }
                    } else {
                        pending.push((path.to_owned(), size));
                    }
                    covers
                        .iter()
                        .filter_map(|(candidate, state)| {
                            if !state.loaded {
                                return None;
                            }
                            let (candidate_size, candidate_path) = candidate.split_once('|')?;
                            if candidate_path != path {
                                return None;
                            }
                            Some((candidate_size.parse::<u32>().ok()?, state.id))
                        })
                        .max_by_key(|(candidate_size, _)| *candidate_size)
                        .map(|(_, id)| id)
                };
                crate::profile::add(crate::profile::APP_PRE, pre_start.elapsed());
                let started = Instant::now();
                views::draw(&mut renderer, &model, notice.as_deref(), &mut lookup);
                if let Some(focus) = self.keyboard_focus {
                    let rect = focus.rect;
                    renderer.stroke_rect(
                        rect.x - 1.0,
                        rect.y - 1.0,
                        rect.w + 2.0,
                        rect.h + 2.0,
                        9.0,
                        self.theme.accent,
                    );
                }
                crate::profile::add(crate::profile::VIEWS_DRAW, started.elapsed());
            }
            pending
        };
        self.renderer = Some(renderer);
        for (path, size) in pending {
            self.ensure_cover(&path, size);
        }
        crate::profile::frame(profile_start.elapsed());
    }

    fn handle_core_event(&mut self, event: CoreEvent) {
        match event {
            CoreEvent::PlaybackChanged(snapshot) => {
                let previous_track = self.player.track_id;
                let previous_remote_path = self
                    .current_track_for_lyrics()
                    .filter(|track| track.id == 0)
                    .map(|track| track.path);
                self.player = *snapshot;
                self.sync_playback_state();
                self.close_lyrics_editor_if_track_changed();
                let next_remote_path = self
                    .current_track_for_lyrics()
                    .filter(|track| track.id == 0)
                    .map(|track| track.path);
                if self.player.track_id != previous_track
                    || next_remote_path != previous_remote_path
                {
                    if let Some(track_id) = self.player.track_id {
                        self.request_lyrics(track_id, LyricsIntent::Playback, false);
                    } else {
                        self.cancel_lyrics();
                    }
                }
                self.next_frame = Instant::now();
                self.redraw();
            }
            CoreEvent::SettingsChanged => {
                let next_settings = self.core.settings.get();
                let next_policy = lyrics_policy_key(&next_settings);
                let lyrics_policy_changed = next_policy != self.lyrics_policy;
                self.settings = next_settings;
                self.sync_info_poll_at = None;
                if !self.ui.sync_port_focused {
                    self.ui.sync_port_draft = self.settings.sync_port.to_string();
                }
                self.lyrics_policy = next_policy;
                self.rebuild_theme();
                self.effect_context = None;
                self.effect_dirty = true;
                self.queue_plugin_service_resume();
                if lyrics_policy_changed {
                    if let Some(track_id) = self.player.track_id {
                        self.request_lyrics(track_id, LyricsIntent::Playback, true);
                    }
                }
                let layout = self.current_layout();
                self.refresh_scroll_limits(layout);
                self.redraw();
            }
            CoreEvent::LibraryUpdated => {
                self.start_library_load();
                self.redraw();
            }
            CoreEvent::TrackStatisticsChanged { .. } => {
                self.start_library_load();
            }
            CoreEvent::PlaybackWarning { title, skipped, .. } => {
                let message = if skipped {
                    format!("No se pudo leer «{title}». Se pasó a la siguiente canción.")
                } else {
                    format!("No se pudo leer «{title}». Comprueba el archivo.")
                };
                self.set_notice(message);
            }
            CoreEvent::JobProgress {
                job_id,
                state,
                progress,
            } if self.library_scan_job.as_deref() == Some(job_id.as_str()) => {
                let job = self.core.jobs.get(&job_id);
                let percent = (progress.clamp(0.0, 1.0) * 100.0).round() as u32;
                let message = job
                    .as_ref()
                    .map(|job| job.message.clone())
                    .unwrap_or_default();
                self.ui.library_scan_status = if message.trim().is_empty() {
                    format!("{percent} %")
                } else {
                    format!("{percent} % · {message}")
                };
                match state.as_str() {
                    "done" => {
                        self.library_scan_job = None;
                        self.ui.library_scan_active = false;
                        self.ui.library_scan_status = "Completado".into();
                        self.set_notice("Escaneo de biblioteca completado.");
                    }
                    "failed" => {
                        self.library_scan_job = None;
                        self.ui.library_scan_active = false;
                        self.ui.library_scan_status = "Error".into();
                        let error = job
                            .and_then(|job| job.error)
                            .unwrap_or_else(|| "No se pudo completar el escaneo".into());
                        self.set_notice(error);
                    }
                    "cancelled" => {
                        self.library_scan_job = None;
                        self.ui.library_scan_active = false;
                        self.ui.library_scan_status = "Cancelado".into();
                        self.set_notice("Escaneo de biblioteca cancelado.");
                    }
                    _ => self.redraw(),
                }
            }
            _ => {}
        }
    }

    fn cleanup(&mut self) {
        if self.cleaned {
            return;
        }
        self.cleaned = true;
        self.sync_operation_generation = self.sync_operation_generation.wrapping_add(1);
        self.update_check_generation = self.update_check_generation.wrapping_add(1);
        self.plugin_browser_generation = self.plugin_browser_generation.wrapping_add(1);
        self.plugin_detail_request = self.plugin_detail_request.wrapping_add(1);
        self.plugin_preview_generation = self.plugin_preview_generation.wrapping_add(1);
        self.cancel_plugin_download_on_close();
        self.ui.plugin_browser = None;
        self.ui.plugin_consent = None;
        self.ui.plugin_install_url_open = false;
        self.plugin_auth_poll_at = None;
        self.plugin_download_poll_at = None;
        self.plugin_download_cancel_pending = false;
        self.plugin_download_known_jobs.clear();
        self.plugin_download_orphan_until = None;
        self.ui.lyrics_alignment_active = false;
        self.ui.library_scan_active = false;
        self.settings_preview_started = None;
        if self.local_align_preparing {
            self.core.cancel_local_align_runtime_download();
        }
        if let Some(job_id) = self.library_scan_job.take() {
            self.core.cancel_job(&job_id);
        }
        if let Some(job_id) = self.lyrics_align_job.take() {
            self.core.cancel_local_lyrics_alignment(&job_id);
        }
        if let Some(handle) = self.lyrics_align_thread.take() {
            let _ = handle.join();
        }
        self.cancel_lyrics();
        self.lyrics_tx = None;
        if let Some(handle) = self.lyrics_thread.take() {
            let _ = handle.join();
        }
        self.cover_tx = None;
        if let Some(handle) = self.cover_thread.take() {
            let _ = handle.join();
        }
        if let Some(handle) = self.library_thread.take() {
            let _ = handle.join();
        }
        self.renderer = None;
        self.window = None;
        self.core.shutdown();
        for handle in [
            self.plugin_catalogue_thread.take(),
            self.plugin_operation_thread.take(),
            self.plugin_preview_thread.take(),
            self.plugin_browser_thread.take(),
            self.plugin_auth_poll_thread.take(),
            self.plugin_download_thread.take(),
            self.sync_operation_thread.take(),
            self.update_check_thread.take(),
        ]
        .into_iter()
        .flatten()
        {
            if handle.is_finished() {
                let _ = handle.join();
            }
        }
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attributes = Window::default_attributes()
            .with_title("Ciacco")
            .with_inner_size(LogicalSize::new(self.args.width, self.args.height))
            .with_min_inner_size(LogicalSize::new(
                f64::from(MIN_WIDTH),
                f64::from(MIN_HEIGHT),
            ))
            .with_decorations(false)
            .with_visible(true);
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(error) => {
                eprintln!("create_window: {error}");
                event_loop.exit();
                return;
            }
        };
        if let Some(monitor) = window.current_monitor() {
            let monitor_size = monitor.size();
            let monitor_position = monitor.position();
            let window_size = window.outer_size();
            let x = monitor_position.x
                + (monitor_size.width.saturating_sub(window_size.width) / 2) as i32;
            let y = monitor_position.y
                + (monitor_size.height.saturating_sub(window_size.height) / 2) as i32;
            window.set_outer_position(PhysicalPosition::new(x, y));
            if let Some(millihertz) = monitor.refresh_rate_millihertz() {
                self.refresh_hz = ((millihertz as f64 / 1000.0).round() as u32).clamp(30, 240);
            }
        }
        let renderer = Renderer::new(Arc::clone(&window));
        self.renderer = Some(renderer);
        self.window = Some(window);
        self.rebuild_theme();
        self.start_library_load();
        self.start_deferred_operations();
        self.redraw();
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(window) = self.window.clone() else {
            return;
        };
        if window.id() != window_id {
            return;
        }
        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
            }
            WindowEvent::Resized(size) => {
                if size.width > 0 && size.height > 0 {
                    if let Some(renderer) = self.renderer.as_mut() {
                        renderer.resize(size.width, size.height);
                    }
                    self.next_frame = Instant::now();
                    self.redraw();
                } else if let Some(renderer) = self.renderer.as_mut() {
                    renderer.remove_layer("home-static");
                }
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                if let Some(renderer) = self.renderer.as_mut() {
                    renderer.set_scale_factor(window.scale_factor() as f32);
                }
                self.redraw();
            }
            WindowEvent::ThemeChanged(_) if self.settings.theme == "system" => {
                self.rebuild_theme();
                self.redraw();
            }
            WindowEvent::Occluded(occluded) => {
                self.occluded = occluded;
                if !occluded {
                    self.next_frame = Instant::now();
                    self.redraw();
                }
            }
            WindowEvent::RedrawRequested => {
                self.render();
                if let Some(period) = self.animation_period() {
                    self.next_frame =
                        next_animation_deadline(Instant::now(), period, self.effect_next_tick);
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let scale = window.scale_factor() as f32;
                self.on_cursor_moved(
                    &window,
                    position.x as f32 / scale,
                    position.y as f32 / scale,
                );
            }
            WindowEvent::CursorLeft { .. } => {
                self.cursor = (-1.0, -1.0);
                if self.hover.take().is_some() {
                    self.redraw();
                }
            }
            WindowEvent::MouseInput { state, button, .. } => match state {
                ElementState::Pressed => self.on_mouse_pressed(&window, button),
                ElementState::Released => self.on_mouse_released(button),
            },
            WindowEvent::MouseWheel { delta, .. } => self.on_mouse_wheel(delta),
            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers.state();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                self.on_keyboard(&window, &event);
            }
            _ => {}
        }
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Core(event) => self.handle_core_event(event),
            UserEvent::LibraryLoaded {
                generation,
                rows,
                playlists,
                custom_playlists,
                plugins,
                folders,
                plugin_error,
                error,
            } => {
                if generation != self.library_generation {
                    return;
                }
                self.loading = false;
                self.bump_visual();
                if let Some(error) = error {
                    eprintln!("library load: {error}");
                    self.ui.library_error = Some(error);
                } else {
                    self.ui.library_error = None;
                    self.custom_playlists = custom_playlists;
                    self.ui.custom_playlist_paths = self
                        .custom_playlists
                        .iter()
                        .map(|playlist| playlist.path.clone())
                        .collect();
                    self.plugins = plugins;
                    self.queue_plugin_service_resume();
                    let folder_count = folders.len();
                    self.library = LibraryData::from_library_with_roots(rows, playlists, folders);
                    self.ui.library_folder_count = folder_count;
                    self.ui.selected_album = None;
                    if let Some(selection) = self.ui.selected_genre.clone() {
                        self.ui.selected_genre = self.library.normalize_genre_selection(&selection);
                    }
                    self.normalize_genre_album_selection();
                    if let Some(id) = self.ui.folder_remove_confirm {
                        if !self.library.folder_roots.iter().any(|root| root.id == id) {
                            self.ui.folder_remove_confirm = None;
                        }
                    }
                    if let Some(scope) = self.ui.songs_root_scope.as_deref() {
                        if !self
                            .library
                            .folder_roots
                            .iter()
                            .any(|root| ciacco_core::library::folder_paths_equal(&root.path, scope))
                        {
                            self.ui.songs_root_scope = None;
                        }
                    }
                    if let Some(path) = self.ui.selected_folder.clone() {
                        if self
                            .library
                            .folder_browser_at(&path, self.ui.folder_include_subfolders, "")
                            .is_none()
                        {
                            self.ui.selected_folder = None;
                        }
                    }
                    if let Some(path) = self.ui.selected_playlist_path.clone() {
                        if self
                            .custom_playlists
                            .iter()
                            .any(|playlist| playlist.path.eq_ignore_ascii_case(&path))
                        {
                            self.reload_selected_playlist_entries();
                        } else {
                            self.ui.selected_playlist_path = None;
                            self.ui.playlist_entries.clear();
                            self.managed_playlist_tracks.clear();
                            self.managed_playlist_candidates.clear();
                            self.ui.playlist_add_open = false;
                            self.ui.playlist_add_query.clear();
                            self.ui.playlist_add_focused = false;
                        }
                    }
                    if let Some(path) = self.pending_managed_playlist_path.clone() {
                        if self
                            .custom_playlists
                            .iter()
                            .any(|playlist| playlist.path.eq_ignore_ascii_case(&path))
                        {
                            self.select_managed_playlist(path);
                        }
                        self.pending_managed_playlist_path = None;
                    }
                    if self
                        .ui
                        .selected_artist
                        .as_deref()
                        .is_some_and(|key| self.library.artist_detail(key).is_none())
                    {
                        self.ui.selected_artist = None;
                    }
                    self.refresh_current_cover();
                    if let Some(track_id) = self.player.track_id {
                        self.request_lyrics(track_id, LyricsIntent::Playback, true);
                    }
                    if let Some(error) = plugin_error {
                        self.set_notice(format!("No se pudieron cargar los plugins: {error}"));
                    }
                }
                self.redraw();
            }
            UserEvent::LyricsResolved {
                generation,
                resolution,
            } => {
                let is_current = self
                    .lyrics_pending_token
                    .as_ref()
                    .is_some_and(|token| token.generation() == generation);
                if !is_current {
                    return;
                }
                let Some(token) = self.lyrics_pending_token.take() else {
                    return;
                };
                if let Some(resolution) = self.lyrics_tracker.accept(&token, resolution) {
                    self.lyrics_resolution = Some(resolution);
                    self.redraw();
                }
            }
            UserEvent::LyricsAligned {
                job_id,
                track_id,
                track_path,
                proposal,
                result,
            } => {
                if self.lyrics_align_job.as_deref() != Some(job_id.as_str()) {
                    return;
                }
                self.lyrics_align_job = None;
                self.ui.lyrics_alignment_active = false;
                if let Some(handle) = self.lyrics_align_thread.take() {
                    let _ = handle.join();
                }
                match result {
                    Ok(lyrics) if proposal => {
                        self.ui.lyrics_editor_error = None;
                        if self.ui.lyrics_editor_open {
                            self.ui.close_lyrics_editor();
                        }
                        let same_track = self
                            .current_track_for_lyrics()
                            .is_some_and(|track| track.id == track_id && track.path == track_path);
                        let draft = Self::lyrics_result_draft(&lyrics);
                        if !same_track {
                            self.set_notice("El borrador se descartó porque cambió la pista.");
                        } else if draft.trim().is_empty() {
                            self.set_notice("El motor no devolvió texto para el borrador.");
                        } else {
                            self.reset_lyrics_editor(draft, true);
                            self.ui.lyrics_editor_track = Some((track_id, track_path.clone()));
                            self.ui.lyrics_editor_open = true;
                            self.now_tab = 0;
                            self.search_focused = false;
                            self.set_notice(
                                "Borrador generado desde el audio. Revísalo antes de guardar.",
                            );
                        }
                    }
                    Ok(lyrics) => {
                        self.ui.lyrics_editor_error = None;
                        if self.ui.lyrics_editor_open {
                            self.ui.close_lyrics_editor();
                        }
                        let same_track = self
                            .current_track_for_lyrics()
                            .is_some_and(|track| track.id == track_id && track.path == track_path);
                        if same_track {
                            self.ui.lyrics_restore_notice = None;
                            self.restored_lyrics_override = None;
                            self.set_notice(if lyrics.created_lyrics {
                                "Letra generada desde el audio."
                            } else {
                                "Letra alineada localmente."
                            });
                            self.request_lyrics(track_id, LyricsIntent::Playback, true);
                        } else {
                            self.set_notice("Letra alineada localmente para la pista anterior.");
                        }
                    }
                    Err(error) if error.to_ascii_lowercase().contains("cancelad") => {
                        self.ui.lyrics_editor_error = None;
                        self.set_notice(if proposal {
                            "Generación local cancelada."
                        } else {
                            "Alineado local cancelado."
                        });
                    }
                    Err(error) => {
                        if self.ui.lyrics_editor_open {
                            self.ui.lyrics_editor_error = Some(error.clone());
                        }
                        self.set_notice(error);
                    }
                }
            }
            UserEvent::LocalAlignPrepared { result } => {
                if let Some(handle) = self.local_align_preparing_thread.take() {
                    let _ = handle.join();
                }
                self.local_align_preparing = false;
                match result {
                    Ok(status) => {
                        self.local_align_status = status;
                        self.local_align_error = None;
                        self.set_notice("Motor local listo para generar letras.");
                    }
                    Err(error) => {
                        self.local_align_error = Some(error.clone());
                        self.refresh_local_align_status();
                        self.set_notice(format!("No se pudo preparar el motor local: {error}"));
                    }
                }
                self.redraw();
            }
            UserEvent::PluginCatalogueLoaded { result } => {
                if let Some(handle) = self.plugin_catalogue_thread.take() {
                    let _ = handle.join();
                }
                self.ui.plugin_catalogue_loading = false;
                match result {
                    Ok(catalogue) => self.apply_plugin_catalogue(catalogue),
                    Err(error) => {
                        self.ui.plugin_catalogue_error = Some(error);
                    }
                }
                self.redraw();
            }
            UserEvent::PluginOperationFinished {
                plugin_id,
                action,
                result,
            } => {
                if let Some(handle) = self.plugin_operation_thread.take() {
                    let _ = handle.join();
                }
                self.plugin_busy = None;
                match *result {
                    Ok(plugin) => {
                        let reconnect_after_install =
                            matches!(action.as_str(), "Plugin actualizado" | "Plugin instalado");
                        self.ui.plugin_operation_error = None;
                        self.refresh_plugins_list();
                        self.set_notice(format!("{}: {}.", action, plugin.manifest.name));
                        if reconnect_after_install {
                            self.queue_plugin_service_resume_for(&plugin_id);
                        }
                    }
                    Err(error) => {
                        self.refresh_plugins_list();
                        self.ui.plugin_operation_error =
                            Some(format!("No se pudo completar la operación: {error}"));
                        self.set_notice(format!("No se pudo completar la operación: {error}"));
                    }
                }
                self.drain_plugin_service_resume();
                self.redraw();
            }
            UserEvent::PluginUninstallFinished { plugin_id, result } => {
                if let Some(handle) = self.plugin_operation_thread.take() {
                    let _ = handle.join();
                }
                self.plugin_busy = None;
                self.ui.plugin_uninstall_confirm = None;
                match result {
                    Ok(()) => {
                        self.ui.plugin_operation_error = None;
                        self.refresh_plugins_list();
                        self.set_notice(format!("Plugin «{plugin_id}» eliminado."));
                    }
                    Err(error) => {
                        self.refresh_plugins_list();
                        self.ui.plugin_operation_error =
                            Some(format!("No se pudo eliminar el plugin: {error}"));
                        self.set_notice(format!("No se pudo eliminar el plugin: {error}"));
                    }
                }
                self.redraw();
            }
            UserEvent::PluginPreviewReady { generation, result } => {
                if let Some(handle) = self.plugin_preview_thread.take() {
                    let _ = handle.join();
                }
                self.plugin_busy = None;
                if generation != self.plugin_preview_generation || self.ui.route != Route::Plugins {
                    self.redraw();
                    return;
                }
                match result {
                    Ok(pending) => {
                        self.ui.close_plugin_install_url();
                        self.ui.plugin_operation_error = None;
                        self.ui.plugin_consent = Some(pending);
                        self.ui.plugin_consent_accept_focused = true;
                    }
                    Err(error) => {
                        if self.ui.plugin_install_url_open {
                            self.ui.plugin_install_error = Some(error);
                        } else {
                            self.ui.plugin_operation_error = Some(format!(
                                "No se pudo validar el paquete antes de instalar: {error}"
                            ));
                        }
                    }
                }
                self.sync_info_poll_at = None;
                let layout = self.current_layout();
                self.refresh_scroll_limits(layout);
                self.redraw();
            }
            UserEvent::PluginBrowserHome {
                generation,
                plugin_id,
                result,
            } => {
                let current = self.ui.plugin_browser.as_ref().is_some_and(|browser| {
                    generation == self.plugin_browser_generation
                        && browser.plugin_id == plugin_id
                        && browser.tab == PluginBrowserTab::Home
                });
                if !current {
                    return;
                }
                if let Some(handle) = self.plugin_browser_thread.take() {
                    let _ = handle.join();
                }
                let Some(browser) = self.ui.plugin_browser.as_mut() else {
                    return;
                };
                browser.loading = false;
                browser.busy = None;
                match result {
                    Ok(feed) => {
                        browser.items.clear();
                        let mut seen = std::collections::HashSet::new();
                        for shelf in feed.shelves {
                            for item in shelf.items {
                                let key = plugin_search_item_key(&item);
                                if seen.insert(key) {
                                    browser.items.push(item);
                                }
                            }
                        }
                        browser.next_page = None;
                        browser.retry = None;
                        browser.error = None;
                        browser.scroll = 0;
                        browser.detail_history.clear();
                        browser.notice = if browser.items.is_empty() {
                            Some("La fuente no devolvió contenido en inicio.".into())
                        } else {
                            None
                        };
                    }
                    Err(error) => {
                        browser.error = Some(format!("No se pudo cargar el inicio: {error}"));
                        browser.retry = Some(PluginBrowserRetry::Home);
                    }
                }
                self.redraw();
            }
            UserEvent::PluginBrowserSearch {
                generation,
                plugin_id,
                kind,
                page,
                append,
                result,
            } => {
                let current = self.ui.plugin_browser.as_ref().is_some_and(|browser| {
                    generation == self.plugin_browser_generation
                        && browser.plugin_id == plugin_id
                        && browser.tab == PluginBrowserTab::Search
                        && browser.search_kind == kind
                });
                if !current {
                    return;
                }
                if let Some(handle) = self.plugin_browser_thread.take() {
                    let _ = handle.join();
                }
                let Some(browser) = self.ui.plugin_browser.as_mut() else {
                    return;
                };
                browser.loading = false;
                browser.loading_more = false;
                browser.busy = None;
                match result {
                    Ok(result_page) => {
                        browser.page = page;
                        if append {
                            let mut seen: std::collections::HashSet<(u8, String)> =
                                browser.items.iter().map(plugin_search_item_key).collect();
                            for item in result_page.items {
                                if seen.insert(plugin_search_item_key(&item)) {
                                    browser.items.push(item);
                                }
                            }
                            browser.scroll = usize::MAX;
                        } else {
                            browser.items = result_page.items;
                            browser.scroll = 0;
                            browser.detail_history.clear();
                        }
                        browser.next_page = result_page.next_page;
                        browser.retry = None;
                        browser.error = None;
                        browser.notice = (browser.items.is_empty() && browser.next_page.is_none())
                            .then(|| "Sin resultados para esa búsqueda.".into());
                    }
                    Err(error) => {
                        browser.error = Some(format!("No se pudo completar la búsqueda: {error}"));
                        browser.retry = Some(PluginBrowserRetry::Search {
                            query: browser.submitted_query.clone(),
                            kind,
                            page,
                            append,
                        });
                    }
                }
                self.redraw();
            }
            UserEvent::PluginBrowserDetail {
                generation,
                plugin_id,
                request,
                page,
                append,
                result,
            } => {
                let current = self.ui.plugin_browser.as_ref().is_some_and(|browser| {
                    generation == self.plugin_browser_generation
                        && browser.plugin_id == plugin_id
                        && browser.detail.is_some()
                });
                if !current || request != self.plugin_detail_request {
                    return;
                }
                if let Some(handle) = self.plugin_browser_thread.take() {
                    let _ = handle.join();
                }
                let Some(browser) = self.ui.plugin_browser.as_mut() else {
                    return;
                };
                browser.busy = None;
                let Some(detail) = browser.detail.as_mut() else {
                    return;
                };
                detail.loading = false;
                detail.loading_more = false;
                match result {
                    Ok(payload) => {
                        if append {
                            let mut seen: std::collections::HashSet<(u8, String)> =
                                detail.items.iter().map(plugin_search_item_key).collect();
                            for item in payload.items {
                                if seen.insert(plugin_search_item_key(&item)) {
                                    detail.items.push(item);
                                }
                            }
                            if detail.title.trim().is_empty() {
                                detail.title = payload.title;
                            }
                            if detail.subtitle.trim().is_empty() {
                                detail.subtitle = payload.subtitle;
                            }
                            browser.scroll = usize::MAX;
                        } else {
                            detail.title = payload.title;
                            detail.subtitle = payload.subtitle;
                            detail.items = payload.items;
                            browser.scroll = 0;
                        }
                        detail.next_page = payload.next_page;
                        detail.partial = payload.partial;
                        detail.error = None;
                        detail.retry_page = None;
                        detail.retry_append = false;
                        browser.notice = (detail.items.is_empty() && detail.next_page.is_none())
                            .then(|| "La fuente no devolvió contenido en este detalle.".into());
                    }
                    Err(error) => {
                        detail.error = Some(format!("No se pudo cargar el detalle: {error}"));
                        detail.retry_page = Some(page);
                        detail.retry_append = append;
                        if !append {
                            detail.items.clear();
                            detail.next_page = None;
                            browser.scroll = 0;
                        }
                    }
                }
                self.redraw();
            }
            UserEvent::PluginBrowserDownload {
                request,
                plugin_id,
                result,
                reload_library,
            } => {
                let current = self.ui.plugin_browser.as_ref().is_some_and(|browser| {
                    browser.plugin_id == plugin_id
                        && browser
                            .download
                            .as_ref()
                            .is_some_and(|download| download.request == request)
                });
                if !current {
                    if reload_library {
                        self.start_library_load();
                    }
                    self.redraw();
                    return;
                }
                if let Some(handle) = self.plugin_download_thread.take() {
                    if handle.is_finished() {
                        let _ = handle.join();
                    }
                }
                let cancel_pending = self.plugin_download_cancel_pending;
                let mut reload = reload_library;
                let Some(browser) = self.ui.plugin_browser.as_mut() else {
                    return;
                };
                if let Some(download) = browser.download.as_mut() {
                    let job_id = download.job_id.clone();
                    if let Some(job_id) = job_id.as_deref() {
                        if let Some(job) = self.core.jobs.get(job_id) {
                            if download.job_id.as_deref() == Some(job.id.as_str()) {
                                download.progress_permille =
                                    (job.progress.clamp(0.0, 1.0) * 1000.0).round() as u16;
                            }
                        }
                    }
                    match result {
                        Ok(message) => {
                            download.status = PluginDownloadStatus::Done;
                            download.progress_permille = 1000;
                            download.message = message.clone();
                            download.error = None;
                            browser.notice = Some(message);
                            browser.error = None;
                        }
                        Err(error) => {
                            let was_cancelled = cancel_pending
                                || download.status == PluginDownloadStatus::Cancelled
                                || error.to_ascii_lowercase().contains("cancel");
                            if was_cancelled {
                                download.status = PluginDownloadStatus::Cancelled;
                                download.message = "Descarga cancelada.".into();
                                download.error = None;
                                browser.notice =
                                    Some("Descarga cancelada sin añadirla a la biblioteca.".into());
                                browser.error = None;
                                reload = false;
                            } else {
                                download.status = PluginDownloadStatus::Failed;
                                download.message = "Descarga fallida.".into();
                                download.error = Some(error.clone());
                                browser.error = Some(format!("Descarga: {error}"));
                                browser.notice = None;
                                browser.retry = None;
                            }
                        }
                    }
                } else {
                    match result {
                        Ok(message) => {
                            browser.error = None;
                            browser.notice = Some(message);
                        }
                        Err(error) => {
                            browser.error = Some(format!("Descarga: {error}"));
                            browser.retry = None;
                        }
                    }
                }
                self.plugin_download_poll_at = None;
                self.plugin_download_cancel_pending = false;
                self.plugin_download_orphan_until = None;
                if reload {
                    self.start_library_load();
                }
                self.redraw();
            }
            UserEvent::PluginBrowserAuth {
                generation,
                request,
                plugin_id,
                background,
                action,
                result,
            } => {
                let current = self.ui.plugin_browser.as_ref().is_some_and(|browser| {
                    generation == self.plugin_browser_generation
                        && request == self.plugin_auth_request
                        && browser.plugin_id == plugin_id
                        && browser.tab == PluginBrowserTab::Account
                });
                if !current {
                    return;
                }
                let handle = if background {
                    self.plugin_auth_poll_thread.take()
                } else {
                    self.plugin_browser_thread.take()
                };
                if let Some(handle) = handle {
                    let _ = handle.join();
                }
                let Some(browser) = self.ui.plugin_browser.as_mut() else {
                    return;
                };
                if !background {
                    browser.busy = None;
                }
                match result {
                    Ok(auth) => {
                        let pending = plugin_auth_pending(&auth);
                        let auth_error = auth.error.clone();
                        browser.auth = Some(auth);
                        browser.error = if background {
                            auth_error.or_else(|| browser.error.clone())
                        } else {
                            auth_error
                        };
                        if pending {
                            self.plugin_auth_poll_at =
                                Some(Instant::now() + Duration::from_secs(2));
                        } else {
                            self.plugin_auth_poll_at = None;
                            if let Some(browser) = self.ui.plugin_browser.as_mut() {
                                if !background && browser.error.is_none() {
                                    browser.notice = Some(match action {
                                        "logout" => "Sesión de la fuente cerrada.".into(),
                                        "start" => "Autorización iniciada.".into(),
                                        _ => "Estado de cuenta actualizado.".into(),
                                    });
                                }
                            }
                        }
                    }
                    Err(error) => {
                        self.plugin_auth_poll_at = None;
                        if background {
                            if browser.busy.is_none() {
                                browser.error =
                                    Some(format!("No se pudo refrescar la cuenta: {error}"));
                            }
                        } else {
                            browser.error =
                                Some(format!("No se pudo consultar la cuenta: {error}"));
                        }
                    }
                }
                self.redraw();
            }
            UserEvent::PluginBrowserTask {
                generation,
                plugin_id,
                kind,
                result,
                reload_library,
            } => {
                let current = self.ui.plugin_browser.as_ref().is_some_and(|browser| {
                    generation == self.plugin_browser_generation && browser.plugin_id == plugin_id
                });
                if reload_library {
                    self.start_library_load();
                }
                if !current {
                    self.redraw();
                    return;
                }
                if let Some(handle) = self.plugin_browser_thread.take() {
                    if handle.is_finished() {
                        let _ = handle.join();
                    }
                }
                let Some(browser) = self.ui.plugin_browser.as_mut() else {
                    return;
                };
                browser.busy = None;
                match result {
                    Ok(message) => {
                        browser.error = None;
                        browser.notice = Some(message);
                    }
                    Err(error) => {
                        browser.error = Some(format!("{kind}: {error}"));
                        browser.retry = None;
                    }
                }
                self.redraw();
            }
            UserEvent::PluginBrowserPlayed {
                generation,
                plugin_id,
                result,
            } => {
                let current = self.ui.plugin_browser.as_ref().is_some_and(|browser| {
                    generation == self.plugin_browser_generation && browser.plugin_id == plugin_id
                });
                if !current {
                    return;
                }
                if let Some(handle) = self.plugin_browser_thread.take() {
                    let _ = handle.join();
                }
                let succeeded = result.is_ok();
                if let Some(browser) = self.ui.plugin_browser.as_mut() {
                    browser.busy = None;
                    match result {
                        Ok(()) => {
                            browser.error = None;
                            browser.notice = Some("Reproducción remota iniciada.".into());
                        }
                        Err(error) => {
                            browser.error = Some(format!("No se pudo reproducir: {error}"));
                            browser.retry = None;
                        }
                    }
                }
                if succeeded {
                    self.player = self.core.snapshot();
                    self.sync_playback_state();
                    if let Some(track_id) = self.player.track_id {
                        self.request_lyrics(track_id, LyricsIntent::Playback, false);
                    }
                    self.next_frame = Instant::now();
                }
                self.redraw();
            }
            UserEvent::UpdateCheckFinished {
                generation,
                manual,
                result,
            } => {
                if generation != self.update_check_generation {
                    return;
                }
                if let Some(handle) = self.update_check_thread.take() {
                    let _ = handle.join();
                }
                self.ui.update_check_busy = false;
                if manual {
                    self.clear_settings_error();
                }
                match result {
                    Ok(info) => {
                        let (available_version, status) = update_check_summary(&info);
                        self.ui.update_check_error = None;
                        self.ui.update_available_version = available_version;
                        self.ui.update_check_status = Some(status);
                        if info.available {
                            let notes = info.release_notes.trim();
                            let release_url = info.release_url.trim();
                            self.ui.update_release_notes =
                                (!notes.is_empty()).then(|| notes.to_owned());
                            self.ui.update_release_url =
                                (!release_url.is_empty()).then(|| release_url.to_owned());
                        } else {
                            self.ui.update_release_notes = None;
                            self.ui.update_release_url = None;
                        }
                        if manual {
                            self.set_notice(if info.available {
                                format!(
                                    "Actualización disponible: {} (actual {}).",
                                    info.latest_version, info.current_version
                                )
                            } else {
                                format!("Ciacco está al día ({}).", info.current_version)
                            });
                        }
                    }
                    Err(error) => {
                        self.ui.update_available_version = None;
                        self.ui.update_release_notes = None;
                        self.ui.update_release_url = None;
                        self.ui.update_check_status = Some("No se pudo comprobar".into());
                        self.ui.update_check_error = Some(error.clone());
                        if manual {
                            self.set_settings_error(
                                format!("No se pudieron comprobar las actualizaciones: {error}"),
                                Some(126),
                            );
                        }
                    }
                }
                self.redraw();
            }
            UserEvent::SyncServerFinished {
                generation,
                enabled,
                manual,
                result,
            } => {
                if generation != self.sync_operation_generation {
                    return;
                }
                if let Some(handle) = self.sync_operation_thread.take() {
                    let _ = handle.join();
                }
                self.sync_info_poll_at = None;
                self.ui.sync_server_busy = None;
                if manual {
                    self.clear_settings_error();
                }
                match result {
                    Ok(info) if enabled && !info.running => {
                        self.ui.sync_server_info = None;
                        self.ui.sync_pairing_visible = false;
                        self.rollback_sync_enablement(
                            "El servidor LAN no quedó activo.".into(),
                            manual,
                        );
                    }
                    Ok(info) if !enabled && info.running => {
                        let message = String::from(
                            "El servidor LAN sigue activo después de intentar detenerlo.",
                        );
                        self.ui.sync_server_running = true;
                        self.ui.sync_server_status = Some(sync_server_summary(&info));
                        self.ui.sync_server_info = Some(info);
                        self.ui.sync_server_error = Some(message.clone());
                        if manual {
                            self.set_settings_error(message, Some(112));
                        }
                    }
                    Ok(info) => {
                        if self.settings.sync_enabled != enabled {
                            self.ui.settings_error_retry = Some(112);
                            self.apply_settings_patch(
                                SettingsPatch {
                                    sync_enabled: Some(enabled),
                                    ..Default::default()
                                },
                                ciacco_core::settings::SettingsCapabilities::default(),
                            );
                        }
                        if self.settings.sync_enabled != enabled {
                            let message = self.ui.settings_error.clone().unwrap_or_else(|| {
                                "No se pudo guardar el estado de sincronización LAN.".into()
                            });
                            self.ui.sync_server_running = info.running;
                            self.ui.sync_server_status =
                                info.running.then(|| sync_server_summary(&info));
                            self.ui.sync_server_error = Some(message);
                        } else {
                            self.ui.sync_server_running = info.running;
                            self.ui.sync_server_error = None;
                            self.ui.sync_server_status = Some(if info.running {
                                sync_server_summary(&info)
                            } else {
                                "Desactivada".into()
                            });
                            if manual {
                                self.set_notice(if enabled {
                                    "Servidor de sincronización LAN iniciado."
                                } else {
                                    "Servidor de sincronización LAN detenido."
                                });
                            }
                        }
                        self.ui.sync_server_info = info.running.then_some(info);
                        if !self.ui.sync_server_running {
                            self.ui.sync_pairing_visible = false;
                        }
                    }
                    Err(error) => {
                        let message = format!(
                            "No se pudo {} el servidor LAN: {error}",
                            if enabled { "iniciar" } else { "detener" }
                        );
                        if enabled {
                            self.ui.sync_server_info = None;
                            self.ui.sync_pairing_visible = false;
                            self.rollback_sync_enablement(message, manual);
                        } else {
                            self.ui.sync_server_error = Some(message.clone());
                            if manual {
                                self.set_settings_error(message, Some(112));
                            }
                        }
                    }
                }
                let layout = self.current_layout();
                self.refresh_scroll_limits(layout);
                self.redraw();
            }
            UserEvent::CoverReady {
                key,
                path,
                size,
                rgba,
                palette,
                effect_palettes,
            } => {
                let Some(id) = self.covers.get(&key).map(|state| state.id) else {
                    return;
                };
                if let Some(renderer) = self.renderer.as_mut() {
                    renderer.upload_texture(id, size, size, &rgba);
                }
                if let Some(state) = self.covers.get_mut(&key) {
                    state.loaded = true;
                    state.failed = false;
                    state.bytes = u64::from(size) * u64::from(size) * 4;
                }
                self.bump_visual();
                let palette_changed = self.palettes.insert(path.clone(), palette).is_none();
                let effect_palette_added = effect_palettes.is_some_and(|(dark, light)| {
                    self.effect_palettes
                        .insert(path.clone(), (dark, light))
                        .is_none()
                });
                let is_current = self.current_cover_path.as_deref() == Some(path.as_str());
                if is_current && effect_palette_added && self.settings.follow_album_cover_color {
                    // `prepare_effect` keys its cache on the track, not on the
                    // palette. Refresh as soon as the active artwork's sample
                    // arrives even when no audio tick happens (paused/stopped).
                    self.effect_dirty = true;
                }
                if palette_changed && is_current {
                    self.rebuild_theme();
                }
                self.redraw();
            }
            UserEvent::CoverFailed { key, error } => {
                if let Some(state) = self.covers.get_mut(&key) {
                    state.failed = true;
                    state.bytes = 0;
                }
                eprintln!("cover failed: {error}");
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self
            .smoke_deadline
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            event_loop.exit();
            return;
        }
        if !self.ui.lyrics_editor_open && self.lyrics_editor.is_some() {
            self.lyrics_editor = None;
            self.lyrics_editor_drag_anchor = None;
        }
        let now = Instant::now();
        let sync_info_wake = self.poll_sync_server_info(now);
        if self
            .notice
            .as_ref()
            .is_some_and(|(_, deadline)| now >= *deadline)
        {
            self.notice = None;
            self.redraw();
        }
        let notice_wake = self.notice.as_ref().map(|(_, deadline)| *deadline);
        let align_state = self.local_align_status.state.to_ascii_lowercase();
        let align_busy = self.local_align_preparing
            || align_state == "downloading"
            || align_state == "extracting";
        if align_busy && now >= self.last_local_align_poll + Duration::from_millis(350) {
            self.last_local_align_poll = now;
            self.refresh_local_align_status();
            self.redraw();
        }
        let align_wake = align_busy.then(|| now + Duration::from_millis(350));
        let (quiet_changed, quiet_wake) = {
            let layout = self.current_layout();
            self.update_now_rest(now, layout)
        };
        if quiet_changed {
            self.redraw();
        }
        let pending_plugin_auth = self.ui.plugin_browser.as_ref().is_some_and(|browser| {
            browser.tab == PluginBrowserTab::Account
                && browser.busy.is_none()
                && browser.auth.as_ref().is_some_and(plugin_auth_pending)
        });
        let plugin_auth_wake = if pending_plugin_auth && !self.ui_suspended() {
            let wake = match self.plugin_auth_poll_at {
                Some(deadline) if now >= deadline => {
                    let running = self
                        .plugin_auth_poll_thread
                        .as_ref()
                        .is_some_and(|handle| !handle.is_finished());
                    if running {
                        now + Duration::from_millis(250)
                    } else {
                        self.start_plugin_auth_action("status", true);
                        if self.plugin_auth_poll_thread.is_some() {
                            let next = now + Duration::from_secs(2);
                            self.plugin_auth_poll_at = Some(next);
                            next
                        } else {
                            self.plugin_auth_poll_at = None;
                            self.ui
                                .plugin_browser
                                .as_ref()
                                .and_then(|browser| browser.error.as_ref())
                                .map(|_| now + Duration::from_secs(30))
                                .unwrap_or(now + Duration::from_secs(2))
                        }
                    }
                }
                Some(deadline) => deadline,
                None => {
                    let deadline = now + Duration::from_secs(2);
                    self.plugin_auth_poll_at = Some(deadline);
                    deadline
                }
            };
            Some(wake)
        } else {
            self.plugin_auth_poll_at = None;
            None
        };
        let suspended = self.ui_suspended();
        if !suspended
            && self
                .plugin_download_poll_at
                .is_some_and(|deadline| now >= deadline)
        {
            self.poll_plugin_browser_download(now);
            self.redraw();
        }
        let plugin_download_wake = if suspended {
            None
        } else {
            self.plugin_download_poll_at
        };
        if let Some(period) = self.animation_period() {
            if now >= self.next_frame {
                self.redraw();
                self.next_frame = now + period;
            }
            event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_frame));
        } else if let Some(wake) = quiet_wake
            .into_iter()
            .chain(notice_wake)
            .chain(align_wake)
            .chain(plugin_auth_wake)
            .chain(plugin_download_wake)
            .chain(sync_info_wake)
            .min()
        {
            event_loop.set_control_flow(ControlFlow::WaitUntil(wake));
        } else {
            event_loop.set_control_flow(ControlFlow::Wait);
        }
    }
}

impl App {
    fn rollback_sync_enablement(&mut self, message: String, manual: bool) {
        if self.settings.sync_enabled {
            self.apply_settings_patch(
                SettingsPatch {
                    sync_enabled: Some(false),
                    ..Default::default()
                },
                ciacco_core::settings::SettingsCapabilities::default(),
            );
        }
        self.ui.sync_server_running = false;
        self.ui.sync_server_info = None;
        self.ui.sync_pairing_visible = false;
        self.ui.sync_port_focused = false;
        self.ui.sync_port_draft = self.settings.sync_port.to_string();
        self.sync_info_poll_at = None;
        self.ui.sync_server_status = Some("Desactivada tras un error".into());
        self.ui.sync_server_error = Some(message.clone());
        if manual {
            self.set_settings_error(message, Some(112));
        }
    }
}

const SHELL_ANIMATION_INTERVAL_MS: u64 = 16;
const IMMERSIVE_ANIMATION_INTERVAL_MS: u64 = 22;
const QUIET_ANIMATION_INTERVAL_MS: u64 = 250;
const SYNC_INFO_POLL_INTERVAL: Duration = Duration::from_secs(1);

fn sync_info_polling_needed(
    route: Route,
    settings_section: usize,
    suspended: bool,
    sync_busy: Option<bool>,
    settings_enabled: bool,
    server_running: bool,
    info_running: bool,
) -> bool {
    route == Route::Settings
        && settings_section == 4
        && !suspended
        && sync_busy.is_none()
        && (settings_enabled || server_running || info_running)
}

/// Frames are requested on demand at the cadence each visible animation
/// consumes: monitor-rate frames for fades and drags, 60 Hz for
/// the dock wave, 45 Hz for the immersive overlay, and Sinestesia's own tick
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PlaylistActivation {
    Submit,
    Close,
}

fn playlist_enter_activation(
    kind: &PlaylistDialogKind,
    focus: PlaylistDialogFocus,
) -> PlaylistActivation {
    match focus {
        PlaylistDialogFocus::Cancel => PlaylistActivation::Close,
        PlaylistDialogFocus::Submit => PlaylistActivation::Submit,
        PlaylistDialogFocus::Field if kind.has_field() => PlaylistActivation::Submit,
        PlaylistDialogFocus::Field => PlaylistActivation::Close,
    }
}

fn sanitize_playlist_name_input(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    let mut last_was_space = false;
    while let Some(ch) = chars.next() {
        let mapped = match ch {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                ' '
            }
            '\n' | '\t' => ' ',
            ch if ch.is_control() => continue,
            ch => ch,
        };
        if mapped == ' ' {
            if last_was_space {
                continue;
            }
            last_was_space = true;
        } else {
            last_was_space = false;
        }
        output.push(mapped);
    }
    output
}

fn bounded_playlist_addition(editor: &LyricsEditor, input: &str) -> String {
    let current_chars = editor.text().chars().count();
    let selected_chars = editor
        .selected_text()
        .map_or(0, |value| value.chars().count());
    let remaining = MAX_SEARCH_CHARS.saturating_sub(current_chars.saturating_sub(selected_chars));
    sanitize_playlist_name_input(input)
        .chars()
        .take(remaining)
        .collect()
}

/// inside `prepare_effect` is never skipped. Input and state events still
/// request an immediate frame outside this cadence.
fn playlist_path_key(value: &str) -> String {
    ciacco_core::library::playlist_path_key(value)
}

fn setting_retry_id(action: settings::SettingAction) -> Option<usize> {
    use settings::SettingAction as Action;
    match action {
        Action::ToggleTheme => Some(0),
        Action::ToggleReducedMotion => Some(1),
        Action::ToggleGapless => Some(2),
        Action::ToggleInfiniteQueue => Some(3),
        Action::ToggleEqualizer => Some(4),
        Action::ToggleInternet => Some(5),
        Action::ToggleLiteMode => Some(100),
        Action::CycleCrossfade => Some(102),
        Action::ToggleAutoAnalyze => Some(103),
        Action::CycleVolume => Some(104),
        Action::CycleOutputDevice => Some(105),
        Action::ToggleAmbient => Some(106),
        Action::CycleReplayGain => Some(107),
        Action::CycleBassBand => Some(109),
        Action::ToggleMultiband => Some(110),
        Action::ToggleOnlineLyrics => Some(111),
        Action::ToggleSync => Some(112),
        Action::ToggleAutoCheckUpdates => Some(113),
        Action::ToggleSaveLyrics => Some(118),
        Action::ToggleLocalLyricsRepair => Some(119),
        Action::ToggleKaraokeHeuristic => Some(120),
        Action::AddLibraryFolder => Some(121),
        Action::ToggleLibraryScan => Some(122),
        Action::CycleWhisperModel => Some(123),
        Action::ToggleLocalAlignRuntime => Some(124),
        Action::CycleSyncPlan => Some(125),
        Action::CheckUpdatesNow => Some(126),
        Action::OpenUpdateRelease => Some(127),
        Action::SyncPairingToggle => Some(130),
        Action::SyncAdvancedToggle => Some(131),
        Action::FocusSyncPort => Some(132),
        Action::ApplySyncPort => Some(133),
        Action::SetSyncProfile("original") => Some(134),
        Action::SetSyncProfile("compact192") => Some(135),
        Action::SetSyncProfile("compact256") => Some(136),
        Action::SyncCopyUrl => Some(137),
        Action::SyncCopyToken => Some(138),
        Action::SyncCopyWanUrl => Some(139),
        Action::SetTheme("dark") => Some(200),
        Action::SetTheme("light") => Some(201),
        Action::SetTheme(_) => Some(202),
        Action::JumpMotion => Some(260),
        Action::JumpTheme => Some(261),
        Action::ToggleCustomColors => Some(270),
        Action::FocusAccentHex => Some(271),
        Action::ApplyAccentHex => Some(272),
        Action::FocusFallbackHex => Some(273),
        Action::ApplyFallbackHex => Some(274),
        _ => None,
    }
}

fn reveal_folder_in_explorer(path: &str) -> Result<(), String> {
    let path = path.trim();
    if path.is_empty() {
        return Err("la ruta está vacía".into());
    }
    let metadata =
        std::fs::metadata(path).map_err(|error| format!("ruta no accesible: {error}"))?;
    if !metadata.is_dir() {
        return Err("la ruta no corresponde a una carpeta".into());
    }
    if std::env::var("CIACCO_UI_REVEAL").ok().as_deref() == Some("memory") {
        return Ok(());
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|error| format!("no se pudo abrir el explorador: {error}"))
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|error| format!("no se pudo abrir Finder: {error}"))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|error| format!("no se pudo abrir el gestor de archivos: {error}"))
    }
}

fn managed_playlist_control_for(control: ControlId) -> Option<collection::ManagedPlaylistControl> {
    use collection::ManagedPlaylistControl as Managed;
    match control {
        ControlId::PlaylistAddToggle => Some(Managed::AddToggle),
        ControlId::PlaylistAddClose => Some(Managed::AddClose),
        ControlId::PlaylistAddCandidate(index) => Some(Managed::AddCandidate(index)),
        ControlId::PlaylistRetry => Some(Managed::Retry),
        ControlId::PlaylistPlayTrack(index) => Some(Managed::PlayTrack(index)),
        ControlId::PlaylistRemoveTrack(index) => Some(Managed::RemoveTrack(index)),
        ControlId::PlaylistMoveTrackUp(index) => Some(Managed::MoveTrackUp(index)),
        ControlId::PlaylistMoveTrackDown(index) => Some(Managed::MoveTrackDown(index)),
        _ => None,
    }
}

fn lyrics_source_label(source: &str) -> String {
    match source.to_ascii_lowercase().as_str() {
        "manual" => "manual",
        "lrclib" => "LRCLIB",
        "plugin" => "plugin",
        "lrc" => "archivo .lrc",
        "embedded" => "letra incrustada",
        "none" => "sin fuente",
        other => other,
    }
    .to_owned()
}

fn lyrics_resolution_from(identity: LyricsTrackIdentity, lyrics: LyricsResult) -> LyricsResolution {
    if lyrics.is_synced && !lyrics.lines.is_empty() {
        LyricsResolution::Synced {
            identity,
            intent: LyricsIntent::Playback,
            lyrics,
        }
    } else {
        LyricsResolution::Plain {
            identity,
            intent: LyricsIntent::Playback,
            lyrics,
        }
    }
}

fn restore_lyrics_notice(
    restored: &ciacco_core::integrations::lyrics::RestoredLyricsVersion,
) -> String {
    use ciacco_core::integrations::lyrics::{
        RestoreLyricsSidecarAction, RestoreLyricsSidecarRelation, RestoreLyricsSidecarRequirement,
    };

    let source = lyrics_source_label(&restored.source);
    let mut text = match restored.replaced_source.as_deref() {
        Some(replaced) => format!(
            "Letra anterior restaurada en Ciacco (fuente {source}; reemplaza a {}).",
            lyrics_source_label(replaced)
        ),
        None => format!("Letra anterior restaurada en Ciacco (fuente {source})."),
    };
    let sidecar = &restored.sidecar;
    match sidecar.required {
        Some(RestoreLyricsSidecarRequirement::ConfirmOverwrite) => {
            text.push_str(
                " El .lrc difiere de ambas versiones y se conservó intacto; no se sobrescribe sin autorización.",
            );
        }
        Some(RestoreLyricsSidecarRequirement::EnableSidecarSaving) => {
            text.push_str(
                " El .lrc no se modificó porque «Guardar .lrc junto al audio» está desactivado.",
            );
        }
        Some(RestoreLyricsSidecarRequirement::ResolveSharedFile) => {
            text.push_str(" El .lrc es compartido por otra pista y no se modificó.");
        }
        Some(RestoreLyricsSidecarRequirement::FixUnreadableFile) => {
            text.push_str(" No se pudo leer el .lrc y no se modificó.");
        }
        None => match (sidecar.action, sidecar.relation) {
            (RestoreLyricsSidecarAction::Updated, RestoreLyricsSidecarRelation::MatchesActive) => {
                text.push_str(" Se actualizó el .lrc para reflejar la versión restaurada.");
            }
            (RestoreLyricsSidecarAction::Updated, RestoreLyricsSidecarRelation::Divergent) => {
                text.push_str(" Se reemplazó el .lrc divergente tras tu confirmación.");
            }
            (RestoreLyricsSidecarAction::Updated, _) => {
                text.push_str(" Se actualizó el .lrc.");
            }
            (_, RestoreLyricsSidecarRelation::MatchesRestored) => {
                text.push_str(" El .lrc existente ya coincidía.");
            }
            (_, RestoreLyricsSidecarRelation::Absent) => {
                text.push_str(" No hay .lrc junto al audio: solo cambió la biblioteca.");
            }
            (_, RestoreLyricsSidecarRelation::Divergent) => {
                text.push_str(" El .lrc difiere y no se sobrescribió.");
            }
            (_, RestoreLyricsSidecarRelation::Shared) => {
                text.push_str(" El .lrc es compartido por otra pista y no se modificó.");
            }
            (_, RestoreLyricsSidecarRelation::Unreadable) => {
                text.push_str(" No se pudo leer el .lrc y no se modificó.");
            }
            (_, RestoreLyricsSidecarRelation::NotApplicable) => {}
            _ => {}
        },
    }
    if let Some(backup) = sidecar.backup.as_deref() {
        let name = std::path::Path::new(backup)
            .file_name()
            .map(|value| value.to_string_lossy().into_owned())
            .unwrap_or_else(|| backup.to_owned());
        text.push_str(&format!(" Copia de seguridad: {name}."));
    }
    text
}

fn nonempty_or(value: String, fallback: String) -> String {
    if value.trim().is_empty() {
        fallback
    } else {
        value.trim().to_owned()
    }
}

fn push_unique_plugin_item(
    items: &mut Vec<PluginSearchItem>,
    seen: &mut std::collections::HashSet<(u8, String)>,
    item: PluginSearchItem,
) {
    if seen.insert(plugin_search_item_key(&item)) {
        items.push(item);
    }
}

#[allow(clippy::too_many_arguments)]
fn fetch_plugin_detail(
    core: &CiaccoCore,
    plugin_id: &str,
    kind: PluginDetailKind,
    remote_id: &str,
    radio_kind: &str,
    page: u32,
    append: bool,
    artist_tracks_available: bool,
    fallback_title: &str,
    fallback_subtitle: &str,
) -> Result<PluginDetailPayload, String> {
    use ciacco_core::plugins::PluginSearchItem as Item;
    let mut items = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut title = fallback_title.to_owned();
    let mut subtitle = fallback_subtitle.to_owned();
    let mut next_page = None;
    let mut partial = false;
    match kind {
        PluginDetailKind::Album => {
            let detail = core
                .plugin_album(plugin_id, remote_id)
                .map_err(|error| error.to_string())?;
            partial = detail.is_partial();
            title = nonempty_or(detail.album.title, fallback_title.to_owned());
            let mut meta = detail.album.artists.join(", ");
            if let Some(year) = detail.album.year {
                if !meta.is_empty() {
                    meta.push_str(" · ");
                }
                meta.push_str(&year.to_string());
            }
            if !meta.is_empty() {
                subtitle = meta;
            }
            for track in detail.tracks {
                push_unique_plugin_item(&mut items, &mut seen, Item::Track(track));
            }
        }
        PluginDetailKind::Playlist => {
            let detail = core
                .plugin_playlist(plugin_id, remote_id)
                .map_err(|error| error.to_string())?;
            title = nonempty_or(detail.playlist.title, fallback_title.to_owned());
            subtitle = detail
                .playlist
                .track_count
                .map(|count| format!("Lista remota · {count} pistas"))
                .unwrap_or_else(|| "Lista remota".into());
            partial = detail.incomplete;
            for track in detail.tracks {
                push_unique_plugin_item(&mut items, &mut seen, Item::Track(track));
            }
        }
        PluginDetailKind::Artist if append => {
            let tracks = core
                .plugin_artist_tracks(plugin_id, remote_id, page)
                .map_err(|error| error.to_string())?;
            next_page = tracks.next_page;
            partial = tracks.incomplete;
            for track in tracks.tracks {
                push_unique_plugin_item(&mut items, &mut seen, Item::Track(track));
            }
        }
        PluginDetailKind::Artist => {
            let detail = core
                .plugin_artist(plugin_id, remote_id)
                .map_err(|error| error.to_string())?;
            title = nonempty_or(detail.artist.name, fallback_title.to_owned());
            subtitle = detail
                .description
                .filter(|description| !description.trim().is_empty())
                .unwrap_or_else(|| "Artista remoto".into());
            for track in detail.tracks {
                push_unique_plugin_item(&mut items, &mut seen, Item::Track(track));
            }
            for album in detail.albums {
                push_unique_plugin_item(&mut items, &mut seen, Item::Album(album));
            }
            for playlist in detail.playlists {
                push_unique_plugin_item(&mut items, &mut seen, Item::Playlist(playlist));
            }
            for artist in detail.similar_artists {
                push_unique_plugin_item(&mut items, &mut seen, Item::Artist(artist));
            }
            if artist_tracks_available {
                next_page = Some(0);
            }
        }
        PluginDetailKind::Related => {
            let detail = core
                .plugin_related(plugin_id, remote_id)
                .map_err(|error| error.to_string())?;
            for track in detail.tracks {
                push_unique_plugin_item(&mut items, &mut seen, Item::Track(track));
            }
            for track in detail.other_versions {
                push_unique_plugin_item(&mut items, &mut seen, Item::Track(track));
            }
            for album in detail.albums {
                push_unique_plugin_item(&mut items, &mut seen, Item::Album(album));
            }
            for artist in detail.artists {
                push_unique_plugin_item(&mut items, &mut seen, Item::Artist(artist));
            }
            for playlist in detail.playlists {
                push_unique_plugin_item(&mut items, &mut seen, Item::Playlist(playlist));
            }
        }
        PluginDetailKind::Radio => {
            let detail = core
                .plugin_radio(plugin_id, radio_kind, remote_id, page)
                .map_err(|error| error.to_string())?;
            next_page = detail.next_page;
            for track in detail.tracks {
                push_unique_plugin_item(&mut items, &mut seen, Item::Track(track));
            }
        }
    }
    Ok(PluginDetailPayload {
        title,
        subtitle,
        items,
        next_page,
        partial,
    })
}

fn plugin_search_item_key(item: &PluginSearchItem) -> (u8, String) {
    match item {
        PluginSearchItem::Track(track) => (0, track.remote_id.clone()),
        PluginSearchItem::Album(album) => (1, album.remote_id.clone()),
        PluginSearchItem::Artist(artist) => (2, artist.remote_id.clone()),
        PluginSearchItem::Playlist(playlist) => (3, playlist.remote_id.clone()),
    }
}

fn plugin_auth_pending(auth: &PluginAuthStatus) -> bool {
    if auth.authenticated || auth.error.is_some() {
        return false;
    }
    let state = auth.state.trim().to_ascii_lowercase();
    if matches!(
        state.as_str(),
        "idle" | "connected" | "failed" | "expired" | "error"
    ) {
        return false;
    }
    matches!(
        state.as_str(),
        "pending" | "authorizing" | "waiting" | "polling"
    ) || auth
        .user_code
        .as_deref()
        .is_some_and(|code| !code.trim().is_empty())
}

fn plugin_browser_initial_tab(
    plugin: &ciacco_core::plugins::PluginInfo,
) -> Option<PluginBrowserTab> {
    let capabilities = &plugin.manifest.capabilities;
    if capabilities.contains(&ciacco_core::plugins::PluginCapability::Home) {
        Some(PluginBrowserTab::Home)
    } else if capabilities.contains(&ciacco_core::plugins::PluginCapability::Search) {
        Some(PluginBrowserTab::Search)
    } else if capabilities.contains(&ciacco_core::plugins::PluginCapability::Auth) {
        Some(PluginBrowserTab::Account)
    } else {
        None
    }
}

fn animation_wake_period(
    playing: bool,
    suspended: bool,
    now_playing_open: bool,
    transitioning: bool,
    dragging: bool,
    motion: bool,
    karaoke_visible: bool,
    refresh_hz: u32,
) -> Option<Duration> {
    if !playing || suspended {
        return None;
    }
    if transitioning || dragging {
        return Some(Duration::from_nanos(
            1_000_000_000 / u64::from(refresh_hz.clamp(30, 240)),
        ));
    }
    if karaoke_visible {
        return Some(Duration::from_millis(IMMERSIVE_ANIMATION_INTERVAL_MS));
    }
    if !motion {
        return Some(Duration::from_millis(QUIET_ANIMATION_INTERVAL_MS));
    }
    Some(Duration::from_millis(if now_playing_open {
        IMMERSIVE_ANIMATION_INTERVAL_MS
    } else {
        SHELL_ANIMATION_INTERVAL_MS
    }))
}

fn resolve_update_endpoint(override_value: Option<&str>) -> String {
    match override_value {
        Some(value) if !value.trim().is_empty() => value.to_owned(),
        _ => ciacco_core::update_check::DEFAULT_UPDATE_ENDPOINT.to_owned(),
    }
}

fn sync_server_summary(info: &SyncServerInfo) -> String {
    if !info.running {
        return "Desactivada".into();
    }
    let tracks = if info.track_count == 1 {
        "1 pista".to_owned()
    } else {
        format!("{} pistas", info.track_count)
    };
    format!("Activa · puerto {} · {tracks}", info.port)
}

fn update_check_summary(info: &UpdateInfo) -> (Option<String>, String) {
    if info.available {
        (
            Some(info.latest_version.clone()),
            format!(
                "Disponible {} · actual {} · instalación manual",
                info.latest_version, info.current_version
            ),
        )
    } else {
        (None, format!("Al día · {}", info.current_version))
    }
}

fn next_animation_deadline(
    now: Instant,
    period: Duration,
    effect_tick: Option<Instant>,
) -> Instant {
    let base = now + period;
    effect_tick.map_or(base, |tick| tick.min(base))
}

/// Shell chrome (back and the window buttons) and the Now Playing tab strip
/// do not pin the immersive chrome. QML's `chromeHeld` only listens to the
/// artwork, reactions, transport/seek/volume controls, open panels and drags.
fn focusable_control(control: ControlId) -> bool {
    !matches!(control, ControlId::QueueDismiss | ControlId::SleepDismiss)
}

fn control_holds_now_chrome(control: Option<ControlId>) -> bool {
    !matches!(
        control,
        None | Some(
            ControlId::NowTab(_)
                | ControlId::NowQueue
                | ControlId::NowBack
                | ControlId::WindowBack
                | ControlId::WindowMinimize
                | ControlId::WindowMaximize
                | ControlId::WindowClose
        )
    )
}

fn build_theme(
    settings: &AppSettings,
    accent: Option<Color>,
    system: Option<winit::window::Theme>,
) -> Theme {
    let light = settings.theme == "light"
        || (settings.theme == "system" && system == Some(winit::window::Theme::Light));
    let mut theme = Theme::for_mode(light);
    theme.motion = !settings.reduced_motion && !settings.lite_mode;
    if let Some(accent) = accent {
        theme.apply_accent(accent);
    }
    theme
}

fn empty_progress() -> PlaybackProgress {
    PlaybackProgress {
        is_playing: false,
        is_paused: false,
        track_id: None,
        position_ms: 0,
        duration_ms: 0,
        level: 0.0,
        level_low: 0.0,
        level_mid: 0.0,
        level_high: 0.0,
        stereo_pan: 0.0,
        kick_impulse: 0.0,
        meters: AudioMeters::default(),
    }
}

fn lyrics_policy_key(settings: &AppSettings) -> (bool, bool, bool) {
    (
        settings.internet_enabled,
        settings.download_lyrics_online,
        settings.save_lyrics_to_lrc,
    )
}

fn pick_folder_dialog(window: &Window) -> Result<Option<PathBuf>, String> {
    use windows::core::HRESULT;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{
        FileOpenDialog, IFileOpenDialog, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
    };
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    unsafe {
        let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let should_uninitialize = init.0 >= 0;
        let result = (|| -> Result<Option<PathBuf>, String> {
            let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL)
                .map_err(|error| error.to_string())?;
            let options = dialog.GetOptions().map_err(|error| error.to_string())?;
            dialog
                .SetOptions(options | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)
                .map_err(|error| error.to_string())?;
            let owner = window
                .window_handle()
                .ok()
                .and_then(|handle| match handle.as_raw() {
                    RawWindowHandle::Win32(handle) => {
                        Some(HWND(handle.hwnd.get() as *mut std::ffi::c_void))
                    }
                    _ => None,
                });
            match dialog.Show(owner) {
                Ok(()) => {
                    let item = dialog.GetResult().map_err(|error| error.to_string())?;
                    let name = item
                        .GetDisplayName(SIGDN_FILESYSPATH)
                        .map_err(|error| error.to_string())?;
                    let path = name.to_string().map_err(|error| error.to_string())?;
                    CoTaskMemFree(Some(name.0 as *const std::ffi::c_void));
                    Ok(Some(PathBuf::from(path)))
                }
                Err(error) if error.code() == HRESULT(0x800704C7u32 as i32) => Ok(None),
                Err(error) => Err(error.to_string()),
            }
        })();
        if should_uninitialize {
            CoUninitialize();
        }
        result
    }
}

fn pick_zip_dialog(window: &Window) -> Result<Option<PathBuf>, String> {
    use windows::core::{w, HRESULT};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{
        FileOpenDialog, IFileOpenDialog, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, SIGDN_FILESYSPATH,
    };
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    unsafe {
        let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let should_uninitialize = init.0 >= 0;
        let result = (|| -> Result<Option<PathBuf>, String> {
            let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL)
                .map_err(|error| error.to_string())?;
            let options = dialog.GetOptions().map_err(|error| error.to_string())?;
            dialog
                .SetOptions(options | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST)
                .map_err(|error| error.to_string())?;
            let filters = [COMDLG_FILTERSPEC {
                pszName: w!("Paquetes ZIP de plugin"),
                pszSpec: w!("*.zip"),
            }];
            dialog
                .SetFileTypes(&filters)
                .map_err(|error| error.to_string())?;
            let owner = window
                .window_handle()
                .ok()
                .and_then(|handle| match handle.as_raw() {
                    RawWindowHandle::Win32(handle) => {
                        Some(HWND(handle.hwnd.get() as *mut std::ffi::c_void))
                    }
                    _ => None,
                });
            match dialog.Show(owner) {
                Ok(()) => {
                    let item = dialog.GetResult().map_err(|error| error.to_string())?;
                    let name = item
                        .GetDisplayName(SIGDN_FILESYSPATH)
                        .map_err(|error| error.to_string())?;
                    let path = name.to_string().map_err(|error| error.to_string())?;
                    CoTaskMemFree(Some(name.0 as *const std::ffi::c_void));
                    Ok(Some(PathBuf::from(path)))
                }
                Err(error) if error.code() == HRESULT(0x800704C7u32 as i32) => Ok(None),
                Err(error) => Err(error.to_string()),
            }
        })();
        if should_uninitialize {
            CoUninitialize();
        }
        result
    }
}

fn plugin_registry_state_label(state: ciacco_core::plugins::RegistryState) -> &'static str {
    use ciacco_core::plugins::RegistryState;
    match state {
        RegistryState::Updated => "Actualizado",
        RegistryState::Cached => "En caché",
        RegistryState::Offline => "Sin conexión",
        RegistryState::Unavailable => "No disponible",
        RegistryState::Saved => "Guardado",
    }
}

fn plugin_registry_issue_label(issue: ciacco_core::plugins::RegistryIssue) -> &'static str {
    use ciacco_core::plugins::RegistryIssue;
    match issue {
        RegistryIssue::NotFound => "catálogo no encontrado (404)",
        RegistryIssue::RateLimited => "límite de peticiones alcanzado",
        RegistryIssue::Forbidden => "acceso denegado por el repositorio",
        RegistryIssue::Redirect => "redirección rechazada",
        RegistryIssue::Invalid => "respuesta de catálogo inválida",
        RegistryIssue::Network => "fallo de conexión",
    }
}

fn plugin_track_model(plugin_id: &str, track: &PluginTrack) -> Track {
    let title = if track.title.trim().is_empty() {
        track.remote_id.clone()
    } else {
        track.title.trim().to_owned()
    };
    let mut model = Track {
        id: 0,
        path: ciacco_core::plugins::format_plugin_uri(plugin_id, &track.remote_id),
        file_name: format!("{title}.{}", track.mime_type.as_deref().unwrap_or("audio")),
        title,
        artists: track.artists.clone(),
        album_title: track.album.clone(),
        duration_ms: track.duration_ms,
        bit_rate: track.bitrate.unwrap_or(0),
        mime_type: track.mime_type.clone().unwrap_or_default(),
        artwork_url: track.artwork_url.clone(),
        lossless: track.lossless.unwrap_or(false),
        ..Track::default()
    };
    if model.artists.is_empty() {
        model.artists.push("Fuente remota".into());
    }
    model
}

fn hash_plugin_search_items<H: std::hash::Hasher>(items: &[PluginSearchItem], hasher: &mut H) {
    use std::hash::Hash;
    items.len().hash(hasher);
    for item in items {
        match item {
            PluginSearchItem::Track(track) => (
                0u8,
                track.remote_id.as_str(),
                track.title.as_str(),
                track.duration_ms,
            )
                .hash(hasher),
            PluginSearchItem::Album(album) => (
                1u8,
                album.remote_id.as_str(),
                album.title.as_str(),
                album.track_count,
            )
                .hash(hasher),
            PluginSearchItem::Playlist(playlist) => (
                2u8,
                playlist.remote_id.as_str(),
                playlist.title.as_str(),
                playlist.track_count,
            )
                .hash(hasher),
            PluginSearchItem::Artist(artist) => (
                3u8,
                artist.remote_id.as_str(),
                artist.name.as_str(),
                artist.subscriber_count,
            )
                .hash(hasher),
        }
    }
}

fn is_safe_verification_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty()
        || trimmed != url
        || trimmed.len() > 2048
        || trimmed.contains('\\')
        || trimmed
            .chars()
            .any(|ch| ch.is_control() || ch.is_whitespace())
    {
        return false;
    }
    let (secure, rest) = if let Some(rest) = trimmed.strip_prefix("https://") {
        (true, rest)
    } else if let Some(rest) = trimmed.strip_prefix("http://") {
        (false, rest)
    } else {
        return false;
    };
    let authority_end = rest
        .find(|ch| matches!(ch, '/' | '?' | '#'))
        .unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    if authority.is_empty() || authority.contains('@') {
        return false;
    }
    let Some((host, port)) = split_url_authority(authority) else {
        return false;
    };
    if !valid_authority_port(port) {
        return false;
    }
    if secure {
        valid_secure_host(host)
    } else {
        matches!(host, "127.0.0.1" | "[::1]")
    }
}

fn split_url_authority(authority: &str) -> Option<(&str, Option<&str>)> {
    if authority.starts_with('[') {
        let close = authority.find(']')?;
        let host = &authority[..=close];
        let suffix = &authority[close + 1..];
        if suffix.is_empty() {
            return Some((host, None));
        }
        return suffix.strip_prefix(':').map(|port| (host, Some(port)));
    }
    match authority.rsplit_once(':') {
        Some((host, port)) if !host.contains(':') => Some((host, Some(port))),
        Some(_) => None,
        None => Some((authority, None)),
    }
}

fn valid_authority_port(port: Option<&str>) -> bool {
    port.map_or(true, |port| {
        !port.is_empty()
            && port.bytes().all(|byte| byte.is_ascii_digit())
            && port.parse::<u16>().is_ok_and(|number| number != 0)
    })
}

fn valid_secure_host(host: &str) -> bool {
    if let Some(inner) = host
        .strip_prefix('[')
        .and_then(|host| host.strip_suffix(']'))
    {
        return inner.contains(':')
            && !inner.is_empty()
            && inner
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit() || matches!(byte, b':' | b'.'));
    }
    if host.is_empty() || host.len() > 253 || host.starts_with('.') || host.ends_with('.') {
        return false;
    }
    host.split('.').all(|label| {
        !label.is_empty()
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    })
}

#[cfg(target_os = "windows")]
fn open_external_url(url: &str) -> Result<(), String> {
    use windows::core::{w, PCWSTR};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let url_wide: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(url_wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if (result.0 as isize) <= 32 {
        Err("ShellExecuteW rechazó la apertura".into())
    } else {
        Ok(())
    }
}

#[cfg(not(target_os = "windows"))]
fn open_external_url(_url: &str) -> Result<(), String> {
    Err("Abrir URL externa solo está implementado en Windows".into())
}

fn lyrics_worker(
    rx: mpsc::Receiver<LyricsJob>,
    core: Arc<CiaccoCore>,
    proxy: EventLoopProxy<UserEvent>,
) {
    while let Ok(mut job) = rx.recv() {
        while let Ok(newer) = rx.try_recv() {
            job = newer;
        }
        let resolution = if ciacco_core::plugins::parse_plugin_uri(&job.track.path).is_some() {
            resolve_remote_plugin_lyrics(&core, &job)
        } else {
            core.resolve_lyrics(&job.track, job.intent)
        };
        let _ = proxy.send_event(UserEvent::LyricsResolved {
            generation: job.generation,
            resolution,
        });
    }
}

fn resolved_lyrics_for(
    identity: LyricsTrackIdentity,
    intent: LyricsIntent,
    lyrics: LyricsResult,
) -> LyricsResolution {
    if lyrics.is_synced && !lyrics.lines.is_empty() {
        LyricsResolution::Synced {
            identity,
            intent,
            lyrics,
        }
    } else {
        LyricsResolution::Plain {
            identity,
            intent,
            lyrics,
        }
    }
}

fn plugin_lyrics_result(
    document: ciacco_core::plugins::PluginLyricDocument,
) -> Option<LyricsResult> {
    let synced = document.is_synced && !document.lines.is_empty();
    let text = if document.text.trim().is_empty() && synced {
        document
            .lines
            .iter()
            .map(|line| line.text.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        document.text.trim().to_string()
    };
    if text.is_empty()
        && (!synced
            || document
                .lines
                .iter()
                .all(|line| line.text.trim().is_empty()))
    {
        return None;
    }
    let mut result = LyricsResult {
        source: ciacco_core::models::LyricsSource::Plugin,
        text,
        is_synced: synced,
        lines: if synced { document.lines } else { Vec::new() },
        saved_lrc_path: None,
        has_word_timing: document.has_word_timing && synced,
        alignment_quality: None,
        created_lyrics: false,
        used_plan: None,
        raw_lrc: None,
    };
    if synced {
        result.raw_lrc = ciacco_core::integrations::lyrics::lyrics_result_to_lrc(&result);
    }
    Some(result)
}

fn resolve_remote_plugin_lyrics(core: &CiaccoCore, job: &LyricsJob) -> LyricsResolution {
    use ciacco_core::integrations::lyrics::{load_remote_lyrics, LyricsPolicy};
    use ciacco_core::models::LyricsCandidate;

    let identity = LyricsTrackIdentity::from_track(&job.track);
    let Some((plugin_id, remote_id)) = ciacco_core::plugins::parse_plugin_uri(&job.track.path)
    else {
        return LyricsResolution::Failed {
            identity,
            intent: job.intent,
            message: "La identidad remota de la pista no es válida.".into(),
            preserved: None,
        };
    };
    let stored = load_remote_lyrics(&core.db, &job.track.path);
    if job.intent == LyricsIntent::LocalOnly {
        return match stored {
            Some(lyrics) => resolved_lyrics_for(identity, job.intent, lyrics),
            None => LyricsResolution::Empty {
                identity,
                intent: job.intent,
            },
        };
    }
    if job.intent == LyricsIntent::Playback {
        if let Some(lyrics) = stored.clone() {
            return resolved_lyrics_for(identity, job.intent, lyrics);
        }
    }
    let settings = core.settings.get();
    let policy = LyricsPolicy::from_settings(&settings, settings.internet_enabled);
    if !policy.network_allowed() {
        let reason = if !policy.download_lyrics_online {
            LyricsRestriction::NetworkPreferenceDisabled
        } else {
            LyricsRestriction::InternetPermissionDenied
        };
        return LyricsResolution::Restricted {
            identity,
            intent: job.intent,
            reason,
            preserved: stored,
        };
    }
    let fetched = match core.plugins.get_lyrics(plugin_id, remote_id) {
        Ok(document) => plugin_lyrics_result(document),
        Err(error) => {
            let raw = error.to_string();
            return match classify_plugin_lyrics_failure(&raw) {
                PluginLyricsFailure::Restricted(reason) => LyricsResolution::Restricted {
                    identity,
                    intent: job.intent,
                    reason,
                    preserved: stored,
                },
                PluginLyricsFailure::Message(message) => LyricsResolution::Failed {
                    identity,
                    intent: job.intent,
                    message,
                    preserved: stored,
                },
            };
        }
    };
    if job.intent == LyricsIntent::Compare {
        let mut candidates = Vec::new();
        if let Some(lyrics) = stored {
            candidates.push(LyricsCandidate {
                title: job.track.title.clone(),
                artist: identity.artist.clone(),
                album: job.track.album_title.clone(),
                duration_ms: identity.duration_ms,
                lrc: lyrics
                    .raw_lrc
                    .clone()
                    .or_else(|| ciacco_core::integrations::lyrics::lyrics_result_to_lrc(&lyrics)),
                lyrics,
            });
        }
        if let Some(lyrics) = fetched {
            candidates.push(LyricsCandidate {
                title: job.track.title.clone(),
                artist: identity.artist.clone(),
                album: job.track.album_title.clone(),
                duration_ms: identity.duration_ms,
                lrc: lyrics
                    .raw_lrc
                    .clone()
                    .or_else(|| ciacco_core::integrations::lyrics::lyrics_result_to_lrc(&lyrics)),
                lyrics,
            });
        }
        if candidates.is_empty() {
            return LyricsResolution::Empty {
                identity,
                intent: job.intent,
            };
        }
        return LyricsResolution::Comparison {
            identity,
            intent: job.intent,
            candidates,
        };
    }
    match fetched {
        Some(lyrics) => resolved_lyrics_for(identity, job.intent, lyrics),
        None => {
            if let Some(lyrics) = stored {
                LyricsResolution::Failed {
                    identity,
                    intent: job.intent,
                    message: "La fuente no devolvió letra para esta pista.".into(),
                    preserved: Some(lyrics),
                }
            } else {
                LyricsResolution::Empty {
                    identity,
                    intent: job.intent,
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PluginLyricsFailure {
    Restricted(LyricsRestriction),
    Message(String),
}

/// Turns the core's authorization/service errors into messages a listener can
/// act on, instead of showing the same generic failure for every cause.
fn classify_plugin_lyrics_failure(error: &str) -> PluginLyricsFailure {
    let trimmed = error.trim();
    if trimmed.is_empty() {
        return PluginLyricsFailure::Message(
            "No se pudo obtener la letra de la fuente remota.".into(),
        );
    }
    let lower = trimmed.to_lowercase();
    let has = |needles: &[&str]| needles.iter().any(|needle| lower.contains(needle));
    if has(&[
        "internet desactivado",
        "acceso a internet",
        "internet permission",
    ]) {
        return PluginLyricsFailure::Restricted(LyricsRestriction::InternetPermissionDenied);
    }
    if has(&["is disabled", "está desactivado", "esta desactivado"]) {
        return PluginLyricsFailure::Message(
            "El plugin está desactivado. Actívalo en Fuentes y vuelve a intentarlo.".into(),
        );
    }
    if has(&[
        "must declare 'lyrics'",
        "must declare \"lyrics\"",
        "no declara la capacidad 'lyrics'",
    ]) {
        return PluginLyricsFailure::Message(
            "Este plugin no ofrece letras. Prueba otra fuente o genera la letra desde el audio."
                .into(),
        );
    }
    if has(&["se está iniciando", "se esta iniciando", "is starting"]) {
        return PluginLyricsFailure::Message(
            "El servicio del plugin se está iniciando. Reintenta en unos segundos.".into(),
        );
    }
    if has(&["aún no está instalado", "aun no esta instalado"]) {
        return PluginLyricsFailure::Message(
            "El servicio del plugin no está instalado. Conéctalo en Fuentes y vuelve a intentarlo."
                .into(),
        );
    }
    if has(&["se detuvo", "se ha detenido", "service failed"]) {
        return PluginLyricsFailure::Message(
            "El servicio del plugin se detuvo. Revisa Fuentes y vuelve a intentarlo.".into(),
        );
    }
    if has(&["no se pudo iniciar el servicio externo"]) {
        return PluginLyricsFailure::Message(
            "No se pudo iniciar el servicio del plugin. Revisa Fuentes y vuelve a intentarlo."
                .into(),
        );
    }
    if has(&["is not installed", "no está instalado", "no esta instalado"]) {
        return PluginLyricsFailure::Message(
            "El plugin no está instalado. Instálalo desde Fuentes y vuelve a intentarlo.".into(),
        );
    }
    PluginLyricsFailure::Message(trimmed.to_owned())
}

fn cover_worker(rx: mpsc::Receiver<CoverRequest>, proxy: EventLoopProxy<UserEvent>) {
    let mut palette_cache: HashMap<String, Option<AccentPalette>> = HashMap::new();
    for request in rx {
        let result = (|| -> Result<CoverWorkerPayload, String> {
            let decoded =
                image::open(&request.path).map_err(|error| format!("abrir portada: {error}"))?;
            let palette = palette_cache
                .entry(request.path.clone())
                .or_insert_with(|| {
                    ciacco_core::integrations::accent::extract_accent_palette_from_image(&decoded)
                })
                .clone();
            // `SynesthesiaField.qml` samples the artwork at 44 × 44 and feeds
            // those pixels to `Synesthesia.coverPalette`. Keep both light-mode
            // variants so a theme switch does not depend on re-reading a file.
            let sample =
                image::imageops::resize(&decoded, 44, 44, image::imageops::FilterType::Triangle);
            let effect_palettes = Some((
                Palette::from_cover_rgba(sample.as_raw(), false),
                Palette::from_cover_rgba(sample.as_raw(), true),
            ));
            let mut image = decoded.to_rgba8();
            if image.width() != request.size || image.height() != request.size {
                image = image::imageops::resize(
                    &image,
                    request.size,
                    request.size,
                    image::imageops::FilterType::Triangle,
                );
            }
            Ok((image.into_raw(), palette, effect_palettes))
        })();
        match result {
            Ok((rgba, palette, effect_palettes)) => {
                let _ = proxy.send_event(UserEvent::CoverReady {
                    key: request.key,
                    path: request.path,
                    size: request.size,
                    rgba,
                    palette,
                    effect_palettes,
                });
            }
            Err(error) => {
                let _ = proxy.send_event(UserEvent::CoverFailed {
                    key: request.key,
                    error,
                });
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LyricsEditorCloseAction {
    KeepEditing,
    WaitForAlignment,
    ConfirmDiscard,
    Close,
}

fn lyrics_editor_close_action(
    confirming: bool,
    aligning: bool,
    generated: bool,
    dirty: bool,
) -> LyricsEditorCloseAction {
    if confirming {
        LyricsEditorCloseAction::KeepEditing
    } else if aligning {
        LyricsEditorCloseAction::WaitForAlignment
    } else if generated || dirty {
        LyricsEditorCloseAction::ConfirmDiscard
    } else {
        LyricsEditorCloseAction::Close
    }
}

fn lyrics_editor_track_matches(editor_track: &(i64, String), track: &Track) -> bool {
    editor_track.0 == track.id && editor_track.1 == track.path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lyrics_editor_close_preserves_dirty_and_generated_drafts() {
        use LyricsEditorCloseAction::*;
        assert_eq!(
            lyrics_editor_close_action(false, false, false, false),
            Close
        );
        assert_eq!(
            lyrics_editor_close_action(false, false, false, true),
            ConfirmDiscard
        );
        assert_eq!(
            lyrics_editor_close_action(false, false, true, false),
            ConfirmDiscard
        );
        assert_eq!(
            lyrics_editor_close_action(true, false, true, true),
            KeepEditing
        );
        assert_eq!(
            lyrics_editor_close_action(false, true, false, true),
            WaitForAlignment
        );
    }

    #[test]
    fn lyrics_editor_identity_requires_same_id_and_path() {
        let track = Track {
            id: 7,
            path: "C:/Music/a.flac".into(),
            ..Track::default()
        };
        assert!(lyrics_editor_track_matches(
            &(7, "C:/Music/a.flac".into()),
            &track
        ));
        assert!(!lyrics_editor_track_matches(
            &(8, "C:/Music/a.flac".into()),
            &track
        ));
        assert!(!lyrics_editor_track_matches(
            &(7, "C:/Music/b.flac".into()),
            &track
        ));
        let remote = Track {
            id: 0,
            path: "plugin://qa/a".into(),
            ..Track::default()
        };
        assert!(lyrics_editor_track_matches(
            &(0, "plugin://qa/a".into()),
            &remote
        ));
        assert!(!lyrics_editor_track_matches(
            &(0, "plugin://qa/b".into()),
            &remote
        ));
    }

    #[test]
    fn plugin_lyrics_failures_map_to_actionable_messages() {
        use ciacco_core::integrations::lyrics::LyricsRestriction;
        assert_eq!(
            classify_plugin_lyrics_failure("Internet desactivado en Ciacco."),
            PluginLyricsFailure::Restricted(LyricsRestriction::InternetPermissionDenied)
        );
        for (raw, expected) in [
            ("Plugin 'demo' is disabled", "desactivado"),
            (
                "Plugin 'demo' must declare 'lyrics' in manifest.json capabilities",
                "no ofrece letras",
            ),
            (
                "El servicio externo se está iniciando. Inténtalo en unos segundos.",
                "se está iniciando",
            ),
            (
                "El servicio externo aún no está instalado. Pulsa Conectar en Fuentes.",
                "no está instalado",
            ),
            (
                "El servicio externo se detuvo. Pulsa Reintentar en Fuentes.",
                "se detuvo",
            ),
            (
                "No se pudo iniciar el servicio externo: boom",
                "No se pudo iniciar el servicio del plugin",
            ),
            (
                "Plugin 'demo' is not installed",
                "El plugin no está instalado",
            ),
        ] {
            match classify_plugin_lyrics_failure(raw) {
                PluginLyricsFailure::Message(message) => {
                    assert!(
                        message.contains(expected),
                        "{raw:?} -> {message:?} (expected {expected:?})"
                    );
                }
                other => panic!("{raw:?} classified as {other:?}"),
            }
        }
        assert_eq!(
            classify_plugin_lyrics_failure("  proveedor caído  "),
            PluginLyricsFailure::Message("proveedor caído".into())
        );
        assert!(matches!(
            classify_plugin_lyrics_failure("   "),
            PluginLyricsFailure::Message(message) if !message.is_empty()
        ));
    }

    #[test]
    fn now_rest_ignores_shell_chrome_but_keeps_player_controls_pinned() {
        for control in [
            None,
            Some(ControlId::WindowBack),
            Some(ControlId::WindowMinimize),
            Some(ControlId::WindowMaximize),
            Some(ControlId::WindowClose),
            Some(ControlId::NowTab(1)),
            Some(ControlId::NowQueue),
            Some(ControlId::NowBack),
        ] {
            assert!(!control_holds_now_chrome(control), "{control:?}");
        }
        for control in [
            ControlId::NowPlayPause,
            ControlId::NowHeart,
            ControlId::NowDislike,
            ControlId::NowSeek,
            ControlId::NowVolume,
            ControlId::NowMute,
            ControlId::NowShuffle,
            ControlId::NowPrevious,
            ControlId::NowNext,
            ControlId::NowRepeat,
            ControlId::DockSleep,
            ControlId::DockAmbient,
            ControlId::DockEqualizer,
        ] {
            assert!(control_holds_now_chrome(Some(control)), "{control:?}");
        }
    }

    #[test]
    fn explicit_theme_takes_precedence_over_system() {
        use winit::window::Theme::{Dark, Light};
        let mut settings = AppSettings {
            theme: "system".into(),
            ..AppSettings::default()
        };
        assert!(build_theme(&settings, None, Some(Light)).light);
        assert!(build_theme(&settings, None, Some(Dark)).dark);
        settings.theme = "dark".into();
        assert!(build_theme(&settings, None, Some(Light)).dark);
        settings.theme = "light".into();
        assert!(build_theme(&settings, None, Some(Dark)).light);
    }

    #[test]
    fn animation_wake_period_follows_visible_work_without_global_cap() {
        assert_eq!(
            animation_wake_period(false, false, false, false, false, true, false, 144),
            None
        );
        assert_eq!(
            animation_wake_period(true, true, false, false, false, true, false, 144),
            None
        );
        assert_eq!(
            animation_wake_period(true, false, false, true, false, true, false, 144),
            Some(Duration::from_nanos(1_000_000_000 / 144))
        );
        assert_eq!(
            animation_wake_period(true, false, true, false, true, true, false, 144),
            Some(Duration::from_nanos(1_000_000_000 / 144))
        );
        assert_eq!(
            animation_wake_period(true, false, false, false, false, true, false, 144),
            Some(Duration::from_millis(SHELL_ANIMATION_INTERVAL_MS))
        );
        assert_eq!(
            animation_wake_period(true, false, true, false, false, true, false, 144),
            Some(Duration::from_millis(IMMERSIVE_ANIMATION_INTERVAL_MS))
        );
        assert_eq!(
            animation_wake_period(true, false, true, false, false, false, false, 144),
            Some(Duration::from_millis(QUIET_ANIMATION_INTERVAL_MS))
        );
        assert_eq!(
            animation_wake_period(true, false, true, false, false, false, true, 144),
            Some(Duration::from_millis(IMMERSIVE_ANIMATION_INTERVAL_MS))
        );
        assert_eq!(
            animation_wake_period(false, false, true, false, false, false, true, 144),
            None
        );
        assert_eq!(
            animation_wake_period(true, true, true, false, false, true, true, 144),
            None
        );
        let now = Instant::now();
        let period = Duration::from_millis(16);
        let sooner = now + Duration::from_millis(10);
        let later = now + Duration::from_millis(30);
        assert_eq!(next_animation_deadline(now, period, Some(sooner)), sooner);
        assert_eq!(
            next_animation_deadline(now, period, Some(later)),
            now + period
        );
        assert_eq!(next_animation_deadline(now, period, None), now + period);
    }

    #[test]
    fn pending_auth_polls_without_relying_on_a_user_code() {
        let mut auth = PluginAuthStatus::default();
        assert!(!plugin_auth_pending(&auth));
        auth.state = "pending".into();
        assert!(plugin_auth_pending(&auth));
        auth.state = "waiting".into();
        auth.user_code = Some("ABCD-1234".into());
        assert!(plugin_auth_pending(&auth));
        auth.authenticated = true;
        assert!(!plugin_auth_pending(&auth));
        auth.authenticated = false;
        auth.error = Some("falló".into());
        assert!(!plugin_auth_pending(&auth));
        auth.error = None;
        auth.state = "idle".into();
        assert!(!plugin_auth_pending(&auth));
    }

    #[test]
    fn plugin_browser_chooses_the_first_real_capability() {
        let plugin = |capabilities: &[&str]| -> ciacco_core::plugins::PluginInfo {
            serde_json::from_value(serde_json::json!({
                "manifest": {
                    "id": "qa-source",
                    "name": "QA",
                    "version": "1.0.0",
                    "apiVersion": 1,
                    "capabilities": capabilities
                },
                "enabled": true,
                "config": {},
                "installedAt": 0
            }))
            .expect("plugin fixture")
        };
        assert_eq!(
            plugin_browser_initial_tab(&plugin(&["home", "search"])),
            Some(PluginBrowserTab::Home)
        );
        assert_eq!(
            plugin_browser_initial_tab(&plugin(&["search", "auth"])),
            Some(PluginBrowserTab::Search)
        );
        assert_eq!(
            plugin_browser_initial_tab(&plugin(&["auth"])),
            Some(PluginBrowserTab::Account)
        );
        assert_eq!(plugin_browser_initial_tab(&plugin(&[])), None);
    }

    #[test]
    fn verification_urls_allow_https_and_explicit_loopback_only() {
        for url in [
            "https://accounts.example.com/oauth/device?user_code=ABCD",
            "https://example.com:8443/verify#done",
            "https://[2001:db8::1]/verify",
            "http://127.0.0.1/verify",
            "http://127.0.0.1:48991/verify?code=1",
            "http://[::1]/verify",
            "http://[::1]:48991/verify",
        ] {
            assert!(is_safe_verification_url(url), "{url}");
        }
    }

    #[test]
    fn verification_urls_reject_userinfo_spoofing_and_invalid_ports() {
        for url in [
            "",
            "https://",
            "https:///verify",
            "https://example.com:",
            "https://example.com:abc/",
            "https://example.com:0/",
            "https://example.com:65536/",
            "https://user@example.com/",
            "https://example.com@evil.test/",
            "https://evil.test\\@example.com/",
            "https://-bad.example/",
            "https://example..com/",
            "http://example.com/verify",
            "http://127.0.0.1.evil.test/verify",
            "http://127.0.0.1:0/verify",
            "http://[::1]:99999/verify",
            "ftp://example.com/verify",
            "javascript:alert(1)",
            " https://example.com/verify",
            "https://example.com/verify ",
            "https://example.com/a b",
        ] {
            assert!(!is_safe_verification_url(url), "{url}");
        }
    }

    #[test]
    fn update_endpoint_override_never_falls_back_when_invalid() {
        assert_eq!(
            resolve_update_endpoint(None),
            ciacco_core::update_check::DEFAULT_UPDATE_ENDPOINT
        );
        assert_eq!(
            resolve_update_endpoint(Some("   ")),
            ciacco_core::update_check::DEFAULT_UPDATE_ENDPOINT
        );
        let invalid = " http://example.invalid/release";
        assert_eq!(resolve_update_endpoint(Some(invalid)), invalid);
        assert!(!ciacco_core::update_check::is_safe_update_endpoint(
            &resolve_update_endpoint(Some(invalid))
        ));
        let loopback = "http://127.0.0.1:48991/release.json";
        assert_eq!(resolve_update_endpoint(Some(loopback)), loopback);
        assert!(ciacco_core::update_check::is_safe_update_endpoint(
            &resolve_update_endpoint(Some(loopback))
        ));
    }

    #[test]
    fn sync_summary_never_exposes_pairing_secrets() {
        let info = SyncServerInfo {
            running: true,
            url: Some("http://192.168.1.20:4590/pair?token=SECRET".into()),
            token: Some("SECRET".into()),
            qr_svg: Some("<svg>SECRET</svg>".into()),
            port: 4590,
            track_count: 12,
            ..SyncServerInfo::default()
        };
        let summary = sync_server_summary(&info);
        assert!(summary.contains("4590"));
        assert!(summary.contains("12 pistas"));
        assert!(!summary.contains("SECRET"));
        assert!(!summary.contains("http"));
        assert!(!summary.contains("token"));
        assert_eq!(
            sync_server_summary(&SyncServerInfo::default()),
            "Desactivada"
        );
    }

    #[test]
    fn update_summary_distinguishes_available_and_current() {
        let available = UpdateInfo {
            available: true,
            current_version: "0.9.0".into(),
            latest_version: "1.0.0".into(),
            release_notes: String::new(),
            release_url: "https://example.invalid/release".into(),
            download_url: None,
            asset_name: None,
            asset_size: None,
            can_auto_install: false,
        };
        let (version, status) = update_check_summary(&available);
        assert_eq!(version.as_deref(), Some("1.0.0"));
        assert!(status.contains("Disponible 1.0.0"));
        assert!(status.contains("instalación manual"));

        let current = UpdateInfo {
            available: false,
            current_version: "1.0.0".into(),
            latest_version: "1.0.0".into(),
            release_notes: String::new(),
            release_url: "https://example.invalid/release".into(),
            download_url: None,
            asset_name: None,
            asset_size: None,
            can_auto_install: false,
        };
        let (version, status) = update_check_summary(&current);
        assert!(version.is_none());
        assert_eq!(status, "Al día · 1.0.0");
    }

    #[test]
    fn playlist_delete_enter_cancels_unless_delete_button_has_focus() {
        let delete = PlaylistDialogKind::Delete {
            path: "lista.m3u8".into(),
            name: "Lista".into(),
        };
        assert_eq!(
            playlist_enter_activation(&delete, delete.initial_focus()),
            PlaylistActivation::Close
        );
        assert_eq!(
            playlist_enter_activation(&delete, PlaylistDialogFocus::Submit),
            PlaylistActivation::Submit
        );
        assert_eq!(
            playlist_enter_activation(&delete, PlaylistDialogFocus::Field),
            PlaylistActivation::Close
        );
        let create = PlaylistDialogKind::Create;
        assert_eq!(
            playlist_enter_activation(&create, PlaylistDialogFocus::Field),
            PlaylistActivation::Submit
        );
        assert_eq!(
            playlist_enter_activation(&create, PlaylistDialogFocus::Cancel),
            PlaylistActivation::Close
        );
    }

    #[test]
    fn playlist_name_sanitizes_lines_and_respects_the_character_limit() {
        assert_eq!(
            sanitize_playlist_name_input("Rock\r\n\tfavorito\u{0007}"),
            "Rock favorito"
        );
        let mut editor = LyricsEditor::new("ñ".repeat(MAX_SEARCH_CHARS - 4));
        editor.set_selection(0, "ñ".len());
        let addition = bounded_playlist_addition(&editor, "ab\ncd");
        assert_eq!(addition, "ab cd");
        assert_eq!(addition.chars().count(), 5);
        let full = LyricsEditor::new("x".repeat(MAX_SEARCH_CHARS));
        assert!(bounded_playlist_addition(&full, "más").is_empty());
    }

    #[test]
    fn sync_status_polling_only_runs_while_network_settings_are_visible_and_active() {
        assert!(sync_info_polling_needed(
            Route::Settings,
            4,
            false,
            None,
            true,
            false,
            false,
        ));
        assert!(sync_info_polling_needed(
            Route::Settings,
            4,
            false,
            None,
            false,
            true,
            false,
        ));
        for (route, section, suspended, busy, settings, running, info_running) in [
            (Route::Home, 4, false, None, true, true, true),
            (Route::Settings, 3, false, None, true, true, true),
            (Route::Settings, 4, true, None, true, true, true),
            (Route::Settings, 4, false, Some(true), true, true, true),
            (Route::Settings, 4, false, None, false, false, false),
        ] {
            assert!(!sync_info_polling_needed(
                route,
                section,
                suspended,
                busy,
                settings,
                running,
                info_running,
            ));
        }
    }
}
