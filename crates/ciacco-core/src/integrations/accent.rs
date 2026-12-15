//! Dynamic album cover accent color extraction and WCAG AA OKLCH theme ramp generation.

use std::collections::HashMap;
use std::path::Path;

use image::imageops::FilterType;
use image::DynamicImage;
use serde::{Deserialize, Serialize};

use crate::integrations::IntegrationsResult;
use crate::models::{AccentPalette, CoverAtmosphere};

/// At least this hue gap (OKLCH degrees) between logo part colours; closer hues
/// read as a rendering bug rather than a palette.
const MIN_PART_HUE_GAP: f64 = 30.0;
/// Below this OKLCH chroma a colour reads as gray and cannot be a part hue.
/// Mirrors `ACHROMATIC_CHROMA` in `src/lib/color.ts`.
const ACHROMATIC_CHROMA: f64 = 0.05;

/// Neutral theme ramp derived from an accent hue, clamped to WCAG AA contrast.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeRamp {
    pub bg: String,
    pub elevated: String,
    pub hero: String,
    pub text: String,
    pub text_secondary: String,
    pub muted: String,
    pub accent: String,
    pub accent_soft: String,
    pub on_accent: String,
    pub border: String,
    pub love: String,
    pub success: String,
}

/// Extract the cover palette (`#rrggbb`): the accent plus up to two further
/// distinct hues, for painting the logo's parts.
///
/// Returns `Ok(None)` safely when `artwork_path` is empty, missing, unreadable,
/// or purely monochrome/black/white.
pub fn extract_accent_palette(artwork_path: &str) -> IntegrationsResult<Option<AccentPalette>> {
    let trimmed = artwork_path.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }

    let path = Path::new(trimmed);
    if !path.is_file() {
        return Ok(None);
    }

    let img = match image::open(path) {
        Ok(img) => img,
        Err(err) => {
            log::debug!(
                "Could not open artwork '{}' for accent extraction: {}",
                trimmed,
                err
            );
            return Ok(None);
        }
    };

    Ok(extract_accent_palette_from_image(&img))
}

