//! Draws a frame.

use glow::HasContext;

use super::buffers::{Particles, Shapes, UniformBuffer};
use super::programs::{EFFECT_BINDING, Programs, VIEWPORT_BINDING};
use super::targets::{Image, Targets};
use crate::error::GraphicsError;
use crate::render::backend::TextureSlots;
use crate::render::frame::Frame;
use crate::render::plan::{
    Blur, BlurImage, BlurShader, Draw, EffectUniform, FrameSize, Picture, Scissor, Step,
    ViewportUniform, steps,
};
use crate::weather::WeatherKind;

/// What a frame is drawn from, in the card's reach.
pub(super) struct FrameData {
    shapes: Shapes,
    particles: Particles,

    /// Passes over a whole image read no vertices, but OpenGL insists on having a place for them.
    no_vertices: glow::VertexArray,

    viewport: UniformBuffer<ViewportUniform>,
    effect: UniformBuffer<EffectUniform>,
}

impl FrameData {
    pub(super) fn new(gl: &glow::Context) -> Result<Self, GraphicsError> {
        Ok(Self {
            shapes: Shapes::new(gl)?,
            particles: Particles::new(gl)?,
            // SAFETY: The context is current.
            no_vertices: unsafe { gl.create_vertex_array()? },
            viewport: UniformBuffer::new(gl, VIEWPORT_BINDING)?,
            effect: UniformBuffer::new(gl, EFFECT_BINDING)?,
        })
    }

    /// Takes over what is new in `frame`.
    pub(super) fn upload(&self, gl: &glow::Context, frame: &Frame<'_>, size: FrameSize) {
        if !frame.only_weather_moved {
            self.shapes.write(gl, frame.draw_list);
        }

        if let Some((_, particles)) = frame.weather {
            self.particles.write(gl, particles);
        }

        self.viewport.write(gl, &ViewportUniform::of(size));
    }
}

/// Everything that drawing a frame takes.
pub(super) struct FramePainter<'a> {
    pub(super) gl: &'a glow::Context,
    pub(super) programs: &'a Programs,
    pub(super) textures: &'a TextureSlots<glow::Texture>,
    pub(super) targets: &'a Targets,
    pub(super) data: &'a FrameData,
    pub(super) size: FrameSize,
}

impl FramePainter<'_> {
    /// Draws `frame` into the image with several samples per pixel.
    pub(super) fn paint(&self, frame: &Frame<'_>) {
        let [red, green, blue, alpha] = frame.clear_color.to_floats();

        // SAFETY: The context is current.
        unsafe {
            self.gl.disable(glow::SCISSOR_TEST);
            self.gl
                .bind_framebuffer(glow::FRAMEBUFFER, Some(self.targets.multisampled));

            self.gl.clear_color(red, green, blue, alpha);
            self.gl.clear(glow::COLOR_BUFFER_BIT);
        }

        self.bind_shapes();

        for step in steps(frame.draw_list, self.size, frame.backdrop) {
            match step {
                Step::Draw(draw) => self.draw(draw),
                Step::Blur(blur) => {
                    self.blur(blur);
                    self.bind_shapes();
                }
                Step::Weather => {
                    if let Some((kind, particles)) = frame.weather {
                        self.draw_weather(kind, particles.len() as i32);
                        self.bind_shapes();
                    }
                }
            }
        }
    }

    /// Makes everything ready for drawing the interface's shapes.
    fn bind_shapes(&self) {
        self.draw_into(
            self.targets.multisampled,
            self.size.physical_width as i32,
            self.size.physical_height as i32,
        );

        self.data.shapes.bind(self.gl);

        // SAFETY: The context is current.
        unsafe {
            self.gl.enable(glow::BLEND);
            self.gl.enable(glow::SCISSOR_TEST);
        }
    }

    /// Has the next draws go into an image of this size.
    fn draw_into(&self, target: glow::Framebuffer, width: i32, height: i32) {
        // SAFETY: The context is current, and the image belongs to it.
        unsafe {
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(target));
            self.gl.viewport(0, 0, width, height);
        }
    }

    fn draw(&self, draw: Draw) {
        let picture = match draw.picture {
            Picture::None => None,
            Picture::Blurred(image) => Some(self.targets.image(image).texture),
            Picture::Texture(id) => {
                let Some(&texture) = self.textures.get(id) else {
                    return;
                };

                Some(texture)
            }
        };

        if let Some(effect) = &draw.effect {
            self.data.effect.write(self.gl, effect);
        }

        self.scissor_to(draw.scissor, self.size.physical_height);

        let first_index = draw.first_index as usize * size_of::<u32>();

        // SAFETY: The context is current, everything that is bound belongs to it, and the indices
        // were uploaded with the list that this is a part of.
        unsafe {
            self.gl.use_program(Some(self.programs.of(draw.shader)));
            self.gl.bind_texture(glow::TEXTURE_2D, picture);
            self.gl.draw_elements(
                glow::TRIANGLES,
                draw.index_count as i32,
                glow::UNSIGNED_INT,
                first_index as i32,
            );
        }
    }

    fn draw_weather(&self, kind: WeatherKind, count: i32) {
        const CORNERS: i32 = 4;

        self.data.particles.bind(self.gl);
        self.scissor_to(Scissor::whole(self.size), self.size.physical_height);

        // SAFETY: The context is current, and the particles that are drawn were just uploaded.
        unsafe {
            self.gl.use_program(Some(self.programs.weather(kind)));
            self.gl
                .draw_arrays_instanced(glow::TRIANGLE_STRIP, 0, CORNERS, count);
        }
    }

    /// Blurs what is drawn so far. The next piece of glass reads the result.
    fn blur(&self, blur: Blur) {
        let copy = self.targets.image(BlurImage::Frame);
        let behind_glass = blur.frame_scissor(self.size);

        self.targets
            .resolve(self.gl, Some(copy.framebuffer), behind_glass);

        // SAFETY: The context is current.
        unsafe {
            self.gl.disable(glow::BLEND);
            self.gl.enable(glow::SCISSOR_TEST);
            self.gl.bind_vertex_array(Some(self.data.no_vertices));
        }

        for pass in blur.passes(self.size) {
            let program = match pass.shader {
                BlurShader::Halve => self.programs.halve,
                BlurShader::Blur => self.programs.blur,
            };

            self.data.effect.write(self.gl, &pass.effect);
            self.fill(
                self.targets.image(pass.target),
                pass.scissor,
                program,
                self.targets.image(pass.source).texture,
            );
        }
    }

    /// Fills a part of `target` with what `program` makes of another image.
    fn fill(&self, target: &Image, area: Scissor, program: glow::Program, source: glow::Texture) {
        /// One triangle covers the whole image.
        const CORNERS: i32 = 3;

        self.draw_into(target.framebuffer, target.width, target.height);
        self.scissor_to(area, target.height as u32);

        // SAFETY: The context is current, and the source is not the image that is drawn into.
        unsafe {
            self.gl.use_program(Some(program));
            self.gl.bind_texture(glow::TEXTURE_2D, Some(source));
            self.gl.draw_arrays(glow::TRIANGLES, 0, CORNERS);
        }
    }

    /// Limits drawing to a part of an image that is `height` pixels high.
    fn scissor_to(&self, scissor: Scissor, height: u32) {
        let bottom = height - scissor.y - scissor.height;

        // SAFETY: The context is current.
        unsafe {
            self.gl.scissor(
                scissor.x as i32,
                bottom as i32,
                scissor.width as i32,
                scissor.height as i32,
            );
        }
    }
}
