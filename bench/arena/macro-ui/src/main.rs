use std::fmt::Write as FmtWrite;
use std::io::Write as IoWrite;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use arena::scene::Scene;
use arena::{Image, Quad};
use macroquad::color::Color;
use macroquad::input::{is_key_pressed, KeyCode};
use macroquad::miniquad;
use macroquad::texture::{draw_texture_ex, DrawTextureParams, FilterMode, Texture2D};
use macroquad::window::{clear_background, next_frame};

const TARGET_HZ: u128 = 60;
const NANOS_PER_SECOND: u128 = 1_000_000_000;
const BENCH_PHASE: Duration = Duration::from_secs(10);
const BLACK: Color = Color::new(0.0, 0.0, 0.0, 1.0);
const WHITE: Color = Color::new(1.0, 1.0, 1.0, 1.0);

#[derive(Copy, Clone, Default)]
struct Config {
    bench: bool,
    portrait: bool,
}

impl Config {
    fn from_args() -> Self {
        let mut config = Self::default();
        for arg in std::env::args().skip(1) {
            match arg.as_str() {
                "--bench" => config.bench = true,
                "--portrait" => config.portrait = true,
                _ => {}
            }
        }
        config
    }
}

fn window_size(portrait: bool) -> (i32, i32) {
    if portrait {
        (420, 820)
    } else {
        (1120, 700)
    }
}

fn window_conf() -> macroquad::conf::Conf {
    let portrait = std::env::args().any(|arg| arg == "--portrait");
    let (width, height) = window_size(portrait);
    macroquad::conf::Conf {
        miniquad_conf: miniquad::conf::Conf {
            window_title: "Ciacco Arena - Macroquad".to_owned(),
            window_width: width,
            window_height: height,
            high_dpi: true,
            fullscreen: false,
            sample_count: 1,
            window_resizable: true,
            platform: miniquad::conf::Platform {
                blocking_event_loop: true,
                ..Default::default()
            },
            ..Default::default()
        },
        update_on: Some(macroquad::conf::UpdateTrigger {
            specific_key: Some(vec![KeyCode::Space, KeyCode::Escape]),
            ..Default::default()
        }),
        default_filter_mode: FilterMode::Linear,
        ..Default::default()
    }
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum Phase {
    Idle,
    Active,
}

impl Phase {
    fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Active => "active",
        }
    }
}

struct Sample {
    phase: Phase,
    elapsed_ms: f64,
    draw_us: u128,
}

struct Animation {
    playing: bool,
    offset: Duration,
    segment_start: Option<Instant>,
}

impl Default for Animation {
    fn default() -> Self {
        Self {
            playing: false,
            offset: Duration::ZERO,
            segment_start: None,
        }
    }
}

impl Animation {
    fn elapsed(&self, now: Instant) -> Duration {
        if self.playing {
            if let Some(start) = self.segment_start {
                return self.offset + now.saturating_duration_since(start);
            }
        }
        self.offset
    }

    fn seconds(&self, now: Instant) -> f32 {
        self.elapsed(now).as_secs_f32()
    }

    fn toggle(&mut self, now: Instant) {
        if self.playing {
            self.offset = self.elapsed(now);
            self.playing = false;
            self.segment_start = None;
        } else {
            self.playing = true;
            self.segment_start = Some(now);
        }
    }
}

fn tick_time(tick: u128) -> u128 {
    tick.saturating_mul(NANOS_PER_SECOND) / TARGET_HZ
}

fn next_tick_after(origin: Instant, now: Instant) -> Instant {
    let elapsed = now.saturating_duration_since(origin).as_nanos();
    let mut tick = elapsed.saturating_mul(TARGET_HZ) / NANOS_PER_SECOND + 1;
    if tick_time(tick) <= elapsed {
        tick += 1;
    }
    let nanos = tick_time(tick).min(u128::from(u64::MAX)) as u64;
    origin + Duration::from_nanos(nanos)
}

