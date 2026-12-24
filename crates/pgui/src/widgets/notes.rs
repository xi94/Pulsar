//! Longer text with headings and lists.

use crate::containers::{Frame, Margin};
use crate::graphics::Gradient;
use crate::style::TextStyle;
use crate::ui::{Response, Sense, Ui, Widget};
use crate::widgets::Label;
use crate::{Align2, Rect, Vec2};

/// Text with headings and lists, such as what is new in a release.
///
/// A line that starts with `-` or `*` is a point in a list. A line that starts with `#` is a
/// heading, and so is a short line right before a list.
///
/// ```
/// use pgui::prelude::*;
///
/// fn whats_new(ui: &mut Ui<'_>) {
///     ScrollArea::vertical().show(ui, |ui| {
///         ui.add(Notes::new("New\n- Snow and rain\n- Faster start"));
///     });
/// }
/// ```
#[derive(Debug, Clone, Copy)]
#[must_use = "add it with `ui.add(...)`"]
pub struct Notes<'a> {
    text: &'a str,
}

/// One paragraph of the text.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Block<'a> {
    kind: BlockKind,
    text: &'a str,

    /// The space between this and what comes before.
    gap: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BlockKind {
    Heading,
    Point,
    Paragraph,
}

impl<'a> Notes<'a> {
    /// Shows `text`, which is laid out by its line breaks and its few marks.
    pub fn new(text: &'a str) -> Self {
        Self { text }
    }
}

/// The text of a point in a list, or nothing when the line is something else.
fn point_text(line: &str) -> Option<&str> {
    ["- ", "* ", "\u{2022} "]
        .into_iter()
        .find_map(|marker| line.strip_prefix(marker))
        .map(str::trim)
}

fn is_heading(line: &str, next: &str) -> bool {
    const MAX_LENGTH: usize = 40;

    if line.starts_with('#') {
        return true;
    }

    let could_be = line.len() <= MAX_LENGTH && point_text(line).is_none() && !line.ends_with('.');
    could_be && point_text(next).is_some()
}

fn blocks(text: &str) -> Vec<Block<'_>> {
    const ABOVE_HEADING: f32 = 10.0;
    const AFTER_EMPTY_LINE: f32 = 8.0;
    const BETWEEN: f32 = 6.0;

    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let mut blocks: Vec<Block<'_>> = Vec::new();
    let mut follows_empty_line = false;

    for (index, &line) in lines.iter().enumerate() {
        if line.is_empty() {
            follows_empty_line = true;
            continue;
        }

        let next = lines[index + 1..]
            .iter()
            .find(|line| !line.is_empty())
            .copied()
            .unwrap_or_default();

        let (kind, text) = if is_heading(line, next) {
            (BlockKind::Heading, line.trim_start_matches('#').trim())
        } else if let Some(text) = point_text(line) {
            (BlockKind::Point, text)
        } else {
            (BlockKind::Paragraph, line)
        };

        let extra = match kind {
            BlockKind::Heading => ABOVE_HEADING,
            _ if follows_empty_line => AFTER_EMPTY_LINE,
            _ => 0.0,
        };

        let gap = if blocks.is_empty() {
            0.0
        } else {
            BETWEEN + extra
        };

        blocks.push(Block { kind, text, gap });
        follows_empty_line = false;
    }

    blocks
}

impl Widget for Notes<'_> {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        ui.vertical_justified(|ui| {
            ui.set_spacing(0.0);

            for block in blocks(self.text) {
                ui.add_space(block.gap);

                match block.kind {
                    BlockKind::Heading => show_heading(ui, block.text),
                    BlockKind::Point => show_point(ui, block.text),
                    BlockKind::Paragraph => {
                        ui.add(Label::new(block.text).wrap());
                    }
                }
            }
        })
        .response
    }
}

/// A heading in the accent colour that glows a little, with a line that fades out beside it.
fn show_heading(ui: &mut Ui<'_>, text: &str) {
    const STYLE: TextStyle = TextStyle::BodyStrong;

    /// The share of the text colour in the accent, so that it reads well on every theme.
    const INK_SHARE: f32 = 0.3;

    const GLOW_REACH: f32 = 12.0;
    const GLOW_SHARE: f32 = 0.16;

    const LINE_GAP: f32 = 12.0;
    const LINE_SHARE: f32 = 0.2;

    let size = Vec2::new(ui.available_width(), ui.ctx().line_height(STYLE));
    let row = ui.allocate(size, Sense::DISPLAY).rect;

    let accent = ui.style().accent;
    let ink = accent.mix(ui.theme().text, INK_SHARE);
    let mut painter = ui.painter();

    let word = row.with_size(painter.text_width(STYLE, text).min(row.w), row.h);
    let core = word.centered(word.w, word.h * 0.5);
    painter.shadow(core, core.h * 0.5, GLOW_REACH, accent.faded_by(GLOW_SHARE));

    painter.text_in(row, Align2::LEFT_CENTER, STYLE, text, ink);

    let start = word.right() + LINE_GAP;
    if start < row.right() {
        let line = Rect::new(start, row.center().y, row.right() - start, 1.0);
        let fade = Gradient::horizontal(accent.faded_by(LINE_SHARE), accent.faded_by(0.0));

        painter.gradient(line, fade);
    }
}

fn show_point(ui: &mut Ui<'_>, text: &str) {
    const INDENT: f32 = 16.0;
    const DOT: f32 = 4.0;
    const DOT_INSET: f32 = 3.0;

    let start = ui.cursor();
    let first_line = ui.ctx().line_height(TextStyle::Body);
    let color = ui.theme().text_dim;

    let dot = Rect::new(start.x + DOT_INSET, start.y, DOT, first_line).centered(DOT, DOT);
    ui.painter().rect(dot, DOT * 0.5, color);

    let margin = Margin {
        left: INDENT,
        ..Margin::default()
    };

    Frame::none().margin(margin).show(ui, |ui| {
        ui.add(Label::new(text).wrap());
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(text: &str) -> Vec<(BlockKind, &str)> {
        blocks(text)
            .into_iter()
            .map(|block| (block.kind, block.text))
            .collect()
    }

    #[test]
    fn a_short_line_before_a_list_is_a_heading() {
        let text = "New\n\n- Snow\n* Rain\n\nThanks for the reports.";

        assert_eq!(
            kinds(text),
            [
                (BlockKind::Heading, "New"),
                (BlockKind::Point, "Snow"),
                (BlockKind::Point, "Rain"),
                (BlockKind::Paragraph, "Thanks for the reports."),
            ]
        );
    }

    #[test]
    fn a_sentence_before_a_list_is_not_a_heading() {
        assert_eq!(kinds("It got faster.\n- Much")[0].0, BlockKind::Paragraph);
        assert_eq!(kinds("## Fixes")[0], (BlockKind::Heading, "Fixes"));
    }

    #[test]
    fn the_first_line_starts_at_the_top() {
        let blocks = blocks("\n\n# New\n- One\n\n- Two");

        assert_eq!(blocks[0].gap, 0.0);
        assert!(blocks[2].gap > blocks[1].gap);
    }
}
