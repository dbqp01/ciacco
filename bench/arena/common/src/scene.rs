use std::f32::consts::TAU;
use std::fs;
use std::path::PathBuf;

use fontdue::{Font, FontSettings};

use crate::{Image, Quad};

const COVER: &[u8] = include_bytes!("../../../mock/assets/cover-09.webp");

const LINES: [&str; 8] = [
    "Guardé la tarde en un papel",
    "Y el ruido de la ciudad",
    "Se fue apagando en el jardín",
    "Donde crecen las flores",
    "Vuelve a temblar la luz",
    "Y entre las hojas del balcón",
    "Queda un poco de sol",
    "Para cuando vuelvas tú",
];

const BASE_POSITION: f32 = 76.5;
const DURATION: f32 = 204.0;
const ANIMATION_SECONDS: f32 = 10.0;
const ACCENT: [u8; 3] = [242, 194, 235];
const WHITE: [u8; 3] = [255, 255, 255];
const BLACK: [u8; 3] = [0, 0, 0];

#[derive(Clone, Copy)]
struct Texture {
    image: usize,
    left: f32,
    top: f32,
    center_left: f32,
    center_top: f32,
}

struct Glyph {
    x: f32,
    y: i32,
    width: usize,
    height: usize,
    bitmap: Vec<u8>,
}

struct RasterText {
    image: Image,
    left: f32,
    top: f32,
    advance: f32,
    height: f32,
}

pub struct Scene {
    pub images: Vec<Image>,
    background: usize,
    cover: usize,
    accent: usize,
    track: usize,
    knob: usize,
    button: usize,
    ambient: usize,
    title: Texture,
    artist: Texture,
    clock: Vec<Texture>,
    duration: Texture,
    heart: Texture,
    previous: Texture,
    next: Texture,
    queue: Texture,
    repeat: Texture,
    play: Texture,
    pause: Texture,
    letra: Texture,
    queue_label: Texture,
    lyrics_small: [Texture; 8],
    lyrics_large: [Texture; 8],
    quads: Vec<Quad>,
}

impl Default for Scene {
    fn default() -> Self {
        Self::new()
    }
}

impl Scene {
    pub fn new() -> Self {
        let (regular, bold, icons) = load_fonts();
        let mut images = Vec::with_capacity(48);

        let background = push_image(&mut images, backdrop_image());
        let cover = push_image(&mut images, cover_image());
        let accent = push_image(&mut images, solid_image(ACCENT));
        let track = push_image(&mut images, solid_image([255, 247, 255]));
        let knob = push_image(&mut images, disc_image(10, ACCENT));
        let button = push_image(&mut images, disc_image(68, ACCENT));
        let ambient = push_image(&mut images, ambient_image());

        let title = add_text(&mut images, &bold, "Flores", 30.0, WHITE);
        let artist = add_text(&mut images, &regular, "Collage", 18.0, WHITE);
        let clock = (76..=86)
            .map(|seconds| {
                add_text(
                    &mut images,
                    &regular,
                    &format_clock(seconds as f32),
                    14.0,
                    WHITE,
                )
            })
            .collect();
        let duration = add_text(&mut images, &regular, &format_clock(DURATION), 14.0, WHITE);
        let heart = add_text(&mut images, &icons, "\u{eb51}", 22.0, WHITE);
        let previous = add_text(&mut images, &icons, "\u{e892}", 22.0, WHITE);
        let next = add_text(&mut images, &icons, "\u{e893}", 22.0, WHITE);
        let queue = add_text(&mut images, &icons, "\u{e8fd}", 18.0, WHITE);
        let repeat = add_text(&mut images, &icons, "\u{e8ed}", 18.0, WHITE);
        let play = add_text(&mut images, &icons, "\u{e768}", 25.0, BLACK);
        let pause = add_text(&mut images, &icons, "\u{e769}", 25.0, BLACK);
        let letra = add_text(&mut images, &bold, "Letra", 18.0, WHITE);
        let queue_label = add_text(&mut images, &bold, "Cola", 18.0, WHITE);

        let lyrics_small = std::array::from_fn(|index| {
            let size = fit_size(&bold, LINES[index], 23.0, 355.0);
            add_text(&mut images, &bold, LINES[index], size, WHITE)
        });
        let lyrics_large = std::array::from_fn(|index| {
            let size = fit_size(&bold, LINES[index], 33.0, 525.0);
            add_text(&mut images, &bold, LINES[index], size, WHITE)
        });

        Self {
            images,
            background,
            cover,
            accent,
            track,
            knob,
            button,
            ambient,
            title,
            artist,
            clock,
            duration,
            heart,
            previous,
            next,
            queue,
            repeat,
            play,
            pause,
            letra,
            queue_label,
            lyrics_small,
            lyrics_large,
            quads: Vec::with_capacity(48),
        }
    }

