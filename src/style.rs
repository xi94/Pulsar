//! Turns the settings about looks into pgui's style.

use pgui::prelude::*;
use pgui::{Backdrop, CaretStyle, FontSizes, Motion, Weather, WeatherKind};

use crate::settings::{self, BannerLook, DEFAULT_FONT, Settings};

/// The speed that the settings call 1, as a multiple of the speed animations are designed for.
const NORMAL_ANIMATION_SPEED: f32 = 1.1;

/// The same for snow, which falls too gently otherwise.
const NORMAL_SNOW_SPEED: f32 = 1.5;

/// Applies the settings from this frame on. A changed theme fades in.
pub(crate) fn apply(settings: &Settings, ctx: &mut Context) {
    let mut style = of(settings);

    // Which page is open decides about this one, not the settings alone.
    style.backdrop.shown = ctx.style().backdrop.shown;

    if *ctx.style() != style {
        *ctx.style_mut() = style;
    }

    let theme = settings.current_theme();
    if *ctx.chosen_theme() != theme {
        ctx.fade_to_theme(theme);
    }
}

/// The style that the settings ask for.
pub(crate) fn of(settings: &Settings) -> Style {
    let strength = |enabled: bool, strength: f32| if enabled { strength } else { 0.0 };

    Style {
        accent: settings.accent.into(),
        corner_roundness: settings.roundness,
        glass: Glass {
            enabled: settings.glass,
            tint: settings.glass_tint,
            blur: settings.glass_blur,
        },
        motion: Motion {
            enabled: settings.animations,
            speed: settings.animation_speed * NORMAL_ANIMATION_SPEED,
        },
        backdrop: Backdrop {
            pattern: settings.pattern,
            intensity: settings.pattern_strength,
            size: settings.pattern_size,
            light: strength(settings.light, settings.light_strength),
            grain: strength(settings.grain, settings.grain_strength),
            weather: weather(settings),
            ..Backdrop::default()
        },
        font: (settings.font != DEFAULT_FONT).then(|| settings.font.clone()),
        font_sizes: FontSizes {
            body: settings.font_size,
            secondary: settings.secondary_font_size,
        },
        caret: CaretStyle {
            shape: settings.caret_shape,
            blink: settings.caret_blink,
            trail: strength(settings.caret_trail, settings.caret_trail_strength),
            color: settings.caret_color.map(Color::from),
        },
        ..Style::default()
    }
}

/// The glass of the library. It gets more solid as `look` gets stronger than usual, so that text on
/// it can be read over any image.
pub(crate) fn library_glass(usual: Glass, look: BannerLook) -> Glass {
    const READABLE_TINT: f32 = 0.88;

    let usual_strength = BannerLook::default().strength;
    let stronger = ((look.strength - usual_strength) / (1.0 - usual_strength)).clamp(0.0, 1.0);
    let more = (READABLE_TINT - usual.tint).max(0.0);

    Glass {
        tint: usual.tint + more * stronger,
        ..usual
    }
}

/// The look of a game's banner behind the library.
pub(crate) fn banner(look: BannerLook, settings: &Settings) -> ArtLook {
    let has_pattern = settings.pattern != BackgroundStyle::None;

    ArtLook {
        strength: look.strength,
        fade_top: look.fade_top,
        fade_bottom: look.fade_bottom,
        fade_left: look.fade_left,
        fade_right: look.fade_right,
        hides_pattern: has_pattern && !settings.pattern_over_banners,
    }
}

fn weather(settings: &Settings) -> Option<Weather> {
    let (kind, normal_speed) = match settings.weather {
        settings::Weather::Off => return None,
        settings::Weather::Snow => (WeatherKind::Snow, NORMAL_SNOW_SPEED),
        settings::Weather::Rain => (WeatherKind::Rain, 1.0),
    };

    let look = settings.weather_look(settings.weather)?;
    let weather = Weather::new(kind)
        .amount(look.amount)
        .size(look.size)
        .speed(look.speed * normal_speed)
        .angle(look.angle)
        .gusts(look.wind);

    Some(weather)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_strong_banner_makes_the_glass_more_solid() {
        let usual = Glass::default();
        let faint = library_glass(usual, BannerLook::default());
        let full = library_glass(usual, BannerLook::FULL_WINDOW);

        assert_eq!(faint, usual);
        assert!(full.tint > usual.tint);

        let solid = Glass { tint: 1.0, ..usual };
        assert_eq!(library_glass(solid, BannerLook::FULL_WINDOW), solid);
    }

    #[test]
    fn the_usual_speeds_are_the_quick_ones() {
        let mut settings = Settings::default();
        settings.weather = settings::Weather::Snow;

        assert_eq!(settings.animation_speed, 1.0);
        assert_eq!(of(&settings).motion.speed, NORMAL_ANIMATION_SPEED);
        assert_eq!(settings.snow.speed, 1.0);
        assert_eq!(
            weather(&settings),
            Some(
                Weather::new(WeatherKind::Snow)
                    .speed(NORMAL_SNOW_SPEED)
                    .angle(settings.snow.angle)
            )
        );
    }
}
