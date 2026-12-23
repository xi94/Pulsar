//! Turns the settings about looks into pgui's style.

use pgui::prelude::*;
use pgui::{
    Backdrop, CaretShape, CaretStyle, FontSizes, GraphicsApi, Motion, Weather, WeatherKind,
};

use crate::settings::{self, DEFAULT_FONT, Palette, Pattern, Rgba, Settings, ThemePart};

/// What the settings call 1, as a multiple of the speed animations are designed for.
const NORMAL_ANIMATION_SPEED: f32 = 1.1;

/// The same for snow, which falls too gently otherwise.
const NORMAL_SNOW_SPEED: f32 = 1.5;

/// Applies the settings from this frame on. A changed theme fades in.
pub(crate) fn apply(settings: &Settings, ctx: &mut Context) {
    let style = style(settings);
    if *ctx.style() != style {
        *ctx.style_mut() = style;
    }

    let theme = theme(settings);
    if *ctx.chosen_theme() != theme {
        ctx.fade_to_theme(theme);
    }
}

pub(crate) fn style(settings: &Settings) -> Style {
    let strength = |enabled: bool, strength: f32| if enabled { strength } else { 0.0 };

    Style {
        accent: color(settings.accent),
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
            pattern: pattern(settings.pattern),
            intensity: settings.pattern_strength,
            light: strength(settings.light, settings.light_strength),
            grain: strength(settings.grain, settings.grain_strength),
            weather: weather(settings),
        },
        font: (settings.font != DEFAULT_FONT).then(|| settings.font.clone()),
        font_sizes: FontSizes {
            body: settings.font_size,
            secondary: settings.secondary_font_size,
        },
        caret: CaretStyle {
            shape: caret_shape(settings.caret_shape),
            blink: settings.caret_blink,
            trail: strength(settings.caret_trail, settings.caret_trail_strength),
            color: settings.caret_color.map(color),
        },
        ..Style::default()
    }
}

/// The glass of the library. It gets more solid as `look` gets stronger than usual, so that text on it
/// can be read over any image.
pub(crate) fn library_glass(usual: Glass, look: settings::BannerLook) -> Glass {
    const READABLE_TINT: f32 = 0.88;

    let usual_strength = settings::BannerLook::default().strength;
    let stronger = ((look.strength - usual_strength) / (1.0 - usual_strength)).clamp(0.0, 1.0);
    let more = (READABLE_TINT - usual.tint).max(0.0);

    Glass {
        tint: usual.tint + more * stronger,
        ..usual
    }
}

/// How the banner of a game shows behind the library.
pub(crate) fn banner(look: settings::BannerLook) -> ArtLook {
    ArtLook {
        strength: look.strength,
        fade_top: look.fade_top,
        fade_bottom: look.fade_bottom,
        fade_left: look.fade_left,
        fade_right: look.fade_right,
    }
}

pub(crate) fn color(Rgba([red, green, blue, alpha]): Rgba) -> Color {
    Color::rgba(red, green, blue, alpha)
}

pub(crate) fn rgba(color: Color) -> Rgba {
    Rgba([color.r, color.g, color.b, color.a])
}

pub(crate) fn graphics_api(api: settings::GraphicsApi) -> GraphicsApi {
    match api {
        settings::GraphicsApi::Native => GraphicsApi::Native,
        settings::GraphicsApi::OpenGl => GraphicsApi::OpenGl,
    }
}

// ---- Themes -------------------------------------------------------------------------------------

/// The theme in use, a built-in one or the user's own.
pub(crate) fn theme(settings: &Settings) -> Theme {
    match settings.custom_themes.current() {
        Some(custom) => palette_theme(custom.palette(is_light(settings))),
        None => theme_kind(settings.theme).into(),
    }
}

/// Whether Pulsar is in light mode.
pub(crate) fn is_light(settings: &Settings) -> bool {
    theme_kind(settings.theme).theme().is_light()
}

