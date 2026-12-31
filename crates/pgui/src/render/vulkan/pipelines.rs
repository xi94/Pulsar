//! The compiled shaders, and everything the card has to know to draw with them.

use std::ffi::CStr;
use std::io::Cursor;
use std::mem::offset_of;
use std::rc::Rc;

use ash::prelude::VkResult;
use ash::vk;

use super::device::Device;
use super::targets::SAMPLES;
use crate::graphics::draw_list::{ShaderKind, Vertex};
use crate::weather::{Particle, WeatherKind};

/// Where the shaders find what they read. The build script gives them the same numbers.
pub(super) const VIEWPORT: u32 = 0;
pub(super) const SAMPLER: u32 = 1;
pub(super) const IMAGE: u32 = 2;
pub(super) const EFFECT: u32 = 3;

/// Every shader, compiled by the build script.
const SHADERS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/shaders.spv"));

/// A pair of shaders with the state they draw in.
struct Program {
    vertex: &'static CStr,
    fragment: &'static CStr,
    input: Input,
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

/// One value of a vertex or particle: its place in memory and its format.
type Attribute = (usize, vk::Format);

const VERTEX: [Attribute; 4] = [
    (offset_of!(Vertex, position), vk::Format::R32G32_SFLOAT),
    (offset_of!(Vertex, uv), vk::Format::R32G32_SFLOAT),
    (offset_of!(Vertex, color), vk::Format::R8G8B8A8_UNORM),
    (offset_of!(Vertex, cover), vk::Format::R32G32_SFLOAT),
];

const PARTICLE: [Attribute; 5] = [
    (offset_of!(Particle, center), vk::Format::R32G32_SFLOAT),
    (offset_of!(Particle, axis), vk::Format::R32G32_SFLOAT),
    (offset_of!(Particle, half_width), vk::Format::R32_SFLOAT),
    (offset_of!(Particle, shape), vk::Format::R32G32_SFLOAT),
    (offset_of!(Particle, color), vk::Format::R8G8B8A8_UNORM),
];

impl Input {
    fn buffer(self) -> Option<vk::VertexInputBindingDescription> {
        let (stride, input_rate) = match self {
            Self::Shapes => (size_of::<Vertex>(), vk::VertexInputRate::VERTEX),
            Self::Particles => (size_of::<Particle>(), vk::VertexInputRate::INSTANCE),
            Self::Nothing => return None,
        };

        Some(vk::VertexInputBindingDescription {
            binding: 0,
            stride: stride as u32,
            input_rate,
        })
    }

    fn attributes(self) -> Vec<vk::VertexInputAttributeDescription> {
        let attributes: &[Attribute] = match self {
            Self::Shapes => &VERTEX,
            Self::Particles => &PARTICLE,
            Self::Nothing => &[],
        };

        (0..)
            .zip(attributes)
            .map(
                |(location, &(offset, format))| vk::VertexInputAttributeDescription {
                    location,
                    binding: 0,
                    format,
                    offset: offset as u32,
                },
            )
            .collect()
    }

    fn topology(self) -> vk::PrimitiveTopology {
        match self {
            Self::Particles => vk::PrimitiveTopology::TRIANGLE_STRIP,
            Self::Shapes | Self::Nothing => vk::PrimitiveTopology::TRIANGLE_LIST,
        }
    }

    /// Whether this is drawn on top of something, into the image with several samples per pixel.
    fn is_on_top(self) -> bool {
        self != Self::Nothing
    }
}

/// The pipelines of the renderer, which all read their data from the same places.
pub(super) struct Pipelines {
    device: Rc<Device>,
    pub(super) layout: vk::PipelineLayout,
    pub(super) sampler: vk::Sampler,
    data: vk::DescriptorSetLayout,

    solid: vk::Pipeline,
    textured: vk::Pipeline,
    color_picker: vk::Pipeline,
    shadow: vk::Pipeline,
    backdrop: vk::Pipeline,
    backdrop_blur: vk::Pipeline,
    liquid_glass: vk::Pipeline,

    snow: vk::Pipeline,
    rain: vk::Pipeline,

