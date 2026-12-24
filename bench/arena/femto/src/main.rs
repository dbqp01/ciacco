use std::{num::NonZeroU32, sync::Arc};

use arena::{Image, Quad, Renderer};
use femtovg::{
    imgref::Img,
    renderer::OpenGl,
    rgb::{FromSlice, RGBA8},
    Canvas, Color, ImageFlags, ImageId, Paint, Path,
};
use glutin::{
    config::ConfigTemplateBuilder,
    context::{ContextApi, ContextAttributesBuilder, NotCurrentGlContext, Version},
    display::{Display, DisplayApiPreference, DisplayFeatures, GlDisplay},
    surface::{GlSurface, Surface, SurfaceAttributesBuilder, SwapInterval, WindowSurface},
};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use winit::window::Window;

struct Engine {
    canvas: Canvas<OpenGl>,
    images: Vec<ImageId>,
    rect: Path,
    size: (u32, u32),
    context: glutin::context::PossiblyCurrentContext,
    surface: Surface<WindowSurface>,
    _window: Arc<Window>,
}

impl Engine {
    fn present(&self) {
        if let Err(first) = self.surface.swap_buffers(&self.context) {
            if let Err(retry) = self.surface.swap_buffers(&self.context) {
                panic!("SwapBuffers failed twice: first={first}; retry={retry}");
            }
        }
    }
}

impl Renderer for Engine {
    fn new(window: Arc<Window>, images: &[Image]) -> Self {
        let raw_window = window
            .window_handle()
            .expect("winit window has no raw window handle")
            .as_raw();
        let raw_display = window
            .display_handle()
            .expect("winit window has no raw display handle")
            .as_raw();

        let display = unsafe {
            Display::new(raw_display, DisplayApiPreference::Wgl(Some(raw_window)))
                .expect("failed to open the WGL display")
        };

        let template = ConfigTemplateBuilder::new()
            .with_alpha_size(8)
            .compatible_with_native_window(raw_window)
            .build();
        let config = unsafe { display.find_configs(template) }
            .expect("failed to enumerate WGL pixel formats")
            .next()
            .expect("no WGL pixel format matches the window");

        let size = window.inner_size();
        let surface_attributes = SurfaceAttributesBuilder::<WindowSurface>::new().build(
            raw_window,
            NonZeroU32::new(size.width).unwrap_or(NonZeroU32::MIN),
            NonZeroU32::new(size.height).unwrap_or(NonZeroU32::MIN),
        );
        let surface = unsafe { display.create_window_surface(&config, &surface_attributes) }
            .expect("failed to create the WGL window surface");

        let context_attributes = ContextAttributesBuilder::new()
            .with_context_api(ContextApi::OpenGl(Some(Version::new(3, 3))))
            .build(Some(raw_window));
        let context = unsafe { display.create_context(&config, &context_attributes) }
            .expect("failed to create the WGL OpenGL 3.3 context")
            .make_current(&surface)
            .expect("failed to make the WGL context current");

        if display
            .supported_features()
            .contains(DisplayFeatures::SWAP_CONTROL)
        {
            surface
                .set_swap_interval(&context, SwapInterval::Wait(NonZeroU32::MIN))
                .expect("failed to enable WGL vsync");
        }

        let renderer =
            unsafe { OpenGl::new_from_function_cstr(|symbol| display.get_proc_address(symbol)) }
                .expect("failed to initialize the femtovg OpenGL renderer");
        let mut canvas = Canvas::new(renderer).expect("failed to create the femtovg canvas");
        let size = (size.width.max(1), size.height.max(1));
        canvas.set_size(size.0, size.1, 1.0);

        let mut uploaded = Vec::with_capacity(images.len());
        for (index, image) in images.iter().enumerate() {
            assert!(
                image.width > 0 && image.height > 0,
                "image {index} has a zero dimension"
            );
            let expected = (image.width as usize)
                .checked_mul(image.height as usize)
                .and_then(|pixels| pixels.checked_mul(4))
                .expect("image dimensions overflow");
            assert_eq!(
                image.rgba.len(),
                expected,
                "image {index} RGBA byte length mismatch"
            );
            let pixels: &[RGBA8] = image.rgba.as_rgba();
            let source = Img::new(pixels, image.width as usize, image.height as usize);
            let id = canvas
                .create_image(source, ImageFlags::empty())
                .unwrap_or_else(|error| panic!("failed to upload image {index}: {error:?}"));
            uploaded.push(id);
        }

        let mut rect = Path::new();
        rect.rect(0.0, 0.0, 1.0, 1.0);

        Self {
            canvas,
            images: uploaded,
            rect,
            size,
            context,
            surface,
            _window: window,
        }
    }

    fn draw(&mut self, width: u32, height: u32, quads: &[Quad]) {
        if self.size != (width, height) {
            self.canvas.set_size(width, height, 1.0);
            self.size = (width, height);
        }

        self.canvas.clear_rect(0, 0, width, height, Color::black());

        for quad in quads {
            let image = *self
                .images
                .get(quad.image)
                .unwrap_or_else(|| panic!("quad image index {} is out of range", quad.image));
            let paint =
                Paint::image(image, 0.0, 0.0, 1.0, 1.0, 0.0, quad.opacity).with_anti_alias(false);

            self.canvas.reset_transform();
            self.canvas.translate(quad.x, quad.y);
            self.canvas.scale(quad.w, quad.h);
            self.canvas.fill_path(&self.rect, &paint);
        }

        self.canvas.reset_transform();
        self.canvas.flush_to_output(());
        self.present();
    }
}

fn main() {
    arena::run::<Engine>()
}
