use std::collections::{HashMap, HashSet, VecDeque};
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
use ciacco_core::models::{
    AccentPalette, AppSettings, AudioMeters, BloomIntensity, LyricsLine, PlaybackProgress, Track,
};
use ciacco_core::CiaccoCore;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};
use winit::window::{CursorIcon, ResizeDirection, Window, WindowId};

use crate::gfx::{EffectKind, EffectUniforms, Renderer, MAX_ORBS};
use crate::layout::{Rect, ShellLayout, MIN_HEIGHT, MIN_WIDTH};
use crate::state::{LibraryData, Route, TrackRow, UiState};
use crate::synesthesia::{
    EffectFrame, EffectMode, MeterInput, OrbKind, Palette, Synesthesia, Tuning, VisualConfig,
};
use crate::theme::{parse_hex_color, Color, Theme};
use crate::views::{
    self, collection, home, now_playing, queue, search, settings, sidebar, ControlId, EffectLayer,
    ScrollState, ViewModel,
};

const COVER_BUDGET_BYTES: u64 = 32 * 1024 * 1024;
const EFFECT_INTERVAL_IMMERSIVE_MS: u64 = 22;
const EFFECT_INTERVAL_SHELL_MS: u64 = 33;
const MAX_SEARCH_CHARS: usize = 160;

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

