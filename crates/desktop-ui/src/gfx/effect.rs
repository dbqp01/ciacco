use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::{size_of, ManuallyDrop};
use std::slice;

use windows::core::{s, Interface, BOOL, PCSTR};
use windows::Win32::Graphics::{
    Direct2D::{
        Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT, D2D_RECT_F},
        ID2D1Bitmap1, ID2D1BitmapBrush1, ID2D1DeviceContext, D2D1_BITMAP_OPTIONS_NONE,
        D2D1_BITMAP_PROPERTIES1, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_ROUNDED_RECT,
    },
    Direct3D::Fxc::{D3DCompile, D3DCOMPILE_ENABLE_STRICTNESS, D3DCOMPILE_OPTIMIZATION_LEVEL3},
    Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST,
    Direct3D11::{
        ID3D11Buffer, ID3D11ClassLinkage, ID3D11DepthStencilView, ID3D11Device,
        ID3D11DeviceContext, ID3D11InputLayout, ID3D11PixelShader, ID3D11RasterizerState,
        ID3D11RenderTargetView, ID3D11Texture2D, ID3D11VertexShader, D3D11_BIND_CONSTANT_BUFFER,
        D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_BUFFER_DESC,
        D3D11_CPU_ACCESS_WRITE, D3D11_CULL_NONE, D3D11_FILL_SOLID, D3D11_MAPPED_SUBRESOURCE,
        D3D11_MAP_WRITE_DISCARD, D3D11_RASTERIZER_DESC, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
        D3D11_USAGE_DYNAMIC, D3D11_VIEWPORT,
    },
    Dxgi::{
        Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC},
        IDXGISurface,
    },
};
use windows_numerics::Matrix3x2;

pub const MAX_ORBS: usize = 28;
pub const MAX_LENSES: usize = 7;

const SHADER_SOURCE: &str = include_str!("shaders/effect.hlsl");

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum EffectKind {
    Bokeh,
    Lava,
    Rorschach,
}

