//! A slider for picking a number from a range.

use std::ops::RangeInclusive;

use crate::animation::STANDARD_RATE;
use crate::geometry::lerp;
use crate::ui::{Id, Response, Sense, Ui, Widget};
use crate::widgets::number_field::{NumberField, read_number};
use crate::{CornerRadii, Rect, Vec2};

const HEIGHT: f32 = 20.0;
const BAR: f32 = 6.0;
const BAR_INNER_RADIUS: f32 = 1.0;
const THUMB: Vec2 = Vec2::new(6.0, 18.0);
const THUMB_HELD_WIDTH: f32 = 4.0;
const THUMB_GAP: f32 = 3.0;
const REACH: Vec2 = Vec2::new(7.0, 8.0);

const FIELD_HEIGHT: f32 = 28.0;
const FIELD_GAP: f32 = 14.0;

/// Fast enough that the thumb sits right under the pointer while it is dragged.
const FOLLOW_RATE: f32 = 1000.0;

/// The format in which a slider shows and reads its value.
///
/// ```
/// use pgui::prelude::*;
///
/// assert_eq!(ValueFormat::Percent.write(0.45), "45%");
/// assert_eq!(ValueFormat::Percent.read("45"), Some(0.45));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueFormat {
    /// A share, with 1 as "100%".
    Percent,

    /// The value with this many decimals.
    Decimals(usize),

    /// The value with this many decimals and a times sign, as "1.5×".
    Multiplier(usize),

    /// An angle, as "45°".
    Degrees,
}

impl ValueFormat {
    /// The value as people read it, with its unit.
    pub fn write(self, value: f32) -> String {
        self.number(value) + self.unit()
    }

    /// The value that `text` stands for, with or without its unit. A comma works as well as a
    /// point.
    pub fn read(self, text: &str) -> Option<f32> {
        read_number(text).map(|number| self.value_of(number))
    }

    /// The value as it is written, without its unit.
    fn number(self, value: f32) -> String {
        match self {
            Self::Percent => format!("{:.0}", value * 100.0),
            Self::Decimals(places) | Self::Multiplier(places) => format!("{value:.places$}"),
            Self::Degrees => format!("{value:.0}"),
        }
    }

    const fn unit(self) -> &'static str {
        match self {
            Self::Percent => "%",
            Self::Decimals(_) => "",
            Self::Multiplier(_) => "×",
            Self::Degrees => "°",
        }
    }

    /// The value that is written as `number`.
    fn value_of(self, number: f32) -> f32 {
        match self {
            Self::Percent => number / 100.0,
            Self::Decimals(_) | Self::Multiplier(_) | Self::Degrees => number,
        }
    }
}

/// A horizontal slider bound to a number.
///
/// ```
/// use pgui::prelude::*;
///
/// fn volume_slider(ui: &mut Ui<'_>, volume: &mut f32) {
///     let slider = Slider::new(volume, 0.0..=1.0).show_value(ValueFormat::Percent);
///
///     if ui.add(slider).changed() {
///         // Play at the new volume.
///     }
/// }
/// ```
#[derive(Debug)]
#[must_use = "add it with `ui.add(...)`"]
pub struct Slider<'a> {
    value: &'a mut f32,
    range: RangeInclusive<f32>,
    step: Option<f32>,
    width: f32,
    format: Option<ValueFormat>,
    field_width: f32,
    id_salt: Option<Id>,
}

impl<'a> Slider<'a> {
    /// A slider that moves `value` through `range`.
    pub fn new(value: &'a mut f32, range: RangeInclusive<f32>) -> Self {
        Self {
            value,
            range,
            step: None,
            width: 180.0,
            format: None,
            field_width: 56.0,
            id_salt: None,
        }
    }

    /// Snaps the value to multiples of `step` from the start of the range.
    pub fn step(mut self, step: f32) -> Self {
        self.step = Some(step);
        self
    }

    /// Sets the width, including the field with the value.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Shows the value in a small field to the right of the track, where it can also be typed.
    pub fn show_value(mut self, format: ValueFormat) -> Self {
        self.format = Some(format);
        self
    }

    /// Sets how wide the field with the value is, so sliders above each other line up.
    pub fn field_width(mut self, width: f32) -> Self {
        self.field_width = width;
        self
    }

