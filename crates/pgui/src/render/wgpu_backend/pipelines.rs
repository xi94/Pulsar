//! The compiled shaders, and everything the card has to know to draw with them.

use std::num::NonZeroU64;

use super::device::Device;
use super::targets::BLUR_FORMAT;
use crate::graphics::draw_list::{ShaderKind, Vertex};
use crate::render::MULTISAMPLES;
use crate::render::plan::{EffectUniform, ViewportUniform};
use crate::weather::{Particle, WeatherKind};

/// The layouts every pipeline shares.
pub(super) struct Layouts {
    pub(super) frame: wgpu::BindGroupLayout,
    pub(super) texture: wgpu::BindGroupLayout,
    pub(super) effect: wgpu::BindGroupLayout,
    pipeline: wgpu::PipelineLayout,
}

impl Layouts {
    pub(super) fn new(device: &Device) -> Self {
        let uniform = |size: usize| wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: true,
            min_binding_size: NonZeroU64::new(size as u64),
        };

        let frame = device
            .handle
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("pgui frame layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                        ty: uniform(size_of::<ViewportUniform>()),
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });

        let texture = device
            .handle
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("pgui texture layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                }],
            });

        let effect = device
            .handle
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("pgui effect layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: uniform(size_of::<EffectUniform>()),
                    count: None,
                }],
            });

        let pipeline = device
            .handle
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("pgui pipeline layout"),
                bind_group_layouts: &[Some(&frame), Some(&texture), Some(&effect)],
                immediate_size: 0,
            });

        Self {
            frame,
            texture,
            effect,
            pipeline,
        }
    }
}

/// A pair of shaders with the state they draw in.
struct Program {
    vertex: &'static str,
    fragment: &'static str,
    input: Input,

    /// The format of the image that is drawn into.
    format: wgpu::TextureFormat,
}

/// What a vertex shader reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Input {
    /// The vertices of the interface.
    Shapes,

    /// One particle for every four corners.
    Particles,

    /// Nothing. One triangle covers the whole image.
    Nothing,
}

const VERTEX: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
    0 => Float32x2, 1 => Float32x2, 2 => Unorm8x4, 3 => Float32x2
];

const PARTICLE: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
    0 => Float32x2, 1 => Float32x2, 2 => Float32, 3 => Float32x2, 4 => Unorm8x4
];

impl Input {
    fn layout(self) -> Option<wgpu::VertexBufferLayout<'static>> {
        let (size, step_mode, attributes) = match self {
            Self::Shapes => (
                size_of::<Vertex>(),
                wgpu::VertexStepMode::Vertex,
                VERTEX.as_slice(),
            ),
            Self::Particles => (
                size_of::<Particle>(),
                wgpu::VertexStepMode::Instance,
                PARTICLE.as_slice(),
            ),
            Self::Nothing => return None,
        };

        Some(wgpu::VertexBufferLayout {
            array_stride: size as u64,
            step_mode,
            attributes,
        })
    }

    fn topology(self) -> wgpu::PrimitiveTopology {
        match self {
            Self::Particles => wgpu::PrimitiveTopology::TriangleStrip,
            Self::Shapes | Self::Nothing => wgpu::PrimitiveTopology::TriangleList,
        }
    }

    /// Whether this is drawn on top of something, into the image with several samples per pixel.
    fn is_on_top(self) -> bool {
        self != Self::Nothing
    }
}

/// The pipelines of the renderer, which all read their data from the same places.
pub(super) struct Pipelines {
    pub(super) layouts: Layouts,
    pub(super) sampler: wgpu::Sampler,

    solid: wgpu::RenderPipeline,
    textured: wgpu::RenderPipeline,
    color_picker: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    backdrop: wgpu::RenderPipeline,
    backdrop_blur: wgpu::RenderPipeline,
    liquid_glass: wgpu::RenderPipeline,

    snow: wgpu::RenderPipeline,
    rain: wgpu::RenderPipeline,

    pub(super) halve: wgpu::RenderPipeline,
    pub(super) blur: wgpu::RenderPipeline,
    pub(super) copy: wgpu::RenderPipeline,
}

impl Pipelines {
    /// Makes the pipelines for windows that are drawn into in `format`.
    pub(super) fn new(device: &Device, format: wgpu::TextureFormat) -> Self {
        let shape = |fragment| Program {
            vertex: "vs_main",
            fragment,
            input: Input::Shapes,
            format,
        };

        let weather = |fragment| Program {
            vertex: "vs_particle",
            fragment,
            input: Input::Particles,
            format,
        };

        let pass = |fragment, format| Program {
            vertex: "vs_fullscreen",
            fragment,
            input: Input::Nothing,
            format,
        };

        let shaders = device
            .handle
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("pgui shaders"),
                source: wgpu::ShaderSource::Wgsl(include_str!("../shaders.wgsl").into()),
            });

        let layouts = Layouts::new(device);
        let pipeline = |program| create_pipeline(device, &layouts.pipeline, &shaders, &program);

        Self {
            solid: pipeline(shape("fs_solid")),
            textured: pipeline(shape("fs_textured")),
            color_picker: pipeline(shape("fs_color_picker")),
            shadow: pipeline(shape("fs_shadow")),
            backdrop: pipeline(shape("fs_backdrop")),
            backdrop_blur: pipeline(shape("fs_backdrop_blur")),
            liquid_glass: pipeline(shape("fs_liquid_glass")),

            snow: pipeline(weather("fs_snow")),
            rain: pipeline(weather("fs_rain")),

            halve: pipeline(pass("fs_downsample", BLUR_FORMAT)),
            blur: pipeline(pass("fs_blur", BLUR_FORMAT)),
            copy: pipeline(pass("fs_blit", format)),

            sampler: create_sampler(device),
            layouts,
        }
    }

    /// The pipeline for shapes of `kind`.
    pub(super) fn of(&self, kind: ShaderKind) -> &wgpu::RenderPipeline {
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

    pub(super) fn weather(&self, kind: WeatherKind) -> &wgpu::RenderPipeline {
        match kind {
            WeatherKind::Snow => &self.snow,
            WeatherKind::Rain => &self.rain,
        }
    }
}

/// Straight alpha blending. The alpha of what is drawn into adds up, so a frame stays opaque.
const BLENDING: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::SrcAlpha,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    },
};

fn create_pipeline(
    device: &Device,
    layout: &wgpu::PipelineLayout,
    shaders: &wgpu::ShaderModule,
    program: &Program,
) -> wgpu::RenderPipeline {
    let input = program.input;

    device
        .handle
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(program.fragment),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shaders,
                entry_point: Some(program.vertex),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: input.layout().map(Some).as_slice(),
            },
            primitive: wgpu::PrimitiveState {
                topology: input.topology(),
                ..wgpu::PrimitiveState::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState {
                count: if input.is_on_top() { MULTISAMPLES } else { 1 },
                ..wgpu::MultisampleState::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: shaders,
                entry_point: Some(program.fragment),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: program.format,
                    blend: input.is_on_top().then_some(BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
}

/// Filters images smoothly, also between their smaller copies.
fn create_sampler(device: &Device) -> wgpu::Sampler {
    device.handle.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("pgui sampler"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..wgpu::SamplerDescriptor::default()
    })
}
