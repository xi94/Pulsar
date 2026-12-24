//! The texture every glyph is rasterised into, packed in shelves.

use crate::error::Result;
use crate::graphics::draw_list::UvRect;
use crate::graphics::texture::{ImageData, TexelRect, Texture, TextureHost};

/// Edge length the atlas starts at, in texels.
const INITIAL_SIZE: u32 = 1024;

/// The atlas never grows past this. 4096² is supported by every GPU.
const MAX_SIZE: u32 = 4096;

/// Empty texels kept around each glyph so bilinear filtering never bleeds a neighbour in.
const PADDING: u32 = 1;

/// A horizontal strip of the atlas holding glyphs up to its height.
#[derive(Debug, Clone, Copy)]
struct Shelf {
    y: u32,
    height: u32,
    next_x: u32,
}

/// The place of a glyph in the atlas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AtlasSlot {
    pub(crate) x: u32,
    pub(crate) y: u32,
}

/// A CPU copy of the glyph texture, uploaded to the GPU in dirty rectangles.
///
/// Glyphs are rasterised on demand while a frame is being drawn, which cannot reach the GPU. They
/// land in the CPU copy and are uploaded by [`GlyphAtlas::sync`] before the frame is rendered. When
/// the atlas runs out of room it remembers that, and the next sync replaces it with one twice the
/// size. Every font then re-rasterises its glyphs into the new atlas, which
/// [`GlyphAtlas::generation`] signals.
#[derive(Debug)]
pub(crate) struct GlyphAtlas {
    size: u32,

    /// The coverage of every texel. The colour comes from the text that is drawn.
    coverage: Vec<u8>,

    shelves: Vec<Shelf>,
    dirty: Option<TexelRect>,
    texture: Option<Texture>,
    overflowed: bool,
    generation: u64,
}

impl GlyphAtlas {
    pub(crate) fn new() -> Self {
        Self::with_size(INITIAL_SIZE, 0)
    }

    fn with_size(size: u32, generation: u64) -> Self {
        Self {
            size,
            coverage: vec![0; size as usize * size as usize],
            shelves: Vec::new(),
            dirty: None,
            texture: None,
            overflowed: false,
            generation,
        }
    }

    /// The texture coordinates of `width` × `height` texels in `slot`.
    pub(crate) fn uv_of(&self, slot: AtlasSlot, width: u32, height: u32) -> UvRect {
        let size = self.size as f32;

        UvRect {
            u0: slot.x as f32 / size,
            v0: slot.y as f32 / size,
            u1: (slot.x + width) as f32 / size,
            v1: (slot.y + height) as f32 / size,
        }
    }

    /// Bumped whenever the atlas is replaced, invalidating every cached glyph position.
    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    /// The GPU texture, once [`GlyphAtlas::sync`] has created it.
    pub(crate) fn texture(&self) -> Option<Texture> {
        self.texture
    }

    /// Whether a glyph did not fit and the atlas must grow at the next sync.
    pub(crate) fn has_overflowed(&self) -> bool {
        self.overflowed
    }

    /// Finds room for a `width` × `height` glyph, or records an overflow and returns `None`.
    pub(crate) fn allocate(&mut self, width: u32, height: u32) -> Option<AtlasSlot> {
        let padded_width = width + PADDING;
        let padded_height = height + PADDING;

        let fits = |shelf: &Shelf, size: u32| {
            shelf.height >= padded_height && shelf.next_x + padded_width <= size
        };

        // The tightest shelf that fits keeps tall shelves free for tall glyphs.
        let best = self
            .shelves
            .iter_mut()
            .filter(|shelf| fits(shelf, self.size))
            .min_by_key(|shelf| shelf.height);

        if let Some(shelf) = best {
            let slot = AtlasSlot {
                x: shelf.next_x,
                y: shelf.y,
            };

            shelf.next_x += padded_width;
            return Some(slot);
        }

        let next_y = self
            .shelves
            .last()
            .map_or(PADDING, |shelf| shelf.y + shelf.height);

        if next_y + padded_height > self.size || PADDING + padded_width > self.size {
            self.overflowed = true;
            return None;
        }

        self.shelves.push(Shelf {
            y: next_y,
            height: padded_height,
            next_x: PADDING + padded_width,
        });

        Some(AtlasSlot {
            x: PADDING,
            y: next_y,
        })
    }

