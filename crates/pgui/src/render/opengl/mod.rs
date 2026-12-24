//! Drawing with OpenGL 3.3, for systems whose Direct3D driver does not work.
//!
//! It goes the same way as the Direct3D renderer. Only the rows of its images run bottom-up.

#![expect(
    unsafe_code,
    reason = "OpenGL is a C API, so every call into it is unsafe"
)]

mod context;
mod programs;
mod targets;

use std::collections::HashMap;
use std::mem::offset_of;

use context::{GlContext, WindowSurface};
use glow::HasContext;
use programs::Programs;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use targets::Targets;
use windows::Win32::Foundation::HWND;

use crate::error::{Error, GraphicsError, Result};
use crate::graphics::draw_list::{DrawCommand, DrawList, ShaderKind, Vertex};
use crate::graphics::texture::{ImageData, TexelRect, TextureId};
use crate::platform::NativeHandle;
use crate::render::backend::{Backend, SurfaceId, SurfaceTarget, TextureSlots};
use crate::render::plan::{
    Blur, BlurImage, BlurShader, EffectUniform, FrameSize, Scissor, Step, ViewportUniform,
    blur_plan, scissor_for, steps,
};
use crate::render::renderer::{Frame, FrameStatus};
use crate::weather::{Particle, WeatherKind};

/// The binding points of the uniform blocks.
const VIEWPORT_BINDING: u32 = 0;
const EFFECT_BINDING: u32 = 1;

/// An OpenGL context and the windows it draws into.
///
/// The driver frees everything that was made in the context when that goes.
pub(crate) struct OpenGl {
    gl: glow::Context,
    context: GlContext,
    adapter_name: String,
    max_extent: u32,

    programs: Programs,
    shapes: Shapes,
    particles: Particles,

    /// Full-screen passes read no vertices, but OpenGL insists on having a place for them.
    no_vertices: glow::VertexArray,

    viewport: glow::Buffer,
    effect: glow::Buffer,

    textures: TextureSlots<glow::Texture>,
    surfaces: HashMap<SurfaceId, Surface>,

    /// The window that the context draws on right now.
    current: SurfaceId,
}

/// A window and the images its frames are drawn through.
struct Surface {
    window: WindowSurface,
    targets: Targets,
}

/// The geometry of the interface.
struct Shapes {
    array: glow::VertexArray,
    vertices: glow::Buffer,
}

/// The weather, with one instance per particle.
struct Particles {
    array: glow::VertexArray,
    instances: glow::Buffer,
}

impl OpenGl {
    /// Starts a context that draws into `main`.
    ///
    /// # Errors
    ///
    /// Fails when the driver does not have OpenGL 3.3 or cannot draw into the window.
    pub(crate) fn start(main: &SurfaceTarget) -> Result<Self, GraphicsError> {
        let window = WindowSurface::of(window_handle(&main.window)?)?;
        let context = GlContext::new(&window)?;

        // SAFETY: The context is current on this thread, stays that way, and every object that is
        // used was created in it.
        unsafe {
            let gl = glow::Context::from_loader_function_cstr(|name| context.function(name));

            gl.enable(glow::BLEND);
            gl.blend_func_separate(
                glow::SRC_ALPHA,
                glow::ONE_MINUS_SRC_ALPHA,
                glow::ONE,
                glow::ONE_MINUS_SRC_ALPHA,
            );

            create_sampler(&gl)?;

            Ok(Self {
                adapter_name: gl.get_parameter_string(glow::RENDERER),
                max_extent: gl.get_parameter_i32(glow::MAX_TEXTURE_SIZE) as u32,

                programs: Programs::new(&gl)?,
                shapes: Shapes::new(&gl)?,
                particles: Particles::new(&gl)?,
                no_vertices: gl.create_vertex_array()?,

                viewport: create_uniform_buffer::<ViewportUniform>(&gl, VIEWPORT_BINDING)?,
                effect: create_uniform_buffer::<EffectUniform>(&gl, EFFECT_BINDING)?,

                textures: TextureSlots::default(),
                surfaces: HashMap::from([(
                    SurfaceId::MAIN,
                    Surface {
                        window,
                        targets: Targets::new(&gl, main.size)?,
                    },
                )]),
                current: SurfaceId::MAIN,

                context,
                gl,
            })
        }
    }

