//! The themes that the user made, and which of them is in use.

use pgui::ThemeKind;
use serde::{Deserialize, Serialize};

use super::Palette;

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
    /// The default name of the user's first theme.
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

    /// Whether both are called and look the same, wherever they are kept.
    fn is_same_as(&self, other: &Self) -> bool {
        (&self.name, &self.dark, &self.light) == (&other.name, &other.dark, &other.light)
    }
}

/// The themes the user made. Each is kept in a file of its own, and the settings only say which one
/// is in use.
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

/// The user's themes as the settings store them. They used to contain the themes themselves.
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

    pub(super) fn current_mut(&mut self) -> Option<&mut CustomTheme> {
        let index = self.used_index()?;
        self.list.get_mut(index)
    }

    /// Puts the theme at `index` in use, and returns it.
    pub(super) fn use_at(&mut self, index: usize) -> Option<&CustomTheme> {
        let theme = self.list.get(index)?;
        self.used = Some(theme.file.clone());
        Some(theme)
    }

    /// Makes way for a built-in theme.
    pub(super) fn use_none(&mut self) {
        self.used = None;
    }

    /// Adds a theme with a file of its own, and returns its place in the list.
    pub(crate) fn add(&mut self, mut theme: CustomTheme) -> usize {
        theme.file = self.free_file_name(&theme);
        self.list.push(theme);
        self.list.len() - 1
    }

    /// Puts `theme` in the place of the one at `index`. Its file is named after it again if the
    /// name is another one.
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

    /// Takes in the themes that were found in their files. Those that the settings still contained
    /// are added to them, unless they have been saved as files before.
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

    /// A file for `theme` that is not taken. Most systems see no difference between small and
    /// capital letters.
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    fn read(json: &str) -> Settings {
        Settings::from_json(json.as_bytes()).expect("readable settings")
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
