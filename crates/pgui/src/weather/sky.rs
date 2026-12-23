//! What snow and rain have in common: layers of particles that fill the window evenly.

use crate::{Lerp, Rect, Vec2};

/// Particles fall in this many layers. The later ones are closer, larger and faster.
pub(super) const LAYERS: usize = 3;

/// Something that falls.
pub(super) trait Falling: Sized {
    /// How many of each layer a window of 680 × 312 pixels has.
    const DENSITY: [f32; LAYERS];

    /// A new one of `layer`, somewhere in `region`.
    fn spawn(layer: usize, region: Rect, random: &mut Random) -> Self;
}

#[derive(Debug)]
pub(super) struct Layers<P> {
    pub(super) by_depth: [Vec<P>; LAYERS],
    pub(super) random: Random,

    /// The largest size the window has had. Particles outside of a smaller one keep falling, so that
    /// they are there when it grows again.
    pub(super) size: Vec2,
}

impl<P> Default for Layers<P> {
    fn default() -> Self {
        Self {
            by_depth: Default::default(),
            random: Random::default(),
            size: Vec2::ZERO,
        }
    }
}

impl<P: Falling> Layers<P> {
    /// Fills the parts that a larger window uncovers. What already falls stays where it is.
    pub(super) fn grow_to(&mut self, size: Vec2) {
        if size.x > self.size.x {
            let added = Rect::new(self.size.x, 0.0, size.x - self.size.x, self.size.y);
            self.size.x = size.x;
            self.populate(added);
        }

        if size.y > self.size.y {
            let added = Rect::new(0.0, self.size.y, self.size.x, size.y - self.size.y);
            self.size.y = size.y;
            self.populate(added);
        }
    }

    fn populate(&mut self, region: Rect) {
        const REFERENCE_AREA: f32 = 680.0 * 312.0;

        let share = self.size.x * self.size.y / REFERENCE_AREA;

        for (index, layer) in self.by_depth.iter_mut().enumerate() {
            let wanted = (P::DENSITY[index] * share).round() as usize;

            while layer.len() < wanted {
                layer.push(P::spawn(index, region, &mut self.random));
            }
        }
    }
}

/// A small and fast source of numbers that look random.
#[derive(Debug)]
pub(super) struct Random(u32);

impl Default for Random {
    fn default() -> Self {
        Self(0x9E37_79B9)
    }
}

impl Random {
    /// The next number, from 0 up to but not including 1.
    pub(super) fn share(&mut self) -> f32 {
        const STEPS: f32 = 16_777_216.0;

        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;

        (self.0 >> 8) as f32 / STEPS
    }

    pub(super) fn between(&mut self, [low, high]: [f32; 2]) -> f32 {
        low.lerp(high, self.share())
    }

    pub(super) fn point_in(&mut self, region: Rect) -> Vec2 {
        Vec2::new(
            region.x + self.share() * region.w,
            region.y + self.share() * region.h,
        )
    }
}

/// Brings `x` back in on the other side once it leaves the range.
pub(super) fn wrapped(x: f32, left: f32, right: f32) -> f32 {
    if x < left {
        x + (right - left)
    } else if x > right {
        x - (right - left)
    } else {
        x
    }
}