    /// Has everything that is drawn from now on end up in the window of `surface`.
    fn draw_on(&mut self, surface: SurfaceId) -> Result<(), GraphicsError> {
        if self.current != surface
            && let Some(opened) = self.surfaces.get(&surface)
        {
            self.context.draw_on(&opened.window)?;
            self.current = surface;
        }

        Ok(())
    }

    fn draw(&self, surface: &Surface, frame: &Frame<'_>, size: FrameSize) {
        let targets = &surface.targets;

        if !frame.only_weather_moved {
            self.shapes.upload(&self.gl, frame.draw_list);
        }

        if let Some((_, particles)) = frame.weather {
            self.particles.upload(&self.gl, particles);
        }

        self.write_uniform(self.viewport, &ViewportUniform::of(size));

        // Windows that nothing shines through ignore the alpha.
        let clear = frame.clear_color;
        let [red, green, blue, alpha] =
            [clear.r, clear.g, clear.b, clear.a].map(|channel| f32::from(channel) / 255.0);

        // SAFETY: The context is current.
        unsafe {
            self.gl.disable(glow::SCISSOR_TEST);
            self.gl
                .bind_framebuffer(glow::FRAMEBUFFER, Some(targets.multisampled));

            self.gl.clear_color(red, green, blue, alpha);
            self.gl.clear(glow::COLOR_BUFFER_BIT);
        }

        self.draw_commands(targets, frame, size);
        self.resolve_to(None, targets, scissor_for(size, None), size);
    }

    fn draw_commands(&self, targets: &Targets, frame: &Frame<'_>, size: FrameSize) {
        self.bind_frame(targets, size);

        for step in steps(frame.draw_list, size) {
            match step {
                Step::Draw(command) => self.draw_command(targets, command, frame, size),
                Step::Blur(blur) => {
                    self.blur(targets, blur, size);
                    self.bind_frame(targets, size);
                }
                Step::Weather => {
                    if let Some((kind, particles)) = frame.weather {
                        self.draw_weather(kind, particles.len() as i32, size);
                        self.bind_frame(targets, size);
                    }
                }
            }
        }
    }

    /// Makes everything ready for drawing the interface's shapes.
    fn bind_frame(&self, targets: &Targets, size: FrameSize) {
        // SAFETY: The context is current, and everything that is bound belongs to it.
        unsafe {
            self.gl
                .bind_framebuffer(glow::FRAMEBUFFER, Some(targets.multisampled));

            self.gl.viewport(
                0,
                0,
                size.physical_width as i32,
                size.physical_height as i32,
            );

            self.gl.bind_vertex_array(Some(self.shapes.array));
            self.gl.enable(glow::BLEND);
            self.gl.enable(glow::SCISSOR_TEST);
        }
    }

    fn draw_command(
        &self,
        targets: &Targets,
        command: &DrawCommand,
        frame: &Frame<'_>,
        size: FrameSize,
    ) {
        let image = match command.shader {
            ShaderKind::Textured => {
                let Some(&texture) = command.texture.and_then(|id| self.textures.get(id)) else {
                    return;
                };

                Some(texture)
            }
            ShaderKind::BackdropBlur => {
                let plan = blur_plan(size, command.rounded_box.edge_width);
                Some(targets.image(plan.result()).texture)
            }
            _ => None,
        };

        let scissor = scissor_for(size, command.clip);
        if scissor.width == 0 || scissor.height == 0 {
            return;
        }

        if let Some(effect) = EffectUniform::of(command, size, frame.backdrop) {
            self.write_uniform(self.effect, &effect);
        }

        self.scissor_to(scissor, size.physical_height);

        let first_index = command.index_offset as usize * size_of::<u32>();

        // SAFETY: The context is current, everything that is bound belongs to it, and the indices
        // were uploaded with the draw list this command is from.
        unsafe {
            self.gl.use_program(Some(self.programs.of(command.shader)));
            self.gl.bind_texture(glow::TEXTURE_2D, image);
            self.gl.draw_elements(
                glow::TRIANGLES,
                command.index_count as i32,
                glow::UNSIGNED_INT,
                first_index as i32,
            );
        }
    }

