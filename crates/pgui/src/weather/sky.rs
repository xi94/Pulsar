//! The parts that every kind of weather shares: the wind, and layers of particles that fill the
//! window evenly.

use crate::{Lerp, Rect, Vec2};

/// Particles fall in this many layers. The later ones are closer, larger and faster.
pub(super) const LAYERS: usize = 4;

/// A falling particle.
pub(super) trait Falling: Sized {
    /// The number of particles per layer in a window of 680 × 312 pixels.
    const DENSITY: [f32; LAYERS];

    /// A new one of `layer`, somewhere in `region`.
    fn spawn(layer: usize, region: Rect, random: &mut Random) -> Self;
}

#[derive(Debug)]
pub(super) struct Layers<P> {
    pub(super) by_depth: [Vec<P>; LAYERS],
    pub(super) random: Random,

    /// The largest size the window has had. Particles outside of a smaller one keep falling, so
    /// that they are there when it grows again.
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
    /// Fills a window of `size` with `amount` times the usual number. What already falls stays
    /// where it is.
    pub(super) fn fill(&mut self, size: Vec2, amount: f32) {
        if size.x > self.size.x {
            let added = Rect::new(self.size.x, 0.0, size.x - self.size.x, self.size.y);
            self.size.x = size.x;
            self.populate(added, amount);
        }

        if size.y > self.size.y {
            let added = Rect::new(0.0, self.size.y, self.size.x, size.y - self.size.y);
            self.size.y = size.y;
            self.populate(added, amount);
        }

        // Another amount is the only thing that still makes a difference here.
        let everywhere = Rect::new(0.0, 0.0, self.size.x, self.size.y);
        self.populate(everywhere, amount);
        self.thin_out(amount);
    }

    fn populate(&mut self, region: Rect, amount: f32) {
        for index in 0..LAYERS {
            let wanted = self.wanted(index, amount);

            while self.by_depth[index].len() < wanted {
                let added = P::spawn(index, region, &mut self.random);
                self.by_depth[index].push(added);
            }
        }
    }

    fn thin_out(&mut self, amount: f32) {
        for index in 0..LAYERS {
            let wanted = self.wanted(index, amount);

            // The ones in a row are often close to each other, so they go in no order.
            while self.by_depth[index].len() > wanted {
                let picked = self.random.share() * self.by_depth[index].len() as f32;
                self.by_depth[index].swap_remove(picked as usize);
            }
        }
    }

    /// The number of particles a layer should have.
    fn wanted(&self, layer: usize, amount: f32) -> usize {
        const REFERENCE_AREA: f32 = 680.0 * 312.0;

        let share = self.size.x * self.size.y / REFERENCE_AREA;
        (P::DENSITY[layer] * share * amount).round() as usize
    }
}

/// Wind that comes and goes, and drifts across the window, so that neighbours move alike.
#[derive(Debug, Default)]
pub(super) struct Wind {
    time: f32,
    strength: f32,
}

impl Wind {
    pub(super) fn advance(&mut self, step: f32, strength: f32) {
        self.time += step;
        self.strength = strength;
    }

    /// The seconds that have passed.
    pub(super) fn time(&self) -> f32 {
        self.time
    }

    /// The strength of the wind at `place`, positive to the right. It stays between the
    /// weather's wind strength in either direction.
    pub(super) fn at(&self, place: Vec2) -> f32 {
        const BROAD_SHARE: f32 = 0.65;

        let broad_bend = (place.y * 0.003 + self.time * 0.21).sin() * 1.7;
        let broad = (place.x * 0.0045 - self.time * 0.55 + broad_bend).sin();
        let narrow = (place.x * 0.011 + place.y * 0.006 - self.time * 0.93 + 2.1).sin();

        narrow.lerp(broad, BROAD_SHARE) * self.strength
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