    /// Copies a coverage mask into `slot`.
    pub(crate) fn write(&mut self, slot: AtlasSlot, width: u32, height: u32, coverage: &[u8]) {
        debug_assert_eq!(
            coverage.len(),
            width as usize * height as usize,
            "coverage must match the glyph size"
        );

        // An outline without any area has nothing to copy.
        if coverage.is_empty() {
            return;
        }

        let region = TexelRect {
            x: slot.x,
            y: slot.y,
            width,
            height,
        };

        for (row, source) in coverage.chunks_exact(width as usize).enumerate() {
            let start = self.texel(region.x, region.y + row as u32);
            self.coverage[start..start + source.len()].copy_from_slice(source);
        }

        self.dirty = Some(self.dirty.map_or(region, |dirty| dirty.union(region)));
    }

    /// The index of the texel at `x` and `y` in the CPU copy.
    fn texel(&self, x: u32, y: u32) -> usize {
        y as usize * self.size as usize + x as usize
    }

    fn all(&self) -> TexelRect {
        TexelRect {
            x: 0,
            y: 0,
            width: self.size,
            height: self.size,
        }
    }

    /// The texels in `region` the way the GPU wants them: white, with the coverage as their alpha.
    fn white_texels(&self, region: TexelRect) -> Vec<u8> {
        (region.y..region.y + region.height)
            .flat_map(|y| {
                let start = self.texel(region.x, y);
                &self.coverage[start..start + region.width as usize]
            })
            .flat_map(|&alpha| [255, 255, 255, alpha])
            .collect()
    }

    /// Creates or grows the GPU texture as needed and uploads everything written since the last
    /// sync.
    ///
    /// # Errors
    ///
    /// Fails when the renderer cannot create the atlas texture.
    pub(crate) fn sync(&mut self, host: &mut dyn TextureHost) -> Result<()> {
        if self.overflowed && self.size < MAX_SIZE {
            tracing::debug!(size = self.size, "the glyph atlas is full, so it grows");

            if let Some(texture) = self.texture.take() {
                host.destroy_texture(texture.id);
            }

            *self = Self::with_size(self.size * 2, self.generation + 1);
        } else if self.overflowed {
            tracing::warn!("the glyph atlas is full at its largest size, so it starts over");

            self.shelves.clear();
            self.coverage.fill(0);
            self.overflowed = false;
            self.generation += 1;
            self.dirty = Some(self.all());
        }

        let Some(texture) = self.texture else {
            // No smaller copies here, since the atlas is written to again and drawn at its own
            // size.
            let image = ImageData::new(self.size, self.size, self.white_texels(self.all()));
            self.texture = Some(host.create_texture(&image)?);
            self.dirty = None;
            return Ok(());
        };

        if let Some(region) = self.dirty.take() {
            host.update_texture(texture.id, region, &self.white_texels(region));
        }

        Ok(())
    }

    /// Forgets the GPU texture without freeing it, for when the device that owned it is gone.
    pub(crate) fn forget_texture(&mut self) {
        self.texture = None;
    }

    /// Frees the GPU texture.
    pub(crate) fn release(&mut self, host: &mut dyn TextureHost) {
        if let Some(texture) = self.texture.take() {
            host.destroy_texture(texture.id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glyphs_pack_into_shelves_without_overlapping() {
        let mut atlas = GlyphAtlas::with_size(64, 0);

        let a = atlas.allocate(10, 10).expect("room for the first glyph");
        let b = atlas.allocate(10, 10).expect("room on the same shelf");
        let c = atlas.allocate(10, 20).expect("room on a new shelf");

        assert_eq!(a.y, b.y);
        assert!(b.x >= a.x + 10);
        assert!(c.y >= a.y + 10);
    }

    #[test]
    fn running_out_of_room_records_an_overflow() {
        let mut atlas = GlyphAtlas::with_size(16, 0);

        assert!(atlas.allocate(20, 4).is_none());
        assert!(atlas.has_overflowed());
    }

    #[test]
    fn writes_mark_the_written_area_dirty() {
        let mut atlas = GlyphAtlas::with_size(16, 0);
        let slot = atlas.allocate(2, 2).expect("room for a tiny glyph");

        atlas.write(slot, 2, 2, &[10, 20, 30, 40]);

        assert_eq!(
            atlas.dirty,
            Some(TexelRect {
                x: slot.x,
                y: slot.y,
                width: 2,
                height: 2
            })
        );

        let written = TexelRect {
            x: slot.x,
            y: slot.y,
            width: 1,
            height: 2,
        };

        assert_eq!(
            atlas.white_texels(written),
            [255, 255, 255, 10, 255, 255, 255, 30]
        );
    }
}