    pub fn frame(&mut self, width: u32, height: u32, seconds: f32) -> Vec<Quad> {
        self.quads.clear();
        if width == 0 || height == 0 {
            return Vec::new();
        }

        let width_f = width as f32;
        let height_f = height as f32;
        let small = width_f / height_f < 1.12;
        let scale = if small {
            (width_f / 420.0).min(height_f / 820.0)
        } else {
            (width_f / 1120.0).min(height_f / 700.0)
        };
        if !scale.is_finite() || scale <= 0.0 {
            return Vec::new();
        }

        let animation = if seconds.is_finite() {
            seconds.clamp(0.0, ANIMATION_SECONDS)
        } else {
            0.0
        };
        let position = BASE_POSITION + animation;

        let reference_width = if small { 420.0 } else { 1120.0 };
        let reference_height = if small { 820.0 } else { 700.0 };
        let origin_x = (width_f - reference_width * scale) * 0.5;
        let origin_y = (height_f - reference_height * scale) * 0.5;

        let (cover_x, cover_y, cover_size) = if small {
            (
                origin_x + 85.0 * scale,
                origin_y + 33.0 * scale,
                250.0 * scale,
            )
        } else {
            (
                origin_x + 98.0 * scale,
                origin_y + 74.0 * scale,
                345.0 * scale,
            )
        };
        let (lyrics_x, lyrics_y) = if small {
            (origin_x + 34.0 * scale, origin_y + 554.0 * scale)
        } else {
            (origin_x + 555.0 * scale, origin_y + 103.0 * scale)
        };
        let center_x = cover_x + cover_size * 0.5;
        let bar_y = cover_y + cover_size + 102.0 * scale;
        let center_y = bar_y + 83.0 * scale;

        let images = &self.images;
        let quads = &mut self.quads;

        push_quad(quads, self.background, 0.0, 0.0, width_f, height_f, 1.0);

        if animation > 0.0 {
            let glow = 0.5 - 0.5 * (TAU * animation / ANIMATION_SECONDS).cos();
            push_quad(
                quads,
                self.ambient,
                0.0,
                0.0,
                width_f,
                height_f,
                glow * 0.065,
            );
        }

        push_quad(
            quads, self.cover, cover_x, cover_y, cover_size, cover_size, 1.0,
        );
        push_text(
            images,
            quads,
            &self.title,
            cover_x,
            cover_y + cover_size + 43.0 * scale,
            scale,
            1.0,
        );
        push_text(
            images,
            quads,
            &self.artist,
            cover_x,
            cover_y + cover_size + 70.0 * scale,
            scale,
            0.72,
        );
        push_icon(
            images,
            quads,
            &self.heart,
            cover_x + cover_size - 13.0 * scale,
            cover_y + cover_size + 39.0 * scale,
            scale,
            1.0,
        );

        let played = (position / DURATION * cover_size).clamp(0.0, cover_size);
        push_quad(
            quads,
            self.track,
            cover_x,
            bar_y,
            cover_size,
            4.0 * scale,
            0.22,
        );
        push_quad(quads, self.accent, cover_x, bar_y, played, 4.0 * scale, 1.0);
        push_quad(
            quads,
            self.knob,
            cover_x + played - 5.0 * scale,
            bar_y + 2.0 * scale - 5.0 * scale,
            10.0 * scale,
            10.0 * scale,
            1.0,
        );

        let clock_index = ((position.floor() as i32 - 76).clamp(0, 10)) as usize;
        push_text(
            images,
            quads,
            &self.clock[clock_index],
            cover_x,
            bar_y + 25.0 * scale,
            scale,
            0.8,
        );
        push_text(
            images,
            quads,
            &self.duration,
            cover_x + cover_size - 30.0 * scale,
            bar_y + 25.0 * scale,
            scale,
            0.8,
        );

        let icon_pulse = if animation > 0.0 {
            1.0 + 0.025 * (TAU * animation / 5.0).sin()
        } else {
            1.0
        };
        let button_radius = 34.0 * scale * (1.0 + (icon_pulse - 1.0) * 0.5);
        push_quad(
            quads,
            self.button,
            center_x - button_radius,
            center_y - button_radius,
            button_radius * 2.0,
            button_radius * 2.0,
            1.0,
        );
        let play_mix = smoothstep((animation / 0.35).clamp(0.0, 1.0));
        push_icon(
            images,
            quads,
            &self.play,
            center_x,
            center_y,
            scale * icon_pulse,
            1.0 - play_mix,
        );
        push_icon(
            images,
            quads,
            &self.pause,
            center_x,
            center_y,
            scale * icon_pulse,
            play_mix,
        );
        push_icon(
            images,
            quads,
            &self.previous,
            center_x - 67.0 * scale,
            center_y,
            scale,
            1.0,
        );
        push_icon(
            images,
            quads,
            &self.next,
            center_x + 67.0 * scale,
            center_y,
            scale,
            1.0,
        );
        push_icon(
            images,
            quads,
            &self.queue,
            center_x - 114.0 * scale,
            center_y,
            scale,
            0.7,
        );
        push_icon(
            images,
            quads,
            &self.repeat,
            center_x + 114.0 * scale,
            center_y,
            scale,
            0.7,
        );

        push_text(images, quads, &self.letra, lyrics_x, lyrics_y, scale, 1.0);
        push_text(
            images,
            quads,
            &self.queue_label,
            lyrics_x + 82.0 * scale,
            lyrics_y,
            scale,
            0.5,
        );
        push_quad(
            quads,
            self.accent,
            lyrics_x,
            lyrics_y + 11.0 * scale,
            41.0 * scale,
            3.0 * scale,
            1.0,
        );

        let cursor = verse_cursor(position);
        let radius: i32 = if small { 2 } else { 3 };
        let weights: &[f32] = if small {
            &[1.0, 0.6, 0.36, 0.0]
        } else {
            &[1.0, 0.6, 0.36, 0.17, 0.0]
        };
        let pitch = if small { 41.0 } else { 67.0 };
        let center = if small { 138.0 } else { 265.0 };
        let textures = if small {
            &self.lyrics_small
        } else {
            &self.lyrics_large
        };
        let first_row: i32 = 12 - radius - 1;
        let last_row: i32 = 14 + radius + 1;
        for row in first_row..=last_row {
            let offset = row as f32 - cursor;
            let opacity = interpolated_alpha(offset.abs(), weights);
            if opacity <= 0.001 {
                continue;
            }
            let line = row.rem_euclid(8) as usize;
            let baseline = lyrics_y + (center + offset * pitch) * scale;
            push_text(
                images,
                quads,
                &textures[line],
                lyrics_x,
                baseline,
                scale,
                opacity,
            );
        }

        quads.clone()
    }
}