    pub(super) halve: vk::Pipeline,
    pub(super) blur: vk::Pipeline,
}

impl Pipelines {
    /// Makes the pipelines for images in `format`.
    pub(super) fn new(device: &Rc<Device>, format: vk::Format) -> VkResult<Self> {
        let shape = |fragment| Program {
            vertex: c"vs_main",
            fragment,
            input: Input::Shapes,
        };

        let weather = |fragment| Program {
            vertex: c"vs_particle",
            fragment,
            input: Input::Particles,
        };

        let pass = |fragment| Program {
            vertex: c"vs_fullscreen",
            fragment,
            input: Input::Nothing,
        };

        let data = data_layout(device)?;
        let layout = pipeline_layout(device, data)?;
        let shaders = shader_module(device)?;
        let pipeline = |program| create_pipeline(device, layout, shaders, format, &program);

        let pipelines = Self {
            solid: pipeline(shape(c"fs_solid"))?,
            textured: pipeline(shape(c"fs_textured"))?,
            color_picker: pipeline(shape(c"fs_color_picker"))?,
            shadow: pipeline(shape(c"fs_shadow"))?,
            backdrop: pipeline(shape(c"fs_backdrop"))?,
            backdrop_blur: pipeline(shape(c"fs_backdrop_blur"))?,
            liquid_glass: pipeline(shape(c"fs_liquid_glass"))?,

            snow: pipeline(weather(c"fs_snow"))?,
            rain: pipeline(weather(c"fs_rain"))?,

            halve: pipeline(pass(c"fs_downsample"))?,
            blur: pipeline(pass(c"fs_blur"))?,

            device: Rc::clone(device),
            layout,
            sampler: create_sampler(device)?,
            data,
        };

        // SAFETY: The pipelines have what they need of the shaders.
        unsafe { device.handle.destroy_shader_module(shaders, None) };

        Ok(pipelines)
    }

    /// The pipeline for shapes of `kind`.
    pub(super) fn of(&self, kind: ShaderKind) -> vk::Pipeline {
        match kind {
            ShaderKind::Solid => self.solid,
            ShaderKind::Textured => self.textured,
            ShaderKind::ColorPicker => self.color_picker,
            ShaderKind::Shadow => self.shadow,
            ShaderKind::Backdrop => self.backdrop,
            ShaderKind::BackdropBlur => self.backdrop_blur,
            ShaderKind::LiquidGlass => self.liquid_glass,
        }
    }

    pub(super) fn weather(&self, kind: WeatherKind) -> vk::Pipeline {
        match kind {
            WeatherKind::Snow => self.snow,
            WeatherKind::Rain => self.rain,
        }
    }
}

impl Drop for Pipelines {
    fn drop(&mut self) {
        let pipelines = [
            self.solid,
            self.textured,
            self.color_picker,
            self.shadow,
            self.backdrop,
            self.backdrop_blur,
            self.liquid_glass,
            self.snow,
            self.rain,
            self.halve,
            self.blur,
        ];

        // SAFETY: The card is done with every frame that was drawn with them.
        unsafe {
            for pipeline in pipelines {
                self.device.handle.destroy_pipeline(pipeline, None);
            }

            let device = &self.device.handle;

            device.destroy_sampler(self.sampler, None);
            device.destroy_pipeline_layout(self.layout, None);
            device.destroy_descriptor_set_layout(self.data, None);
        }
    }
}

/// Describes the data that the shaders read. It is written straight into the commands.
fn data_layout(device: &Device) -> VkResult<vk::DescriptorSetLayout> {
    let place = |binding, kind, stage| {
        vk::DescriptorSetLayoutBinding::default()
            .binding(binding)
            .descriptor_type(kind)
            .descriptor_count(1)
            .stage_flags(stage)
    };

    let uniform = vk::DescriptorType::UNIFORM_BUFFER;
    let (vertex, fragment) = (vk::ShaderStageFlags::VERTEX, vk::ShaderStageFlags::FRAGMENT);

    let places = [
        place(VIEWPORT, uniform, vertex),
        place(SAMPLER, vk::DescriptorType::SAMPLER, fragment),
        place(IMAGE, vk::DescriptorType::SAMPLED_IMAGE, fragment),
        place(EFFECT, uniform, fragment),
    ];

    let description = vk::DescriptorSetLayoutCreateInfo::default()
        .flags(vk::DescriptorSetLayoutCreateFlags::PUSH_DESCRIPTOR_KHR)
        .bindings(&places);

    // SAFETY: The description is only read during the call.
    unsafe {
        device
            .handle
            .create_descriptor_set_layout(&description, None)
    }
}

fn pipeline_layout(device: &Device, data: vk::DescriptorSetLayout) -> VkResult<vk::PipelineLayout> {
    let sets = [data];
    let description = vk::PipelineLayoutCreateInfo::default().set_layouts(&sets);

    // SAFETY: The description is only read during the call.
    unsafe { device.handle.create_pipeline_layout(&description, None) }
}

fn shader_module(device: &Device) -> VkResult<vk::ShaderModule> {
    let code = ash::util::read_spv(&mut Cursor::new(SHADERS))
        .map_err(|_| vk::Result::ERROR_INVALID_SHADER_NV)?;

    let description = vk::ShaderModuleCreateInfo::default().code(&code);

    // SAFETY: The shaders were checked when they were compiled.
    unsafe { device.handle.create_shader_module(&description, None) }
}

fn create_sampler(device: &Device) -> VkResult<vk::Sampler> {
    let description = vk::SamplerCreateInfo::default()
        .mag_filter(vk::Filter::LINEAR)
        .min_filter(vk::Filter::LINEAR)
        .mipmap_mode(vk::SamplerMipmapMode::LINEAR)
        .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
        .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
        .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE)
        .max_lod(vk::LOD_CLAMP_NONE);

