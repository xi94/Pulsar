//! What the renderer needs from a graphics API, and what every implementation shares.

use crate::error::{GraphicsError, Result};
use crate::graphics::TextureId;
use crate::graphics::draw_list::{DrawCommand, ShaderKind};
use crate::graphics::texture::{ImageData, TexelRect};
use crate::platform::NativeHandle;
use crate::render::plan::FrameSize;
use crate::render::renderer::{Frame, FrameStatus};

/// Names a window that a renderer draws into.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct SurfaceId(pub(super) u32);

impl SurfaceId {
    /// The window that the renderer was started for.
    pub(crate) const MAIN: Self = Self(0);
}

/// A window to draw into.
#[derive(Debug, Clone)]
pub(crate) struct SurfaceTarget {
    pub window: NativeHandle,
    pub size: FrameSize,

    /// Whether what lies behind the window shows where nothing is drawn.
    pub is_transparent: bool,
}

/// One graphics API with a device that draws into every window of the application.
///
/// The first window has the id [`SurfaceId::MAIN`] and is there from the start. When resizing or
/// rendering fails, the backend is of no more use and has to be started again.
pub(crate) trait Backend {
    /// The name of the GPU, for diagnostics.
    fn adapter_name(&self) -> &str;

    /// Starts drawing into another window, which has everything that was uploaded so far.
    fn open_surface(
        &mut self,
        surface: SurfaceId,
        target: &SurfaceTarget,
    ) -> Result<(), GraphicsError>;

    /// Stops drawing into a window. Its window has to be alive until then.
    fn close_surface(&mut self, surface: SurfaceId);

    /// Adapts to a new size in physical pixels, which is never empty.
    fn resize(&mut self, surface: SurfaceId, size: FrameSize) -> Result<(), GraphicsError>;

    /// Draws and presents a frame of `size`, the size it was last told. Unless it
    /// `waits_for_display`, it returns without waiting for the frame to be shown.
    fn render(
        &mut self,
        surface: SurfaceId,
        frame: &Frame<'_>,
        size: FrameSize,
        waits_for_display: bool,
    ) -> Result<FrameStatus, GraphicsError>;

    /// Uploads an image whose pixels are known to match its size.
    fn create_texture(&mut self, image: &ImageData) -> Result<TextureId>;

    fn update_texture(&mut self, id: TextureId, region: TexelRect, pixels: &[u8]);

    fn destroy_texture(&mut self, id: TextureId);
}

/// Whether the weather goes on top of the command at `index`.
///
/// It falls between the window's background, which is always drawn first, and everything else. Later
/// commands with the same shader are only samples of patterns.
pub(crate) fn has_weather_on_top(index: usize, command: &DrawCommand) -> bool {
    index == 0 && command.shader == ShaderKind::Backdrop
}

/// The textures of a backend by their id. The slots of freed textures are used again.
#[derive(Debug)]
pub(crate) struct TextureSlots<T> {
    slots: Vec<Option<T>>,
    free: Vec<u32>,
}

impl<T> Default for TextureSlots<T> {
    fn default() -> Self {
        Self {
            slots: Vec::new(),
            free: Vec::new(),
        }
    }
}

impl<T> TextureSlots<T> {
    pub(crate) fn insert(&mut self, texture: T) -> TextureId {
        if let Some(slot) = self.free.pop() {
            self.slots[slot as usize] = Some(texture);
            return TextureId::from_raw(slot);
        }

        self.slots.push(Some(texture));
        TextureId::from_raw(self.slots.len() as u32 - 1)
    }

    pub(crate) fn get(&self, id: TextureId) -> Option<&T> {
        self.slots.get(id.raw() as usize)?.as_ref()
    }

    /// Takes the texture out. Its id may name another one after this.
    pub(crate) fn remove(&mut self, id: TextureId) -> Option<T> {
        let texture = self.slots.get_mut(id.raw() as usize)?.take()?;
        self.free.push(id.raw());

        Some(texture)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_are_used_again_once_freed() {
        let mut textures = TextureSlots::default();
        let first = textures.insert("first");
        let second = textures.insert("second");

        assert_eq!(textures.remove(first), Some("first"));
        assert_eq!(textures.get(first), None);
        assert_eq!(textures.remove(first), None);

        assert_eq!(textures.insert("third"), first);
        assert_eq!(textures.get(first), Some(&"third"));
        assert_eq!(textures.get(second), Some(&"second"));
    }
}
