//! Tratto: Ciacco's native 24-unit parametric icon set.
//!
//! Every glyph's still and action poses share the same control points. The
//! generator is pure and deterministic, so the renderer loads rest poses once
//! and evaluates action poses per frame only while a control is moving.

use std::f64::consts::{FRAC_1_SQRT_2, PI};

pub const VERSION: &str = "1.0.0";
pub const FALLBACK: &str = "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z";

/// All glyph names in `families` order, plus the shell's native `dislike`.
pub const ICON_NAMES: &[&str] = &[
    "home",
    "library",
    "artists",
    "album",
    "music",
    "lyrics",
    "genres",
    "list",
    "grid",
    "folder",
    "search",
    "queue",
    "heart",
    "play",
    "pause",
    "next",
    "prev",
    "shuffle",
    "repeat",
    "repeat-one",
    "volume",
    "volume-low",
    "volume-mute",
    "eq",
    "timer",
    "clock",
    "sleep",
    "settings",
    "sliders-horizontal",
    "palette",
    "scan",
    "refresh",
    "sync",
    "moon",
    "sun",
    "wifi",
    "radio",
    "sparkle",
    "arrow-left",
    "chevron-left",
    "chevron-right",
    "chevron-down",
    "expand",
    "floating",
    "more",
    "plus",
    "minimize",
    "maximize",
    "restore",
    "close",
    "edit",
    "check",
    "external",
    "trash",
    "upload",
    "download",
    "star",
    "info",
    "warning",
    "discord",
    "mood",
    "dislike",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GlyphAction {
    #[default]
    Idle,
    Hover,
    Press,
    Close,
    Choice,
}

impl GlyphAction {
    pub fn is_hover(self) -> bool {
        self == Self::Hover
    }

    pub fn is_idle(self) -> bool {
        self == Self::Idle
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlyphScore {
    pub action: GlyphAction,
    pub phase: f64,
    pub wave: f64,
    pub approach: f64,
    pub press: f64,
    pub release: f64,
    pub choice: f64,
}

impl GlyphScore {
    pub const NEUTRAL: Self = Self {
        action: GlyphAction::Idle,
        phase: 0.0,
        wave: 0.0,
        approach: 0.0,
        press: 0.0,
        release: 0.0,
        choice: 0.0,
    };
}

/// Stagger impulses across related strokes (queue, meters, three-dot menu).
pub fn pulse(t: f64, delay: f64) -> f64 {
    let x = ((t - delay) / 0.68).clamp(0.0, 1.0);
    (PI * x).sin()
}

/// A short wind-up, a dash and a longer coast.
pub fn takeoff(t: f64) -> f64 {
    if t < 0.18 {
        -2.25 * (PI * t / 0.36).sin()
    } else if t < 0.51 {
        1.625 - 3.875 * (PI * (t - 0.18) / 0.33).cos()
    } else {
        2.75 * (1.0 + (PI * (t - 0.51) / 0.49).cos())
    }
}

/// Each pause stem hops over its own footprint, staggered by `delay`.
pub fn hop(t: f64, delay: f64) -> f64 {
    let x = ((t - delay) / 0.62).clamp(0.0, 1.0);
    if x < 0.18 {
        -0.34 * (PI * x / 0.18).sin()
    } else {
        (PI * (x - 0.18) / 0.82).sin()
    }
}

/// Whole-glyph rotation in degrees, applied around the 24-unit grid centre.
pub fn turn_angle(icon: &str, score: &GlyphScore) -> f64 {
    let h = score.approach;
    let p = score.press;
    let r = score.release;
    let ease = 1.0 - (1.0 - score.phase).powi(3);
    let pressed = score.action == GlyphAction::Press;
    match icon {
        "repeat" | "repeat-one" => {
            if pressed {
                360.0 * ease
            } else {
                -18.0 * h + 10.0 * r
            }
        }
        "sync" | "refresh" => {
            if pressed {
                360.0 * ease
            } else {
                -36.0 * h + 50.0 * r
            }
        }
        "sun" => 24.0 * h + 90.0 * p - 15.0 * r,
        "moon" => -12.0 * h - 24.0 * p + 7.0 * r,
        "genres" => -17.0 * h + 24.0 * p + 10.0 * r,
        "star" => -13.0 * h + 24.0 * p - 9.0 * r,
        "palette" => -17.0 * h + 22.0 * p,
        "plus" => -12.0 * h + 16.0 * p - 9.0 * r,
        "close" => 7.0 * h - 9.0 * p + 5.0 * r,
        "album" => {
            if pressed {
                360.0 * ease
            } else {
                -24.0 * h
            }
        }
        _ => 0.0,
    }
}

/// Rest pose (neutral score). Unknown names return `None`.
pub fn rest(icon: &str) -> Option<String> {
    has(icon).then(|| draw(icon, &GlyphScore::NEUTRAL))
}

pub fn has(icon: &str) -> bool {
    ICON_NAMES.contains(&icon)
}

pub fn draw(icon: &str, g: &GlyphScore) -> String {
    match icon {
        "home" | "library" | "artists" | "album" | "music" | "lyrics" | "genres" | "list"
        | "grid" | "folder" | "search" => collection(icon, g),
        "queue" | "heart" | "play" | "pause" | "next" | "prev" | "shuffle" | "repeat"
        | "repeat-one" | "volume" | "volume-low" | "volume-mute" | "eq" | "timer" | "clock"
        | "sleep" => deck(icon, g),
        "settings" | "sliders-horizontal" | "palette" | "wifi" | "radio" | "scan" | "refresh"
        | "sync" | "moon" | "sun" | "sparkle" => tools(icon, g),
        "arrow-left" | "chevron-left" | "chevron-right" | "chevron-down" | "expand"
        | "floating" | "more" | "plus" => route(icon, g),
        "close" | "minimize" | "maximize" | "restore" => system(icon, g),
        "edit" | "check" | "external" | "trash" | "upload" | "download" | "star" => {
            actions(icon, g)
        }
        "info" | "warning" | "discord" | "mood" | "dislike" => signals(icon, g),
        _ => FALLBACK.to_owned(),
    }
}

fn js_round(value: f64) -> f64 {
    (value + 0.5).floor()
}

fn n(value: f64) -> String {
    let rounded = js_round(100.0 * value) / 100.0;
    if rounded == 0.0 {
        "0".to_owned()
    } else {
        format!("{rounded}")
    }
}

pub fn pt(x: f64, y: f64) -> String {
    format!("{} {}", n(x), n(y))
}

fn circle(x: f64, y: f64, r: f64) -> String {
    format!(
        "M{}a{} 0 1 0 0 {}a{} 0 1 0 0 {}z",
        pt(x, y - r),
        pt(r, r),
        n(2.0 * r),
        pt(r, r),
        n(-2.0 * r)
    )
}

fn tile(x: f64, y: f64, w: f64, h: f64, r: f64) -> String {
    // Continuous corners stay round when a fingertip presses them inwards.
    format!(
        "M{}h{}q{} {}v{}q{} {}h{}q{} {}v{}q{} {}z",
        pt(x + r, y),
        n(w - 2.0 * r),
        pt(r, 0.0),
        pt(r, r),
        n(h - 2.0 * r),
        pt(0.0, r),
        pt(-r, r),
        n(2.0 * r - w),
        pt(-r, 0.0),
        pt(-r, -r),
        n(2.0 * r - h),
        pt(0.0, -r),
        pt(r, -r)
    )
}

fn dot(x: f64, y: f64) -> String {
    format!("M{}h.23", pt(x - 0.115, y))
}

fn ripple(x: f64, length: f64, bow: f64) -> String {
    format!(
        "M{}q{} {}",
        pt(x, 12.0 - length),
        pt(bow, length),
        pt(0.0, 2.0 * length)
    )
}

fn corners(edge: f64, size: f64) -> String {
    let far = 24.0 - edge;
    format!(
        "M{}H{}v{}M{}H{}v{}M{}H{}v{}M{}H{}v{}",
        pt(edge + size, edge),
        n(edge),
        n(size),
        pt(far - size, edge),
        n(far),
        n(size),
        pt(edge + size, far),
        n(edge),
        n(-size),
        pt(far - size, far),
        n(far),
        n(-size)
    )
}

// The porch opens, record jackets lift from a shelf, two singers answer,
// and a needle catches the light on a rotating groove.
fn collection(icon: &str, g: &GlyphScore) -> String {
    let (h, p, r, t) = (g.approach, g.press, g.release, g.phase);
    let swing = h - p + 0.65 * r;
    match icon {
        "home" => {
            let roof = 3.15 - 1.65 * h + 1.55 * p;
            let door = 14.0 - 3.5 * h + 2.0 * p;
            format!(
                "M2.5 {}L{}Q{} {}L21.5 {}M5 9.5V18Q5 20.6 7.7 20.6H9.5V{}q0 -2.4 2.5 -2.4t2.5 2.4V20.6H16.3Q19 20.6 19 18V9.5",
                n(11.0 - 1.4 * h),
                pt(10.55, roof + 0.65),
                pt(12.0, roof - 0.65),
                pt(13.45, roof + 0.65),
                n(11.0 - 1.4 * h),
                n(door + 1.8)
            )
        }
        "library" => {
            let lift = 3.3 * h - 1.4 * p;
            let lean = 1.5 * swing;
            format!(
                "M3.2 5.7Q3.2 4 5 4H6Q7.8 4 7.8 5.7V20H3.2ZM3.2 15.7H7.8M11.5 {}V{}M{}l3.2 -.85L{}l-3.2 .85Z",
                n(6.7 - lift),
                n(20.0 - lift),
                pt(15.1 - lean, 5.3 + p),
                pt(21.7 + 0.7 * lean, 19.1)
            )
        }
        "artists" => {
            let lead = -2.0 * h + 1.75 * p;
            let echo = 1.75 * h - 1.9 * p;
            format!(
                "{}M2.8 20.4C2.8 {} 15.2 {} 15.2 20.4M16 {}c4.7 0 4.7 5.9 0 5.9M17 {}Q21.3 {} 21.3 19.5",
                circle(9.0, 7.45 + lead, 3.55),
                n(12.0 + 0.9 * lead),
                n(12.0 + 0.9 * lead),
                n(5.25 + echo),
                n(14.6 + 0.7 * echo),
                n(15.0 + 0.9 * echo)
            )
        }
        "album" => {
            let spread = 0.8 * h - 0.65 * p;
            let mut out = circle(12.0, 12.0, 9.45);
            out.push_str(&circle(12.0, 12.0, 2.15 + spread));
            out.push_str(&format!(
                "M6 11Q6.9 6.75 {}M18 13Q17 17.5 {}",
                pt(11.0 + 3.0 * h, 6.1),
                pt(13.0 - 3.0 * p, 17.9)
            ));
            out
        }
        "music" => {
            let a = 17.55 - 3.3 * swing;
            let b = 15.25 + 1.9 * swing;
            format!(
                "M9 {}V{}q0 -1.6 1.68 -2L18 {}q2 -.5 2 1.65V{}M9 {}c0 3.6 -6.3 4.35 -6.3 .6s6.3 -4.2 6.3 -.6zM20 {}c0 3.6 -6.3 4.35 -6.3 .6s6.3 -4.2 6.3 -.6z",
                n(a),
                n(7.8 - 1.8 * h),
                n(4.15 + 1.3 * swing),
                n(b),
                n(a),
                n(b)
            )
        }
        "lyrics" => {
            let tail = 20.65 + 0.95 * h - 3.6 * p - 4.1 * r;
            format!(
                "M7 3.5H17Q21.2 3.5 21.2 7.65V12.5Q21.2 16.8 17 16.8H{}L{}V16.5Q2.8 15.8 2.8 12.4V7.65Q2.8 3.5 7 3.5ZM7.15 8H{}M7.15 12.25H{}",
                n(10.3 + 2.0 * swing),
                pt(5.7 + h, tail),
                n(16.6 - 4.3 * h + 1.1 * p - 5.7 * r),
                n(13.0 + 4.0 * h - 2.0 * p - 2.7 * r)
            )
        }
        "genres" => {
            // The little eyelet holds the corner as a paper tag pivots.
            let swing_x = 1.8 * h - 1.3 * p;
            format!(
                "M4.6 3.45H{}Q{} {}L20.5 12.5Q21.55 13.55 20.45 14.65L14.5 20.55Q13.5 21.6 12.4 20.5L4.1 {}Q3.35 {} 3.35 {}V4.9Q3.35 3.45 4.6 3.45ZM7.8 7.9h.45",
                n(10.5 + swing_x),
                pt(11.7 + swing_x, 3.45),
                pt(12.45 + swing_x, 4.2),
                n(12.3 + swing_x),
                n(11.5 + swing_x),
                n(10.55 + swing_x)
            )
        }
        "folder" => {
            // A folder with a separate lip. The back never leaves the shelf.
            let x = 4.5 + 2.4 * h - 1.3 * p + 0.7 * r;
            let y = 10.0 - 2.3 * h + 3.0 * p - 1.3 * r;
            format!(
                "M3.05 17.8V6.8Q3.05 4.6 5.15 4.6H9L11.6 7H18.6Q20.4 7 20.4 8.7V{}M3.05 17.8L{}q.15 -1 1.3 -1H20.75q1.15 0 .95 1.1L20.5 17.8Q20.2 19.7 18.45 19.7H5Q3 19.7 3.05 17.8Z",
                n(y.max(8.7)),
                pt(x - 0.7, y + 1.0)
            )
        }
        "list" => {
            let mut lines = String::new();
            for i in 0..3 {
                let pulse = if g.action.is_hover() {
                    pulse(t, 0.15 * i as f64)
                } else {
                    0.0
                };
                let y = 12.0 + (i as f64 - 1.0) * (6.0 + p - 2.2 * r);
                let right = if i == 2 { 14.5 } else { 20.5 }
                    + if i == 2 { 5.0 } else { -5.0 } * pulse
                    - 3.0 * r;
                lines.push_str(&format!("M{}H{}", pt(3.5 + 2.0 * p, y), n(right)));
            }
            lines
        }
        "grid" => {
            let mut squares = String::new();
            for i in 0..4 {
                let ease = if g.action.is_hover() {
                    pulse(t, 0.09 * i as f64)
                } else {
                    0.0
                };
                let offset = 1.45 * ease - 0.6 * p + 0.7 * r;
                let x = if i % 2 == 1 {
                    13.75 + offset
                } else {
                    3.35 - offset
                };
                let y = if i > 1 { 13.75 + offset } else { 3.35 - offset };
                squares.push_str(&tile(x, y, 6.9, 6.9, 1.72 + 1.65 * p));
            }
            squares
        }
        "search" => {
            let x = 10.25 - 1.7 * h + 1.85 * p + 1.6 * r;
            let y = 10.25 - 0.7 * h + 1.9 * p - 1.8 * r;
            let radius = 6.9 + 1.1 * h - 1.15 * p;
            let d = radius * FRAC_1_SQRT_2;
            let mut out = format!("{}M{}L20.75 20.75", circle(x, y, radius), pt(x + d, y + d));
            if h > 0.08 {
                out.push_str(&format!(
                    "M{}q.5 -2.6 {}",
                    pt(x - 4.0, y - 0.7),
                    pt(3.2 * h, -3.0 * h)
                ));
            }
            out
        }
        _ => FALLBACK.to_owned(),
    }
}

fn deck(icon: &str, g: &GlyphScore) -> String {
    let (h, p, r, t) = (g.approach, g.press, g.release, g.phase);
    match icon {
        "queue" => {
            // Three leaves, a shorter bottom edge, one spine. Keep all three
            // roots ordered even when the tips spread or the stack folds up.
            let hinge = 5.95 - 1.45 * h - 2.0 * p - 2.4 * r;
            let spread = 6.4 + 4.6 * h + 5.0 * p - 2.9 * r;
            let mut leaves = String::new();
            for i in 0..3 {
                let beat = if g.action.is_hover() {
                    pulse(t, 0.15 * i as f64)
                } else {
                    0.0
                };
                let y = 12.0 + (i as f64 - 1.0) * hinge;
                let end = 12.0 + (i as f64 - 1.0) * spread;
                let tip = 20.65 + (if i == 1 { 2.85 } else { 0.65 }) * h + 2.0 * p
                    - 3.7 * r
                    - if i == 2 { 3.0 * (1.0 - h) } else { 0.0 };
                leaves.push_str(&format!(
                    "M{}h{}M{}Q{} {}",
                    pt(3.5 - p, y),
                    n(1.55 + 1.6 * beat),
                    pt(9.5 + 0.9 * beat - 1.5 * p - r, y),
                    pt(14.0 + p, y),
                    pt(tip, end)
                ));
            }
            leaves
        }
        "heart" => {
            // One contour for outline, fill and the outgoing echo. The central
            // notch stays open on a 15 px row even during the wind-up.
            let breath = h * (0.65 - 0.88 * (t * PI * 4.0).cos()) - 1.1 * p;
            let l = 4.25 - breath;
            let top = 5.0 - 1.24 * breath;
            format!(
                "M12 {}C{} {} {}C{} {} 12 7.6C{} {} {}C{} 14 19 12 {}Z",
                n(20.0 + 0.65 * breath),
                pt(10.0, 19.0),
                pt(l, 15.0),
                pt(l, 10.0),
                pt(l, top),
                pt(9.75, top - 1.4),
                pt(14.25, top - 1.4),
                pt(24.0 - l, top),
                pt(24.0 - l, 10.0),
                pt(24.0 - l, 15.0),
                n(20.0 + 0.65 * breath)
            )
        }
        "play" => {
            let flight = if g.action.is_hover() { takeoff(t) } else { 0.0 };
            let velocity = flight.max(0.0) / 5.5;
            let x = 7.35 + flight - 3.0 * p + r;
            let a = n(x - 3.2);
            let mut out = format!(
                "M{}q0 -1.85 1.6 -.92l11.1 6.63q1.85 1.14 0 2.28l-11.1 6.63q-1.6 .93 -1.6 -.92Z",
                pt(x, 5.15)
            );
            if velocity > 0.01 {
                out.push_str(&format!(
                    "M{a} 8h-{}v1.6H{a}ZM{a} 12h-{}v1.6H{a}ZM{a} 16h-{}v1.6H{a}Z",
                    n(6.0 * velocity),
                    n(9.0 * velocity),
                    n(6.0 * velocity)
                ));
            }
            out
        }
        "pause" => {
            let a = if g.action.is_hover() {
                hop(t, 0.0)
            } else {
                0.0
            };
            let b = if g.action.is_hover() {
                hop(t, 0.38)
            } else {
                0.0
            };
            let mut out = format!(
                "{}{}",
                tile(
                    6.0,
                    3.0 - 5.0 * a + 6.0 * p,
                    5.0,
                    18.0 - 1.5 * a - 6.0 * p,
                    1.25
                ),
                tile(
                    13.0,
                    3.0 - 5.0 * b + 6.0 * p,
                    5.0,
                    18.0 - 1.5 * b - 6.0 * p,
                    1.25
                )
            );
            if a > 0.23 {
                out.push_str(&tile(8.5 - 2.0 * a, 21.3, 4.0 * a, 1.5 * a, 0.55 * a));
            }
            if b > 0.23 {
                out.push_str(&tile(15.5 - 2.0 * b, 21.3, 4.0 * b, 1.5 * b, 0.55 * b));
            }
            out
        }
        "timer" => {
            if g.action.is_idle() {
                return "M10 2h4M12 14l3-3M12 6a8 8 0 1 0 0 16 8 8 0 0 0 0-16z".to_owned();
            }
            let angle = -0.25 * PI + 2.9 * p - 2.45 * r + 1.45 * g.choice;
            format!(
                "M10 {}h4M12 14L{}{}",
                n(2.0 + 1.9 * g.choice - 0.8 * p),
                pt(12.0 + 4.24 * angle.cos(), 14.0 + 4.24 * angle.sin()),
                circle(12.0, 14.0, 8.0)
            )
        }
        "prev" | "next" => {
            // The wedge and its stop are two pieces: wind back, catch, release.
            let sign = if icon == "next" { 1.0 } else { -1.0 };
            let x = 12.0 + sign * (-7.9 - 2.1 * h + 3.0 * p - 1.4 * r);
            let stop = 12.0 + sign * (7.0 + 1.9 * h + 2.7 * p - 1.85 * r);
            format!(
                "M{}q{} {}l{}q{} 0 2l{}q{} {}Z{}",
                pt(x, 5.65),
                pt(0.0, -1.7),
                pt(1.55 * sign, -0.8),
                pt(9.5 * sign, 6.15),
                pt(1.5 * sign, 1.0),
                pt(-9.5 * sign, 6.15),
                pt(-1.55 * sign, 0.9),
                pt(-1.55 * sign, -0.8),
                tile(
                    stop - 1.45,
                    3.95 - 0.85 * h + 2.0 * p,
                    2.9,
                    16.1 + 1.7 * h - 4.0 * p,
                    1.4
                )
            )
        }
        "shuffle" => {
            // Leave a cut of negative space at the crossover: two independent tapes.
            let gap = 5.8 + 1.3 * h - 1.7 * p;
            let upper = 12.0 - gap;
            let lower = 12.0 + gap;
            let tip = 21.0 - 2.8 * h + 1.1 * p;
            format!(
                "M2.8 17.8H4Q6.7 17.8 {}L{}Q15 {} 17 {}H{}m-3.1 -3.2 3.1 3.2-3.1 3.2M2.8 6.2H4Q6.8 6.2 {}M{}Q14.6 {} 17 {}H{}m-3.1 -3.2 3.1 3.2-3.1 3.2",
                pt(8.55 + 1.7 * p, 14.6),
                pt(13.4, upper + 2.95),
                n(upper),
                n(upper),
                n(tip),
                pt(8.3, 9.3 + h),
                pt(13.1 + 1.2 * h, lower - 3.0),
                n(lower),
                n(lower),
                n(tip)
            )
        }
        "repeat" | "repeat-one" => {
            let upper = 20.5 - 4.2 * h + 1.35 * r;
            let lower = 24.0 - upper;
            format!(
                "M3.4 11Q3.4 6.35 8.1 6.35H{}m-3.1 -3.2 3.1 3.2-3.1 3.2M20.6 13Q20.6 17.65 15.9 17.65H{}m3.1 -3.2-3.1 3.2 3.1 3.2{}",
                n(upper),
                n(lower),
                if icon == "repeat-one" {
                    "M10.5 10.8l1.8 -1.1v4.7"
                } else {
                    ""
                }
            )
        }
        "volume" | "volume-low" | "volume-mute" => {
            let y = 6.05 - 1.65 * h + 1.7 * p - 0.8 * r;
            let speaker = format!(
                "M3.35 9.5H6.9L{}Q12.6 {} 12.6 {}V{}Q12.6 {} 11.55 {}L6.9 14.5H3.35Q2.6 14.5 2.6 13.75V10.25Q2.6 9.5 3.35 9.5Z",
                pt(11.55, y),
                n(y - 0.8),
                n(y + 0.55),
                n(23.45 - y),
                n(24.8 - y),
                n(24.0 - y)
            );
            if icon == "volume-mute" {
                let a = 2.34 + h - 0.93 * p - 1.35 * r;
                return format!(
                    "{speaker}M{}l{}M{}l{}",
                    pt(18.8 - a, 12.0 - a),
                    pt(2.0 * a, 2.0 * a),
                    pt(18.8 + a, 12.0 - a),
                    pt(-2.0 * a, 2.0 * a)
                );
            }
            let first = 15.95 + 0.8 * h - 0.35 * p - 1.15 * r;
            let second = 18.75 + 1.5 * h - 0.3 * p - 1.8 * r;
            let mut out = format!("{speaker}{}", ripple(first, 3.1 + 0.8 * h - p, 3.4 + h));
            if icon != "volume-low" {
                out.push_str(&ripple(second, 5.95 + 1.65 * h - 2.0 * p, 5.1 - 0.5 * p));
            }
            out
        }
        "eq" => {
            // Vertical stems and solid crossbars distinguish the mixer from settings.
            let mut bars = String::new();
            for i in 0..3 {
                let sign = if i == 1 { -1.0 } else { 1.0 };
                let beat = if g.action.is_hover() {
                    pulse(t, 0.15 * i as f64)
                } else {
                    0.0
                };
                let base = [8.3, 15.4, 10.15][i];
                let at = base + sign * (5.2 * beat + 1.9 * p - 3.0 * r);
                let x = 5.05 + 6.95 * i as f64;
                bars.push_str(&format!(
                    "M{}V{}M{}V21M{}h4.3",
                    pt(x, 3.0),
                    n(at - 2.7),
                    pt(x, at),
                    pt(x - 2.15, at)
                ));
            }
            bars
        }
        "sleep" => {
            // A resting eyelid wakes, blinks shut, then settles on dismissal.
            // This is distinct from the stopwatch used by the sleep menu.
            let lid = 15.7 - 8.3 * h + 2.65 * p - 1.85 * r;
            let lash = 3.4 - 1.9 * h + p;
            format!(
                "M3 10Q12 {} 21 10M6.7 {}l-2 {}M12 {}v{}M17.3 {}l2 {}",
                n(lid + 2.3),
                n(10.0 + (lid - 7.7) * 0.3267),
                n(lash),
                n((12.3 + lid) / 2.0),
                n(lash + 0.95),
                n(10.0 + (lid - 7.7) * 0.3267),
                n(lash)
            )
        }
        "clock" => {
            let angle = 2.7 * p - 2.5 * r + 1.75 * h;
            format!(
                "{}M{}L12 12l3.1 1.95",
                circle(12.0, 12.0, 8.75),
                pt(12.0 + 4.55 * angle.sin(), 12.0 - 4.55 * angle.cos())
            )
        }
        _ => FALLBACK.to_owned(),
    }
}

fn tools(icon: &str, g: &GlyphScore) -> String {
    let (h, p, r) = (g.approach, g.press, g.release);
    match icon {
        "settings" => {
            let travel = 6.0 * h + 2.0 * p - 1.9 * r;
            let a = 8.0 + travel;
            let b = 16.0 - travel;
            format!(
                "M2.65 7.2H{}{}M{}H21.35M2.65 16.8H{}{}M{}H21.35",
                n(a - 2.55),
                circle(a, 7.2, 2.55),
                pt(a + 2.55, 7.2),
                n(b - 2.55),
                circle(b, 16.8, 2.55),
                pt(b + 2.55, 16.8)
            )
        }
        "sliders-horizontal" => {
            let mut channels = String::new();
            for i in 0..3 {
                let beat = if g.action.is_hover() {
                    pulse(g.phase, 0.15 * i as f64)
                } else {
                    0.0
                };
                let x = [8.0, 15.6, 10.5][i]
                    + if i == 1 { -1.0 } else { 1.0 } * (4.15 * beat + 2.4 * p - 1.45 * r);
                let y = 5.0 + 7.0 * i as f64;
                channels.push_str(&format!(
                    "M{}H{}{}M{}H21",
                    pt(3.0, y),
                    n(x - 1.8),
                    circle(x, y, 1.8),
                    pt(x + 1.8, y)
                ));
            }
            channels
        }
        "palette" => {
            let scoop = 1.55 * h - 1.2 * p - 2.45 * r;
            format!(
                "M12.25 2.85C6.7 2.85 2.65 6.75 2.65 12.05S6.85 21.1 11.6 21.1C14.8 21.1 15.3 19.7 {}Q{} 16.25 15.35C24.4 14.9 21.6 2.85 12.25 2.85Z{}{}{}{}",
                pt(14.25 + scoop, 18.1),
                pt(12.5 + scoop, 15.65),
                dot(7.0 - h, 11.4 + p),
                dot(10.4, 7.25 - h),
                dot(15.0 + h, 7.75 + p),
                dot(8.9, 16.1 + h)
            )
        }
        "wifi" => {
            let d = 1.9 * h - 2.0 * p + 0.9 * r;
            format!(
                "M{}q{} {}M5.65 {}q6.35 -5.55 12.7 0M8.8 {}q3.2 -2.7 6.4 0{}",
                pt(2.5 - 0.4 * h, 8.0 - d),
                pt(9.5 + 0.4 * h, -8.2),
                pt(19.0 + 0.8 * h, 0.0),
                n(12.0 - 0.62 * d),
                n(15.95 - 0.35 * d),
                dot(12.0, 19.7 + h)
            )
        }
        "radio" => {
            let shift = 1.25 * h - 1.7 * p + 0.8 * r;
            format!(
                "{}{}{}{}{}",
                ripple(4.9 - shift, 7.1 + h, -5.5),
                ripple(8.2 - 0.55 * shift, 4.25 + 0.5 * h, -3.35),
                ripple(15.8 + 0.55 * shift, 4.25 + 0.5 * h, 3.35),
                ripple(19.1 + shift, 7.1 + h, 5.5),
                circle(12.0, 12.0, 0.52 + 0.7 * p)
            )
        }
        "scan" => {
            let y = 12.0 + 5.55 * g.wave * (2.0 * PI * g.phase + 2.0 * p).sin() + 2.0 * h;
            format!(
                "{}M{}h{}",
                corners(3.5 + 0.85 * p, 4.0),
                pt(6.6 - 0.9 * h, y),
                n(10.8 + 1.8 * h)
            )
        }
        "refresh" => {
            let x = 19.85 - 1.7 * h + 1.1 * p;
            format!(
                "M{}C18.6 2.65 8.65 .4 4.5 7.25C.25 14.4 7.1 23 15 19.8Q17.1 19.1 {}M{}l-1.15 5.45-5.2-1.05",
                pt(x, 10.8),
                pt(18.85 + h, 16.35 - 2.0 * p),
                pt(x + 1.15, 5.35)
            )
        }
        "sync" => {
            let y = 10.2 - 2.4 * h + 1.8 * r;
            format!(
                "M3.05 10.25C4.55 2.6 16.4 .75 20.2 {}M15.3 {}h4.9v-4.9M20.95 13.75C19.45 21.4 7.6 23.25 3.8 {}M8.7 {}H3.8v4.9",
                n(y),
                n(y),
                n(24.0 - y),
                n(24.0 - y)
            )
        }
        "moon" => {
            // The inside curve waxes; the outside contour remains the anchor.
            let phase = 2.25 * h - 3.35 * p;
            format!(
                "M10.1 3.3C.6 4.65 .55 18.75 10.15 20.6Q17.55 22.05 20.65 14.7C{} {} 10.1 3.3Z",
                pt(13.9 + phase, 16.05 + phase),
                pt(8.6 + phase, 10.15 + phase)
            )
        }
        "sun" => {
            let mut sun = circle(12.0, 12.0, 4.0 + 0.55 * h - 0.7 * p);
            for i in 0..8 {
                let a = PI * i as f64 / 4.0;
                let (x, y) = (a.cos(), a.sin());
                let length = 9.85 + (if i % 2 == 1 { -1.2 } else { 1.5 }) * h - p;
                let start = 7.1 + h - 1.9 * p;
                sun.push_str(&format!(
                    "M{}L{}",
                    pt(12.0 + x * start, 12.0 + y * start),
                    pt(12.0 + x * length, 12.0 + y * length)
                ));
            }
            sun
        }
        "sparkle" => {
            let tall = 9.65 + h - 2.35 * p - 2.75 * r;
            let wide = 8.65 - 1.3 * h + 1.25 * p - 2.0 * r;
            format!(
                "M{}Q13.05 10.8 {}Q13.05 13.2 {}Q10.95 13.2 {}Q10.95 10.8 {}Z",
                pt(12.0, 12.0 - tall),
                pt(12.0 + wide, 12.0),
                pt(12.0, 12.0 + tall),
                pt(12.0 - wide, 12.0),
                pt(12.0, 12.0 - tall)
            )
        }
        _ => FALLBACK.to_owned(),
    }
}

// Keep the arrow direction readable, even on manual scrub and quick reversal.
fn route(icon: &str, g: &GlyphScore) -> String {
    let (h, p, r) = (g.approach, g.press, g.release);
    let lean = 2.05 * h - 2.2 * p + 1.8 * r;
    match icon {
        "arrow-left" => {
            let left = 3.8 - lean;
            format!(
                "M{}H{}M{}L{}L{}",
                pt(20.6 - 0.5 * lean, 12.0),
                n(left),
                pt(10.8 - 0.35 * lean, 5.05),
                pt(left, 12.0),
                pt(10.8 - 0.35 * lean, 18.95)
            )
        }
        "chevron-left" | "chevron-right" => {
            let sign = if icon == "chevron-right" { 1.0 } else { -1.0 };
            let tip = 12.0 + sign * (3.55 + 1.65 * lean);
            let tail = 12.0 + sign * (-3.05 + 0.65 * lean);
            format!("M{}L{}L{}", pt(tail, 5.65), pt(tip, 12.0), pt(tail, 18.35))
        }
        "chevron-down" => format!(
            "M5.65 {}L12 {}L18.35 {}",
            n(9.05 + h + 1.7 * p - 1.1 * r),
            n(15.45 + 3.5 * h - 8.7 * p - 4.8 * r),
            n(9.05 + h + 1.7 * p - 1.1 * r)
        ),
        "expand" => corners(3.5 - 1.9 * h + 2.4 * p - 1.3 * r, 4.9 - 0.7 * h + p),
        "floating" => {
            let lift = 2.1 * h - 1.9 * p + 1.3 * r;
            format!(
                "{}M12 {}V20M8.75 20h6.5",
                tile(3.0 - 0.55 * h, 4.75 - lift, 18.0 + 1.1 * h, 11.7, 2.25),
                n(16.45 - lift)
            )
        }
        "more" => {
            let mut dots = String::new();
            for i in 0..3 {
                let hop = if g.action.is_hover() {
                    4.5 * pulse(g.phase, 0.15 * i as f64)
                } else {
                    0.0
                };
                let x = 12.0 + (i as f64 - 1.0) * (6.55 - 2.0 * p + 1.45 * r);
                let y = 12.0 - hop
                    + if i == 1 {
                        3.0 * p - 3.0 * r
                    } else {
                        -2.2 * p + 2.2 * r
                    };
                dots.push_str(&circle(x, y, 0.63 + 0.18 * g.wave));
            }
            dots
        }
        "plus" => format!(
            "M12 {}V{}M{}H{}",
            n(4.5 - 2.1 * h + 3.0 * p - r),
            n(19.5 + 2.1 * h - 3.0 * p + r),
            pt(4.5 + 1.25 * h - 1.6 * p, 12.0),
            n(19.5 - 1.25 * h + 1.6 * p)
        ),
        _ => FALLBACK.to_owned(),
    }
}

fn system(icon: &str, g: &GlyphScore) -> String {
    let (h, p, r) = (g.approach, g.press, g.release);
    match icon {
        "close" => {
            let a = 6.0 - 1.8 * h + 1.6 * p;
            let b = 6.0 + 1.1 * h - 1.55 * p;
            format!(
                "M{}L{}M{}L{}",
                pt(a, a),
                pt(24.0 - a, 24.0 - a),
                pt(24.0 - b, b),
                pt(b, 24.0 - b)
            )
        }
        "minimize" => {
            let y = 12.0 + 3.4 * h + 6.9 * p;
            format!(
                "M{}H{}",
                pt(4.8 + 1.8 * h + 2.4 * p, y),
                n(19.2 - 1.8 * h - 2.4 * p)
            )
        }
        "maximize" => {
            let d = 2.0 * h - 2.2 * p + 1.25 * r;
            tile(5.0 - d, 5.0 - d, 14.0 + 2.0 * d, 14.0 + 2.0 * d, 1.4)
        }
        "restore" => {
            let d = 1.45 * h - 1.7 * p;
            format!(
                "{}M{}q0 -1.2 1.3 -1.2h8.65q1.6 0 1.6 1.6v8.6q0 1.25 -1.2 1.25",
                tile(4.5 - d, 8.35 + d, 11.25, 11.25, 1.6),
                pt(8.3 + d, 5.35 - d)
            )
        }
        _ => FALLBACK.to_owned(),
    }
}

fn actions(icon: &str, g: &GlyphScore) -> String {
    let (h, p, r) = (g.approach, g.press, g.release);
    match icon {
        "trash" => {
            let lift = 4.4 * h - 1.8 * p + 1.35 * r;
            format!(
                "M3.6 7.5L{}M8.8 {}v-2.1q0 -1.1 1.1 -1.1l{}q1.1 0 1.1 1.1v2.1M5.7 8.1L6.6 18.9Q6.8 20.5 8.6 20.5H15.4Q17.2 20.5 17.4 18.9L18.3 8.1M10.05 {}V16.9M13.95 {}V16.9",
                pt(20.4, 7.5 - lift),
                n(7.5 - 0.31 * lift),
                pt(4.2, -0.25 * lift),
                n(11.4 + 3.0 * p - 2.5 * r),
                n(11.4 + 3.0 * p - 2.5 * r)
            )
        }
        "edit" => {
            let x = 3.9 + 3.45 * h + 7.8 * p - 1.3 * r;
            let y = 20.1 - 2.0 * h - 3.1 * r;
            format!(
                "M{}l.95 -4.45L{}q1.05 -1.05 2.1 0l2 2q1.05 1.05 0 2.1L{}ZM{}l4 4{}",
                pt(x, y),
                pt(15.75 + 1.6 * h, 4.35 - 1.1 * p),
                pt(x + 4.45, y - 0.95),
                pt(13.7 + 1.9 * h, 6.5 - 1.15 * p),
                if g.wave > 0.03 {
                    format!("M3.9 20.1H{}", n(3.9 + 8.4 * h + 7.65 * p + 4.5 * r))
                } else {
                    String::new()
                }
            )
        }
        "check" => {
            let turn = 9.1 + 1.9 * h - p;
            format!(
                "M{}L{}L{}",
                pt(3.9 + 2.0 * h, 12.3 + p),
                pt(turn, 17.4 + 2.0 * p),
                pt(20.2 - 3.1 * h + 1.35 * p, 6.2 + 4.3 * h - 2.7 * p)
            )
        }
        "external" => {
            let flight = 1.65 * h - 2.5 * p;
            format!(
                "M10.35 6H6.8Q4 6 4 8.8V17.2Q4 20 6.8 20H15.2Q18 20 18 17.2V13.65M{}h6.2v6.2M{}L{}",
                pt(13.65 + flight, 4.15 - flight),
                pt(19.85 + flight, 4.15 - flight),
                pt(10.2 + 0.45 * flight, 13.8 - 0.45 * flight)
            )
        }
        "upload" | "download" => {
            let up = icon == "upload";
            let d = (if up { -1.0 } else { 1.0 }) * (1.75 * h + 2.6 * p - 1.4 * r);
            let y = (if up { 3.7 } else { 15.85 }) + d;
            let tip = if up { 5.1 } else { -5.1 };
            format!(
                "M{}V{}M{}L{}L{}M4 17.75Q4 20.5 6.6 20.5Q12 {} 17.4 20.5Q20 20.5 20 17.75",
                pt(12.0, (if up { 15.85 } else { 3.7 }) + d),
                n(y),
                pt(6.9, y + tip),
                pt(12.0, y),
                pt(17.1, y + tip),
                n(20.5 + 4.1 * p - 2.25 * r)
            )
        }
        "star" => {
            let mut star = String::new();
            for i in 0..10 {
                let i = i as f64;
                let radius = if (i as i32) % 2 == 1 {
                    4.95 + 0.9 * p - 0.7 * h
                } else {
                    9.95 + 1.15 * h - 1.75 * p
                };
                let angle = PI * (i / 5.0 - 0.5);
                star.push_str(&format!(
                    "{}{}",
                    if i > 0.0 { "L" } else { "M" },
                    pt(12.0 + radius * angle.cos(), 12.65 + radius * angle.sin())
                ));
            }
            star.push('Z');
            star
        }
        _ => FALLBACK.to_owned(),
    }
}

fn signals(icon: &str, g: &GlyphScore) -> String {
    let (h, p, r) = (g.approach, g.press, g.release);
    match icon {
        "info" => format!(
            "{}M10.75 {}h1.5V16.6{}",
            circle(12.0, 12.0, 9.15),
            n(11.05 + 1.9 * p - 1.2 * r),
            dot(12.15, 7.4 - 1.85 * h + 1.85 * p - 1.2 * r)
        ),
        "warning" => format!(
            "M10.55 4.55Q12 2.2 13.45 4.55L21 17.55Q22.4 20.1 19.5 20.1H4.5Q1.6 20.1 3 17.55ZM12 {}V{}{}",
            n(8.9 - 1.45 * h + 1.3 * p),
            n(12.7 - 0.8 * h + p),
            dot(12.0, 16.45 - 1.5 * h + 0.8 * p)
        ),
        "mood" | "discord" => {
            // Generic conversation badge, not an external service's logo.
            let chat = icon == "discord";
            let face = if chat {
                "M6.9 3.25H17.1Q21.05 3.25 21.05 7.2V13.15Q21.05 17.1 17 17.1H10.75L5.6 20.75V16.9Q2.95 16.1 2.95 13.15V7.2Q2.95 3.25 6.9 3.25Z".to_owned()
            } else {
                circle(12.0, 12.0, 9.35)
            };
            let eye = if chat { 8.35 } else { 10.05 };
            let smile = if chat { 12.15 } else { 14.7 };
            format!(
                "{face}{}M{}h{}M{}Q12 {} 15.15 {}",
                dot(8.55, eye - 1.5 * p),
                pt(15.45 - 1.5 * h, eye),
                n(0.23 + 2.3 * h),
                pt(8.85, smile),
                n(smile + 2.65 + 2.2 * h - 1.85 * p),
                n(smile)
            )
        }
        "dislike" => {
            // Native extra: a minus badge that squints on press and recovers.
            let left = 8.0 + 1.6 * p - 0.9 * r;
            let width = 8.0 - 2.4 * p + 1.4 * r;
            format!(
                "M21 12a9 9 0 1 1-18 0a9 9 0 1 1 18 0M{} 12h{}",
                n(left),
                n(width)
            )
        }
        _ => FALLBACK.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn score(action: GlyphAction, phase: f64) -> GlyphScore {
        let wave = if action == GlyphAction::Idle {
            0.0
        } else {
            (PI * phase).sin()
        };
        GlyphScore {
            action,
            phase,
            wave,
            approach: if action == GlyphAction::Hover {
                wave
            } else {
                0.0
            },
            press: if action == GlyphAction::Press {
                wave
            } else {
                0.0
            },
            release: if action == GlyphAction::Close {
                wave
            } else {
                0.0
            },
            choice: if action == GlyphAction::Choice {
                wave
            } else {
                0.0
            },
        }
    }

    #[test]
    fn every_glyph_has_a_clean_rest_pose() {
        for name in ICON_NAMES {
            let path = rest(name).unwrap_or_else(|| panic!("missing rest for {name}"));
            assert!(path.starts_with('M'), "{name}: {path}");
            assert!(!path.contains("NaN"), "{name}: {path}");
            assert!(!path.contains("inf"), "{name}: {path}");
            assert!(!path.contains("-0 "), "{name}: {path}");
            assert!(!path.contains("   "), "{name}: {path}");
        }
        assert!(rest("unknown").is_none());
        assert_eq!(draw("unknown", &GlyphScore::NEUTRAL), FALLBACK);
    }

    #[test]
    fn rest_poses_match_exported_reference() {
        let exported: Vec<(&str, &str)> = include_str!("glyphs.tsv")
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .collect();
        assert_eq!(exported.len(), ICON_NAMES.len());
        for (name, path) in exported {
            assert_eq!(rest(name).as_deref(), Some(path), "{name}");
        }
    }

    #[test]
    fn rest_poses_match_the_qt_reference() {
        let expected = [
            ("home", "M2.5 11L10.55 3.8Q12 2.5 13.45 3.8L21.5 11M5 9.5V18Q5 20.6 7.7 20.6H9.5V15.8q0 -2.4 2.5 -2.4t2.5 2.4V20.6H16.3Q19 20.6 19 18V9.5"),
            ("list", "M3.5 6H20.5M3.5 12H20.5M3.5 18H14.5"),
            ("search", "M10.25 3.35a6.9 6.9 0 1 0 0 13.8a6.9 6.9 0 1 0 0 -13.8zM15.13 15.13L20.75 20.75"),
            ("heart", "M12 20C10 19 4.25 15 4.25 10C4.25 5 9.75 3.6 12 7.6C14.25 3.6 19.75 5 19.75 10C19.75 15 14 19 12 20Z"),
            ("play", "M7.35 5.15q0 -1.85 1.6 -.92l11.1 6.63q1.85 1.14 0 2.28l-11.1 6.63q-1.6 .93 -1.6 -.92Z"),
            ("timer", "M10 2h4M12 14l3-3M12 6a8 8 0 1 0 0 16 8 8 0 0 0 0-16z"),
            ("close", "M6 6L18 18M18 6L6 18"),
            ("dislike", "M21 12a9 9 0 1 1-18 0a9 9 0 1 1 18 0M8 12h8"),
        ];
        for (name, path) in expected {
            assert_eq!(rest(name).as_deref(), Some(path), "{name}");
        }
    }

    #[test]
    fn every_glyph_has_its_own_motion() {
        for name in ICON_NAMES {
            let still = rest(name).unwrap();
            let mut moved = false;
            for action in [
                GlyphAction::Hover,
                GlyphAction::Press,
                GlyphAction::Close,
                GlyphAction::Choice,
            ] {
                for phase in [0.2, 0.45, 0.7, 0.9] {
                    if draw(name, &score(action, phase)) != still {
                        moved = true;
                        break;
                    }
                }
            }
            let rotated = [0.2, 0.45, 0.7, 0.9].iter().any(|&phase| {
                turn_angle(name, &score(GlyphAction::Press, phase)).abs() > 0.01
                    || turn_angle(name, &score(GlyphAction::Hover, phase)).abs() > 0.01
            });
            assert!(moved || rotated, "{name} never leaves its rest pose");
        }
    }

    #[test]
    fn score_helpers_follow_the_qt_curves() {
        assert!((pulse(0.34, 0.0) - 1.0).abs() < 1e-9);
        assert_eq!(pulse(0.0, 0.2), 0.0);
        assert!((takeoff(0.51) - 5.5).abs() < 1e-6);
        assert!(takeoff(0.9) > 0.0 && takeoff(0.9) < 1.0);
        assert!(takeoff(0.05) < 0.0);
        // Qt's GlyphScore.takeoff rises through 0.3 on its way to the 5.5 peak.
        assert!(takeoff(0.3) > 0.0 && takeoff(0.3) < 1.0);
        assert!(takeoff(0.45) > 1.0);
        assert!((hop(1.0, 0.0)).abs() < 1e-9);
        assert!(hop(0.1, 0.0) < 0.0);
        let pressed = score(GlyphAction::Press, 0.5);
        assert!((turn_angle("repeat", &pressed) - 360.0 * 0.875).abs() < 1e-9);
        assert_eq!(turn_angle("close", &GlyphScore::NEUTRAL), 0.0);
    }
}