    fn draw_weather(&self, kind: WeatherKind, count: i32, size: FrameSize) {
        const CORNERS: i32 = 4;

        if count == 0 {
            return;
        }

        self.scissor_to(scissor_for(size, None), size.physical_height);

        // SAFETY: The context is current, and the particles that are drawn were just uploaded.
        unsafe {
            self.gl.use_program(Some(self.programs.weather(kind)));
            self.gl.bind_vertex_array(Some(self.particles.array));
            self.gl
                .draw_arrays_instanced(glow::TRIANGLE_STRIP, 0, CORNERS, count);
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

    /// Blurs what is drawn so far. The next piece of glass reads the result.
    fn blur(&self, targets: &Targets, blur: Blur, size: FrameSize) {
        /// One triangle covers the whole image.
        const CORNERS: i32 = 3;

        let frame = targets.image(BlurImage::Frame);
        let behind_glass = blur.frame_scissor(size);
        self.resolve_to(Some(frame.framebuffer), targets, behind_glass, size);

        // SAFETY: The context is current.
        unsafe {
            self.gl.disable(glow::BLEND);
            self.gl.enable(glow::SCISSOR_TEST);
            self.gl.bind_vertex_array(Some(self.no_vertices));
        }

        for pass in blur.passes(size) {
            let source = targets.image(pass.source);
            let target = targets.image(pass.target);

            let program = match pass.shader {
                BlurShader::Halve => self.programs.halve,
                BlurShader::Blur => self.programs.blur,
            };

            self.write_uniform(self.effect, &EffectUniform::blur_pass(pass));
            self.scissor_to(pass.scissor, target.height as u32);

            // SAFETY: The context is current, and the source is not the image that is drawn into.
            unsafe {
                self.gl
                    .bind_framebuffer(glow::FRAMEBUFFER, Some(target.framebuffer));

                self.gl.viewport(0, 0, target.width, target.height);
                self.gl.use_program(Some(program));
                self.gl.bind_texture(glow::TEXTURE_2D, Some(source.texture));
                self.gl.draw_arrays(glow::TRIANGLES, 0, CORNERS);
            }
        }
    }

    /// Averages the samples of the pixels in `area` into `target`, or into the window without one.
    fn resolve_to(
        &self,
        target: Option<glow::Framebuffer>,
        targets: &Targets,
        area: Scissor,
        size: FrameSize,
    ) {
        let left = area.x as i32;
        let right = left + area.width as i32;
        let top = (size.physical_height - area.y) as i32;
        let bottom = top - area.height as i32;

        // SAFETY: The context is current, and both images are as large as the frame.
        unsafe {
            self.gl.disable(glow::SCISSOR_TEST);
            self.gl
                .bind_framebuffer(glow::READ_FRAMEBUFFER, Some(targets.multisampled));

            self.gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, target);
            self.gl.blit_framebuffer(
                left,
                bottom,
                right,
                top,
                left,
                bottom,
                right,
                top,
                glow::COLOR_BUFFER_BIT,
                glow::NEAREST,
            );
        }
    }

    fn write_uniform<T: bytemuck::Pod>(&self, buffer: glow::Buffer, value: &T) {
        // SAFETY: The context is current, and the buffer was made for a value of this type.
        unsafe {
            self.gl.bind_buffer(glow::UNIFORM_BUFFER, Some(buffer));
            self.gl
                .buffer_sub_data_u8_slice(glow::UNIFORM_BUFFER, 0, bytemuck::bytes_of(value));
        }
    }

    fn upload_texture(&self, image: &ImageData) -> Result<glow::Texture, GraphicsError> {
        let levels = std::iter::once(&image.pixels)
            .chain(&image.smaller)
            .zip(0..);

        // SAFETY: The context is current, and every level has the pixels its size asks for.
        unsafe {
            let texture = self.gl.create_texture()?;
            self.gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            self.gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MAX_LEVEL,
                image.smaller.len() as i32,
            );

            for (pixels, level) in levels {
                self.gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    level,
                    glow::RGBA8 as i32,
                    (image.width >> level).max(1) as i32,
                    (image.height >> level).max(1) as i32,
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(Some(pixels)),
                );
            }

            Ok(texture)
        }
    }
}

