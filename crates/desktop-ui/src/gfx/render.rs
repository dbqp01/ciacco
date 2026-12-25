use std::collections::{hash_map::Entry, HashMap, VecDeque};
use std::f32::consts::PI;
use std::ffi::c_void;
use std::sync::Arc;

use windows::core::{w, Interface, Result as WindowsResult, BOOL, PCWSTR};
use windows::Win32::Foundation::{HMODULE, HWND};
use windows::Win32::Graphics::{
    Direct2D::{
        CLSID_D2D1GaussianBlur,
        Common::{
            D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BORDER_MODE_HARD, D2D1_COLOR_F,
            D2D1_COMPOSITE_MODE_SOURCE_OVER, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN,
            D2D1_FILL_MODE_ALTERNATE, D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT, D2D_RECT_F,
            D2D_SIZE_F, D2D_SIZE_U,
        },
        D2D1CreateDevice, ID2D1Bitmap1, ID2D1BitmapBrush1, ID2D1Device, ID2D1DeviceContext,
        ID2D1DeviceContext5, ID2D1Effect, ID2D1Factory, ID2D1Geometry, ID2D1Image,
        ID2D1LinearGradientBrush, ID2D1PathGeometry, ID2D1RadialGradientBrush, ID2D1RenderTarget,
        ID2D1SolidColorBrush, ID2D1StrokeStyle, ID2D1SvgDocument, ID2D1SvgPathData,
        D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE,
        D2D1_ARC_SIZE_SMALL, D2D1_BITMAP_OPTIONS, D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
        D2D1_BITMAP_OPTIONS_NONE, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1,
        D2D1_CAP_STYLE_ROUND, D2D1_CREATION_PROPERTIES, D2D1_DASH_STYLE_SOLID,
        D2D1_DEBUG_LEVEL_NONE, D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_DRAW_TEXT_OPTIONS_CLIP,
        D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2,
        D2D1_GAUSSIANBLUR_OPTIMIZATION_BALANCED, D2D1_GAUSSIANBLUR_PROP_BORDER_MODE,
        D2D1_GAUSSIANBLUR_PROP_OPTIMIZATION, D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION,
        D2D1_INTERPOLATION_MODE_LINEAR, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
        D2D1_LINE_JOIN_ROUND, D2D1_PRIMITIVE_BLEND_SOURCE_OVER, D2D1_PROPERTY_TYPE_ENUM,
        D2D1_PROPERTY_TYPE_FLOAT, D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1_ROUNDED_RECT,
        D2D1_STROKE_STYLE_PROPERTIES, D2D1_SVG_ATTRIBUTE_STRING_TYPE_SVG,
        D2D1_SWEEP_DIRECTION_CLOCKWISE, D2D1_THREADING_MODE_SINGLE_THREADED,
    },
    Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0},
    Direct3D11::{
        D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D,
        D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
        D3D11_CREATE_DEVICE_SINGLETHREADED, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC,
        D3D11_USAGE_DEFAULT,
    },
    DirectWrite::{
        DWriteCreateFactory, IDWriteFactory, IDWriteFontCollection, IDWriteTextFormat,
        IDWriteTextLayout, IDWriteTextLayout1, DWRITE_FACTORY_TYPE_SHARED,
        DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
        DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL,
        DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
        DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER,
        DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS,
        DWRITE_TEXT_RANGE, DWRITE_WORD_WRAPPING_NO_WRAP,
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
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows_numerics::{Matrix3x2, Vector2};
use winit::{
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};

pub use crate::theme::Color;

use super::effect::{EffectGpu, EffectKind, EffectUniforms};

const DPI: f32 = 96.0;
const BUFFER_COUNT: u32 = 2;
const MAX_TEXT_LAYOUTS: usize = 256;
const MAX_MEASURE_CACHE: usize = 256;
type LayoutKey = (u64, FontFace, u32, u32, u32, u32, u8, bool, u32);
type FormatKey = (FontFace, u32, u32, u8, bool);
type MeasureKey = (u64, FontFace, u32, u32);

#[derive(Clone, Copy, Debug)]
pub enum Weight {
    Normal,
    Medium,
    SemiBold,
    Bold,
    /// DirectWrite numeric weight for the fractional weights used by QML
    /// (`650`, `680`, …). Values are clamped to the OpenType 1–999 range.
    Numeric(u16),
}

#[derive(Clone, Copy, Debug)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FontFace {
    Ui,
    Display,
    Mono,
    Editorial,
    Icons,
}

impl FontFace {
    fn family(self) -> PCWSTR {
        match self {
            Self::Ui => w!("Segoe UI Variable Text"),
            Self::Display => w!("Segoe UI Variable Display"),
            Self::Mono => w!("Cascadia Mono"),
            Self::Editorial => w!("Georgia"),
            Self::Icons => w!("Segoe MDL2 Assets"),
        }
    }
}

struct Texture {
    brush: ID2D1BitmapBrush1,
    bitmap: ID2D1Bitmap1,
    bytes: usize,
}

/// A device-context offscreen surface reused across frames. Static UI layers
/// (the immersive backdrop and the non-active lyric rows) are rasterized here
/// only when their key changes and composited with one bitmap draw per frame.
struct Layer {
    key: u64,
    pixel_x: i32,
    pixel_y: i32,
    width: u32,
    height: u32,
    dpi_scale: f32,
    _texture: ID3D11Texture2D,
    bitmap: ID2D1Bitmap1,
}

