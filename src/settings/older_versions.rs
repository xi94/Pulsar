//! Bringing settings up to date that an older version of Pulsar wrote.

use pgui::{BackgroundStyle, Choice as _, GlassKind, ThemeKind};
use serde_json::{Map, Value};

use super::{CustomTheme, Rgba, Weather, WeatherLook};

/// The accents that used to come with the dark and the light default theme.
const FORMER_DARK_ACCENTS: [Rgba; 3] = [
    Rgba([203, 166, 247, 255]),
    Rgba([176, 178, 248, 255]),
    Rgba([0, 146, 255, 255]),
];

const FORMER_LIGHT_ACCENTS: [Rgba; 2] = [Rgba([88, 72, 212, 255]), Rgba([0, 146, 255, 255])];

/// Renames and converts what older versions wrote.
pub(super) fn migrate(values: &mut Map<String, Value>) {
    migrate_switches(values);
    migrate_weather(values);

    if let Some(pattern) = values.get_mut("background") {
        migrate_pattern(pattern);
    }

    if let Some(themes) = values.get_mut("custom_themes") {
        migrate_custom_themes(themes);
    }

    migrate_accent(values);
}

/// Some switches have another name now, or became one of several choices.
fn migrate_switches(values: &mut Map<String, Value>) {
    if let Some(close_to_tray) = values.remove("minimize_to_tray") {
        values.entry("close_to_tray").or_insert(close_to_tray);
    }

    if values.remove("rounded_corners_enabled") == Some(Value::Bool(false)) {
        values.insert("corner_roundness".to_owned(), Value::from(0.0));
    }

    if values.remove("snow") == Some(Value::Bool(true)) {
        values
            .entry("weather")
            .or_insert_with(|| Value::from(Weather::Snow.id()));
    }

    if values.remove("glass") == Some(Value::Bool(false)) {
        values
            .entry("glass_style")
            .or_insert_with(|| Value::from(GlassKind::Off.id()));
    }
}

/// Snow and rain used to have only a speed and a direction, each saved on its own.
fn migrate_weather(values: &mut Map<String, Value>) {
    for (name, usual) in [("snow", WeatherLook::SNOW), ("rain", WeatherLook::RAIN)] {
        let mut take = |what: &str| {
            let value = values.remove(&format!("{name}_{what}"))?;
            value.as_f64().map(|number| number as f32)
        };

        let (speed, angle) = (take("speed"), take("angle"));
        if speed.is_none() && angle.is_none() {
            continue;
        }

        values.entry(format!("{name}_look")).or_insert_with(|| {
            serde_json::json!({
                "speed": speed.unwrap_or(usual.speed),
                "angle": angle.unwrap_or(usual.angle),
            })
        });
    }
}

/// Patterns that are gone make way for the ones that took their place.
fn migrate_pattern(pattern: &mut Value) {
    let successor = match pattern.as_str() {
        Some("hexagons") => Some(BackgroundStyle::BarbedWire),
        Some("plus") => Some(BackgroundStyle::Checker),
        Some("diamonds") => Some(BackgroundStyle::Herringbone),
        Some("rings") => Some(BackgroundStyle::Scales),
        _ => None,
    };

    if let Some(successor) = successor {
        *pattern = Value::from(successor.id());
    }
}

/// There used to be a single theme of the user's own, without a name.
fn migrate_custom_themes(themes: &mut Value) {
    let Some(former) = themes.as_object_mut() else {
        return;
    };

    let (Some(dark), Some(light)) = (former.remove("dark"), former.remove("light")) else {
        return;
    };

    let is_used = former.remove("is_used") == Some(Value::Bool(true));
    let has_colors = |palette: &Value| {
        palette
            .get("colors")
            .and_then(Value::as_object)
            .is_some_and(|colors| !colors.is_empty())
    };

    if is_used || has_colors(&dark) || has_colors(&light) {
        *themes = serde_json::json!({
            "used": is_used.then_some(0),
            "list": [{"name": CustomTheme::FIRST_NAME, "dark": dark, "light": light}],
        });
    }
}

/// Whoever still has a former accent of a default theme gets the new one.
fn migrate_accent(values: &mut Map<String, Value>) {
    // A theme of the user's own is newer than those accents, so one in there was picked on purpose.
    let has_custom_theme = values.get("custom_themes").is_some_and(|themes| {
        let is_set = |key| themes.get(key).is_some_and(|used: &Value| !used.is_null());
        is_set("current") || is_set("used")
    });

    if has_custom_theme {
        return;
    }

    let former_accents: &[Rgba] = match values.get("theme") {
        None => &FORMER_DARK_ACCENTS,
        Some(theme) if theme == ThemeKind::Dark.id() => &FORMER_DARK_ACCENTS,
        Some(theme) if theme == ThemeKind::Light.id() => &FORMER_LIGHT_ACCENTS,
        Some(_) => &[],
    };

    let has_former_accent = values.get("accent_color").is_some_and(|accent| {
        former_accents
            .iter()
            .any(|former| *accent == Value::from(former.0.as_slice()))
    });

    if has_former_accent {
        values.remove("accent_color");
    }
}

