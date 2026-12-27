//! A slider for picking a number from a range.

use crate::animation::STANDARD_RATE;
use crate::geometry::lerp;
use crate::number::{Bounds, Number, NumberRange};
use crate::style::TextStyle;
use crate::ui::{Align2, Id, Response, Sense, Ui, Widget};
use crate::widgets::number_field::NumberField;
use crate::{CornerRadii, Rect, Vec2};

const HEIGHT: f32 = 20.0;
const BAR: f32 = 6.0;
const BAR_INNER_RADIUS: f32 = 1.0;
const THUMB: Vec2 = Vec2::new(6.0, 18.0);
const THUMB_HELD_WIDTH: f32 = 4.0;
const THUMB_GAP: f32 = 3.0;
const REACH: Vec2 = Vec2::new(7.0, 8.0);

/// The height of a slider with its field.
pub(crate) const SLIDER_HEIGHT: f32 = 28.0;
const FIELD_GAP: f32 = 14.0;

/// Fast enough that the thumb sits right under the pointer while it is dragged.
const FOLLOW_RATE: f32 = 1000.0;

/// Narrower fields would look lost next to a wide one.
const MIN_FIELD_WIDTH: f32 = 56.0;
const LABEL_GAP: f32 = 10.0;

/// What the number of a [`Slider`] stands for. It decides how the number is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SliderKind {
    /// A percentage, as "45%".
    ///
    /// A fraction is a share of the whole, so 0.45 is 45%. A range that counts percent by itself,
    /// such as `0..=100` or `0.0..=100.0`, is written as it is.
    #[default]
    Percentage,

    /// A factor, as "1.50×".
    Multiply,

    /// An angle, as "45°".
    Degrees,

    /// A number without a sign.
    Number,

    /// A number with a sign of your own after it, such as `" px"` or `"#"`. It keeps a small
    /// distance, unless it brings a space.
    Custom(&'static str),
}

impl SliderKind {
    const fn sign(self) -> &'static str {
        match self {
            Self::Percentage => "%",
            Self::Multiply => "×",
            Self::Degrees => "°",
            Self::Number => "",
            Self::Custom(sign) => sign,
        }
    }
}

/// A horizontal slider bound to a number, with a field to its right where the number can also be
/// typed.
///
/// It takes every type of number. Without a [kind](Slider::kind), it is a percentage:
///
/// ```
/// use pgui::prelude::*;
///
/// fn sound_options(ui: &mut Ui<'_>, volume: &mut f32, balance: &mut i32) {
///     if ui.slider(volume, 0.0..=1.0).changed() {
///         // Play at the new volume.
///     }
///
///     ui.add(Slider::new(balance, -10..=10).kind(SliderKind::Number).label("Balance"));
/// }
/// ```
///
/// The type of the variable makes it a slider for integers or for fractions, so there is no need to
/// write `Slider::<i32>`. Integers move in whole steps, and so does everything in a range of
/// integers.
#[derive(Debug)]
#[must_use = "add it with `ui.add(...)`"]
pub struct Slider<'a, N> {
    id_salt: Id,
    value: &'a mut N,
    bounds: Bounds,
    kind: SliderKind,
    label: String,
    step: Option<N>,
    decimals: Option<usize>,
    width: Option<f32>,
    field_width: Option<f32>,
    is_bare: bool,
}

impl<'a, N: Number> Slider<'a, N> {
    /// A slider that moves `value` through `range`.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # struct Form { speed: f32 }
    /// # impl Form { fn show(&mut self, ui: &mut Ui<'_>) {
    /// ui.add(Slider::new(&mut self.speed, 0.5..=3.0).kind(SliderKind::Multiply).label("Speed"));
    /// # }}
    /// ```
    #[track_caller]
    pub fn new(value: &'a mut N, range: impl NumberRange) -> Self {
        let bounds = range.bounds();

        Self {
            id_salt: Id::of_caller(),
            value,
            bounds,
            kind: SliderKind::default(),
            label: String::new(),
            step: None,
            decimals: None,
            width: None,
            field_width: None,
            is_bare: false,
        }
    }

    /// Sets what the number stands for ([`SliderKind::Percentage`] by default).
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # struct Form { weight: u32 }
    /// # impl Form { fn show(&mut self, ui: &mut Ui<'_>) {
    /// ui.add(Slider::new(&mut self.weight, 0..=50).kind(SliderKind::Custom(" kg")));
    /// # }}
    /// ```
    pub fn kind(mut self, kind: SliderKind) -> Self {
        self.kind = kind;
        self
    }

    /// Adds a label after the number.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// Snaps the value to multiples of `step` from the start of the range.
    pub fn step(mut self, step: N) -> Self {
        self.step = Some(step);
        self
    }

