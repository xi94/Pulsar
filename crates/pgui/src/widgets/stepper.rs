//! A number with minus and plus buttons.

use std::ops::RangeInclusive;

use crate::style::visuals;
use crate::style::visuals::{FieldLook, FieldState};
use crate::ui::{Id, Response, Sense, Ui, Widget};
use crate::widgets::number_field::NumberField;
use crate::{Rect, Vec2};

const MIN_WIDTH: f32 = 104.0;
const BUTTON_WIDTH: f32 = 30.0;
const GLYPH_ARM: f32 = 4.5;
const GLYPH_STROKE: f32 = 1.5;

/// A whole number that is changed one step at a time, or typed.
///
/// ```
/// use pgui::prelude::*;
///
/// fn text_size(ui: &mut Ui<'_>, size: &mut i32) {
///     let stepper = Stepper::new("text_size", size, 9..=24).unit(" px");
///
///     if ui.add(stepper).changed() {
///         // Lay the text out again.
///     }
/// }
/// ```
#[derive(Debug)]
#[must_use = "add it with `ui.add(...)`"]
pub struct Stepper<'a> {
    value: &'a mut i32,
    range: RangeInclusive<i32>,
    unit: &'a str,
    id_salt: Id,
}

impl<'a> Stepper<'a> {
    pub(crate) const HEIGHT: f32 = 30.0;

    /// A stepper that keeps `value` inside `range`.
    pub fn new(
        id_salt: impl std::hash::Hash,
        value: &'a mut i32,
        range: RangeInclusive<i32>,
    ) -> Self {
        Self {
            value,
            range,
            unit: "",
            id_salt: Id::new(id_salt),
        }
    }

    /// Shows `unit` after the number, with a space in front if it needs one, such as " px".
    pub fn unit(mut self, unit: &'a str) -> Self {
        self.unit = unit;
        self
    }

    /// The width with room for every number in the range, so it stays the same while counting.
    pub fn natural_width(&self, ui: &Ui<'_>) -> f32 {
        const DIGIT: &str = "0";

        let digits_of = |number: &i32| number.to_string().len();
        let digits = digits_of(self.range.start()).max(digits_of(self.range.end()));
        let number = NumberField::natural_width(ui, &DIGIT.repeat(digits), self.unit);

        (number + BUTTON_WIDTH * 2.0).max(MIN_WIDTH)
    }
}

impl Widget for Stepper<'_> {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        let id = ui.make_id(("stepper", self.id_salt));
        let area = ui.allocate_space(Vec2::new(self.natural_width(ui), Self::HEIGHT));
        let mut response = ui.interact(area, id, Sense::HOVER);

        let background = ui.reserve_background();
        let mut middle = area;
        let minus = middle.split_left(BUTTON_WIDTH);
        let plus = middle.split_right(BUTTON_WIDTH);

        let field = NumberField {
            id: id.with("number"),
            number: self.value.to_string(),
            unit: self.unit,
            is_framed: false,
        };

        let entry = field.show(ui, middle);
        let focus = ui.ctx_mut().animate_bool(id, entry.has_focus);
        let radius = ui.style().radii.field;
        let state = FieldState {
            focus,
            ..FieldState::default()
        };

        ui.fill_background(background, |painter| {
            visuals::field_surface(painter, area, radius, FieldLook::Quiet, state);
        });

        let step_down = step_button(ui, id.with("minus"), minus, false);
        let step_up = step_button(ui, id.with("plus"), plus, true);

        let typed = entry.entered.map(|number| number.round() as i32);
        let stepped = typed.unwrap_or(*self.value) + i32::from(step_up) - i32::from(step_down);
        let stepped = stepped.clamp(*self.range.start(), *self.range.end());

        if stepped != *self.value {
            *self.value = stepped;
            response.mark_changed();
        }

        response
    }
}

/// One end of the stepper. Returns whether it was clicked.
fn step_button(ui: &mut Ui<'_>, id: Id, area: Rect, adds: bool) -> bool {
    let touch = ui.interact(area, id, Sense::CLICK);
    let hover = ui.ctx_mut().animate_bool(id, touch.hovered);

    let theme = *ui.theme();
    let ink = theme.text_dim.mix(theme.text, hover);
    let center = area.center();
    let across = Vec2::new(GLYPH_ARM, 0.0);
    let down = Vec2::new(0.0, GLYPH_ARM);

    let mut painter = ui.painter();
    painter.line(center - across, center + across, GLYPH_STROKE, ink);

    if adds {
        painter.line(center - down, center + down, GLYPH_STROKE, ink);
    }

    touch.clicked()
}

#[cfg(test)]
mod tests {
    use crate::prelude::*;
    use crate::{InputEvent, RawInput};

    #[test]
    fn a_number_can_be_typed_and_stays_in_range() {
        let mut ctx = Context::new();
        let mut value = 13;
        let mut frame = |events| {
            let input = RawInput {
                events,
                ..RawInput::default()
            };

            ctx.run(input, |ui| {
                ui.add(Stepper::new("size", &mut value, 9..=24).unit(" px"));
            });

            value
        };

        let position = Vec2::new(super::MIN_WIDTH, Stepper::HEIGHT) * 0.5;
        frame(vec![InputEvent::PointerMove { position }]);
        frame(vec![InputEvent::PointerDown {
            position,
            modifiers: Modifiers::default(),
        }]);

        frame(vec![InputEvent::PointerUp { position }]);
        frame(Vec::new());
        frame(vec![InputEvent::Character('9'), InputEvent::Character('0')]);

        let entered = frame(vec![InputEvent::KeyDown {
            key: Key::Enter,
            modifiers: Modifiers::default(),
        }]);

        assert_eq!(entered, 24);
    }

    #[test]
    fn the_longest_number_fits_at_any_text_size() {
        let mut ctx = Context::new();
        ctx.style_mut().font_sizes.secondary = 18.0;

        let mut value = 9;
        let mut width = 0.0;
        ctx.run(RawInput::default(), |ui| {
            let stepper = Stepper::new("size", &mut value, 9..=24).unit(" px");
            width = ui.add(stepper).rect.w;
        });

        let room = width - super::BUTTON_WIDTH * 2.0;
        assert!(room >= ctx.text_width(TextStyle::Secondary, "24 px"));
    }
}