/// Extract the cover palette (`#rrggbb`) from an in-memory image.
///
/// Downsamples to 32x32, ignores transparent, near-black, near-white, and near-gray
/// pixels, then scores the ten most salient colour clusters: the winner is the
/// accent, and the next most salient clusters that sit at least
/// `MIN_PART_HUE_GAP` away in hue become `secondary`/`tertiary`.
pub fn extract_accent_palette_from_image(img: &DynamicImage) -> Option<AccentPalette> {
    let small = img.resize_exact(32, 32, FilterType::Triangle).to_rgba8();
    // A parallel role, sampled once from the same tiny image. In
    // particular it can "see" large low-light chromatic fields which
    // deliberately fail the interactive accent's legibility window.
    let mut atmosphere = [Pigment::default(); ATMOSPHERE_HUES];

    // 5-bit per channel quantization buckets: (r>>3, g>>3, b>>3) -> (count, sum_r, sum_g, sum_b)
    type ColorBuckets = HashMap<(u8, u8, u8), (u32, u64, u64, u64)>;
    let mut buckets: ColorBuckets = HashMap::new();

    let mut colorful_pixels: u64 = 0;
    let mut opaque_pixels: u64 = 0;

    for pixel in small.pixels() {
        let [r, g, b, a] = pixel.0;
        if a < 128 {
            continue;
        }
        opaque_pixels += 1;
        let (perceived_light, chroma, hue) = rgb_to_oklch(r, g, b);
        if (0.105..=0.925).contains(&perceived_light)
            && chroma >= 0.044
            && (perceived_light < 0.78 || chroma >= 0.075)
        {
            let count = a as f64 / 255.0;
            let bin = (hue / 10.0) as usize % ATMOSPHERE_HUES;
            atmosphere[bin].add_pixel(count, perceived_light, chroma, hue);
        }

        let (_h, _s, l) = rgb_to_hsl(r, g, b);
        // Absolute sRGB chroma: HSL saturation is inflated near white, so pale
        // paper/cream casts would otherwise pass as colourful.
        let spread = (r.max(g).max(b) as f32 - r.min(g).min(b) as f32) / 255.0;
        if !(0.14..=0.88).contains(&l) || spread < 0.15 {
            continue;
        }
        colorful_pixels += 1;

        let key = (r >> 3, g >> 3, b >> 3);
        let entry = buckets.entry(key).or_insert((0, 0, 0, 0));
        entry.0 += 1;
        entry.1 += r as u64;
        entry.2 += g as u64;
        entry.3 += b as u64;
    }

    // A tiny coloured logo must not paint a grayscale cover.
    if colorful_pixels * 100 < opaque_pixels * 6 {
        return None;
    }

    // The cover's ten most prominent colours, not just its single largest field.
    let mut candidates: Vec<(u32, u64, u64, u64)> = buckets.into_values().collect();
    candidates.sort_unstable_by_key(|a| std::cmp::Reverse(a.0));
    candidates.truncate(10);

    struct Candidate {
        rgb: (u8, u8, u8),
        chroma: f64,
        hue: f64,
        score: f64,
    }

    let mut scored: Vec<Candidate> = Vec::new();
    for (count, sum_r, sum_g, sum_b) in candidates {
        if count == 0 {
            continue;
        }
        let avg_r = (sum_r / count as u64) as u8;
        let avg_g = (sum_g / count as u64) as u8;
        let avg_b = (sum_b / count as u64) as u8;

        // Score in OKLCH, the space the front-end calibrates the accent in:
        // share keeps the accent recognisable as this cover, chroma rejects
        // washed-out fields that HSL calls saturated, and the window rejects
        // tones too dark or too pale to work as an interface colour.
        let (ok_l, ok_c, hue) = rgb_to_oklch(avg_r, avg_g, avg_b);
        let share = (count as f64 / colorful_pixels as f64).powf(0.55);
        let vividness = (ok_c / 0.16).clamp(0.05, 1.0);
        let light_window = (1.0 - (ok_l - 0.60).abs() / 0.42).clamp(0.10, 1.0);
        scored.push(Candidate {
            rgb: (avg_r, avg_g, avg_b),
            chroma: ok_c,
            hue,
            score: share * vividness * light_window,
        });
    }
    scored.sort_by(|a, b| b.score.total_cmp(&a.score));

    let accent = scored.first()?;
    let mut parts = vec![(accent.rgb, accent.hue)];
    for cand in &scored[1..] {
        if parts.len() == 3 {
            break;
        }
        if cand.chroma < ACHROMATIC_CHROMA {
            continue;
        }
        if parts
            .iter()
            .all(|(_, hue)| hue_distance(*hue, cand.hue) >= MIN_PART_HUE_GAP)
        {
            parts.push((cand.rgb, cand.hue));
        }
    }

    Some(AccentPalette {
        accent: rgb_to_hex(parts[0].0),
        secondary: parts.get(1).map(|(rgb, _)| rgb_to_hex(*rgb)),
        tertiary: parts.get(2).map(|(rgb, _)| rgb_to_hex(*rgb)),
        atmosphere: pick_atmosphere(&atmosphere, opaque_pixels),
    })
}

const ATMOSPHERE_HUES: usize = 36;

#[derive(Clone, Copy, Default)]
struct Pigment {
    coverage: f64,
    score: f64,
    light: f64,
    chroma: f64,
    hue_x: f64,
    hue_y: f64,
}

impl Pigment {
    fn add_pixel(&mut self, coverage: f64, light: f64, chroma: f64, hue: f64) {
        let weight = coverage * (0.76 + 0.24 * (chroma / 0.16).min(1.0));
        let angle = hue.to_radians();
        self.coverage += coverage;
        self.score += weight;
        self.light += weight * light;
        self.chroma += weight * chroma;
        self.hue_x += weight * angle.cos();
        self.hue_y += weight * angle.sin();
    }

    fn merge(&mut self, other: Self) {
        self.coverage += other.coverage;
        self.score += other.score;
        self.light += other.light;
        self.chroma += other.chroma;
        self.hue_x += other.hue_x;
        self.hue_y += other.hue_y;
    }

    fn hue(&self) -> f64 {
        self.hue_y.atan2(self.hue_x).to_degrees().rem_euclid(360.0)
    }

