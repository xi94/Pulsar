//! Soft flakes that drift with the wind and sway on their way down.

use std::f32::consts::TAU;

use super::sky::{Falling, LAYERS, Layers, Random, Wind, wrapped};
use super::{Particle, Weather, around, is_bright};
use crate::color::to_alpha;
use crate::{Color, Rect, Vec2};

/// The ranges that the flakes of a layer are picked from.
struct LayerLook {
    radius: [f32; 2],

    /// In pixels per second, like `sway` and `drift`.
    fall_speed: [f32; 2],
    sway: [f32; 2],

    /// How far a gust carries a flake along.
    drift: f32,

    /// How quickly a flake sways, in radians per second.
    frequency: [f32; 2],
    opacity: [f32; 2],

    /// How much of a flake is solid. Only the ones in focus have an edge at all.
    solid: f32,
}

const LOOKS: [LayerLook; LAYERS] = [
    LayerLook {
        radius: [0.8, 1.3],
        fall_speed: [13.0, 21.0],
        sway: [2.0, 5.0],
        drift: 9.0,
        frequency: [0.4, 1.0],
        opacity: [0.22, 0.42],
        solid: 0.0,
    },
    LayerLook {
        radius: [1.4, 2.2],
        fall_speed: [22.0, 32.0],
        sway: [4.0, 9.0],
        drift: 17.0,
        frequency: [0.35, 0.9],
        opacity: [0.4, 0.68],
        solid: 0.05,
    },
    LayerLook {
        radius: [2.5, 4.0],
        fall_speed: [34.0, 48.0],
        sway: [6.0, 13.0],
        drift: 29.0,
        frequency: [0.3, 0.8],
        opacity: [0.45, 0.72],
        solid: 0.15,
    },
    LayerLook {
        radius: [7.0, 13.0],
        fall_speed: [60.0, 84.0],
        sway: [9.0, 18.0],
        drift: 52.0,
        frequency: [0.25, 0.6],
        opacity: [0.07, 0.15],
        solid: 0.1,
    },
];

#[derive(Debug, Clone, Copy)]
struct Flake {
    position: Vec2,
    velocity: Vec2,
    radius: f32,
    fall_speed: f32,
    sway: f32,
    frequency: f32,
    phase: f32,
    wobble_phase: f32,
    opacity: f32,
}

impl Falling for Flake {
    const DENSITY: [f32; LAYERS] = [210.0, 95.0, 26.0, 5.0];

    fn spawn(layer: usize, region: Rect, random: &mut Random) -> Self {
        let look = &LOOKS[layer];

        Self {
            position: random.point_in(region),
            velocity: Vec2::ZERO,
            radius: random.between(look.radius),
            fall_speed: random.between(look.fall_speed),
            sway: random.between(look.sway),
            frequency: random.between(look.frequency),
            phase: random.share() * TAU,
            wobble_phase: random.share() * TAU,
            opacity: random.between(look.opacity),
        }
    }
}

impl Flake {
    /// How fast the flake moves, in pixels per second.
    fn velocity(&self, look: &LayerLook, wind: &Wind, speed: f32, lean: f32) -> Vec2 {
        const FLUTTER: f32 = 0.18;
        const FLUTTER_RATIO: f32 = 1.7;
        const TUMBLE: f32 = 0.45;
        const TUMBLE_RATIO: f32 = 2.3;

        /// A gust also holds flakes up for a moment, by this share of their speed.
        const LIFT: f32 = 0.3;

        let turn = wind.time() * self.frequency;
        let flutter = 1.0 + FLUTTER * (turn * FLUTTER_RATIO + self.wobble_phase).sin();
        let tumble =
            (turn + self.phase).cos() + TUMBLE * (turn * TUMBLE_RATIO + self.wobble_phase).sin();

        let gust = wind.at(self.position);
        let fall = self.fall_speed * speed * flutter * (1.0 - LIFT * gust.abs());
        let across = fall * lean + tumble * self.sway + gust * look.drift * speed;

        Vec2::new(across, fall)
    }
}

#[derive(Debug, Default)]
pub(super) struct Snowfall {
    flakes: Layers<Flake>,
    wind: Wind,
    flake_size: f32,
}

impl Snowfall {
    pub(super) fn advance(&mut self, weather: Weather, size: Vec2, step: f32) {
        const SIDE_ROOM: f32 = 40.0;
        const ROOM_BELOW: f32 = 8.0;
        const SPAWN_HEIGHT: f32 = 60.0;

        self.flakes.fill(size, weather.amount);
        self.wind.advance(step, weather.gusts);
        self.flake_size = weather.size;

        let lean = weather.lean();
        let Vec2 {
            x: width,
            y: height,
        } = self.flakes.size;

        for (index, layer) in self.flakes.by_depth.iter_mut().enumerate() {
            let look = &LOOKS[index];

            // The largest flakes have to be out of sight when they appear.
            let largest = look.radius[1] * weather.size;
            let above = Rect::new(0.0, -SPAWN_HEIGHT - largest, width, SPAWN_HEIGHT);

            for flake in layer {
                flake.velocity = flake.velocity(look, &self.wind, weather.speed, lean);
                flake.position += flake.velocity * step;
                flake.position.x = wrapped(flake.position.x, -SIDE_ROOM, width + SIDE_ROOM);

                if flake.position.y - largest > height + ROOM_BELOW {
                    *flake = Flake::spawn(index, above, &mut self.flakes.random);
                }
            }
        }
    }

    pub(super) fn draw(&self, size: Vec2, background: Color, particles: &mut Vec<Particle>) {
        const ON_DARK: Color = Color::rgb(238, 244, 255);
        const ON_LIGHT: Color = Color::rgb(140, 156, 184);

        /// How long the eye sees a flake at once, in seconds. It makes fast ones a little longer.
        const EXPOSURE: f32 = 0.022;

        let color = if is_bright(background) {
            ON_LIGHT
        } else {
            ON_DARK
        };

        let window = Rect::new(0.0, 0.0, size.x, size.y);

        for (layer, look) in self.flakes.by_depth.iter().zip(&LOOKS) {
            for flake in layer {
                let radius = flake.radius * self.flake_size;
                let streak = flake.velocity * (EXPOSURE * 0.5);
                let reach = radius + streak.length();

                if !around(flake.position, reach).overlaps(window) {
                    continue;
                }

                let direction = if streak.length() > 0.0 {
                    streak * (1.0 / streak.length())
                } else {
                    Vec2::new(0.0, 1.0)
                };

                let axis = direction * reach;
                particles.push(Particle {
                    center: [flake.position.x, flake.position.y],
                    axis: [axis.x, axis.y],
                    half_width: radius,
                    shape: [look.solid, flake.phase],
                    color: color.with_alpha(to_alpha(flake.opacity)).to_packed(),
                });
            }
        }
    }
}
