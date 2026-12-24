//! The fonts installed on this computer, for letting the user pick one.

use std::path::{Path, PathBuf};

use fontdb::{Database, FaceInfo, Source, Stretch, Weight};

use crate::platform::system_font_folder;

/// One installed font.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledFont {
    /// The display name, such as "Segoe UI Semibold".
    pub name: String,

    /// The value for [`Style::font`](crate::Style::font) that selects this font. Fonts that come
    /// with the system are known by their file name alone, others by their whole path.
    pub file: String,

    path: PathBuf,
    family: String,
    weight: Weight,
    is_upright: bool,
}

impl InstalledFont {
    fn from_face(face: &FaceInfo) -> Option<Self> {
        let (Source::File(path) | Source::SharedFile(path, _)) = &face.source else {
            return None;
        };

        // Only the first face of a collection can be loaded by file.
        if face.index != 0 {
            return None;
        }

        // Names with a leading dot belong to faces macOS keeps for itself.
        let (family, _) = face.families.first()?;
        if family.starts_with('.') {
            return None;
        }

        let is_upright = face.style == fontdb::Style::Normal;

        Some(Self {
            name: full_name(family, face.stretch, face.weight, is_upright),
            file: short_file(path),
            path: path.clone(),
            family: family.clone(),
            weight: face.weight,
            is_upright,
        })
    }

    /// The path of the font named `file`, whether or not it exists.
    pub(crate) fn locate(file: &str) -> PathBuf {
        // Joining a whole path replaces the folder.
        system_font_folder().join(file)
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
}

/// Every font installed on this computer, sorted by name.
///
/// Get it from [`Context::installed_fonts`](crate::Context::installed_fonts).
#[derive(Debug, Clone, Default)]
pub struct InstalledFonts {
    fonts: Vec<InstalledFont>,
}

impl InstalledFonts {
    /// Looks through the system's and the user's font folders. This takes a while.
    pub(crate) fn scan() -> Self {
        let mut database = Database::new();
        database.load_system_fonts();

        let fonts = database.faces().filter_map(InstalledFont::from_face);
        let found = Self::new(fonts.collect());

        tracing::debug!(count = found.fonts.len(), "looked up the installed fonts");
        found
    }

    fn new(mut fonts: Vec<InstalledFont>) -> Self {
        fonts.sort_by_cached_key(|font| font.name.to_lowercase());
        fonts.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));

        Self { fonts }
    }

    /// Every font, sorted by name.
    pub fn as_slice(&self) -> &[InstalledFont] {
        &self.fonts
    }

    /// The font whose [`file`](InstalledFont::file) is `file`, ignoring case.
    pub fn find(&self, file: &str) -> Option<&InstalledFont> {
        self.fonts
            .iter()
            .find(|font| font.file.eq_ignore_ascii_case(file))
    }

    /// The bolder font of the same family that headings are drawn with next to `font`.
    pub(crate) fn strong_partner(&self, font: &InstalledFont) -> Option<&InstalledFont> {
        [Weight::SEMIBOLD, Weight::BOLD]
            .into_iter()
            .filter(|&weight| weight > font.weight)
            .find_map(|weight| {
                self.fonts.iter().find(|other| {
                    other.family == font.family
                        && other.weight == weight
                        && other.is_upright == font.is_upright
                })
            })
    }
}

/// The family name followed by what sets the face apart in it.
fn full_name(family: &str, stretch: Stretch, weight: Weight, is_upright: bool) -> String {
    let stretch = match stretch {
        Stretch::UltraCondensed | Stretch::ExtraCondensed | Stretch::Condensed => "Condensed",
        Stretch::SemiCondensed => "SemiCondensed",
        Stretch::Normal => "",
        Stretch::SemiExpanded => "SemiExpanded",
        Stretch::Expanded | Stretch::ExtraExpanded | Stretch::UltraExpanded => "Expanded",
    };

    let weight = match weight.0 {
        0..=149 => "Thin",
        150..=249 => "ExtraLight",
        250..=324 => "Light",
        325..=379 => "Semilight",
        380..=449 => "",
        450..=549 => "Medium",
        550..=649 => "Semibold",
        650..=749 => "Bold",
        750..=849 => "ExtraBold",
        _ => "Black",
    };

    let slant = if is_upright { "" } else { "Italic" };

    // Some families carry the word in their own name already, such as Arial Black.
    let mut name = family.to_owned();
    for word in [stretch, weight, slant] {
        if !word.is_empty() && !family.ends_with(word) {
            name.push(' ');
            name.push_str(word);
        }
    }

    name
}

/// The file name of a font in the system's own folder, or the whole path of any other.
fn short_file(path: &Path) -> String {
    let short = path
        .strip_prefix(system_font_folder())
        .ok()
        .filter(|rest| rest.components().count() == 1);

    short.unwrap_or(path).to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn font(family: &str, weight: Weight) -> InstalledFont {
        let name = full_name(family, Stretch::Normal, weight, true);

        InstalledFont {
            file: format!("{name}.ttf"),
            path: PathBuf::from(&name),
            family: family.to_owned(),
            name,
            weight,
            is_upright: true,
        }
    }

    #[test]
    fn names_say_what_sets_a_face_apart() {
        let regular = full_name("Inter", Stretch::Normal, Weight::NORMAL, true);
        let slanted = full_name("Inter", Stretch::Condensed, Weight::BOLD, false);

        assert_eq!(regular, "Inter");
        assert_eq!(slanted, "Inter Condensed Bold Italic");
    }

    #[test]
    fn a_word_in_the_family_name_is_not_repeated() {
        let name = full_name("Arial Black", Stretch::Normal, Weight::BLACK, true);
        assert_eq!(name, "Arial Black");
    }

    #[test]
    fn fonts_are_sorted_and_listed_once() {
        let fonts = InstalledFonts::new(vec![
            font("verdana", Weight::NORMAL),
            font("Arial", Weight::NORMAL),
            font("Verdana", Weight::NORMAL),
        ]);

        let names: Vec<_> = fonts.as_slice().iter().map(|font| &font.name).collect();
        assert_eq!(names, ["Arial", "verdana"]);
    }

    #[test]
    fn headings_use_the_lightest_bold_of_the_family() {
        let fonts = InstalledFonts::new(vec![
            font("Inter", Weight::NORMAL),
            font("Inter", Weight::BOLD),
            font("Inter", Weight::SEMIBOLD),
            font("Other", Weight::SEMIBOLD),
        ]);

        let partner = |file| {
            let font = fonts.find(file).expect("the font is in the list");
            fonts.strong_partner(font).map(|font| font.name.as_str())
        };

        assert_eq!(partner("inter.ttf"), Some("Inter Semibold"));
        assert_eq!(partner("Inter Bold.ttf"), None);
        assert_eq!(partner("Other Semibold.ttf"), None);
    }
}
