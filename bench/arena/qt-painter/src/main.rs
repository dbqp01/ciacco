use std::ffi::c_void;
use std::num::NonZeroU32;
use std::ptr::{self, NonNull};
use std::sync::Arc;

use softbuffer::{Context, Surface};
use winit::window::Window;

#[repr(C)]
#[derive(Copy, Clone)]
struct CQuad {
    image: u32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    opacity: f32,
}

unsafe extern "C" {
    fn qt_renderer_create(image_capacity: usize) -> *mut c_void;
    fn qt_renderer_destroy(renderer: *mut c_void);
    fn qt_renderer_add_image(
        renderer: *mut c_void,
        width: u32,
        height: u32,
        rgba: *const u8,
        rgba_len: usize,
    ) -> i32;
    fn qt_renderer_resize(renderer: *mut c_void, width: u32, height: u32) -> i32;
    fn qt_renderer_draw(renderer: *mut c_void, quads: *const CQuad, quad_count: usize) -> i32;
    fn qt_renderer_pixels(renderer: *const c_void) -> *const u32;
}

struct QtRenderer {
    ptr: NonNull<c_void>,
}

impl QtRenderer {
    fn new(image_capacity: usize) -> Self {
        let ptr = NonNull::new(unsafe { qt_renderer_create(image_capacity) })
            .expect("failed to create Qt QImage renderer");
        Self { ptr }
    }

    fn add_image(&mut self, image: &arena::Image) {
        let ok = unsafe {
            qt_renderer_add_image(
                self.ptr.as_ptr(),
                image.width,
                image.height,
                image.rgba.as_ptr(),
                image.rgba.len(),
            )
        };
        (ok == 1)
            .then_some(())
            .expect("failed to allocate Qt premultiplied QImage");
    }

    fn resize(&mut self, width: u32, height: u32) {
        let ok = unsafe { qt_renderer_resize(self.ptr.as_ptr(), width, height) };
        (ok == 1)
            .then_some(())
            .expect("failed to create Qt QPainter target QImage");
    }

    fn draw(&mut self, quads: &[CQuad]) {
        let quads_ptr = if quads.is_empty() {
            ptr::null()
        } else {
            quads.as_ptr()
        };
        let ok = unsafe { qt_renderer_draw(self.ptr.as_ptr(), quads_ptr, quads.len()) };
        (ok == 1)
            .then_some(())
            .expect("Qt QPainter failed to render frame");
    }

    fn pixels(&self, len: usize) -> &[u32] {
        let ptr = NonNull::new(unsafe { qt_renderer_pixels(self.ptr.as_ptr()) }.cast_mut())
            .expect("Qt QPainter returned no target pixels");
        unsafe { std::slice::from_raw_parts(ptr.as_ptr(), len) }
    }
}

impl Drop for QtRenderer {
    fn drop(&mut self) {
        unsafe { qt_renderer_destroy(self.ptr.as_ptr()) };
    }
}

struct Engine {
    _context: Context<Arc<Window>>,
    surface: Surface<Arc<Window>, Arc<Window>>,
    surface_size: (u32, u32),
    renderer: QtRenderer,
    image_count: usize,
    quads: Vec<CQuad>,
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

        let mut renderer = QtRenderer::new(images.len());
        for image in images {
            renderer.add_image(image);
        }

        Self {
            _context: context,
            surface,
            surface_size,
            renderer,
            image_count: images.len(),
            quads: Vec::new(),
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
        self.renderer.resize(width, height);

        self.quads.clear();
        for quad in quads {
            if quad.image >= self.image_count
                || !quad.x.is_finite()
                || !quad.y.is_finite()
                || !quad.w.is_finite()
                || !quad.h.is_finite()
                || !quad.opacity.is_finite()
                || quad.w <= 0.0
                || quad.h <= 0.0
                || quad.x >= width as f32
                || quad.y >= height as f32
                || quad.x + quad.w <= 0.0
                || quad.y + quad.h <= 0.0
            {
                continue;
            }
            let opacity = quad.opacity.clamp(0.0, 1.0);
            if opacity <= 0.0 {
                continue;
            }
            let image = u32::try_from(quad.image).expect("image index exceeds u32");
            self.quads.push(CQuad {
                image,
                x: quad.x,
                y: quad.y,
                w: quad.w,
                h: quad.h,
                opacity,
            });
        }
        self.renderer.draw(&self.quads);

        let pixel_count = (width as usize)
            .checked_mul(height as usize)
            .expect("draw dimensions overflow usize");
        let pixels = self.renderer.pixels(pixel_count);
        let mut buffer = self
            .surface
            .buffer_mut()
            .expect("failed to acquire softbuffer buffer");
        assert_eq!(
            buffer.len(),
            pixel_count,
            "softbuffer size does not match draw size"
        );
        for (dst, pixel) in buffer.iter_mut().zip(pixels) {
            *dst = *pixel & 0x00ff_ffff;
        }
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
    fn qt_paints_premultiplied_source_over_without_qapplication() {
        let mut renderer = QtRenderer::new(1);
        renderer.add_image(&arena::Image {
            width: 1,
            height: 1,
            rgba: vec![255, 0, 0, 255],
        });
        renderer.resize(2, 1);
        renderer.draw(&[CQuad {
            image: 0,
            x: 1.0,
            y: 0.0,
            w: 1.0,
            h: 1.0,
            opacity: 1.0,
        }]);
        assert_eq!(renderer.pixels(2), &[0xff00_0000, 0xffff_0000]);
    }
}
