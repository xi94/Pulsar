//! Draws a frame.

use std::ops::Range;

use super::buffers::{List, Uniforms};
use super::device::Device;
use super::pipelines::Pipelines;
use super::targets::Targets;
use super::textures::Texture;
use crate::graphics::draw_list::Vertex;
use crate::render::backend::TextureSlots;
use crate::render::frame::Frame;
use crate::render::plan::{
    BlurImage, BlurPass, BlurShader, Draw, FrameSize, Picture, Scissor, Step, ViewportUniform,
    steps,
};
use crate::weather::{Particle, WeatherKind};

/// The places in a pipeline that take what shaders read.
const FRAME: u32 = 0;
const IMAGE: u32 = 1;
const EFFECT: u32 = 2;

/// Shaders without values of their own still have to be given some, and don't care which.
const ANY_EFFECT: u32 = 0;

/// A [`Step`] whose values for the shaders are already on their way to the card. The numbers say
/// where they are among the [`Uniforms`].
enum PreparedStep {
    Draw(Draw, u32),

    /// These passes of the frame, one after the other.
    Blur(Range<usize>),

    Weather,
}

/// What a frame is drawn from, in the card's reach.
pub(super) struct FrameData {
    vertices: List<Vertex>,
    indices: List<u32>,
    particles: List<Particle>,
    uniforms: Uniforms,

    steps: Vec<PreparedStep>,
    passes: Vec<(BlurPass, u32)>,
}

impl FrameData {
    pub(super) fn new(device: &Device, pipelines: &Pipelines) -> Self {
        Self {
            vertices: List::new(wgpu::BufferUsages::VERTEX),
            indices: List::new(wgpu::BufferUsages::INDEX),
            particles: List::new(wgpu::BufferUsages::VERTEX),
            uniforms: Uniforms::new(device, pipelines),
            steps: Vec::new(),
            passes: Vec::new(),
        }
    }

    /// Takes over what is new in `frame`.
    pub(super) fn upload(
        &mut self,
        device: &Device,
        pipelines: &Pipelines,
        frame: &Frame<'_>,
        size: FrameSize,
    ) {
        if !frame.only_weather_moved {
            self.vertices.write(device, frame.draw_list.vertices());
            self.indices.write(device, frame.draw_list.indices());

            self.prepare(frame, size);
            self.uniforms.upload(device, pipelines);
        }

        if let Some((_, particles)) = frame.weather {
            self.particles.write(device, particles);
        }
    }

    /// Collects the values for every draw of the frame. The size of the window comes first.
    fn prepare(&mut self, frame: &Frame<'_>, size: FrameSize) {
        self.uniforms.clear();
        self.steps.clear();
        self.passes.clear();

        self.uniforms.push(&ViewportUniform::of(size));

        for step in steps(frame.draw_list, size, frame.backdrop) {
            let prepared = match step {
                Step::Draw(draw) => {
                    let effect = draw.effect.as_ref();
                    let place = effect.map_or(ANY_EFFECT, |effect| self.uniforms.push(effect));

                    PreparedStep::Draw(draw, place)
                }
                Step::Blur(blur) => {
                    let first = self.passes.len();
                    for pass in blur.passes(size) {
                        let place = self.uniforms.push(&pass.effect);
                        self.passes.push((pass, place));
                    }

                    PreparedStep::Blur(first..self.passes.len())
                }
                Step::Weather => PreparedStep::Weather,
            };

            self.steps.push(prepared);
        }
    }

    fn has_glass(&self) -> bool {
        !self.passes.is_empty()
    }
}

/// Everything that drawing a frame takes.
pub(super) struct FramePainter<'a> {
    pub(super) pipelines: &'a Pipelines,
    pub(super) textures: &'a TextureSlots<Texture>,

    /// Stands in where a shader reads no image.
    pub(super) no_image: &'a Texture,

    pub(super) targets: &'a Targets,
    pub(super) data: &'a FrameData,
    pub(super) size: FrameSize,
}

