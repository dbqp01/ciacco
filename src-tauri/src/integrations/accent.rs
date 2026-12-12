//! Dynamic album cover accent color extraction using the `image` crate.

use std::collections::HashMap;
use std::path::Path;

use image::imageops::FilterType;
use image::DynamicImage;

use crate::integrations::IntegrationsResult;
use crate::models::AccentPalette;

/// At least this hue gap (OKLCH degrees) between logo part colours; closer hues
/// read as a rendering bug rather than a palette.
const MIN_PART_HUE_GAP: f64 = 30.0;
/// Below this OKLCH chroma a colour reads as gray and cannot be a part hue.
/// Mirrors `ACHROMATIC_CHROMA` in `src/lib/color.ts`.
const ACHROMATIC_CHROMA: f64 = 0.05;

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

        let (_h, _s, l) = rgb_to_hsl(r, g, b);
        // Absolute sRGB chroma: HSL saturation is inflated near white, so pale
        // paper/cream casts would otherwise pass as colourful.
        let spread = (r.max(g).max(b) as f32 - r.min(g).min(b) as f32) / 255.0;
        if l < 0.14 || l > 0.88 || spread < 0.15 {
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

    let hex = |(r, g, b): (u8, u8, u8)| format!("#{:02x}{:02x}{:02x}", r, g, b);
    Some(AccentPalette {
        accent: hex(parts[0].0),
        secondary: parts.get(1).map(|(rgb, _)| hex(*rgb)),
        tertiary: parts.get(2).map(|(rgb, _)| hex(*rgb)),
    })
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
        // 64x64 image: mostly dark gray background with a vibrant teal/blue region.
        let mut img = ImageBuffer::<Rgb<u8>, Vec<u8>>::new(64, 64);
        for (x, y, pixel) in img.enumerate_pixels_mut() {
            if x < 40 && y < 40 {
                *pixel = Rgb([29, 125, 212]); // #1d7dd4
            } else {
                *pixel = Rgb([18, 18, 18]); // near-black background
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

    #[test]
    fn extracts_color_from_saved_png_file() {
        let mut path = std::env::temp_dir();
        path.push(format!("dafhi_accent_test_{}.png", std::process::id()));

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
        // Visually white, but HSL saturation is inflated near white.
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
        // 37.5% vivid violet against 62.5% pale yellow: HSL rates both fully
        // saturated, but a washed-out field must not become the UI accent.
        let mut img = ImageBuffer::<Rgb<u8>, Vec<u8>>::new(64, 64);
        for (_, y, pixel) in img.enumerate_pixels_mut() {
            *pixel = if y < 24 {
                Rgb([124, 58, 237]) // #7c3aed
            } else {
                Rgb([255, 240, 160]) // pale yellow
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
        // Red and blue halves: secondary must be a different hue, not a shade of red.
        let mut img = ImageBuffer::<Rgb<u8>, Vec<u8>>::new(64, 64);
        for (_, y, pixel) in img.enumerate_pixels_mut() {
            *pixel = if y < 32 {
                Rgb([29, 125, 212]) // blue
            } else {
                Rgb([230, 57, 70]) // red
            };
        }
        let palette = extract_accent_palette_from_image(&DynamicImage::ImageRgb8(img))
            .expect("expected a palette");
        let secondary = palette.secondary.expect("expected a distinct second hue");
        assert_ne!(palette.accent, secondary);
    }
}
