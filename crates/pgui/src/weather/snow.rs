//! Soft flakes that sway on their way down.

use std::f32::consts::TAU;

use super::sky::{Falling, LAYERS, Layers, Random, wrapped};
use super::{Particle, Weather, is_bright};
use crate::color::to_alpha;
use crate::{Color, Rect, Vec2};

/// The ranges that the flakes of a layer are picked from.
struct LayerLook {
    radius: [f32; 2],

    /// In pixels per second, like `sway`.
    fall_speed: [f32; 2],
    sway: [f32; 2],

    /// How quickly a flake sways, in radians per second.
    frequency: [f32; 2],
    opacity: [f32; 2],

    /// How much of a flake is solid. The closest ones are out of focus.
    solid: f32,
}

const LOOKS: [LayerLook; LAYERS] = [
    LayerLook {
        radius: [0.7, 1.15],
        fall_speed: [17.0, 27.0],
        sway: [3.0, 8.0],
        frequency: [0.4, 1.0],
        opacity: [0.3, 0.48],
        solid: 0.35,
    },
    LayerLook {
        radius: [1.3, 2.3],
        fall_speed: [26.0, 38.0],
        sway: [5.0, 12.0],
        frequency: [0.35, 0.9],
        opacity: [0.6, 0.85],
        solid: 0.35,
    },
    LayerLook {
        radius: [3.6, 5.6],
        fall_speed: [44.0, 58.0],
        sway: [8.0, 16.0],
        frequency: [0.3, 0.7],
        opacity: [0.3, 0.45],
        solid: 0.0,
    },
];

#[derive(Debug, Clone, Copy)]
struct Flake {
    position: Vec2,
    radius: f32,
    fall_speed: f32,
    sway: f32,
    frequency: f32,
    phase: f32,
    wobble_phase: f32,
    opacity: f32,
}

impl Falling for Flake {
    const DENSITY: [f32; LAYERS] = [150.0, 80.0, 10.0];

    fn spawn(layer: usize, region: Rect, random: &mut Random) -> Self {
        let look = &LOOKS[layer];

        Self {
            position: random.point_in(region),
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
    /// How fast the flake moves at `time`, in pixels per second.
    fn velocity(&self, time: f32, speed: f32, lean: f32) -> Vec2 {
        const FLUTTER: f32 = 0.18;
        const FLUTTER_RATIO: f32 = 1.7;
        const TUMBLE: f32 = 0.45;
        const TUMBLE_RATIO: f32 = 2.3;

        let turn = time * self.frequency;
        let flutter = 1.0 + FLUTTER * (turn * FLUTTER_RATIO + self.wobble_phase).sin();
        let tumble =
            (turn + self.phase).cos() + TUMBLE * (turn * TUMBLE_RATIO + self.wobble_phase).sin();

        let fall = self.fall_speed * speed * flutter;

        Vec2::new(fall * lean + tumble * self.sway, fall)
    }
}

#[derive(Debug, Default)]
pub(super) struct Snowfall {
    flakes: Layers<Flake>,
    time: f32,
}

impl Snowfall {
    pub(super) fn advance(&mut self, weather: Weather, size: Vec2, step: f32) {
        const SIDE_ROOM: f32 = 20.0;
        const ROOM_BELOW: f32 = 8.0;
        const SPAWN_HEIGHT: f32 = 60.0;

        self.flakes.grow_to(size);
        self.time += step;

        let lean = weather.lean();
        let Vec2 {
            x: width,
            y: height,
        } = self.flakes.size;
        let above = Rect::new(0.0, -SPAWN_HEIGHT, width, SPAWN_HEIGHT);

        for (index, layer) in self.flakes.by_depth.iter_mut().enumerate() {
            for flake in layer {
                flake.position += flake.velocity(self.time, weather.speed, lean) * step;
                flake.position.x = wrapped(flake.position.x, -SIDE_ROOM, width + SIDE_ROOM);

                if flake.position.y - flake.radius > height + ROOM_BELOW {
                    *flake = Flake::spawn(index, above, &mut self.flakes.random);
                }
            }
        }
    }

    pub(super) fn draw(&self, size: Vec2, background: Color, particles: &mut Vec<Particle>) {
        const ON_DARK: Color = Color::rgb(255, 255, 255);
        const ON_LIGHT: Color = Color::rgb(150, 164, 188);

        let color = if is_bright(background) {
            ON_LIGHT
        } else {
            ON_DARK
        };

        let window = Rect::new(0.0, 0.0, size.x, size.y);

        for (layer, look) in self.flakes.by_depth.iter().zip(&LOOKS) {
            for flake in layer {
                let Vec2 { x, y } = flake.position;
                let side = flake.radius * 2.0;
                let area = Rect::new(x - flake.radius, y - flake.radius, side, side);
                if !area.overlaps(window) {
                    continue;
                }

                particles.push(Particle {
                    center: [x, y],
                    axis: [0.0, flake.radius],
                    half_width: flake.radius,
                    solid: look.solid,
                    color: color.with_alpha(to_alpha(flake.opacity)).to_packed(),
                });
            }
        }
    }
}
