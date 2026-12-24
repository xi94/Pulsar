//! Snow and rain behind the interface.
//!
//! The particles move on the CPU and are drawn with one instanced call. They are kept apart from
//! the widgets, so a window where only the weather moves does not have to build its interface
//! again.

mod rain;
mod sky;
mod snow;

use std::time::{Duration, Instant};

use bytemuck::{Pod, Zeroable};

use crate::{Color, Rect, Vec2};

use self::rain::Rainfall;
use self::snow::Snowfall;

/// Weather that falls between the window's background and its contents.
///
/// ```
/// use pgui::prelude::*;
/// use pgui::{Weather, WeatherKind};
///
/// fn let_it_snow(ctx: &mut Context) {
///     let blizzard = Weather::new(WeatherKind::Snow).amount(2.5).gusts(1.0);
///     ctx.style_mut().backdrop.weather = Some(blizzard.angle(20.0));
/// }
/// ```
///
/// It stands still while [`Motion`](crate::Motion) is turned off.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Weather {
    /// The kind of weather.
    pub kind: WeatherKind,

    /// The falling speed. 1 is a calm day.
    pub speed: f32,

    /// The angle from straight down, in degrees. Positive leans to the right.
    pub angle: f32,

    /// The amount of weather. 1 is the usual amount.
    pub amount: f32,

    /// The size of the flakes or drops. 1 is the usual size.
    pub size: f32,

    /// The strength of the gusts, from 0 for not at all to 1.
    pub gusts: f32,
}

/// A kind of weather.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WeatherKind {
    /// Flakes that sway on their way down.
    Snow,

    /// Thin, fast streaks.
    Rain,
}

impl Weather {
    /// An ordinary day of this weather.
    pub const fn new(kind: WeatherKind) -> Self {
        Self {
            kind,
            speed: 1.0,
            angle: 0.0,
            amount: 1.0,
            size: 1.0,
            gusts: 0.5,
        }
    }

    /// Sets how fast it falls. 1 is a calm day.
    #[must_use]
    pub const fn speed(mut self, speed: f32) -> Self {
        self.speed = speed;
        self
    }

    /// Sets how far it leans from straight down, in degrees. Positive leans to the right.
    #[must_use]
    pub const fn angle(mut self, degrees: f32) -> Self {
        self.angle = degrees;
        self
    }

    /// Sets how much of it falls. 1 is the usual amount.
    #[must_use]
    pub const fn amount(mut self, amount: f32) -> Self {
        self.amount = amount;
        self
    }

    /// Sets how large the flakes or drops are. 1 is the usual size.
    #[must_use]
    pub const fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// Sets how much the wind changes, from 0 for not at all to 1.
    #[must_use]
    pub const fn gusts(mut self, strength: f32) -> Self {
        self.gusts = strength;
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

    /// The solid share of a flake, from 0 to 1, and an angle that makes each one uneven in its own
    /// way. Streaks do not use it.
    pub shape: [f32; 2],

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

    /// The particles to draw, or `None` in clear weather.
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

/// The square around `center` that reaches this far in every direction.
fn around(center: Vec2, reach: f32) -> Rect {
    Rect::new(center.x - reach, center.y - reach, reach * 2.0, reach * 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Vec2 = Vec2::new(680.0, 312.0);

    const KINDS: [WeatherKind; 2] = [WeatherKind::Snow, WeatherKind::Rain];

    fn count(field: &WeatherField) -> usize {
        field
            .particles()
            .map_or(0, |(_, particles)| particles.len())
    }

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
        // Leaning this far, half of the rain is on its way in from the side.
        for (kind, least) in [(WeatherKind::Snow, 200), (WeatherKind::Rain, 80)] {
            let weather = Weather::new(kind).angle(45.0).speed(2.0).gusts(1.0);
            let count = count(&field_after(weather, 2000));

            assert!(count > least, "only {count} left of the {kind:?}");
        }
    }

    #[test]
    fn everything_drawn_can_be_seen() {
        for kind in KINDS {
            let field = field_after(Weather::new(kind), 200);
            let (_, particles) = field.particles().expect("weather");

            for particle in particles {
                let [x, y] = particle.center;
                let [across, down] = particle.axis;
                let reach = across.hypot(down);

                assert!(x + reach >= 0.0 && x - reach <= SIZE.x);
                assert!(y + reach >= 0.0 && y - reach <= SIZE.y);
            }
        }
    }

    #[test]
    fn a_changed_amount_shows_at_once() {
        for kind in KINDS {
            let start = Instant::now();
            let mut field = WeatherField::default();

            let mut counts = [1.0, 3.0, 0.25].map(|amount| {
                let weather = Weather::new(kind).amount(amount);
                field.advance(Some(weather), SIZE, Color::BLACK, start);
                count(&field)
            });

            let [usual, more, less] = counts;
            assert!(less < usual && usual < more, "{kind:?}: {counts:?}");

            counts.sort_unstable();
            assert!(counts[0] > 0, "{kind:?}");
        }
    }

    #[test]
    fn rain_falls_straight_without_wind() {
        let field = field_after(Weather::new(WeatherKind::Rain).gusts(0.0), 300);
        let (_, particles) = field.particles().expect("weather");

        assert!(particles.iter().all(|streak| streak.axis[0] == 0.0));
    }

    #[test]
    fn clear_weather_leaves_nothing_behind() {
        let mut field = field_after(Weather::new(WeatherKind::Snow), 3);
        field.advance(None, SIZE, Color::BLACK, Instant::now());

        assert!(field.particles().is_none());
    }
}
