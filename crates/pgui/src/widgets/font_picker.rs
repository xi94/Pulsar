//! Picking one of the installed fonts.

use crate::style::TextStyle;
use crate::text::{InstalledFont, InstalledFonts, SampleState};
use crate::ui::{Align2, Id, Response, Ui, Widget};
use crate::widgets::Dropdown;
use crate::widgets::option_list::LabelPainter;
use crate::{Color, Rect};

const VISIBLE_ROWS: usize = 8;

/// A [`Dropdown`] with every font on this computer, each written in its own face, and a search above
/// them.
///
/// It is bound to a font's [`file`](InstalledFont::file), which is what
/// [`Style::font`](crate::Style::font) takes. A font that turns out to be unusable cannot be
/// picked.
///
/// ```
/// use pgui::prelude::*;
///
/// fn font_option(ui: &mut Ui<'_>, font: &mut String) {
///     if ui.add(FontPicker::new(font)).changed() {
///         ui.ctx_mut().style_mut().font = Some(font.clone());
///     }
/// }
/// ```
#[derive(Debug)]
#[must_use = "add it with `ui.add(...)`"]
pub struct FontPicker<'a> {
    id_salt: Id,
    font: &'a mut String,
    width: Option<f32>,
    height: Option<f32>,
}

impl<'a> FontPicker<'a> {
    /// A button that shows the name of `font` and opens a list to pick another.
    #[track_caller]
    pub fn new(font: &'a mut String) -> Self {
        Self {
            id_salt: Id::of_caller(),
            font,
            width: None,
            height: None,
        }
    }

    /// Sets the button's width. It fits the name of the font by default.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Sets the button's height.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// The width at which the button shows the whole name of the font, once the fonts are found.
    pub fn natural_width(&self, ui: &mut Ui<'_>) -> f32 {
        let fonts = ui.ctx_mut().installed_fonts();
        let mut picked = self.position_in(fonts.as_deref());

        self.dropdown(ui, fonts.as_deref(), &mut picked)
            .natural_width(ui)
    }

    /// The list of `fonts`, bound to the position of the picked one.
    fn dropdown<'f>(
        &'f self,
        ui: &Ui<'_>,
        fonts: Option<&'f InstalledFonts>,
        picked: &'f mut Option<usize>,
    ) -> Dropdown<'f, Option<usize>> {
        let fonts = fonts.map(InstalledFonts::as_slice);
        let empty_text = match fonts {
            None => "Finding fonts\u{2026}",
            Some([]) => "No fonts found",
            Some(_) => "No matching fonts",
        };

        let fonts = fonts.unwrap_or_default();
        let names = fonts.iter().map(|font| font.name.as_str());
        let options = names.enumerate().map(|(index, name)| (Some(index), name));

        // The file's name stands in until the fonts are found.
        let is_known = picked.is_some();
        let mut dropdown = Dropdown::new(picked, options)
            .id_salt(self.id_salt)
            .searchable("Search fonts")
            .empty_text(empty_text)
            .visible_rows(VISIBLE_ROWS)
            .list_width(list_width(ui))
            .labels_from(FontSamples(fonts));

        if !is_known {
            dropdown = dropdown.value_text(self.font.as_str());
        }

        dropdown
    }

    fn position_in(&self, fonts: Option<&InstalledFonts>) -> Option<usize> {
        fonts?
            .as_slice()
            .iter()
            .position(|font| font.file.eq_ignore_ascii_case(self.font))
    }
}

impl Widget for FontPicker<'_> {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        let fonts = ui.ctx_mut().installed_fonts();
        let mut picked = self.position_in(fonts.as_deref());

        let mut dropdown = self.dropdown(ui, fonts.as_deref(), &mut picked);
        if let Some(width) = self.width {
            dropdown = dropdown.width(width);
        }

        if let Some(height) = self.height {
            dropdown = dropdown.height(height);
        }

        let response = ui.add(dropdown);

        if response.changed()
            && let Some(fonts) = &fonts
            && let Some(index) = picked
        {
            self.font.clone_from(&fonts.as_slice()[index].file);
        }

        response
    }
}

/// Writes the name of each font in its own face.
struct FontSamples<'f>(&'f [InstalledFont]);

impl FontSamples<'_> {
    fn font(&self, index: Option<usize>) -> Option<&InstalledFont> {
        self.0.get(index?)
    }
}

impl LabelPainter<Option<usize>> for FontSamples<'_> {
    fn is_usable(&self, ui: &Ui<'_>, index: &Option<usize>) -> bool {
        self.font(*index)
            .is_some_and(|font| !matches!(sample_of(ui, font), SampleState::Unusable))
    }

    fn paint(&self, ui: &mut Ui<'_>, area: Rect, index: &Option<usize>, ink: Color) {
        let Some(font) = self.font(*index) else {
            return;
        };

        let sample = sample_of(ui, font);
        let mut painter = ui.painter();

        // The usual face stands in until the font is ready.
        if let SampleState::Ready(sample) = &sample {
            painter.font_sample(area, sample, ink);
        } else {
            painter.text_in(area, Align2::LEFT_CENTER, TextStyle::Body, &font.name, ink);
        }
    }
}

/// The width of the list, which has room for the names of most fonts at any text size.
fn list_width(ui: &Ui<'_>) -> f32 {
    const LETTER: &str = "0";
    const LETTERS: f32 = 32.0;
    const AROUND_NAMES: f32 = 62.0;
    const MIN_WIDTH: f32 = 320.0;

    let names = ui.ctx().text_width(TextStyle::Body, LETTER) * LETTERS;
    (names + AROUND_NAMES).max(MIN_WIDTH).floor()
}

/// The name of a font in its own face, once that is drawn.
fn sample_of(ui: &Ui<'_>, font: &InstalledFont) -> SampleState {
    let sample = ui.ctx().fonts().map_or(SampleState::Pending, |fonts| {
        fonts.sample(font.path(), &font.name)
    });

    if matches!(sample, SampleState::Pending) {
        ui.ctx().request_repaint();
    }

    sample
}

impl Ui<'_> {
    /// A button that shows `font` and opens a list of every font on this computer.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # struct Form { font: String }
    /// # impl Form { fn show(&mut self, ui: &mut Ui<'_>) {
    /// ui.font_picker(&mut self.font);
    /// # }}
    /// ```
    #[track_caller]
    pub fn font_picker(&mut self, font: &mut String) -> Response {
        self.add(FontPicker::new(font))
    }
}
