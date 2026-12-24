use std::collections::{hash_map::Entry, HashMap, VecDeque};
use std::ffi::c_void;
use std::sync::Arc;

use windows::core::{w, Interface, Result as WindowsResult, BOOL};
use windows::Win32::Foundation::{HMODULE, HWND};
use windows::Win32::Graphics::{
    Direct2D::{
        Common::{
            D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F, D2D_SIZE_U,
        },
        D2D1CreateDevice, ID2D1Bitmap1, ID2D1Device, ID2D1DeviceContext, ID2D1Image,
        ID2D1SolidColorBrush, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_OPTIONS,
        D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_NONE, D2D1_BITMAP_OPTIONS_TARGET,
        D2D1_BITMAP_PROPERTIES1, D2D1_CREATION_PROPERTIES, D2D1_DEBUG_LEVEL_NONE,
        D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_DRAW_TEXT_OPTIONS_CLIP,
        D2D1_INTERPOLATION_MODE_LINEAR, D2D1_PRIMITIVE_BLEND_SOURCE_OVER, D2D1_ROUNDED_RECT,
        D2D1_THREADING_MODE_SINGLE_THREADED,
    },
    Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0},
    Direct3D11::{
        D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
        D3D11_CREATE_DEVICE_SINGLETHREADED, D3D11_SDK_VERSION,
    },
    DirectWrite::{
        DWriteCreateFactory, IDWriteFactory, IDWriteFontCollection, IDWriteTextFormat,
        IDWriteTextLayout, DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL,
        DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_BOLD,
        DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
        DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
        DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_WORD_WRAPPING_NO_WRAP,
    },
    Dxgi::{
        Common::{
            DXGI_ALPHA_MODE_IGNORE, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_UNKNOWN,
            DXGI_SAMPLE_DESC,
        },
        CreateDXGIFactory1, IDXGIAdapter, IDXGIDevice, IDXGIFactory2, IDXGIOutput, IDXGISurface,
        IDXGISwapChain1, DXGI_PRESENT, DXGI_SCALING_NONE, DXGI_SWAP_CHAIN_DESC1,
        DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_FLIP_DISCARD, DXGI_USAGE_RENDER_TARGET_OUTPUT,
    },
};
use windows_numerics::Vector2;
use winit::{
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};

use crate::effect_gpu::{EffectGpu, EffectKind, EffectUniforms};

const DPI: f32 = 96.0;
const BUFFER_COUNT: u32 = 2;
const MAX_TEXT_LAYOUTS: usize = 256;
type LayoutKey = (u64, u32, u32, u32, u32, u8);

#[derive(Clone, Copy, Debug)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a: 1.0,
        }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a: a as f32 / 255.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Weight {
    Normal,
    SemiBold,
    Bold,
}

#[derive(Clone, Copy, Debug)]
pub enum Align {
    Left,
    Center,
    Right,
}

struct Texture {
    bitmap: ID2D1Bitmap1,
    bytes: usize,
}

pub struct Renderer {
    textures: HashMap<u64, Texture>,
    text_formats: HashMap<(u32, u32), IDWriteTextFormat>,
    text_layouts: HashMap<LayoutKey, (String, IDWriteTextLayout)>,
    text_layout_order: VecDeque<LayoutKey>,
    rect_brush: ID2D1SolidColorBrush,
    text_brush: ID2D1SolidColorBrush,
    _text_factory: IDWriteFactory,
    target_bitmap: Option<ID2D1Bitmap1>,
    swap_chain: Option<IDXGISwapChain1>,
    d2d_context: ID2D1DeviceContext,
    _d2d_device: ID2D1Device,
    d3d_context: ID3D11DeviceContext,
    d3d_device: ID3D11Device,
    factory: IDXGIFactory2,
    effect: Option<EffectGpu>,
    hwnd: HWND,
    _window: Arc<Window>,
    width: u32,
    height: u32,
    in_frame: bool,
    clip_depth: u32,
}