    /// Gives the slider a stable id, so a drag survives changes above it.
    pub fn id_salt(mut self, salt: impl std::hash::Hash) -> Self {
        self.id_salt = Some(Id::new(salt));
        self
    }

    /// The height of a slider that shows its value.
    pub(crate) const fn height_with_value() -> f32 {
        FIELD_HEIGHT
    }

    fn span(&self) -> f32 {
        (self.range.end() - self.range.start()).max(f32::EPSILON)
    }

    /// The position of the value in the range, 0 to 1.
    fn share(&self) -> f32 {
        ((*self.value - self.range.start()) / self.span()).clamp(0.0, 1.0)
    }

    /// The value at `share` of the range, snapped to the step.
    fn value_at(&self, share: f32) -> f32 {
        let (low, high) = (*self.range.start(), *self.range.end());
        let value = lerp(low, high, share);

        match self.step {
            Some(step) => (low + ((value - low) / step).round() * step).clamp(low, high),
            None => value,
        }
    }

    /// Shows the track with its thumb.
    fn show_track(&mut self, ui: &mut Ui<'_>, id: Id, track: Rect) -> Response {
        let reach = track.inset_xy(-REACH.x, -REACH.y);
        let mut response = ui.interact(reach, id, Sense::CLICK_AND_DRAG);
        let held = response.is_pointer_down_on;

        // The thumb stays inside the track, so its middle has a little less room.
        let path = track.inset_xy(THUMB.x * 0.5, 0.0);

        if let Some(pointer) = response.held_at {
            let share = ((pointer.x - path.x) / path.w.max(1.0)).clamp(0.0, 1.0);
            let value = self.value_at(share);

            if value != *self.value {
                *self.value = value;
                response.mark_changed();
            }
        }

        let rate = if held { FOLLOW_RATE } else { STANDARD_RATE };
        let shown = ui
            .ctx_mut()
            .animate_at(id.with("share"), self.share(), rate);

        let engaged = ui.ctx_mut().animate_bool(id, response.hovered || held);
        let pressed = ui.ctx_mut().animate_bool(id.with("held"), held);

        let theme = *ui.theme();
        let accent = ui.style().accent;

        let middle = Vec2::new(path.x + path.w * shown, track.center().y);
        let thumb_width = lerp(THUMB.x, THUMB_HELD_WIDTH, pressed);
        let thumb = Rect::new(
            middle.x - thumb_width * 0.5,
            middle.y - THUMB.y * 0.5,
            thumb_width,
            THUMB.y,
        );

        // The bar leaves a gap around the thumb, so the thumb stands out on any background.
        let bar = track.centered(track.w, BAR);
        let filled_end = thumb.x - THUMB_GAP;
        let rest_start = thumb.right() + THUMB_GAP;

        let filled = bar.with_size((filled_end - bar.x).max(0.0), BAR);
        let rest = Rect::new(rest_start, bar.y, (bar.right() - rest_start).max(0.0), BAR);

        let round = BAR * 0.5;
        let filled_radii = CornerRadii::new(round, BAR_INNER_RADIUS, BAR_INNER_RADIUS, round);
        let rest_radii = CornerRadii::new(BAR_INNER_RADIUS, round, round, BAR_INNER_RADIUS);

        let mut painter = ui.painter();
        painter.rect_with_radii(rest, rest_radii, theme.control.mix(theme.track, engaged));
        painter.rect_with_radii(filled, filled_radii, accent);
        painter.rect_with_radii(thumb, CornerRadii::all(thumb_width * 0.5), theme.text);

        response
    }

    /// Shows the field with the value. Returns whether another value was typed.
    fn show_field(&mut self, ui: &mut Ui<'_>, id: Id, area: Rect, format: ValueFormat) -> bool {
        let field = NumberField {
            id: id.with("field"),
            number: format.number(*self.value),
            unit: format.unit(),
            is_framed: true,
        };

        let entered = field.show(ui, area).entered;
        let value = entered
            .map(|number| format.value_of(number))
            .filter(|&value| format.write(value) != format.write(*self.value));

        let Some(value) = value else {
            return false;
        };

        *self.value = value.clamp(*self.range.start(), *self.range.end());
        true
    }
}

