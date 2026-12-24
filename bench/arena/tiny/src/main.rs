use std::num::NonZeroU32;
use std::sync::Arc;

use softbuffer::{Context, Surface};
use tiny_skia::{BlendMode, Color, FilterQuality, IntSize, Pixmap, PixmapPaint, Transform};
use winit::window::Window;

fn premultiply_channel(channel: u8, alpha: u8) -> u8 {
    let product = u32::from(channel) * u32::from(alpha) + 128;
    ((product + (product >> 8)) >> 8) as u8
}

fn premultiply_image(image: &arena::Image) -> Pixmap {
    let size =
        IntSize::from_wh(image.width, image.height).expect("arena::Image has invalid dimensions");
    let expected = size.width() as usize * size.height() as usize * 4;
    assert_eq!(
        image.rgba.len(),
        expected,
        "arena::Image rgba length does not match its dimensions"
    );

    let mut data = image.rgba.clone();
    for pixel in data.as_chunks_mut::<4>().0 {
        let alpha = pixel[3];
        pixel[0] = premultiply_channel(pixel[0], alpha);
        pixel[1] = premultiply_channel(pixel[1], alpha);
        pixel[2] = premultiply_channel(pixel[2], alpha);
    }

    Pixmap::from_vec(data, size).expect("arena::Image exceeds tiny-skia limits")
}

fn draw_quad(target: &mut Pixmap, images: &[Pixmap], quad: &arena::Quad) {
    let Some(image) = images.get(quad.image) else {
        return;
    };
    if !quad.x.is_finite()
        || !quad.y.is_finite()
        || !quad.w.is_finite()
        || !quad.h.is_finite()
        || !quad.opacity.is_finite()
        || quad.w <= 0.0
        || quad.h <= 0.0
    {
        return;
    }

    let opacity = quad.opacity.clamp(0.0, 1.0);
    if opacity <= 0.0 {
        return;
    }

    let target_width = target.width() as f32;
    let target_height = target.height() as f32;
    if quad.x >= target_width
        || quad.y >= target_height
        || quad.x + quad.w <= 0.0
        || quad.y + quad.h <= 0.0
    {
        return;
    }

    let scale_x = quad.w / image.width() as f32;
    let scale_y = quad.h / image.height() as f32;
    let transform = Transform::from_row(scale_x, 0.0, 0.0, scale_y, quad.x, quad.y);
    let paint = PixmapPaint {
        opacity,
        blend_mode: BlendMode::SourceOver,
        quality: FilterQuality::Bilinear,
    };
    target.draw_pixmap(0, 0, image.as_ref(), &paint, transform, None);
}

fn pack_premultiplied_rgba(pixmap: &Pixmap, output: &mut [u32]) {
    for (dst, pixel) in output.iter_mut().zip(pixmap.data().as_chunks::<4>().0) {
        *dst = (u32::from(pixel[0]) << 16) | (u32::from(pixel[1]) << 8) | u32::from(pixel[2]);
    }
}

struct Engine {
    _context: Context<Arc<Window>>,
    surface: Surface<Arc<Window>, Arc<Window>>,
    surface_size: (u32, u32),
    target: Option<Pixmap>,
    images: Vec<Pixmap>,
}

impl arena::Renderer for Engine {
    fn new(window: std::sync::Arc<winit::window::Window>, images: &[arena::Image]) -> Self {
        let context = Context::new(window.clone()).expect("failed to create softbuffer context");
        let mut surface =
            Surface::new(&context, window.clone()).expect("failed to create softbuffer surface");

        let window_size = window.inner_size();
        let mut surface_size = (0, 0);
        if let (Some(width), Some(height)) = (
            NonZeroU32::new(window_size.width),
            NonZeroU32::new(window_size.height),
        ) {
            surface
                .resize(width, height)
                .expect("failed to resize softbuffer surface");
            surface_size = (window_size.width, window_size.height);
        }

        Self {
            _context: context,
            surface,
            surface_size,
            target: None,
            images: images.iter().map(premultiply_image).collect(),
        }
    }

    fn draw(&mut self, width: u32, height: u32, quads: &[arena::Quad]) {
        let (Some(width_nonzero), Some(height_nonzero)) =
            (NonZeroU32::new(width), NonZeroU32::new(height))
        else {
            return;
        };

        if self.surface_size != (width, height) {
            self.surface
                .resize(width_nonzero, height_nonzero)
                .expect("failed to resize softbuffer surface");
            self.surface_size = (width, height);
        }

        if self
            .target
            .as_ref()
            .is_none_or(|target| target.width() != width || target.height() != height)
        {
            self.target = Some(Pixmap::new(width, height).expect("failed to allocate draw pixmap"));
        }

        let target = self
            .target
            .as_mut()
            .expect("target pixmap was just ensured");
        target.fill(Color::BLACK);
        for quad in quads {
            draw_quad(target, &self.images, quad);
        }

        let mut buffer = self
            .surface
            .buffer_mut()
            .expect("failed to acquire softbuffer buffer");
        assert_eq!(
            buffer.len(),
            width as usize * height as usize,
            "softbuffer size does not match draw size"
        );
        pack_premultiplied_rgba(target, &mut buffer);
        buffer.present().expect("failed to present softbuffer");
    }
}

fn main() {
    arena::run::<Engine>()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn premultiplies_straight_rgba() {
        let image = arena::Image {
            width: 1,
            height: 1,
            rgba: vec![200, 100, 50, 128],
        };
        let pixmap = premultiply_image(&image);
        assert_eq!(pixmap.data(), &[100, 50, 25, 128]);
    }

    #[test]
    fn packs_red_green_blue_in_softbuffer_order() {
        let image = arena::Image {
            width: 1,
            height: 1,
            rgba: vec![10, 20, 30, 255],
        };
        let pixmap = premultiply_image(&image);
        let mut output = [0_u32];
        pack_premultiplied_rgba(&pixmap, &mut output);
        assert_eq!(output, [0x000a_141e]);
    }

    #[test]
    fn clears_to_black_and_draws_source_over_with_bilinear_scaling() {
        let images = [premultiply_image(&arena::Image {
            width: 1,
            height: 1,
            rgba: vec![255, 0, 0, 255],
        })];
        let mut target = Pixmap::new(2, 1).unwrap();
        target.fill(Color::WHITE);
        draw_quad(
            &mut target,
            &images,
            &arena::Quad {
                image: 0,
                x: 1.0,
                y: 0.0,
                w: 1.0,
                h: 1.0,
                opacity: 0.5,
            },
        );
        let untouched = target.pixel(0, 0).unwrap();
        assert_eq!(
            [
                untouched.red(),
                untouched.green(),
                untouched.blue(),
                untouched.alpha()
            ],
            [255, 255, 255, 255]
        );
        let blended = target.pixel(1, 0).unwrap();
        assert_eq!(
            [
                blended.red(),
                blended.green(),
                blended.blue(),
                blended.alpha()
            ],
            [255, 128, 128, 255]
        );
    }
}
