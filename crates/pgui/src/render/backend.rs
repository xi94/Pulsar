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

/// The command that the weather goes on top of, if there is any background to fall in front of.
///
/// The window's background is always drawn first. What covers its pattern comes right after it, and
/// later commands with the same shader are only samples of patterns.
pub(crate) fn below_weather(commands: &[DrawCommand]) -> Option<usize> {
    let is_background = |command: &DrawCommand| command.shader == ShaderKind::Backdrop;
    let covers_pattern =
        |command: &&DrawCommand| is_background(command) && command.rounded_box.pattern_shown <= 0.0;

    let (first, rest) = commands.split_first()?;
    is_background(first).then(|| rest.iter().take_while(covers_pattern).count())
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
    use crate::graphics::{DrawList, Gradient};
    use crate::{Color, CornerRadii, Rect, Vec2};

    #[test]
    fn weather_falls_in_front_of_what_covers_the_pattern() {
        let area = Rect::new(0.0, 0.0, 100.0, 100.0);
        let corners = CornerRadii::default();
        let color = Gradient::flat(Color::BLACK);

        let mut list = DrawList::default();
        assert_eq!(below_weather(list.commands()), None);

        list.add_backdrop(area, color, 1.0);
        list.finish();
        assert_eq!(below_weather(list.commands()), Some(0));

        list.add_plain_backdrop(area, corners, color, Vec2::ZERO, 1.0);
        list.finish();
        assert_eq!(below_weather(list.commands()), Some(1));

        // A preview of the background is a part of the page.
        list.add_backdrop_miniature(area, corners, Color::BLACK, 0.5, 1.0);
        list.finish();
        assert_eq!(below_weather(list.commands()), Some(1));
    }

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