/// The theme with the colours the user chose. The others go with the chosen background and text, or
/// come from the base as they are.
pub(crate) fn palette_theme(palette: &Palette) -> Theme {
    let mut theme = Theme::from(theme_kind(palette.base));

    let window = palette.color(ThemePart::Window).map(color);
    let text = palette.color(ThemePart::Text).map(color);

    if window.is_some() || text.is_some() {
        let window = window.unwrap_or(theme.window);
        let text = text.unwrap_or_else(|| theme.contrasting_text(window));

        theme = theme.on_background(window, text);
    }

    for &part in ThemePart::ALL {
        if let Some(chosen) = palette.color(part) {
            theme = theme.with_color(theme_color(part), color(chosen));
        }
    }

    theme
}

/// Puts the user's theme at `index` of their list in use, with its accent.
pub(crate) fn use_custom_theme(settings: &mut Settings, index: usize, is_light: bool) {
    settings.custom_themes.used = Some(index);

    if let Some(custom) = settings.custom_themes.current() {
        let palette = custom.palette(is_light);

        settings.theme = palette.base;
        settings.accent = rgba(palette_theme(palette).default_accent);
    }
}

pub(crate) fn theme_color(part: ThemePart) -> ThemeColor {
    match part {
        ThemePart::Window => ThemeColor::Window,
        ThemePart::Panel => ThemeColor::Panel,
        ThemePart::Card => ThemeColor::Popup,
        ThemePart::Control => ThemeColor::Control,
        ThemePart::Field => ThemeColor::Field,
        ThemePart::Line => ThemeColor::Line,
        ThemePart::Accent => ThemeColor::Accent,
        ThemePart::Text => ThemeColor::Text,
        ThemePart::DimText => ThemeColor::DimText,
        ThemePart::FaintText => ThemeColor::FaintText,
        ThemePart::Success => ThemeColor::Success,
        ThemePart::Error => ThemeColor::Error,
    }
}

/// What a family of themes is called in Pulsar.
pub(crate) fn family_name(family: ThemeFamily) -> &'static str {
    match family {
        ThemeFamily::Classic => "Default",
        _ => family.label(),
    }
}

pub(crate) fn theme_kind(theme: settings::Theme) -> ThemeKind {
    use settings::Theme;

    match theme {
        Theme::Dark => ThemeKind::Dark,
        Theme::Light => ThemeKind::Light,
        Theme::Forest => ThemeKind::Forest,
        Theme::ForestLight => ThemeKind::ForestLight,
        Theme::Ocean => ThemeKind::Ocean,
        Theme::OceanLight => ThemeKind::OceanLight,
        Theme::Pink => ThemeKind::Pink,
        Theme::Blossom => ThemeKind::Blossom,
        Theme::Gruvbox => ThemeKind::Gruvbox,
        Theme::GruvboxLight => ThemeKind::GruvboxLight,
        Theme::CatppuccinMocha => ThemeKind::CatppuccinMocha,
        Theme::CatppuccinLatte => ThemeKind::CatppuccinLatte,
        Theme::Nord => ThemeKind::Nord,
        Theme::NordLight => ThemeKind::NordLight,
        Theme::Dracula => ThemeKind::Dracula,
        Theme::DraculaLight => ThemeKind::DraculaLight,
        Theme::TokyoNight => ThemeKind::TokyoNight,
        Theme::TokyoNightDay => ThemeKind::TokyoNightDay,
        Theme::RosePine => ThemeKind::RosePine,
        Theme::RosePineDawn => ThemeKind::RosePineDawn,
    }
}

/// The setting that stands for a theme.
pub(crate) fn saved_theme(kind: ThemeKind) -> settings::Theme {
    settings::Theme::ALL
        .iter()
        .copied()
        .find(|&saved| theme_kind(saved) == kind)
        .unwrap_or_default()
}