impl Renderer {
    pub fn new(window: Arc<Window>) -> Self {
        let raw_handle = window
            .window_handle()
            .expect("Renderer::new: failed to obtain winit window handle")
            .as_raw();
        let RawWindowHandle::Win32(raw_handle) = raw_handle else {
            panic!("Renderer::new: Direct2D/DXGI renderer requires a Win32 HWND");
        };
        let hwnd = HWND(raw_handle.hwnd.get() as *mut c_void);

        let (d3d_device, d3d_context) = create_d3d_device().expect(
            "Renderer::new: failed to create hardware Direct3D 11 device or immediate context",
        );
        let dxgi_device: IDXGIDevice = d3d_device
            .cast()
            .expect("Renderer::new: failed to query IDXGIDevice from Direct3D 11 device");
        let factory: IDXGIFactory2 =
            unsafe { CreateDXGIFactory1() }.expect("Renderer::new: CreateDXGIFactory1 failed");
        let creation_properties = D2D1_CREATION_PROPERTIES {
            threadingMode: D2D1_THREADING_MODE_SINGLE_THREADED,
            debugLevel: D2D1_DEBUG_LEVEL_NONE,
            options: D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
        };
        let d2d_device = unsafe { D2D1CreateDevice(&dxgi_device, Some(&creation_properties)) }
            .expect("Renderer::new: D2D1CreateDevice failed");
        let d2d_context =
            unsafe { d2d_device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE) }
                .expect("Renderer::new: ID2D1Device::CreateDeviceContext failed");
        unsafe {
            d2d_context.SetDpi(DPI, DPI);
            d2d_context.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER);
        }
        let text_factory: IDWriteFactory =
            unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }
                .expect("Renderer::new: DWriteCreateFactory failed");
        let initial_color = D2D1_COLOR_F {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        };
        let rect_brush = unsafe { d2d_context.CreateSolidColorBrush(&initial_color, None) }
            .expect("Renderer::new: failed to create rectangle brush");
        let text_brush = unsafe { d2d_context.CreateSolidColorBrush(&initial_color, None) }
            .expect("Renderer::new: failed to create text brush");

        let size = window.inner_size();
        let mut renderer = Self {
            textures: HashMap::new(),
            text_formats: HashMap::new(),
            text_layouts: HashMap::new(),
            text_layout_order: VecDeque::new(),
            rect_brush,
            text_brush,
            _text_factory: text_factory,
            target_bitmap: None,
            swap_chain: None,
            d2d_context,
            _d2d_device: d2d_device,
            d3d_context,
            d3d_device,
            factory,
            effect: None,
            hwnd,
            _window: window,
            width: 0,
            height: 0,
            in_frame: false,
            clip_depth: 0,
        };
        renderer
            .create_surface(size.width.max(1), size.height.max(1))
            .expect(
                "Renderer::new: failed to create DXGI flip-discard swap chain or Direct2D target",
            );
        renderer
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        assert!(
            !self.in_frame,
            "Renderer::resize cannot be called while a frame is active"
        );
        let width = width.max(1);
        let height = height.max(1);
        if width == self.width && height == self.height {
            return;
        }

        self.release_target();
        let swap_chain = self
            .swap_chain
            .as_ref()
            .expect("Renderer::resize: swap chain has not been initialized");
        unsafe {
            swap_chain.ResizeBuffers(
                0,
                width,
                height,
                DXGI_FORMAT_UNKNOWN,
                DXGI_SWAP_CHAIN_FLAG(0),
            )
        }
        .unwrap_or_else(|error| {
            panic!("Renderer::resize: ResizeBuffers failed for {width}x{height}: {error}")
        });
        let target = create_target_bitmap(&self.d2d_context, swap_chain).unwrap_or_else(|error| {
            panic!(
                "Renderer::resize: CreateBitmapFromDxgiSurface failed for {width}x{height}: {error}"
            )
        });
        unsafe {
            self.d2d_context.SetTarget(&target);
        }
        self.target_bitmap = Some(target);
        self.width = width;
        self.height = height;
    }

    pub fn begin_frame(&mut self, clear: Color) {
        assert!(
            !self.in_frame,
            "Renderer::begin_frame called while a frame is already active"
        );
        assert!(
            self.target_bitmap.is_some(),
            "Renderer::begin_frame called without a Direct2D target"
        );
        let clear = clear_color(clear);
        unsafe {
            self.d2d_context.SetDpi(DPI, DPI);
            self.d2d_context
                .SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER);
            self.d2d_context.BeginDraw();
        }
        self.in_frame = true;
        self.clip_depth = 0;
        unsafe {
            self.d2d_context.Clear(Some(&clear));
        }
    }

    pub fn draw_rect(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, color: Color) {
        self.assert_in_frame("draw_rect");
        let Some(rect) = rect_from_xywh(x, y, w, h) else {
            return;
        };
        if !color.a.is_finite() || color.a <= 0.0 {
            return;
        }
        let color = d2d_color(color);
        unsafe {
            self.rect_brush.SetColor(&color);
            if radius.is_finite() && radius > 0.0 {
                let rounded = D2D1_ROUNDED_RECT {
                    rect,
                    radiusX: radius,
                    radiusY: radius,
                };
                self.d2d_context
                    .FillRoundedRectangle(&rounded, &self.rect_brush);
            } else {
                self.d2d_context.FillRectangle(&rect, &self.rect_brush);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_text(
        &mut self,
        text: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        size: f32,
        weight: Weight,
        align: Align,
        color: Color,
    ) {
        self.assert_in_frame("draw_text");
        if text.is_empty() || !size.is_finite() || size <= 0.0 {
            return;
        }
        if rect_from_xywh(x, y, w, h).is_none() {
            return;
        }
        if !color.a.is_finite() || color.a <= 0.0 {
            return;
        }

        let key = (
            text_hash(text),
            weight_value(weight),
            size.to_bits(),
            w.to_bits(),
            h.to_bits(),
            align_value(align),
        );
        let color = d2d_color(color);
        if let Some((cached_text, layout)) = self.text_layouts.get(&key) {
            if cached_text == text {
                unsafe {
                    self.text_brush.SetColor(&color);
                    self.d2d_context.DrawTextLayout(
                        Vector2 { X: x, Y: y },
                        layout,
                        &self.text_brush,
                        D2D1_DRAW_TEXT_OPTIONS_CLIP,
                    );
                }
                return;
            }
        }

        let wide: Vec<u16> = text.encode_utf16().collect();
        let layout = {
            let format_key = (weight_value(weight), size.to_bits());
            let format = match self.text_formats.entry(format_key) {
                Entry::Occupied(entry) => entry.into_mut(),
                Entry::Vacant(entry) => {
                    let format = create_text_format(&self._text_factory, size, weight)
                        .unwrap_or_else(|error| {
                            panic!(
                                "Renderer::draw_text: failed to create DirectWrite text format for {weight:?} at {size}: {error}"
                            )
                        });
                    entry.insert(format)
                }
            };
            unsafe { format.SetTextAlignment(text_alignment(align)) }.unwrap_or_else(|error| {
                panic!("Renderer::draw_text: IDWriteTextFormat::SetTextAlignment failed: {error}")
            });
            let format_ref: &IDWriteTextFormat = format;
            unsafe { self._text_factory.CreateTextLayout(&wide, format_ref, w, h) }.unwrap_or_else(
                |error| panic!("Renderer::draw_text: CreateTextLayout failed: {error}"),
            )
        };
        if self.text_layouts.len() >= MAX_TEXT_LAYOUTS {
            if let Some(oldest) = self.text_layout_order.pop_front() {
                self.text_layouts.remove(&oldest);
            }
        }
        self.text_layouts.insert(key, (text.to_owned(), layout));
        self.text_layout_order.push_back(key);
        let (_, layout) = self
            .text_layouts
            .get(&key)
            .expect("text layout was inserted immediately above");
        unsafe {
            self.text_brush.SetColor(&color);
            self.d2d_context.DrawTextLayout(
                Vector2 { X: x, Y: y },
                layout,
                &self.text_brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
            );
        }
    }

    pub fn upload_texture(&mut self, id: u64, width: u32, height: u32, rgba: &[u8]) {
        let bytes = validate_texture_data(id, width, height, rgba.len());
        let pitch = width * 4;
        let properties = bitmap_properties(D2D1_BITMAP_OPTIONS_NONE);
        let bitmap = {
            let bgra = rgba_to_bgra_premultiplied(rgba);
            unsafe {
                self.d2d_context.CreateBitmap(
                    D2D_SIZE_U { width, height },
                    Some(bgra.as_ptr().cast::<c_void>()),
                    pitch,
                    &properties,
                )
            }
            .unwrap_or_else(|error| {
                panic!(
                    "Renderer::upload_texture({id}): ID2D1DeviceContext::CreateBitmap failed for {width}x{height}: {error}"
                )
            })
        };
        self.textures.insert(id, Texture { bitmap, bytes });
    }

    pub fn remove_texture(&mut self, id: u64) {
        drop(self.textures.remove(&id));
    }

    pub fn render_effect(
        &mut self,
        kind: EffectKind,
        width: u32,
        height: u32,
        uniforms: &EffectUniforms,
    ) {
        assert!(
            !self.in_frame,
            "Renderer::render_effect must run before begin_frame so Direct2D state stays intact"
        );
        if self.effect.is_none() {
            let effect = EffectGpu::new(&self.d3d_device, &self.d3d_context, &self.d2d_context)
                .unwrap_or_else(|error| panic!("Renderer::render_effect: {error}"));
            self.effect = Some(effect);
        }
        self.effect
            .as_mut()
            .expect("effect was initialized immediately above")
            .render(kind, width, height, uniforms)
            .unwrap_or_else(|error| panic!("Renderer::render_effect({kind:?}): {error}"));
    }

    pub fn draw_effect(&mut self, kind: EffectKind, x: f32, y: f32, w: f32, h: f32, opacity: f32) {
        self.assert_in_frame("draw_effect");
        let Some(rect) = rect_from_xywh(x, y, w, h) else {
            return;
        };
        if let Some(effect) = &self.effect {
            effect.draw(kind, rect, opacity);
        }
    }

    pub fn effect_pass_size(&self, kind: EffectKind) -> Option<(u32, u32)> {
        self.effect
            .as_ref()
            .and_then(|effect| effect.pass_size(kind))
    }

    pub fn draw_texture(&mut self, id: u64, x: f32, y: f32, w: f32, h: f32, opacity: f32) {
        self.assert_in_frame("draw_texture");
        let Some(rect) = rect_from_xywh(x, y, w, h) else {
            return;
        };
        if opacity.is_nan() || opacity <= 0.0 {
            return;
        }
        let opacity = opacity.clamp(0.0, 1.0);
        let Some(texture) = self.textures.get(&id) else {
            return;
        };
        unsafe {
            self.d2d_context.DrawBitmap(
                &texture.bitmap,
                Some(&rect),
                opacity,
                D2D1_INTERPOLATION_MODE_LINEAR,
                None,
                None,
            );
        }
    }

    pub fn push_clip(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.assert_in_frame("push_clip");
        let rect = rect_from_xywh(x, y, w, h).unwrap_or(D2D_RECT_F {
            left: 0.0,
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
        });
        unsafe {
            self.d2d_context
                .PushAxisAlignedClip(&rect, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
        self.clip_depth += 1;
    }

    pub fn pop_clip(&mut self) {
        self.assert_in_frame("pop_clip");
        assert!(
            self.clip_depth > 0,
            "Renderer::pop_clip called without a matching push_clip"
        );
        unsafe {
            self.d2d_context.PopAxisAlignedClip();
        }
        self.clip_depth -= 1;
    }

    pub fn end_frame(&mut self) {
        assert!(
            self.in_frame,
            "Renderer::end_frame called without a matching begin_frame"
        );
        assert_eq!(
            self.clip_depth, 0,
            "Renderer::end_frame called with unbalanced push_clip/pop_clip"
        );
        let end_result = unsafe { self.d2d_context.EndDraw(None, None) };
        self.in_frame = false;
        self.clip_depth = 0;
        if let Err(error) = end_result {
            panic!("Renderer::end_frame: ID2D1DeviceContext::EndDraw failed: {error}");
        }
        let present_result = unsafe {
            self.swap_chain
                .as_ref()
                .expect("Renderer::end_frame: swap chain has not been initialized")
                .Present(1, DXGI_PRESENT(0))
        }
        .ok();
        if let Err(error) = present_result {
            panic!("Renderer::end_frame: IDXGISwapChain1::Present failed: {error}");
        }
    }

    pub fn texture_count(&self) -> usize {
        self.textures.len()
    }

    pub fn texture_bytes(&self) -> usize {
        self.textures.values().map(|texture| texture.bytes).sum()
    }

    fn assert_in_frame(&self, operation: &str) {
        assert!(
            self.in_frame,
            "Renderer::{operation} must be called between begin_frame and end_frame"
        );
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

    fn release_target(&mut self) {
        unsafe {
            self.d2d_context.SetTarget(None::<&ID2D1Image>);
        }
        self.target_bitmap = None;
        unsafe {
            self.d3d_context.Flush();
        }
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        self.release_target();
        self.swap_chain = None;
        self.textures.clear();
        self.text_formats.clear();
        self.text_layouts.clear();
        self.text_layout_order.clear();
        self.effect = None;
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

fn create_text_format(
    factory: &IDWriteFactory,
    size: f32,
    weight: Weight,
) -> WindowsResult<IDWriteTextFormat> {
    let format = unsafe {
        factory.CreateTextFormat(
            w!("Segoe UI"),
            None::<&IDWriteFontCollection>,
            dwrite_weight(weight),
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            w!("es-ES"),
        )
    }?;
    unsafe {
        format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR)?;
    }
    Ok(format)
}

fn weight_value(weight: Weight) -> u32 {
    match weight {
        Weight::Normal => 400,
        Weight::SemiBold => 600,
        Weight::Bold => 700,
    }
}

fn dwrite_weight(weight: Weight) -> DWRITE_FONT_WEIGHT {
    match weight {
        Weight::Normal => DWRITE_FONT_WEIGHT_NORMAL,
        Weight::SemiBold => DWRITE_FONT_WEIGHT_SEMI_BOLD,
        Weight::Bold => DWRITE_FONT_WEIGHT_BOLD,
    }
}

fn text_alignment(align: Align) -> DWRITE_TEXT_ALIGNMENT {
    match align {
        Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
        Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
        Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
    }
}

fn align_value(align: Align) -> u8 {
    match align {
        Align::Left => 0,
        Align::Center => 1,
        Align::Right => 2,
    }
}

fn text_hash(text: &str) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn clamp_channel(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn d2d_color(color: Color) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: clamp_channel(color.r),
        g: clamp_channel(color.g),
        b: clamp_channel(color.b),
        a: clamp_channel(color.a),
    }
}

fn clear_color(color: Color) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: clamp_channel(color.r),
        g: clamp_channel(color.g),
        b: clamp_channel(color.b),
        a: 1.0,
    }
}

fn rect_from_xywh(x: f32, y: f32, w: f32, h: f32) -> Option<D2D_RECT_F> {
    if !x.is_finite() || !y.is_finite() || !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0
    {
        return None;
    }
    let right = x + w;
    let bottom = y + h;
    if !right.is_finite() || !bottom.is_finite() {
        return None;
    }
    Some(D2D_RECT_F {
        left: x,
        top: y,
        right,
        bottom,
    })
}

fn validate_texture_data(id: u64, width: u32, height: u32, data_len: usize) -> usize {
    assert!(
        width > 0 && height > 0,
        "Renderer::upload_texture({id}): dimensions must be non-zero (got {width}x{height})"
    );
    assert!(
        width <= u32::MAX / 4,
        "Renderer::upload_texture({id}): width {width} exceeds the Direct2D row pitch limit"
    );
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|pixels| pixels.checked_mul(4))
        .unwrap_or_else(|| {
            panic!(
                "Renderer::upload_texture({id}): dimensions {width}x{height} overflow byte length"
            )
        });
    assert_eq!(
        data_len, expected,
        "Renderer::upload_texture({id}): RGBA buffer length {} does not match {width}x{height} (expected {expected} bytes)",
        data_len
    );
    expected
}

fn rgba_to_bgra_premultiplied(rgba: &[u8]) -> Vec<u8> {
    let mut bgra = Vec::with_capacity(rgba.len());
    for pixel in rgba.as_chunks::<4>().0 {
        let alpha = pixel[3];
        let premultiply = |channel: u8| ((u16::from(channel) * u16::from(alpha) + 127) / 255) as u8;
        bgra.extend_from_slice(&[
            premultiply(pixel[2]),
            premultiply(pixel[1]),
            premultiply(pixel[0]),
            alpha,
        ]);
    }
    bgra
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_constructors_and_clear_alpha() {
        let rgb = Color::rgb(255, 0, 128);
        assert_eq!(rgb.r, 1.0);
        assert_eq!(rgb.g, 0.0);
        assert_eq!(rgb.b, 128.0 / 255.0);
        assert_eq!(rgb.a, 1.0);

        let rgba = Color::rgba(255, 128, 0, 64);
        assert_eq!(rgba.a, 64.0 / 255.0);
        assert_eq!(clear_color(rgba).a, 1.0);
    }

    #[test]
    fn converts_rgba_to_premultiplied_bgra() {
        let rgba = [255, 128, 0, 255, 200, 100, 50, 128, 10, 20, 30, 0];
        assert_eq!(
            rgba_to_bgra_premultiplied(&rgba),
            vec![0, 128, 255, 255, 25, 50, 100, 128, 0, 0, 0, 0]
        );
    }

    #[test]
    fn validates_texture_data() {
        assert_eq!(validate_texture_data(7, 2, 3, 24), 24);
        assert!(std::panic::catch_unwind(|| validate_texture_data(7, 0, 3, 0)).is_err());
        assert!(std::panic::catch_unwind(|| validate_texture_data(7, 2, 3, 23)).is_err());
    }
}
