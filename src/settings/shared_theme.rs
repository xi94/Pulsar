//! Themes as text that people can save, send to each other and read back.

use anyhow::{Context as _, bail};
use pgui::{Choice as _, ThemeColor};
use serde::{Deserialize, Serialize};

use super::{CustomTheme, Palette};

/// The newest kind of theme text that this version writes and knows.
const FORMAT: u32 = 1;

/// The longest text that is worth looking at. A theme takes far less.
pub(crate) const MAX_SHARED_THEME_BYTES: usize = 64 * 1024;

const OPAQUE: u8 = 255;

/// A theme with a number that tells it apart from any other JSON.
#[derive(Serialize, Deserialize)]
struct SharedTheme {
    #[serde(rename = "pulsar_theme")]
    format: u32,

    #[serde(flatten)]
    theme: CustomTheme,
}

impl CustomTheme {
    /// The most characters that the name of a theme can have.
    pub(crate) const MAX_NAME: usize = 32;

    /// The theme as text for [`from_shared_text`](Self::from_shared_text).
    pub(crate) fn to_shared_text(&self) -> serde_json::Result<String> {
        let shared = SharedTheme {
            format: FORMAT,
            theme: self.clone(),
        };

        serde_json::to_string_pretty(&shared)
    }

    /// Reads a theme that somebody shared. Anyone may have written the text, so whatever this version
    /// has no use for is left out.
    ///
    /// # Errors
    ///
    /// Fails when the text is no theme, or one of a newer version.
    pub(crate) fn from_shared_text(text: &str) -> anyhow::Result<Self> {
        if text.len() > MAX_SHARED_THEME_BYTES {
            bail!("the text is too long for a theme");
        }

        // Some editors put a byte order mark in front of what they save.
        let text = text.trim_start_matches('\u{feff}').trim();
        let shared: SharedTheme =
            serde_json::from_str(text).context("the text is not a Pulsar theme")?;

        if shared.format > FORMAT {
            bail!("the theme is from a newer version of Pulsar");
        }

        let CustomTheme {
            name, dark, light, ..
        } = shared.theme;

        Ok(Self {
            file: String::new(),
            name: tidy_name(&name),
            dark: tidy_palette(&dark, false),
            light: tidy_palette(&light, true),
        })
    }

    /// What its file is called, without the extension. Every system accepts the name.
    pub(crate) fn file_stem(&self) -> String {
        const EXTRA: [char; 3] = [' ', '-', '_'];

        let is_allowed = |letter: char| letter.is_alphanumeric() || EXTRA.contains(&letter);
        let name: String = self.name.chars().filter(|&c| is_allowed(c)).collect();
        let name = name.trim();

        if name.is_empty() {
            Self::FIRST_NAME.to_owned()
        } else if is_device_name(name) {
            format!("{name} theme")
        } else {
            name.to_owned()
        }
    }

    pub(crate) const FILE_EXTENSION: &str = "json";
}

/// Whether Windows keeps this name for a device, whatever its extension.
fn is_device_name(name: &str) -> bool {
    const DEVICES: [&str; 4] = ["con", "prn", "aux", "nul"];
    const NUMBERED_DEVICES: [&str; 2] = ["com", "lpt"];

    let name = name.to_lowercase();
    let is_numbered = NUMBERED_DEVICES.iter().any(|device| {
        name.strip_prefix(device)
            .is_some_and(|number| number.chars().count() == 1)
    });

    is_numbered || DEVICES.contains(&&*name)
}

fn tidy_name(name: &str) -> String {
    let letters = name.chars().filter(|letter| !letter.is_control());
    let name: String = letters.take(CustomTheme::MAX_NAME).collect();
    let name = name.trim();

    if name.is_empty() {
        CustomTheme::FIRST_NAME.to_owned()
    } else {
        name.to_owned()
    }
}

/// The palette with the colours that exist, on a base that fits its mode.
fn tidy_palette(palette: &Palette, is_light: bool) -> Palette {
    let mut tidy = Palette::new(palette.base.family().theme(is_light));

    for &part in ThemeColor::ALL {
        if let Some(mut color) = palette.color(part) {
            // Nothing would be left to see of an interface in clear colours.
            color.0[3] = OPAQUE;
            tidy.set_color(part, Some(color));
        }
    }

    tidy
}

#[cfg(test)]
mod tests {
    use pgui::ThemeKind;

    use super::*;
    use crate::settings::Rgba;

    const WINE: Rgba = Rgba([48, 12, 20, 255]);

    fn wine() -> CustomTheme {
        let mut theme = CustomTheme {
            file: String::new(),
            name: "Wine".to_owned(),
            dark: Palette::new(ThemeKind::Nord),
            light: Palette::new(ThemeKind::NordLight),
        };

        theme.dark.set_color(ThemeColor::Window, Some(WINE));
        theme
    }

    #[test]
    fn a_shared_theme_arrives_as_it_was() {
        let text = wine().to_shared_text().expect("text");
        assert_eq!(CustomTheme::from_shared_text(&text).ok(), Some(wine()));

        let from_an_editor = format!("\u{feff}{text}\r\n");
        assert!(CustomTheme::from_shared_text(&from_an_editor).is_ok());
    }

    #[test]
    fn other_texts_are_refused() {
        let newer = r#"{"pulsar_theme": 99, "name": "Later"}"#;
        let settings = r#"{"theme": "dark"}"#;
        let broken = r#"{"pulsar_theme": 1, "dark": {"colors": {"text": "red"}}}"#;
        let endless = " ".repeat(MAX_SHARED_THEME_BYTES + 1);

        for text in ["", "hello", "[]", newer, settings, broken, &endless] {
            assert!(CustomTheme::from_shared_text(text).is_err());
        }
    }

    #[test]
    fn what_makes_no_sense_in_a_shared_theme_is_left_out() {
        let text = r#"{
            "pulsar_theme": 1,
            "name": "\u0007  A name that goes on for much longer than it has any right to  ",
            "dark": {"base": "nord_light", "colors": {"text": [1, 2, 3, 0], "moon": [1, 2, 3, 4]}},
            "light": {"base": "from the future"}
        }"#;

        let theme = CustomTheme::from_shared_text(text).expect("a theme");
        assert!(theme.name.starts_with("A name"));
        assert!(theme.name.chars().count() <= CustomTheme::MAX_NAME);

        let mut dark = Palette::new(ThemeKind::Nord);
        dark.set_color(ThemeColor::Text, Some(Rgba([1, 2, 3, OPAQUE])));
        assert_eq!(theme.dark, dark);
        assert_eq!(theme.light, Palette::new(ThemeKind::Light));
    }

    #[test]
    fn files_are_named_after_their_theme() {
        let named = |name: &str| {
            let theme = CustomTheme {
                name: name.to_owned(),
                ..CustomTheme::default()
            };

            theme.file_stem()
        };

        assert_eq!(named("Wine red"), "Wine red");
        assert_eq!(named("../a:b*c"), "abc");
        assert_eq!(named("..."), "My theme");
        assert_eq!(named("Nul"), "Nul theme");
        assert_eq!(named("com1"), "com1 theme");
        assert_eq!(named("Comet"), "Comet");
    }
}
