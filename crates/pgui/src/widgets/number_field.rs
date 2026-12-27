//! The number inside a control, where it can also be typed.

use crate::Rect;
use crate::input::Key;
use crate::style::TextStyle;
use crate::ui::visuals::FieldLook;
use crate::ui::{Align2, Id, Layout, Ui};
use crate::widgets::TextEdit;

const STYLE: TextStyle = TextStyle::Secondary;
const MIN_PADDING: f32 = 6.0;
const UNIT_GAP: f32 = 2.0;

/// Shows a number that can be typed over, with a unit after it that stays where it is.
///
/// A click selects the whole number. It counts once Enter is pressed or the field is left.
#[derive(Debug)]
pub(crate) struct NumberField<'a> {
    pub(crate) id: Id,
    pub(crate) number: String,

    /// The unit after the number. It keeps a small distance, unless it brings a space of its own.
    pub(crate) unit: &'a str,

    /// Whether it has an edge of its own, for one that is not already inside a frame.
    pub(crate) is_framed: bool,
}

/// The result of showing a [`NumberField`].
#[derive(Debug)]
pub(crate) struct NumberEntry {
    /// The number that was typed, once it counts.
    pub(crate) entered: Option<f64>,

    pub(crate) has_focus: bool,
}

/// The text while it is typed.
#[derive(Debug, Clone)]
struct Typed {
    text: String,

    /// Whether the field only got the focus in the last frame.
    has_just_begun: bool,
}

impl NumberField<'_> {
    /// The width that shows `number` and `unit` in full.
    pub(crate) fn natural_width(ui: &Ui<'_>, number: &str, unit: &str) -> f32 {
        let number_width = ui.ctx().text_width(STYLE, number);
        let unit_width = ui.ctx().text_width(STYLE, unit);

        (number_width + gap_before(unit) + unit_width + MIN_PADDING * 2.0).ceil()
    }

    pub(crate) fn show(self, ui: &mut Ui<'_>, area: Rect) -> NumberEntry {
        const MAX_LENGTH: usize = 20;

        let typed: Option<Typed> = ui.ctx_mut().memory_mut().take(self.id);
        let was_typing = typed.is_some();

        // A click selects the whole number, so typing replaces it.
        let selects = typed.as_ref().is_some_and(|typed| typed.has_just_begun);
        let mut text = typed.map_or(self.number, |typed| typed.text);

        // The number and its unit stay in the middle together while the number is typed.
        let number_width = ui.ctx().text_width(STYLE, &text);
        let unit_width = ui.ctx().text_width(STYLE, self.unit);
        let unit_gap = gap_before(self.unit);

        let free = area.w - number_width - unit_gap - unit_width;
        let padding = (free * 0.5).floor().max(MIN_PADDING);

        let edit = TextEdit::new(&mut text)
            .id_salt(self.id)
            .text_style(STYLE)
            .accepts(is_part_of_number)
            .max_length(MAX_LENGTH)
            .padding(padding)
            .trailing_margin(0.0)
            .width(area.w)
            .height(area.h)
            .focus_when(selects);

        let edit = if self.is_framed {
            edit.look(FieldLook::Quiet)
        } else {
            edit.frameless()
        };

        let edit = edit.show(&mut ui.child(area, Layout::top_down()));
        let has_focus = edit.response.has_focus();

        let mut unit = area;
        unit.split_left(padding + number_width + unit_gap);
        let ink = ui.theme().text_dim;
        ui.painter()
            .text_in(unit, Align2::LEFT_CENTER, STYLE, self.unit, ink);

        if edit.submitted {
            ui.input_mut().consume_key(Key::Enter);
            ui.ctx_mut().clear_focus();
        }

        if has_focus && !edit.submitted {
            let typed = Typed {
                text,
                has_just_begun: !was_typing,
            };

            ui.ctx_mut().memory_mut().insert(self.id, typed);
            ui.ctx().request_repaint();

            return NumberEntry {
                entered: None,
                has_focus,
            };
        }

        NumberEntry {
            entered: was_typing.then(|| read_number(&text)).flatten(),
            has_focus: false,
        }
    }
}

/// The space between a number and `unit`, for a unit that does not bring its own.
fn gap_before(unit: &str) -> f32 {
    if unit.is_empty() || unit.starts_with(' ') {
        0.0
    } else {
        UNIT_GAP
    }
}

fn is_part_of_number(character: char) -> bool {
    character.is_ascii_digit() || matches!(character, '.' | ',' | '-')
}

/// The number in `text`, whatever else is around it. A comma works as well as a point.
fn read_number(text: &str) -> Option<f64> {
    let number: String = text
        .chars()
        .filter(|&character| is_part_of_number(character))
        .map(|character| if character == ',' { '.' } else { character })
        .collect();

    number.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_read_with_or_without_its_unit() {
        assert_eq!(read_number("45%"), Some(45.0));
        assert_eq!(read_number("0,5"), Some(0.5));
        assert_eq!(read_number("-20°"), Some(-20.0));
        assert_eq!(read_number("%"), None);
    }
}