impl Backend for OpenGl {
    fn adapter_name(&self) -> &str {
        &self.adapter_name
    }

    fn open_surface(
        &mut self,
        surface: SurfaceId,
        target: &SurfaceTarget,
    ) -> Result<(), GraphicsError> {
        let opened = Surface {
            window: WindowSurface::of(window_handle(&target.window)?)?,
            targets: Targets::new(&self.gl, target.size)?,
        };

        self.surfaces.insert(surface, opened);

        Ok(())
    }

    fn close_surface(&mut self, surface: SurfaceId) {
        // The context must not be left on a window that is about to go.
        if let Err(error) = self.draw_on(SurfaceId::MAIN) {
            tracing::warn!(
                error = &*error as &dyn std::error::Error,
                "OpenGL could not go back to the main window"
            );
        }

        if let Some(closed) = self.surfaces.remove(&surface) {
            closed.targets.delete(&self.gl);
        }
    }

    fn resize(&mut self, surface: SurfaceId, size: FrameSize) -> Result<(), GraphicsError> {
        if let Some(surface) = self.surfaces.get_mut(&surface) {
            let targets = Targets::new(&self.gl, size)?;
            std::mem::replace(&mut surface.targets, targets).delete(&self.gl);
        }

        Ok(())
    }

    fn render(
        &mut self,
        surface: SurfaceId,
        frame: &Frame<'_>,
        size: FrameSize,
        waits_for_display: bool,
    ) -> Result<FrameStatus, GraphicsError> {
        self.draw_on(surface)?;

        let Some(surface) = self.surfaces.get(&surface) else {
            return Ok(FrameStatus::Skipped);
        };

        self.draw(surface, frame, size);
        self.context.set_waits_for_display(waits_for_display);
        surface.window.present()?;

        Ok(FrameStatus::Presented)
    }

    fn create_texture(&mut self, image: &ImageData) -> Result<TextureId> {
        if image.width > self.max_extent || image.height > self.max_extent {
            return Err(Error::TextureTooLarge {
                width: image.width,
                height: image.height,
            });
        }

        let texture = self.upload_texture(image).map_err(Error::CreateTexture)?;

        Ok(self.textures.insert(texture))
    }

    fn update_texture(&mut self, id: TextureId, region: TexelRect, pixels: &[u8]) {
        let Some(&texture) = self.textures.get(id) else {
            return;
        };

        // SAFETY: The context is current, and the caller promises that the pixels cover the region.
        unsafe {
            self.gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            self.gl.tex_sub_image_2d(
                glow::TEXTURE_2D,
                0,
                region.x as i32,
                region.y as i32,
                region.width as i32,
                region.height as i32,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(pixels)),
            );
        }
    }

    fn destroy_texture(&mut self, id: TextureId) {
        if let Some(texture) = self.textures.remove(id) {
            // SAFETY: The context is current, and nothing knows the texture any more.
            unsafe { self.gl.delete_texture(texture) };
        }
    }
}

impl Shapes {
    fn new(gl: &glow::Context) -> Result<Self, GraphicsError> {
        const STRIDE: i32 = size_of::<Vertex>() as i32;

        // SAFETY: The context is current, and the attributes describe the vertex as it is in
        // memory.
        unsafe {
            let array = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(array));

            let vertices = gl.create_buffer()?;
            let indices = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vertices));
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(indices));

            float_attribute(gl, 0, 2, STRIDE, offset_of!(Vertex, position));
            float_attribute(gl, 1, 2, STRIDE, offset_of!(Vertex, uv));
            color_attribute(gl, 2, STRIDE, offset_of!(Vertex, color));

            Ok(Self { array, vertices })
        }
    }

    fn upload(&self, gl: &glow::Context, list: &DrawList) {
        // SAFETY: The context is current. Binding the vertex array also binds its index buffer.
        unsafe {
            gl.bind_vertex_array(Some(self.array));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vertices));
            gl.buffer_data_u8_slice(
                glow::ARRAY_BUFFER,
                bytemuck::cast_slice(list.vertices()),
                glow::STREAM_DRAW,
            );

            gl.buffer_data_u8_slice(
                glow::ELEMENT_ARRAY_BUFFER,
                bytemuck::cast_slice(list.indices()),
                glow::STREAM_DRAW,
            );
        }
    }
}

