//! Streaks that lean with the wind.

use super::sky::{Falling, LAYERS, Layers, Random, wrapped};
use super::{Particle, Weather, is_bright};
use crate::color::to_alpha;
use crate::{Color, Rect, Vec2};

struct LayerLook {
    /// In pixels per second.
    speed: [f32; 2],

    /// How long a drop leaves its streak, which makes faster ones longer.
    streak_seconds: f32,
    width: f32,
    opacity: [f32; 2],
}

const LOOKS: [LayerLook; LAYERS] = [
    LayerLook {
        speed: [520.0, 640.0],
        streak_seconds: 0.034,
        width: 2.0,
        opacity: [0.14, 0.22],
    },
    LayerLook {
        speed: [760.0, 900.0],
        streak_seconds: 0.038,
        width: 2.6,
        opacity: [0.22, 0.32],
    },
    LayerLook {
        speed: [1000.0, 1160.0],
        streak_seconds: 0.044,
        width: 3.2,
        opacity: [0.30, 0.42],
    },
];

#[derive(Debug, Clone, Copy)]
struct Drop {
    /// The lower end of the streak.
    position: Vec2,
    speed: f32,

    /// At normal speed.
    length: f32,
    opacity: f32,
}

impl Falling for Drop {
    const DENSITY: [f32; LAYERS] = [90.0, 44.0, 12.0];

    fn spawn(layer: usize, region: Rect, random: &mut Random) -> Self {
        const LENGTH_SPREAD: [f32; 2] = [0.85, 1.15];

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
    time: f32,
    speed: f32,

    /// The sideways distance per distance fallen, with the wind of the moment.
    slant: f32,
}

impl Rainfall {
    pub(super) fn advance(&mut self, weather: Weather, size: Vec2, step: f32) {
        const GUST: f32 = 0.05;
        const GUST_RATE: f32 = 0.11;
        const FLUTTER: f32 = 0.015;
        const FLUTTER_RATE: f32 = 0.37;
        const SPAWN_HEIGHT: f32 = 80.0;

        self.drops.grow_to(size);
        self.time += step;
        self.speed = weather.speed;

        let lean = weather.lean();
        let wind =
            (self.time * GUST_RATE).sin() * GUST + (self.time * FLUTTER_RATE).sin() * FLUTTER;

        self.slant = lean + wind;

        // Drops that lean start far enough out to reach every corner of the window.
        let Vec2 {
            x: width,
            y: height,
        } = self.drops.size;
        let drift = height * (lean.abs() + GUST + FLUTTER);
        let (left, right) = (-drift, width + drift);
        let above = Rect::new(left, -SPAWN_HEIGHT, right - left, SPAWN_HEIGHT);

        for (index, layer) in self.drops.by_depth.iter_mut().enumerate() {
            for drop in layer {
                let fall = drop.speed * self.speed * step;
                drop.position += Vec2::new(fall * self.slant, fall);
                drop.position.x = wrapped(drop.position.x, left, right);

                if drop.position.y - drop.length * self.speed > height {
                    *drop = Drop::spawn(index, above, &mut self.drops.random);
                }
            }
        }
    }

    pub(super) fn draw(&self, size: Vec2, background: Color, particles: &mut Vec<Particle>) {
        const ON_DARK: Color = Color::rgb(190, 208, 232);
        const ON_LIGHT: Color = Color::rgb(96, 116, 148);
        const BOOST_ON_LIGHT: f32 = 1.5;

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
                let half = drop.length * self.speed * 0.5;
                let middle = drop.position - direction * half;
                let reach = Rect::new(middle.x - half, middle.y - half, half * 2.0, half * 2.0);
                if !reach.overlaps(window) {
                    continue;
                }

                let axis = direction * half;
                particles.push(Particle {
                    center: [middle.x, middle.y],
                    axis: [axis.x, axis.y],
                    half_width: look.width * 0.5,
                    solid: 0.0,
                    color: color.with_alpha(to_alpha(drop.opacity * boost)).to_packed(),
                });
            }
        }
    }
}
