use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use ciacco_core::contracts::{AppPaths, CoreBootConfig, CoreEvent, EventSink, PlayerCommand};
use ciacco_core::models::{LyricsLine, PlaybackProgress, Track};
use ciacco_core::CiaccoCore;
use serde::Serialize;
use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

use crate::effect_gpu::{EffectKind, EffectUniforms, MAX_ORBS};
use crate::render::{Align, Color, Renderer, Weight};
use crate::synesthesia::{
    EffectFrame, EffectMode, MeterInput, OrbKind, Palette, Synesthesia, Tuning, VisualConfig,
};
use crate::views::{self, HeavyView};

const BG: Color = Color::rgb(15, 13, 21);
const PANEL_SOFT: Color = Color::rgb(30, 24, 41);
const ACCENT: Color = Color::rgb(242, 194, 235);
const ACCENT_WARM: Color = Color::rgb(255, 207, 203);
const TEXT: Color = Color::rgb(248, 244, 253);
const MUTED: Color = Color::rgba(234, 224, 244, 158);
const MUTED_FAINT: Color = Color::rgba(234, 224, 244, 92);
const BACKDROP_ID: u64 = u64::MAX;

const IDLE_SECONDS: f64 = 4.0;
const SCROLL_SECONDS: f64 = 10.0;
const PLAY_SECONDS: f64 = 10.0;
const PAUSE_SECONDS: f64 = 4.0;
const THUMB_REFERENCE: f32 = 44.0;
const LARGE_REFERENCE: f32 = 300.0;
const IMMERSIVE_EFFECT_INTERVAL_MS: u64 = 22;
const SHELL_EFFECT_INTERVAL_MS: u64 = 33;
const VIEW_SECONDS: f64 = 3.0;
const RETENTION_10_SECONDS: f64 = 10.0;
const RETENTION_60_SECONDS: f64 = 60.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EffectChoice {
    Off,
    Bokeh,
    Lava,
    Rorschach,
}

impl EffectChoice {
    fn parse(value: &str) -> Result<Self, String> {
        match value {
            "off" => Ok(Self::Off),
            "bokeh" => Ok(Self::Bokeh),
            "lava" => Ok(Self::Lava),
            "rorschach" => Ok(Self::Rorschach),
            other => Err(format!(
                "--effect inválido: {other} (usa off, bokeh, lava o rorschach)"
            )),
        }
    }

    fn gpu_kind(self) -> Option<EffectKind> {
        match self {
            Self::Off => None,
            Self::Bokeh => Some(EffectKind::Bokeh),
            Self::Lava => Some(EffectKind::Lava),
            Self::Rorschach => Some(EffectKind::Rorschach),
        }
    }

    fn simulation_mode(self) -> Option<EffectMode> {
        match self {
            Self::Off => None,
            Self::Bokeh => Some(EffectMode::Bokeh),
            Self::Lava => Some(EffectMode::Lava),
            Self::Rorschach => Some(EffectMode::Rorschach),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EffectSync {
    Synced,
    Static,
}

impl EffectSync {
    fn parse(value: &str) -> Result<Self, String> {
        match value {
            "synced" => Ok(Self::Synced),
            "static" => Ok(Self::Static),
            other => Err(format!(
                "--effect-sync inválido: {other} (usa synced o static)"
            )),
        }
    }
}

struct Args {
    profile: PathBuf,
    out: PathBuf,
    bench: bool,
    no_audio: bool,
    width: u32,
    height: u32,
    borderless: bool,
    cache_budget_mib: u64,
    full_cover_cache: bool,
    fps: u32,
    effect: EffectChoice,
    effect_sync: EffectSync,
    meter_gain: f32,
    views_tour: bool,
}

impl Args {
    fn parse() -> Result<Self, String> {
        let mut args = std::env::args().skip(1);
        let mut profile = None;
        let mut out = None;
        let mut bench = false;
        let mut no_audio = false;
        let mut width = 1120_u32;
        let mut height = 700_u32;
        let mut borderless = false;
        let mut cache_budget_mib = 24_u64;
        let mut full_cover_cache = false;
        let mut fps = 60_u32;
        let mut effect = EffectChoice::Off;
        let mut effect_sync = EffectSync::Synced;
        let mut meter_gain = 1.0_f32;
        let mut views_tour = false;
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--profile" => {
                    profile = Some(PathBuf::from(
                        args.next().ok_or("--profile requiere una ruta")?,
                    ))
                }
                "--out" => out = Some(PathBuf::from(args.next().ok_or("--out requiere una ruta")?)),
                "--bench" => bench = true,
                "--no-audio" => no_audio = true,
                "--borderless" => borderless = true,
                "--full-cover-cache" => full_cover_cache = true,
                "--effect" => {
                    effect = EffectChoice::parse(&args.next().ok_or("--effect requiere un modo")?)?;
                }
                "--effect-sync" => {
                    effect_sync =
                        EffectSync::parse(&args.next().ok_or("--effect-sync requiere un modo")?)?;
                }
                "--meter-gain" => {
                    meter_gain = args
                        .next()
                        .ok_or("--meter-gain requiere un número")?
                        .parse()
                        .map_err(|_| "--meter-gain inválido")?;
                }
                "--views-tour" => views_tour = true,
                "--fps" => {
                    fps = args
                        .next()
                        .ok_or("--fps requiere un número")?
                        .parse()
                        .map_err(|_| "--fps inválido")?
                }
                "--width" => {
                    width = args
                        .next()
                        .ok_or("--width requiere un número")?
                        .parse()
                        .map_err(|_| "--width inválido")?
                }
                "--height" => {
                    height = args
                        .next()
                        .ok_or("--height requiere un número")?
                        .parse()
                        .map_err(|_| "--height inválido")?
                }
                "--cache-budget-mib" => {
                    cache_budget_mib = args
                        .next()
                        .ok_or("--cache-budget-mib requiere un número")?
                        .parse()
                        .map_err(|_| "--cache-budget-mib inválido")?
                }
                _ => return Err(format!("argumento desconocido: {arg}")),
            }
        }
        let profile = profile.ok_or("falta --profile <carpeta>")?;
        let out = out.unwrap_or_else(|| profile.join("rust-shell-out"));
        if width < 320 || height < 240 || width > 7680 || height > 4320 {
            return Err("dimensiones fuera de rango".into());
        }
        if !(1..=240).contains(&fps) {
            return Err("--fps debe estar entre 1 y 240".into());
        }
        if !meter_gain.is_finite() || !(0.01..=1000.0).contains(&meter_gain) {
            return Err("--meter-gain debe estar entre 0.01 y 1000".into());
        }
        if views_tour && !bench {
            return Err("--views-tour requiere --bench".into());
        }
        Ok(Self {
            profile,
            out,
            bench,
            no_audio,
            width,
            height,
            borderless,
            cache_budget_mib: cache_budget_mib.max(1),
            full_cover_cache,
            fps,
            effect,
            effect_sync,
            meter_gain,
            views_tour,
        })
    }
}

#[derive(Default)]
struct RecordingSink {
    emitted: AtomicU64,
}

impl EventSink for RecordingSink {
    fn emit(&self, _event: CoreEvent) {
        self.emitted.fetch_add(1, Ordering::Relaxed);
    }
}

struct TrackRow {
    track: Track,
    artist_label: String,
    artwork_path: Option<String>,
}

impl views::ViewRow for TrackRow {
    fn view_title(&self) -> &str {
        &self.track.title
    }

    fn view_artist_label(&self) -> &str {
        &self.artist_label
    }

    fn view_album(&self) -> &str {
        &self.track.album_title
    }

    fn view_duration_ms(&self) -> u64 {
        self.track.duration_ms
    }

    fn view_cover_path(&self) -> Option<&str> {
        self.artwork_path.as_deref()
    }
}

struct CoverState {
    id: u64,
    bytes: u64,
    loaded: bool,
    failed: bool,
}

type LoaderPayload = (Vec<TrackRow>, Vec<LyricsLine>, Vec<Vec<u8>>);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Loading,
    LibraryIdle,
    LibraryScroll,
    NowPlaying,
    Paused,
    ViewsTour,
    ViewsRetained10,
    ViewsRetained60,
    Interactive,
    Done,
}

impl Phase {
    fn as_str(self) -> &'static str {
        match self {
            Self::Loading => "loading",
            Self::LibraryIdle => "library-idle",
            Self::LibraryScroll => "library-scroll",
            Self::NowPlaying => "now-playing",
            Self::Paused => "paused",
            Self::ViewsTour => "views-tour",
            Self::ViewsRetained10 => "views-retained-10",
            Self::ViewsRetained60 => "views-retained-60",
            Self::Interactive => "interactive",
            Self::Done => "done",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Library,
    NowPlaying,
    Heavy(HeavyView),
}

impl View {
    fn as_str(self) -> &'static str {
        match self {
            Self::Library => "library",
            Self::NowPlaying => "now-playing",
            Self::Heavy(view) => view.as_str(),
        }
    }
}