    fn wash(&self, field: bool) -> String {
        let hue = self.hue();
        let light = self.light / self.score;
        let chroma = self.chroma / self.score;
        if field {
            // Lift a genuinely colourful shadow enough to read as a wash;
            // neither a near-black silhouette nor a fluorescent panel.
            oklch_to_hex(light.clamp(0.33, 0.63), chroma.clamp(0.055, 0.155), hue)
        } else {
            oklch_to_hex(light.clamp(0.46, 0.76), chroma.clamp(0.075, 0.165), hue)
        }
    }
}

fn pick_atmosphere(bins: &[Pigment; ATMOSPHERE_HUES], opaque: u64) -> Option<CoverAtmosphere> {
    let pixels = opaque as f64;
    let colorful: f64 = bins.iter().map(|p| p.coverage).sum();
    // A small logo or interpolation fringe isn't a meaningful field/light.
    if colorful < pixels * 0.06 || colorful < 12.0 {
        return None;
    }
    let mut groups: Vec<Pigment> = (0..ATMOSPHERE_HUES)
        .map(|i| {
            // Aggregate neighbouring hue bins so a tinted gradient does not
            // lose to a single flat fill. This also wraps reds at 0/360.
            let mut group = bins[i];
            group.merge(bins[(i + ATMOSPHERE_HUES - 1) % ATMOSPHERE_HUES]);
            group.merge(bins[(i + 1) % ATMOSPHERE_HUES]);
            group
        })
        .filter(|group| group.coverage >= pixels * 0.035 && group.score > 0.0)
        .collect();
    groups.sort_by(|a, b| b.score.total_cmp(&a.score));
    let field = groups.first()?;
    let mut hues = vec![field.hue()];
    let mut lights = Vec::with_capacity(2);
    for group in groups.iter().skip(1) {
        let hue = group.hue();
        if hues
            .iter()
            .all(|&h| hue_distance(h, hue) >= MIN_PART_HUE_GAP)
        {
            hues.push(hue);
            lights.push(group.wash(false));
            if lights.len() == 2 {
                break;
            }
        }
    }
    Some(CoverAtmosphere {
        field: field.wash(true),
        lights,
    })
}

/// Computes the WCAG 2.1 contrast ratio (`1.0..=21.0`) between two `#rgb` or
/// `#rrggbb` hex colors. Returns `None` if either string is invalid.
pub fn contrast_ratio_hex(fg: &str, bg: &str) -> Option<f64> {
    let fg_rgb = parse_hex_rgb(fg)?;
    let bg_rgb = parse_hex_rgb(bg)?;
    let l1 = relative_luminance(fg_rgb);
    let l2 = relative_luminance(bg_rgb);
    let (lighter, darker) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    Some((lighter + 0.05) / (darker + 0.05))
}