impl EffectKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bokeh => "bokeh",
            Self::Lava => "lava",
            Self::Rorschach => "rorschach",
        }
    }

    pub fn resolution(self, window_width: u32, window_height: u32, immersive: bool) -> (u32, u32) {
        match self {
            Self::Bokeh | Self::Lava if immersive => (256, 144),
            Self::Bokeh | Self::Lava => (160, 90),
            Self::Rorschach if immersive => {
                let width = ((window_width as f32 * 0.75).round() as u32).clamp(768, 1280);
                let height = ((window_height as f32 * 0.75).round() as u32).clamp(432, 720);
                (width, height)
            }
            Self::Rorschach => {
                let width = ((window_width as f32 * 0.5).round() as u32).clamp(512, 960);
                let height = ((window_height as f32 * 0.5).round() as u32).clamp(288, 540);
                (width, height)
            }
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct EffectUniforms {
    pub params: [[f32; 4]; 16],
    pub orb_pos: [[f32; 4]; MAX_ORBS],
    pub orb_col: [[f32; 4]; MAX_ORBS],
    pub orb_meta: [[f32; 4]; MAX_ORBS],
    pub lenses: [[f32; 4]; MAX_LENSES],
    pub colors: [[f32; 4]; 4],
    pub pad: [[f32; 4]; 8],
}

impl Default for EffectUniforms {
    fn default() -> Self {
        Self {
            params: [[0.0; 4]; 16],
            orb_pos: [[0.0; 4]; MAX_ORBS],
            orb_col: [[0.0; 4]; MAX_ORBS],
            orb_meta: [[0.0; 4]; MAX_ORBS],
            lenses: [[0.0; 4]; MAX_LENSES],
            colors: [[0.0; 4]; 4],
            pad: [[0.0; 4]; 8],
        }
    }
}

impl EffectUniforms {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn width(&self) -> u32 {
        self.params[9][1].max(1.0).round() as u32
    }

    pub fn height(&self) -> u32 {
        self.params[9][2].max(1.0).round() as u32
    }
}

struct EffectPass {
    width: u32,
    height: u32,
    _texture: ID3D11Texture2D,
    rtv: ID3D11RenderTargetView,
    bitmap: ID2D1Bitmap1,
    brush: ID2D1BitmapBrush1,
}

pub struct EffectGpu {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    d2d_context: ID2D1DeviceContext,
    vertex_shader: ID3D11VertexShader,
    pixel_shaders: [ID3D11PixelShader; 3],
    rasterizer: ID3D11RasterizerState,
    constants: ID3D11Buffer,
    passes: HashMap<EffectKind, EffectPass>,
}

impl EffectGpu {
    pub fn new(
        device: &ID3D11Device,
        context: &ID3D11DeviceContext,
        d2d_context: &ID2D1DeviceContext,
    ) -> Result<Self, String> {
        let vs_blob = compile_shader("VSMain", "vs_5_0")?;
        let bokeh_blob = compile_shader("PSBokeh", "ps_5_0")?;
        let lava_blob = compile_shader("PSLava", "ps_5_0")?;
        let ro_blob = compile_shader("PSRorschach", "ps_5_0")?;

        let vertex_shader = create_vertex_shader(device, &vs_blob)?;
        let pixel_shaders = [
            create_pixel_shader(device, &bokeh_blob)?,
            create_pixel_shader(device, &lava_blob)?,
            create_pixel_shader(device, &ro_blob)?,
        ];

        let rasterizer_desc = D3D11_RASTERIZER_DESC {
            FillMode: D3D11_FILL_SOLID,
            CullMode: D3D11_CULL_NONE,
            FrontCounterClockwise: BOOL(0),
            DepthBias: 0,
            DepthBiasClamp: 0.0,
            SlopeScaledDepthBias: 0.0,
            DepthClipEnable: BOOL(1),
            ScissorEnable: BOOL(0),
            MultisampleEnable: BOOL(0),
            AntialiasedLineEnable: BOOL(0),
        };
        let mut rasterizer = None;
        // SAFETY: rasterizer_desc is valid and rasterizer receives the COM output.
        unsafe { device.CreateRasterizerState(&rasterizer_desc, Some(&mut rasterizer)) }
            .map_err(|err| format!("CreateRasterizerState: {err}"))?;
        let rasterizer =
            rasterizer.ok_or_else(|| "CreateRasterizerState no devolvió estado".to_string())?;

        let size = u32::try_from(size_of::<EffectUniforms>())
            .map_err(|_| "EffectUniforms excede u32".to_string())?;
        if size % 16 != 0 {
            return Err(format!(
                "EffectUniforms no está alineado a 16 bytes: {size}"
            ));
        }
        let buffer_desc = D3D11_BUFFER_DESC {
            ByteWidth: size,
            Usage: D3D11_USAGE_DYNAMIC,
            BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
            CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
            MiscFlags: 0,
            StructureByteStride: 0,
        };
        let mut constants = None;
        // SAFETY: buffer_desc is valid and constants receives the COM output.
        unsafe { device.CreateBuffer(&buffer_desc, None, Some(&mut constants)) }
            .map_err(|err| format!("CreateBuffer(constants): {err}"))?;
        let constants =
            constants.ok_or_else(|| "CreateBuffer(constants) no devolvió buffer".to_string())?;

        Ok(Self {
            device: device.clone(),
            context: context.clone(),
            d2d_context: d2d_context.clone(),
            vertex_shader,
            pixel_shaders,
            rasterizer,
            constants,
            passes: HashMap::new(),
        })
    }

    pub fn render(
        &mut self,
        kind: EffectKind,
        width: u32,
        height: u32,
        uniforms: &EffectUniforms,
    ) -> Result<(), String> {
        self.ensure_pass(kind, width, height)?;
        // SAFETY: Map/Unmap pairs the mapped dynamic buffer and the copy fits its layout.
        unsafe {
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.context
                .Map(
                    &self.constants,
                    0,
                    D3D11_MAP_WRITE_DISCARD,
                    0,
                    Some(&mut mapped),
                )
                .map_err(|err| format!("Map(constants): {err}"))?;
            std::ptr::copy_nonoverlapping(
                (uniforms as *const EffectUniforms).cast::<u8>(),
                mapped.pData.cast::<u8>(),
                size_of::<EffectUniforms>(),
            );
            self.context.Unmap(&self.constants, 0);
        }

        let pass = self
            .passes
            .get(&kind)
            .ok_or_else(|| format!("pase ausente para {}", kind.as_str()))?;
        let pixel_shader = match kind {
            EffectKind::Bokeh => &self.pixel_shaders[0],
            EffectKind::Lava => &self.pixel_shaders[1],
            EffectKind::Rorschach => &self.pixel_shaders[2],
        };
        let viewport = D3D11_VIEWPORT {
            TopLeftX: 0.0,
            TopLeftY: 0.0,
            Width: width as f32,
            Height: height as f32,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        };
        let targets = [Some(pass.rtv.clone())];
        let constant_buffer = [Some(self.constants.clone())];
        // SAFETY: all resources belong to this device and remain live for the pass.
        unsafe {
            self.context
                .OMSetRenderTargets(Some(&targets), None::<&ID3D11DepthStencilView>);
            self.context.RSSetViewports(Some(&[viewport]));
            self.context.RSSetState(&self.rasterizer);
            self.context
                .IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            self.context.IASetInputLayout(None::<&ID3D11InputLayout>);
            self.context.VSSetShader(&self.vertex_shader, None);
            self.context.PSSetShader(pixel_shader, None);
            self.context.PSSetConstantBuffers(0, Some(&constant_buffer));
            self.context
                .ClearRenderTargetView(&pass.rtv, &[0.0, 0.0, 0.0, 0.0]);
            self.context.Draw(3, 0);
            self.context.OMSetRenderTargets(
                None::<&[Option<ID3D11RenderTargetView>]>,
                None::<&ID3D11DepthStencilView>,
            );
            self.context.Flush();
        }
        Ok(())
    }

    pub fn draw(&self, kind: EffectKind, rect: D2D_RECT_F, opacity: f32) {
        let Some(pass) = self.passes.get(&kind) else {
            return;
        };
        if !opacity.is_finite() || opacity <= 0.0 {
            return;
        }
        // SAFETY: pass.bitmap belongs to this Direct2D context.
        unsafe {
            self.d2d_context.DrawBitmap(
                &pass.bitmap,
                Some(&rect),
                opacity.clamp(0.0, 1.0),
                D2D1_INTERPOLATION_MODE_LINEAR,
                None,
                None,
            );
        }
    }

    pub fn draw_rounded(&self, kind: EffectKind, rect: D2D_RECT_F, radius: f32, opacity: f32) {
        let Some(pass) = self.passes.get(&kind) else {
            return;
        };
        if !opacity.is_finite() || opacity <= 0.0 {
            return;
        }
        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;
        if width <= 0.0 || height <= 0.0 {
            return;
        }
        let radius = if radius.is_finite() {
            radius.clamp(0.0, width.min(height) * 0.5)
        } else {
            0.0
        };
        let shape = D2D1_ROUNDED_RECT {
            rect,
            radiusX: radius,
            radiusY: radius,
        };
        // SAFETY: pass.bitmap belongs to the same context and outlives the
        // draw; the brush transform/opacity are reset for every call.
        unsafe {
            let size = pass.bitmap.GetSize();
            pass.brush.SetTransform(&Matrix3x2 {
                M11: width / size.width.max(1.0),
                M12: 0.0,
                M21: 0.0,
                M22: height / size.height.max(1.0),
                M31: rect.left,
                M32: rect.top,
            });
            pass.brush.SetOpacity(opacity.clamp(0.0, 1.0));
            self.d2d_context.FillRoundedRectangle(&shape, &pass.brush);
        }
    }

    pub fn pass_size(&self, kind: EffectKind) -> Option<(u32, u32)> {
        self.passes.get(&kind).map(|pass| (pass.width, pass.height))
    }

    fn ensure_pass(&mut self, kind: EffectKind, width: u32, height: u32) -> Result<(), String> {
        let width = width.max(1);
        let height = height.max(1);
        if self
            .passes
            .get(&kind)
            .is_some_and(|pass| pass.width == width && pass.height == height)
        {
            return Ok(());
        }
        self.passes.remove(&kind);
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
        // SAFETY: desc is valid and texture receives the COM output.
        unsafe { self.device.CreateTexture2D(&desc, None, Some(&mut texture)) }
            .map_err(|err| format!("CreateTexture2D({}x{width}x{height}): {err}", kind.as_str()))?;
        let texture = texture.ok_or_else(|| "CreateTexture2D sin textura".to_string())?;
        let mut rtv = None;
        // SAFETY: texture is live and rtv receives the COM output.
        unsafe {
            self.device
                .CreateRenderTargetView(&texture, None, Some(&mut rtv))
        }
        .map_err(|err| format!("CreateRenderTargetView: {err}"))?;
        let rtv = rtv.ok_or_else(|| "CreateRenderTargetView sin vista".to_string())?;
        let surface: IDXGISurface = texture
            .cast()
            .map_err(|err| format!("ID3D11Texture2D como IDXGISurface: {err}"))?;
        let properties = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
            colorContext: ManuallyDrop::new(None),
        };
        // SAFETY: surface and properties are live through bitmap creation.
        let bitmap = unsafe {
            self.d2d_context
                .CreateBitmapFromDxgiSurface(&surface, Some(&properties))
        }
        .map_err(|err| format!("CreateBitmapFromDxgiSurface: {err}"))?;
        // SAFETY: bitmap is live and owned by this context; the brush keeps
        // its own COM reference for rounded previews.
        let brush = unsafe { self.d2d_context.CreateBitmapBrush(&bitmap, None, None) }
            .map_err(|err| format!("CreateBitmapBrush: {err}"))?;
        self.passes.insert(
            kind,
            EffectPass {
                width,
                height,
                _texture: texture,
                rtv,
                bitmap,
                brush,
            },
        );
        Ok(())
    }
}

fn compile_shader(
    entry: &str,
    target: &str,
) -> Result<windows::Win32::Graphics::Direct3D::ID3DBlob, String> {
    let entry = match entry {
        "VSMain" => s!("VSMain"),
        "PSBokeh" => s!("PSBokeh"),
        "PSLava" => s!("PSLava"),
        "PSRorschach" => s!("PSRorschach"),
        other => return Err(format!("entrada HLSL desconocida: {other}")),
    };
    let target = match target {
        "vs_5_0" => s!("vs_5_0"),
        "ps_5_0" => s!("ps_5_0"),
        other => return Err(format!("perfil HLSL desconocido: {other}")),
    };
    let mut blob = None;
    let mut errors = None;
    // SAFETY: shader source and entry strings remain valid through the compile call.
    let result = unsafe {
        D3DCompile(
            SHADER_SOURCE.as_ptr().cast::<c_void>(),
            SHADER_SOURCE.len(),
            PCSTR::from_raw(c"effect.hlsl".as_ptr().cast()),
            None,
            None,
            entry,
            target,
            D3DCOMPILE_ENABLE_STRICTNESS | D3DCOMPILE_OPTIMIZATION_LEVEL3,
            0,
            &mut blob,
            Some(&mut errors),
        )
    };
    if let Some(errors) = errors {
        // SAFETY: errors is a live COM blob describing its own buffer.
        let text = unsafe {
            slice::from_raw_parts(
                errors.GetBufferPointer().cast::<u8>(),
                errors.GetBufferSize(),
            )
        };
        let text = String::from_utf8_lossy(text);
        if result.is_err() {
            return Err(format!("D3DCompile({entry:?}): {text}"));
        }
        if !text.trim().is_empty() {
            eprintln!("D3DCompile avisos: {}", text.trim());
        }
    }
    result.map_err(|err| format!("D3DCompile: {err}"))?;
    blob.ok_or_else(|| "D3DCompile no devolvió bytecode".to_string())
}

fn create_vertex_shader(
    device: &ID3D11Device,
    blob: &windows::Win32::Graphics::Direct3D::ID3DBlob,
) -> Result<ID3D11VertexShader, String> {
    // SAFETY: blob owns a readable bytecode buffer for its reported size.
    let bytes = unsafe {
        slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize())
    };
    let mut shader = None;
    // SAFETY: bytes is valid and device is live for shader creation.
    unsafe { device.CreateVertexShader(bytes, None::<&ID3D11ClassLinkage>, Some(&mut shader)) }
        .map_err(|err| format!("CreateVertexShader: {err}"))?;
    shader.ok_or_else(|| "CreateVertexShader no devolvió shader".to_string())
}

