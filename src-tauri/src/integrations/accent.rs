//! Dynamic album cover accent color extraction using the `image` crate.

use std::collections::HashMap;
use std::path::Path;

use image::imageops::FilterType;
use image::DynamicImage;

use crate::integrations::IntegrationsResult;

/// Extract a vibrant accent hex color (`#rrggbb`) from a local cover image path.
///
/// Returns `Ok(None)` safely when `artwork_path` is empty, missing, unreadable,
/// or purely monochrome/black/white.
pub fn extract_accent_color(artwork_path: &str) -> IntegrationsResult<Option<String>> {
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

    Ok(extract_accent_color_from_image(&img))
}

/// Extract a vibrant accent hex color (`#rrggbb`) from an in-memory image.
///
/// Downsamples to 32x32, ignores transparent, near-black, near-white, and near-gray
/// pixels, buckets the remaining pixels, and scores buckets by frequency, saturation,
/// and balanced mid-range lightness.
pub fn extract_accent_color_from_image(img: &DynamicImage) -> Option<String> {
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

    let mut best_score = 0.0_f64;
    let mut best_rgb: Option<(u8, u8, u8)> = None;

    for (count, sum_r, sum_g, sum_b) in buckets.into_values() {
        if count == 0 {
            continue;
        }
        let avg_r = (sum_r / count as u64) as u8;
        let avg_g = (sum_g / count as u64) as u8;
        let avg_b = (sum_b / count as u64) as u8;

        let (_h, s, l) = rgb_to_hsl(avg_r, avg_g, avg_b);
        let lightness_balance = (1.0 - (l - 0.52).abs() * 1.4).clamp(0.15, 1.0);
        let score = (count as f64).powf(0.65) * (s as f64).powf(1.6) * (lightness_balance as f64);

        if score > best_score {
            best_score = score;
            best_rgb = Some((avg_r, avg_g, avg_b));
        }
    }

    best_rgb.map(|(r, g, b)| format!("#{:02x}{:02x}{:02x}", r, g, b))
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
        assert_eq!(extract_accent_color("").unwrap(), None);
        assert_eq!(extract_accent_color("   ").unwrap(), None);
        assert_eq!(
            extract_accent_color("/nonexistent/path/to/cover_image_12345.png").unwrap(),
            None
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
        let hex = extract_accent_color_from_image(&dyn_img).expect("expected vibrant accent color");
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

        let result = extract_accent_color(path.to_str().unwrap()).unwrap();
        let _ = std::fs::remove_file(&path);

        assert_eq!(result.as_deref(), Some("#e63946"));
    }

    #[test]
    fn returns_none_for_pure_grayscale_image() {
        let img = ImageBuffer::from_pixel(32, 32, Rgb([128u8, 128u8, 128u8]));
        let dyn_img = DynamicImage::ImageRgb8(img);
        assert_eq!(extract_accent_color_from_image(&dyn_img), None);
    }

    #[test]
    fn returns_none_for_pale_paper_casts() {
        // Visually white, but HSL saturation is inflated near white.
        for (r, g, b) in [(240u8, 208u8, 216u8), (232u8, 220u8, 200u8)] {
            let img = ImageBuffer::from_pixel(32, 32, Rgb([r, g, b]));
            let dyn_img = DynamicImage::ImageRgb8(img);
            assert_eq!(
                extract_accent_color_from_image(&dyn_img),
                None,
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
        assert_eq!(extract_accent_color_from_image(&dyn_img), None);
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
        assert!(extract_accent_color_from_image(&dyn_img).is_some());
    }
}