    /// Sets how many decimals the number is written with. Otherwise that depends on the range.
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = Some(decimals);
        self
    }

    /// Sets the width, including the field with the number but not the label.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Sets how wide the field with the number is, so sliders above each other line up.
    pub fn field_width(mut self, width: f32) -> Self {
        self.field_width = Some(width);
        self
    }

    /// Leaves out the field with the number.
    pub fn without_field(mut self) -> Self {
        self.is_bare = true;
        self
    }

    /// Ties the slider to `salt` instead of its place in the code, so it stays the same one when it
    /// moves in a list.
    pub fn id_salt(mut self, salt: impl std::hash::Hash) -> Self {
        self.id_salt = Id::new(salt);
        self
    }

    // ---- The number -----------------------------------------------------------------------------

    /// How often the value goes into the number that is shown.
    fn scale(&self) -> f64 {
        /// Fractions that go further than ten times the whole are percent already.
        const LARGEST_SHARE: f64 = 10.0;
        const PERCENT: f64 = 100.0;

        let reach = self.bounds.low.abs().max(self.bounds.high.abs());
        let is_share = !self.is_whole() && reach <= LARGEST_SHARE;

        if self.kind == SliderKind::Percentage && is_share {
            PERCENT
        } else {
            1.0
        }
    }

    /// Whether the slider moves in whole steps.
    fn is_whole(&self) -> bool {
        self.bounds.is_whole || N::IS_WHOLE
    }

    /// The number of decimals, which leaves about three digits that say something.
    fn shown_decimals(&self) -> usize {
        const DIGITS: f64 = 2.0;
        const FACTOR_DECIMALS: usize = 2;

        self.decimals.unwrap_or_else(|| match self.kind {
            _ if self.is_whole() => 0,
            SliderKind::Percentage | SliderKind::Degrees => 0,
            SliderKind::Multiply => FACTOR_DECIMALS,
            SliderKind::Number | SliderKind::Custom(_) => {
                (DIGITS - self.bounds.span().log10().floor()).clamp(0.0, DIGITS * 2.0) as usize
            }
        })
    }

    /// `value` as it is written, without its sign.
    fn written(&self, value: f64) -> String {
        format!("{:.*}", self.shown_decimals(), value * self.scale())
    }

    /// The width with room for every number in the range.
    fn natural_field_width(&self, ui: &Ui<'_>) -> f32 {
        [self.bounds.low, self.bounds.high]
            .map(|end| NumberField::natural_width(ui, &self.written(end), self.kind.sign()))
            .into_iter()
            .fold(MIN_FIELD_WIDTH, f32::max)
    }

    pub(crate) fn value(&self) -> N {
        *self.value
    }

    /// Moves the slider to `value`. Returns whether that changed anything.
    pub(crate) fn set_value(&mut self, value: N) -> bool {
        let is_new = *self.value != value;
        *self.value = value;
        is_new
    }

    /// The position of the value in the range, 0 to 1.
    fn share(&self) -> f32 {
        ((self.value.to_f64() - self.bounds.low) / self.bounds.span()).clamp(0.0, 1.0) as f32
    }

    /// The value at `share` of the range, snapped to the step.
    fn value_at(&self, share: f32) -> N {
        let Bounds { low, high, .. } = self.bounds;
        let value = low + (high - low) * f64::from(share);
        let step = match self.step {
            Some(step) => step.to_f64(),
            None if self.is_whole() => 1.0,
            None => return N::from_f64(value),
        };

        N::from_f64((low + ((value - low) / step).round() * step).clamp(low, high))
    }

    // ---- The control ----------------------------------------------------------------------------

    /// Shows the track with its thumb.
    fn show_track(&mut self, ui: &mut Ui<'_>, id: Id, track: Rect) -> Response {
        let reach = track.inset_xy(-REACH.x, -REACH.y);
        let mut response = ui.interact(reach, id, Sense::CLICK_AND_DRAG);
        let held = response.is_pointer_down_on;

        // The thumb stays inside the track, so its middle has a little less room.
        let path = track.inset_xy(THUMB.x * 0.5, 0.0);

        if let Some(pointer) = response.held_at {
            let share = ((pointer.x - path.x) / path.w.max(1.0)).clamp(0.0, 1.0);

            if self.set_value(self.value_at(share)) {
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

    /// Shows the field with the number. Returns whether another one was typed.
    fn show_field(&mut self, ui: &mut Ui<'_>, id: Id, area: Rect) -> bool {
        let shown = self.written(self.value.to_f64());
        let field = NumberField {
            id: id.with("field"),
            number: shown.clone(),
            unit: self.kind.sign(),
            is_framed: true,
        };

        let Some(number) = field.show(ui, area).entered else {
            return false;
        };

        // Leaving the field without a change keeps the decimals that it does not show.
        let value = number / self.scale();
        if self.written(value) == shown {
            return false;
        }

        self.set_value(N::from_f64(value.clamp(self.bounds.low, self.bounds.high)))
    }

    /// Shows the slider, which keeps the number for whoever still needs it.
    pub(crate) fn show(&mut self, ui: &mut Ui<'_>) -> Response {
        const WIDTH: f32 = 240.0;

        let id = ui.widget_id("slider", self.id_salt);
        let label_width = if self.label.is_empty() {
            0.0
        } else {
            LABEL_GAP + ui.ctx().text_width(TextStyle::Body, &self.label).ceil()
        };

        let room = (ui.available_width() - label_width).max(0.0);
        let width = self.width.unwrap_or(WIDTH.min(room));
        let height = if self.is_bare { HEIGHT } else { SLIDER_HEIGHT };

        let area = ui.allocate_space(Vec2::new(width + label_width, height));
        let mut label = area;
        let mut track = label.split_left(width);

        let field = if self.is_bare {
            None
        } else {
            let field_width = self
                .field_width
                .unwrap_or_else(|| self.natural_field_width(ui));

            let field = track.split_right(field_width);
            track.split_right(FIELD_GAP);
            Some(field)
        };

        let mut response = self.show_track(ui, id, track);

        if let Some(field) = field
            && self.show_field(ui, id, field)
        {
            response.mark_changed();
        }

        if !self.label.is_empty() {
            label.split_left(LABEL_GAP);
            let ink = ui.theme().text;
            ui.painter().text_in(
                label,
                Align2::LEFT_CENTER,
                TextStyle::Body,
                &self.label,
                ink,
            );
        }

        response
    }
}

impl<N: Number> Widget for Slider<'_, N> {
    fn ui(mut self, ui: &mut Ui<'_>) -> Response {
        self.show(ui)
    }
}

impl Ui<'_> {
    /// A slider that moves `value` through `range`, as a percentage. See [`Slider`] for other kinds.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # struct Form { volume: f32, battery: u8, angle: i32 }
    /// # impl Form { fn show(&mut self, ui: &mut Ui<'_>) {
    /// ui.slider(&mut self.volume, 0.0..=1.0);
    /// ui.slider(&mut self.battery, 0..=100);
    ///
    /// // Something else than a percentage.
    /// ui.add(Slider::new(&mut self.angle, 0..=360).kind(SliderKind::Degrees));
    /// # }}
    /// ```
    #[track_caller]
    pub fn slider<N: Number>(&mut self, value: &mut N, range: impl NumberRange) -> Response {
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
    fn a_slider_is_a_percentage_unless_it_is_told_otherwise() {
        let mut share = 0.45;
        assert_eq!(shown(&Slider::new(&mut share, 0.0..=1.0)), "45%");

        let mut whole = 45;
        assert_eq!(shown(&Slider::new(&mut whole, 0..=100)), "45%");

        let mut fraction = 45.4;
        assert_eq!(shown(&Slider::new(&mut fraction, 0.0..=100.0)), "45%");
    }

    #[test]
    fn every_kind_writes_its_own_sign() {
        let kinds = [
            (SliderKind::Multiply, "1.50×"),
            (SliderKind::Degrees, "2°"),
            (SliderKind::Number, "1.50"),
            (SliderKind::Custom("#"), "1.50#"),
        ];

        for (kind, text) in kinds {
            let mut value = 1.5;
            assert_eq!(shown(&Slider::new(&mut value, 0.0..=3.0).kind(kind)), text);
        }
    }

    #[test]
    fn a_number_shows_as_many_decimals_as_its_range_needs() {
        let mut value = 1.234_f32;

        for (end, text) in [(1.5, "1.23"), (50.0, "1.2"), (500.0, "1")] {
            let slider = Slider::new(&mut value, 0.0..=end).kind(SliderKind::Number);
            assert_eq!(shown(&slider), text);
        }
    }

    #[test]
    fn whole_ranges_move_any_number_in_whole_steps() {
        let mut fraction = 0.0_f32;
        let slider = Slider::new(&mut fraction, 0..120);
        assert_eq!(slider.value_at(0.503), 60.0);
        assert_eq!(slider.value_at(1.0), 119.0);

        let mut byte = 0_u8;
        assert_eq!(Slider::<u8>::new(&mut byte, 0..=255).value_at(1.0), 255);

        let mut volume = 0;
        let slider = Slider::new(&mut volume, 0..=100).step(25);
        assert_eq!(slider.value_at(0.6), 50);
    }

    #[test]
    fn a_large_number_fits_in_its_field() {
        let mut ctx = crate::Context::new();
        ctx.run(crate::RawInput::default(), |ui| {
            let mut value = 0;
            let slider = Slider::new(&mut value, 0..=1_000_000_000).kind(SliderKind::Number);
            let text = ui.ctx().text_width(TextStyle::Secondary, "1000000000");

            assert!(slider.natural_field_width(ui) > text);
        });
    }

    fn shown(slider: &Slider<'_, impl Number>) -> String {
        slider.written(slider.value().to_f64()) + slider.kind.sign()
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
                area = ui.add(Slider::new(&mut value, 0.0..=1.0).width(300.0)).rect;
                area = Rect::new(area.x, area.y, 300.0, SLIDER_HEIGHT);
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
