//! A number with minus and plus buttons.

use crate::number::{Bounds, Number, NumberRange};
use crate::ui::visuals::{FieldLook, FieldState};
use crate::ui::{Id, Response, Sense, Ui, Widget, visuals};
use crate::widgets::number_field::NumberField;
use crate::{Rect, Vec2};

pub(crate) const STEPPER_HEIGHT: f32 = 30.0;
const MIN_WIDTH: f32 = 104.0;
const BUTTON_WIDTH: f32 = 30.0;
const GLYPH_ARM: f32 = 4.5;
const GLYPH_STROKE: f32 = 1.5;

/// A number that is changed one step at a time, or typed. It takes every type of number.
///
/// ```
/// use pgui::prelude::*;
///
/// fn text_size(ui: &mut Ui<'_>, size: &mut i32) {
///     let stepper = Stepper::new(size, 9..=24).unit(" px");
///
///     if ui.add(stepper).changed() {
///         // Lay the text out again.
///     }
/// }
/// ```
#[derive(Debug)]
#[must_use = "add it with `ui.add(...)`"]
pub struct Stepper<'a, N> {
    value: &'a mut N,
    bounds: Bounds,
    step: N,
    unit: &'a str,
    id_salt: Id,
}

impl<'a, N: Number> Stepper<'a, N> {
    /// A stepper that keeps `value` inside `range`.
    #[track_caller]
    pub fn new(value: &'a mut N, range: impl NumberRange) -> Self {
        Self {
            value,
            bounds: range.bounds(),
            step: N::from_f64(1.0),
            unit: "",
            id_salt: Id::of_caller(),
        }
    }

    /// Sets how far one click goes, 1 by default.
    pub fn step(mut self, step: N) -> Self {
        self.step = step;
        self
    }

    /// Shows `unit` after the number, with a space in front if it needs one, such as " px".
    pub fn unit(mut self, unit: &'a str) -> Self {
        self.unit = unit;
        self
    }

    /// The width with room for every number in the range, so it stays the same while counting.
    pub fn natural_width(&self, ui: &Ui<'_>) -> f32 {
        const DIGIT: &str = "0";

        let digits_of = |number| self.written(number).len();
        let digits = digits_of(self.bounds.low).max(digits_of(self.bounds.high));
        let number = NumberField::natural_width(ui, &DIGIT.repeat(digits), self.unit);

        (number + BUTTON_WIDTH * 2.0).max(MIN_WIDTH)
    }

    /// `number` with as many decimals as the step has.
    fn written(&self, number: f64) -> String {
        const MOST_DECIMALS: usize = 4;

        let is_whole = |places: &usize| {
            let scaled = self.step.to_f64() * 10_f64.powi(*places as i32);
            (scaled - scaled.round()).abs() < f64::from(f32::EPSILON)
        };

        let decimals = (0..MOST_DECIMALS).find(is_whole).unwrap_or(MOST_DECIMALS);
        format!("{number:.decimals$}")
    }

    pub(crate) fn value(&self) -> N {
        *self.value
    }

    /// Changes the number to `value`. Returns whether that made a difference.
    pub(crate) fn set_value(&mut self, value: N) -> bool {
        let is_new = *self.value != value;
        *self.value = value;
        is_new
    }

    /// Shows the stepper, which keeps the number for whoever still needs it.
    pub(crate) fn show(&mut self, ui: &mut Ui<'_>) -> Response {
        let id = ui.widget_id("stepper", self.id_salt);
        let area = ui.allocate_space(Vec2::new(self.natural_width(ui), STEPPER_HEIGHT));
        let mut response = ui.interact(area, id, Sense::HOVER);

        let background = ui.reserve_background();
        let mut middle = area;
        let minus = middle.split_left(BUTTON_WIDTH);
        let plus = middle.split_right(BUTTON_WIDTH);

        let field = NumberField {
            id: id.with("number"),
            number: self.written(self.value.to_f64()),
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

        let clicks = f64::from(i8::from(step_up) - i8::from(step_down));
        let number = entry.entered.unwrap_or(self.value.to_f64()) + clicks * self.step.to_f64();

        let number = N::from_f64(number.clamp(self.bounds.low, self.bounds.high));

        if self.set_value(number) {
            response.mark_changed();
        }

        response
    }
}

impl<N: Number> Widget for Stepper<'_, N> {
    fn ui(mut self, ui: &mut Ui<'_>) -> Response {
        self.show(ui)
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

impl Ui<'_> {
    /// A number in `range` that is changed one step at a time, or typed.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # struct Form { copies: u32 }
    /// # impl Form { fn show(&mut self, ui: &mut Ui<'_>) {
    /// ui.stepper(&mut self.copies, 1..=20);
    /// # }}
    /// ```
    #[track_caller]
    pub fn stepper<N: Number>(&mut self, value: &mut N, range: impl NumberRange) -> Response {
        self.add(Stepper::new(value, range))
    }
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
                ui.add(Stepper::new(&mut value, 9..=24).unit(" px"));
            });

            value
        };

        let position = Vec2::new(super::MIN_WIDTH, super::STEPPER_HEIGHT) * 0.5;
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
    fn it_shows_the_decimals_of_its_step() {
        let mut value = 1.5;
        assert_eq!(
            Stepper::new(&mut value, 0.0..=9.0).step(0.25).written(1.5),
            "1.50"
        );
        assert_eq!(
            Stepper::new(&mut value, 0.0..=9.0).step(0.1).written(1.5),
            "1.5"
        );
        assert_eq!(Stepper::new(&mut value, 0..=9).written(1.0), "1");
    }

    #[test]
    fn the_longest_number_fits_at_any_text_size() {
        let mut ctx = Context::new();
        ctx.style_mut().font_sizes.secondary = 18.0;

        let mut value = 9;
        let mut width = 0.0;
        ctx.run(RawInput::default(), |ui| {
            let stepper = Stepper::new(&mut value, 9..=24).unit(" px");
            width = ui.add(stepper).rect.w;
        });

        let room = width - super::BUTTON_WIDTH * 2.0;
        assert!(room >= ctx.text_width(TextStyle::Secondary, "24 px"));
    }
}