fn next_grid_time(origin: Instant, now: Instant, end: Option<Instant>) -> Option<Instant> {
    if end.is_some_and(|end| now >= end) {
        return None;
    }
    let next = if now < origin {
        origin
    } else {
        next_tick_after(origin, now)
    };
    Some(end.map_or(next, |end| next.min(end)))
}

#[derive(Copy, Clone)]
enum TimerSchedule {
    Stopped,
    Grid {
        origin: Instant,
        end: Option<Instant>,
    },
}

struct TimerState {
    generation: u64,
    schedule: TimerSchedule,
    main_thread_id: u32,
    stop: bool,
}

struct TimerShared {
    state: Mutex<TimerState>,
    changed: Condvar,
}

struct FrameTimer {
    shared: Arc<TimerShared>,
}

impl FrameTimer {
    fn start() -> Self {
        let shared = Arc::new(TimerShared {
            state: Mutex::new(TimerState {
                generation: 0,
                schedule: TimerSchedule::Stopped,
                main_thread_id: current_thread_id(),
                stop: false,
            }),
            changed: Condvar::new(),
        });
        let thread_shared = Arc::clone(&shared);
        std::thread::Builder::new()
            .name("arena-timer".to_owned())
            .stack_size(128 * 1024)
            .spawn(move || timer_loop(thread_shared))
            .expect("failed to start frame timer");
        Self { shared }
    }

    fn run_grid(&self, origin: Instant, end: Option<Instant>) {
        let mut state = self.shared.state.lock().expect("timer state poisoned");
        state.generation = state.generation.wrapping_add(1);
        state.schedule = TimerSchedule::Grid { origin, end };
        self.shared.changed.notify_one();
    }

    fn pause(&self) {
        let mut state = self.shared.state.lock().expect("timer state poisoned");
        state.generation = state.generation.wrapping_add(1);
        state.schedule = TimerSchedule::Stopped;
        self.shared.changed.notify_one();
    }

    fn stop(&self) {
        let Ok(mut state) = self.shared.state.lock() else {
            return;
        };
        state.generation = state.generation.wrapping_add(1);
        state.schedule = TimerSchedule::Stopped;
        state.stop = true;
        self.shared.changed.notify_one();
    }
}

fn timer_loop(shared: Arc<TimerShared>) {
    let timer = WaitTimer::new();
    let mut seen_generation = u64::MAX;
    let mut next_deadline = None;

    loop {
        let deadline = {
            let state = shared.state.lock().expect("timer state poisoned");
            if state.stop {
                return;
            }
            if state.generation != seen_generation {
                seen_generation = state.generation;
                next_deadline = match state.schedule {
                    TimerSchedule::Stopped => None,
                    TimerSchedule::Grid { origin, end } => {
                        next_grid_time(origin, Instant::now(), end)
                    }
                };
            }
            let Some(deadline) = next_deadline else {
                drop(shared.changed.wait(state).expect("timer state poisoned"));
                continue;
            };
            deadline
        };

        timer.wait_until(deadline);

        let state = shared.state.lock().expect("timer state poisoned");
        if state.stop {
            return;
        }
        if state.generation != seen_generation {
            continue;
        }
        match state.schedule {
            TimerSchedule::Stopped => {
                next_deadline = None;
            }
            TimerSchedule::Grid { origin, end } => {
                wake_main_thread(state.main_thread_id);
                next_deadline = next_grid_time(origin, Instant::now(), end);
            }
        }
    }
}

fn wake_main_thread(thread_id: u32) {
    miniquad::window::schedule_update();
    platform_wake::wake(thread_id);
}

#[cfg(windows)]
mod platform_wake {
    use std::ffi::c_void;
    use std::time::Instant;

    type Handle = *mut c_void;
    type Dword = u32;
    type Long = i32;

