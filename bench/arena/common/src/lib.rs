use std::fmt::Write as FmtWrite;
use std::io::Write as IoWrite;
use std::sync::Arc;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

const BENCH_PHASE: Duration = Duration::from_secs(10);
const TARGET_HZ: u128 = 60;
const NANOS_PER_SECOND: u128 = 1_000_000_000;

pub mod scene;

#[derive(Clone, Debug)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Copy, Clone, Debug)]
pub struct Quad {
    pub image: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub opacity: f32,
}

pub trait Renderer: Sized {
    fn new(window: Arc<Window>, images: &[Image]) -> Self;

    fn draw(&mut self, width: u32, height: u32, quads: &[Quad]);
}

#[derive(Copy, Clone, Debug, Default)]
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

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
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

struct Bench {
    start: Instant,
    active_at: Instant,
    end: Instant,
    next_frame: Instant,
}

impl Bench {
    fn new(start: Instant) -> Self {
        let active_at = start + BENCH_PHASE;
        Self {
            start,
            active_at,
            end: active_at + BENCH_PHASE,
            next_frame: active_at,
        }
    }
}

#[derive(Default)]
struct Animation {
    playing: bool,
    offset: Duration,
    segment_start: Option<Instant>,
    next_frame: Option<Instant>,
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
            self.next_frame = None;
        } else {
            self.playing = true;
            self.segment_start = Some(now);
            self.next_frame = Some(now);
        }
    }

    fn advance(&mut self, now: Instant) {
        if self.playing {
            if let Some(start) = self.segment_start {
                self.next_frame = Some(next_tick_after(start, now));
            }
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

struct App<R> {
    config: Config,
    window: Option<Arc<Window>>,
    scene: Option<scene::Scene>,
    renderer: Option<R>,
    redraw_pending: bool,
    exited: bool,
    animation: Animation,
    bench: Option<Bench>,
    samples: Vec<Sample>,
}

impl<R: Renderer> App<R> {
    fn new(config: Config) -> Self {
        Self {
            config,
            window: None,
            scene: None,
            renderer: None,
            redraw_pending: false,
            exited: false,
            animation: Animation::default(),
            bench: None,
            samples: Vec::new(),
        }
    }

    fn request_redraw(&mut self) {
        if self.redraw_pending {
            return;
        }
        if let Some(window) = &self.window {
            window.request_redraw();
            self.redraw_pending = true;
        }
    }

    fn exit(&mut self, event_loop: &ActiveEventLoop) {
        if !self.exited {
            self.exited = true;
            event_loop.exit();
        }
    }

    fn toggle_animation(&mut self) {
        self.animation.toggle(Instant::now());
        self.request_redraw();
    }

    fn redraw(&mut self, event_loop: &ActiveEventLoop) {
        self.redraw_pending = false;
        if self.exited {
            return;
        }
        let Some(window) = self.window.clone() else {
            return;
        };
        let size = window.inner_size();
        if size.width == 0 || size.height == 0 {
            return;
        }
        let now = Instant::now();

        let (phase, seconds) = if self.config.bench {
            if self.bench.is_none() {
                self.bench = Some(Bench::new(now));
            }
            let bench = self.bench.as_ref().expect("bench state was initialized");
            if now >= bench.end {
                self.exit(event_loop);
                return;
            }
            if now >= bench.active_at {
                (
                    Phase::Active,
                    now.saturating_duration_since(bench.active_at).as_secs_f32(),
                )
            } else {
                (Phase::Idle, 0.0)
            }
        } else {
            (Phase::Idle, self.animation.seconds(now))
        };

        let quads = self
            .scene
            .as_mut()
            .expect("scene is initialized on resume")
            .frame(size.width, size.height, seconds);

        let draw_start = Instant::now();
        self.renderer
            .as_mut()
            .expect("renderer is initialized on resume")
            .draw(size.width, size.height, &quads);
        let draw_us = draw_start.elapsed().as_micros();

        if self.config.bench {
            let bench = self.bench.as_mut().expect("bench state was initialized");
            self.samples.push(Sample {
                phase,
                elapsed_ms: now.saturating_duration_since(bench.start).as_secs_f64() * 1000.0,
                draw_us,
            });
            if phase == Phase::Active {
                bench.next_frame = next_tick_after(bench.active_at, Instant::now());
            }
        } else if self.animation.playing {
            self.animation.advance(Instant::now());
        }
    }

    fn write_bench_csv(&self) {
        if !self.config.bench {
            return;
        }
        let mut output = String::with_capacity(32 + self.samples.len() * 32);
        output.push_str("phase,elapsed_ms,draw_us\n");
        for sample in &self.samples {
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
}

impl<R: Renderer> ApplicationHandler for App<R> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            self.request_redraw();
            return;
        }

        let size = if self.config.portrait {
            PhysicalSize::new(420, 820)
        } else {
            PhysicalSize::new(1120, 700)
        };
        let attributes = Window::default_attributes()
            .with_title("Ciacco Arena")
            .with_inner_size(size)
            .with_visible(true);
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .expect("failed to create arena window"),
        );
        let scene = scene::Scene::new();
        let renderer = R::new(window.clone(), &scene.images);

        self.window = Some(window);
        self.scene = Some(scene);
        self.renderer = Some(renderer);
        self.request_redraw();
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(window) = &self.window else {
            return;
        };
        if window.id() != window_id {
            return;
        }

        match event {
            WindowEvent::CloseRequested => self.exit(event_loop),
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed && !event.repeat =>
            {
                match event.physical_key {
                    PhysicalKey::Code(KeyCode::Escape) => self.exit(event_loop),
                    PhysicalKey::Code(KeyCode::Space) if !self.config.bench => {
                        self.toggle_animation();
                    }
                    _ => {}
                }
            }
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                self.request_redraw();
            }
            WindowEvent::ScaleFactorChanged { .. } => self.request_redraw(),
            WindowEvent::RedrawRequested => self.redraw(event_loop),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.exited || self.window.is_none() {
            event_loop.set_control_flow(ControlFlow::Wait);
            return;
        }

        let now = Instant::now();
        if self.config.bench {
            let Some(bench) = self.bench.as_ref() else {
                event_loop.set_control_flow(ControlFlow::Wait);
                return;
            };
            if now >= bench.end {
                self.exit(event_loop);
                return;
            }
            let deadline = if now < bench.active_at {
                bench.active_at
            } else {
                bench.next_frame
            };
            if now >= deadline {
                self.request_redraw();
                event_loop.set_control_flow(ControlFlow::Wait);
            } else {
                event_loop.set_control_flow(ControlFlow::WaitUntil(deadline));
            }
        } else if self.animation.playing {
            let deadline = self.animation.next_frame.unwrap_or(now);
            if now >= deadline {
                self.request_redraw();
                event_loop.set_control_flow(ControlFlow::Wait);
            } else {
                event_loop.set_control_flow(ControlFlow::WaitUntil(deadline));
            }
        } else {
            event_loop.set_control_flow(ControlFlow::Wait);
        }
    }
}

pub fn run<R: Renderer + 'static>() {
    let config = Config::from_args();
    let event_loop = EventLoop::new().expect("failed to create event loop");
    let mut app = App::<R>::new(config);
    let result = event_loop.run_app(&mut app);
    app.write_bench_csv();
    if let Err(error) = result {
        panic!("arena event loop failed: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedule_stays_on_a_monotonic_60_hz_grid() {
        let origin = Instant::now();
        let first = next_tick_after(origin, origin);
        assert_eq!(first, origin + Duration::from_nanos(1_000_000_000 / 60));

        let on_grid =
            origin + Duration::from_nanos(tick_time(1).try_into().expect("tick fits in u64"));
        assert_eq!(
            next_tick_after(origin, on_grid),
            origin + Duration::from_nanos(tick_time(2).try_into().expect("tick fits in u64"))
        );
    }
}
