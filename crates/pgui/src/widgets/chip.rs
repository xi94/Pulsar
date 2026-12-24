//! A short text in a pill.

use crate::Vec2;
use crate::style::TextStyle;
use crate::ui::{Align2, Context, Response, Sense, Ui, Widget};

const PADDING: Vec2 = Vec2::new(6.0, 1.0);

/// A quiet pill with a word in it, such as a tag or a region.
///
/// ```
/// use pgui::prelude::*;
///
/// fn file_tags(ui: &mut Ui<'_>, tags: &[String]) {
///     for tag in tags {
///         ui.add(Chip::new(tag));
///     }
/// }
/// ```
#[derive(Debug, Clone)]
#[must_use = "add it with `ui.add(...)`"]
pub struct Chip {
    text: String,
}

impl Chip {
    /// A chip that says `text`.
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into() }
    }

    /// The size of the chip, for lining up a column of them.
    pub fn size(&self, ctx: &Context) -> Vec2 {
        let text = Vec2::new(
            ctx.text_width(TextStyle::Secondary, &self.text),
            ctx.line_height(TextStyle::Secondary),
        );

        text + PADDING * 2.0
    }
}

impl Widget for Chip {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        const FILL: f32 = 22.0 / 255.0;

        let response = ui.allocate(self.size(ui.ctx()), Sense::DISPLAY);
        let theme = *ui.theme();
        let pill = response.rect;

        let mut painter = ui.painter();
        painter.rect(pill, pill.h * 0.5, theme.text.faded_by(FILL));
        painter.text_in(
            pill,
            Align2::CENTER,
            TextStyle::Secondary,
            &self.text,
            theme.text_dim,
        );

        response
    }
}