impl Widget for Slider<'_> {
    fn ui(mut self, ui: &mut Ui<'_>) -> Response {
        let id = match self.id_salt {
            Some(salt) => ui.make_id(("slider", salt)),
            None => ui.next_auto_id(),
        };

        let height = if self.format.is_some() {
            FIELD_HEIGHT
        } else {
            HEIGHT
        };

        let mut track = ui.allocate_space(Vec2::new(self.width, height));
        let field = track.split_right(if self.format.is_some() {
            self.field_width
        } else {
            0.0
        });

        if self.format.is_some() {
            track.split_right(FIELD_GAP);
        }

        let mut response = self.show_track(ui, id, track);

        if let Some(format) = self.format
            && self.show_field(ui, id, field, format)
        {
            response.mark_changed();
        }

        response
    }
}

impl Ui<'_> {
    /// A slider that moves `value` through `range`.
    pub fn slider(&mut self, value: &mut f32, range: RangeInclusive<f32>) -> Response {
        self.add(Slider::new(value, range))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_snap_to_the_step_and_stay_in_range() {
        let mut value = 0.0;
        let slider = Slider::new(&mut value, 1.0..=2.0).step(0.25);

        assert_eq!(slider.value_at(0.0), 1.0);
        assert_eq!(slider.value_at(0.3), 1.25);
        assert_eq!(slider.value_at(1.0), 2.0);
    }

    #[test]
    fn a_click_that_fits_in_one_frame_still_counts() {
        use crate::input::event::{InputEvent, Modifiers};
        use crate::{Context, RawInput};

        let mut ctx = Context::new();
        let mut value = 0.0;
        let mut area = Rect::ZERO;
        let mut frame = |events| {
            let input = RawInput {
                events,
                ..RawInput::default()
            };

            ctx.run(input, |ui| {
                area = ui.add(Slider::new(&mut value, 0.0..=1.0)).rect;
            });

            area
        };

        let position = frame(Vec::new()).center();
        frame(vec![
            InputEvent::PointerDown {
                position,
                modifiers: Modifiers::default(),
            },
            InputEvent::PointerUp { position },
        ]);

        assert!((0.4..0.6).contains(&value), "the slider stayed at {value}");
    }

    #[test]
    fn what_a_format_writes_it_can_read() {
        let formats = [
            (ValueFormat::Percent, 0.45, "45%"),
            (ValueFormat::Decimals(2), 1.5, "1.50"),
            (ValueFormat::Multiplier(1), 1.5, "1.5×"),
            (ValueFormat::Degrees, -20.0, "-20°"),
        ];

        for (format, value, text) in formats {
            assert_eq!(format.write(value), text);
            assert_eq!(format.read(text), Some(value));
        }

        assert_eq!(ValueFormat::Multiplier(1).read("0,5"), Some(0.5));
        assert_eq!(ValueFormat::Percent.read("%"), None);
    }

    #[test]
    fn a_typed_value_counts_once_enter_is_pressed() {
        use crate::input::event::{InputEvent, Modifiers};
        use crate::{Context, Key, RawInput};

        let mut ctx = Context::new();
        let mut value = 0.5;
        let mut frame = |events| {
            let input = RawInput {
                events,
                ..RawInput::default()
            };

            let mut area = Rect::ZERO;
            ctx.run(input, |ui| {
                let slider = Slider::new(&mut value, 0.0..=1.0).show_value(ValueFormat::Percent);
                area = ui.add(slider.width(300.0)).rect;
                area = Rect::new(area.x, area.y, 300.0, FIELD_HEIGHT);
            });

            (area, value)
        };

        let (area, _) = frame(Vec::new());
        let position = Vec2::new(area.right() - 20.0, area.center().y);
        frame(vec![InputEvent::PointerDown {
            position,
            modifiers: Modifiers::default(),
        }]);

        frame(vec![InputEvent::PointerUp { position }]);
        frame(Vec::new());
        let (_, typing) = frame(vec![InputEvent::Character('8'), InputEvent::Character('0')]);

        assert_eq!(typing, 0.5);

        // The unit is not part of the text, so there is nothing after the number to delete.
        frame(vec![InputEvent::Character('%')]);

        let (_, entered) = frame(vec![InputEvent::KeyDown {
            key: Key::Enter,
            modifiers: Modifiers::default(),
        }]);

        assert_eq!(entered, 0.8);
    }
}
