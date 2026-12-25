//! A line that names something and says what it is.

use crate::style::TextStyle;
use crate::ui::{Layout, Response, Ui, Widget};
use crate::widgets::{Label, Link};

/// A name at the left with its value at the right, for a short list of facts.
///
/// ```
/// use pgui::prelude::*;
///
/// fn about(ui: &mut Ui<'_>) {
///     ui.add(FactRow::new("Version", "2.1"));
///
///     if ui.add(FactRow::new("Website", "example.com").link()).clicked() {
///         // Open the website.
///     }
/// }
/// ```
#[derive(Debug, Clone)]
#[must_use = "add it with `ui.add(...)`"]
pub struct FactRow {
    name: String,
    value: String,
    is_link: bool,
}

impl FactRow {
    /// A fact that is only there to be read.
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
            is_link: false,
        }
    }

    /// Makes the value a link. The response is about the value alone.
    pub fn link(mut self) -> Self {
        self.is_link = true;
        self
    }
}

impl Widget for FactRow {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        const STYLE: TextStyle = TextStyle::Secondary;

        let line = ui.ctx().line_height(STYLE);

        ui.row(line, |ui| {
            ui.add(Label::new(self.name).style(STYLE).dim());

            ui.with_layout(Layout::right_to_left(), |ui| {
                if self.is_link {
                    ui.add(Link::new(self.value).style(STYLE))
                } else {
                    ui.add(Label::new(self.value).style(STYLE))
                }
            })
            .inner
        })
        .inner
    }
}