impl FramePainter<'_> {
    /// Draws `frame` into the image that the window shows next.
    pub(super) fn paint(
        &self,
        commands: &mut wgpu::CommandEncoder,
        frame: &Frame<'_>,
        window: &wgpu::TextureView,
    ) {
        let [r, g, b, a] = frame.clear_color.to_floats().map(f64::from);

        // Glass shows what is drawn before it, and the window's own image can't be read.
        let has_glass = self.data.has_glass();
        let copy = self.targets.image(BlurImage::Frame);
        let target = if has_glass { &copy.view } else { window };

        let clear = wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a });
        let mut shapes = self.begin_shapes(commands, target, clear);

        for step in &self.data.steps {
            match step {
                PreparedStep::Draw(draw, effect) => self.draw(&mut shapes, draw, *effect),
                PreparedStep::Blur(passes) => {
                    drop(shapes);
                    self.blur(commands, &self.data.passes[passes.clone()]);
                    shapes = self.begin_shapes(commands, target, wgpu::LoadOp::Load);
                }
                PreparedStep::Weather => {
                    if let Some((kind, particles)) = frame.weather {
                        self.draw_weather(&mut shapes, kind, particles.len() as u32);
                        self.bind_shapes(&mut shapes);
                    }
                }
            }
        }

        drop(shapes);

        if has_glass {
            self.fill(
                commands,
                window,
                Scissor::whole(self.size),
                &self.pipelines.copy,
                &copy.bind_group,
                ANY_EFFECT,
            );
        }
    }

    /// Starts drawing the interface's shapes. They end up in `target`, with the samples of every
    /// pixel averaged.
    fn begin_shapes<'commands>(
        &self,
        commands: &'commands mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        start: wgpu::LoadOp<wgpu::Color>,
    ) -> wgpu::RenderPass<'commands> {
        let multisampled = wgpu::RenderPassColorAttachment {
            view: &self.targets.multisampled,
            depth_slice: None,
            resolve_target: Some(target),
            ops: wgpu::Operations {
                load: start,
                store: wgpu::StoreOp::Store,
            },
        };

        let mut pass = begin_pass(commands, multisampled);
        self.bind_shapes(&mut pass);

        pass
    }

    /// Makes everything ready for drawing the interface's shapes.
    fn bind_shapes(&self, pass: &mut wgpu::RenderPass<'_>) {
        let (vertices, indices) = (self.data.vertices.buffer(), self.data.indices.buffer());
        let (Some(vertices), Some(indices)) = (vertices, indices) else {
            return;
        };

        pass.set_vertex_buffer(0, vertices.slice(..));
        pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.set_bind_group(FRAME, self.data.uniforms.frame(), &[0]);
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, draw: &Draw, effect: u32) {
        let image = match draw.picture {
            Picture::None => &self.no_image.bind_group,
            Picture::Blurred(image) => &self.targets.image(image).bind_group,
            Picture::Texture(id) => {
                let Some(texture) = self.textures.get(id) else {
                    return;
                };

                &texture.bind_group
            }
        };

        scissor_to(pass, draw.scissor);
        pass.set_pipeline(self.pipelines.of(draw.shader));
        pass.set_bind_group(IMAGE, image, &[]);
        pass.set_bind_group(EFFECT, self.data.uniforms.effect(), &[effect]);
        pass.draw_indexed(
            draw.first_index..draw.first_index + draw.index_count,
            0,
            0..1,
        );
    }

    fn draw_weather(&self, pass: &mut wgpu::RenderPass<'_>, kind: WeatherKind, count: u32) {
        const CORNERS: u32 = 4;

        let Some(particles) = self.data.particles.buffer() else {
            return;
        };

        scissor_to(pass, Scissor::whole(self.size));
        pass.set_pipeline(self.pipelines.weather(kind));
        pass.set_bind_group(IMAGE, &self.no_image.bind_group, &[]);
        pass.set_bind_group(EFFECT, self.data.uniforms.effect(), &[ANY_EFFECT]);
        pass.set_vertex_buffer(0, particles.slice(..));
        pass.draw(0..CORNERS, 0..count);
    }

    /// Blurs what is drawn so far. The next piece of glass reads the result.
    fn blur(&self, commands: &mut wgpu::CommandEncoder, passes: &[(BlurPass, u32)]) {
        for (pass, effect) in passes {
            let pipeline = match pass.shader {
                BlurShader::Halve => &self.pipelines.halve,
                BlurShader::Blur => &self.pipelines.blur,
            };

            self.fill(
                commands,
                &self.targets.image(pass.target).view,
                pass.scissor,
                pipeline,
                &self.targets.image(pass.source).bind_group,
                *effect,
            );
        }
    }

    /// Fills a part of `target` with what `pipeline` makes of another image.
    fn fill(
        &self,
        commands: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        area: Scissor,
        pipeline: &wgpu::RenderPipeline,
        source: &wgpu::BindGroup,
        effect: u32,
    ) {
        /// One triangle covers the whole image.
        const CORNERS: u32 = 3;

        let filled = wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        };

        let mut pass = begin_pass(commands, filled);

        scissor_to(&mut pass, area);
        pass.set_pipeline(pipeline);
        pass.set_bind_group(FRAME, self.data.uniforms.frame(), &[0]);
        pass.set_bind_group(IMAGE, source, &[]);
        pass.set_bind_group(EFFECT, self.data.uniforms.effect(), &[effect]);
        pass.draw(0..CORNERS, 0..1);
    }
}

/// Starts drawing into a single image.
fn begin_pass<'commands>(
    commands: &'commands mut wgpu::CommandEncoder,
    image: wgpu::RenderPassColorAttachment<'_>,
) -> wgpu::RenderPass<'commands> {
    commands.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("pgui pass"),
        color_attachments: &[Some(image)],
        ..wgpu::RenderPassDescriptor::default()
    })
}

fn scissor_to(pass: &mut wgpu::RenderPass<'_>, scissor: Scissor) {
    pass.set_scissor_rect(scissor.x, scissor.y, scissor.width, scissor.height);
}