    const CREATE_WAITABLE_TIMER_HIGH_RESOLUTION: Dword = 0x0000_0002;
    const TIMER_ALL_ACCESS: Dword = 0x001F_0003;
    const INFINITE: Dword = 0xFFFF_FFFF;
    const WM_NULL: Dword = 0;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThreadId() -> Dword;
        fn CreateWaitableTimerExW(
            attributes: *const c_void,
            name: *const u16,
            flags: Dword,
            desired_access: Dword,
        ) -> Handle;
        fn SetWaitableTimer(
            timer: Handle,
            due_time: *const i64,
            period: Long,
            completion: *const c_void,
            completion_arg: *mut c_void,
            resume: i32,
        ) -> i32;
        fn WaitForSingleObject(handle: Handle, milliseconds: Dword) -> Dword;
        fn CloseHandle(handle: Handle) -> i32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn PostThreadMessageW(
            thread_id: Dword,
            message: Dword,
            wparam: usize,
            lparam: isize,
        ) -> i32;
    }

    pub(super) fn current_thread_id() -> u32 {
        unsafe { GetCurrentThreadId() }
    }

    pub(super) fn wake(thread_id: u32) {
        unsafe {
            PostThreadMessageW(thread_id, WM_NULL, 0, 0);
        }
    }

    pub(super) struct WaitTimer {
        handle: Handle,
    }

    impl WaitTimer {
        pub(super) fn new() -> Self {
            let mut handle = unsafe {
                CreateWaitableTimerExW(
                    std::ptr::null(),
                    std::ptr::null(),
                    CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                    TIMER_ALL_ACCESS,
                )
            };
            if handle.is_null() {
                handle = unsafe {
                    CreateWaitableTimerExW(std::ptr::null(), std::ptr::null(), 0, TIMER_ALL_ACCESS)
                };
            }
            Self { handle }
        }

        pub(super) fn wait_until(&self, deadline: Instant) {
            while let Some(remaining) = deadline.checked_duration_since(Instant::now()) {
                if self.handle.is_null() {
                    std::thread::sleep(remaining);
                    continue;
                }
                let intervals = remaining
                    .as_nanos()
                    .div_ceil(100)
                    .clamp(1, i64::MAX as u128) as i64;
                let due_time = -intervals;
                let set = unsafe {
                    SetWaitableTimer(
                        self.handle,
                        &due_time,
                        0,
                        std::ptr::null(),
                        std::ptr::null_mut(),
                        0,
                    )
                };
                if set == 0 {
                    std::thread::sleep(remaining);
                    continue;
                }
                let waited = unsafe { WaitForSingleObject(self.handle, INFINITE) };
                if waited != 0 {
                    std::thread::sleep(deadline.saturating_duration_since(Instant::now()));
                    break;
                }
            }
        }
    }

    impl Drop for WaitTimer {
        fn drop(&mut self) {
            if !self.handle.is_null() {
                unsafe {
                    CloseHandle(self.handle);
                }
            }
        }
    }
}

#[cfg(not(windows))]
mod platform_wake {
    pub(super) fn current_thread_id() -> u32 {
        0
    }

    pub(super) fn wake(_thread_id: u32) {}

    pub(super) struct WaitTimer;

    impl WaitTimer {
        pub(super) fn new() -> Self {
            Self
        }

        pub(super) fn wait_until(&self, deadline: Instant) {
            if let Some(remaining) = deadline.checked_duration_since(Instant::now()) {
                std::thread::sleep(remaining);
            }
        }
    }
}

use platform_wake::{current_thread_id, WaitTimer};

fn upload_images(images: &[Image]) -> Vec<Texture2D> {
    images
        .iter()
        .map(|image| {
            let width = u16::try_from(image.width).expect("image width exceeds Macroquad limit");
            let height = u16::try_from(image.height).expect("image height exceeds Macroquad limit");
            assert!(
                width > 0 && height > 0,
                "Macroquad images must have nonzero dimensions"
            );
            let expected = usize::from(width)
                .checked_mul(usize::from(height))
                .and_then(|pixels| pixels.checked_mul(4))
                .expect("image dimensions overflow");
            assert_eq!(
                image.rgba.len(),
                expected,
                "RGBA8 image byte length does not match dimensions"
            );
            let texture = Texture2D::from_rgba8(width, height, &image.rgba);
            texture.set_filter(FilterMode::Linear);
            texture
        })
        .collect()
}