fn create_pixel_shader(
    device: &ID3D11Device,
    blob: &windows::Win32::Graphics::Direct3D::ID3DBlob,
) -> Result<ID3D11PixelShader, String> {
    // SAFETY: blob owns a readable bytecode buffer for its reported size.
    let bytes = unsafe {
        slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize())
    };
    let mut shader = None;
    // SAFETY: bytes is valid and device is live for shader creation.
    unsafe { device.CreatePixelShader(bytes, None::<&ID3D11ClassLinkage>, Some(&mut shader)) }
        .map_err(|err| format!("CreatePixelShader: {err}"))?;
    shader.ok_or_else(|| "CreatePixelShader no devolvió shader".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uniform_layout_matches_cbuffer_size() {
        assert_eq!(size_of::<EffectUniforms>(), 119 * 16);
        assert_eq!(size_of::<EffectUniforms>() % 16, 0);
    }

    #[test]
    fn effect_resolutions_respect_qml_caps() {
        assert_eq!(EffectKind::Bokeh.resolution(1920, 1080, true), (256, 144));
        assert_eq!(EffectKind::Lava.resolution(1920, 1080, true), (256, 144));
        assert_eq!(
            EffectKind::Rorschach.resolution(1920, 1080, true),
            (1280, 720)
        );
        assert_eq!(
            EffectKind::Rorschach.resolution(1120, 700, true),
            (840, 525)
        );
    }
}
