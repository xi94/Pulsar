//! Drawing on the CPU side: shapes become vertices and batched commands in a [`DrawList`], which
//! the renderer then puts on screen.

pub(crate) mod draw_list;
pub(crate) mod image;
pub(crate) mod moving;
pub(crate) mod texture;

pub use draw_list::{BackgroundStyle, DrawList, DrawSlot, Gradient, Lens, ShaderKind, UvRect};
#[cfg(test)]
pub(crate) use moving::MovingFrame;
pub use moving::MovingImage;

pub(crate) use texture::TextureHost;
pub use texture::{ImageData, Texture, TextureId};