fn push_image(images: &mut Vec<Image>, image: Image) -> usize {
    let index = images.len();
    images.push(image);
    index
}

fn load_fonts() -> (Font, Font, Font) {
    let windows = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let directory = windows.join("Fonts");
    let regular = load_font(&directory.join("segoeui.ttf"));
    let bold = load_font(&directory.join("segoeuib.ttf"));
    let icons = load_font(&directory.join("segmdl2.ttf"));
    (regular, bold, icons)
}

fn load_font(path: &std::path::Path) -> Font {
    let bytes = fs::read(path).unwrap_or_else(|error| {
        panic!("No se pudo leer la fuente {}: {error}", path.display());
    });
    Font::from_bytes(bytes.as_slice(), FontSettings::default()).unwrap_or_else(|error| {
        panic!("No se pudo cargar la fuente {}: {error}", path.display());
    })
}

fn backdrop_image() -> Image {
    let mut rgba = Vec::with_capacity(384 * 256 * 4);
    let base = [91.0_f32, 49.0, 83.0];
    for y in 0..256 {
        for x in 0..384 {
            let u = x as f32 / 384.0;
            let v = y as f32 / 256.0;
            let glow = (-5.0 * (u - 0.25).powi(2) - 3.0 * (v - 0.25).powi(2)).exp();
            let blue = (-7.0 * (u - 0.86).powi(2) - 6.0 * (v - 0.77).powi(2)).exp();
            for (channel, value) in base.iter().enumerate() {
                let addition = [19.0_f32, 15.0, 35.0][channel] * blue;
                rgba.push((10.0 + value * glow + addition) as u8);
            }
            rgba.push(255);
        }
    }
    Image {
        width: 384,
        height: 256,
        rgba,
    }
}