/// Generates a full UI surface + text + accent token ramp from `accent_hex`
/// for dark or light mode, enforcing WCAG AA (`>= 4.5:1` for text & active ink,
/// `>= 3.0:1` for borders/controls) across every surface pair.
pub fn generate_theme_ramp(accent_hex: &str, dark: bool) -> ThemeRamp {
    let (r, g, b) = parse_hex_rgb(accent_hex).unwrap_or((0x8a, 0x8a, 0x8a));
    let (l, c, h) = rgb_to_oklch(r, g, b);
    let neutral = c < ACHROMATIC_CHROMA;

    let (bg_ok, elevated_ok, hero_ok, soft_ok) = if dark {
        (
            (0.145, if neutral { 0.0 } else { (c * 0.08).min(0.015) }, h),
            (0.205, if neutral { 0.0 } else { (c * 0.10).min(0.018) }, h),
            (0.225, if neutral { 0.0 } else { (c * 0.22).min(0.038) }, h),
            (0.255, if neutral { 0.0 } else { (c * 0.34).min(0.055) }, h),
        )
    } else {
        (
            (0.975, if neutral { 0.0 } else { (c * 0.05).min(0.008) }, h),
            (0.992, if neutral { 0.0 } else { (c * 0.03).min(0.005) }, h),
            (0.945, if neutral { 0.0 } else { (c * 0.14).min(0.024) }, h),
            (0.915, if neutral { 0.0 } else { (c * 0.22).min(0.038) }, h),
        )
    };

    let bg = oklch_to_hex(bg_ok.0, bg_ok.1, bg_ok.2);
    let elevated = oklch_to_hex(elevated_ok.0, elevated_ok.1, elevated_ok.2);
    let hero = oklch_to_hex(hero_ok.0, hero_ok.1, hero_ok.2);
    let accent_soft = oklch_to_hex(soft_ok.0, soft_ok.1, soft_ok.2);
    let surfaces = [
        bg.as_str(),
        elevated.as_str(),
        hero.as_str(),
        accent_soft.as_str(),
    ];

    let text_c = if neutral { 0.0 } else { 0.008 };
    let (text, _) = clamp_contrast_oklch(
        if dark { 0.95 } else { 0.18 },
        text_c,
        h,
        &surfaces,
        4.55,
        dark,
    );
    let (text_secondary, _) = clamp_contrast_oklch(
        if dark { 0.79 } else { 0.39 },
        text_c,
        h,
        &surfaces,
        4.55,
        dark,
    );
    let (muted, _) = clamp_contrast_oklch(
        if dark { 0.67 } else { 0.47 },
        text_c,
        h,
        &surfaces,
        4.55,
        dark,
    );

    let border_c = if neutral { 0.0 } else { (c * 0.16).min(0.025) };
    let (border, _) = clamp_contrast_oklch(
        if dark { 0.48 } else { 0.58 },
        border_c,
        h,
        &surfaces,
        3.05,
        dark,
    );

    let is_yellow = (72.0..=128.0).contains(&h);
    let (mut accent_l, accent_c) = if neutral {
        (if dark { 0.94 } else { 0.24 }, 0.0)
    } else if dark {
        (
            l.clamp(0.66, if is_yellow { 0.76 } else { 0.78 }),
            c.clamp(0.085, if is_yellow { 0.145 } else { 0.185 }),
        )
    } else {
        (
            l.clamp(0.40, if is_yellow { 0.49 } else { 0.51 }),
            c.clamp(0.095, if is_yellow { 0.145 } else { 0.195 }),
        )
    };

    let (mut accent, mut actual_l) =
        clamp_contrast_oklch(accent_l, accent_c, h, &surfaces, 4.55, dark);
    let mut on_accent = pick_on_accent(&accent);
    // Keep on_accent >= 4.5:1 even if an accent lands near mid-luminance (~0.18).
    for _ in 0..8 {
        if contrast_ratio_hex(&on_accent, &accent).unwrap_or(0.0) >= 4.5 {
            break;
        }
        accent_l = if dark {
            (actual_l + 0.03).min(0.95)
        } else {
            (actual_l - 0.03).max(0.15)
        };
        (accent, actual_l) = clamp_contrast_oklch(accent_l, accent_c, h, &surfaces, 4.55, dark);
        on_accent = pick_on_accent(&accent);
    }

    let (love, _) = clamp_contrast_oklch(
        if dark { 0.72 } else { 0.48 },
        0.18,
        16.0,
        &surfaces,
        4.55,
        dark,
    );
    let (success, _) = clamp_contrast_oklch(
        if dark { 0.74 } else { 0.48 },
        0.16,
        150.0,
        &surfaces,
        4.55,
        dark,
    );

    ThemeRamp {
        bg,
        elevated,
        hero,
        text,
        text_secondary,
        muted,
        accent,
        accent_soft,
        on_accent,
        border,
        love,
        success,
    }
}

fn pick_on_accent(accent: &str) -> String {
    let dark_ink = "#0a0a0c";
    let light_ink = "#ffffff";
    let c_dark = contrast_ratio_hex(dark_ink, accent).unwrap_or(0.0);
    let c_light = contrast_ratio_hex(light_ink, accent).unwrap_or(0.0);
    if c_dark >= c_light {
        dark_ink.to_string()
    } else {
        light_ink.to_string()
    }
}

