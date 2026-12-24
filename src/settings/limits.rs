//! The limits of the numbers in the settings.

use std::ops::RangeInclusive;

use super::Settings;

/// The smallest window the layout works in, in logical pixels.
pub(crate) const MIN_WINDOW_SIZE: (u32, u32) = (640, 440);

/// The range of animation speeds, 1 being normal.
pub(crate) const ANIMATION_SPEED: RangeInclusive<f32> = 0.25..=3.0;

/// The range of corner roundness, 1 being normal.
pub(crate) const ROUNDNESS: RangeInclusive<f32> = 0.0..=1.5;

/// The range of pattern sizes, 1 being normal.
pub(crate) const PATTERN_SIZE: RangeInclusive<f32> = 0.5..=2.0;

/// The range of glass opacity. Text on anything clearer is hard to read.
pub(crate) const GLASS_TINT: RangeInclusive<f32> = 0.3..=1.0;

/// The range of the amount of snow or rain, 1 being normal.
pub(crate) const WEATHER_AMOUNT: RangeInclusive<f32> = 0.25..=3.0;

/// The range of the size of flakes and drops, 1 being normal.
pub(crate) const WEATHER_SIZE: RangeInclusive<f32> = 0.5..=2.0;

/// The range of falling speeds, 1 being normal.
pub(crate) const WEATHER_SPEED: RangeInclusive<f32> = 0.25..=2.0;

/// The range of falling angles, in degrees.
pub(crate) const WEATHER_ANGLE: RangeInclusive<f32> = -45.0..=45.0;

/// The sizes of the main text, in pixels.
pub(crate) const FONT_SIZE: RangeInclusive<f32> = 10.0..=24.0;

/// The sizes of the secondary text, in pixels.
pub(crate) const SECONDARY_FONT_SIZE: RangeInclusive<f32> = 8.0..=18.0;

/// Anything that goes from none to all.
pub(crate) const SHARE: RangeInclusive<f32> = 0.0..=1.0;

/// Below this a banner would look like it is missing.
pub(crate) const BANNER_STRENGTH: RangeInclusive<f32> = 0.1..=1.0;

/// As a share of the window's height, up to all of it.
pub(crate) const BANNER_HEIGHT: RangeInclusive<f32> = 0.25..=1.0;

impl Settings {
    /// Moves every number that is out of range into it. Someone may have edited the file.
    pub(super) fn move_into_range(&mut self) {
        for (value, range) in [
            (&mut self.roundness, ROUNDNESS),
            (&mut self.pattern_strength, SHARE),
            (&mut self.pattern_size, PATTERN_SIZE),
            (&mut self.light_strength, SHARE),
            (&mut self.grain_strength, SHARE),
            (&mut self.glass_blur, SHARE),
            (&mut self.glass_tint, GLASS_TINT),
            (&mut self.animation_speed, ANIMATION_SPEED),
            (&mut self.font_size, FONT_SIZE),
            (&mut self.secondary_font_size, SECONDARY_FONT_SIZE),
            (&mut self.caret_trail_strength, SHARE),
        ] {
            *value = value.clamp(*range.start(), *range.end());
        }

        for look in [&mut self.snow, &mut self.rain] {
            for (value, range) in [
                (&mut look.amount, WEATHER_AMOUNT),
                (&mut look.size, WEATHER_SIZE),
                (&mut look.speed, WEATHER_SPEED),
                (&mut look.angle, WEATHER_ANGLE),
                (&mut look.wind, SHARE),
            ] {
                *value = value.clamp(*range.start(), *range.end());
            }
        }

        let down = self.banner_positions.values_mut();
        for position in down.chain(self.banner_positions_across.values_mut()) {
            *position = position.clamp(*SHARE.start(), *SHARE.end());
        }

        for look in self.banner_looks.values_mut() {
            for (value, range) in [
                (&mut look.strength, BANNER_STRENGTH),
                (&mut look.height, BANNER_HEIGHT),
                (&mut look.fade_top, SHARE),
                (&mut look.fade_bottom, SHARE),
                (&mut look.fade_left, SHARE),
                (&mut look.fade_right, SHARE),
            ] {
                *value = value.clamp(*range.start(), *range.end());
            }
        }

        self.window_width = self.window_width.max(MIN_WINDOW_SIZE.0);
        self.window_height = self.window_height.max(MIN_WINDOW_SIZE.1);
    }
}

#[cfg(test)]
mod tests {
    use pgui::ThemeKind;

    use super::*;
    use crate::accounts::games::Game;
    use crate::settings::BannerLook;

    #[test]
    fn values_out_of_range_are_moved_into_it_and_unknown_ids_keep_the_default() {
        let settings = Settings::from_json(
            r#"{"glass_tint": 0.1, "font_pixel_size": 99, "theme": "from the future",
                "window_width": 10, "accent_color": [1, 2], "banner_positions": {"Valorant": 4},
                "banner_looks": {"Valorant": {"strength": 0, "height": 7}},
                "rain_look": {"amount": 1000, "size": 0}}"#
                .as_bytes(),
        )
        .expect("readable settings");

        assert_eq!(settings.glass_tint, 0.3);
        assert_eq!(settings.font_size, 24.0);
        assert_eq!(settings.theme, ThemeKind::Dark);
        assert_eq!(settings.window_width, 640);
        assert_eq!(settings.accent, Settings::default().accent);

        let position = settings.banner_position(Game::Valorant);
        assert_eq!(position.map(|position| position.down), Some(1.0));

        let look = settings.banner_look(Game::Valorant);
        assert_eq!(look.strength, *BANNER_STRENGTH.start());
        assert_eq!(look.height, 1.0);
        assert_eq!(look.fade_left, BannerLook::default().fade_left);

        assert_eq!(settings.rain.amount, *WEATHER_AMOUNT.end());
        assert_eq!(settings.rain.size, *WEATHER_SIZE.start());
    }
}
