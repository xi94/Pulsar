//! Writes the commands of a frame.

use std::rc::Rc;

use ash::prelude::VkResult;
use ash::vk;

use super::commands::{Commands, Start, Use};
use super::device::Device;
use super::memory::{Image, Uniform, Uniforms};
use super::pipelines::{EFFECT, IMAGE, Pipelines, SAMPLER, VIEWPORT};
use super::targets::Targets;
use crate::graphics::draw_list::{DrawCommand, ShaderKind};
use crate::render::backend::TextureSlots;
use crate::render::plan::{
    Blur, BlurImage, BlurShader, EffectUniform, FrameSize, Scissor, Step, ViewportUniform,
    blur_plan, scissor_for, steps,
};
use crate::render::renderer::Frame;
use crate::weather::WeatherKind;

/// The geometry of a frame, already in the card's reach. A list that was never filled is empty.
#[derive(Debug, Clone, Copy)]
pub(super) struct Geometry {
    pub(super) vertices: Option<vk::Buffer>,
    pub(super) indices: Option<vk::Buffer>,
    pub(super) particles: Option<vk::Buffer>,
}

/// Everything that drawing a frame takes.
pub(super) struct FramePainter<'a> {
    pub(super) device: &'a Rc<Device>,
    pub(super) commands: &'a Commands,
    pub(super) pipelines: &'a Pipelines,
    pub(super) textures: &'a TextureSlots<Image>,
    pub(super) targets: &'a Targets,
    pub(super) uniforms: &'a mut Uniforms,
    pub(super) geometry: Geometry,
    pub(super) size: FrameSize,
}

impl FramePainter<'_> {
    /// Draws `frame` into the image with several samples per pixel, over the colour `behind`.
    pub(super) fn paint(&mut self, frame: &Frame<'_>, behind: [f32; 4]) -> VkResult<()> {
        let canvas = &self.targets.multisampled;

        self.commands
            .change_use(canvas.handle, Use::Forgotten, Use::Target);

        self.bind_shared_data()?;
        self.begin_shapes(Start::Color(behind));

        for step in steps(frame.draw_list, self.size) {
            match step {
                Step::Draw(command) => self.draw(command, frame)?,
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
        let viewport = self.uniforms.push(self.device, &viewport)?;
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
        let whole = scissor_for(self.size, None);

        self.commands
            .begin_drawing(&self.targets.multisampled, whole, start);

        self.bind_shapes();
    }

    fn bind_shapes(&self) {
        let (Some(vertices), Some(indices)) = (self.geometry.vertices, self.geometry.indices)
        else {
            return;
        };

        let (device, commands) = (&self.device.handle, self.commands.buffer);

        // SAFETY: Both buffers belong to the device and are kept until the frame is done.
        unsafe {
            device.cmd_bind_vertex_buffers(commands, 0, &[vertices], &[0]);
            device.cmd_bind_index_buffer(commands, indices, 0, vk::IndexType::UINT32);
        }
    }

    fn draw(&mut self, command: &DrawCommand, frame: &Frame<'_>) -> VkResult<()> {
        let image = match command.shader {
            ShaderKind::Textured => {
                let Some(texture) = command.texture.and_then(|id| self.textures.get(id)) else {
                    return Ok(());
                };

                Some(texture)
            }
            ShaderKind::BackdropBlur => {
                let plan = blur_plan(self.size, command.rounded_box.edge_width);
                Some(self.targets.image(plan.result()))
            }
            _ => None,
        };

        let scissor = scissor_for(self.size, command.clip);
        if scissor.width == 0 || scissor.height == 0 {
            return Ok(());
        }

        if let Some(image) = image {
            self.bind_image(image);
        }

        if let Some(effect) = EffectUniform::of(command, self.size, frame.backdrop) {
            let effect = self.uniforms.push(self.device, &effect)?;
            self.bind_uniform(EFFECT, effect);
        }

        self.commands.scissor_to(scissor);
        self.bind_pipeline(self.pipelines.of(command.shader));

        // SAFETY: Everything the shaders read is bound, and the indices were uploaded with the draw
        // list this command is from.
        unsafe {
            self.device.handle.cmd_draw_indexed(
                self.commands.buffer,
                command.index_count,
                1,
                command.index_offset,
                0,
                0,
            );
        }

        Ok(())
    }

    fn draw_weather(&self, kind: WeatherKind, count: u32) {
        const CORNERS: u32 = 4;

        let Some(particles) = self.geometry.particles.filter(|_| count > 0) else {
            return;
        };

        self.commands.scissor_to(scissor_for(self.size, None));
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

            let effect = EffectUniform::blur_pass(pass);
            let effect = self.uniforms.push(self.device, &effect)?;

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
