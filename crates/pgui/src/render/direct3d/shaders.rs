//! The compiled shaders and how vertices reach them.

use windows::Win32::Graphics::Direct3D11::{
    D3D11_APPEND_ALIGNED_ELEMENT, D3D11_INPUT_ELEMENT_DESC, D3D11_INPUT_PER_INSTANCE_DATA,
    D3D11_INPUT_PER_VERTEX_DATA, ID3D11InputLayout, ID3D11PixelShader, ID3D11VertexShader,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_R32_FLOAT, DXGI_FORMAT_R32G32_FLOAT,
};
use windows::core::{PCSTR, Result as DirectXResult, s};

use super::device::{Device, created};
use crate::graphics::draw_list::ShaderKind;
use crate::weather::WeatherKind;

/// The code that the build script compiled for an entry point.
macro_rules! compiled {
    ($entry_point:literal) => {
        include_bytes!(concat!(env!("OUT_DIR"), "/", $entry_point, ".dxbc"))
    };
}

/// The layout of one vertex or instance in memory.
type Attributes = [(PCSTR, DXGI_FORMAT)];

const VERTEX: &Attributes = &[
    (s!("POSITION"), DXGI_FORMAT_R32G32_FLOAT),
    (s!("TEXCOORD"), DXGI_FORMAT_R32G32_FLOAT),
    (s!("COLOR"), DXGI_FORMAT_R8G8B8A8_UNORM),
    (s!("COVER"), DXGI_FORMAT_R32G32_FLOAT),
];

const PARTICLE: &Attributes = &[
    (s!("CENTER"), DXGI_FORMAT_R32G32_FLOAT),
    (s!("AXIS"), DXGI_FORMAT_R32G32_FLOAT),
    (s!("HALF_WIDTH"), DXGI_FORMAT_R32_FLOAT),
    (s!("SHAPE"), DXGI_FORMAT_R32G32_FLOAT),
    (s!("COLOR"), DXGI_FORMAT_R8G8B8A8_UNORM),
];

/// A vertex shader with the layout of what it reads. Full-screen passes read nothing.
#[derive(Clone)]
pub(super) struct Geometry {
    vertex_shader: ID3D11VertexShader,
    layout: Option<ID3D11InputLayout>,
}

impl Geometry {
    pub(super) fn bind(&self, device: &Device) {
        // SAFETY: Both belong to the device of the context, which keeps them alive.
        unsafe {
            device.context.IASetInputLayout(self.layout.as_ref());
            device.context.VSSetShader(&self.vertex_shader, None);
        }
    }
}

/// A vertex shader and the pixel shader that goes with it.
pub(super) struct Program {
    geometry: Geometry,
    pixel_shader: ID3D11PixelShader,
}

impl Program {
    pub(super) fn bind(&self, device: &Device) {
        self.geometry.bind(device);

        // SAFETY: The shader belongs to the device of the context, which keeps it alive.
        unsafe { device.context.PSSetShader(&self.pixel_shader, None) };
    }
}

pub(super) struct Shaders {
    /// Turns the interface's vertices into shapes. What fills them depends on the command.
    pub(super) shapes: Geometry,

    solid: ID3D11PixelShader,
    textured: ID3D11PixelShader,
    color_picker: ID3D11PixelShader,
    shadow: ID3D11PixelShader,
    backdrop: ID3D11PixelShader,
    backdrop_blur: ID3D11PixelShader,
    liquid_glass: ID3D11PixelShader,

    snow: Program,
    rain: Program,

    pub(super) resolve: Program,
    pub(super) halve: Program,
    pub(super) blur: Program,
}

