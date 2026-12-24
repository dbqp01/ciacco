use std::{ffi::c_void, sync::Arc};

use arena::{Image, Quad, Renderer};
use windows::{
    core::Result as WindowsResult,
    Win32::{
        Foundation::HWND,
        Graphics::{
            Direct2D::{
                Common::{
                    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F,
                    D2D_SIZE_U,
                },
                D2D1CreateFactory, ID2D1Bitmap, ID2D1Factory, ID2D1HwndRenderTarget,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_PROPERTIES,
                D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT,
                D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_PRESENT_OPTIONS_NONE,
                D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_HARDWARE,
                D2D1_RENDER_TARGET_USAGE_NONE,
            },
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
        },
    },
};
use winit::{
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};

const BLACK: D2D1_COLOR_F = D2D1_COLOR_F {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 1.0,
};

struct ImagePixels {
    width: u32,
    height: u32,
    bgra_premultiplied: Vec<u8>,
}

impl ImagePixels {
    fn from_image(image: &Image) -> Self {
        assert!(
            image.width > 0 && image.height > 0,
            "Direct2D images must have non-zero dimensions"
        );
        assert!(
            image.width <= u32::MAX / 4,
            "Direct2D image row pitch exceeds u32"
        );
        let expected = (image.width as usize)
            .checked_mul(image.height as usize)
            .and_then(|pixels| pixels.checked_mul(4))
            .expect("Direct2D image dimensions overflow usize");
        assert_eq!(
            image.rgba.len(),
            expected,
            "Direct2D image pixel buffer length does not match its dimensions"
        );

        let mut bgra_premultiplied = Vec::with_capacity(expected);
        for pixel in image.rgba.as_chunks::<4>().0 {
            let alpha = pixel[3];
            let premultiply =
                |channel: u8| ((u16::from(channel) * u16::from(alpha) + 127) / 255) as u8;
            bgra_premultiplied.extend_from_slice(&[
                premultiply(pixel[2]),
                premultiply(pixel[1]),
                premultiply(pixel[0]),
                alpha,
            ]);
        }

        Self {
            width: image.width,
            height: image.height,
            bgra_premultiplied,
        }
    }
}

struct Engine {
    factory: ID2D1Factory,
    hwnd: HWND,
    images: Vec<ImagePixels>,
    target: Option<ID2D1HwndRenderTarget>,
    bitmaps: Vec<ID2D1Bitmap>,
    width: u32,
    height: u32,
}

impl Engine {
    fn create_target(&mut self, width: u32, height: u32) -> WindowsResult<()> {
        let pixel_format = D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        };
        let render_target_properties = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_HARDWARE,
            pixelFormat: pixel_format,
            dpiX: 96.0,
            dpiY: 96.0,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        };
        let hwnd_properties = D2D1_HWND_RENDER_TARGET_PROPERTIES {
            hwnd: self.hwnd,
            pixelSize: D2D_SIZE_U { width, height },
            presentOptions: D2D1_PRESENT_OPTIONS_NONE,
        };
        let target = unsafe {
            self.factory
                .CreateHwndRenderTarget(&render_target_properties, &hwnd_properties)
        }?;

        let bitmap_properties = D2D1_BITMAP_PROPERTIES {
            pixelFormat: pixel_format,
            dpiX: 96.0,
            dpiY: 96.0,
        };
        let mut bitmaps = Vec::with_capacity(self.images.len());
        for image in &self.images {
            let bitmap = unsafe {
                target.CreateBitmap(
                    D2D_SIZE_U {
                        width: image.width,
                        height: image.height,
                    },
                    Some(image.bgra_premultiplied.as_ptr().cast::<c_void>()),
                    image.width * 4,
                    &bitmap_properties,
                )
            }?;
            bitmaps.push(bitmap);
        }

        self.target = Some(target);
        self.bitmaps = bitmaps;
        self.width = width;
        self.height = height;
        Ok(())
    }

    fn release_target(&mut self) {
        self.bitmaps.clear();
        self.target = None;
        self.width = 0;
        self.height = 0;
    }

    fn try_draw_frame(&mut self, width: u32, height: u32, quads: &[Quad]) -> WindowsResult<()> {
        if self.target.is_none() {
            self.create_target(width, height)?;
        }

        if self.width != width || self.height != height {
            let size = D2D_SIZE_U { width, height };
            unsafe { self.target.as_ref().unwrap().Resize(&size) }?;
            self.width = width;
            self.height = height;
        }

        let result = unsafe {
            let target = self.target.as_ref().unwrap();
            target.BeginDraw();
            target.Clear(Some(&BLACK));

            for quad in quads {
                if quad.w <= 0.0 || quad.h <= 0.0 || !quad.opacity.is_finite() {
                    continue;
                }
                let opacity = quad.opacity.clamp(0.0, 1.0);
                let Some(bitmap) = self.bitmaps.get(quad.image) else {
                    continue;
                };
                if opacity <= 0.0 {
                    continue;
                }
                let destination = D2D_RECT_F {
                    left: quad.x,
                    top: quad.y,
                    right: quad.x + quad.w,
                    bottom: quad.y + quad.h,
                };
                target.DrawBitmap(
                    bitmap,
                    Some(&destination),
                    opacity,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                );
            }

            target.EndDraw(None, None)
        };
        if result.is_err() {
            self.release_target();
        }
        result
    }
}

impl Renderer for Engine {
    fn new(window: Arc<Window>, images: &[Image]) -> Self {
        let raw_handle = window
            .window_handle()
            .expect("failed to obtain winit window handle")
            .as_raw();
        let RawWindowHandle::Win32(raw_handle) = raw_handle else {
            panic!("Direct2D renderer requires a Win32 HWND");
        };
        let hwnd = HWND(raw_handle.hwnd.get() as *mut c_void);

        let factory: ID2D1Factory =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }
                .expect("failed to create Direct2D factory");
        let pixels = images.iter().map(ImagePixels::from_image).collect();
        let size = window.inner_size();
        let mut engine = Self {
            factory,
            hwnd,
            images: pixels,
            target: None,
            bitmaps: Vec::new(),
            width: 0,
            height: 0,
        };
        engine
            .create_target(size.width.max(1), size.height.max(1))
            .expect("failed to create Direct2D HWND render target");
        engine
    }

    fn draw(&mut self, width: u32, height: u32, quads: &[Quad]) {
        if width == 0 || height == 0 {
            return;
        }
        if let Err(first_error) = self.try_draw_frame(width, height, quads) {
            self.release_target();
            if let Err(second_error) = self.try_draw_frame(width, height, quads) {
                panic!(
                    "Direct2D draw/present failed after retry (initial error: {first_error}): {second_error}"
                );
            }
        }
    }
}

fn main() {
    arena::run::<Engine>()
}