    // SAFETY: The description is only read during the call.
    unsafe { device.handle.create_sampler(&description, None) }
}

fn create_pipeline(
    device: &Device,
    layout: vk::PipelineLayout,
    shaders: vk::ShaderModule,
    format: vk::Format,
    program: &Program,
) -> VkResult<vk::Pipeline> {
    let stage = |stage, entry_point| {
        vk::PipelineShaderStageCreateInfo::default()
            .stage(stage)
            .module(shaders)
            .name(entry_point)
    };

    let stages = [
        stage(vk::ShaderStageFlags::VERTEX, program.vertex),
        stage(vk::ShaderStageFlags::FRAGMENT, program.fragment),
    ];

    let input = program.input;
    let buffers: Vec<_> = input.buffer().into_iter().collect();
    let attributes = input.attributes();

    let vertices = vk::PipelineVertexInputStateCreateInfo::default()
        .vertex_binding_descriptions(&buffers)
        .vertex_attribute_descriptions(&attributes);

    let assembly = vk::PipelineInputAssemblyStateCreateInfo::default().topology(input.topology());

    // Both change while drawing, so only their number counts.
    let viewport = vk::PipelineViewportStateCreateInfo::default()
        .viewport_count(1)
        .scissor_count(1);

    let changing = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
    let changing = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&changing);

    let triangles = vk::PipelineRasterizationStateCreateInfo::default()
        .polygon_mode(vk::PolygonMode::FILL)
        .cull_mode(vk::CullModeFlags::NONE)
        .line_width(1.0);

    let samples = if input.is_on_top() {
        SAMPLES
    } else {
        vk::SampleCountFlags::TYPE_1
    };

    let samples = vk::PipelineMultisampleStateCreateInfo::default().rasterization_samples(samples);

    let blending = [blending(input.is_on_top())];
    let blending = vk::PipelineColorBlendStateCreateInfo::default().attachments(&blending);

    let formats = [format];
    let mut targets = vk::PipelineRenderingCreateInfo::default().color_attachment_formats(&formats);

    let description = vk::GraphicsPipelineCreateInfo::default()
        .stages(&stages)
        .vertex_input_state(&vertices)
        .input_assembly_state(&assembly)
        .viewport_state(&viewport)
        .rasterization_state(&triangles)
        .multisample_state(&samples)
        .color_blend_state(&blending)
        .dynamic_state(&changing)
        .layout(layout)
        .push_next(&mut targets);

    // SAFETY: Everything the description points to lives until the call returns, and the shaders
    // have the entry points.
    let pipelines = unsafe {
        device
            .handle
            .create_graphics_pipelines(vk::PipelineCache::null(), &[description], None)
            .map_err(|(_, error)| error)?
    };

    Ok(pipelines[0])
}

/// Straight alpha blending. The alpha of what is drawn into adds up, so a frame stays opaque.
fn blending(is_on: bool) -> vk::PipelineColorBlendAttachmentState {
    vk::PipelineColorBlendAttachmentState::default()
        .blend_enable(is_on)
        .src_color_blend_factor(vk::BlendFactor::SRC_ALPHA)
        .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
        .color_blend_op(vk::BlendOp::ADD)
        .src_alpha_blend_factor(vk::BlendFactor::ONE)
        .dst_alpha_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
        .alpha_blend_op(vk::BlendOp::ADD)
        .color_write_mask(vk::ColorComponentFlags::RGBA)
}