impl Particles {
    fn new(gl: &glow::Context) -> Result<Self, GraphicsError> {
        const STRIDE: i32 = size_of::<Particle>() as i32;
        const ATTRIBUTES: u32 = 5;

        // SAFETY: The context is current, and the attributes describe the particle as it is in
        // memory.
        unsafe {
            let array = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(array));

            let instances = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(instances));

            float_attribute(gl, 0, 2, STRIDE, offset_of!(Particle, center));
            float_attribute(gl, 1, 2, STRIDE, offset_of!(Particle, axis));
            float_attribute(gl, 2, 1, STRIDE, offset_of!(Particle, half_width));
            float_attribute(gl, 3, 2, STRIDE, offset_of!(Particle, shape));
            color_attribute(gl, 4, STRIDE, offset_of!(Particle, color));

            for attribute in 0..ATTRIBUTES {
                gl.vertex_attrib_divisor(attribute, 1);
            }

            Ok(Self { array, instances })
        }
    }

    fn upload(&self, gl: &glow::Context, particles: &[Particle]) {
        // SAFETY: The context is current.
        unsafe {
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.instances));
            gl.buffer_data_u8_slice(
                glow::ARRAY_BUFFER,
                bytemuck::cast_slice(particles),
                glow::STREAM_DRAW,
            );
        }
    }
}

/// Describes `count` numbers at `offset` bytes into every vertex.
unsafe fn float_attribute(gl: &glow::Context, index: u32, count: i32, stride: i32, offset: usize) {
    // SAFETY: The caller has the vertex array and its buffer bound.
    unsafe {
        gl.enable_vertex_attrib_array(index);
        gl.vertex_attrib_pointer_f32(index, count, glow::FLOAT, false, stride, offset as i32);
    }
}

/// Describes a packed colour at `offset` bytes into every vertex. Shaders see it from 0 to 1.
unsafe fn color_attribute(gl: &glow::Context, index: u32, stride: i32, offset: usize) {
    const CHANNELS: i32 = 4;

    // SAFETY: The caller has the vertex array and its buffer bound.
    unsafe {
        gl.enable_vertex_attrib_array(index);
        gl.vertex_attrib_pointer_f32(
            index,
            CHANNELS,
            glow::UNSIGNED_BYTE,
            true,
            stride,
            offset as i32,
        );
    }
}

fn window_handle(window: &NativeHandle) -> Result<HWND, GraphicsError> {
    match window.window_handle()?.as_raw() {
        RawWindowHandle::Win32(handle) => Ok(HWND(handle.hwnd.get() as *mut _)),
        _ => Err("the window is not a Win32 window".into()),
    }
}

/// Has every texture filtered smoothly, also between its smaller copies.
fn create_sampler(gl: &glow::Context) -> Result<(), GraphicsError> {
    // SAFETY: The context is current.
    unsafe {
        let sampler = gl.create_sampler()?;

        for (setting, value) in [
            (glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR),
            (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.sampler_parameter_i32(sampler, setting, value as i32);
        }

        gl.bind_sampler(0, Some(sampler));
    }

    Ok(())
}

/// Makes room for a `T` and has the uniform blocks of `binding` read it.
fn create_uniform_buffer<T>(
    gl: &glow::Context,
    binding: u32,
) -> Result<glow::Buffer, GraphicsError> {
    // SAFETY: The context is current.
    unsafe {
        let buffer = gl.create_buffer()?;
        gl.bind_buffer(glow::UNIFORM_BUFFER, Some(buffer));
        gl.buffer_data_size(
            glow::UNIFORM_BUFFER,
            size_of::<T>() as i32,
            glow::STREAM_DRAW,
        );

        gl.bind_buffer_base(glow::UNIFORM_BUFFER, binding, Some(buffer));

        Ok(buffer)
    }
}
