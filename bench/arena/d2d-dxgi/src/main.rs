use std::{ffi::c_void, sync::Arc};

use arena::{Image, Quad, Renderer};
use windows::{
    core::{Interface, Result as WindowsResult, BOOL},
    Win32::{
        Foundation::{HMODULE, HWND},
        Graphics::{
            Direct2D::{
                Common::{
                    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F,
                    D2D_SIZE_U,
                },
                D2D1CreateDevice, ID2D1Bitmap1, ID2D1DeviceContext, ID2D1Image,
                D2D1_BITMAP_OPTIONS, D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_NONE,
                D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_CREATION_PROPERTIES,
                D2D1_DEBUG_LEVEL_NONE, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
                D2D1_INTERPOLATION_MODE_LINEAR, D2D1_PRIMITIVE_BLEND_SOURCE_OVER,
                D2D1_THREADING_MODE_SINGLE_THREADED,
            },
            Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0},
            Direct3D11::{
                D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext,
                D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CREATE_DEVICE_SINGLETHREADED,
                D3D11_SDK_VERSION,
            },
            Dxgi::{
                Common::{
                    DXGI_ALPHA_MODE_IGNORE, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_UNKNOWN,
                    DXGI_SAMPLE_DESC,
                },
                CreateDXGIFactory1, IDXGIAdapter, IDXGIDevice, IDXGIFactory2, IDXGIOutput,
                IDXGISurface, IDXGISwapChain1, DXGI_PRESENT, DXGI_SCALING_NONE,
                DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_FLIP_DISCARD,
                DXGI_USAGE_RENDER_TARGET_OUTPUT,
            },
        },
    },
};
use winit::{
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};

const DPI: f32 = 96.0;
const BUFFER_COUNT: u32 = 2;
const BLACK: D2D1_COLOR_F = D2D1_COLOR_F {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 1.0,
};

fn bitmap_properties(options: D2D1_BITMAP_OPTIONS) -> D2D1_BITMAP_PROPERTIES1 {
    D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: DPI,
        dpiY: DPI,
        bitmapOptions: options,
        ..Default::default()
    }
}

fn create_image_bitmap(context: &ID2D1DeviceContext, image: &Image) -> WindowsResult<ID2D1Bitmap1> {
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
        let premultiply = |channel: u8| ((u16::from(channel) * u16::from(alpha) + 127) / 255) as u8;
        bgra_premultiplied.extend_from_slice(&[
            premultiply(pixel[2]),
            premultiply(pixel[1]),
            premultiply(pixel[0]),
            alpha,
        ]);
    }

    let properties = bitmap_properties(D2D1_BITMAP_OPTIONS_NONE);
    unsafe {
        context.CreateBitmap(
            D2D_SIZE_U {
                width: image.width,
                height: image.height,
            },
            Some(bgra_premultiplied.as_ptr().cast::<c_void>()),
            image.width * 4,
            &properties,
        )
    }
}

fn create_d3d_device() -> WindowsResult<(ID3D11Device, ID3D11DeviceContext)> {
    let mut device = None;
    unsafe {
        D3D11CreateDevice(
            None::<&IDXGIAdapter>,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_SINGLETHREADED,
            Some(&[D3D_FEATURE_LEVEL_11_0]),
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            None,
        )
    }?;
    let device = device.expect("D3D11CreateDevice returned no device");
    let context = unsafe { device.GetImmediateContext() }?;
    Ok((device, context))
}

fn create_swap_chain(
    device: &ID3D11Device,
    factory: &IDXGIFactory2,
    hwnd: HWND,
    width: u32,
    height: u32,
) -> WindowsResult<IDXGISwapChain1> {
    let description = DXGI_SWAP_CHAIN_DESC1 {
        Width: width,
        Height: height,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        Stereo: BOOL(0),
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
        BufferCount: BUFFER_COUNT,
        Scaling: DXGI_SCALING_NONE,
        SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
        AlphaMode: DXGI_ALPHA_MODE_IGNORE,
        Flags: 0,
    };
    unsafe {
        factory.CreateSwapChainForHwnd(device, hwnd, &description, None, None::<&IDXGIOutput>)
    }
}

fn create_target_bitmap(
    context: &ID2D1DeviceContext,
    swap_chain: &IDXGISwapChain1,
) -> WindowsResult<ID2D1Bitmap1> {
    let surface: IDXGISurface = unsafe { swap_chain.GetBuffer(0) }?;
    let properties =
        bitmap_properties(D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW);
    unsafe { context.CreateBitmapFromDxgiSurface(&surface, Some(&properties)) }
}

struct Engine {
    hwnd: HWND,
    d3d_device: ID3D11Device,
    d3d_context: ID3D11DeviceContext,
    factory: IDXGIFactory2,
    d2d_context: ID2D1DeviceContext,
    images: Vec<ID2D1Bitmap1>,
    swap_chain: Option<IDXGISwapChain1>,
    target_bitmap: Option<ID2D1Bitmap1>,
    width: u32,
    height: u32,
    _window: Arc<Window>,
}

