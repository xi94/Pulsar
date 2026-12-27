//! On and off: the toggle switch and the checkbox.

use crate::animation::{STANDARD_SECONDS, ease_out_cubic};
use crate::geometry::lerp;
use crate::style::TextStyle;
use crate::ui::{Align2, Id, Response, Sense, Ui, Widget};
use crate::{Color, CornerRadii, Rect, Vec2};

/// An on/off switch.
#[derive(Debug)]
#[must_use = "add it with `ui.add(...)`"]
pub struct Toggle<'a> {
    on: &'a mut bool,
    id_salt: Id,
}

impl<'a> Toggle<'a> {
    /// A switch that flips `on` when clicked.
    #[track_caller]
    pub fn new(on: &'a mut bool) -> Self {
        Self {
            on,
            id_salt: Id::of_caller(),
        }
    }

    /// Ties the switch to `salt` instead of its place in the code, so it stays the same one when it moves
    /// in a list.
    pub fn id_salt(mut self, salt: impl std::hash::Hash) -> Self {
        self.id_salt = Id::new(salt);
        self
    }
}

impl Widget for Toggle<'_> {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        const SIZE: Vec2 = Vec2::new(36.0, 20.0);
        const INSET: f32 = 4.0;
        const KNOB: f32 = SIZE.y - INSET * 2.0;

        /// The growth of the knob under the pointer, and its stretch while held.
        const SWELL: f32 = 1.0;
        const STRETCH: f32 = 3.0;

        const EDGE: f32 = 0.22;
        const OFF_FILL: f32 = 0.05;

        let id = ui.widget_id("toggle", self.id_salt);

        let mut response = ui.allocate_with_id(id, SIZE, Sense::CLICK);

        if response.clicked() {
            *self.on = !*self.on;
            response.mark_changed();
        }

        let on = ui.ctx_mut().animate_bool(id.with("on"), *self.on);
        let hover = ui.ctx_mut().animate_bool(id, response.hovered);

        let is_held = response.is_pointer_down_on;
        let held = ui.ctx_mut().animate_bool(id.with("held"), is_held);

        let theme = *ui.theme();
        let accent = ui.style().accent;
        let track = response.rect;
        let track_radii = CornerRadii::all(SIZE.y * 0.5);

        // The end that touches the track stays put while the knob gets longer.
        let height = KNOB + SWELL * 2.0 * hover;
        let width = height + STRETCH * held;
        let left = track.x + INSET - SWELL * hover;
        let right = track.right() - INSET + SWELL * hover - width;
        let knob = Rect::new(
            lerp(left, right, on),
            track.center().y - height * 0.5,
            width,
            height,
        );

        let knob_color = theme
            .text_dim
            .mix(theme.text, hover)
            .mix(accent.contrasting_text(), on);

        let fill = theme.tint(OFF_FILL).mix_with_alpha(accent, on);

        let mut painter = ui.painter();
        painter.rect_with_radii(track, track_radii, fill);
        painter.outline_with_radii(track, track_radii, 1.0, theme.tint(EDGE * (1.0 - on)));
        painter.rect_with_radii(knob, CornerRadii::all(height * 0.5), knob_color);

        response
    }
}

/// A box with a check mark and a label.
#[derive(Debug)]
#[must_use = "add it with `ui.add(...)`"]
pub struct Checkbox<'a> {
    id_salt: Id,
    on: &'a mut bool,
    label: String,
    fill: Option<Color>,
}

impl<'a> Checkbox<'a> {
    /// A checkbox that flips `on` when the box or its label is clicked.
    #[track_caller]
    pub fn new(on: &'a mut bool, label: impl Into<String>) -> Self {
        Self {
            id_salt: Id::of_caller(),
            on,
            label: label.into(),
            fill: None,
        }
    }

    /// Fills the checked box with `color` instead of the accent.
    pub fn fill(mut self, color: Color) -> Self {
        self.fill = Some(color);
        self
    }
}

impl Widget for Checkbox<'_> {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        const BOX: f32 = 18.0;
        const RADIUS: f32 = 5.0;
        const BORDER: f32 = 1.0;
        const LABEL_GAP: f32 = 10.0;

        const MARK: Vec2 = Vec2::new(9.0, 8.0);
        const MARK_THICKNESS: f32 = 2.0;

        /// Clearing takes less time than checking, or the colour that leaves late makes it look
        /// slower.
        const CLEAR_SECONDS: f32 = 0.1;

        const HOVER_ACCENT: f32 = 0.6;
        const CHECKED_LABEL_LIFT: f32 = 0.6;

        let label_width = ui.ctx().text_width(TextStyle::Body, &self.label);
        let height = ui.ctx().line_height(TextStyle::Body).max(BOX);
        let size = Vec2::new(BOX + LABEL_GAP + label_width, height);

        let id = ui.widget_id("checkbox", self.id_salt);
        let mut response = ui.allocate_with_id(id, size, Sense::CLICK);

        if response.clicked() {
            *self.on = !*self.on;
            response.mark_changed();
        }

        let hover = ui.ctx_mut().animate_bool(id, response.hovered);

        // The pen goes back the way it came when the box is cleared. The colour comes early and
        // leaves late, so the mark is easy to see both ways.
        let seconds = if *self.on {
            STANDARD_SECONDS
        } else {
            CLEAR_SECONDS
        };

        let drawn = ui
            .ctx_mut()
            .animate_over(id.with("mark"), *self.on, seconds);

        let on = ease_out_cubic(drawn);

        let theme = *ui.theme();
        let fill = self.fill.unwrap_or(ui.style().accent);

        let mut label_area = response.rect;
        let square = label_area.split_left(BOX).centered(BOX, BOX);
        label_area.split_left(LABEL_GAP);

        // On whole pixels, or the edges look soft.
        let (x, y) = (ui.ctx().snap(square.x), ui.ctx().snap(square.y));
        let square = Rect::new(x, y, BOX, BOX);

        let resting_border = theme.border.mix(fill, HOVER_ACCENT * hover);
        let label_lift = hover.max(on * CHECKED_LABEL_LIFT);
        let box_color = theme.field.mix(fill, on);

        let mut painter = ui.painter();
        painter.rect(square, RADIUS, box_color);
        painter.outline(square, RADIUS, BORDER, resting_border.mix(fill, on));
        painter.check_stroke(
            square.centered(MARK.x, MARK.y),
            drawn,
            MARK_THICKNESS,
            fill.contrasting_text(),
        );

        painter.text_in(
            label_area,
            Align2::LEFT_CENTER,
            TextStyle::Body,
            &self.label,
            theme.text_dim.mix(theme.text, label_lift),
        );

        response
    }
}

impl Ui<'_> {
    /// An on/off switch.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # struct Form { is_dark: bool }
    /// # impl Form { fn show(&mut self, ui: &mut Ui<'_>) {
    /// ui.toggle(&mut self.is_dark);
    /// # }}
    /// ```
    #[track_caller]
    pub fn toggle(&mut self, on: &mut bool) -> Response {
        self.add(Toggle::new(on))
    }

    /// A check box with a label, which can be clicked as well.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # struct Form { is_subscribed: bool }
    /// # impl Form { fn show(&mut self, ui: &mut Ui<'_>) {
    /// ui.checkbox(&mut self.is_subscribed, "Subscribe");
    /// # }}
    /// ```
    #[track_caller]
    pub fn checkbox(&mut self, on: &mut bool, label: impl Into<String>) -> Response {
        self.add(Checkbox::new(on, label))
    }
}
