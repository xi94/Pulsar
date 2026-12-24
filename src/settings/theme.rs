//! The theme in use: a built-in one or one that the user made, and the accent that goes with it.

use std::collections::BTreeMap;

use pgui::{Choice as _, Color, Theme, ThemeColor, ThemeFamily, ThemeKind};
use serde::{Deserialize, Serialize};

use super::{CustomTheme, Settings, format};

/// A colour as red, green, blue and opacity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct Rgba(pub(crate) [u8; 4]);

impl From<Color> for Rgba {
    fn from(color: Color) -> Self {
        Self([color.r, color.g, color.b, color.a])
    }
}

impl From<Rgba> for Color {
    fn from(Rgba([red, green, blue, alpha]): Rgba) -> Self {
        Self::rgba(red, green, blue, alpha)
    }
}

/// The colours of a theme in one mode.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Palette {
    /// The theme that every colour comes from that the user did not choose.
    #[serde(with = "format::choice")]
    pub(crate) base: ThemeKind,

    /// The colours the user chose, by the id of their part.
    colors: BTreeMap<String, Rgba>,
}

impl Palette {
    /// The colours of `base`.
    pub(crate) fn new(base: ThemeKind) -> Self {
        Self {
            base,
            colors: BTreeMap::new(),
        }
    }

    /// The colour the user chose for `part`, if they did.
    pub(crate) fn color(&self, part: ThemeColor) -> Option<Rgba> {
        self.colors.get(part.id()).copied()
    }

    /// Chooses a colour, or goes back to the one that comes on its own.
    pub(crate) fn set_color(&mut self, part: ThemeColor, color: Option<Rgba>) {
        if let Some(color) = color {
            self.colors.insert(part.id().to_owned(), color);
        } else {
            self.colors.remove(part.id());
        }
    }

    /// The theme with the colours the user chose. The others go with the chosen background and
    /// text, or come from the base as they are.
    pub(crate) fn theme(&self) -> Theme {
        let mut theme = Theme::from(self.base);

        let window = self.color(ThemeColor::Window).map(Color::from);
        let text = self.color(ThemeColor::Text).map(Color::from);

        if window.is_some() || text.is_some() {
            let window = window.unwrap_or(theme.window);
            let text = text.unwrap_or_else(|| theme.contrasting_text(window));

            theme = theme.on_background(window, text);
        }

        for &part in ThemeColor::ALL {
            if let Some(chosen) = self.color(part) {
                theme = theme.with_color(part, chosen.into());
            }
        }

        theme
    }

    /// Whether any colour is the user's own.
    pub(crate) fn is_changed(&self) -> bool {
        !self.colors.is_empty()
    }

    pub(crate) fn reset_colors(&mut self) {
        self.colors.clear();
    }
}

impl Settings {
    /// The colours of the theme in use, a built-in one or the user's own.
    pub(crate) fn current_theme(&self) -> Theme {
        match self.custom_themes.current() {
            Some(custom) => custom.palette(self.is_light()).theme(),
            None => self.theme.into(),
        }
    }

    /// Whether Pulsar is in light mode.
    pub(crate) fn is_light(&self) -> bool {
        self.theme.theme().is_light()
    }

    /// Switches to a built-in theme. An accent of the user's own stays, the old theme's makes way
    /// for the new one's.
    pub(crate) fn use_built_in_theme(&mut self, family: ThemeFamily, is_light: bool) {
        let follows_theme = self.has_theme_accent();

        self.custom_themes.use_none();
        self.theme = family.theme(is_light);

        if follows_theme {
            self.accent = self.theme_accent();
        }
    }

    /// Puts the user's theme at `index` of their list in use, with its accent.
    pub(crate) fn use_custom_theme(&mut self, index: usize, is_light: bool) {
        let Some(custom) = self.custom_themes.use_at(index) else {
            return;
        };

        let palette = custom.palette(is_light);
        self.theme = palette.base;
        self.accent = palette.theme().default_accent.into();
    }

    /// A theme for the user to make their own, which looks like the one in use.
    pub(crate) fn new_custom_theme(&self) -> CustomTheme {
        let name = self.custom_themes.free_name(CustomTheme::FIRST_NAME);

        if let Some(current) = self.custom_themes.current() {
            return CustomTheme {
                file: String::new(),
                name,
                ..current.clone()
            };
        }

        let family = self.theme.family();
        let own_accent = (!self.has_theme_accent()).then_some(self.accent);

        let palette = |is_light| {
            let mut palette = Palette::new(family.theme(is_light));
            palette.set_color(ThemeColor::Accent, own_accent);
            palette
        };

        CustomTheme {
            file: String::new(),
            name,
            dark: palette(false),
            light: palette(true),
        }
    }