#[cfg(test)]
mod tests {
    use pgui::ThemeColor;

    use super::*;
    use crate::settings::{CustomThemes, Settings};

    fn read(json: &str) -> Settings {
        Settings::from_json(json.as_bytes()).expect("readable settings")
    }

    #[test]
    fn values_from_older_versions_are_brought_up_to_date() {
        let old = read(
            r#"{"minimize_to_tray": true, "rounded_corners_enabled": false, "snow": true,
                "accent_color": [203, 166, 247, 255]}"#,
        );

        assert!(old.close_to_tray);
        assert_eq!(old.roundness, 0.0);
        assert_eq!(old.weather, Weather::Snow);
        assert_eq!(old.accent, Settings::default().accent);

        let pattern = |id: &str| read(&format!(r#"{{"background": "{id}"}}"#)).pattern;
        assert_eq!(pattern("rings"), BackgroundStyle::Scales);
        assert_eq!(pattern("plus"), BackgroundStyle::Checker);

        let newer_value_wins = read(
            r#"{"minimize_to_tray": true, "close_to_tray": false, "snow": true, "weather": "off"}"#,
        );

        assert!(!newer_value_wins.close_to_tray);
        assert_eq!(newer_value_wins.weather, Weather::Off);

        let other_theme = read(r#"{"theme": "nord", "accent_color": [203, 166, 247, 255]}"#);
        assert_eq!(other_theme.accent, FORMER_DARK_ACCENTS[0]);
    }

    #[test]
    fn the_former_switch_for_glass_still_counts() {
        let glass = |json: &str| read(json).glass;

        assert_eq!(glass(r#"{"glass": false}"#), GlassKind::Off);
        assert_eq!(glass(r#"{"glass": true}"#), GlassKind::Frosted);
        assert_eq!(glass("{}"), GlassKind::Frosted);

        let newer_value_wins = glass(r#"{"glass": false, "glass_style": "liquid"}"#);
        assert_eq!(newer_value_wins, GlassKind::Liquid);

        let saved = serde_json::to_value(read(r#"{"glass": false}"#)).expect("encode");
        assert_eq!(saved["glass_style"], "off");
        assert!(saved.get("glass").is_none(), "it is saved as a choice");
    }

    #[test]
    fn the_former_speeds_and_directions_of_weather_are_kept() {
        let settings = read(r#"{"snow_speed": 0.5, "snow_angle": -30, "rain_speed": 1.5}"#);

        let snow = WeatherLook {
            speed: 0.5,
            angle: -30.0,
            ..WeatherLook::SNOW
        };

        let rain = WeatherLook {
            speed: 1.5,
            ..WeatherLook::RAIN
        };

        assert_eq!(settings.snow, snow);
        assert_eq!(settings.rain, rain);

        let saved = serde_json::to_value(&settings).expect("encode");
        assert!(saved.get("snow_speed").is_none(), "it is saved as a look");
    }

    #[test]
    fn a_former_accent_stays_when_it_was_picked_for_a_custom_theme() {
        let mut settings = Settings::default();
        settings.custom_themes.add(CustomTheme::default());
        settings.use_custom_theme(0, false);
        settings.accent = FORMER_DARK_ACCENTS[0];

        let saved = serde_json::to_string(&settings).expect("encode");
        assert_eq!(read(&saved).accent, FORMER_DARK_ACCENTS[0]);
    }

    #[test]
    fn the_former_single_custom_theme_is_kept() {
        let settings = read(
            r#"{"custom_themes": {"is_used": true,
                "dark": {"base": "nord", "colors": {"background": [200, 20, 20, 255]}},
                "light": {"base": "light", "colors": {}}}}"#,
        );

        let custom = settings.custom_themes.current().expect("a theme in use");
        assert_eq!(custom.name, CustomTheme::FIRST_NAME);
        assert_eq!(custom.dark.base, ThemeKind::Nord);
        assert_eq!(
            custom.dark.color(ThemeColor::Window),
            Some(Rgba([200, 20, 20, 255]))
        );

        let untouched = read(
            r#"{"custom_themes": {"is_used": false,
                "dark": {"base": "dark", "colors": {}},
                "light": {"base": "light", "colors": {}}}}"#,
        );

        assert_eq!(untouched.custom_themes, CustomThemes::default());
    }

    #[test]
    fn former_default_accents_become_the_new_one() {
        let accent = |text: &str| read(text).accent;
        let new = Settings::default().accent;

        assert_eq!(accent(r#"{"accent_color": [176, 178, 248, 255]}"#), new);
        assert_eq!(accent(r#"{"accent_color": [0, 146, 255, 255]}"#), new);
        assert_eq!(
            accent(r#"{"theme": "light", "accent_color": [88, 72, 212, 255]}"#),
            new
        );

        let own = accent(r#"{"theme": "light", "accent_color": [176, 178, 248, 255]}"#);
        assert_eq!(own, Rgba([176, 178, 248, 255]));
    }
}