enum UserEvent {
    LibraryReady {
        rows: Vec<TrackRow>,
        lyrics: Vec<LyricsLine>,
        load_ms: u128,
        full_covers: Vec<Vec<u8>>,
        error: Option<String>,
    },
    CoverReady {
        key: String,
        size: u32,
        rgba: Vec<u8>,
    },
    CoverFailed {
        key: String,
        error: String,
    },
}

struct CoverRequest {
    key: String,
    path: String,
    size: u32,
}

struct EffectPlan {
    kind: EffectKind,
    render: Option<(u32, u32, EffectUniforms)>,
}

#[derive(Clone, Copy)]
struct Metrics {
    width: f32,
    height: f32,
    scale: f32,
    ox: f32,
    oy: f32,
    sidebar_width: f32,
    main_x: f32,
    main_w: f32,
    list_y: f32,
    list_h: f32,
    row_h: f32,
}

impl Metrics {
    fn for_size(width: u32, height: u32) -> Self {
        let width = width as f32;
        let height = height as f32;
        let scale = (width / 1120.0).min(height / 700.0).max(0.1);
        let ox = (width - 1120.0 * scale) * 0.5;
        let oy = (height - 700.0 * scale) * 0.5;
        let sidebar_width = 220.0 * scale;
        let main_x = ox + 252.0 * scale;
        let main_w = 1120.0 * scale - 252.0 * scale - 36.0 * scale;
        let list_y = oy + 154.0 * scale;
        let list_h = 516.0 * scale;
        Self {
            width,
            height,
            scale,
            ox,
            oy,
            sidebar_width,
            main_x,
            main_w,
            list_y,
            list_h,
            row_h: 58.0 * scale,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Probe {
    phase: String,
    view: &'static str,
    elapsed_ms: u128,
    phase_elapsed_ms: u128,
    frames: u64,
    rows: usize,
    artists: usize,
    albums: usize,
    covers_requested: usize,
    covers_loaded: usize,
    covers_failed: usize,
    texture_count: usize,
    texture_bytes: usize,
    cache_budget_bytes: u64,
    playing: bool,
    paused: bool,
    position_ms: u64,
    duration_ms: u64,
    track_id: Option<i64>,
    audio_level: f32,
    audio_low: f32,
    audio_mid: f32,
    audio_high: f32,
    audio_kick: f32,
    audio_pan: f32,
    audio_transient: f32,
    audio_centroid: f32,
    lyrics_lines: usize,
    events: u64,
    library_load_ms: u128,
    last_draw_us: u64,
    scroll_y: f32,
    full_cover_bytes: usize,
    effect: &'static str,
    effect_sync: &'static str,
    meter_gain: f32,
    effect_state: &'static str,
    effect_updates: u64,
    effect_render_us_last: u64,
    effect_render_us_avg: u64,
    effect_render_us_max: u64,
    effect_orbs: usize,
    tour_index: usize,
    frame_p95_us: u64,
    frame_max_us: u64,
    frame_mean_us: u64,
    draw_p95_us: u64,
    error: Option<String>,
}

struct App {
    args: Args,
    core: Arc<CiaccoCore>,
    sink: Arc<RecordingSink>,
    proxy: EventLoopProxy<UserEvent>,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    rows: Vec<TrackRow>,
    lyrics: Vec<LyricsLine>,
    covers: HashMap<String, CoverState>,
    cover_tx: Option<Sender<CoverRequest>>,
    cover_thread: Option<JoinHandle<()>>,
    library_thread: Option<JoinHandle<()>>,
    loader_started: bool,
    full_cover_cache: Vec<Vec<u8>>,
    phase: Phase,
    view: View,
    started: Instant,
    phase_started: Instant,
    next_frame: Instant,
    frames: u64,
    last_draw_us: u64,
    frame_last: Option<Instant>,
    frame_intervals_us: VecDeque<u64>,
    draw_samples_us: VecDeque<u64>,
    frame_p95_us: u64,
    frame_max_us: u64,
    frame_mean_us: u64,
    draw_p95_us: u64,
    synesthesia: Option<Synesthesia>,
    effect_context: Option<(EffectChoice, bool, bool, i64)>,
    effect_rendered_size: Option<(EffectKind, u32, u32)>,
    effect_clock_base: Option<Instant>,
    effect_next_tick: Option<Instant>,
    effect_dirty: bool,
    effect_updates_phase: u64,
    effect_render_us_last: u64,
    effect_render_us_total: u128,
    effect_render_us_max: u64,
    effect_orbs: usize,
    scroll_y: f32,
    current_index: usize,
    tour_index: usize,
    library_load_ms: u128,
    error: Option<String>,
    cleaned: bool,
}

impl App {
    fn new(
        args: Args,
        core: Arc<CiaccoCore>,
        sink: Arc<RecordingSink>,
        proxy: EventLoopProxy<UserEvent>,
    ) -> Result<Self, String> {
        std::fs::create_dir_all(&args.out)
            .map_err(|err| format!("no se pudo crear --out: {err}"))?;
        let (tx, rx) = mpsc::channel::<CoverRequest>();
        let cover_proxy = proxy.clone();
        let cover_thread = thread::Builder::new()
            .name("rust-shell-covers".into())
            .spawn(move || cover_worker(rx, cover_proxy))
            .map_err(|err| format!("no se pudo iniciar worker de portadas: {err}"))?;
        let now = Instant::now();
        Ok(Self {
            args,
            core,
            sink,
            proxy,
            window: None,
            renderer: None,
            rows: Vec::new(),
            lyrics: Vec::new(),
            covers: HashMap::new(),
            cover_tx: Some(tx),
            cover_thread: Some(cover_thread),
            library_thread: None,
            loader_started: false,
            full_cover_cache: Vec::new(),
            phase: Phase::Loading,
            view: View::Library,
            started: now,
            phase_started: now,
            next_frame: now,
            frames: 0,
            last_draw_us: 0,
            frame_last: None,
            frame_intervals_us: VecDeque::with_capacity(4096),
            draw_samples_us: VecDeque::with_capacity(4096),
            frame_p95_us: 0,
            frame_max_us: 0,
            frame_mean_us: 0,
            draw_p95_us: 0,
            synesthesia: None,
            effect_context: None,
            effect_rendered_size: None,
            effect_clock_base: None,
            effect_next_tick: None,
            effect_dirty: false,
            effect_updates_phase: 0,
            effect_render_us_last: 0,
            effect_render_us_total: 0,
            effect_render_us_max: 0,
            effect_orbs: 0,
            scroll_y: 0.0,
            current_index: 0,
            tour_index: 0,
            library_load_ms: 0,
            error: None,
            cleaned: false,
        })
    }

    fn spawn_library_loader(&mut self) {
        if self.loader_started {
            return;
        }
        self.loader_started = true;
        let core = Arc::clone(&self.core);
        let proxy = self.proxy.clone();
        let full_cache = self.args.full_cover_cache;
        let handle = thread::Builder::new()
            .name("rust-shell-library".into())
            .spawn(move || {
                let begin = Instant::now();
                let result = (|| -> Result<LoaderPayload, String> {
                    let tracks = core
                        .db
                        .get_tracks(None)
                        .map_err(|err| format!("get_tracks: {err}"))?;
                    let rows: Vec<TrackRow> = tracks
                        .iter()
                        .cloned()
                        .map(|track| {
                            let artwork_path =
                                core.db.resolve_cover_art_path(track.artwork_id.as_deref());
                            let artist_label = track.artists.join(", ");
                            TrackRow {
                                track,
                                artist_label,
                                artwork_path,
                            }
                        })
                        .collect();
                    let lyrics = match rows.first() {
                        Some(row) => core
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
                            .unwrap_or_default(),
                        None => Vec::new(),
                    };
                    let mut raw_covers = Vec::new();
                    if full_cache {
                        let mut unique = HashSet::new();
                        for row in &rows {
                            if let Some(path) = &row.artwork_path {
                                if unique.insert(path.clone()) {
                                    if let Ok(image) = image::open(path) {
                                        raw_covers.push(image.to_rgba8().into_raw());
                                    }
                                }
                            }
                        }
                    }
                    Ok((rows, lyrics, raw_covers))
                })();
                let load_ms = begin.elapsed().as_millis();
                match result {
                    Ok((rows, lyrics, raw_covers)) => {
                        let _ = proxy.send_event(UserEvent::LibraryReady {
                            rows,
                            lyrics,
                            load_ms,
                            full_covers: raw_covers,
                            error: None,
                        });
                    }
                    Err(error) => {
                        let _ = proxy.send_event(UserEvent::LibraryReady {
                            rows: Vec::new(),
                            lyrics: Vec::new(),
                            load_ms,
                            full_covers: Vec::new(),
                            error: Some(error),
                        });
                    }
                }
            })
            .map_err(|err| format!("no se pudo iniciar loader: {err}"));
        match handle {
            Ok(handle) => self.library_thread = Some(handle),
            Err(error) => self.error = Some(error),
        }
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
        if hash == BACKDROP_ID || hash == 0 {
            hash ^= 0x9e37_79b9_7f4a_7c15;
        }
        hash
    }

    fn cache_bytes(&self) -> u64 {
        self.covers.values().map(|entry| entry.bytes).sum()
    }

    fn ensure_cover(&mut self, path: &str, size: u32) {
        let key = Self::cover_key(path, size);
        if self.covers.contains_key(&key) {
            return;
        }
        let bytes = u64::from(size) * u64::from(size) * 4;
        let budget = self.args.cache_budget_mib * 1024 * 1024;
        if self.cache_bytes() + bytes > budget {
            if let Some((oldest_key, _)) = self
                .covers
                .iter()
                .find(|(_, state)| state.loaded && state.bytes > 0)
                .map(|(key, state)| (key.clone(), state.bytes))
            {
                if let Some(state) = self.covers.remove(&oldest_key) {
                    if let Some(renderer) = self.renderer.as_mut() {
                        renderer.remove_texture(state.id);
                    }
                }
            } else {
                return;
            }
        }
        let id = Self::texture_id(&key);
        self.covers.insert(
            key.clone(),
            CoverState {
                id,
                bytes,
                loaded: false,
                failed: false,
            },
        );
        if let Some(tx) = &self.cover_tx {
            let _ = tx.send(CoverRequest {
                key,
                path: path.to_owned(),
                size,
            });
        }
    }

    fn dimensions(&self) -> (u32, u32) {
        let window = self.window.as_ref();
        window
            .map(|window| {
                let size = window.inner_size();
                (size.width.max(1), size.height.max(1))
            })
            .unwrap_or((self.args.width, self.args.height))
    }

    fn scroll_max(&self, metrics: Metrics) -> f32 {
        (self.rows.len() as f32 * metrics.row_h - metrics.list_h).max(0.0)
    }

    fn reset_timings(&mut self) {
        self.frame_last = None;
        self.frame_intervals_us.clear();
        self.draw_samples_us.clear();
        self.frame_p95_us = 0;
        self.frame_max_us = 0;
        self.frame_mean_us = 0;
        self.draw_p95_us = 0;
        self.effect_updates_phase = 0;
        self.effect_render_us_last = 0;
        self.effect_render_us_total = 0;
        self.effect_render_us_max = 0;
    }

    fn record_frame_timing(&mut self, now: Instant, draw_us: u64) {
        if let Some(previous) = self.frame_last.replace(now) {
            let interval_us = now.saturating_duration_since(previous).as_micros() as u64;
            if interval_us <= 500_000 {
                if self.frame_intervals_us.len() >= 4096 {
                    self.frame_intervals_us.pop_front();
                }
                self.frame_intervals_us.push_back(interval_us);
            }
        }
        if self.draw_samples_us.len() >= 4096 {
            self.draw_samples_us.pop_front();
        }
        self.draw_samples_us.push_back(draw_us);
        if self.frames <= 3 || self.frames.is_multiple_of(15) || self.phase == Phase::Paused {
            self.update_timing_percentiles();
        }
    }

    fn update_timing_percentiles(&mut self) {
        if !self.frame_intervals_us.is_empty() {
            let mut values: Vec<u64> = self.frame_intervals_us.iter().copied().collect();
            let sum: u128 = values.iter().map(|value| u128::from(*value)).sum();
            self.frame_mean_us = (sum / values.len() as u128) as u64;
            self.frame_max_us = values.iter().copied().max().unwrap_or(0);
            self.frame_p95_us = percentile95(&mut values);
        } else {
            self.frame_mean_us = 0;
            self.frame_max_us = 0;
            self.frame_p95_us = 0;
        }
        if !self.draw_samples_us.is_empty() {
            let mut values: Vec<u64> = self.draw_samples_us.iter().copied().collect();
            self.draw_p95_us = percentile95(&mut values);
        }
    }

    fn effect_state_label(&self, progress: Option<&PlaybackProgress>) -> &'static str {
        if self.args.effect == EffectChoice::Off {
            return "off";
        }
        if self.args.effect_sync == EffectSync::Static {
            return "static";
        }
        if progress.is_some_and(|value| value.is_playing && !value.is_paused) {
            "synced"
        } else {
            "ambient"
        }
    }

    fn scaled_meter(value: f32, gain: f32) -> f32 {
        (value.clamp(0.0, 1.0) * gain).clamp(0.0, 1.0)
    }

    fn probe_phase(&self) -> String {
        if self.phase == Phase::ViewsTour {
            format!("view-{}", self.view.as_str())
        } else {
            self.phase.as_str().to_owned()
        }
    }

    fn write_probe(&mut self) {
        let phase = self.probe_phase();
        let view = self.view;
        let frames = self.frames;
        let covers = &self.covers;
        let error = self.error.clone();
        let progress = self.core.audio.get_progress().ok();
        let (texture_count, texture_bytes) = self
            .renderer
            .as_ref()
            .map(|renderer| (renderer.texture_count(), renderer.texture_bytes()))
            .unwrap_or((0, 0));
        let artists: HashSet<&str> = self
            .rows
            .iter()
            .flat_map(|row| row.track.artists.iter().map(String::as_str))
            .collect();
        let albums: HashSet<&str> = self
            .rows
            .iter()
            .map(|row| row.track.album_key.as_str())
            .filter(|key| !key.is_empty())
            .collect();
        let effect_updates = self.effect_updates_phase;
        let effect_render_us_last = self.effect_render_us_last;
        let effect_render_us_avg = if effect_updates > 0 {
            (self.effect_render_us_total / u128::from(effect_updates)) as u64
        } else {
            0
        };
        let effect_render_us_max = self.effect_render_us_max;
        let effect_state = self.effect_state_label(progress.as_ref());
        let gain = self.args.meter_gain;
        let audio_level =
            Self::scaled_meter(progress.as_ref().map_or(0.0, |value| value.level), gain);
        let audio_low =
            Self::scaled_meter(progress.as_ref().map_or(0.0, |value| value.level_low), gain);
        let audio_mid =
            Self::scaled_meter(progress.as_ref().map_or(0.0, |value| value.level_mid), gain);
        let audio_high = Self::scaled_meter(
            progress.as_ref().map_or(0.0, |value| value.level_high),
            gain,
        );
        let audio_kick = Self::scaled_meter(
            progress.as_ref().map_or(0.0, |value| value.kick_impulse),
            gain,
        );
        let audio_transient = Self::scaled_meter(
            progress
                .as_ref()
                .map_or(0.0, |value| value.meters.transient_strength),
            gain,
        );
        let probe = Probe {
            phase,
            view: view.as_str(),
            elapsed_ms: self.started.elapsed().as_millis(),
            phase_elapsed_ms: self.phase_started.elapsed().as_millis(),
            frames,
            rows: self.rows.len(),
            artists: artists.len(),
            albums: albums.len(),
            covers_requested: covers.len(),
            covers_loaded: covers.values().filter(|state| state.loaded).count(),
            covers_failed: covers.values().filter(|state| state.failed).count(),
            texture_count,
            texture_bytes,
            cache_budget_bytes: self.args.cache_budget_mib * 1024 * 1024,
            playing: progress.as_ref().is_some_and(|value| value.is_playing),
            paused: progress.as_ref().is_some_and(|value| value.is_paused),
            position_ms: progress.as_ref().map_or(0, |value| value.position_ms),
            duration_ms: progress.as_ref().map_or(0, |value| value.duration_ms),
            track_id: progress.as_ref().and_then(|value| value.track_id),
            audio_level,
            audio_low,
            audio_mid,
            audio_high,
            audio_kick,
            audio_pan: progress.as_ref().map_or(0.0, |value| value.stereo_pan),
            audio_transient,
            audio_centroid: progress
                .as_ref()
                .map_or(0.0, |value| value.meters.spectral_centroid),
            lyrics_lines: self.lyrics.len(),
            events: self.sink.emitted.load(Ordering::Relaxed),
            library_load_ms: self.library_load_ms,
            last_draw_us: self.last_draw_us,
            scroll_y: self.scroll_y,
            full_cover_bytes: self.full_cover_cache.iter().map(Vec::len).sum(),
            effect: self
                .args
                .effect
                .gpu_kind()
                .map_or("off", EffectKind::as_str),
            effect_sync: match self.args.effect_sync {
                EffectSync::Synced => "synced",
                EffectSync::Static => "static",
            },
            meter_gain: gain,
            effect_state,
            effect_updates,
            effect_render_us_last,
            effect_render_us_avg,
            effect_render_us_max,
            effect_orbs: self.effect_orbs,
            tour_index: self.tour_index,
            frame_p95_us: self.frame_p95_us,
            frame_max_us: self.frame_max_us,
            frame_mean_us: self.frame_mean_us,
            draw_p95_us: self.draw_p95_us,
            error,
        };
        if let Ok(json) = serde_json::to_vec(&probe) {
            let path = self.args.out.join("probe.json");
            let _ = std::fs::write(path, json);
        }
    }

    fn enter_phase(&mut self, phase: Phase) {
        self.phase = phase;
        self.phase_started = Instant::now();
        self.next_frame = self.phase_started;
        self.reset_timings();
        self.write_probe();
    }

    fn start_playback(&mut self) {
        if self.rows.is_empty() {
            self.error = Some("no hay pistas para reproducir".into());
            return;
        }
        let tracks: Vec<Track> = self.rows.iter().map(|row| row.track.clone()).collect();
        match self.core.player.play_queue(tracks, 0) {
            Ok(_) => {
                self.current_index = 0;
                self.view = View::NowPlaying;
            }
            Err(error) => {
                self.error = Some(format!("play_queue: {error}"));
                eprintln!("play_queue failed: {error}");
            }
        }
    }

    fn transition_library_to_scroll(&mut self) {
        self.view = View::Library;
        self.scroll_y = 0.0;
        self.enter_phase(Phase::LibraryScroll);
    }

    fn transition_scroll_to_playing(&mut self) {
        self.start_playback();
        self.enter_phase(Phase::NowPlaying);
    }

    fn transition_playing_to_paused(&mut self) {
        if let Err(error) = self.core.dispatch(PlayerCommand::Pause) {
            self.error = Some(format!("pause: {error}"));
        }
        self.view = View::NowPlaying;
        self.enter_phase(Phase::Paused);
    }

    fn finish_bench(&mut self, event_loop: &ActiveEventLoop) {
        self.enter_phase(Phase::Done);
        event_loop.exit();
    }

    fn viewport_rows(&self, metrics: Metrics, scroll_y: f32) -> (usize, usize) {
        if self.rows.is_empty() {
            return (0, 0);
        }
        let first = (scroll_y / metrics.row_h).floor().max(0.0) as usize;
        let visible = (metrics.list_h / metrics.row_h).ceil() as usize + 1;
        let last = (first + visible).min(self.rows.len());
        (first.min(self.rows.len()), last)
    }

    fn request_visible_covers(&mut self, metrics: Metrics, scroll_y: f32) {
        if self.rows.is_empty() {
            return;
        }
        let mut requests: Vec<(String, u32)> = Vec::new();
        if self.view == View::Library {
            let thumb_px = (THUMB_REFERENCE * metrics.scale).round().clamp(24.0, 256.0) as u32;
            let (first, last) = self.viewport_rows(metrics, scroll_y);
            requests.extend(
                self.rows[first..last]
                    .iter()
                    .filter_map(|row| row.artwork_path.clone().map(|path| (path, thumb_px))),
            );
        } else if self.view == View::NowPlaying {
            let large_px = (LARGE_REFERENCE * metrics.scale).round() as u32;
            if let Some(path) = self
                .rows
                .get(self.current_index)
                .and_then(|row| row.artwork_path.clone())
            {
                requests.push((path, large_px));
            }
        }
        for (path, size) in requests {
            self.ensure_cover(&path, size);
        }
    }

    fn prepare_effect(
        &mut self,
        now: Instant,
        width: u32,
        height: u32,
        metrics: Metrics,
        progress: Option<&PlaybackProgress>,
    ) -> Option<EffectPlan> {
        let kind = self.args.effect.gpu_kind()?;
        let mode = self.args.effect.simulation_mode()?;
        let immersive = self.view == View::NowPlaying;
        let playing = progress.is_some_and(|value| value.is_playing && !value.is_paused);
        let track_id = progress.and_then(|value| value.track_id).unwrap_or(-1);
        let context = (self.args.effect, immersive, playing, track_id);
        let context_changed = self.effect_context != Some(context);

        let syn = self.synesthesia.get_or_insert_with(|| {
            let mut syn = Synesthesia::new();
            syn.set_palette(Palette::theme(
                [0.56, 0.38, 0.78],
                [0.95, 0.76, 0.92],
                [1.0, 0.81, 0.72],
            ));
            syn.set_tuning(Tuning::default());
            syn
        });
        let config = VisualConfig {
            light: false,
            subtle: false,
            immersive,
            reduced: false,
            use_gpu: true,
        };
        syn.set_config(config);
        syn.set_mode(mode);

        if context_changed {
            if playing && self.args.effect_sync == EffectSync::Synced {
                syn.reset_entry();
                syn.begin(0.0, true);
                let input = progress.map(|value| Self::meter_input(value, self.args.meter_gain));
                let _ = syn.step(0.0, input.as_ref(), true, mode);
                self.effect_clock_base = Some(now);
                self.effect_next_tick = Some(
                    now + Duration::from_millis(if immersive {
                        IMMERSIVE_EFFECT_INTERVAL_MS
                    } else {
                        SHELL_EFFECT_INTERVAL_MS
                    }),
                );
            } else {
                if playing {
                    syn.reset_entry();
                }
                syn.begin(0.0, playing);
                syn.still(mode);
                self.effect_clock_base = Some(now);
                self.effect_next_tick = None;
            }
            self.effect_context = Some(context);
            self.effect_dirty = true;
        } else if playing && self.args.effect_sync == EffectSync::Synced {
            if let Some(tick) = self.effect_next_tick.filter(|tick| now >= *tick) {
                let elapsed_ms = self
                    .effect_clock_base
                    .map(|base| now.saturating_duration_since(base).as_secs_f64() * 1000.0)
                    .unwrap_or(0.0);
                let input = progress.map(|value| Self::meter_input(value, self.args.meter_gain));
                if syn.step(elapsed_ms, input.as_ref(), true, mode) {
                    self.effect_dirty = true;
                }
                let interval = Duration::from_millis(if immersive {
                    IMMERSIVE_EFFECT_INTERVAL_MS
                } else {
                    SHELL_EFFECT_INTERVAL_MS
                });
                let next = tick + interval;
                self.effect_next_tick = Some(if next <= now { now + interval } else { next });
            }
        }

        self.effect_orbs = syn.orb_count();
        let frame = *syn.frame();
        let (effect_width, effect_height) = kind.resolution(width, height, immersive);
        let needs_render = self.effect_dirty
            || self.effect_rendered_size != Some((kind, effect_width, effect_height));
        let render = if needs_render {
            self.effect_dirty = false;
            self.effect_rendered_size = Some((kind, effect_width, effect_height));
            Some((
                effect_width,
                effect_height,
                Self::build_effect_uniforms(
                    &frame,
                    kind,
                    width,
                    height,
                    metrics,
                    self.view == View::NowPlaying && !self.lyrics.is_empty(),
                ),
            ))
        } else {
            None
        };
        Some(EffectPlan { kind, render })
    }

    fn meter_input(progress: &PlaybackProgress, gain: f32) -> MeterInput {
        MeterInput::new(
            Self::scaled_meter(progress.level_low, gain),
            Self::scaled_meter(progress.level_mid, gain),
            Self::scaled_meter(progress.level_high, gain),
            Self::scaled_meter(progress.kick_impulse, gain),
            if progress.stereo_pan.is_finite() {
                progress.stereo_pan.clamp(-1.0, 1.0)
            } else {
                0.0
            },
            Self::scaled_meter(progress.meters.mid_level, gain),
            Self::scaled_meter(progress.meters.side_level, gain),
            Self::scaled_meter(progress.meters.transient_strength, gain),
            if progress.meters.spectral_centroid.is_finite() {
                progress.meters.spectral_centroid.clamp(0.0, 1.0)
            } else {
                0.0
            },
        )
    }

    fn build_effect_uniforms(
        frame: &EffectFrame,
        kind: EffectKind,
        window_width: u32,
        window_height: u32,
        metrics: Metrics,
        protect_lyrics: bool,
    ) -> EffectUniforms {
        let mut uniforms = EffectUniforms::new();
        let width = (window_width as f32).max(1.0);
        let height = (window_height as f32).max(1.0);
        let aspect = (width / height).max(0.5);
        let scale = metrics.scale;
        let (reading_x, reading_y) = if protect_lyrics {
            (
                metrics.main_x / width,
                (metrics.oy + 446.0 * scale) / height,
            )
        } else {
            (-1.0, -1.0)
        };
        let sleeve = if kind == EffectKind::Lava && protect_lyrics {
            [
                (metrics.main_x + 6.0 * scale) / width,
                (metrics.oy + 82.0 * scale) / height,
                LARGE_REFERENCE * scale / width,
                LARGE_REFERENCE * scale / height,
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

        for index in 0..4 {
            let color = frame.aurora_cur[index];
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
        let Some(mut renderer) = self.renderer.take() else {
            return;
        };
        let frame_now = Instant::now();
        let (width, height) = self.dimensions();
        let metrics = Metrics::for_size(width, height);
        if self.phase == Phase::LibraryScroll {
            let elapsed = self.phase_started.elapsed().as_secs_f64();
            let progress = (elapsed / SCROLL_SECONDS).clamp(0.0, 1.0) as f32;
            self.scroll_y = self.scroll_max(metrics) * progress;
        }
        self.request_visible_covers(metrics, self.scroll_y);
        let progress = self.core.audio.get_progress().ok();
        let effect_plan = self.prepare_effect(frame_now, width, height, metrics, progress.as_ref());
        if let Some((effect_width, effect_height, uniforms)) =
            effect_plan.as_ref().and_then(|plan| plan.render.as_ref())
        {
            let effect_started = Instant::now();
            renderer.render_effect(
                effect_plan
                    .as_ref()
                    .expect("effect plan exists immediately above")
                    .kind,
                *effect_width,
                *effect_height,
                uniforms,
            );
            let elapsed_us = effect_started.elapsed().as_micros() as u64;
            self.effect_updates_phase += 1;
            self.effect_render_us_last = elapsed_us;
            self.effect_render_us_total += u128::from(elapsed_us);
            self.effect_render_us_max = self.effect_render_us_max.max(elapsed_us);
        }

        let begin = Instant::now();
        renderer.begin_frame(BG);
        renderer.draw_texture(BACKDROP_ID, 0.0, 0.0, metrics.width, metrics.height, 1.0);
        if let Some(plan) = &effect_plan {
            renderer.draw_effect(plan.kind, 0.0, 0.0, metrics.width, metrics.height, 1.0);
        }
        self.draw_sidebar(&mut renderer, metrics);
        match self.view {
            View::Library => self.draw_library(&mut renderer, metrics),
            View::NowPlaying => self.draw_now_playing(&mut renderer, metrics),
            View::Heavy(heavy) => self.draw_heavy(&mut renderer, heavy, metrics),
        }
        renderer.end_frame();
        self.last_draw_us = begin.elapsed().as_micros() as u64;
        let texture_count = renderer.texture_count();
        let texture_bytes = renderer.texture_bytes();
        self.renderer = Some(renderer);
        self.frames += 1;
        self.record_frame_timing(frame_now, self.last_draw_us);
        self.write_probe();
        if self.frames <= 2 || self.frames.is_multiple_of(120) {
            eprintln!(
                "frame {} {} {}x{} tex={} bytes={} draw_us={}",
                self.frames,
                self.phase.as_str(),
                width,
                height,
                texture_count,
                texture_bytes,
                self.last_draw_us
            );
        }
    }

    fn draw_heavy(&mut self, renderer: &mut Renderer, heavy: HeavyView, m: Metrics) {
        let layout = views::Layout {
            width: m.width,
            height: m.height,
            scale: m.scale,
            ox: m.ox,
            oy: m.oy,
            sidebar_width: m.sidebar_width,
            main_x: m.main_x,
            main_w: m.main_w,
            list_y: m.list_y,
            list_h: m.list_h,
            row_h: m.row_h,
        };
        let current = self.current_index;
        let playing = self
            .core
            .audio
            .get_progress()
            .ok()
            .is_some_and(|progress| progress.is_playing && !progress.is_paused);
        let scroll = self.scroll_y;
        let mut missing: Vec<(String, u32)> = Vec::new();
        {
            let covers = &self.covers;
            let mut resolve = |path: &str, size: u32| -> Option<u64> {
                let key = App::cover_key(path, size);
                if let Some(state) = covers.get(&key) {
                    return state.loaded.then_some(state.id);
                }
                missing.push((path.to_owned(), size));
                None
            };
            views::draw(
                heavy,
                renderer,
                layout,
                &self.rows,
                current,
                playing,
                scroll,
                &mut resolve,
            );
        }
        for (path, size) in missing {
            self.ensure_cover(&path, size);
        }
    }

    fn draw_sidebar(&self, renderer: &mut Renderer, m: Metrics) {
        let s = m.scale;
        renderer.draw_rect(
            m.ox,
            m.oy,
            m.sidebar_width,
            700.0 * s,
            0.0,
            Color::rgba(20, 16, 29, 232),
        );
        renderer.draw_rect(
            m.ox + m.sidebar_width - s,
            m.oy,
            s,
            700.0 * s,
            0.0,
            Color::rgba(255, 255, 255, 14),
        );
        renderer.draw_rect(
            m.ox + 24.0 * s,
            m.oy + 30.0 * s,
            34.0 * s,
            34.0 * s,
            11.0 * s,
            ACCENT,
        );
        renderer.draw_text(
            "C",
            m.ox + 24.0 * s,
            m.oy + 37.0 * s,
            34.0 * s,
            26.0 * s,
            21.0 * s,
            Weight::Bold,
            Align::Center,
            BG,
        );
        renderer.draw_text(
            "Ciacco",
            m.ox + 68.0 * s,
            m.oy + 38.0 * s,
            124.0 * s,
            28.0 * s,
            23.0 * s,
            Weight::Bold,
            Align::Left,
            TEXT,
        );
        let nav = ["Inicio", "Biblioteca", "Canciones", "Artistas", "Ajustes"];
        let active_nav = match self.view {
            View::Heavy(HeavyView::Home) => 0,
            View::Heavy(HeavyView::Albums)
            | View::Heavy(HeavyView::Search)
            | View::Heavy(HeavyView::Queue)
            | View::Heavy(HeavyView::Studio) => 1,
            View::Heavy(HeavyView::Artists) => 3,
            View::Heavy(HeavyView::Equalizer) | View::Heavy(HeavyView::Settings) => 4,
            View::Library | View::NowPlaying => 2,
        };
        for (index, label) in nav.iter().enumerate() {
            let y = m.oy + 106.0 * s + index as f32 * 46.0 * s;
            let active = index == active_nav;
            if active {
                renderer.draw_rect(
                    m.ox + 16.0 * s,
                    y - 5.0 * s,
                    188.0 * s,
                    34.0 * s,
                    12.0 * s,
                    Color::rgba(242, 194, 235, 24),
                );
                renderer.draw_rect(
                    m.ox + 16.0 * s,
                    y + 3.0 * s,
                    3.0 * s,
                    18.0 * s,
                    2.0 * s,
                    ACCENT,
                );
            }
            renderer.draw_text(
                label,
                m.ox + 42.0 * s,
                y,
                150.0 * s,
                24.0 * s,
                14.0 * s,
                if active {
                    Weight::SemiBold
                } else {
                    Weight::Normal
                },
                Align::Left,
                if active { TEXT } else { MUTED },
            );
        }

        let progress = self.core.audio.get_progress().ok();
        let playing = progress.as_ref().is_some_and(|p| p.is_playing);
        let paused_state = progress.as_ref().is_some_and(|p| p.is_paused);
        let card_y = m.oy + 568.0 * s;
        renderer.draw_rect(
            m.ox + 14.0 * s,
            card_y,
            m.sidebar_width - 28.0 * s,
            104.0 * s,
            16.0 * s,
            PANEL_SOFT,
        );
        renderer.draw_text(
            if playing {
                "REPRODUCIENDO"
            } else if paused_state {
                "EN PAUSA"
            } else {
                "REPRODUCTOR RUST"
            },
            m.ox + 29.0 * s,
            card_y + 13.0 * s,
            m.sidebar_width - 58.0 * s,
            15.0 * s,
            10.0 * s,
            Weight::SemiBold,
            Align::Left,
            if playing { ACCENT } else { MUTED },
        );
        let current = self
            .rows
            .get(self.current_index)
            .map(|row| row.track.title.as_str())
            .filter(|_| progress.as_ref().is_some_and(|p| p.track_id.is_some()))
            .unwrap_or("Biblioteca lista");
        renderer.draw_text(
            current,
            m.ox + 29.0 * s,
            card_y + 34.0 * s,
            m.sidebar_width - 58.0 * s,
            25.0 * s,
            15.0 * s,
            Weight::SemiBold,
            Align::Left,
            TEXT,
        );
        let sub = self
            .rows
            .get(self.current_index)
            .map(|row| row.track.artists.join(", "))
            .filter(|_| progress.as_ref().is_some_and(|p| p.track_id.is_some()))
            .unwrap_or_default();
        renderer.draw_text(
            &sub,
            m.ox + 29.0 * s,
            card_y + 58.0 * s,
            m.sidebar_width - 58.0 * s,
            22.0 * s,
            12.0 * s,
            Weight::Normal,
            Align::Left,
            MUTED,
        );
        let ratio = progress
            .as_ref()
            .filter(|p| p.duration_ms > 0)
            .map_or(0.0, |p| {
                (p.position_ms as f32 / p.duration_ms as f32).clamp(0.0, 1.0)
            });
        let bar_w = m.sidebar_width - 58.0 * s;
        renderer.draw_rect(
            m.ox + 29.0 * s,
            card_y + 86.0 * s,
            bar_w,
            3.0 * s,
            1.5 * s,
            Color::rgba(255, 255, 255, 28),
        );
        if ratio > 0.0 {
            renderer.draw_rect(
                m.ox + 29.0 * s,
                card_y + 86.0 * s,
                bar_w * ratio,
                3.0 * s,
                1.5 * s,
                ACCENT,
            );
        }
    }

    fn draw_library(&self, renderer: &mut Renderer, m: Metrics) {
        let s = m.scale;
        renderer.draw_text(
            "Canciones",
            m.main_x,
            m.oy + 40.0 * s,
            m.main_w,
            40.0 * s,
            32.0 * s,
            Weight::Bold,
            Align::Left,
            TEXT,
        );
        let artist_count: HashSet<&str> = self
            .rows
            .iter()
            .flat_map(|row| row.track.artists.iter().map(String::as_str))
            .collect();
        let subtitle = format!(
            "{} pistas · {} artistas",
            self.rows.len(),
            artist_count.len()
        );
        renderer.draw_text(
            &subtitle,
            m.main_x,
            m.oy + 91.0 * s,
            m.main_w,
            22.0 * s,
            13.0 * s,
            Weight::Normal,
            Align::Left,
            MUTED,
        );
        renderer.draw_rect(
            m.main_x,
            m.oy + 124.0 * s,
            m.main_w,
            s,
            0.0,
            Color::rgba(255, 255, 255, 18),
        );
        renderer.push_clip(m.main_x, m.list_y, m.main_w, m.list_h);
        let (first, last) = self.viewport_rows(m, self.scroll_y);
        let thumb_px = (THUMB_REFERENCE * m.scale).round().clamp(24.0, 256.0) as u32;
        let progress = self.core.audio.get_progress().ok();
        let current_id = progress.as_ref().and_then(|p| p.track_id);
        for index in first..last {
            let row = &self.rows[index];
            let y = m.list_y + index as f32 * m.row_h - self.scroll_y;
            let playing = current_id == Some(row.track.id);
            if playing {
                renderer.draw_rect(
                    m.main_x - 8.0 * s,
                    y + 2.0 * s,
                    m.main_w + 16.0 * s,
                    m.row_h - 4.0 * s,
                    12.0 * s,
                    Color::rgba(242, 194, 235, 20),
                );
            } else if index % 2 == 0 {
                renderer.draw_rect(
                    m.main_x - 8.0 * s,
                    y + 2.0 * s,
                    m.main_w + 16.0 * s,
                    m.row_h - 4.0 * s,
                    12.0 * s,
                    Color::rgba(255, 255, 255, 5),
                );
            }
            let cover_x = m.main_x + 8.0 * s;
            let cover_y = y + 7.0 * s;
            let mut drew = false;
            if let Some(path) = row.artwork_path.as_deref() {
                let key = Self::cover_key(path, thumb_px);
                if let Some(state) = self.covers.get(&key) {
                    if state.loaded {
                        renderer.draw_texture(
                            state.id,
                            cover_x,
                            cover_y,
                            THUMB_REFERENCE * s,
                            THUMB_REFERENCE * s,
                            1.0,
                        );
                        drew = true;
                    }
                }
            }
            if !drew {
                renderer.draw_rect(
                    cover_x,
                    cover_y,
                    THUMB_REFERENCE * s,
                    THUMB_REFERENCE * s,
                    10.0 * s,
                    if index % 2 == 0 {
                        Color::rgba(242, 194, 235, 60)
                    } else {
                        Color::rgba(255, 207, 203, 52)
                    },
                );
            }
            let title_x = m.main_x + 66.0 * s;
            let title_w = m.main_w * 0.44;
            renderer.draw_text(
                &row.track.title,
                title_x,
                y + 9.0 * s,
                title_w,
                24.0 * s,
                15.0 * s,
                Weight::SemiBold,
                Align::Left,
                if playing { ACCENT_WARM } else { TEXT },
            );
            let artists = row.track.artists.join(", ");
            renderer.draw_text(
                &artists,
                title_x,
                y + 31.0 * s,
                title_w,
                20.0 * s,
                12.0 * s,
                Weight::Normal,
                Align::Left,
                MUTED,
            );
            renderer.draw_text(
                &row.track.album_title,
                m.main_x + m.main_w * 0.56,
                y + 20.0 * s,
                m.main_w * 0.28,
                22.0 * s,
                13.0 * s,
                Weight::Normal,
                Align::Left,
                MUTED,
            );
            let duration = format_duration(row.track.duration_ms);
            renderer.draw_text(
                &duration,
                m.main_x + m.main_w - 82.0 * s,
                y + 20.0 * s,
                66.0 * s,
                22.0 * s,
                12.0 * s,
                Weight::Normal,
                Align::Right,
                MUTED,
            );
        }
        renderer.pop_clip();
        if self.rows.is_empty() {
            renderer.draw_text(
                "Cargando biblioteca…",
                m.main_x,
                m.list_y + 80.0 * s,
                m.main_w,
                40.0 * s,
                18.0 * s,
                Weight::Normal,
                Align::Center,
                MUTED,
            );
        }
    }

    fn draw_now_playing(&self, renderer: &mut Renderer, m: Metrics) {
        let s = m.scale;
        let progress = self.core.audio.get_progress().ok();
        let row = self.rows.get(self.current_index);
        let title = row
            .map(|row| row.track.title.as_str())
            .unwrap_or("Sin pista");
        let artist = row
            .map(|row| row.track.artists.join(", "))
            .unwrap_or_default();
        let album = row
            .map(|row| row.track.album_title.as_str())
            .unwrap_or_default();
        renderer.draw_text(
            "EN REPRODUCCIÓN",
            m.main_x,
            m.oy + 43.0 * s,
            260.0 * s,
            20.0 * s,
            11.0 * s,
            Weight::SemiBold,
            Align::Left,
            ACCENT,
        );
        let cover_x = m.main_x + 6.0 * s;
        let cover_y = m.oy + 82.0 * s;
        let cover_size = LARGE_REFERENCE * s;
        let large_px = (LARGE_REFERENCE * s).round() as u32;
        let mut drew = false;
        if let Some(path) = row.and_then(|row| row.artwork_path.as_deref()) {
            let key = Self::cover_key(path, large_px);
            if let Some(state) = self.covers.get(&key) {
                if state.loaded {
                    renderer.draw_texture(state.id, cover_x, cover_y, cover_size, cover_size, 1.0);
                    drew = true;
                }
            }
        }
        if !drew {
            renderer.draw_rect(
                cover_x,
                cover_y,
                cover_size,
                cover_size,
                22.0 * s,
                Color::rgba(242, 194, 235, 48),
            );
        }
        let right_x = cover_x + cover_size + 34.0 * s;
        let right_w = (m.main_x + m.main_w - right_x).max(120.0 * s);
        renderer.draw_text(
            title,
            right_x,
            m.oy + 144.0 * s,
            right_w,
            48.0 * s,
            34.0 * s,
            Weight::Bold,
            Align::Left,
            TEXT,
        );
        renderer.draw_text(
            &artist,
            right_x,
            m.oy + 198.0 * s,
            right_w,
            30.0 * s,
            19.0 * s,
            Weight::Normal,
            Align::Left,
            ACCENT_WARM,
        );
        renderer.draw_text(
            album,
            right_x,
            m.oy + 232.0 * s,
            right_w,
            24.0 * s,
            13.0 * s,
            Weight::Normal,
            Align::Left,
            MUTED,
        );
        let (pos, dur) = progress
            .as_ref()
            .map(|p| (p.position_ms, p.duration_ms.max(1)))
            .unwrap_or((0, 1));
        let bar_y = m.oy + 286.0 * s;
        let ratio = (pos as f32 / dur as f32).clamp(0.0, 1.0);
        renderer.draw_rect(
            right_x,
            bar_y,
            right_w,
            5.0 * s,
            2.5 * s,
            Color::rgba(255, 255, 255, 24),
        );
        renderer.draw_rect(right_x, bar_y, right_w * ratio, 5.0 * s, 2.5 * s, ACCENT);
        renderer.draw_rect(
            right_x + right_w * ratio - 5.0 * s,
            bar_y - 4.0 * s,
            10.0 * s,
            10.0 * s,
            5.0 * s,
            ACCENT,
        );
        let pos_text = format_duration(pos);
        let dur_text = format_duration(dur);
        renderer.draw_text(
            &pos_text,
            right_x,
            bar_y + 14.0 * s,
            70.0 * s,
            20.0 * s,
            11.0 * s,
            Weight::Normal,
            Align::Left,
            MUTED,
        );
        renderer.draw_text(
            &dur_text,
            right_x + right_w - 62.0 * s,
            bar_y + 14.0 * s,
            62.0 * s,
            20.0 * s,
            11.0 * s,
            Weight::Normal,
            Align::Right,
            MUTED,
        );

        // Medidor reactivo real alimentado por los niveles del motor de audio.
        let level = progress.as_ref().map_or(0.0, |p| p.level.clamp(0.0, 1.0));
        let bars = 24;
        let bar_area_w = right_w;
        for index in 0..bars {
            let phase = self.frames as f32 * 0.11 + index as f32 * 0.71;
            let base = 0.18 + 0.24 * ((phase.sin() * 0.5 + 0.5).powf(1.8));
            let energy = if progress.as_ref().is_some_and(|p| p.is_playing) {
                base + 0.5 * level
            } else {
                0.12
            };
            let h = (10.0 + 56.0 * energy).clamp(8.0, 72.0) * s;
            let bw = (bar_area_w / bars as f32) * 0.52;
            let x = right_x + index as f32 * bar_area_w / bars as f32;
            let y = m.oy + 380.0 * s - h;
            renderer.draw_rect(
                x,
                y,
                bw.max(2.0),
                h,
                bw * 0.5,
                if index % 3 == 0 { ACCENT_WARM } else { ACCENT },
            );
        }

        // Letra local obtenida por el contrato de integraciones del núcleo.
        let lyrics_y = m.oy + 468.0 * s;
        renderer.draw_rect(
            m.main_x,
            lyrics_y - 22.0 * s,
            m.main_w,
            s,
            0.0,
            Color::rgba(255, 255, 255, 18),
        );
        renderer.draw_text(
            "LETRA",
            m.main_x,
            lyrics_y - 4.0 * s,
            80.0 * s,
            16.0 * s,
            10.0 * s,
            Weight::SemiBold,
            Align::Left,
            ACCENT,
        );
        if self.lyrics.is_empty() {
            renderer.draw_text(
                "Sin letra sincronizada disponible",
                m.main_x,
                lyrics_y + 40.0 * s,
                m.main_w,
                30.0 * s,
                18.0 * s,
                Weight::Normal,
                Align::Left,
                MUTED,
            );
        } else {
            let active = self
                .lyrics
                .iter()
                .rposition(|line| line.time_ms <= pos)
                .unwrap_or(0);
            let radius = 1_i32;
            for offset in -radius..=radius {
                let index = active as i32 + offset;
                if index < 0 || index as usize >= self.lyrics.len() {
                    continue;
                }
                let line = &self.lyrics[index as usize];
                let is_active = offset == 0;
                renderer.draw_text(
                    &line.text,
                    m.main_x,
                    lyrics_y + (58.0 + offset as f32 * 34.0) * s,
                    m.main_w,
                    32.0 * s,
                    if is_active { 22.0 } else { 18.0 } * s,
                    if is_active {
                        Weight::SemiBold
                    } else {
                        Weight::Normal
                    },
                    Align::Left,
                    if is_active {
                        TEXT
                    } else if offset.abs() == 1 {
                        MUTED
                    } else {
                        MUTED_FAINT
                    },
                );
            }
        }
    }

    fn schedule_next(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        if self.phase == Phase::Done {
            event_loop.exit();
            return;
        }
        let active_animation = match self.phase {
            Phase::LibraryScroll | Phase::NowPlaying => true,
            Phase::Interactive => {
                self.view == View::NowPlaying
                    && self.core.audio.get_progress().is_ok_and(|p| p.is_playing)
            }
            _ => false,
        };
        if active_animation {
            let period = Duration::from_nanos(1_000_000_000 / u64::from(self.args.fps));
            if now >= self.next_frame {
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
                self.next_frame += period;
                while self.next_frame <= now {
                    self.next_frame += period;
                }
                event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_frame));
            } else {
                event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_frame));
            }
            return;
        }
        if self.phase == Phase::Paused {
            let end = self.phase_started + Duration::from_secs_f64(PAUSE_SECONDS);
            event_loop.set_control_flow(ControlFlow::WaitUntil(end));
            return;
        }
        if self.phase == Phase::LibraryIdle {
            let end = self.phase_started + Duration::from_secs_f64(IDLE_SECONDS);
            event_loop.set_control_flow(ControlFlow::WaitUntil(end));
            return;
        }
        if self.phase == Phase::ViewsTour {
            let elapsed = self.phase_started.elapsed().as_secs_f64();
            let index = (elapsed / VIEW_SECONDS).floor() as usize;
            let boundary = (index + 1).min(views::ALL_VIEWS.len()) as f64 * VIEW_SECONDS;
            let end = self.phase_started + Duration::from_secs_f64(boundary);
            event_loop.set_control_flow(ControlFlow::WaitUntil(end));
            return;
        }
        if self.phase == Phase::ViewsRetained10 {
            let end = self.phase_started + Duration::from_secs_f64(RETENTION_10_SECONDS);
            event_loop.set_control_flow(ControlFlow::WaitUntil(end));
            return;
        }
        if self.phase == Phase::ViewsRetained60 {
            let end = self.phase_started + Duration::from_secs_f64(RETENTION_60_SECONDS);
            event_loop.set_control_flow(ControlFlow::WaitUntil(end));
            return;
        }
        event_loop.set_control_flow(ControlFlow::Wait);
    }

    fn advance_bench(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        match self.phase {
            Phase::LibraryIdle => {
                if now.saturating_duration_since(self.phase_started)
                    >= Duration::from_secs_f64(IDLE_SECONDS)
                {
                    self.transition_library_to_scroll();
                    if let Some(window) = &self.window {
                        window.request_redraw();
                    }
                }
            }
            Phase::LibraryScroll => {
                if now.saturating_duration_since(self.phase_started)
                    >= Duration::from_secs_f64(SCROLL_SECONDS)
                {
                    self.transition_scroll_to_playing();
                    if let Some(window) = &self.window {
                        window.request_redraw();
                    }
                }
            }
            Phase::NowPlaying => {
                if now.saturating_duration_since(self.phase_started)
                    >= Duration::from_secs_f64(PLAY_SECONDS)
                {
                    self.transition_playing_to_paused();
                    if let Some(window) = &self.window {
                        window.request_redraw();
                    }
                }
            }
            Phase::ViewsTour => {
                let elapsed = now
                    .saturating_duration_since(self.phase_started)
                    .as_secs_f64();
                let total_seconds = views::ALL_VIEWS.len() as f64 * VIEW_SECONDS;
                if elapsed >= total_seconds {
                    self.view = View::Heavy(HeavyView::Home);
                    self.scroll_y = 0.0;
                    self.enter_phase(Phase::ViewsRetained10);
                    if let Some(window) = &self.window {
                        window.request_redraw();
                    }
                } else {
                    let index =
                        ((elapsed / VIEW_SECONDS).floor() as usize).min(views::ALL_VIEWS.len() - 1);
                    if index != self.tour_index {
                        self.tour_index = index;
                        self.view = View::Heavy(views::ALL_VIEWS[index]);
                        self.scroll_y = 0.0;
                        self.reset_timings();
                        self.write_probe();
                        if let Some(window) = &self.window {
                            window.request_redraw();
                        }
                    }
                }
            }
            Phase::ViewsRetained10
                if now.saturating_duration_since(self.phase_started)
                    >= Duration::from_secs_f64(RETENTION_10_SECONDS) =>
            {
                self.enter_phase(Phase::ViewsRetained60);
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            Phase::ViewsRetained60
                if now.saturating_duration_since(self.phase_started)
                    >= Duration::from_secs_f64(RETENTION_60_SECONDS) =>
            {
                self.finish_bench(event_loop);
            }
            Phase::Paused
                if now.saturating_duration_since(self.phase_started)
                    >= Duration::from_secs_f64(PAUSE_SECONDS) =>
            {
                self.finish_bench(event_loop);
            }
            _ => {}
        }
    }

    fn cleanup(&mut self) {
        if self.cleaned {
            return;
        }
        self.cleaned = true;
        self.phase = Phase::Done;
        self.write_probe();
        self.renderer = None;
        self.window = None;
        self.cover_tx = None;
        if let Some(handle) = self.cover_thread.take() {
            let _ = handle.join();
        }
        if let Some(handle) = self.library_thread.take() {
            let _ = handle.join();
        }
        self.core.shutdown();
    }
}

fn cover_worker(rx: mpsc::Receiver<CoverRequest>, proxy: EventLoopProxy<UserEvent>) {
    for request in rx {
        let result = (|| -> Result<Vec<u8>, String> {
            let mut image = image::open(&request.path)
                .map_err(|err| format!("abrir portada: {err}"))?
                .to_rgba8();
            if image.width() != request.size || image.height() != request.size {
                image = image::imageops::resize(
                    &image,
                    request.size,
                    request.size,
                    image::imageops::FilterType::Triangle,
                );
            }
            Ok(image.into_raw())
        })();
        match result {
            Ok(rgba) => {
                let _ = proxy.send_event(UserEvent::CoverReady {
                    key: request.key,
                    size: request.size,
                    rgba,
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

fn format_duration(ms: u64) -> String {
    let seconds = ms / 1000;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn percentile95(values: &mut [u64]) -> u64 {
    if values.is_empty() {
        return 0;
    }
    let rank = ((values.len() as f64 * 0.95).ceil() as usize)
        .saturating_sub(1)
        .min(values.len() - 1);
    *values.select_nth_unstable(rank).1
}

fn make_backdrop() -> Vec<u8> {
    let (width, height) = (384_u32, 256_u32);
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    let base = [91.0_f32, 49.0, 83.0];
    for y in 0..height {
        for x in 0..width {
            let u = x as f32 / width as f32;
            let v = y as f32 / height as f32;
            let glow = (-5.0 * (u - 0.25).powi(2) - 3.0 * (v - 0.25).powi(2)).exp();
            let blue = (-7.0 * (u - 0.86).powi(2) - 6.0 * (v - 0.77).powi(2)).exp();
            for (channel, value) in base.iter().enumerate() {
                let addition = [19.0_f32, 15.0, 35.0][channel] * blue;
                rgba.push((8.0 + value * glow + addition) as u8);
            }
            rgba.push(255);
        }
    }
    rgba
}

pub fn run() -> Result<(), String> {
    let args = Args::parse()?;
    let event_loop = EventLoop::<UserEvent>::with_user_event()
        .build()
        .map_err(|err| format!("EventLoop: {err}"))?;
    let proxy = event_loop.create_proxy();
    let sink = Arc::new(RecordingSink::default());
    let paths = AppPaths::from_root(args.profile.clone(), args.profile.join("Playlists"));
    let config = CoreBootConfig {
        enable_audio: !args.no_audio,
        enable_agent_api: false,
        enable_sync: false,
    };
    let core = CiaccoCore::boot_desktop(paths, config, Arc::clone(&sink) as Arc<dyn EventSink>)
        .map_err(|err| format!("boot_desktop: {err}"))?;
    let mut app = App::new(args, core, sink, proxy)?;
    let result = event_loop
        .run_app(&mut app)
        .map_err(|err| format!("run_app: {err}"));
    app.cleanup();
    result
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attributes = Window::default_attributes()
            .with_title("Ciacco · Rust Shell")
            .with_inner_size(PhysicalSize::new(self.args.width, self.args.height))
            .with_decorations(!self.args.borderless)
            .with_position(if self.args.borderless {
                PhysicalPosition::new(0, 0)
            } else {
                PhysicalPosition::new(80, 64)
            })
            .with_visible(true);
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(error) => {
                self.error = Some(format!("create_window: {error}"));
                eprintln!("create_window: {error}");
                event_loop.exit();
                return;
            }
        };
        let mut renderer = Renderer::new(Arc::clone(&window));
        renderer.upload_texture(BACKDROP_ID, 384, 256, &make_backdrop());
        self.renderer = Some(renderer);
        self.window = Some(window);
        self.spawn_library_loader();
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(window) = self.window.as_ref().cloned() else {
            return;
        };
        if window.id() != window_id {
            return;
        }
        match event {
            WindowEvent::CloseRequested => {
                self.phase = Phase::Done;
                event_loop.exit();
            }
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                if let Some(renderer) = self.renderer.as_mut() {
                    renderer.resize(size.width, size.height);
                }
                window.request_redraw();
            }
            WindowEvent::RedrawRequested => {
                if self.phase != Phase::Done {
                    self.render();
                }
            }
            WindowEvent::MouseWheel { delta, .. } if !self.args.bench => {
                let (width, height) = self.dimensions();
                let metrics = Metrics::for_size(width, height);
                let dy = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y * 58.0 * metrics.scale,
                    MouseScrollDelta::PixelDelta(pos) => pos.y as f32,
                };
                self.scroll_y = (self.scroll_y - dy).clamp(0.0, self.scroll_max(metrics));
                if matches!(self.view, View::Library | View::Heavy(_)) {
                    window.request_redraw();
                }
            }
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed && !event.repeat =>
            {
                if self.args.bench {
                    return;
                }
                match event.physical_key {
                    PhysicalKey::Code(KeyCode::Escape) => {
                        self.phase = Phase::Done;
                        event_loop.exit();
                    }
                    PhysicalKey::Code(KeyCode::ArrowDown) => {
                        let (width, height) = self.dimensions();
                        let metrics = Metrics::for_size(width, height);
                        self.scroll_y = (self.scroll_y + metrics.row_h * 2.0)
                            .clamp(0.0, self.scroll_max(metrics));
                        if !matches!(self.view, View::Heavy(_)) {
                            self.view = View::Library;
                        }
                        window.request_redraw();
                    }
                    PhysicalKey::Code(KeyCode::ArrowUp) => {
                        let (width, height) = self.dimensions();
                        let metrics = Metrics::for_size(width, height);
                        self.scroll_y = (self.scroll_y - metrics.row_h * 2.0)
                            .clamp(0.0, self.scroll_max(metrics));
                        if !matches!(self.view, View::Heavy(_)) {
                            self.view = View::Library;
                        }
                        window.request_redraw();
                    }
                    PhysicalKey::Code(KeyCode::Enter) => {
                        self.start_playback();
                        self.view = View::NowPlaying;
                        self.phase = Phase::Interactive;
                        window.request_redraw();
                    }
                    PhysicalKey::Code(KeyCode::Space) => {
                        if self.view == View::NowPlaying || self.core.snapshot().track_id.is_some()
                        {
                            let _ = self.core.dispatch(PlayerCommand::Toggle);
                            self.view = View::NowPlaying;
                            window.request_redraw();
                        }
                    }
                    PhysicalKey::Code(KeyCode::KeyL) => {
                        self.view = if self.view == View::Library {
                            View::NowPlaying
                        } else {
                            View::Library
                        };
                        window.request_redraw();
                    }
                    PhysicalKey::Code(KeyCode::KeyB) => {
                        self.view = View::Library;
                        window.request_redraw();
                    }
                    PhysicalKey::Code(
                        code @ (KeyCode::Digit1
                        | KeyCode::Digit2
                        | KeyCode::Digit3
                        | KeyCode::Digit4
                        | KeyCode::Digit5
                        | KeyCode::Digit6
                        | KeyCode::Digit7
                        | KeyCode::Digit8),
                    ) => {
                        let index = match code {
                            KeyCode::Digit1 => 0,
                            KeyCode::Digit2 => 1,
                            KeyCode::Digit3 => 2,
                            KeyCode::Digit4 => 3,
                            KeyCode::Digit5 => 4,
                            KeyCode::Digit6 => 5,
                            KeyCode::Digit7 => 6,
                            _ => 7,
                        };
                        self.view = View::Heavy(views::ALL_VIEWS[index]);
                        self.scroll_y = 0.0;
                        window.request_redraw();
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::LibraryReady {
                rows,
                lyrics,
                load_ms,
                full_covers,
                error,
            } => {
                self.rows = rows;
                self.lyrics = lyrics;
                self.library_load_ms = load_ms;
                if self.args.full_cover_cache && !full_covers.is_empty() {
                    let bytes: usize = full_covers.iter().map(Vec::len).sum();
                    eprintln!(
                        "full cover cache diagnostic: {} covers, {} MiB",
                        full_covers.len(),
                        bytes / (1024 * 1024)
                    );
                    self.full_cover_cache = full_covers;
                }
                if let Some(error) = error {
                    self.error = Some(error);
                }
                self.phase_started = Instant::now();
                self.next_frame = self.phase_started;
                self.phase = if self.args.bench && self.args.views_tour {
                    self.tour_index = 0;
                    self.view = View::Heavy(views::ALL_VIEWS[0]);
                    self.scroll_y = 0.0;
                    Phase::ViewsTour
                } else if self.args.bench {
                    Phase::LibraryIdle
                } else {
                    Phase::Interactive
                };
                self.reset_timings();
                self.write_probe();
                eprintln!(
                    "library ready: {} tracks, {} lyrics lines, {} ms",
                    self.rows.len(),
                    self.lyrics.len(),
                    self.library_load_ms
                );
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            UserEvent::CoverReady { key, size, rgba } => {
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
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            UserEvent::CoverFailed { key, error } => {
                if let Some(state) = self.covers.get_mut(&key) {
                    state.failed = true;
                    state.bytes = 0;
                }
                eprintln!("cover failed {key}: {error}");
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.phase == Phase::Done {
            event_loop.exit();
            return;
        }
        if self.args.bench && self.phase != Phase::Loading {
            self.advance_bench(event_loop);
        }
        self.schedule_next(event_loop);
    }
}
