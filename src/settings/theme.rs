//! The theme in use: a built-in one or one that the user made, and the accent that goes with it.

use std::collections::BTreeMap;

use pgui::{Choice as _, Color, Theme, ThemeColor, ThemeFamily, ThemeKind};
use serde::{Deserialize, Serialize};

use super::{Settings, format};

/// A colour as red, green, blue and opacity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct Rgba(pub [u8; 4]);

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

    /// The theme with the colours the user chose. The others go with the chosen background and text, or
    /// come from the base as they are.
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

/// A theme that the user made. Like every other theme it comes in both modes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct CustomTheme {
    /// The file it is kept in, without its folder. Empty until the theme is on the user's list.
    #[serde(skip)]
    pub(crate) file: String,

    pub(crate) name: String,
    pub(crate) dark: Palette,
    pub(crate) light: Palette,
}

impl Default for CustomTheme {
    fn default() -> Self {
        Self {
            file: String::new(),
            name: Self::FIRST_NAME.to_owned(),
            dark: Palette::new(ThemeKind::Dark),
            light: Palette::new(ThemeKind::Light),
        }
    }
}

impl CustomTheme {
    /// What the first theme of the user's own is called until they name it.
    pub(crate) const FIRST_NAME: &str = "My theme";

    pub(crate) fn palette(&self, is_light: bool) -> &Palette {
        if is_light { &self.light } else { &self.dark }
    }

    pub(crate) fn palette_mut(&mut self, is_light: bool) -> &mut Palette {
        if is_light {
            &mut self.light
        } else {
            &mut self.dark
        }
    }

    /// Whether both are called and look the same, wherever they are kept.
    fn is_same_as(&self, other: &Self) -> bool {
        (&self.name, &self.dark, &self.light) == (&other.name, &other.dark, &other.light)
    }
}

/// The themes the user made. Each is kept in a file of its own, and the settings only say which one is
/// in use.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "StoredThemes")]
pub(crate) struct CustomThemes {
    /// The file of the one in use, if it isn't a built-in theme.
    #[serde(rename = "current")]
    used: Option<String>,

    #[serde(skip_serializing)]
    list: Vec<CustomTheme>,

    /// Files that hold no theme this version can read. New themes stay clear of their names.
    #[serde(skip_serializing)]
    unreadable: Vec<String>,
}

/// What the settings say about the user's themes. They used to contain the themes themselves.
#[derive(Default, Deserialize)]
#[serde(default)]
struct StoredThemes {
    current: Option<String>,

    /// The place of the one in use in `list`.
    used: Option<usize>,
    list: Vec<CustomTheme>,
}

impl From<StoredThemes> for CustomThemes {
    fn from(stored: StoredThemes) -> Self {
        let mut themes = Self::default();
        for theme in stored.list {
            themes.add(theme);
        }

        let used = stored.used.and_then(|index| themes.list.get(index));
        themes.used = used.map(|theme| theme.file.clone()).or(stored.current);
        themes
    }
}

impl CustomTheme {
    /// The first file name after the theme's own name that is free, with a number if it takes one.
    pub(crate) fn first_file_name(&self, is_free: impl Fn(&str) -> bool) -> String {
        let with_extension = |stem: &str| format!("{stem}.{}", Self::FILE_EXTENSION);
        let stem = numbered(&self.file_stem(), |stem| is_free(&with_extension(stem)));

        with_extension(&stem)
    }

    /// Whether both have the same file. Most systems see no difference between small and capital
    /// letters.
    pub(crate) fn shares_file_with(&self, other: &Self) -> bool {
        self.file.to_lowercase() == other.file.to_lowercase()
    }
}

impl CustomThemes {
    pub(crate) fn list(&self) -> &[CustomTheme] {
        &self.list
    }

    /// The place in the list of the theme in use, if it is one of these.
    pub(crate) fn used_index(&self) -> Option<usize> {
        let used = self.used.as_ref()?;
        self.list.iter().position(|theme| theme.file == *used)
    }

