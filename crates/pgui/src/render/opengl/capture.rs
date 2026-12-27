//! Reads finished frames back, for tests that look at them.

use glow::HasContext;

use super::OpenGl;
use crate::error::GraphicsError;
use crate::render::backend::SurfaceId;
use crate::render::plan::{BlurImage, Scissor};

impl OpenGl {
    /// The last frame of a window, from the top left on.
    pub(super) fn read_frame(&mut self, surface: SurfaceId) -> Result<Vec<[u8; 4]>, GraphicsError> {
        self.draw_on(surface)?;

        let surface = self.surfaces.get(&surface).ok_or("the window is closed")?;
        let frame = surface.targets.image(BlurImage::Frame);
        let (width, height) = (frame.width as usize, frame.height as usize);

        let whole = Scissor {
            x: 0,
            y: 0,
            width: frame.width as u32,
            height: frame.height as u32,
        };

        surface
            .targets
            .resolve(&self.gl, Some(frame.framebuffer), whole);

        let mut pixels = vec![[0; 4]; width * height];

        // SAFETY: The context is current, and there is room for every pixel of the image.
        unsafe {
            self.gl
                .bind_framebuffer(glow::READ_FRAMEBUFFER, Some(frame.framebuffer));

            self.gl.read_pixels(
                0,
                0,
                frame.width,
                frame.height,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(bytemuck::cast_slice_mut(&mut pixels))),
            );
        }

        // The rows run bottom-up.
        Ok(pixels.chunks(width).rev().flatten().copied().collect())
    }
}
