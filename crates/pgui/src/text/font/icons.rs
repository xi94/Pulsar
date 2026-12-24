//! Built-in icons, drawn into the glyph atlas at the exact size they are shown at.

use std::cell::RefCell;
use std::collections::HashMap;

use image::imageops::{self, FilterType};
use image::{GrayImage, Luma};

use super::atlas::GlyphAtlas;
use crate::error::Result;
use crate::graphics::draw_list::UvRect;
use crate::style::Icon;

/// An icon in the atlas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct IconGlyph {
    /// The edge length in physical pixels. It can be a pixel less than what was asked for.
    pub(crate) pixels: u32,
    pub(crate) uv: UvRect,
}

/// The icons drawn so far. The GPU would blend neighbouring pixels to shrink an icon, which blurs
/// lines as thin as theirs, so every size gets a copy of its own.
#[derive(Debug, Default)]
pub(super) struct IconGlyphs {
    generation: u64,

    /// By icon and the size that was asked for. An icon that cannot be read stays `None`.
    drawn: HashMap<(Icon, u32), Option<IconGlyph>>,
}

impl IconGlyphs {
    /// The icon at about `pixels` across, drawn on first use. Returns `None` when it cannot be
    /// read, and when the atlas is full until the next sync.
    pub(super) fn get(
        glyphs: &RefCell<Self>,
        atlas: &RefCell<GlyphAtlas>,
        icon: Icon,
        pixels: u32,
    ) -> Option<IconGlyph> {
        let mut glyphs = glyphs.borrow_mut();
        let mut atlas = atlas.borrow_mut();

        if glyphs.generation != atlas.generation() {
            glyphs.drawn.clear();
            glyphs.generation = atlas.generation();
        }

        if let Some(glyph) = glyphs.drawn.get(&(icon, pixels)) {
            return *glyph;
        }

        let mask = match sharpest_mask(icon, pixels) {
            Ok(mask) => mask,
            Err(error) => {
                tracing::error!(
                    icon = icon.name(),
                    error = &error as &dyn std::error::Error,
                    "could not read a built-in icon"
                );

                glyphs.drawn.insert((icon, pixels), None);
                return None;
            }
        };

        let edge = mask.width();
        let slot = atlas.allocate(edge, edge)?;
        atlas.write(slot, edge, edge, mask.as_raw());

        let glyph = IconGlyph {
            pixels: edge,
            uv: atlas.uv_of(slot, edge, edge),
        };

        glyphs.drawn.insert((icon, pixels), Some(glyph));
        Some(glyph)
    }
}

/// The icon at `pixels` or one less, whichever has the clearer lines.
///
/// A line in the middle of an even number of pixels covers half of two of them, while in an odd
/// number it fills one.
fn sharpest_mask(icon: Icon, pixels: u32) -> Result<GrayImage> {
    let drawing = image::load_from_memory(icon.png())?.into_luma_alpha8();
    let mask = GrayImage::from_fn(drawing.width(), drawing.height(), |x, y| {
        Luma([drawing.get_pixel(x, y).0[1]])
    });

    let resized = |edge: u32| imageops::resize(&mask, edge, edge, FilterType::CatmullRom);
    let wanted = resized(pixels.max(1));
    let smaller = resized(pixels.saturating_sub(1).max(1));

    if haze(&smaller) < haze(&wanted) {
        Ok(smaller)
    } else {
        Ok(wanted)
    }
}

/// The share of a mask that is neither clear nor solid, from 0 to 1.
fn haze(mask: &GrayImage) -> f32 {
    let mut covered = 0.0;
    let mut hazy = 0.0;

    for &alpha in mask.as_raw() {
        let alpha = f32::from(alpha) / 255.0;
        covered += alpha;
        hazy += alpha * (1.0 - alpha);
    }

    if covered > 0.0 { hazy / covered } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_icon_is_drawn_once_for_each_size() {
        let glyphs = RefCell::default();
        let atlas = RefCell::new(GlyphAtlas::new());
        let get = |pixels| IconGlyphs::get(&glyphs, &atlas, Icon::Add, pixels).expect("room");

        let small = get(14);
        let large = get(28);

        assert_eq!(get(14), small);
        assert_ne!(small.uv, large.uv);
        assert!((13..=14).contains(&small.pixels));
        assert!((27..=28).contains(&large.pixels));
    }

    #[test]
    fn the_lines_of_a_small_plus_fill_whole_pixels() {
        const SOLID: u8 = 230;

        let mask = sharpest_mask(Icon::Add, 14).expect("a built-in icon");
        let middle = mask.width() / 2;

        assert!(mask.get_pixel(middle, middle).0[0] > SOLID);
        assert_eq!(mask.width() % 2, 1);
    }
}