enum UserEvent {
    Core(CoreEvent),
    LibraryLoaded {
        generation: u64,
        rows: Vec<TrackRow>,
        playlists: Vec<ciacco_core::models::Playlist>,
        error: Option<String>,
    },
    LyricsLoaded {
        track_id: i64,
        lines: Vec<LyricsLine>,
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

struct App {
    args: Args,
    core: Arc<CiaccoCore>,
    proxy: EventLoopProxy<UserEvent>,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    ui: UiState,
    library: LibraryData,
    loading: bool,
    library_generation: u64,
    library_thread: Option<JoinHandle<()>>,
    lyrics_thread: Option<JoinHandle<()>>,
    lyrics_track: Option<i64>,
    lyrics: Vec<LyricsLine>,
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
    hover: Option<ControlId>,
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
    effect_dirty: bool,
    dragging_seek: Option<Rect>,
    dragging_volume: Option<Rect>,
    volume_before_mute: f32,
    modifiers: ModifiersState,
    occluded: bool,
    refresh_hz: u32,
    next_frame: Instant,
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
        let player = core.snapshot();
        let progress = core
            .audio
            .get_progress()
            .unwrap_or_else(|_| empty_progress());
        let queue = core.player.queue();
        let settings = core.settings.get();
        let theme = build_theme(&settings, None, None);
        let volume_before_mute = if player.volume > 0.001 {
            player.volume
        } else {
            1.0
        };
        let now = Instant::now();
        let smoke_deadline = args
            .smoke_ms
            .map(|milliseconds| now + Duration::from_millis(milliseconds));
        Ok(Self {
            args,
            core,
            proxy,
            window: None,
            renderer: None,
            ui: UiState::default(),
            library: LibraryData::default(),
            loading: false,
            library_generation: 0,
            library_thread: None,
            lyrics_thread: None,
            lyrics_track: None,
            lyrics: Vec::new(),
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
            hover: None,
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
            effect_dirty: false,
            dragging_seek: None,
            dragging_volume: None,
            volume_before_mute,
            modifiers: ModifiersState::empty(),
            occluded: false,
            refresh_hz: 60,
            next_frame: now,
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
        self.effect_context = None;
        self.effect_dirty = true;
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

    fn start_library_load(&mut self) {
        self.loading = true;
        self.library_generation = self.library_generation.wrapping_add(1);
        let generation = self.library_generation;
        let core = Arc::clone(&self.core);
        let proxy = self.proxy.clone();
        let handle = thread::Builder::new()
            .name("ciacco-ui-library".into())
            .spawn(move || {
                let result =
                    (|| -> Result<(Vec<TrackRow>, Vec<ciacco_core::models::Playlist>), String> {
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
                        let playlists = core
                            .db
                            .get_playlists()
                            .map_err(|error| format!("get_playlists: {error}"))?;
                        Ok((rows, playlists))
                    })();
                match result {
                    Ok((rows, playlists)) => {
                        let _ = proxy.send_event(UserEvent::LibraryLoaded {
                            generation,
                            rows,
                            playlists,
                            error: None,
                        });
                    }
                    Err(error) => {
                        let _ = proxy.send_event(UserEvent::LibraryLoaded {
                            generation,
                            rows: Vec::new(),
                            playlists: Vec::new(),
                            error: Some(error),
                        });
                    }
                }
            });
        match handle {
            Ok(handle) => self.library_thread = Some(handle),
            Err(error) => {
                self.loading = false;
                eprintln!("no se pudo iniciar loader de biblioteca: {error}");
            }
        }
    }

    fn request_lyrics(&mut self, track_id: i64) {
        if self.lyrics_track == Some(track_id) {
            return;
        }
        let Some(row) = self
            .library
            .tracks
            .iter()
            .find(|row| row.track.id == track_id)
            .cloned()
        else {
            return;
        };
        self.lyrics_track = Some(track_id);
        self.lyrics.clear();
        let core = Arc::clone(&self.core);
        let proxy = self.proxy.clone();
        let handle = thread::Builder::new()
            .name("ciacco-ui-lyrics".into())
            .spawn(move || {
                let lines = core
                    .block_on(core.integrations.get_lyrics(
                        &row.track,
                        Some(&core.db),
                        false,
                        false,
                        false,
                    ))
                    .ok()
                    .and_then(Result::ok)
                    .map(|result| result.lines)
                    .unwrap_or_default();
                let _ = proxy.send_event(UserEvent::LyricsLoaded { track_id, lines });
            });
        if let Ok(handle) = handle {
            self.lyrics_thread = Some(handle);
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
                self.request_lyrics(track_id);
            }
        }
        self.player.playing = progress.is_playing;
        self.player.paused = progress.is_paused;
        self.player.position_ms = progress.position_ms;
        if progress.duration_ms > 0 {
            self.player.duration_ms = progress.duration_ms;
        }
        self.progress = progress;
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
            player: &self.player,
            queue: &self.queue,
            progress: &self.progress,
            settings: &self.settings,
            loading: self.loading,
            scroll: &self.scroll,
            hover: self.hover,
            now_tab: self.now_tab,
            now_quiet: self.quiet_progress,
            current_disliked: self.current_disliked,
            lyrics: &self.lyrics,
            current_cover_path: self.current_cover_path.as_deref(),
            effect,
            single_click_play: true,
            dpr: self
                .window
                .as_ref()
                .map(|window| window.scale_factor() as f32)
                .filter(|scale| scale.is_finite() && *scale > 0.0)
                .unwrap_or(1.0),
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
                    Route::Plugins => layout.stage.h,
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

    fn control_at(&self, x: f32, y: f32) -> Option<ControlId> {
        let layout = self.current_layout();
        let model = self.view_model(layout, None);
        views::hit_test(&model, x, y)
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
                    self.request_lyrics(track_id);
                }
                self.next_frame = Instant::now();
            }
            Err(error) => {
                eprintln!("player command: {error}");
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
                    self.request_lyrics(track_id);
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

    fn play_track_from_route(&mut self, library_index: usize) {
        let indices: Vec<usize> = if self.ui.search_open {
            self.library.search(&self.ui.search_query)
        } else {
            match self.ui.route {
                Route::Songs | Route::Favorites => {
                    collection::list_indices(&self.view_model(self.current_layout(), None))
                }
                Route::Albums => {
                    collection::selected_album_index(&self.view_model(self.current_layout(), None))
                        .and_then(|index| self.library.albums.get(index))
                        .map(|album| album.track_indices.clone())
                        .unwrap_or_default()
                }
                _ => (0..self.library.tracks.len()).collect(),
            }
        };
        if let Some(start) = indices.iter().position(|index| *index == library_index) {
            self.play_indices(&indices, start);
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
        let mut seen = HashSet::new();
        let mut paths = Vec::new();
        for item in self.core.player.queue() {
            if item.path.trim().is_empty() || !seen.insert(item.path.clone()) {
                continue;
            }
            if item.path != item.path.trim()
                || item.path.starts_with('#')
                || item.path.starts_with("plugin://")
                || item.path.contains(['\n', '\r', '\0'])
            {
                eprintln!("guardar cola: la cola contiene una ruta no representable");
                self.redraw();
                return;
            }
            paths.push(item.path);
        }
        if paths.is_empty() {
            self.redraw();
            return;
        }
        let requested = self.ui.queue_save_name.trim();
        let name = if requested.is_empty() {
            "Cola guardada"
        } else {
            requested
        };
        match self.core.db.create_custom_playlist(name, &paths, None) {
            Ok(_) => {
                self.ui.queue_save_open = false;
                self.ui.queue_save_name.clear();
            }
            Err(error) => eprintln!("create_custom_playlist: {error}"),
        }
        self.redraw();
    }

    /// `Vaciar` removes everything after the current song and leaves the
    /// playback snapshot and current item untouched.
    fn clear_queue_rest(&mut self) {
        match self.core.player.clear_queue_except_current() {
            Ok((snapshot, _removed)) => {
                self.player = snapshot;
                self.sync_playback_state();
                self.ui.queue_save_open = false;
                self.ui.queue_save_name.clear();
                self.scroll.queue = 0.0;
            }
            Err(error) => eprintln!("clear_queue_except_current: {error}"),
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

    fn apply_setting(&mut self, action: settings::SettingAction) {
        if matches!(
            action,
            settings::SettingAction::JumpMotion | settings::SettingAction::JumpTheme
        ) {
            let layout = self.current_layout();
            let to_motion = matches!(action, settings::SettingAction::JumpMotion);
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
            settings::SettingAction::ToggleCustomColors
                | settings::SettingAction::FocusAccentHex
                | settings::SettingAction::ApplyAccentHex
                | settings::SettingAction::FocusFallbackHex
                | settings::SettingAction::ApplyFallbackHex
        ) {
            self.apply_custom_colors_action(action);
            return;
        }
        let current = self.core.settings.get();
        let patch = match action {
            settings::SettingAction::SetTheme(mode) => SettingsPatch {
                theme: Some(mode.to_owned()),
                ..Default::default()
            },
            settings::SettingAction::SetAccent(_)
            | settings::SettingAction::SetFallback(_)
            | settings::SettingAction::ToggleAlbumColor
            | settings::SettingAction::ToggleLiteMode
            | settings::SettingAction::SetBloomStyle(_)
            | settings::SettingAction::SetBloomIntensity(_) => {
                // The patch API does not expose cover-follow or fallback. As in
                // desktop-ffi, start from fresh settings and persist via core.
                let mut next = current;
                match action {
                    settings::SettingAction::SetAccent(value) => {
                        next.accent_color = value.to_owned();
                        next.follow_album_cover_color = false;
                    }
                    settings::SettingAction::SetFallback(value) => {
                        next.fallback_accent_color = value.to_owned()
                    }
                    settings::SettingAction::SetBloomStyle(value) => {
                        next.bloom_style = value.to_owned()
                    }
                    settings::SettingAction::SetBloomIntensity(value) => {
                        next.bloom_intensity = match value {
                            "off" => ciacco_core::models::BloomIntensity::Off,
                            "subtle" => ciacco_core::models::BloomIntensity::Subtle,
                            _ => ciacco_core::models::BloomIntensity::Intense,
                        }
                    }
                    settings::SettingAction::ToggleLiteMode => next.lite_mode = !next.lite_mode,
                    _ => next.follow_album_cover_color = !next.follow_album_cover_color,
                }
                let result = self.core.settings.replace(next);
                self.finish_setting(result);
                return;
            }
            settings::SettingAction::ToggleTheme => SettingsPatch {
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
            settings::SettingAction::ToggleReducedMotion => SettingsPatch {
                reduced_motion: Some(!current.reduced_motion),
                ..SettingsPatch::default()
            },
            settings::SettingAction::ToggleGapless => SettingsPatch {
                gapless_playback: Some(!current.gapless_playback),
                ..SettingsPatch::default()
            },
            settings::SettingAction::ToggleInfiniteQueue => SettingsPatch {
                infinite_queue: Some(!current.infinite_queue),
                ..SettingsPatch::default()
            },
            settings::SettingAction::ToggleEqualizer => SettingsPatch {
                eq_enabled: Some(!current.equalizer.enabled),
                ..SettingsPatch::default()
            },
            settings::SettingAction::ToggleInternet => SettingsPatch {
                internet_enabled: Some(!current.internet_enabled),
                ..SettingsPatch::default()
            },
            settings::SettingAction::JumpMotion
            | settings::SettingAction::JumpTheme
            | settings::SettingAction::ToggleCustomColors
            | settings::SettingAction::FocusAccentHex
            | settings::SettingAction::ApplyAccentHex
            | settings::SettingAction::FocusFallbackHex
            | settings::SettingAction::ApplyFallbackHex => {
                unreachable!("handled before patching")
            }
        };
        self.finish_setting(self.core.patch_settings(patch));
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
            self.redraw();
            return;
        }
        let normalized = draft.to_ascii_lowercase();
        let mut next = self.core.settings.get();
        let unchanged = if backup {
            normalized.eq_ignore_ascii_case(&next.fallback_accent_color)
        } else {
            !next.follow_album_cover_color && normalized.eq_ignore_ascii_case(&next.accent_color)
        };
        if !unchanged {
            if backup {
                next.fallback_accent_color = normalized;
            } else {
                next.accent_color = normalized;
                next.follow_album_cover_color = false;
            }
            match self.core.settings.replace(next) {
                Ok(saved) => self.settings = saved,
                Err(error) => {
                    eprintln!("custom color setting: {error}");
                    return;
                }
            }
            self.rebuild_theme();
            self.effect_context = None;
            self.effect_dirty = true;
        }
        self.ui.settings_hex_accent = self.settings.accent_color.to_ascii_lowercase();
        self.ui.settings_hex_fallback = self.settings.fallback_accent_color.to_ascii_lowercase();
        self.ui.settings_hex_focus = None;
        self.ui.settings_hex_error = None;
        self.redraw();
    }

    fn finish_setting(&mut self, result: ciacco_core::CoreResult<AppSettings>) {
        match result {
            Ok(settings) => {
                self.settings = settings;
                self.rebuild_theme();
                self.effect_context = None;
                self.effect_dirty = true;
                self.redraw();
            }
            Err(error) => eprintln!("settings patch: {error}"),
        }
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
        match control {
            ControlId::WindowMinimize => window.set_minimized(true),
            ControlId::WindowMaximize => window.set_maximized(!window.is_maximized()),
            ControlId::WindowClose => {
                self.cleanup();
                std::process::exit(0);
            }
            ControlId::WindowBack => {
                self.search_focused = false;
                self.ui.escape();
                self.scroll.reset_stage();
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
                self.ui.navigate(route);
                self.search_focused = false;
                self.scroll.reset_stage();
            }
            ControlId::SidebarPinned(route) => {
                self.ui.navigate(route);
                self.search_focused = false;
                self.scroll.reset_stage();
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
                self.ui.sleep_anchor = Some((x.round() as i32, self.cursor.1.round() as i32));
            }
            ControlId::SleepDismiss => self.ui.sleep_anchor = None,
            ControlId::SleepChoice(index) => {
                self.ui.sleep_anchor = None;
                if let Some(&(mode, _)) = views::sleep::OPTIONS.get(index) {
                    self.dispatch(PlayerCommand::SetSleepTimer { mode });
                }
            }
            ControlId::DockAmbient => {
                let patch = SettingsPatch {
                    ambient_mode: Some(!self.settings.ambient_mode),
                    ..Default::default()
                };
                self.finish_setting(self.core.patch_settings(patch));
                self.player = self.core.snapshot();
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
                self.now_tab = 0;
            }
            ControlId::DockNowPlaying => {
                self.ui.open_now_playing();
                self.scroll.queue = 0.0;
            }
            ControlId::DockCover => {
                self.ui.open_now_playing();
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
            ControlId::QueueRow(index) => match self.core.player.play_queue_index(index) {
                Ok(snapshot) => {
                    self.player = snapshot;
                    self.sync_playback_state();
                    if let Some(track_id) = self.player.track_id {
                        self.request_lyrics(track_id);
                    }
                    self.next_frame = Instant::now();
                }
                Err(error) => eprintln!("play_queue_index: {error}"),
            },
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
                self.ui.navigate(Route::Songs);
                self.search_focused = false;
                self.scroll.reset_stage();
            }
            ControlId::HomeRecentTrack(index) => self.play_track_from_route(index),
            ControlId::HomeLibraryRoute(route) => {
                self.ui.navigate(route);
                self.search_focused = false;
                self.scroll.reset_stage();
            }
            ControlId::SettingsSearch => {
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
                self.ui.selected_album = Some(index);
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
            ControlId::CollectionArtist(index) => {
                if let Some(indices) = self
                    .library
                    .artists
                    .get(index)
                    .map(|artist| artist.track_indices.clone())
                {
                    self.play_indices(&indices, 0);
                }
            }
            ControlId::CollectionGenre(index) => {
                if let Some(indices) = self
                    .library
                    .genres
                    .get(index)
                    .map(|genre| genre.track_indices.clone())
                {
                    self.play_indices(&indices, 0);
                }
            }
            ControlId::CollectionFolder(index) => {
                if let Some(indices) = self
                    .library
                    .folders
                    .get(index)
                    .map(|folder| folder.track_indices.clone())
                {
                    self.play_indices(&indices, 0);
                }
            }
            ControlId::CollectionPlaylist(_) => {}
            ControlId::HomeOpenAlbum(index) => {
                self.ui.navigate(Route::Albums);
                self.ui.selected_album = Some(index);
                self.scroll.reset_stage();
            }
            ControlId::HomeOpenArtist(_) => {
                self.ui.navigate(Route::Artists);
                self.scroll.reset_stage();
            }
            ControlId::SettingsCategory(index) => {
                self.ui.close_custom_colors();
                self.ui.settings_query.clear();
                self.ui.settings_section = index.min(settings::CATEGORIES.len() - 1);
                self.scroll.reset_stage();
            }
            ControlId::SettingsToggle(id) => {
                if let Some(action) = settings::action_for(id) {
                    self.apply_setting(action);
                }
            }
        }
        self.redraw();
    }

    fn on_cursor_moved(&mut self, window: &Window, x: f32, y: f32) {
        self.cursor = (x, y);
        let hover = self.control_at(x, y);
        let changed = hover != self.hover;
        self.hover = hover;
        let icon = if self.resize_direction(x, y).is_some() {
            CursorIcon::Default
        } else if matches!(
            hover,
            Some(ControlId::SearchField)
                | Some(ControlId::SettingsToggle(271))
                | Some(ControlId::SettingsToggle(273))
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
        }
    }

    fn on_mouse_wheel(&mut self, delta: MouseScrollDelta) {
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

    fn on_keyboard(&mut self, window: &Window, event: &winit::event::KeyEvent) {
        if event.state != ElementState::Pressed {
            return;
        }
        if self.ui.sleep_anchor.is_some() {
            if event.physical_key == PhysicalKey::Code(KeyCode::Escape) {
                self.ui.sleep_anchor = None;
                self.redraw();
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
            self.search_focused = true;
            self.ui.open_search();
            self.scroll.reset_stage();
            self.redraw();
            return;
        }
        if self.search_focused {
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
                self.ui.escape();
                self.scroll.reset_stage();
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

    fn current_effect(&self) -> Option<(EffectKind, EffectMode, bool)> {
        if (self.ui.route == Route::Settings && !self.ui.search_open && !self.ui.now_playing_open)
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
        let Some((kind, mode, subtle)) = self.current_effect() else {
            self.effect_context = None;
            self.effect_dirty = false;
            return None;
        };
        let immersive = self.ui.now_playing_open;
        let playing = progress.is_playing && !progress.is_paused;
        let track_id = self.player.track_id.unwrap_or(-1);
        let key: EffectContext = (kind, immersive, playing, track_id, subtle, self.theme.light);
        let interval = Duration::from_millis(if immersive {
            EFFECT_INTERVAL_IMMERSIVE_MS
        } else {
            EFFECT_INTERVAL_SHELL_MS
        });
        let rect = layout.window();
        let palette = self.effect_palette();
        let syn = self.synesthesia.get_or_insert_with(Synesthesia::new);
        syn.set_palette(palette);
        syn.set_config(VisualConfig {
            light: self.theme.light,
            subtle,
            immersive,
            reduced: false,
            use_gpu: true,
        });
        syn.set_tuning(Tuning::default());
        syn.set_mode(mode);
        let input = Self::meter_input(progress);
        if self.effect_context != Some(key) {
            if playing {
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
                if syn.step(elapsed_ms, Some(&input), true, mode) {
                    self.effect_dirty = true;
                }
                let next = tick + interval;
                self.effect_next_tick = Some(if next <= now { now + interval } else { next });
            }
        }
        let (effect_width, effect_height) =
            kind.resolution(physical_width, physical_height, immersive);
        if self.effect_dirty
            || self.effect_rendered_size != Some((kind, effect_width, effect_height))
        {
            let frame = *syn.frame();
            let uniforms = Self::effect_uniforms(
                &frame,
                kind,
                rect,
                layout,
                immersive && self.now_tab == 0 && !self.lyrics.is_empty(),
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
                views::draw(&mut renderer, &model, &mut lookup);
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
                self.player = snapshot;
                self.sync_playback_state();
                if self.player.track_id != previous_track {
                    if let Some(track_id) = self.player.track_id {
                        self.request_lyrics(track_id);
                    } else {
                        self.lyrics.clear();
                        self.lyrics_track = None;
                    }
                }
                self.next_frame = Instant::now();
                self.redraw();
            }
            CoreEvent::SettingsChanged => {
                self.settings = self.core.settings.get();
                self.rebuild_theme();
                self.effect_context = None;
                self.effect_dirty = true;
                self.redraw();
            }
            CoreEvent::LibraryUpdated => {
                self.start_library_load();
                self.redraw();
            }
            CoreEvent::PlaybackWarning { title, .. } => {
                eprintln!("aviso de reproducción: {title}");
                self.redraw();
            }
            _ => {}
        }
    }

    fn cleanup(&mut self) {
        if self.cleaned {
            return;
        }
        self.cleaned = true;
        self.cover_tx = None;
        if let Some(handle) = self.cover_thread.take() {
            let _ = handle.join();
        }
        if let Some(handle) = self.library_thread.take() {
            let _ = handle.join();
        }
        if let Some(handle) = self.lyrics_thread.take() {
            let _ = handle.join();
        }
        self.renderer = None;
        self.window = None;
        self.core.shutdown();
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
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                if let Some(renderer) = self.renderer.as_mut() {
                    renderer.resize(size.width, size.height);
                }
                self.redraw();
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
                error,
            } => {
                if generation != self.library_generation {
                    return;
                }
                self.loading = false;
                if let Some(error) = error {
                    eprintln!("library load: {error}");
                } else {
                    self.library = LibraryData::from_library(rows, playlists);
                    self.ui.selected_album = None;
                    self.refresh_current_cover();
                    if let Some(track_id) = self.player.track_id {
                        self.lyrics_track = None;
                        self.request_lyrics(track_id);
                    }
                }
                self.redraw();
            }
            UserEvent::LyricsLoaded { track_id, lines } => {
                if self.player.track_id == Some(track_id) {
                    self.lyrics = lines;
                    self.redraw();
                }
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
        let now = Instant::now();
        let (quiet_changed, quiet_wake) = {
            let layout = self.current_layout();
            self.update_now_rest(now, layout)
        };
        if quiet_changed {
            self.redraw();
        }
        let playing = self.player.playing || self.progress.is_playing;
        if playing && !self.occluded {
            let period = Duration::from_nanos(1_000_000_000 / u64::from(self.refresh_hz));
            if now >= self.next_frame {
                self.redraw();
                self.next_frame = now + period;
            }
            event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_frame));
        } else if let Some(wake) = quiet_wake {
            event_loop.set_control_flow(ControlFlow::WaitUntil(wake));
        } else {
            event_loop.set_control_flow(ControlFlow::Wait);
        }
    }
}

/// Shell chrome (back and the window buttons) and the Now Playing tab strip
/// do not pin the immersive chrome. QML's `chromeHeld` only listens to the
/// artwork, reactions, transport/seek/volume controls, open panels and drags.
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