struct BlurScratch {
    width: u32,
    height: u32,
    dpi: f32,
    _texture: ID3D11Texture2D,
    bitmap: ID2D1Bitmap1,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct LinearBrushKey {
    vertical: bool,
    geometry: [u32; 4],
    start: [u32; 4],
    end: [u32; 4],
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct RadialBrushKey {
    center: [u32; 2],
    radius: [u32; 2],
    inner: [u32; 4],
    outer: [u32; 4],
}

pub struct Renderer {
    textures: HashMap<u64, Texture>,
    layers: HashMap<&'static str, Layer>,
    linear_brushes: HashMap<LinearBrushKey, ID2D1LinearGradientBrush>,
    radial_brushes: HashMap<RadialBrushKey, ID2D1RadialGradientBrush>,
    text_formats: HashMap<FormatKey, IDWriteTextFormat>,
    text_layouts: HashMap<LayoutKey, (String, IDWriteTextLayout)>,
    text_layout_order: VecDeque<LayoutKey>,
    measure_widths: HashMap<MeasureKey, (String, f32)>,
    measure_order: VecDeque<MeasureKey>,
    rect_brush: ID2D1SolidColorBrush,
    text_brush: ID2D1SolidColorBrush,
    round_stroke: ID2D1StrokeStyle,
    glyphs: HashMap<&'static str, ID2D1Geometry>,
    mark_outer_arc: ID2D1PathGeometry,
    mark_gloss_arc: ID2D1PathGeometry,
    _text_factory: IDWriteFactory,
    target_bitmap: Option<ID2D1Bitmap1>,
    swap_chain: Option<IDXGISwapChain1>,
    d2d_context: ID2D1DeviceContext,
    _d2d_device: ID2D1Device,
    d3d_context: ID3D11DeviceContext,
    d3d_device: ID3D11Device,
    factory: IDXGIFactory2,
    effect: Option<EffectGpu>,
    blur_scratch: Option<BlurScratch>,
    blur_effect: Option<ID2D1Effect>,
    svg_docs: HashMap<u64, (String, ID2D1SvgDocument)>,
    hwnd: HWND,
    _window: Arc<Window>,
    width: u32,
    height: u32,
    dpi_scale: f32,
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
        // SAFETY: DXGI factory creation has no caller-owned pointer preconditions.
        let factory: IDXGIFactory2 =
            unsafe { CreateDXGIFactory1() }.expect("Renderer::new: CreateDXGIFactory1 failed");
        let creation_properties = D2D1_CREATION_PROPERTIES {
            threadingMode: D2D1_THREADING_MODE_SINGLE_THREADED,
            debugLevel: D2D1_DEBUG_LEVEL_NONE,
            options: D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
        };
        // SAFETY: dxgi_device and creation_properties are live for the call.
        let d2d_device = unsafe { D2D1CreateDevice(&dxgi_device, Some(&creation_properties)) }
            .expect("Renderer::new: D2D1CreateDevice failed");
        // SAFETY: d2d_device is a live Direct2D device interface.
        let d2d_context =
            unsafe { d2d_device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE) }
                .expect("Renderer::new: ID2D1Device::CreateDeviceContext failed");
        // SAFETY: d2d_context is live and configured for single-threaded rendering.
        unsafe {
            d2d_context.SetDpi(DPI, DPI);
            d2d_context.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER);
        }
        // SAFETY: DirectWrite factory creation has no caller-owned pointer preconditions.
        let text_factory: IDWriteFactory =
            unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }
                .expect("Renderer::new: DWriteCreateFactory failed");
        let initial_color = D2D1_COLOR_F {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        };
        // SAFETY: initial_color lives through brush creation on the live context.
        let rect_brush = unsafe { d2d_context.CreateSolidColorBrush(&initial_color, None) }
            .expect("Renderer::new: failed to create rectangle brush");
        // SAFETY: initial_color lives through brush creation on the live context.
        let text_brush = unsafe { d2d_context.CreateSolidColorBrush(&initial_color, None) }
            .expect("Renderer::new: failed to create text brush");
        // SAFETY: d2d_context is a live Direct2D resource created above.
        let d2d_factory: ID2D1Factory = unsafe { d2d_context.GetFactory() }
            .expect("Renderer::new: ID2D1Resource::GetFactory failed");
        let stroke_properties = D2D1_STROKE_STYLE_PROPERTIES {
            startCap: D2D1_CAP_STYLE_ROUND,
            endCap: D2D1_CAP_STYLE_ROUND,
            dashCap: D2D1_CAP_STYLE_ROUND,
            lineJoin: D2D1_LINE_JOIN_ROUND,
            miterLimit: 10.0,
            dashStyle: D2D1_DASH_STYLE_SOLID,
            dashOffset: 0.0,
        };
        // SAFETY: properties remain valid for the duration of the call.
        let round_stroke = unsafe { d2d_factory.CreateStrokeStyle(&stroke_properties, None) }
            .expect("Renderer::new: CreateStrokeStyle failed");
        let mark_outer_arc = create_unit_arc(&d2d_factory, PI * 0.25, PI * 1.75)
            .expect("Renderer::new: CreatePathGeometry failed");
        let mark_gloss_arc = create_unit_arc(&d2d_factory, PI * 1.11, PI * 1.39)
            .expect("Renderer::new: CreatePathGeometry failed");

        let size = window.inner_size();
        let mut renderer = Self {
            textures: HashMap::new(),
            layers: HashMap::new(),
            linear_brushes: HashMap::new(),
            radial_brushes: HashMap::new(),
            text_formats: HashMap::new(),
            text_layouts: HashMap::new(),
            text_layout_order: VecDeque::new(),
            measure_widths: HashMap::new(),
            measure_order: VecDeque::new(),
            rect_brush,
            text_brush,
            round_stroke,
            glyphs: load_glyphs(&d2d_context).unwrap_or_default(),
            mark_outer_arc,
            mark_gloss_arc,
            _text_factory: text_factory,
            target_bitmap: None,
            swap_chain: None,
            d2d_context,
            _d2d_device: d2d_device,
            d3d_context,
            d3d_device,
            factory,
            effect: None,
            blur_scratch: None,
            blur_effect: None,
            svg_docs: HashMap::new(),
            hwnd,
            _window: window,
            width: 0,
            height: 0,
            dpi_scale: 1.0,
            in_frame: false,
            clip_depth: 0,
        };
        renderer.set_scale_factor(renderer._window.scale_factor() as f32);
        renderer
            .create_surface(size.width.max(1), size.height.max(1))
            .expect(
                "Renderer::new: failed to create DXGI flip-discard swap chain or Direct2D target",
            );
        renderer
    }

    pub fn set_scale_factor(&mut self, scale: f32) {
        let scale = if scale.is_finite() && scale > 0.0 {
            scale.clamp(0.25, 8.0)
        } else {
            1.0
        };
        self.dpi_scale = scale;
        let dpi = DPI * scale;
        // SAFETY: changing the DPI of a live, non-drawing Direct2D context is allowed.
        unsafe {
            self.d2d_context.SetDpi(dpi, dpi);
        }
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

        self.layers.clear();
        self.linear_brushes.clear();
        self.radial_brushes.clear();
        self.release_target();
        let swap_chain = self
            .swap_chain
            .as_ref()
            .expect("Renderer::resize: swap chain has not been initialized");
        // SAFETY: the Direct2D target was released and the swap chain is live.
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
        // SAFETY: target is a live bitmap belonging to this Direct2D context.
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
        // SAFETY: the configured context is not drawing and the frame guard is clear.
        unsafe {
            let dpi = DPI * self.dpi_scale;
            self.d2d_context.SetDpi(dpi, dpi);
            self.d2d_context
                .SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER);
            self.d2d_context.BeginDraw();
        }
        self.in_frame = true;
        self.clip_depth = 0;
        // SAFETY: a Direct2D frame is active after BeginDraw.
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
        // SAFETY: brush and context are live within an active frame.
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

    pub fn stroke_rect(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, color: Color) {
        self.assert_in_frame("stroke_rect");
        let Some(rect) = rect_from_xywh(x + 0.5, y + 0.5, w - 1.0, h - 1.0) else {
            return;
        };
        let radius = (radius - 0.5).max(0.0);
        let shape = D2D1_ROUNDED_RECT {
            rect,
            radiusX: radius,
            radiusY: radius,
        };
        // SAFETY: the brush belongs to the active device and the shape lives through the call.
        unsafe {
            self.rect_brush.SetColor(&d2d_color(color));
            self.d2d_context
                .DrawRoundedRectangle(&shape, &self.rect_brush, 1.0, None);
        }
    }

    pub fn is_maximized(&self) -> bool {
        self._window.is_maximized()
    }

    pub fn draw_glyph(
        &mut self,
        name: &str,
        x: f32,
        y: f32,
        size: f32,
        filled: bool,
        color: Color,
    ) -> bool {
        let stroke = if size.is_finite() && size > 0.0 {
            (29.0 / size).clamp(1.8, 2.35)
        } else {
            1.8
        };
        self.draw_glyph_stroked(name, x, y, size, filled, stroke, color)
    }

    /// Draws an AppIcon path with an explicit 24-unit-grid stroke width.
    /// `IconButton` uses 2.15 by default instead of `AppIcon`'s 1.8.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_glyph_stroked(
        &mut self,
        name: &str,
        x: f32,
        y: f32,
        size: f32,
        filled: bool,
        stroke_width: f32,
        color: Color,
    ) -> bool {
        if !self.glyphs.contains_key(name) {
            return false;
        }
        if size <= 0.0 || !size.is_finite() {
            return true;
        }
        let scale = size / 24.0;
        let transform = Matrix3x2 {
            M11: scale,
            M12: 0.0,
            M21: 0.0,
            M22: scale,
            M31: x,
            M32: y,
        };
        self.draw_glyph_stroked_transformed(name, &transform, filled, stroke_width, color)
    }

    /// Draws the same AppIcon path rotated 180°, as QML does for an open
    /// disclosure chevron.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_glyph_stroked_flipped(
        &mut self,
        name: &str,
        x: f32,
        y: f32,
        size: f32,
        filled: bool,
        stroke_width: f32,
        color: Color,
    ) -> bool {
        if !self.glyphs.contains_key(name) {
            return false;
        }
        if size <= 0.0 || !size.is_finite() {
            return true;
        }
        let scale = -size / 24.0;
        let transform = Matrix3x2 {
            M11: scale,
            M12: 0.0,
            M21: 0.0,
            M22: scale,
            M31: x + size,
            M32: y + size,
        };
        self.draw_glyph_stroked_transformed(name, &transform, filled, stroke_width, color)
    }

    fn draw_glyph_stroked_transformed(
        &mut self,
        name: &str,
        transform: &Matrix3x2,
        filled: bool,
        stroke_width: f32,
        color: Color,
    ) -> bool {
        let Some(path) = self.glyphs.get(name) else {
            return false;
        };
        let stroke = (if stroke_width.is_finite() {
            stroke_width.max(1.8)
        } else {
            1.8
        })
        .min(2.35);
        let mut base = Matrix3x2::identity();
        // SAFETY: renderer-owned resources are live and the base transform is
        // queried and restored around this local drawing operation.
        unsafe {
            self.d2d_context.GetTransform(&mut base);
            let combined = compose_transform(transform, &base);
            self.rect_brush.SetColor(&d2d_color(color));
            self.d2d_context.SetTransform(&combined);
            if filled {
                self.d2d_context.FillGeometry(path, &self.rect_brush, None);
            } else {
                self.d2d_context
                    .DrawGeometry(path, &self.rect_brush, stroke, &self.round_stroke);
            }
            self.d2d_context.SetTransform(&base);
        }
        true
    }

    /// Returns the DirectWrite advance width used by `draw_text_face`.
    /// Callers use it to place adjacent controls without guessing glyph widths.
    pub fn measure_text_width(
        &mut self,
        text: &str,
        size: f32,
        weight: Weight,
        face: FontFace,
    ) -> f32 {
        if text.is_empty() || !size.is_finite() || size <= 0.0 {
            return 0.0;
        }
        let key: MeasureKey = (text_hash(text), face, weight_value(weight), size.to_bits());
        if let Some((cached_text, width)) = self.measure_widths.get(&key) {
            if cached_text == text {
                return *width;
            }
        }
        let wide: Vec<u16> = text.encode_utf16().collect();
        let format_key = text_format_key(face, weight, size, Align::Left, false);
        let format = match self.text_formats.entry(format_key) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                let Ok(format) =
                    create_text_format(&self._text_factory, size, weight, face, Align::Left, false)
                else {
                    return 0.0;
                };
                entry.insert(format)
            }
        };
        let format_ref: &IDWriteTextFormat = format;
        // SAFETY: text and format are live for the layout creation call.
        let Ok(layout) = (unsafe {
            self._text_factory
                .CreateTextLayout(&wide, format_ref, 4096.0, 4096.0)
        }) else {
            return 0.0;
        };
        let mut metrics = DWRITE_TEXT_METRICS::default();
        // SAFETY: layout is live and metrics is a valid writable out pointer.
        if unsafe { layout.GetMetrics(&mut metrics) }.is_err() {
            return 0.0;
        }
        let width = if metrics.widthIncludingTrailingWhitespace.is_finite() {
            metrics.widthIncludingTrailingWhitespace.max(0.0)
        } else {
            0.0
        };
        if self.measure_widths.len() >= MAX_MEASURE_CACHE {
            if let Some(oldest) = self.measure_order.pop_front() {
                self.measure_widths.remove(&oldest);
            }
        }
        self.measure_widths.insert(key, (text.to_owned(), width));
        self.measure_order.push_back(key);
        width
    }

    pub fn draw_ellipse(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color) {
        self.assert_in_frame("draw_ellipse");
        if !w.is_finite()
            || !h.is_finite()
            || w <= 0.0
            || h <= 0.0
            || !color.a.is_finite()
            || color.a <= 0.0
        {
            return;
        }
        let color = d2d_color(color);
        let ellipse = D2D1_ELLIPSE {
            point: Vector2 {
                X: x + w * 0.5,
                Y: y + h * 0.5,
            },
            radiusX: w * 0.5,
            radiusY: h * 0.5,
        };
        // SAFETY: brush and context are live within an active frame.
        unsafe {
            self.rect_brush.SetColor(&color);
            self.d2d_context.FillEllipse(&ellipse, &self.rect_brush);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_brand_mark(
        &mut self,
        center_x: f32,
        center_y: f32,
        size: f32,
        rotation: f32,
        outer: Color,
        inner: Color,
        dot: Color,
        energy: f32,
        playing: bool,
    ) {
        self.assert_in_frame("draw_brand_mark");
        if !center_x.is_finite()
            || !center_y.is_finite()
            || !size.is_finite()
            || size <= 0.0
            || !rotation.is_finite()
        {
            return;
        }
        let energy = if energy.is_finite() {
            energy.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let scale = size / 24.0;
        if playing {
            draw_unit_arc(
                &self.d2d_context,
                &self.text_brush,
                &self.round_stroke,
                &self.mark_gloss_arc,
                center_x,
                center_y,
                8.2 * scale,
                rotation,
                1.1 * scale,
                Color::WHITE.with_alpha(0.42),
            );
        }
        draw_unit_arc(
            &self.d2d_context,
            &self.text_brush,
            &self.round_stroke,
            &self.mark_outer_arc,
            center_x,
            center_y,
            8.2 * scale,
            rotation,
            2.6 * scale,
            outer,
        );
        draw_unit_arc(
            &self.d2d_context,
            &self.text_brush,
            &self.round_stroke,
            &self.mark_outer_arc,
            center_x,
            center_y,
            4.6 * scale,
            rotation,
            2.2 * scale,
            inner,
        );
        let dot_size = (size * 0.20).max(4.0) * (1.0 + energy * 0.38);
        self.draw_ellipse(
            center_x - dot_size * 0.5,
            center_y - dot_size * 0.5,
            dot_size,
            dot_size,
            dot,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_gradient_v(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        top: Color,
        bottom: Color,
    ) {
        self.assert_in_frame("draw_gradient_v");
        let Some(rect) = rect_from_xywh(x, y, w, h) else {
            return;
        };
        let Some((top, bottom, opacity)) = normalized_gradient_pair(top, bottom) else {
            return;
        };
        let stops = gradient_stops(top, bottom);
        let key = LinearBrushKey {
            vertical: true,
            geometry: [x.to_bits(), y.to_bits(), w.to_bits(), h.to_bits()],
            start: color_key(top),
            end: color_key(bottom),
        };
        let properties = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: Vector2 { X: x, Y: y },
            endPoint: Vector2 { X: x, Y: y + h },
        };
        let brush = self.linear_gradient_brush(key, properties, &stops);
        unsafe {
            // SAFETY: the gradient brush belongs to this renderer's Direct2D device context.
            brush.SetOpacity(opacity);
            if radius.is_finite() && radius > 0.0 {
                let rounded = D2D1_ROUNDED_RECT {
                    rect,
                    radiusX: radius,
                    radiusY: radius,
                };
                self.d2d_context.FillRoundedRectangle(&rounded, &brush);
            } else {
                self.d2d_context.FillRectangle(&rect, &brush);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_gradient_h(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        left: Color,
        right: Color,
    ) {
        self.assert_in_frame("draw_gradient_h");
        let Some(rect) = rect_from_xywh(x, y, w, h) else {
            return;
        };
        let Some((left, right, opacity)) = normalized_gradient_pair(left, right) else {
            return;
        };
        let stops = gradient_stops(left, right);
        let key = LinearBrushKey {
            vertical: false,
            geometry: [x.to_bits(), y.to_bits(), w.to_bits(), h.to_bits()],
            start: color_key(left),
            end: color_key(right),
        };
        let properties = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: Vector2 { X: x, Y: y },
            endPoint: Vector2 { X: x + w, Y: y },
        };
        let brush = self.linear_gradient_brush(key, properties, &stops);
        unsafe {
            // SAFETY: the gradient brush belongs to this renderer's Direct2D device context.
            brush.SetOpacity(opacity);
            if radius.is_finite() && radius > 0.0 {
                let rounded = D2D1_ROUNDED_RECT {
                    rect,
                    radiusX: radius,
                    radiusY: radius,
                };
                self.d2d_context.FillRoundedRectangle(&rounded, &brush);
            } else {
                self.d2d_context.FillRectangle(&rect, &brush);
            }
        }
    }

    /// Fills a rectangle with a multi-stop vertical gradient. The Now Playing
    /// scrims use four stops with a flat middle section; drawing them as one
    /// brush avoids one-pixel seams at fractional physical positions.
    pub fn draw_gradient_v_stops(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        stops: &[(f32, Color)],
    ) {
        self.assert_in_frame("draw_gradient_v_stops");
        let Some(rect) = rect_from_xywh(x, y, w, h) else {
            return;
        };
        if stops.len() < 2 || stops.iter().all(|(_, color)| color.a <= 0.0) {
            return;
        }
        let gradient: Vec<D2D1_GRADIENT_STOP> = stops
            .iter()
            .map(|(position, color)| D2D1_GRADIENT_STOP {
                position: if position.is_finite() {
                    position.clamp(0.0, 1.0)
                } else {
                    0.0
                },
                color: d2d_color(*color),
            })
            .collect();
        let properties = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: Vector2 { X: x, Y: y },
            endPoint: Vector2 { X: x, Y: y + h },
        };
        let render_target: &ID2D1RenderTarget = &self.d2d_context;
        let collection = unsafe {
            // SAFETY: render_target is live and gradient remains valid for the call.
            render_target.CreateGradientStopCollection(
                &gradient,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )
        }
        .unwrap_or_else(|error| {
            panic!(
                "Renderer::draw_gradient_v_stops: ID2D1RenderTarget::CreateGradientStopCollection failed: {error}"
            )
        });
        let brush = unsafe {
            // SAFETY: properties and collection live through the creation call.
            render_target.CreateLinearGradientBrush(&properties, None, &collection)
        }
        .unwrap_or_else(|error| {
            panic!(
                "Renderer::draw_gradient_v_stops: ID2D1RenderTarget::CreateLinearGradientBrush failed: {error}"
            )
        });
        unsafe {
            // SAFETY: the brush belongs to this renderer's Direct2D device context.
            if radius.is_finite() && radius > 0.0 {
                let rounded = D2D1_ROUNDED_RECT {
                    rect,
                    radiusX: radius,
                    radiusY: radius,
                };
                self.d2d_context.FillRoundedRectangle(&rounded, &brush);
            } else {
                self.d2d_context.FillRectangle(&rect, &brush);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_radial_glow(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        center_x: f32,
        center_y: f32,
        radius_x: f32,
        radius_y: f32,
        inner: Color,
        outer: Color,
    ) {
        self.assert_in_frame("draw_radial_glow");
        let Some(rect) = rect_from_xywh(x, y, w, h) else {
            return;
        };
        if !radius_x.is_finite() || !radius_y.is_finite() || radius_x <= 0.0 || radius_y <= 0.0 {
            return;
        }
        let Some((inner, outer, opacity)) = normalized_gradient_pair(inner, outer) else {
            return;
        };
        let stops = gradient_stops(inner, outer);
        let key = RadialBrushKey {
            center: [center_x.to_bits(), center_y.to_bits()],
            radius: [radius_x.to_bits(), radius_y.to_bits()],
            inner: color_key(inner),
            outer: color_key(outer),
        };
        let properties = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
            center: Vector2 {
                X: center_x,
                Y: center_y,
            },
            gradientOriginOffset: Vector2 { X: 0.0, Y: 0.0 },
            radiusX: radius_x,
            radiusY: radius_y,
        };
        let brush = self.radial_gradient_brush(key, properties, &stops);
        unsafe {
            // SAFETY: the gradient brush belongs to this renderer's Direct2D device context.
            brush.SetOpacity(opacity);
            self.d2d_context.FillRectangle(&rect, &brush);
        }
    }

    fn linear_gradient_brush(
        &mut self,
        key: LinearBrushKey,
        properties: D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
        stops: &[D2D1_GRADIENT_STOP; 2],
    ) -> ID2D1LinearGradientBrush {
        if let Some(brush) = self.linear_brushes.get(&key) {
            return brush.clone();
        }
        if self.linear_brushes.len() >= 256 {
            self.linear_brushes.clear();
        }
        let render_target: &ID2D1RenderTarget = &self.d2d_context;
        let collection = unsafe {
            // SAFETY: render_target is live and stops remains valid for the call.
            render_target.CreateGradientStopCollection(
                stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )
        }
        .unwrap_or_else(|error| {
            panic!("Renderer::linear_gradient_brush: CreateGradientStopCollection failed: {error}")
        });
        let brush = unsafe {
            // SAFETY: properties and collection live through the creation call.
            render_target.CreateLinearGradientBrush(&properties, None, &collection)
        }
        .unwrap_or_else(|error| {
            panic!("Renderer::linear_gradient_brush: CreateLinearGradientBrush failed: {error}")
        });
        self.linear_brushes.insert(key, brush.clone());
        brush
    }

    fn radial_gradient_brush(
        &mut self,
        key: RadialBrushKey,
        properties: D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES,
        stops: &[D2D1_GRADIENT_STOP; 2],
    ) -> ID2D1RadialGradientBrush {
        if let Some(brush) = self.radial_brushes.get(&key) {
            return brush.clone();
        }
        if self.radial_brushes.len() >= 128 {
            self.radial_brushes.clear();
        }
        let render_target: &ID2D1RenderTarget = &self.d2d_context;
        let collection = unsafe {
            // SAFETY: render_target is live and stops remains valid for the call.
            render_target.CreateGradientStopCollection(
                stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )
        }
        .unwrap_or_else(|error| {
            panic!("Renderer::radial_gradient_brush: CreateGradientStopCollection failed: {error}")
        });
        let brush = unsafe {
            // SAFETY: properties and collection live through the creation call.
            render_target.CreateRadialGradientBrush(&properties, None, &collection)
        }
        .unwrap_or_else(|error| {
            panic!("Renderer::radial_gradient_brush: CreateRadialGradientBrush failed: {error}")
        });
        self.radial_brushes.insert(key, brush.clone());
        brush
    }

    /// Draws a radial light with a calibrated power falloff. Qt's backdrop
    /// combines palette washes with a still Synesthesia frame; a linear
    /// two-stop glow cannot reproduce that profile, while a dense stop table
    /// keeps the same single Direct2D draw call per light.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_radial_bloom(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        center_x: f32,
        center_y: f32,
        radius_x: f32,
        radius_y: f32,
        color: Color,
        power: f32,
    ) {
        self.assert_in_frame("draw_radial_bloom");
        let Some(rect) = rect_from_xywh(x, y, w, h) else {
            return;
        };
        if !radius_x.is_finite()
            || !radius_y.is_finite()
            || radius_x <= 0.0
            || radius_y <= 0.0
            || !color.a.is_finite()
            || color.a <= 0.0
        {
            return;
        }
        let power = if power.is_finite() {
            power.clamp(0.25, 4.0)
        } else {
            1.0
        };
        const STEPS: usize = 12;
        let stops: Vec<D2D1_GRADIENT_STOP> = (0..=STEPS)
            .map(|index| {
                let distance = index as f32 / STEPS as f32;
                let alpha = (color.a * (1.0 - distance)).clamp(0.0, 1.0).powf(power);
                D2D1_GRADIENT_STOP {
                    position: distance,
                    color: d2d_color(color.with_alpha(alpha)),
                }
            })
            .collect();
        let properties = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
            center: Vector2 {
                X: center_x,
                Y: center_y,
            },
            gradientOriginOffset: Vector2 { X: 0.0, Y: 0.0 },
            radiusX: radius_x,
            radiusY: radius_y,
        };
        let render_target: &ID2D1RenderTarget = &self.d2d_context;
        let collection = unsafe {
            // SAFETY: render_target is live and stops remains valid for the call.
            render_target.CreateGradientStopCollection(
                &stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )
        }
        .unwrap_or_else(|error| {
            panic!(
                "Renderer::draw_radial_bloom: ID2D1RenderTarget::CreateGradientStopCollection failed: {error}"
            )
        });
        let brush = unsafe {
            // SAFETY: properties and collection live through the creation call.
            render_target.CreateRadialGradientBrush(&properties, None, &collection)
        }
        .unwrap_or_else(|error| {
            panic!(
                "Renderer::draw_radial_bloom: ID2D1RenderTarget::CreateRadialGradientBrush failed: {error}"
            )
        });
        unsafe {
            // SAFETY: the gradient brush belongs to this renderer's Direct2D device context.
            self.d2d_context.FillRectangle(&rect, &brush);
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
        self.draw_text_face(text, x, y, w, h, size, weight, FontFace::Ui, align, color);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_text_face(
        &mut self,
        text: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        size: f32,
        weight: Weight,
        face: FontFace,
        align: Align,
        color: Color,
    ) {
        self.draw_text_face_vertical(
            text, x, y, w, h, size, weight, face, align, color, 0.0, false,
        );
    }

    /// Draws text with the additional per-glyph tracking used by QML
    /// `font.letterSpacing`. Positive values expand the run, negative values
    /// tighten it without changing the font size or weight.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_text_face_tracked(
        &mut self,
        text: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        size: f32,
        weight: Weight,
        face: FontFace,
        align: Align,
        color: Color,
        tracking: f32,
    ) {
        self.draw_text_face_vertical(
            text, x, y, w, h, size, weight, face, align, color, tracking, false,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_text_vcenter(
        &mut self,
        text: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        size: f32,
        weight: Weight,
        face: FontFace,
        align: Align,
        color: Color,
    ) {
        self.draw_text_face_vertical(
            text, x, y, w, h, size, weight, face, align, color, 0.0, true,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_text_vcenter_tracked(
        &mut self,
        text: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        size: f32,
        weight: Weight,
        face: FontFace,
        align: Align,
        color: Color,
        tracking: f32,
    ) {
        self.draw_text_face_vertical(
            text, x, y, w, h, size, weight, face, align, color, tracking, true,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_text_face_vertical(
        &mut self,
        text: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        size: f32,
        weight: Weight,
        face: FontFace,
        align: Align,
        color: Color,
        tracking: f32,
        vertical_center: bool,
    ) {
        self.assert_in_frame("draw_text_face");
        if text.is_empty() || !size.is_finite() || size <= 0.0 {
            return;
        }
        if rect_from_xywh(x, y, w, h).is_none() {
            return;
        }
        if !color.a.is_finite() || color.a <= 0.0 {
            return;
        }
        let tracking = if tracking.is_finite() && tracking.abs() >= 0.0001 {
            tracking
        } else {
            0.0
        };

        let key = (
            text_hash(text),
            face,
            weight_value(weight),
            size.to_bits(),
            w.to_bits(),
            h.to_bits(),
            align_value(align),
            vertical_center,
            tracking.to_bits(),
        );
        let color = d2d_color(color);
        if let Some((cached_text, layout)) = self.text_layouts.get(&key) {
            if cached_text == text {
                // SAFETY: cached layout and text brush live within an active frame.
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
            let format_key = text_format_key(face, weight, size, align, vertical_center);
            let format = match self.text_formats.entry(format_key) {
                Entry::Occupied(entry) => entry.into_mut(),
                Entry::Vacant(entry) => {
                    let format =
                        create_text_format(
                            &self._text_factory,
                            size,
                            weight,
                            face,
                            align,
                            vertical_center,
                        )
                            .unwrap_or_else(|error| {
                                panic!(
                                    "Renderer::draw_text_face: failed to create DirectWrite text format for {face:?} {weight:?} at {size}: {error}"
                                )
                            });
                    entry.insert(format)
                }
            };
            let format_ref: &IDWriteTextFormat = format;
            // SAFETY: wide text and format remain valid through layout creation.
            unsafe { self._text_factory.CreateTextLayout(&wide, format_ref, w, h) }.unwrap_or_else(
                |error| panic!("Renderer::draw_text_face: CreateTextLayout failed: {error}"),
            )
        };
        if tracking != 0.0 && wide.len() > 1 {
            // QML letterSpacing is applied between glyphs. DirectWrite accepts
            // leading/trailing spacing per glyph, so trim the final glyph's
            // share and apply the advance as trailing spacing.
            let effective = tracking * (wide.len() - 1) as f32 / wide.len() as f32;
            if let Ok(layout1) = layout.cast::<IDWriteTextLayout1>() {
                let range = DWRITE_TEXT_RANGE {
                    startPosition: 0,
                    length: wide.len() as u32,
                };
                // SAFETY: layout1 and the range are valid for the call.
                let _ = unsafe { layout1.SetCharacterSpacing(0.0, effective, 0.0, range) };
            }
        }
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
        // SAFETY: layout and text brush live within an active frame.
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

    #[allow(clippy::too_many_arguments)]
    pub fn draw_icon(
        &mut self,
        glyph: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        size: f32,
        color: Color,
    ) {
        self.draw_text_face(
            glyph,
            x,
            y,
            w,
            h,
            size,
            Weight::Normal,
            FontFace::Icons,
            Align::Center,
            color,
        );
    }

    pub fn upload_texture(&mut self, id: u64, width: u32, height: u32, rgba: &[u8]) {
        let bytes = validate_texture_data(id, width, height, rgba.len());
        let pitch = width * 4;
        let properties = bitmap_properties(D2D1_BITMAP_OPTIONS_NONE);
        let bitmap = {
            let bgra = rgba_to_bgra_premultiplied(rgba);
            // SAFETY: validated BGRA bytes and properties live through CreateBitmap.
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
        // SAFETY: bitmap and brush share the renderer's device and lifetime.
        let brush = unsafe { self.d2d_context.CreateBitmapBrush(&bitmap, None, None) }
            .expect("Renderer::upload_texture: CreateBitmapBrush failed");
        self.textures.insert(
            id,
            Texture {
                bitmap,
                brush,
                bytes,
            },
        );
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

    #[allow(clippy::too_many_arguments)]
    pub fn draw_rounded_effect(
        &mut self,
        kind: EffectKind,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        opacity: f32,
    ) {
        self.assert_in_frame("draw_rounded_effect");
        let Some(rect) = rect_from_xywh(x, y, w, h) else {
            return;
        };
        if let Some(effect) = &self.effect {
            effect.draw_rounded(kind, rect, radius, opacity);
        }
    }

    pub fn effect_pass_size(&self, kind: EffectKind) -> Option<(u32, u32)> {
        self.effect
            .as_ref()
            .and_then(|effect| effect.pass_size(kind))
    }

    pub fn draw_rounded_texture(&mut self, id: u64, x: f32, y: f32, w: f32, h: f32, radius: f32) {
        self.assert_in_frame("draw_rounded_texture");
        if radius <= 0.0 {
            return self.draw_texture(id, x, y, w, h, 1.0);
        }
        let Some(rect) = rect_from_xywh(x, y, w, h) else {
            return;
        };
        let Some(texture) = self.textures.get(&id) else {
            return;
        };
        let radius = radius.min(w.min(h) * 0.5);
        let shape = D2D1_ROUNDED_RECT {
            rect,
            radiusX: radius,
            radiusY: radius,
        };
        // SAFETY: bitmap dimensions were validated during upload. Each draw
        // replaces this brush's transform without modifying the device transform.
        unsafe {
            let size = texture.bitmap.GetSize();
            texture.brush.SetTransform(&Matrix3x2 {
                M11: w / size.width,
                M12: 0.0,
                M21: 0.0,
                M22: h / size.height,
                M31: x,
                M32: y,
            });
            self.d2d_context
                .FillRoundedRectangle(&shape, &texture.brush);
        }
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
        // SAFETY: the texture belongs to this context and the frame is active.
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

    /// Draws a small self-contained SVG (for example a pairing QR) into a
    /// logical rectangle. Documents are parsed once per content hash.
    pub fn draw_svg(&mut self, svg: &str, x: f32, y: f32, w: f32, h: f32) -> bool {
        self.assert_in_frame("draw_svg");
        if svg.trim().is_empty()
            || !x.is_finite()
            || !y.is_finite()
            || !w.is_finite()
            || !h.is_finite()
            || w <= 0.0
            || h <= 0.0
        {
            return false;
        }
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        svg.hash(&mut hasher);
        let key = hasher.finish();
        let needs_parse = !self
            .svg_docs
            .get(&key)
            .is_some_and(|(content, _)| content == svg);
        if needs_parse {
            let Some(stream) = (unsafe { SHCreateMemStream(Some(svg.as_bytes())) }) else {
                return false;
            };
            let Ok(svg_context) = self.d2d_context.cast::<ID2D1DeviceContext5>() else {
                return false;
            };
            let Ok(document) = (unsafe {
                svg_context.CreateSvgDocument(
                    &stream,
                    D2D_SIZE_F {
                        width: 200.0,
                        height: 200.0,
                    },
                )
            }) else {
                return false;
            };
            if self.svg_docs.len() >= 4 {
                self.svg_docs.clear();
            }
            self.svg_docs.insert(key, (svg.to_owned(), document));
        }
        let Some((_, document)) = self.svg_docs.get(&key).cloned() else {
            return false;
        };
        let Ok(svg_context) = self.d2d_context.cast::<ID2D1DeviceContext5>() else {
            return false;
        };
        let local = Matrix3x2 {
            M11: w / 200.0,
            M12: 0.0,
            M21: 0.0,
            M22: h / 200.0,
            M31: x,
            M32: y,
        };
        // SAFETY: the frame is active, the cached document belongs to this
        // device, and the previous transform is restored before returning.
        unsafe {
            let mut base = Matrix3x2::identity();
            self.d2d_context.GetTransform(&mut base);
            self.d2d_context
                .SetTransform(&compose_transform(&local, &base));
            svg_context.DrawSvgDocument(&document);
            self.d2d_context.SetTransform(&base);
        }
        true
    }

    /// Renders `draw` into a cached offscreen layer for `slot` when `key` or
    /// the device-pixel bounds change. `resolution` is relative to the window
    /// surface (1.0 keeps crisp glyphs, 0.5 is enough for smooth gradients).
    #[allow(clippy::too_many_arguments)]
    pub fn ensure_layer<F>(
        &mut self,
        slot: &'static str,
        key: u64,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        resolution: f32,
        draw: F,
    ) where
        F: FnOnce(&mut Renderer),
    {
        assert!(
            !self.in_frame,
            "Renderer::ensure_layer must run outside begin_frame/end_frame"
        );
        if !x.is_finite()
            || !y.is_finite()
            || !w.is_finite()
            || !h.is_finite()
            || w <= 0.0
            || h <= 0.0
        {
            return;
        }
        let resolution = if resolution.is_finite() {
            resolution.clamp(0.125, 1.0)
        } else {
            1.0
        };
        let dpi_scale = self.dpi_scale * resolution;
        let px0 = (x * dpi_scale).floor() as i32;
        let py0 = (y * dpi_scale).floor() as i32;
        let px1 = ((x + w) * dpi_scale).ceil() as i32;
        let py1 = ((y + h) * dpi_scale).ceil() as i32;
        let width = (px1 - px0).max(1) as u32;
        let height = (py1 - py0).max(1) as u32;
        let layer = self.layers.remove(slot);
        if let Some(existing) = layer.as_ref() {
            if existing.key == key
                && existing.pixel_x == px0
                && existing.pixel_y == py0
                && existing.width == width
                && existing.height == height
                && (existing.dpi_scale - dpi_scale).abs() < 0.0001
            {
                self.layers
                    .insert(slot, layer.expect("layer was matched as present"));
                return;
            }
        }
        let mut layer = match layer {
            Some(existing) if existing.width == width && existing.height == height => existing,
            _ => self.create_layer(width, height),
        };
        layer.key = key;
        layer.pixel_x = px0;
        layer.pixel_y = py0;
        layer.dpi_scale = dpi_scale;

        let Some(main_target) = self.target_bitmap.clone() else {
            self.layers.insert(slot, layer);
            return;
        };
        let target_dpi = DPI * dpi_scale;
        let transparent = D2D1_COLOR_F {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        };
        let translate = Matrix3x2 {
            M11: 1.0,
            M12: 0.0,
            M21: 0.0,
            M22: 1.0,
            M31: -(px0 as f32) / dpi_scale,
            M32: -(py0 as f32) / dpi_scale,
        };
        // SAFETY: the layer bitmap belongs to this device context, no frame is
        // active and the locals outlive the calls.
        unsafe {
            self.d2d_context.SetTarget(&layer.bitmap);
            self.d2d_context.SetDpi(target_dpi, target_dpi);
            self.d2d_context
                .SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER);
            self.d2d_context.SetTransform(&translate);
            self.d2d_context.BeginDraw();
            self.d2d_context.Clear(Some(&transparent));
        }
        self.in_frame = true;
        self.clip_depth = 0;
        draw(self);
        let dangling_clips = self.clip_depth;
        self.in_frame = false;
        self.clip_depth = 0;
        // SAFETY: the closure is finished; balance any clip it left open.
        for _ in 0..dangling_clips {
            unsafe { self.d2d_context.PopAxisAlignedClip() };
        }
        // SAFETY: a matching BeginDraw was issued on the layer target.
        let end = unsafe { self.d2d_context.EndDraw(None, None) };
        let restore_dpi = DPI * self.dpi_scale;
        // SAFETY: restore the swap-chain target and identity transform before
        // the next frame begins.
        unsafe {
            self.d2d_context.SetTransform(&Matrix3x2::identity());
            self.d2d_context.SetTarget(&main_target);
            self.d2d_context.SetDpi(restore_dpi, restore_dpi);
        }
        if let Err(error) = end {
            panic!("Renderer::ensure_layer({slot}): ID2D1DeviceContext::EndDraw failed: {error}");
        }
        self.layers.insert(slot, layer);
    }

    /// Renders `draw` into a padded offscreen surface, applies Direct2D's
    /// hardware Gaussian blur once, and caches the blurred result for `slot`.
    /// The caller must pad the bounds by at least three sigma so the hard
    /// border only mirrors transparent pixels.
    #[allow(clippy::too_many_arguments)]
    pub fn ensure_blurred_layer<F>(
        &mut self,
        slot: &'static str,
        key: u64,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        resolution: f32,
        sigma: f32,
        draw: F,
    ) where
        F: FnOnce(&mut Renderer),
    {
        assert!(
            !self.in_frame,
            "Renderer::ensure_blurred_layer must run outside begin_frame/end_frame"
        );
        if !x.is_finite()
            || !y.is_finite()
            || !w.is_finite()
            || !h.is_finite()
            || w <= 0.0
            || h <= 0.0
            || !sigma.is_finite()
            || sigma <= 0.0
        {
            return;
        }
        let resolution = if resolution.is_finite() {
            resolution.clamp(0.125, 1.0)
        } else {
            1.0
        };
        let dpi_scale = self.dpi_scale * resolution;
        let px0 = (x * dpi_scale).floor() as i32;
        let py0 = (y * dpi_scale).floor() as i32;
        let px1 = ((x + w) * dpi_scale).ceil() as i32;
        let py1 = ((y + h) * dpi_scale).ceil() as i32;
        let width = (px1 - px0).max(1) as u32;
        let height = (py1 - py0).max(1) as u32;
        let layer = self.layers.remove(slot);
        if let Some(existing) = layer.as_ref() {
            if existing.key == key
                && existing.pixel_x == px0
                && existing.pixel_y == py0
                && existing.width == width
                && existing.height == height
                && (existing.dpi_scale - dpi_scale).abs() < 0.0001
            {
                self.layers
                    .insert(slot, layer.expect("layer was matched as present"));
                return;
            }
        }
        let target_dpi = DPI * dpi_scale;
        let mut layer = match layer {
            Some(existing)
                if existing.width == width
                    && existing.height == height
                    && (existing.dpi_scale - dpi_scale).abs() < 0.0001 =>
            {
                existing
            }
            _ => self.create_layer_at_dpi(width, height, target_dpi),
        };
        layer.key = key;
        layer.pixel_x = px0;
        layer.pixel_y = py0;
        layer.dpi_scale = dpi_scale;

        let Some(main_target) = self.target_bitmap.clone() else {
            self.layers.insert(slot, layer);
            return;
        };
        let scratch = match self.blur_scratch.take() {
            Some(existing)
                if existing.width == width
                    && existing.height == height
                    && (existing.dpi - target_dpi).abs() < 0.001 =>
            {
                existing
            }
            _ => {
                let (texture, bitmap) = self.create_layer_surface(width, height, target_dpi);
                BlurScratch {
                    width,
                    height,
                    dpi: target_dpi,
                    _texture: texture,
                    bitmap,
                }
            }
        };
        let transparent = D2D1_COLOR_F {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        };
        let translate = Matrix3x2 {
            M11: 1.0,
            M12: 0.0,
            M21: 0.0,
            M22: 1.0,
            M31: -(px0 as f32) / dpi_scale,
            M32: -(py0 as f32) / dpi_scale,
        };
        // SAFETY: the scratch bitmap belongs to this device context and no
        // frame is active yet.
        unsafe {
            self.d2d_context.SetTarget(&scratch.bitmap);
            self.d2d_context.SetDpi(target_dpi, target_dpi);
            self.d2d_context
                .SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER);
            self.d2d_context.SetTransform(&translate);
            self.d2d_context.BeginDraw();
            self.d2d_context.Clear(Some(&transparent));
        }
        self.in_frame = true;
        self.clip_depth = 0;
        draw(self);
        let dangling_clips = self.clip_depth;
        self.in_frame = false;
        self.clip_depth = 0;
        // SAFETY: the closure is finished; balance any clip it left open.
        for _ in 0..dangling_clips {
            unsafe { self.d2d_context.PopAxisAlignedClip() };
        }
        // SAFETY: a matching BeginDraw was issued on the scratch target.
        let source_end = unsafe { self.d2d_context.EndDraw(None, None) };

        // SAFETY: the layer and scratch bitmaps belong to this device context
        // and both live through the effect draw.
        let blur_result = self.draw_gaussian_blur(
            &layer.bitmap,
            &scratch.bitmap,
            target_dpi,
            // `sigma` is expressed against the full-resolution surface; the
            // effect interprets it in DIPs of the (possibly reduced) target.
            sigma / resolution,
            &transparent,
        );
        // SAFETY: a matching BeginDraw was issued on the layer target.
        let end = unsafe { self.d2d_context.EndDraw(None, None) };
        let restore_dpi = DPI * self.dpi_scale;
        // SAFETY: restore the swap-chain target and identity transform before
        // the next frame begins.
        unsafe {
            self.d2d_context.SetTransform(&Matrix3x2::identity());
            self.d2d_context.SetTarget(&main_target);
            self.d2d_context.SetDpi(restore_dpi, restore_dpi);
        }
        self.blur_scratch = Some(scratch);
        if let Err(error) = source_end {
            panic!("Renderer::ensure_blurred_layer({slot}): scratch EndDraw failed: {error}");
        }
        if let Err(error) = blur_result {
            panic!("Renderer::ensure_blurred_layer({slot}): Gaussian blur failed: {error}");
        }
        if let Err(error) = end {
            panic!("Renderer::ensure_blurred_layer({slot}): layer EndDraw failed: {error}");
        }
        self.layers.insert(slot, layer);
    }

    pub fn release_blur_scratch(&mut self) {
        self.blur_scratch = None;
        self.blur_effect = None;
        self.svg_docs.clear();
    }

    fn draw_gaussian_blur(
        &mut self,
        target: &ID2D1Bitmap1,
        source: &ID2D1Bitmap1,
        target_dpi: f32,
        sigma: f32,
        transparent: &D2D1_COLOR_F,
    ) -> WindowsResult<()> {
        let effect = match &self.blur_effect {
            Some(existing) => existing.clone(),
            None => {
                // SAFETY: the device context is live on this thread.
                let created = unsafe { self.d2d_context.CreateEffect(&CLSID_D2D1GaussianBlur) }?;
                self.blur_effect = Some(created.clone());
                created
            }
        };
        // SAFETY: target, source, and the native effect properties live
        // through this Direct2D frame; EndDraw is issued by the caller.
        unsafe {
            self.d2d_context.SetTarget(target);
            self.d2d_context.SetDpi(target_dpi, target_dpi);
            self.d2d_context
                .SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER);
            self.d2d_context.SetTransform(&Matrix3x2::identity());
            self.d2d_context.BeginDraw();
            self.d2d_context.Clear(Some(transparent));
            effect.SetValue(
                D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32,
                D2D1_PROPERTY_TYPE_FLOAT,
                &sigma.to_ne_bytes(),
            )?;
            effect.SetValue(
                D2D1_GAUSSIANBLUR_PROP_OPTIMIZATION.0 as u32,
                D2D1_PROPERTY_TYPE_ENUM,
                &D2D1_GAUSSIANBLUR_OPTIMIZATION_BALANCED.0.to_ne_bytes(),
            )?;
            effect.SetValue(
                D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0 as u32,
                D2D1_PROPERTY_TYPE_ENUM,
                &D2D1_BORDER_MODE_HARD.0.to_ne_bytes(),
            )?;
            effect.SetInput(0, source, true);
            let output = effect.GetOutput()?;
            self.d2d_context.DrawImage(
                &output,
                None,
                None,
                D2D1_INTERPOLATION_MODE_LINEAR,
                D2D1_COMPOSITE_MODE_SOURCE_OVER,
            );
            Ok(())
        }
    }

    /// Composites a cached layer at its device-pixel position. Returns false
    /// when the slot is absent or holds a different revision.
    pub fn draw_layer(&mut self, slot: &'static str, key: u64, opacity: f32) -> bool {
        self.assert_in_frame("draw_layer");
        if opacity.is_nan() || opacity <= 0.0 {
            return false;
        }
        let Some(layer) = self.layers.get(slot) else {
            return false;
        };
        if layer.key != key {
            return false;
        }
        let scale = layer.dpi_scale;
        let dest = D2D_RECT_F {
            left: layer.pixel_x as f32 / scale,
            top: layer.pixel_y as f32 / scale,
            right: (layer.pixel_x + layer.width as i32) as f32 / scale,
            bottom: (layer.pixel_y + layer.height as i32) as f32 / scale,
        };
        // SAFETY: the layer bitmap belongs to this context and the frame is active.
        unsafe {
            self.d2d_context.DrawBitmap(
                &layer.bitmap,
                Some(&dest),
                opacity.clamp(0.0, 1.0),
                D2D1_INTERPOLATION_MODE_LINEAR,
                None,
                None,
            );
        }
        true
    }

    pub fn remove_layer(&mut self, slot: &'static str) {
        assert!(
            !self.in_frame,
            "Renderer::remove_layer must run outside begin_frame/end_frame"
        );
        if self.layers.remove(slot).is_some() {
            // SAFETY: the renderer is between frames and the layer bitmap was
            // just detached; submitting pending work lets the device release it.
            unsafe {
                self.d3d_context.Flush();
            }
        }
    }

    fn create_layer(&self, width: u32, height: u32) -> Layer {
        self.create_layer_at_dpi(width, height, DPI)
    }

    fn create_layer_at_dpi(&self, width: u32, height: u32, dpi: f32) -> Layer {
        let (texture, bitmap) = self.create_layer_surface(width, height, dpi);
        Layer {
            key: 0,
            pixel_x: 0,
            pixel_y: 0,
            width,
            height,
            dpi_scale: self.dpi_scale,
            _texture: texture,
            bitmap,
        }
    }

    fn create_layer_surface(
        &self,
        width: u32,
        height: u32,
        dpi: f32,
    ) -> (ID3D11Texture2D, ID2D1Bitmap1) {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let mut texture = None;
        // SAFETY: desc describes a valid render-target texture and the device is live.
        unsafe {
            self.d3d_device
                .CreateTexture2D(&desc, None, Some(&mut texture))
        }
        .unwrap_or_else(|error| panic!("Renderer::create_layer: CreateTexture2D failed: {error}"));
        let texture = texture.expect("CreateTexture2D returned no texture");
        let surface: IDXGISurface = texture
            .cast()
            .expect("Renderer::create_layer: ID3D11Texture2D as IDXGISurface failed");
        let mut properties = bitmap_properties(D2D1_BITMAP_OPTIONS_TARGET);
        properties.dpiX = dpi;
        properties.dpiY = dpi;
        // SAFETY: surface and properties are live through the creation call.
        let bitmap = unsafe {
            self.d2d_context
                .CreateBitmapFromDxgiSurface(&surface, Some(&properties))
        }
        .unwrap_or_else(|error| {
            panic!("Renderer::create_layer: CreateBitmapFromDxgiSurface failed: {error}")
        });
        (texture, bitmap)
    }

    pub fn push_clip(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.assert_in_frame("push_clip");
        let rect = rect_from_xywh(x, y, w, h).unwrap_or(D2D_RECT_F {
            left: 0.0,
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
        });
        // SAFETY: the context is drawing and rect lives through the clip call.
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
        // SAFETY: clip_depth ensures a matching Direct2D clip was pushed.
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
        // SAFETY: a matching BeginDraw was issued and all clips were balanced.
        let started = std::time::Instant::now();
        let end_result = unsafe { self.d2d_context.EndDraw(None, None) };
        crate::profile::add(crate::profile::END_DRAW, started.elapsed());
        self.in_frame = false;
        self.clip_depth = 0;
        if let Err(error) = end_result {
            panic!("Renderer::end_frame: ID2D1DeviceContext::EndDraw failed: {error}");
        }
        // SAFETY: the swap chain is live and owns the presented frame.
        let started = std::time::Instant::now();
        let present_result = unsafe {
            self.swap_chain
                .as_ref()
                .expect("Renderer::end_frame: swap chain has not been initialized")
                .Present(1, DXGI_PRESENT(0))
        }
        .ok();
        crate::profile::add(crate::profile::PRESENT, started.elapsed());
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
        // SAFETY: target is a live bitmap created for the active surface.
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
        // SAFETY: clearing the target of a live context has no pending references.
        unsafe {
            self.d2d_context.SetTarget(None::<&ID2D1Image>);
        }
        self.target_bitmap = None;
        // SAFETY: flushing the immediate context completes queued device work.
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
        self.layers.clear();
        self.text_formats.clear();
        self.text_layouts.clear();
        self.text_layout_order.clear();
        self.measure_widths.clear();
        self.measure_order.clear();
        self.effect = None;
        self.blur_scratch = None;
        self.blur_effect = None;
    }
}

// Parse the QML rest poses once per device. Older Direct2D implementations
// without SVG support keep the existing Segoe fallback.
fn load_glyphs(
    context: &ID2D1DeviceContext,
) -> WindowsResult<HashMap<&'static str, ID2D1Geometry>> {
    let svg: ID2D1DeviceContext5 = context.cast()?;
    let mut paths = HashMap::new();
    // SAFETY: the document and element live throughout parsing. Each attribute
    // receives a nul-terminated string and produces an independent COM geometry.
    unsafe {
        let document = svg.CreateSvgDocument(
            None,
            D2D_SIZE_F {
                width: 24.0,
                height: 24.0,
            },
        )?;
        let element = document.GetRoot()?.CreateChild(w!("path"))?;
        for line in include_str!("glyphs.tsv").lines() {
            let Some((name, d)) = line.split_once('\t') else {
                continue;
            };
            let data = windows::core::HSTRING::from(d);
            element.SetAttributeValue3(w!("d"), D2D1_SVG_ATTRIBUTE_STRING_TYPE_SVG, &data)?;
            let path: ID2D1SvgPathData = element.GetAttributeValue(w!("d"))?;
            paths.insert(
                name,
                path.CreatePathGeometry(D2D1_FILL_MODE_ALTERNATE)?.cast()?,
            );
        }
    }
    Ok(paths)
}

fn create_unit_arc(
    factory: &ID2D1Factory,
    start_angle: f32,
    end_angle: f32,
) -> WindowsResult<ID2D1PathGeometry> {
    // SAFETY: factory is a live Direct2D factory for the duration of the call.
    let path = unsafe { factory.CreatePathGeometry() }?;
    // SAFETY: path is a newly created, writable path geometry.
    let sink = unsafe { path.Open() }?;
    let start_point = Vector2 {
        X: start_angle.cos(),
        Y: start_angle.sin(),
    };
    let end_point = Vector2 {
        X: end_angle.cos(),
        Y: end_angle.sin(),
    };
    let arc = D2D1_ARC_SEGMENT {
        point: end_point,
        size: D2D_SIZE_F {
            width: 1.0,
            height: 1.0,
        },
        rotationAngle: 0.0,
        sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
        arcSize: if (end_angle - start_angle).abs() > PI {
            D2D1_ARC_SIZE_LARGE
        } else {
            D2D1_ARC_SIZE_SMALL
        },
    };
    // SAFETY: path is open and the sink belongs to a live single-threaded factory.
    unsafe {
        sink.BeginFigure(start_point, D2D1_FIGURE_BEGIN_HOLLOW);
        sink.AddArc(&arc);
        sink.EndFigure(D2D1_FIGURE_END_OPEN);
        sink.Close()?;
    }
    Ok(path)
}

#[allow(clippy::too_many_arguments)]
fn draw_unit_arc(
    context: &ID2D1DeviceContext,
    brush: &ID2D1SolidColorBrush,
    stroke: &ID2D1StrokeStyle,
    path: &ID2D1PathGeometry,
    center_x: f32,
    center_y: f32,
    radius: f32,
    rotation: f32,
    width: f32,
    color: Color,
) {
    if !radius.is_finite()
        || radius <= 0.0
        || !rotation.is_finite()
        || !width.is_finite()
        || width <= 0.0
        || !color.a.is_finite()
        || color.a <= 0.0
    {
        return;
    }
    let color = d2d_color(color);
    let (sin, cos) = rotation.sin_cos();
    let transform = Matrix3x2 {
        M11: cos * radius,
        M12: sin * radius,
        M21: -sin * radius,
        M22: cos * radius,
        M31: center_x,
        M32: center_y,
    };
    let geometry: &ID2D1Geometry = path;
    let mut base = Matrix3x2::identity();
    // SAFETY: context, brush, stroke, and cached geometry are live within the frame.
    unsafe {
        context.GetTransform(&mut base);
        brush.SetColor(&color);
        let combined = compose_transform(&transform, &base);
        context.SetTransform(&combined);
        context.DrawGeometry(geometry, brush, width / radius, stroke);
        context.SetTransform(&base);
    }
}

fn compose_transform(local: &Matrix3x2, base: &Matrix3x2) -> Matrix3x2 {
    Matrix3x2 {
        M11: local.M11 * base.M11 + local.M12 * base.M21,
        M12: local.M11 * base.M12 + local.M12 * base.M22,
        M21: local.M21 * base.M11 + local.M22 * base.M21,
        M22: local.M21 * base.M12 + local.M22 * base.M22,
        M31: local.M31 * base.M11 + local.M32 * base.M21 + base.M31,
        M32: local.M31 * base.M12 + local.M32 * base.M22 + base.M32,
    }
}

fn create_d3d_device() -> WindowsResult<(ID3D11Device, ID3D11DeviceContext)> {
    let mut device = None;
    // SAFETY: all output pointers and feature-level slice are valid for the call.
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
    // SAFETY: device is a live Direct3D 11 device.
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
    // SAFETY: device, description, and HWND are live for swap-chain creation.
    unsafe {
        factory.CreateSwapChainForHwnd(device, hwnd, &description, None, None::<&IDXGIOutput>)
    }
}

fn create_target_bitmap(
    context: &ID2D1DeviceContext,
    swap_chain: &IDXGISwapChain1,
) -> WindowsResult<ID2D1Bitmap1> {
    // SAFETY: the swap chain is live and buffer 0 exists.
    let surface: IDXGISurface = unsafe { swap_chain.GetBuffer(0) }?;
    let properties =
        bitmap_properties(D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW);
    // SAFETY: surface and properties are valid through the bitmap creation call.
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
    face: FontFace,
    align: Align,
    vertical_center: bool,
) -> WindowsResult<IDWriteTextFormat> {
    let format = unsafe {
        // SAFETY: factory and the static font-family string remain valid for the call.
        factory.CreateTextFormat(
            face.family(),
            None::<&IDWriteFontCollection>,
            dwrite_weight(weight),
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            w!("es-ES"),
        )
    }?;
    unsafe {
        // SAFETY: format is a live DirectWrite text-format interface.
        format.SetTextAlignment(text_alignment(align))?;
        format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        format.SetParagraphAlignment(if vertical_center {
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER
        } else {
            DWRITE_PARAGRAPH_ALIGNMENT_NEAR
        })?;
    }
    Ok(format)
}

fn text_format_key(
    face: FontFace,
    weight: Weight,
    size: f32,
    align: Align,
    vertical_center: bool,
) -> FormatKey {
    (
        face,
        weight_value(weight),
        size.to_bits(),
        align_value(align),
        vertical_center,
    )
}

fn weight_value(weight: Weight) -> u32 {
    match weight {
        Weight::Normal => 400,
        Weight::Medium => 500,
        Weight::SemiBold => 600,
        Weight::Bold => 700,
        Weight::Numeric(value) => u32::from(value.clamp(1, 999)),
    }
}

fn dwrite_weight(weight: Weight) -> DWRITE_FONT_WEIGHT {
    match weight {
        Weight::Normal => DWRITE_FONT_WEIGHT_NORMAL,
        Weight::Medium => DWRITE_FONT_WEIGHT_MEDIUM,
        Weight::SemiBold => DWRITE_FONT_WEIGHT_SEMI_BOLD,
        Weight::Bold => DWRITE_FONT_WEIGHT_BOLD,
        Weight::Numeric(value) => DWRITE_FONT_WEIGHT(i32::from(value.clamp(1, 999))),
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

fn color_key(color: Color) -> [u32; 4] {
    [
        color.r.to_bits(),
        color.g.to_bits(),
        color.b.to_bits(),
        color.a.to_bits(),
    ]
}

fn normalized_gradient_pair(first: Color, second: Color) -> Option<(Color, Color, f32)> {
    let first = d2d_color(first);
    let second = d2d_color(second);
    let opacity = first.a.max(second.a);
    if !opacity.is_finite() || opacity <= 0.0 {
        return None;
    }
    let color = |value: D2D1_COLOR_F| {
        Color::from_rgba_f32(
            value.r,
            value.g,
            value.b,
            (value.a / opacity).clamp(0.0, 1.0),
        )
    };
    Some((color(first), color(second), opacity))
}

fn gradient_stops(top: Color, bottom: Color) -> [D2D1_GRADIENT_STOP; 2] {
    [
        D2D1_GRADIENT_STOP {
            position: 0.0,
            color: d2d_color(top),
        },
        D2D1_GRADIENT_STOP {
            position: 1.0,
            color: d2d_color(bottom),
        },
    ]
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

    #[test]
    fn gradient_stops_preserve_alpha_and_clamp_channels() {
        let top = Color::rgba(255, 128, 0, 64);
        let bottom = Color::rgba(0, 64, 255, 0);
        let stops = gradient_stops(top, bottom);
        assert_eq!(stops[0].position, 0.0);
        assert_eq!(stops[1].position, 1.0);
        assert_eq!(stops[0].color.r, 1.0);
        assert_eq!(stops[0].color.a, 64.0 / 255.0);
        assert_eq!(stops[1].color.b, 1.0);
        assert_eq!(stops[1].color.a, 0.0);
    }

    #[test]
    fn normalized_gradient_pair_factors_alpha_for_cached_brushes() {
        let inner = Color::rgba(255, 128, 0, 64);
        let outer = Color::rgba(0, 64, 255, 0);
        let (normalized_inner, normalized_outer, opacity) =
            normalized_gradient_pair(inner, outer).expect("inner stop is visible");
        assert_eq!(opacity, 64.0 / 255.0);
        assert_eq!(normalized_inner.a, 1.0);
        assert_eq!(normalized_outer.a, 0.0);
        assert_eq!(normalized_inner.r, 1.0);
        assert_eq!(normalized_outer.b, 1.0);
        assert!(normalized_gradient_pair(Color::TRANSPARENT, Color::TRANSPARENT).is_none());
    }

    #[test]
    fn composing_glyph_transform_preserves_offscreen_layer_translation() {
        let local = Matrix3x2 {
            M11: 0.5,
            M12: 0.0,
            M21: 0.0,
            M22: 0.5,
            M31: 10.0,
            M32: 20.0,
        };
        let layer = Matrix3x2 {
            M11: 1.0,
            M12: 0.0,
            M21: 0.0,
            M22: 1.0,
            M31: -216.0,
            M32: -50.0,
        };
        let combined = compose_transform(&local, &layer);
        assert_eq!(combined.M11, 0.5);
        assert_eq!(combined.M22, 0.5);
        assert_eq!(combined.M31, -206.0);
        assert_eq!(combined.M32, -30.0);
    }

    #[test]
    fn text_format_cache_key_distinguishes_font_faces_and_alignment() {
        let key =
            |face, centered| text_format_key(face, Weight::Normal, 14.0, Align::Left, centered);
        let ui = key(FontFace::Ui, false);
        assert_ne!(ui, key(FontFace::Display, false));
        assert_ne!(ui, key(FontFace::Mono, false));
        assert_ne!(ui, key(FontFace::Editorial, false));
        assert_ne!(ui, key(FontFace::Icons, false));
        assert_ne!(ui, key(FontFace::Ui, true));
        assert_eq!(ui, key(FontFace::Ui, false));
    }
}