pub(crate) fn pattern(pattern: Pattern) -> BackgroundStyle {
    match pattern {
        Pattern::None => BackgroundStyle::None,
        Pattern::Dots => BackgroundStyle::Dots,
        Pattern::Grid => BackgroundStyle::Grid,
        Pattern::Lines => BackgroundStyle::Lines,
        Pattern::Polka => BackgroundStyle::Polka,
        Pattern::Topography => BackgroundStyle::Topography,
        Pattern::Starfield => BackgroundStyle::Starfield,
        Pattern::Scanlines => BackgroundStyle::Scanlines,
        Pattern::Crosshatch => BackgroundStyle::Crosshatch,
        Pattern::BarbedWire => BackgroundStyle::BarbedWire,
        Pattern::Waves => BackgroundStyle::Waves,
        Pattern::Checker => BackgroundStyle::Checker,
        Pattern::Triangles => BackgroundStyle::Triangles,
        Pattern::Herringbone => BackgroundStyle::Herringbone,
        Pattern::Scales => BackgroundStyle::Scales,
        Pattern::Bricks => BackgroundStyle::Bricks,
    }
}

fn weather(settings: &Settings) -> Option<Weather> {
    let (kind, speed, angle) = match settings.weather {
        settings::Weather::Off => return None,
        settings::Weather::Snow => (
            WeatherKind::Snow,
            settings.snow_speed * NORMAL_SNOW_SPEED,
            settings.snow_angle,
        ),
        settings::Weather::Rain => (WeatherKind::Rain, settings.rain_speed, settings.rain_angle),
    };

    Some(Weather::new(kind).speed(speed).angle(angle))
}

fn caret_shape(shape: settings::CaretShape) -> CaretShape {
    match shape {
        settings::CaretShape::Bar => CaretShape::Bar,
        settings::CaretShape::Block => CaretShape::Block,
        settings::CaretShape::Underline => CaretShape::Underline,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_strong_banner_makes_the_glass_more_solid() {
        let usual = Glass::default();
        let faint = library_glass(usual, settings::BannerLook::default());
        let full = library_glass(usual, settings::BannerLook::FULL_WINDOW);

        assert_eq!(faint, usual);
        assert!(full.tint > usual.tint);

        let solid = Glass { tint: 1.0, ..usual };
        assert_eq!(
            library_glass(solid, settings::BannerLook::FULL_WINDOW),
            solid
        );
    }

    #[test]
    fn a_custom_theme_has_its_own_colours_in_each_mode() {
        let red = Rgba([200, 20, 20, 255]);
        let mut custom = settings::CustomTheme {
            light: Palette::new(settings::Theme::NordLight),
            ..settings::CustomTheme::default()
        };

        custom.light.set_color(ThemePart::Card, Some(red));
        custom.light.set_color(ThemePart::Accent, Some(red));

        let mut settings = Settings::default();
        settings.custom_themes.list.push(custom);

        use_custom_theme(&mut settings, 0, true);
        assert!(is_light(&settings));
        assert_eq!(settings.accent, red);
        assert_eq!(theme(&settings).popup, color(red));
        assert_eq!(theme(&settings).text, ThemeKind::NordLight.theme().text);

        use_custom_theme(&mut settings, 0, false);
        assert!(!is_light(&settings));
        assert_eq!(theme(&settings), *ThemeKind::Dark.theme());
    }

    #[test]
    fn other_colours_go_with_a_chosen_background_until_they_are_chosen_too() {
        let wine = Rgba([48, 12, 20, 255]);
        let blue = Rgba([20, 20, 200, 255]);
        let mut palette = Palette::new(settings::Theme::Dark);

        palette.set_color(ThemePart::Window, Some(wine));
        palette.set_color(ThemePart::Control, Some(blue));
        let theme = palette_theme(&palette);

        assert_eq!(theme.window, color(wine));
        assert!(theme.surface.r > theme.surface.b);
        assert_eq!(theme.control, color(blue));
    }

    #[test]
    fn the_usual_speeds_are_the_quick_ones() {
        let mut settings = Settings::default();
        settings.weather = settings::Weather::Snow;

        assert_eq!(settings.animation_speed, 1.0);
        assert_eq!(style(&settings).motion.speed, NORMAL_ANIMATION_SPEED);
        assert_eq!(settings.snow_speed, 1.0);
        assert_eq!(
            weather(&settings),
            Some(
                Weather::new(WeatherKind::Snow)
                    .speed(NORMAL_SNOW_SPEED)
                    .angle(settings.snow_angle)
            )
        );
    }
}