fn render_quads(textures: &[Texture2D], quads: &[Quad], dpi_scale: f32) {
    clear_background(BLACK);
    let dpi_scale = if dpi_scale.is_finite() && dpi_scale > 0.0 {
        dpi_scale
    } else {
        1.0
    };
    let inv_scale = 1.0 / dpi_scale;

    for quad in quads {
        if !quad.x.is_finite()
            || !quad.y.is_finite()
            || !quad.w.is_finite()
            || !quad.h.is_finite()
            || !quad.opacity.is_finite()
            || quad.w <= 0.0
            || quad.h <= 0.0
        {
            continue;
        }
        let opacity = quad.opacity.clamp(0.0, 1.0);
        if opacity <= 0.0 {
            continue;
        }
        let Some(texture) = textures.get(quad.image) else {
            continue;
        };
        draw_texture_ex(
            texture,
            quad.x * inv_scale,
            quad.y * inv_scale,
            Color::new(WHITE.r, WHITE.g, WHITE.b, opacity),
            DrawTextureParams {
                dest_size: Some(macroquad::math::vec2(
                    quad.w * inv_scale,
                    quad.h * inv_scale,
                )),
                ..Default::default()
            },
        );
    }
    unsafe {
        macroquad::window::get_internal_gl().flush();
    }
}

fn physical_size() -> (u32, u32) {
    let (width, height) = miniquad::window::screen_size();
    (
        width.max(1.0).round() as u32,
        height.max(1.0).round() as u32,
    )
}

fn write_bench_csv(samples: &[Sample]) {
    let mut output = String::with_capacity(32 + samples.len() * 32);
    output.push_str("phase,elapsed_ms,draw_us\n");
    for sample in samples {
        let _ = writeln!(
            output,
            "{},{:.3},{}",
            sample.phase.as_str(),
            sample.elapsed_ms,
            sample.draw_us
        );
    }
    let mut stdout = std::io::stdout().lock();
    let _ = stdout.write_all(output.as_bytes());
    let _ = stdout.flush();
}

#[macroquad::main(window_conf)]
async fn main() {
    let config = Config::from_args();
    let mut scene = Scene::new();
    let textures = upload_images(&scene.images);
    let timer = FrameTimer::start();
    let mut animation = Animation::default();
    let mut bench_start = None;
    let mut bench_limits = None;
    let mut samples = Vec::new();

    loop {
        let now = Instant::now();

        if is_key_pressed(KeyCode::Escape) {
            timer.stop();
            if config.bench {
                write_bench_csv(&samples);
            }
            return;
        }
        if !config.bench && is_key_pressed(KeyCode::Space) {
            animation.toggle(now);
            if animation.playing {
                if let Some(start) = animation.segment_start {
                    timer.run_grid(start, None);
                }
            } else {
                timer.pause();
            }
        }

        let (phase, seconds) = if config.bench {
            if bench_start.is_none() {
                let active_at = now + BENCH_PHASE;
                let end = active_at + BENCH_PHASE;
                bench_start = Some(now);
                bench_limits = Some((active_at, end));
                timer.run_grid(active_at, Some(end));
            }
            let (active_at, end) = bench_limits.expect("bench limits are initialized");
            if now >= end {
                write_bench_csv(&samples);
                timer.stop();
                return;
            }
            if now >= active_at {
                (
                    Phase::Active,
                    now.saturating_duration_since(active_at).as_secs_f32(),
                )
            } else {
                (Phase::Idle, 0.0)
            }
        } else {
            (Phase::Idle, animation.seconds(now))
        };

        let (width, height) = physical_size();
        let quads = scene.frame(width, height, seconds);
        let draw_start = Instant::now();
        render_quads(&textures, &quads, miniquad::window::dpi_scale());
        let draw_us = draw_start.elapsed().as_micros();

        if config.bench {
            let start = bench_start.expect("bench start is initialized");
            samples.push(Sample {
                phase,
                elapsed_ms: now.saturating_duration_since(start).as_secs_f64() * 1000.0,
                draw_us,
            });
        }

        next_frame().await;
    }
}
