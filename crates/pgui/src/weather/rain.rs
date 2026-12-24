//! Streaks that lean with the wind.

use super::sky::{Falling, LAYERS, Layers, Random, Wind, wrapped};
use super::{Particle, Weather, around, is_bright};
use crate::color::to_alpha;
use crate::{Color, Rect, Vec2};

struct LayerLook {
    /// In pixels per second.
    speed: [f32; 2],

    /// The exposure of a drop's streak, which makes faster ones longer.
    streak_seconds: f32,
    width: f32,
    opacity: [f32; 2],
}

const LOOKS: [LayerLook; LAYERS] = [
    LayerLook {
        speed: [520.0, 640.0],
        streak_seconds: 0.026,
        width: 1.7,
        opacity: [0.10, 0.18],
    },
    LayerLook {
        speed: [740.0, 900.0],
        streak_seconds: 0.034,
        width: 1.9,
        opacity: [0.16, 0.27],
    },
    LayerLook {
        speed: [1000.0, 1200.0],
        streak_seconds: 0.044,
        width: 2.3,
        opacity: [0.24, 0.40],
    },
    LayerLook {
        speed: [1500.0, 1800.0],
        streak_seconds: 0.062,
        width: 5.0,
        opacity: [0.07, 0.13],
    },
];

/// The slant that a full gust adds to the rain, as sideways distance per distance fallen.
const GUST: f32 = 0.16;

#[derive(Debug, Clone, Copy)]
struct Drop {
    /// The lower end of the streak.
    position: Vec2,
    speed: f32,

    /// At normal speed and size.
    length: f32,
    opacity: f32,
}

impl Falling for Drop {
    const DENSITY: [f32; LAYERS] = [170.0, 80.0, 26.0, 3.5];

    fn spawn(layer: usize, region: Rect, random: &mut Random) -> Self {
        const LENGTH_SPREAD: [f32; 2] = [0.7, 1.3];

        let look = &LOOKS[layer];
        let position = random.point_in(region);
        let speed = random.between(look.speed);

        Self {
            position,
            speed,
            length: speed * look.streak_seconds * random.between(LENGTH_SPREAD),
            opacity: random.between(look.opacity),
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct Rainfall {
    drops: Layers<Drop>,
    wind: Wind,
    speed: f32,
    drop_size: f32,

    /// The sideways distance per distance fallen, with the wind of the moment.
    slant: f32,
}

impl Rainfall {
    pub(super) fn advance(&mut self, weather: Weather, size: Vec2, step: f32) {
        const SPAWN_HEIGHT: f32 = 160.0;

        self.drops.fill(size, weather.amount);
        self.wind.advance(step, weather.gusts);
        self.speed = weather.speed;
        self.drop_size = weather.size;

        // All of the rain turns together, or it would look like it came from everywhere.
        let lean = weather.lean();
        self.slant = lean + self.wind.at(Vec2::ZERO) * GUST;

        // Drops that lean start far enough out to reach every corner of the window.
        let Vec2 {
            x: width,
            y: height,
        } = self.drops.size;

        let drift = height * (lean.abs() + GUST);
        let (left, right) = (-drift, width + drift);
        let above = Rect::new(left, -SPAWN_HEIGHT, right - left, SPAWN_HEIGHT);

        for (index, layer) in self.drops.by_depth.iter_mut().enumerate() {
            for drop in layer {
                let fall = drop.speed * self.speed * step;

                drop.position += Vec2::new(fall * self.slant, fall);
                drop.position.x = wrapped(drop.position.x, left, right);

                if drop.position.y - drop.length * self.speed * self.drop_size > height {
                    *drop = Drop::spawn(index, above, &mut self.drops.random);
                }
            }
        }
    }

    pub(super) fn draw(&self, size: Vec2, background: Color, particles: &mut Vec<Particle>) {
        const ON_DARK: Color = Color::rgb(186, 206, 232);
        const ON_LIGHT: Color = Color::rgb(92, 112, 146);
        const BOOST_ON_LIGHT: f32 = 1.5;

        /// Rain comes in sheets: where the wind is strong, this much more of it shows.
        const SHEETS: f32 = 0.45;

        let (color, boost) = if is_bright(background) {
            (ON_LIGHT, BOOST_ON_LIGHT)
        } else {
            (ON_DARK, 1.0)
        };

        let window = Rect::new(0.0, 0.0, size.x, size.y);

        let angle = self.slant.atan();
        let direction = Vec2::new(angle.sin(), angle.cos());

        for (layer, look) in self.drops.by_depth.iter().zip(&LOOKS) {
            for drop in layer {
                let half = drop.length * self.speed * self.drop_size * 0.5;
                let middle = drop.position - direction * half;
                if !around(middle, half).overlaps(window) {
                    continue;
                }

                let sheet = 1.0 + SHEETS * self.wind.at(drop.position);
                let axis = direction * half;

                particles.push(Particle {
                    center: [middle.x, middle.y],
                    axis: [axis.x, axis.y],
                    half_width: look.width * self.drop_size * 0.5,
                    shape: [0.0; 2],
                    color: color
                        .with_alpha(to_alpha(drop.opacity * boost * sheet))
                        .to_packed(),
                });
            }
        }
    }
}
