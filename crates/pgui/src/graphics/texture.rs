//! Texture handles and the interface the renderer implements to accept pixel uploads.
//!
//! Everything that builds geometry or rasterises glyphs works on the CPU and never talks to the
//! GPU. Where it needs a texture it goes through [`TextureHost`], which every renderer implements.
//! That keeps the dependency pointing one way: renderers know about draw lists, and draw lists know
//! nothing about renderers.

use std::fmt;

use crate::error::Result;

/// Identifies a texture owned by the renderer. Cheap to copy and compare.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TextureId(u32);

impl TextureId {
    /// Wraps a raw slot number. Only renderers should create ids.
    pub const fn from_raw(slot: u32) -> Self {
        Self(slot)
    }

    /// The raw slot number.
    pub const fn raw(self) -> u32 {
        self.0
    }
}

impl fmt::Debug for TextureId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "TextureId({})", self.0)
    }
}

/// A texture together with its pixel size, which layout code needs for aspect ratios.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Texture {
    /// The renderer's handle.
    pub id: TextureId,

    /// Width in pixels.
    pub width: u32,

    /// Height in pixels.
    pub height: u32,
}

impl Texture {
    /// Width divided by height, or 1 for a texture with no height.
    pub fn aspect(self) -> f32 {
        if self.height == 0 {
            1.0
        } else {
            self.width as f32 / self.height as f32
        }
    }
}

/// Tightly packed 8-bit RGBA pixels, not premultiplied, rows from top to bottom.
#[derive(Clone, PartialEq, Eq)]
pub struct ImageData {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) pixels: Vec<u8>,

    /// Copies of half the size, a quarter and so on, down to one pixel. Empty if not prepared.
    pub(crate) smaller: Vec<Vec<u8>>,
}

impl fmt::Debug for ImageData {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ImageData")
            .field("width", &self.width)
            .field("height", &self.height)
            .finish_non_exhaustive()
    }
}

impl ImageData {
    /// An image from `width * height * 4` bytes. Uploading one with the wrong number of bytes
    /// fails.
    pub fn new(width: u32, height: u32, pixels: Vec<u8>) -> Self {
        Self {
            width,
            height,
            pixels,
            smaller: Vec::new(),
        }
    }

    /// An image without anything on it.
    pub fn transparent(width: u32, height: u32) -> Self {
        Self::new(width, height, vec![0; width as usize * height as usize * 4])
    }

    /// Width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }
}

/// A rectangle of texels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TexelRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl TexelRect {
    /// The smallest rectangle covering both.
    pub fn union(self, other: Self) -> Self {
        let left = self.x.min(other.x);
        let top = self.y.min(other.y);
        let right = (self.x + self.width).max(other.x + other.width);
        let bottom = (self.y + self.height).max(other.y + other.height);

        Self {
            x: left,
            y: top,
            width: right - left,
            height: bottom - top,
        }
    }
}

/// An owner of GPU textures, implemented by the renderer.
pub trait TextureHost {
    /// Uploads `image` as a new texture.
    ///
    /// # Errors
    ///
    /// Fails when every slot is taken, the image is too large or its data does not match its size.
    fn create_texture(&mut self, image: &ImageData) -> Result<Texture>;

    /// Replaces the texels in `region` with `pixels`, which hold `region.width * region.height`
    /// RGBA texels.
    fn update_texture(&mut self, id: TextureId, region: TexelRect, pixels: &[u8]);

    /// Frees a texture. Its id may be handed out again.
    fn destroy_texture(&mut self, id: TextureId);
}
