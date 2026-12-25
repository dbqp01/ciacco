//! Temporary opt-in frame profiler used to attribute UI CPU cost.
//! Enable with `CIACCO_UI_PROFILE=1`; prints a line every 120 frames.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::Duration;

pub const TOTAL: usize = 0;
pub const APP_PRE: usize = 1;
pub const PREPARE_EFFECT: usize = 2;
pub const EFFECT_RENDER: usize = 3;
pub const VIEWS_DRAW: usize = 4;
pub const NOW_TOTAL: usize = 5;
pub const BACKDROP: usize = 6;
pub const EFFECT_DRAW: usize = 7;
pub const LEFT: usize = 8;
pub const TABS: usize = 9;
pub const LYRICS: usize = 10;
pub const QUEUE_TAB: usize = 11;
pub const ARTIST_TAB: usize = 12;
pub const SIDEBAR: usize = 13;
pub const MAIN_VIEW: usize = 14;
pub const PLAYBACK_BAR: usize = 15;
pub const QUEUE_DRAWER: usize = 16;
pub const SHELL: usize = 17;
pub const END_FRAME: usize = 18;
pub const POLL_PROGRESS: usize = 19;
pub const END_DRAW: usize = 20;
pub const PRESENT: usize = 21;
const N: usize = 22;

const NAMES: [&str; N] = [
    "total",
    "app_pre",
    "prepare_effect",
    "effect_render",
    "views_draw",
    "now_total",
    "backdrop",
    "effect_draw",
    "left",
    "tabs",
    "lyrics",
    "queue_tab",
    "artist_tab",
    "sidebar",
    "main_view",
    "playback_bar",
    "queue_drawer",
    "shell",
    "end_frame",
    "poll_progress",
    "end_draw",
    "present",
];

#[allow(clippy::declare_interior_mutable_const)]
const ZERO: AtomicU64 = AtomicU64::new(0);
static NANOS: [AtomicU64; N] = [ZERO; N];
static CALLS: [AtomicU64; N] = [ZERO; N];
static FRAMES: AtomicU64 = AtomicU64::new(0);
static ENABLED: OnceLock<bool> = OnceLock::new();

pub fn enabled() -> bool {
    *ENABLED.get_or_init(|| std::env::var_os("CIACCO_UI_PROFILE").is_some())
}

pub fn add(tag: usize, elapsed: Duration) {
    if enabled() {
        NANOS[tag].fetch_add(elapsed.as_nanos() as u64, Ordering::Relaxed);
        CALLS[tag].fetch_add(1, Ordering::Relaxed);
    }
}

pub fn frame(elapsed: Duration) {
    if !enabled() {
        return;
    }
    NANOS[TOTAL].fetch_add(elapsed.as_nanos() as u64, Ordering::Relaxed);
    CALLS[TOTAL].fetch_add(1, Ordering::Relaxed);
    let frames = FRAMES.fetch_add(1, Ordering::Relaxed) + 1;
    if !frames.is_multiple_of(120) {
        return;
    }
    let mut line = format!("PROFILE frames={frames}");
    for tag in 0..N {
        let calls = CALLS[tag].swap(0, Ordering::Relaxed);
        let nanos = NANOS[tag].swap(0, Ordering::Relaxed);
        if calls == 0 {
            continue;
        }
        let avg_us = nanos as f64 / calls as f64 / 1000.0;
        line.push_str(&format!(
            " {}={:.0}us x{:.2}",
            NAMES[tag],
            avg_us,
            calls as f64 / 120.0
        ));
    }
    eprintln!("{line}");
}