fn ambient_image() -> Image {
    let mut rgba = Vec::with_capacity(384 * 256 * 4);
    for y in 0..256 {
        for x in 0..384 {
            let u = x as f32 / 384.0;
            let v = y as f32 / 256.0;
            let dx = (u - 0.30) / 0.48;
            let dy = (v - 0.26) / 0.62;
            let light = (-2.2 * (dx * dx + dy * dy)).exp() * (1.0 - 0.18 * v);
            rgba.extend_from_slice(&[255, 226, 242, (255.0 * light.clamp(0.0, 1.0)) as u8]);
        }
    }
    Image {
        width: 384,
        height: 256,
        rgba,
    }
}

fn cover_image() -> Image {
    let mut rgba = image::load_from_memory(COVER)
        .expect("La portada WebP debe ser válida")
        .to_rgba8();
    let (width, height) = rgba.dimensions();
    for (x, y, pixel) in rgba.enumerate_pixels_mut() {
        let dx = (14.0 - x.min(width - 1 - x) as f32).max(0.0);
        let dy = (14.0 - y.min(height - 1 - y) as f32).max(0.0);
        pixel[3] = (255.0 * (14.5 - dx.hypot(dy)).clamp(0.0, 1.0)) as u8;
    }
    Image {
        width,
        height,
        rgba: rgba.into_raw(),
    }
}

fn solid_image(rgb: [u8; 3]) -> Image {
    Image {
        width: 1,
        height: 1,
        rgba: vec![rgb[0], rgb[1], rgb[2], 255],
    }
}

fn disc_image(diameter: u32, rgb: [u8; 3]) -> Image {
    let mut rgba = Vec::with_capacity((diameter * diameter * 4) as usize);
    let radius = diameter as f32 * 0.5;
    for y in 0..diameter {
        for x in 0..diameter {
            let mut covered = 0u32;
            for sample_y in 0..4 {
                for sample_x in 0..4 {
                    let px = x as f32 + (sample_x as f32 + 0.5) * 0.25;
                    let py = y as f32 + (sample_y as f32 + 0.5) * 0.25;
                    let dx = px - radius;
                    let dy = py - radius;
                    if dx * dx + dy * dy <= radius * radius {
                        covered += 1;
                    }
                }
            }
            let alpha = (covered as f32 * 255.0 / 16.0).round() as u8;
            rgba.extend_from_slice(&[rgb[0], rgb[1], rgb[2], alpha]);
        }
    }
    Image {
        width: diameter,
        height: diameter,
        rgba,
    }
}

fn text_advance(font: &Font, text: &str, px: f32) -> f32 {
    text.chars()
        .map(|character| font.metrics(character, px).advance_width)
        .sum()
}

fn fit_size(font: &Font, text: &str, base: f32, max_width: f32) -> f32 {
    let width = text_advance(font, text, base);
    if width > max_width {
        (base * max_width / width).round().max(1.0)
    } else {
        base
    }
}

fn add_text(images: &mut Vec<Image>, font: &Font, text: &str, px: f32, rgb: [u8; 3]) -> Texture {
    let raster = rasterize_text(font, text, px, rgb);
    let image = push_image(images, raster.image);
    Texture {
        image,
        left: raster.left,
        top: raster.top,
        center_left: raster.left - raster.advance * 0.5,
        center_top: raster.top + raster.height * 0.5,
    }
}