impl Shaders {
    pub(super) fn new(device: &Device) -> DirectXResult<Self> {
        let particles = geometry(
            device,
            compiled!("vs_particle"),
            Some((PARTICLE, Rate::Instance)),
        )?;

        let fullscreen = geometry(device, compiled!("vs_fullscreen"), None)?;

        let program = |geometry: &Geometry, code: &[u8]| -> DirectXResult<Program> {
            Ok(Program {
                geometry: geometry.clone(),
                pixel_shader: pixel_shader(device, code)?,
            })
        };

        Ok(Self {
            shapes: geometry(device, compiled!("vs_main"), Some((VERTEX, Rate::Vertex)))?,

            solid: pixel_shader(device, compiled!("ps_solid"))?,
            textured: pixel_shader(device, compiled!("ps_textured"))?,
            color_picker: pixel_shader(device, compiled!("ps_color_picker"))?,
            shadow: pixel_shader(device, compiled!("ps_shadow"))?,
            backdrop: pixel_shader(device, compiled!("ps_backdrop"))?,
            backdrop_blur: pixel_shader(device, compiled!("ps_backdrop_blur"))?,
            liquid_glass: pixel_shader(device, compiled!("ps_liquid_glass"))?,

            snow: program(&particles, compiled!("ps_snow"))?,
            rain: program(&particles, compiled!("ps_rain"))?,

            resolve: program(&fullscreen, compiled!("ps_resolve"))?,
            halve: program(&fullscreen, compiled!("ps_downsample"))?,
            blur: program(&fullscreen, compiled!("ps_blur"))?,
        })
    }

    /// The pixel shader for shapes of `kind`.
    pub(super) fn of(&self, kind: ShaderKind) -> &ID3D11PixelShader {
        match kind {
            ShaderKind::Solid => &self.solid,
            ShaderKind::Textured => &self.textured,
            ShaderKind::ColorPicker => &self.color_picker,
            ShaderKind::Shadow => &self.shadow,
            ShaderKind::Backdrop => &self.backdrop,
            ShaderKind::BackdropBlur => &self.backdrop_blur,
            ShaderKind::LiquidGlass => &self.liquid_glass,
        }
    }

    pub(super) fn weather(&self, kind: WeatherKind) -> &Program {
        match kind {
            WeatherKind::Snow => &self.snow,
            WeatherKind::Rain => &self.rain,
        }
    }
}

/// The rate at which the GPU advances through a buffer.
#[derive(Debug, Clone, Copy)]
enum Rate {
    Vertex,
    Instance,
}

fn geometry(
    device: &Device,
    code: &[u8],
    input: Option<(&Attributes, Rate)>,
) -> DirectXResult<Geometry> {
    // SAFETY: The code is a whole compiled shader, which the call copies.
    let vertex_shader =
        created(|out| unsafe { device.handle.CreateVertexShader(code, None, out) })?;

    let layout = input
        .map(|(attributes, rate)| input_layout(device, code, attributes, rate))
        .transpose()?;

    Ok(Geometry {
        vertex_shader,
        layout,
    })
}

fn input_layout(
    device: &Device,
    code: &[u8],
    attributes: &Attributes,
    rate: Rate,
) -> DirectXResult<ID3D11InputLayout> {
    let (class, step) = match rate {
        Rate::Vertex => (D3D11_INPUT_PER_VERTEX_DATA, 0),
        Rate::Instance => (D3D11_INPUT_PER_INSTANCE_DATA, 1),
    };

    let elements: Vec<_> = attributes
        .iter()
        .map(|&(name, format)| D3D11_INPUT_ELEMENT_DESC {
            SemanticName: name,
            SemanticIndex: 0,
            Format: format,
            InputSlot: 0,
            AlignedByteOffset: D3D11_APPEND_ALIGNED_ELEMENT,
            InputSlotClass: class,
            InstanceDataStepRate: step,
        })
        .collect();

    // SAFETY: The names are string literals, and everything is copied during the call.
    created(|out| unsafe { device.handle.CreateInputLayout(&elements, code, out) })
}

fn pixel_shader(device: &Device, code: &[u8]) -> DirectXResult<ID3D11PixelShader> {
    // SAFETY: The code is a whole compiled shader, which the call copies.
    created(|out| unsafe { device.handle.CreatePixelShader(code, None, out) })
}
