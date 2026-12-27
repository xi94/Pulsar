//! Draws a frame.

use std::rc::Rc;

use ash::prelude::VkResult;
use ash::vk;

use super::commands::{Commands, Start, Use};
use super::device::Device;
use super::memory::{Image, List, Uniform, Uniforms};
use super::pipelines::{EFFECT, IMAGE, Pipelines, SAMPLER, VIEWPORT};
use super::targets::Targets;
use crate::graphics::draw_list::Vertex;
use crate::render::backend::TextureSlots;
use crate::render::frame::Frame;
use crate::render::plan::{
    Blur, BlurImage, BlurShader, Draw, FrameSize, Picture, Scissor, Step, ViewportUniform, steps,
};
use crate::weather::{Particle, WeatherKind};

/// What a frame is drawn from, in the card's reach.
pub(super) struct FrameData {
    vertices: List<Vertex>,
    indices: List<u32>,
    particles: List<Particle>,
    uniforms: Uniforms,
}

impl FrameData {
    pub(super) fn new() -> Self {
        Self {
            vertices: List::new(vk::BufferUsageFlags::VERTEX_BUFFER),
            indices: List::new(vk::BufferUsageFlags::INDEX_BUFFER),
            particles: List::new(vk::BufferUsageFlags::VERTEX_BUFFER),
            uniforms: Uniforms::new(),
        }
    }

    /// Takes over what is new in `frame`. The card has to be done with the frame before.
    pub(super) fn upload(&mut self, device: &Rc<Device>, frame: &Frame<'_>) -> VkResult<()> {
        if !frame.only_weather_moved {
            self.vertices.write(device, frame.draw_list.vertices())?;
            self.indices.write(device, frame.draw_list.indices())?;
        }

        if let Some((_, particles)) = frame.weather {
            self.particles.write(device, particles)?;
        }

        self.uniforms.clear();
        Ok(())
    }
}

/// Everything that drawing a frame takes.
pub(super) struct FramePainter<'a> {
    pub(super) device: &'a Rc<Device>,
    pub(super) commands: &'a Commands,
    pub(super) pipelines: &'a Pipelines,
    pub(super) textures: &'a TextureSlots<Image>,
    pub(super) targets: &'a Targets,
    pub(super) data: &'a mut FrameData,
    pub(super) size: FrameSize,
}

