//! Drawing with OpenGL 3.3, for systems whose Direct3D driver does not work.
//!
//! It goes the same way as the Direct3D renderer. Only the rows of its images run bottom-up.

#![expect(
    unsafe_code,
    reason = "OpenGL is a C API, so every call into it is unsafe"
)]

mod buffers;
#[cfg(test)]
mod capture;
mod context;
mod frame;
mod programs;
mod surface;
mod targets;
mod textures;

use std::collections::HashMap;

use context::{GlContext, WindowSurface};
use frame::{FrameData, FramePainter};
use glow::HasContext;
use programs::Programs;
use surface::Surface;
use targets::Targets;

use crate::error::GraphicsError;
use crate::graphics::texture::{ImageData, TexelRect, TextureId};
use crate::render::backend::{Backend, SurfaceId, SurfaceTarget, TextureSlots};
use crate::render::frame::{Frame, FrameStatus};
use crate::render::plan::FrameSize;

/// An OpenGL context and the windows it draws into.
///
/// The driver frees everything that was made in the context when that goes.
pub(crate) struct OpenGl {
    gl: glow::Context,

    /// The window's own calls around `gl`. It has to go before the windows do.
    context: GlContext,

    adapter_name: String,
    max_extent: u32,

    surfaces: HashMap<SurfaceId, Surface>,

    /// The window that the context draws on right now.
    current: SurfaceId,

    textures: TextureSlots<glow::Texture>,
    programs: Programs,
    data: FrameData,
}

impl OpenGl {
    /// Starts a context that draws into `main`.
    ///
    /// # Errors
    ///
    /// Fails when the driver does not have OpenGL 3.3 or cannot draw into the window.
    pub(crate) fn start(main: &SurfaceTarget) -> Result<Self, GraphicsError> {
        let window = WindowSurface::of(&main.window)?;
        let context = GlContext::new(&window)?;

        // SAFETY: The context is current on this thread and stays that way.
        let gl = unsafe { glow::Context::from_loader_function_cstr(|name| context.function(name)) };

        blend_with_alpha(&gl);
        textures::bind_sampler(&gl)?;

        // SAFETY: The context is current, and it knows both of these.
        let (adapter_name, max_extent) = unsafe {
            (
                gl.get_parameter_string(glow::RENDERER),
                gl.get_parameter_i32(glow::MAX_TEXTURE_SIZE) as u32,
            )
        };

        // The window has to outlive the context, so it stays here until nothing can fail any more.
        let programs = Programs::new(&gl)?;
        let data = FrameData::new(&gl)?;
        let targets = Targets::new(&gl, main.size)?;
        let main = Surface { targets, window };

        Ok(Self {
            gl,
            context,
            adapter_name,
            max_extent,

            surfaces: HashMap::from([(SurfaceId::MAIN, main)]),
            current: SurfaceId::MAIN,

            textures: TextureSlots::default(),
            programs,
            data,
        })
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
            targets: Targets::new(&self.gl, target.size)?,
            window: WindowSurface::of(&target.window)?,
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
            surface.resize(&self.gl, size)?;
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

        self.data.upload(&self.gl, frame, size);

        let painter = FramePainter {
            gl: &self.gl,
            programs: &self.programs,
            textures: &self.textures,
            targets: &surface.targets,
            data: &self.data,
            size,
        };

        painter.paint(frame);
        surface.present(&self.gl, &self.context, size, waits_for_display)?;

        Ok(FrameStatus::Presented)
    }

    fn max_texture_extent(&self) -> u32 {
        self.max_extent
    }

    fn create_texture(&mut self, image: &ImageData) -> Result<TextureId, GraphicsError> {
        let texture = textures::upload(&self.gl, image)?;
        Ok(self.textures.insert(texture))
    }

    fn update_texture(&mut self, id: TextureId, region: TexelRect, pixels: &[u8]) {
        if let Some(&texture) = self.textures.get(id) {
            textures::update(&self.gl, texture, region, pixels);
        }
    }

    fn destroy_texture(&mut self, id: TextureId) {
        if let Some(texture) = self.textures.remove(id) {
            // SAFETY: The context is current, and nothing knows the texture any more.
            unsafe { self.gl.delete_texture(texture) };
        }
    }

    #[cfg(test)]
    fn picture(&mut self, surface: SurfaceId) -> Result<Vec<[u8; 4]>, GraphicsError> {
        self.read_frame(surface)
    }
}

/// Straight alpha blending. The alpha of what is drawn into adds up, so a frame stays opaque.
fn blend_with_alpha(gl: &glow::Context) {
    // SAFETY: The context is current.
    unsafe {
        gl.blend_func_separate(
            glow::SRC_ALPHA,
            glow::ONE_MINUS_SRC_ALPHA,
            glow::ONE,
            glow::ONE_MINUS_SRC_ALPHA,
        );
    }
}