fn clamp_contrast_oklch(
    start_l: f64,
    chroma: f64,
    hue: f64,
    surfaces: &[&str],
    min_ratio: f64,
    lighten: bool,
) -> (String, f64) {
    let candidate = oklch_to_hex(start_l, chroma, hue);
    if meets_all(&candidate, surfaces, min_ratio) {
        return (candidate, start_l);
    }

    let (mut lo, mut hi) = if lighten {
        (start_l, 1.0)
    } else {
        (0.0, start_l)
    };
    let extreme_l = if lighten { 1.0 } else { 0.0 };
    let mut best = (oklch_to_hex(extreme_l, chroma, hue), extreme_l);
    for _ in 0..20 {
        let mid = 0.5 * (lo + hi);
        let hex = oklch_to_hex(mid, chroma, hue);
        if meets_all(&hex, surfaces, min_ratio) {
            best = (hex, mid);
            if lighten {
                hi = mid;
            } else {
                lo = mid;
            }
        } else if lighten {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    best
}

fn meets_all(fg: &str, surfaces: &[&str], min_ratio: f64) -> bool {
    surfaces
        .iter()
        .all(|bg| contrast_ratio_hex(fg, bg).unwrap_or(0.0) >= min_ratio)
}

fn parse_hex_rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let clean = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
    match clean.len() {
        3 => {
            let r = u8::from_str_radix(&clean[0..1], 16).ok()?;
            let g = u8::from_str_radix(&clean[1..2], 16).ok()?;
            let b = u8::from_str_radix(&clean[2..3], 16).ok()?;
            Some((r * 17, g * 17, b * 17))
        }
        6 => {
            let r = u8::from_str_radix(&clean[0..2], 16).ok()?;
            let g = u8::from_str_radix(&clean[2..4], 16).ok()?;
            let b = u8::from_str_radix(&clean[4..6], 16).ok()?;
            Some((r, g, b))
        }
        _ => None,
    }
}

fn rgb_to_hex((r, g, b): (u8, u8, u8)) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn relative_luminance((r, g, b): (u8, u8, u8)) -> f64 {
    0.2126 * srgb_to_linear(r) + 0.7152 * srgb_to_linear(g) + 0.0722 * srgb_to_linear(b)
}

fn hue_distance(a: f64, b: f64) -> f64 {
    let d = (a - b).abs();
    d.min(360.0 - d)
}

fn srgb_to_linear(v: u8) -> f64 {
    let c = v as f64 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb_byte(c: f64) -> u8 {
    let clamped = c.clamp(0.0, 1.0);
    let srgb = if clamped <= 0.0031308 {
        12.92 * clamped
    } else {
        1.055 * clamped.powf(1.0 / 2.4) - 0.055
    };
    (srgb.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// OKLab lightness, chroma and hue: the perceptual axes the front-end calibrates on.
fn rgb_to_oklch(r: u8, g: u8, b: u8) -> (f64, f64, f64) {
    let lr = srgb_to_linear(r);
    let lg = srgb_to_linear(g);
    let lb = srgb_to_linear(b);

    let l_ = (0.4122214708 * lr + 0.5363325363 * lg + 0.0514459929 * lb).cbrt();
    let m_ = (0.2119034982 * lr + 0.6806995451 * lg + 0.1073969566 * lb).cbrt();
    let s_ = (0.0883024619 * lr + 0.2817188376 * lg + 0.6299787005 * lb).cbrt();

    let l = 0.2104542553 * l_ + 0.7936177850 * m_ - 0.0040720468 * s_;
    let a = 1.9779984951 * l_ - 2.4285922050 * m_ + 0.4505937099 * s_;
    let bb = 0.0259040371 * l_ + 0.7827717662 * m_ - 0.8086757660 * s_;

    let hue = bb.atan2(a).to_degrees();
    (
        l,
        (a * a + bb * bb).sqrt(),
        if hue < 0.0 { hue + 360.0 } else { hue },
    )
}

fn oklch_to_linear_rgb(l: f64, c: f64, h: f64) -> (f64, f64, f64) {
    let rad = h.to_radians();
    let a = c * rad.cos();
    let b = c * rad.sin();

    let l_ = l + 0.3963377774 * a + 0.2158037573 * b;
    let m_ = l - 0.1055613458 * a - 0.0638541728 * b;
    let s_ = l - 0.0894841775 * a - 1.2914855480 * b;

    let l3 = l_ * l_ * l_;
    let m3 = m_ * m_ * m_;
    let s3 = s_ * s_ * s_;

    (
        4.0767416621 * l3 - 3.3077115913 * m3 + 0.2309699292 * s3,
        -1.2684380046 * l3 + 2.6097574011 * m3 - 0.3413193965 * s3,
        -0.0041960863 * l3 - 0.7034186147 * m3 + 1.7076147010 * s3,
    )
}

fn in_srgb_gamut((r, g, b): (f64, f64, f64)) -> bool {
    const EPS: f64 = 1e-4;
    (-EPS..=1.0 + EPS).contains(&r)
        && (-EPS..=1.0 + EPS).contains(&g)
        && (-EPS..=1.0 + EPS).contains(&b)
}

fn oklch_to_hex(l: f64, c: f64, h: f64) -> String {
    let direct = oklch_to_linear_rgb(l, c, h);
    let (lr, lg, lb) = if in_srgb_gamut(direct) {
        direct
    } else {
        let mut lo = 0.0;
        let mut hi = c;
        for _ in 0..14 {
            let mid = 0.5 * (lo + hi);
            if in_srgb_gamut(oklch_to_linear_rgb(l, mid, h)) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        oklch_to_linear_rgb(l, lo, h)
    };
    rgb_to_hex((
        linear_to_srgb_byte(lr),
        linear_to_srgb_byte(lg),
        linear_to_srgb_byte(lb),
    ))
}

fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let rf = r as f32 / 255.0;
    let gf = g as f32 / 255.0;
    let bf = b as f32 / 255.0;

    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let delta = max - min;
    let l = (max + min) * 0.5;

    if delta <= f32::EPSILON {
        return (0.0, 0.0, l);
    }

    let s = if l < 0.5 {
        delta / (max + min)
    } else {
        delta / (2.0 - max - min)
    };

    let mut h = if (max - rf).abs() <= f32::EPSILON {
        (gf - bf) / delta + if gf < bf { 6.0 } else { 0.0 }
    } else if (max - gf).abs() <= f32::EPSILON {
        (bf - rf) / delta + 2.0
    } else {
        (rf - gf) / delta + 4.0
    };
    h /= 6.0;

    (h, s, l)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgb};

    #[test]
    fn returns_none_for_empty_and_missing_paths() {
        assert!(extract_accent_palette("").unwrap().is_none());
        assert!(extract_accent_palette("   ").unwrap().is_none());
        assert!(
            extract_accent_palette("/nonexistent/path/to/cover_image_12345.png")
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn extracts_vibrant_color_from_synthetic_rgb_image() {
        let mut img = ImageBuffer::<Rgb<u8>, Vec<u8>>::new(64, 64);
        for (x, y, pixel) in img.enumerate_pixels_mut() {
            if x < 40 && y < 40 {
                *pixel = Rgb([29, 125, 212]); // #1d7dd4
            } else {
                *pixel = Rgb([18, 18, 18]);
            }
        }

        let dyn_img = DynamicImage::ImageRgb8(img);
        let hex = extract_accent_palette_from_image(&dyn_img)
            .expect("expected vibrant accent color")
            .accent;
        assert!(hex.starts_with('#') && hex.len() == 7, "invalid hex: {hex}");

        let r = u8::from_str_radix(&hex[1..3], 16).unwrap();
        let g = u8::from_str_radix(&hex[3..5], 16).unwrap();
        let b = u8::from_str_radix(&hex[5..7], 16).unwrap();
        assert!(b > g && g > r, "expected blue-dominant color, got {hex}");
    }

    fn cover_fixture(mut f: impl FnMut(u32, u32) -> [u8; 3]) -> DynamicImage {
        DynamicImage::ImageRgb8(ImageBuffer::from_fn(32, 32, |x, y| Rgb(f(x, y))))
    }

    fn hue_of(hex: &str) -> f64 {
        let (r, g, b) = parse_hex_rgb(hex).unwrap();
        rgb_to_oklch(r, g, b).2
    }

    #[test]
    fn separates_dark_violet_field_from_the_legacy_amber_accent() {
        let image = cover_fixture(|x, y| match y {
            // Purple wraps across nearby hues and different RGB buckets.
            0..=17 => {
                if x < 16 {
                    [42, 17, 53]
                } else {
                    [35, 16, 54]
                }
            }
            18..=24 => [8, 8, 10],
            25..=27 => [115, 26, 39],
            _ => [242, 187, 35],
        });
        let palette = extract_accent_palette_from_image(&image).unwrap();
        assert_eq!(palette.accent, "#f2bb23", "{palette:?}");
        let atmosphere = palette.atmosphere.unwrap();
        assert!(
            (285.0..330.0).contains(&hue_of(&atmosphere.field)),
            "{atmosphere:?}"
        );
        assert_eq!(atmosphere.lights.len(), 2, "{atmosphere:?}");
        assert!(atmosphere
            .lights
            .iter()
            .any(|c| (65.0..105.0).contains(&hue_of(c))));
        assert!(atmosphere
            .lights
            .iter()
            .any(|c| (0.0..30.0).contains(&hue_of(c))));
    }

    #[test]
    fn black_white_and_tiny_print_remain_neutral() {
        for neutral in [[8, 8, 8], [247, 247, 247], [238, 228, 222]] {
            let sparse = cover_fixture(|x, y| {
                if x < 4 && y < 4 {
                    [242, 187, 35]
                } else {
                    neutral
                }
            });
            assert!(extract_accent_palette_from_image(&sparse).is_none());
        }
    }

    #[test]
    fn red_large_field_keeps_red_and_does_not_invent_lights() {
        let image = cover_fixture(|_, y| if y < 21 { [187, 32, 46] } else { [11, 11, 11] });
        let palette = extract_accent_palette_from_image(&image).unwrap();
        assert_eq!(palette.accent, "#bb202e");
        let atmosphere = palette.atmosphere.unwrap();
        assert!(
            (10.0..35.0).contains(&hue_of(&atmosphere.field)),
            "{atmosphere:?}"
        );
        assert!(atmosphere.lights.is_empty());
    }

    #[test]
    fn legacy_palette_json_keeps_its_schema_when_no_atmosphere_is_present() {
        let raw = r##"{"accent":"#f2bb23","secondary":null,"tertiary":null}"##;
        let decoded: AccentPalette = serde_json::from_str(raw).unwrap();
        assert!(decoded.atmosphere.is_none());
        assert_eq!(serde_json::to_string(&decoded).unwrap(), raw);

        let current = cover_fixture(|_, _| [187, 32, 46]);
        let full = extract_accent_palette_from_image(&current).unwrap();
        let encoded = serde_json::to_value(&full).unwrap();
        assert_eq!(encoded["accent"], "#bb202e");
        assert!(encoded["atmosphere"]["field"].as_str().is_some());
        assert_eq!(encoded["atmosphere"]["lights"], serde_json::json!([]));
    }

    #[test]
    fn extracts_color_from_saved_png_file() {
        let mut path = std::env::temp_dir();
        path.push(format!("ciacco_accent_test_{}.png", std::process::id()));

        let img = ImageBuffer::from_pixel(32, 32, Rgb([230u8, 57u8, 70u8])); // #e63946
        img.save(&path).expect("failed to save synthetic png");

        let result = extract_accent_palette(path.to_str().unwrap()).unwrap();
        let _ = std::fs::remove_file(&path);

        assert_eq!(
            result.map(|palette| palette.accent).as_deref(),
            Some("#e63946")
        );
    }

    #[test]
    fn returns_none_for_pure_grayscale_image() {
        let img = ImageBuffer::from_pixel(32, 32, Rgb([128u8, 128u8, 128u8]));
        let dyn_img = DynamicImage::ImageRgb8(img);
        assert!(extract_accent_palette_from_image(&dyn_img).is_none());
    }

    #[test]
    fn returns_none_for_pale_paper_casts() {
        for (r, g, b) in [(240u8, 208u8, 216u8), (232u8, 220u8, 200u8)] {
            let img = ImageBuffer::from_pixel(32, 32, Rgb([r, g, b]));
            let dyn_img = DynamicImage::ImageRgb8(img);
            assert!(
                extract_accent_palette_from_image(&dyn_img).is_none(),
                "pale cast #{r:02x}{g:02x}{b:02x} must stay neutral"
            );
        }
    }

    #[test]
    fn ignores_a_tiny_colour_patch_on_a_gray_cover() {
        let mut img = ImageBuffer::<Rgb<u8>, Vec<u8>>::new(32, 32);
        for (x, y, pixel) in img.enumerate_pixels_mut() {
            *pixel = if x < 4 && y < 4 {
                Rgb([29, 125, 212])
            } else {
                Rgb([128, 128, 128])
            };
        }
        let dyn_img = DynamicImage::ImageRgb8(img);
        assert!(extract_accent_palette_from_image(&dyn_img).is_none());
    }

    #[test]
    fn accepts_a_large_colour_region_on_a_gray_cover() {
        let mut img = ImageBuffer::<Rgb<u8>, Vec<u8>>::new(32, 32);
        for (x, y, pixel) in img.enumerate_pixels_mut() {
            *pixel = if x < 16 && y < 16 {
                Rgb([29, 125, 212])
            } else {
                Rgb([128, 128, 128])
            };
        }
        let dyn_img = DynamicImage::ImageRgb8(img);
        assert!(extract_accent_palette_from_image(&dyn_img).is_some());
    }

    #[test]
    fn prefers_vivid_region_over_larger_washed_out_field() {
        let mut img = ImageBuffer::<Rgb<u8>, Vec<u8>>::new(64, 64);
        for (_, y, pixel) in img.enumerate_pixels_mut() {
            *pixel = if y < 24 {
                Rgb([124, 58, 237]) // #7c3aed
            } else {
                Rgb([255, 240, 160])
            };
        }
        let dyn_img = DynamicImage::ImageRgb8(img);
        let hex = extract_accent_palette_from_image(&dyn_img)
            .expect("expected an accent")
            .accent;
        let r = u8::from_str_radix(&hex[1..3], 16).unwrap();
        let b = u8::from_str_radix(&hex[5..7], 16).unwrap();
        assert!(b > r + 60, "expected violet, got {hex}");
    }

    #[test]
    fn picks_a_distinct_second_hue_for_the_logo_parts() {
        let mut img = ImageBuffer::<Rgb<u8>, Vec<u8>>::new(64, 64);
        for (_, y, pixel) in img.enumerate_pixels_mut() {
            *pixel = if y < 32 {
                Rgb([29, 125, 212])
            } else {
                Rgb([230, 57, 70])
            };
        }
        let palette = extract_accent_palette_from_image(&DynamicImage::ImageRgb8(img))
            .expect("expected a palette");
        let secondary = palette.secondary.expect("expected a distinct second hue");
        assert_ne!(palette.accent, secondary);
    }

    #[test]
    fn contrast_ratio_handles_extremes_and_invalid_hex() {
        let bw = contrast_ratio_hex("#ffffff", "#000000").unwrap();
        assert!((bw - 21.0).abs() < 1e-6);
        assert!((contrast_ratio_hex("#123", "#112233").unwrap() - 1.0).abs() < 1e-6);
        assert!(contrast_ratio_hex("not-hex", "#000000").is_none());
        assert!(contrast_ratio_hex("#12345", "#ffffff").is_none());
    }

    #[test]
    fn generated_theme_ramps_meet_wcag_aa_in_dark_and_light() {
        let samples = [
            "#ededed", "#8a8a8a", "#000000", "#ffffff", "#e63946", "#f78f1e", "#ffd60a", "#10b981",
            "#1d7dd4", "#7c3aed", "#ed008c", "invalid",
        ];
        for seed in samples {
            for dark in [true, false] {
                let ramp = generate_theme_ramp(seed, dark);
                let surfaces = [
                    ("bg", ramp.bg.as_str()),
                    ("elevated", ramp.elevated.as_str()),
                    ("hero", ramp.hero.as_str()),
                    ("accentSoft", ramp.accent_soft.as_str()),
                ];
                for (surface_name, surface) in surfaces {
                    for (token_name, fg) in [
                        ("text", ramp.text.as_str()),
                        ("textSecondary", ramp.text_secondary.as_str()),
                        ("muted", ramp.muted.as_str()),
                        ("accent", ramp.accent.as_str()),
                        ("love", ramp.love.as_str()),
                        ("success", ramp.success.as_str()),
                    ] {
                        let ratio = contrast_ratio_hex(fg, surface).unwrap();
                        assert!(
                            ratio >= 4.5,
                            "seed={seed} dark={dark} {token_name}({fg}) on {surface_name}({surface}) ratio {ratio:.2} < 4.5"
                        );
                    }
                    let border_ratio = contrast_ratio_hex(&ramp.border, surface).unwrap();
                    assert!(
                        border_ratio >= 3.0,
                        "seed={seed} dark={dark} border({}) on {surface_name}({surface}) ratio {border_ratio:.2} < 3.0",
                        ramp.border
                    );
                }
                let on_accent_ratio = contrast_ratio_hex(&ramp.on_accent, &ramp.accent).unwrap();
                assert!(
                    on_accent_ratio >= 4.5,
                    "seed={seed} dark={dark} onAccent({}) on accent({}) ratio {on_accent_ratio:.2} < 4.5",
                    ramp.on_accent,
                    ramp.accent
                );
            }
        }
    }
}