impl Engine {
    fn new_inner(window: Arc<Window>, images: &[Image]) -> WindowsResult<Self> {
        let raw_handle = window
            .window_handle()
            .expect("failed to obtain winit window handle")
            .as_raw();
        let RawWindowHandle::Win32(raw_handle) = raw_handle else {
            panic!("Direct2D/DXGI renderer requires a Win32 HWND");
        };
        let hwnd = HWND(raw_handle.hwnd.get() as *mut c_void);

        let (d3d_device, d3d_context) = create_d3d_device()?;
        let dxgi_device: IDXGIDevice = d3d_device.cast()?;
        let factory: IDXGIFactory2 = unsafe { CreateDXGIFactory1() }?;
        let creation_properties = D2D1_CREATION_PROPERTIES {
            threadingMode: D2D1_THREADING_MODE_SINGLE_THREADED,
            debugLevel: D2D1_DEBUG_LEVEL_NONE,
            options: D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
        };
        let d2d_device = unsafe { D2D1CreateDevice(&dxgi_device, Some(&creation_properties)) }?;
        let d2d_context =
            unsafe { d2d_device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE) }?;
        unsafe {
            d2d_context.SetDpi(DPI, DPI);
            d2d_context.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER);
        }

        let images = images
            .iter()
            .map(|image| create_image_bitmap(&d2d_context, image))
            .collect::<WindowsResult<Vec<_>>>()?;
        let size = window.inner_size();
        let mut engine = Self {
            hwnd,
            d3d_device,
            d3d_context,
            factory,
            d2d_context,
            images,
            swap_chain: None,
            target_bitmap: None,
            width: 0,
            height: 0,
            _window: window,
        };
        engine.create_surface(size.width.max(1), size.height.max(1))?;
        Ok(engine)
    }

    fn create_surface(&mut self, width: u32, height: u32) -> WindowsResult<()> {
        let swap_chain =
            create_swap_chain(&self.d3d_device, &self.factory, self.hwnd, width, height)?;
        let target = create_target_bitmap(&self.d2d_context, &swap_chain)?;
        unsafe {
            self.d2d_context.SetTarget(&target);
        }
        self.swap_chain = Some(swap_chain);
        self.target_bitmap = Some(target);
        self.width = width;
        self.height = height;
        Ok(())
    }

    fn release_surface(&mut self) {
        unsafe {
            self.d2d_context.SetTarget(None::<&ID2D1Image>);
        }
        self.target_bitmap = None;
        unsafe {
            self.d3d_context.Flush();
        }
        self.swap_chain = None;
        self.width = 0;
        self.height = 0;
    }

    fn resize_surface(&mut self, width: u32, height: u32) -> WindowsResult<()> {
        unsafe {
            self.d2d_context.SetTarget(None::<&ID2D1Image>);
        }
        self.target_bitmap = None;
        unsafe {
            self.d3d_context.Flush();
        }
        let swap_chain = self
            .swap_chain
            .as_ref()
            .expect("swap chain must exist before resize");
        unsafe {
            swap_chain.ResizeBuffers(
                0,
                width,
                height,
                DXGI_FORMAT_UNKNOWN,
                DXGI_SWAP_CHAIN_FLAG(0),
            )
        }?;
        let target = create_target_bitmap(&self.d2d_context, swap_chain)?;
        unsafe {
            self.d2d_context.SetTarget(&target);
        }
        self.target_bitmap = Some(target);
        self.width = width;
        self.height = height;
        Ok(())
    }

    fn render(&self, quads: &[Quad]) -> WindowsResult<()> {
        let _target = self
            .target_bitmap
            .as_ref()
            .expect("Direct2D target bitmap must exist during draw");
        let context = &self.d2d_context;
        unsafe {
            context.BeginDraw();
            context.Clear(Some(&BLACK));

            for quad in quads {
                if quad.w <= 0.0 || quad.h <= 0.0 || !quad.opacity.is_finite() {
                    continue;
                }
                let opacity = quad.opacity.clamp(0.0, 1.0);
                let Some(bitmap) = self.images.get(quad.image) else {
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
                context.DrawBitmap(
                    bitmap,
                    Some(&destination),
                    opacity,
                    D2D1_INTERPOLATION_MODE_LINEAR,
                    None,
                    None,
                );
            }

            context.EndDraw(None, None)?;
        }
        Ok(())
    }

    fn present(&self) -> WindowsResult<()> {
        let swap_chain = self
            .swap_chain
            .as_ref()
            .expect("swap chain must exist during present");
        unsafe { swap_chain.Present(1, DXGI_PRESENT(0)) }.ok()
    }

    fn try_draw_frame(&mut self, width: u32, height: u32, quads: &[Quad]) -> WindowsResult<()> {
        if self.width != width || self.height != height {
            self.resize_surface(width, height)?;
        }
        self.render(quads)?;
        self.present()
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.release_surface();
        self.images.clear();
    }
}

impl Renderer for Engine {
    fn new(window: Arc<Window>, images: &[Image]) -> Self {
        Self::new_inner(window, images)
            .expect("failed to initialize Direct3D 11/DXGI/Direct2D renderer")
    }

    fn draw(&mut self, width: u32, height: u32, quads: &[Quad]) {
        if width == 0 || height == 0 {
            return;
        }
        if let Err(first_error) = self.try_draw_frame(width, height, quads) {
            self.release_surface();
            let retry = match self.create_surface(width, height) {
                Ok(()) => self.try_draw_frame(width, height, quads),
                Err(error) => Err(error),
            };
            if let Err(second_error) = retry {
                panic!(
                    "Direct2D/DXGI draw/present failed after surface rebuild (initial error: {first_error}): {second_error}"
                );
            }
        }
    }
}

fn main() {
    arena::run::<Engine>()
}