impl FramePainter<'_> {
    /// Draws `frame` into the image with several samples per pixel.
    pub(super) fn paint(&mut self, frame: &Frame<'_>) -> VkResult<()> {
        let canvas = &self.targets.multisampled;

        self.commands
            .change_use(canvas.handle, Use::Forgotten, Use::Target);

        self.bind_shared_data()?;
        self.begin_shapes(Start::Color(frame.clear_color.to_floats()));

        for step in steps(frame.draw_list, self.size, frame.backdrop) {
            match step {
                Step::Draw(draw) => self.draw(draw)?,
                Step::Blur(blur) => {
                    self.commands.end_drawing();
                    self.blur(blur)?;
                    self.begin_shapes(Start::Kept);
                }
                Step::Weather => {
                    if let Some((kind, particles)) = frame.weather {
                        self.draw_weather(kind, particles.len() as u32);
                        self.bind_shapes();
                    }
                }
            }
        }

        self.commands.end_drawing();
        Ok(())
    }

    /// Hands over what stays the same for the whole frame.
    fn bind_shared_data(&mut self) -> VkResult<()> {
        let viewport = ViewportUniform::of(self.size);
        let viewport = self.data.uniforms.push(self.device, &viewport)?;
        self.bind_uniform(VIEWPORT, viewport);

        let sampler = [vk::DescriptorImageInfo::default().sampler(self.pipelines.sampler)];
        self.bind(
            vk::WriteDescriptorSet::default()
                .dst_binding(SAMPLER)
                .descriptor_type(vk::DescriptorType::SAMPLER)
                .image_info(&sampler),
        );

        Ok(())
    }

    /// Starts or continues drawing the interface's shapes.
    fn begin_shapes(&self, start: Start) {
        self.commands
            .begin_drawing(&self.targets.multisampled, Scissor::whole(self.size), start);

        self.bind_shapes();
    }

    /// Makes everything ready for drawing the interface's shapes.
    fn bind_shapes(&self) {
        let (vertices, indices) = (self.data.vertices.buffer(), self.data.indices.buffer());
        let (Some(vertices), Some(indices)) = (vertices, indices) else {
            return;
        };

        let (device, commands) = (&self.device.handle, self.commands.buffer);

        // SAFETY: Both buffers belong to the device and are kept until the frame is done.
        unsafe {
            device.cmd_bind_vertex_buffers(commands, 0, &[vertices], &[0]);
            device.cmd_bind_index_buffer(commands, indices, 0, vk::IndexType::UINT32);
        }
    }

    fn draw(&mut self, draw: Draw) -> VkResult<()> {
        match draw.picture {
            Picture::None => {}
            Picture::Blurred(image) => self.bind_image(self.targets.image(image)),
            Picture::Texture(id) => {
                let Some(texture) = self.textures.get(id) else {
                    return Ok(());
                };

                self.bind_image(texture);
            }
        }

        if let Some(effect) = &draw.effect {
            let effect = self.data.uniforms.push(self.device, effect)?;
            self.bind_uniform(EFFECT, effect);
        }

        self.commands.scissor_to(draw.scissor);
        self.bind_pipeline(self.pipelines.of(draw.shader));

        // SAFETY: Everything the shaders read is bound, and the indices were uploaded with the list
        // that this is a part of.
        unsafe {
            self.device.handle.cmd_draw_indexed(
                self.commands.buffer,
                draw.index_count,
                1,
                draw.first_index,
                0,
                0,
            );
        }

        Ok(())
    }

    fn draw_weather(&self, kind: WeatherKind, count: u32) {
        const CORNERS: u32 = 4;

        let Some(particles) = self.data.particles.buffer() else {
            return;
        };

        self.commands.scissor_to(Scissor::whole(self.size));
        self.bind_pipeline(self.pipelines.weather(kind));

        let (device, commands) = (&self.device.handle, self.commands.buffer);

        // SAFETY: The particles that are drawn were just uploaded.
        unsafe {
            device.cmd_bind_vertex_buffers(commands, 0, &[particles], &[0]);
            device.cmd_draw(commands, CORNERS, count, 0, 0);
        }
    }

    /// Blurs what is drawn so far. The next piece of glass reads the result.
    fn blur(&mut self, blur: Blur) -> VkResult<()> {
        let canvas = &self.targets.multisampled;
        let copy = self.targets.image(BlurImage::Frame);
        let behind_glass = blur.frame_scissor(self.size);

        let commands = self.commands;
        commands.change_use(canvas.handle, Use::Target, Use::Source);
        commands.change_use(copy.handle, Use::Forgotten, Use::Destination);
        commands.resolve(canvas, copy.handle, behind_glass);
        commands.change_use(copy.handle, Use::Destination, Use::Shader);
        commands.change_use(canvas.handle, Use::Source, Use::Target);

        for pass in blur.passes(self.size) {
            let pipeline = match pass.shader {
                BlurShader::Halve => self.pipelines.halve,
                BlurShader::Blur => self.pipelines.blur,
            };

            let effect = self.data.uniforms.push(self.device, &pass.effect)?;

            self.bind_uniform(EFFECT, effect);
            self.bind_image(self.targets.image(pass.source));
            self.fill(self.targets.image(pass.target), pass.scissor, pipeline);
        }

        Ok(())
    }

    /// Fills a part of `target` with what `pipeline` makes of the bound image.
    fn fill(&self, target: &Image, area: Scissor, pipeline: vk::Pipeline) {
        /// One triangle covers the whole image.
        const CORNERS: u32 = 3;

        let commands = self.commands;
        commands.change_use(target.handle, Use::Forgotten, Use::Target);
        commands.begin_drawing(target, area, Start::Anything);
        commands.scissor_to(area);
        self.bind_pipeline(pipeline);

        // SAFETY: Everything the shaders read is bound.
        unsafe {
            self.device
                .handle
                .cmd_draw(commands.buffer, CORNERS, 1, 0, 0);
        }

        commands.end_drawing();
        commands.change_use(target.handle, Use::Target, Use::Shader);
    }

    fn bind_pipeline(&self, pipeline: vk::Pipeline) {
        // SAFETY: The pipeline belongs to the device and draws into images like the current one.
        unsafe {
            self.device.handle.cmd_bind_pipeline(
                self.commands.buffer,
                vk::PipelineBindPoint::GRAPHICS,
                pipeline,
            );
        }
    }

    fn bind_uniform(&self, place: u32, uniform: Uniform) {
        let block = [vk::DescriptorBufferInfo {
            buffer: uniform.buffer,
            offset: uniform.offset,
            range: uniform.size,
        }];

        self.bind(
            vk::WriteDescriptorSet::default()
                .dst_binding(place)
                .descriptor_type(vk::DescriptorType::UNIFORM_BUFFER)
                .buffer_info(&block),
        );
    }

    fn bind_image(&self, image: &Image) {
        let image = [vk::DescriptorImageInfo::default()
            .image_view(image.view)
            .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];

        self.bind(
            vk::WriteDescriptorSet::default()
                .dst_binding(IMAGE)
                .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
                .image_info(&image),
        );
    }

    /// Has the shaders read something else in one place, from the next draw on.
    fn bind(&self, write: vk::WriteDescriptorSet<'_>) {
        // SAFETY: What is bound belongs to the device and is kept until the frame is done.
        unsafe {
            self.device.descriptors.cmd_push_descriptor_set(
                self.commands.buffer,
                vk::PipelineBindPoint::GRAPHICS,
                self.pipelines.layout,
                0,
                &[write],
            );
        }
    }
}
