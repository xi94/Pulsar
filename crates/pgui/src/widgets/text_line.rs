//! One line of text in more than one style.

use crate::style::TextStyle;
use crate::ui::{Align, Context, Response, Sense, Ui, Widget};
use crate::widgets::Label;
use crate::{Rect, Vec2};

/// Several labels run together on one line, all standing on the same baseline.
///
/// When the line is too long, it is cut where the room ends and the labels after that are left out.
///
/// ```
/// use pgui::prelude::*;
///
/// fn file(ui: &mut Ui<'_>, name: &str, folder: &str) {
///     ui.add(TextLine::new([
///         Label::new(name).style(TextStyle::BodyStrong),
///         Label::new(format!(" in {folder}")).faint(),
///     ]));
/// }
/// ```
#[derive(Debug, Clone)]
#[must_use = "add it with `ui.add(...)`"]
pub struct TextLine {
    parts: Vec<Label>,
    align: Align,
    gap: f32,
}

impl TextLine {
    /// A line of `parts`, one after the other.
    pub fn new(parts: impl IntoIterator<Item = Label>) -> Self {
        Self {
            parts: parts.into_iter().collect(),
            align: Align::Start,
            gap: 0.0,
        }
    }

    /// Aligns the text within the width it is given.
    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    /// Leaves some space between the labels.
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /// The width that shows the whole line.
    pub fn natural_width(&self, ui: &Ui<'_>) -> f32 {
        self.width_with_gaps(&self.widths(ui.ctx()))
    }

    fn widths(&self, ctx: &Context) -> Vec<f32> {
        self.parts
            .iter()
            .map(|part| part.natural_width(ctx))
            .collect()
    }

    fn width_with_gaps(&self, widths: &[f32]) -> f32 {
        let gaps = widths.len().saturating_sub(1) as f32;
        widths.iter().sum::<f32>() + self.gap * gaps
    }
}

impl Widget for TextLine {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        let widths = self.widths(ui.ctx());

        let tallest = self
            .parts
            .iter()
            .map(Label::text_style)
            .max_by(|a, b| {
                let height_of = |style: &TextStyle| ui.ctx().line_height(*style);
                height_of(a).total_cmp(&height_of(b))
            })
            .unwrap_or(TextStyle::Body);

        let room = ui.available_width();
        let natural = self.width_with_gaps(&widths).min(room);
        let is_justified = ui.layout().cross_justify && !ui.layout().direction.is_horizontal();
        let size = Vec2::new(
            if is_justified { room } else { natural },
            ui.ctx().line_height(tallest),
        );

        let response = ui.allocate(size, Sense::DISPLAY);
        let line = response.rect;
        let start = ui.ctx().snap(self.align.place(line.x, line.w, natural));
        let mut rest = Rect::new(start, line.y, line.right() - start, line.h);

        for (part, width) in self.parts.iter().zip(widths) {
            if rest.w <= 0.0 {
                break;
            }

            let color = part.resolved_color(ui);
            ui.painter().text_on_line_of(
                tallest,
                rest,
                part.text_style(),
                &part.shown_text(),
                part.letter_spacing(),
                color,
            );

            rest.split_left((width + self.gap).min(rest.w));
        }

        response
    }
}