fn rasterize_text(font: &Font, text: &str, px: f32, rgb: [u8; 3]) -> RasterText {
    let mut pen = 0.0_f32;
    let mut previous = None;
    let mut advance = 0.0_f32;
    let mut min_ymin = i32::MAX;
    let mut max_ymax = i32::MIN;
    let mut glyphs = Vec::with_capacity(text.chars().count());

    for character in text.chars() {
        let kerning = previous
            .and_then(|left| font.horizontal_kern(left, character, px))
            .unwrap_or(0.0);
        let (metrics, bitmap) = font.rasterize(character, px);
        advance += metrics.advance_width;
        min_ymin = min_ymin.min(metrics.ymin);
        max_ymax = max_ymax.max(metrics.ymin + metrics.height as i32);
        if metrics.width > 0 && metrics.height > 0 {
            glyphs.push(Glyph {
                x: pen + kerning + metrics.xmin as f32,
                y: -(metrics.height as i32) - metrics.ymin,
                width: metrics.width,
                height: metrics.height,
                bitmap,
            });
        }
        pen += metrics.advance_width + kerning;
        previous = Some(character);
    }

    let reference_height = (max_ymax - min_ymin).max(0) as f32;
    if glyphs.is_empty() {
        return RasterText {
            image: Image {
                width: 1,
                height: 1,
                rgba: vec![rgb[0], rgb[1], rgb[2], 0],
            },
            left: 0.0,
            top: 0.0,
            advance,
            height: reference_height,
        };
    }

    let min_x = glyphs.iter().map(|glyph| glyph.x).fold(f32::MAX, f32::min);
    let max_x = glyphs
        .iter()
        .map(|glyph| glyph.x + glyph.width as f32)
        .fold(f32::MIN, f32::max);
    let min_y = glyphs.iter().map(|glyph| glyph.y).min().unwrap();
    let max_y = glyphs
        .iter()
        .map(|glyph| glyph.y + glyph.height as i32)
        .max()
        .unwrap();
    let left = min_x.floor() as i32;
    let top = min_y;
    let right = max_x.ceil() as i32;
    let width = (right - left).max(1) as usize;
    let height = (max_y - top).max(1) as usize;
    let mut rgba = Vec::with_capacity(width * height * 4);
    for _ in 0..width * height {
        rgba.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 0]);
    }

    for glyph in &glyphs {
        let start_x = glyph.x.floor() as i32;
        let end_x = (glyph.x + glyph.width as f32).ceil() as i32;
        let base_y = glyph.y - top;
        for absolute_x in start_x..end_x {
            let pixel_center = absolute_x as f32 + 0.5;
            if pixel_center < glyph.x || pixel_center >= glyph.x + glyph.width as f32 {
                continue;
            }
            let output_x = absolute_x - left;
            for row in 0..glyph.height {
                let coverage =
                    sample_horizontal(&glyph.bitmap, glyph.width, row, absolute_x as f32 - glyph.x);
                if coverage <= 0.0 {
                    continue;
                }
                let output_y = base_y as usize + row;
                let index = (output_y * width + output_x as usize) * 4 + 3;
                let old = rgba[index] as f32;
                let alpha = coverage + old * (1.0 - coverage / 255.0);
                rgba[index] = alpha.round().clamp(0.0, 255.0) as u8;
            }
        }
    }

    RasterText {
        image: Image {
            width: width as u32,
            height: height as u32,
            rgba,
        },
        left: left as f32,
        top: top as f32,
        advance,
        height: reference_height,
    }
}

fn sample_horizontal(bitmap: &[u8], width: usize, row: usize, x: f32) -> f32 {
    if row >= bitmap.len() / width {
        return 0.0;
    }
    let base = row * width;
    let x0 = x.floor() as i32;
    let fraction = x - x0 as f32;
    let first = if x0 >= 0 && x0 < width as i32 {
        bitmap[base + x0 as usize] as f32
    } else {
        0.0
    };
    let next = x0 + 1;
    let second = if next >= 0 && next < width as i32 {
        bitmap[base + next as usize] as f32
    } else {
        0.0
    };
    first * (1.0 - fraction) + second * fraction
}

fn push_quad(
    quads: &mut Vec<Quad>,
    image: usize,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    opacity: f32,
) {
    if opacity <= 0.0 || width <= 0.0 || height <= 0.0 {
        return;
    }
    quads.push(Quad {
        image,
        x,
        y,
        w: width,
        h: height,
        opacity: opacity.clamp(0.0, 1.0),
    });
}

