//! Snow and rain behind the interface.
//!
//! The particles move on the CPU and are drawn with one instanced call. They are kept apart from the
//! widgets, so a window where only the weather moves does not have to build its interface again.

mod rain;
mod sky;
mod snow;

use std::time::{Duration, Instant};

use bytemuck::{Pod, Zeroable};

use crate::{Color, Vec2};

use self::rain::Rainfall;
use self::snow::Snowfall;

/// Weather that falls between the window's background and its contents.
///
/// ```
/// use pgui::prelude::*;
/// use pgui::{Weather, WeatherKind};
///
/// fn let_it_snow(ctx: &mut Context) {
///     ctx.style_mut().backdrop.weather = Some(Weather::new(WeatherKind::Snow).angle(20.0));
/// }
/// ```
///
/// It stands still while [`Motion`](crate::Motion) is turned off.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Weather {
    pub kind: WeatherKind,

    /// How fast it falls. 1 is a calm day.
    pub speed: f32,

    /// How far it leans from straight down, in degrees. Positive leans to the right.
    pub angle: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WeatherKind {
    Snow,
    Rain,
}

impl Weather {
    pub const fn new(kind: WeatherKind) -> Self {
        Self {
            kind,
            speed: 1.0,
            angle: 0.0,
        }
    }

    #[must_use]
    pub const fn speed(mut self, speed: f32) -> Self {
        self.speed = speed;
        self
    }

    #[must_use]
    pub const fn angle(mut self, degrees: f32) -> Self {
        self.angle = degrees;
        self
    }

    /// The sideways distance per distance fallen.
    fn lean(self) -> f32 {
        self.angle.to_radians().tan()
    }
}

/// One flake or streak, as the GPU reads it.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(crate) struct Particle {
    /// The middle, in logical pixels.
    pub center: [f32; 2],

    /// From the middle to the end that falls first.
    pub axis: [f32; 2],

    pub half_width: f32,

    /// How much of a flake is solid before it fades out, from 0 to 1.
    pub solid: f32,

    /// Packed like the colour of a vertex.
    pub color: u32,
}

/// The weather of a window while it falls.
#[derive(Debug, Default)]
pub(crate) struct WeatherField {
    sky: Option<Sky>,
    moved_at: Option<Instant>,
    particles: Vec<Particle>,
}

#[derive(Debug)]
enum Sky {
    Snow(Snowfall),
    Rain(Rainfall),
}

impl Sky {
    fn new(kind: WeatherKind) -> Self {
        match kind {
            WeatherKind::Snow => Self::Snow(Snowfall::default()),
            WeatherKind::Rain => Self::Rain(Rainfall::default()),
        }
    }

    fn kind(&self) -> WeatherKind {
        match self {
            Self::Snow(_) => WeatherKind::Snow,
            Self::Rain(_) => WeatherKind::Rain,
        }
    }
}

impl WeatherField {
    /// Moves everything on to `now`. `background` decides how the particles stand out from it.
    pub(crate) fn advance(
        &mut self,
        weather: Option<Weather>,
        size: Vec2,
        background: Color,
        now: Instant,
    ) {
        // A window that was hidden for a while goes on where it stopped.
        const MAX_STEP: Duration = Duration::from_millis(50);

        self.particles.clear();

        let Some(weather) = weather.filter(|_| size.x > 0.0 && size.y > 0.0) else {
            self.sky = None;
            self.moved_at = None;
            return;
        };

        let passed = self.moved_at.map_or(Duration::ZERO, |then| now - then);
        let step = passed.min(MAX_STEP).as_secs_f32();
        self.moved_at = Some(now);

        let sky = match self.sky.take() {
            Some(sky) if sky.kind() == weather.kind => sky,
            _ => Sky::new(weather.kind),
        };

        match self.sky.insert(sky) {
            Sky::Snow(snow) => {
                snow.advance(weather, size, step);
                snow.draw(size, background, &mut self.particles);
            }
            Sky::Rain(rain) => {
                rain.advance(weather, size, step);
                rain.draw(size, background, &mut self.particles);
            }
        }
    }

    /// What to draw, or nothing in clear weather.
    pub(crate) fn particles(&self) -> Option<(WeatherKind, &[Particle])> {
        let sky = self.sky.as_ref()?;
        Some((sky.kind(), &self.particles))
    }
}

/// Whether the weather needs darker colours to be seen against `background`.
fn is_bright(background: Color) -> bool {
    const LIGHT: f32 = 0.25;
    background.luminance() > LIGHT
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Vec2 = Vec2::new(680.0, 312.0);

    fn field_after(weather: Weather, frames: u32) -> WeatherField {
        let start = Instant::now();
        let mut field = WeatherField::default();

        for frame in 0..frames {
            let now = start + Duration::from_millis(16) * frame;
            field.advance(Some(weather), SIZE, Color::BLACK, now);
        }

        field
    }

    #[test]
    fn particles_keep_coming_for_as_long_as_it_falls() {
        for kind in [WeatherKind::Snow, WeatherKind::Rain] {
            let field = field_after(Weather::new(kind).angle(45.0).speed(2.0), 2000);
            let (_, particles) = field.particles().unwrap_or_else(|| panic!("no {kind:?}"));

            // Leaning this far, half of the rain is on its way in from the side.
            assert!(
                particles.len() > 40,
                "only {} left of the {kind:?}",
                particles.len()
            );
        }
    }

    #[test]
    fn everything_drawn_can_be_seen() {
        let field = field_after(Weather::new(WeatherKind::Rain), 200);
        let (_, particles) = field.particles().unwrap_or((WeatherKind::Rain, &[]));

        for particle in particles {
            let reach = particle.axis[0].abs().max(particle.axis[1].abs());
            let [x, y] = particle.center;

            assert!(x + reach >= 0.0 && x - reach <= SIZE.x);
            assert!(y + reach >= 0.0 && y - reach <= SIZE.y);
        }
    }

    #[test]
    fn clear_weather_leaves_nothing_behind() {
        let mut field = field_after(Weather::new(WeatherKind::Snow), 3);
        field.advance(None, SIZE, Color::BLACK, Instant::now());

        assert!(field.particles().is_none());
    }
}