    /// The theme in use, if it is one of these.
    pub(crate) fn current(&self) -> Option<&CustomTheme> {
        self.list.get(self.used_index()?)
    }

    fn current_mut(&mut self) -> Option<&mut CustomTheme> {
        let index = self.used_index()?;
        self.list.get_mut(index)
    }

    /// Adds a theme with a file of its own, and returns its place in the list.
    pub(crate) fn add(&mut self, mut theme: CustomTheme) -> usize {
        theme.file = self.free_file_name(&theme);
        self.list.push(theme);
        self.list.len() - 1
    }

    /// Puts `theme` in the place of the one at `index`. Its file is named after it again if the name
    /// is another one.
    pub(crate) fn replace(&mut self, index: usize, mut theme: CustomTheme) {
        let Some(old) = self.list.get_mut(index) else {
            return;
        };

        let old = std::mem::take(old);
        let was_used = self.used.as_ref() == Some(&old.file);

        theme.file = if theme.name.to_lowercase() == old.name.to_lowercase() {
            old.file
        } else {
            self.free_file_name(&theme)
        };

        if was_used {
            self.used = Some(theme.file.clone());
        }

        self.list[index] = theme;
    }

    pub(crate) fn remove(&mut self, index: usize) {
        if index < self.list.len() {
            self.list.remove(index);
        }
    }

    /// Takes in the themes that were found in their files. Those that the settings still contained are
    /// added to them, unless they have been saved as files before.
    pub(crate) fn take_in(&mut self, found: Vec<CustomTheme>, unreadable: Vec<String>) {
        let used_before = self.used_index();
        let from_settings = std::mem::replace(&mut self.list, found);
        self.unreadable = unreadable;

        for (index, theme) in from_settings.into_iter().enumerate() {
            let same = self.list.iter().position(|saved| saved.is_same_as(&theme));
            let place = same.unwrap_or_else(|| self.add(theme));

            if used_before == Some(index) {
                self.used = Some(self.list[place].file.clone());
            }
        }

        if self.current().is_none() {
            self.used = None;
        }
    }

    /// `name`, with a number if one of the themes is called that already.
    pub(crate) fn free_name(&self, name: &str) -> String {
        numbered(name, |name| {
            self.list.iter().all(|theme| theme.name != *name)
        })
    }

    /// A file for `theme` that is not taken. Most systems see no difference between small and capital
    /// letters.
    fn free_file_name(&self, theme: &CustomTheme) -> String {
        let files = self.list.iter().map(|theme| &theme.file);
        let taken: Vec<String> = files
            .chain(&self.unreadable)
            .map(|file| file.to_lowercase())
            .collect();

        theme.first_file_name(|file| !taken.contains(&file.to_lowercase()))
    }
}

