//! A window as the driver sees it: the images that are shown and those drawn into.

use super::context::{GlContext, WindowSurface};
use super::targets::Targets;
use crate::error::GraphicsError;
use crate::render::plan::{FrameSize, Scissor};

/// A window and the images its frames are drawn through.
pub(super) struct Surface {
    pub(super) targets: Targets,
    pub(super) window: WindowSurface,
}

impl Surface {
    pub(super) fn resize(
        &mut self,
        gl: &glow::Context,
        size: FrameSize,
    ) -> Result<(), GraphicsError> {
        let targets = Targets::new(gl, size)?;
        std::mem::replace(&mut self.targets, targets).delete(gl);

        Ok(())
    }

    /// Shows what was drawn into the window's targets, which are of `size`.
    pub(super) fn present(
        &self,
        gl: &glow::Context,
        context: &GlContext,
        size: FrameSize,
        waits_for_display: bool,
    ) -> Result<(), GraphicsError> {
        self.targets.resolve(gl, None, Scissor::whole(size));
        context.set_waits_for_display(waits_for_display);

        Ok(self.window.present()?)
    }
}