fn push_text(
    images: &[Image],
    quads: &mut Vec<Quad>,
    texture: &Texture,
    x: f32,
    y: f32,
    scale: f32,
    opacity: f32,
) {
    let image = &images[texture.image];
    push_quad(
        quads,
        texture.image,
        x + texture.left * scale,
        y + texture.top * scale,
        image.width as f32 * scale,
        image.height as f32 * scale,
        opacity,
    );
}

fn push_icon(
    images: &[Image],
    quads: &mut Vec<Quad>,
    texture: &Texture,
    x: f32,
    y: f32,
    scale: f32,
    opacity: f32,
) {
    let image = &images[texture.image];
    push_quad(
        quads,
        texture.image,
        x + texture.center_left * scale,
        y + texture.center_top * scale,
        image.width as f32 * scale,
        image.height as f32 * scale,
        opacity,
    );
}

fn format_clock(seconds: f32) -> String {
    let whole = seconds as u32;
    format!("{}:{:02}", whole / 60, whole % 60)
}

fn smoothstep(value: f32) -> f32 {
    value * value * (3.0 - 2.0 * value)
}

fn verse_cursor(position: f32) -> f32 {
    let mut cursor = 12.0;
    for boundary in [78.0_f32, 84.0] {
        let progress = ((position - (boundary - 0.35)) / 0.70).clamp(0.0, 1.0);
        cursor += smoothstep(progress);
    }
    cursor
}

fn interpolated_alpha(distance: f32, weights: &[f32]) -> f32 {
    let last = weights.len() - 1;
    if distance >= last as f32 {
        return 0.0;
    }
    let index = distance.floor() as usize;
    let fraction = distance - index as f32;
    weights[index] * (1.0 - fraction) + weights[index + 1] * fraction
}

#[cfg(test)]
mod tests {
    use super::*;

    fn has_image(quads: &[Quad], image: usize) -> bool {
        quads.iter().any(|quad| quad.image == image)
    }

    #[test]
    fn reference_layouts_keep_the_paused_scene_and_animate() {
        let mut scene = Scene::new();
        let horizontal = scene.frame(1120, 700, 0.0);
        assert_eq!(horizontal[0].image, scene.background);
        assert_eq!(
            (
                horizontal[0].x,
                horizontal[0].y,
                horizontal[0].w,
                horizontal[0].h
            ),
            (0.0, 0.0, 1120.0, 700.0)
        );
        let cover = horizontal
            .iter()
            .find(|quad| quad.image == scene.cover)
            .unwrap();
        assert!((cover.x - 98.0).abs() < 0.001);
        assert!((cover.y - 74.0).abs() < 0.001);
        assert!((cover.w - 345.0).abs() < 0.001);
        assert!((cover.h - 345.0).abs() < 0.001);
        assert!(horizontal
            .iter()
            .all(|quad| quad.image < scene.images.len()));

        let vertical = scene.frame(420, 820, 0.0);
        let cover = vertical
            .iter()
            .find(|quad| quad.image == scene.cover)
            .unwrap();
        assert!((cover.x - 85.0).abs() < 0.001);
        assert!((cover.y - 33.0).abs() < 0.001);
        assert!((cover.w - 250.0).abs() < 0.001);
        assert!((cover.h - 250.0).abs() < 0.001);

        let paused = scene.frame(420, 820, 0.0);
        let animated = scene.frame(420, 820, 5.0);
        let changed = paused.len() != animated.len()
            || paused.iter().zip(&animated).any(|(left, right)| {
                left.image != right.image
                    || (left.x - right.x).abs() > 0.001
                    || (left.y - right.y).abs() > 0.001
                    || (left.w - right.w).abs() > 0.001
                    || (left.h - right.h).abs() > 0.001
                    || (left.opacity - right.opacity).abs() > 0.001
            });
        assert!(changed);
        assert!(has_image(&paused, scene.play.image));
        assert!(!has_image(&paused, scene.pause.image));
        assert!(has_image(&animated, scene.pause.image));
        assert!(has_image(&animated, scene.ambient));
        let old_bar = paused
            .iter()
            .find(|quad| quad.image == scene.accent && (quad.h - 4.0).abs() < 0.001)
            .unwrap();
        let new_bar = animated
            .iter()
            .find(|quad| quad.image == scene.accent && (quad.h - 4.0).abs() < 0.001)
            .unwrap();
        assert!(new_bar.w > old_bar.w);
    }
}