/// The first of "name", "name 2", "name 3" and so on that is free.
fn numbered(name: &str, is_free: impl Fn(&str) -> bool) -> String {
    let others = (2..).map(|number: u32| format!("{name} {number}"));

    std::iter::once(name.to_owned())
        .chain(others)
        .find(|name| is_free(name))
        .unwrap_or_default()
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

    /// Switches to a built-in theme. An accent of the user's own stays, the old theme's makes way for
    /// the new one's.
    pub(crate) fn use_built_in_theme(&mut self, family: ThemeFamily, is_light: bool) {
        let follows_theme = self.has_theme_accent();

        self.custom_themes.used = None;
        self.theme = family.theme(is_light);

        if follows_theme {
            self.accent = self.theme_accent();
        }
    }

    /// Puts the user's theme at `index` of their list in use, with its accent.
    pub(crate) fn use_custom_theme(&mut self, index: usize, is_light: bool) {
        let Some(custom) = self.custom_themes.list.get(index) else {
            return;
        };

        let palette = custom.palette(is_light);
        self.theme = palette.base;
        self.accent = palette.theme().default_accent.into();
        self.custom_themes.used = Some(custom.file.clone());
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

    /// Changes the accent, or goes back to the one that comes with the theme. In the user's own theme it
    /// is one of its colours.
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

    fn read(json: &str) -> Settings {
        Settings::from_json(json.as_bytes()).expect("readable settings")
    }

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
        assert_ne!(copy.name, settings.custom_themes.list[0].name);
        assert_eq!(copy.file, "");
        assert_eq!(copy.dark, settings.custom_themes.list[0].dark);
    }

    fn named(name: &str) -> CustomTheme {
        CustomTheme {
            name: name.to_owned(),
            ..CustomTheme::default()
        }
    }

    #[test]
    fn settings_only_say_which_custom_theme_is_used() {
        let mut settings = Settings::default();
        settings.custom_themes.add(named("Wine"));
        settings.use_custom_theme(0, false);

        let saved = serde_json::to_value(&settings).expect("encode");
        assert_eq!(
            saved["custom_themes"],
            serde_json::json!({"current": "Wine.json"})
        );

        let mut settings = read(&saved.to_string());
        let found = settings.custom_themes.list.clone();
        assert_eq!(found, []);

        let mut wine = named("Wine");
        wine.file = "Wine.json".to_owned();
        settings.custom_themes.take_in(vec![wine], Vec::new());
        assert_eq!(settings.custom_themes.used_index(), Some(0));
    }

    #[test]
    fn themes_in_older_settings_are_added_to_the_ones_in_files_once() {
        let older =
            r#"{"custom_themes": {"used": 1, "list": [{"name": "Wine"}, {"name": "Sea"}]}}"#;

        let mut themes = read(older).custom_themes;
        assert_eq!(themes.current().map(|theme| &*theme.name), Some("Sea"));

        let mut sea = named("Sea");
        sea.file = "from a friend.json".to_owned();
        themes.take_in(vec![sea], Vec::new());

        assert_eq!(themes.list.len(), 2);
        assert_eq!(
            themes.current().map(|theme| &*theme.file),
            Some("from a friend.json")
        );
    }

    #[test]
    fn a_custom_theme_that_is_gone_is_not_in_use() {
        for json in [
            r#"{"custom_themes": {"used": 3, "list": []}}"#,
            r#"{"custom_themes": {"current": "gone.json"}}"#,
        ] {
            let mut themes = read(json).custom_themes;
            themes.take_in(Vec::new(), Vec::new());
            assert_eq!(themes, CustomThemes::default());
        }
    }

    #[test]
    fn every_theme_gets_a_file_of_its_own_named_after_it() {
        let mut themes = CustomThemes::default();
        themes.take_in(Vec::new(), vec!["SEA.json".to_owned()]);

        for name in ["Wine", "wine", "Sea"] {
            themes.add(named(name));
        }

        let files = |themes: &CustomThemes| -> Vec<String> {
            themes.list.iter().map(|theme| theme.file.clone()).collect()
        };

        assert_eq!(files(&themes), ["Wine.json", "wine 2.json", "Sea 2.json"]);

        // Another name moves a theme to another file, and it stays in use.
        themes.used = Some("Wine.json".to_owned());
        themes.replace(0, named("WINE"));
        assert_eq!(files(&themes)[0], "Wine.json");

        themes.replace(0, named("Moss"));
        assert_eq!(files(&themes)[0], "Moss.json");
        assert_eq!(themes.used_index(), Some(0));
    }

    #[test]
    fn new_themes_get_a_name_of_their_own() {
        let mut themes = CustomThemes::default();
        assert_eq!(themes.free_name("My theme"), "My theme");

        themes.add(CustomTheme::default());
        assert_eq!(themes.free_name("My theme"), "My theme 2");
        assert_eq!(themes.free_name("Wine"), "Wine");
    }
}