    /// Changes the accent, or goes back to the one that comes with the theme. In the user's own
    /// theme it is one of its colours.
    pub(crate) fn set_accent(&mut self, accent: Option<Rgba>) {
        let is_light = self.is_light();

        if let Some(custom) = self.custom_themes.current_mut() {
            let palette = custom.palette_mut(is_light);
            palette.set_color(ThemeColor::Accent, accent);
        }

        self.accent = accent.unwrap_or_else(|| self.theme_accent());
    }

    /// Whether there is no accent of the user's own to go back from.
    pub(crate) fn has_default_accent(&self) -> bool {
        match self.custom_themes.current() {
            Some(custom) => {
                let palette = custom.palette(self.is_light());
                palette.color(ThemeColor::Accent).is_none()
            }
            None => self.has_theme_accent(),
        }
    }

    /// Whether the accent is the one that comes with the theme. How opaque it is does not count.
    fn has_theme_accent(&self) -> bool {
        let [own @ .., _] = self.accent.0;
        let [theme @ .., _] = self.theme_accent().0;

        own == theme
    }

    fn theme_accent(&self) -> Rgba {
        Rgba::from(self.current_theme().default_accent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWN: Rgba = Rgba([200, 20, 20, 255]);

    /// Saves a new theme as the editor does, and puts it in use.
    fn add_custom_theme(settings: &mut Settings, is_light: bool) {
        let custom = settings.new_custom_theme();
        let index = settings.custom_themes.add(custom);
        settings.use_custom_theme(index, is_light);
    }

    #[test]
    fn a_custom_theme_has_its_own_colours_in_each_mode() {
        let red = Rgba([200, 20, 20, 255]);
        let mut custom = CustomTheme {
            light: Palette::new(ThemeKind::NordLight),
            ..CustomTheme::default()
        };

        custom.light.set_color(ThemeColor::Popup, Some(red));
        custom.light.set_color(ThemeColor::Accent, Some(red));

        let mut settings = Settings::default();
        settings.custom_themes.add(custom);

        settings.use_custom_theme(0, true);
        assert!(settings.is_light());
        assert_eq!(settings.accent, red);
        assert_eq!(settings.current_theme().popup, Color::from(red));
        assert_eq!(
            settings.current_theme().text,
            ThemeKind::NordLight.theme().text
        );

        settings.use_custom_theme(0, false);
        assert!(!settings.is_light());
        assert_eq!(settings.current_theme(), *ThemeKind::Dark.theme());
    }

    #[test]
    fn other_colours_go_with_a_chosen_background_until_they_are_chosen_too() {
        let wine = Rgba([48, 12, 20, 255]);
        let blue = Rgba([20, 20, 200, 255]);
        let mut palette = Palette::new(ThemeKind::Dark);

        palette.set_color(ThemeColor::Window, Some(wine));
        palette.set_color(ThemeColor::Control, Some(blue));
        let theme = palette.theme();

        assert_eq!(theme.window, Color::from(wine));
        assert!(theme.surface.r > theme.surface.b);
        assert_eq!(theme.control, Color::from(blue));
    }

    #[test]
    fn a_new_custom_theme_looks_like_the_one_before_it() {
        let mut settings = Settings::default();
        settings.set_accent(Some(OWN));

        let mut before = settings.current_theme();
        before.default_accent = Color::from(OWN);

        add_custom_theme(&mut settings, false);
        assert_eq!(settings.current_theme(), before);
        assert_eq!(settings.accent, OWN);
    }

    #[test]
    fn a_custom_theme_is_kept_while_a_built_in_one_is_used() {
        let mut settings = Settings::default();
        settings.use_built_in_theme(ThemeFamily::Nord, false);
        add_custom_theme(&mut settings, false);
        settings.set_accent(Some(OWN));

        settings.use_built_in_theme(ThemeFamily::Forest, false);
        assert_eq!(settings.current_theme(), *ThemeKind::Forest.theme());
        assert_eq!(settings.accent, settings.theme_accent());

        settings.use_custom_theme(0, false);
        assert_eq!(settings.current_theme().text, ThemeKind::Nord.theme().text);
        assert_eq!(settings.accent, OWN);
    }

    #[test]
    fn a_new_theme_starts_as_a_copy_of_the_own_one_in_use() {
        let mut settings = Settings::default();
        add_custom_theme(&mut settings, false);
        settings.set_accent(Some(OWN));

        let copy = settings.new_custom_theme();
        assert_ne!(copy.name, settings.custom_themes.list()[0].name);
        assert_eq!(copy.file, "");
        assert_eq!(copy.dark, settings.custom_themes.list()[0].dark);
    }
}
