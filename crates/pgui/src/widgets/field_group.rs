//! Several fields that share one frame.

use crate::style::visuals::{self, FieldLook, FieldState};
use crate::ui::{Id, Layout, Ui};
use crate::{Color, Rect, Vec2};

/// How far the lines and washes in the frame stay away from its edge.
const INSET: f32 = 3.0;
const WASH_RADIUS: f32 = 3.0;

/// Fields side by side in one frame, for a value that is typed in parts. The frame lights up while
/// one of them has the focus, and a wash shows which.
///
/// The fields inside should be [frameless](crate::widgets::TextEdit::frameless).
///
/// ```
/// use pgui::prelude::*;
///
/// fn phone_number(ui: &mut Ui<'_>, country: &mut String, number: &mut String) {
///     const COUNTRY_WIDTH: f32 = 60.0;
///
///     FieldGroup::new("phone").show(ui, |ui| {
///         ui.add(TextEdit::new(country).symbol("+").width(COUNTRY_WIDTH).frameless());
///         ui.field_divider(false);
///         ui.add(TextEdit::new(number).hint("Number").frameless());
///     });
/// }
/// # Context::new().run(Default::default(), |ui| {
/// #     phone_number(ui, &mut String::new(), &mut String::new());
/// # });
/// ```
#[derive(Debug, Clone, Copy)]
#[must_use = "show it with `.show(ui, ...)`"]
pub struct FieldGroup {
    id_salt: Id,
    height: Option<f32>,
    is_failed: bool,
}

impl FieldGroup {
    pub fn new(id_salt: impl std::hash::Hash) -> Self {
        Self {
            id_salt: Id::new(id_salt),
            height: None,
            is_failed: false,
        }
    }

    /// Sets the height (the style's control height by default).
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// Rings the frame in the error colour, for a value that was refused.
    pub fn failed(mut self, is_failed: bool) -> Self {
        self.is_failed = is_failed;
        self
    }

    /// Shows the frame across the width left, with the fields that `add` puts into it from left to
    /// right.
    pub fn show<R>(self, ui: &mut Ui<'_>, add: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        const WASH: f32 = 0.08;

        let id = ui.make_id(("field_group", self.id_salt));
        let height = self.height.unwrap_or(ui.style().spacing.control_height);
        let size = Vec2::new(ui.available_width(), height);

        ui.ctx_mut().memory_mut().remove::<Rect>(active_part_id());

        let layout = Layout::left_to_right().with_spacing(0.0);
        let shown = ui.allocate_ui(size, layout, |ui| {
            let background = ui.reserve_background();
            let inner = add(ui);

            (inner, background)
        });

        let (inner, background) = shown.inner;
        let rect = shown.response.rect;

        let active = ui.ctx_mut().memory_mut().take::<Rect>(active_part_id());
        let is_hovered = ui.rect_contains_pointer(rect);
        let hover = ui.ctx_mut().animate_bool(id, is_hovered);
        let focus = ui
            .ctx_mut()
            .animate_bool(id.with("focus"), active.is_some());

        let radius = ui.style().radii.field;
        let state = FieldState {
            hover,
            focus,
            failed: self.is_failed,
        };

        ui.fill_background(background, |painter| {
            visuals::field_surface(painter, rect, radius, FieldLook::Strong, state);

            if let Some(part) = active {
                let wash = painter.accent().faded_by(WASH * focus);
                paint_wash(painter, part, wash);
            }
        });

        inner
    }
}

impl Ui<'_> {
    /// A line between two fields of a [`FieldGroup`], in the error colour if the next one is what
    /// was refused.
    pub fn field_divider(&mut self, is_failed: bool) {
        let place = self.allocate_space(Vec2::new(1.0, self.available_height()));
        let color = if is_failed {
            self.theme().error
        } else {
            self.theme().separator
        };

        self.painter().rect(place.inset_xy(0.0, INSET), 0.0, color);
    }
}

/// Fills one part of a field group, a little inside of its frame.
pub(crate) fn paint_wash(painter: &mut crate::Painter<'_>, part: Rect, color: Color) {
    painter.rect(part.inset(INSET), WASH_RADIUS, color);
}

/// Tells the group around a frameless field that people are using it.
pub(crate) fn mark_active_part(ui: &mut Ui<'_>, rect: Rect) {
    ui.ctx_mut().memory_mut().insert(active_part_id(), rect);
}

fn active_part_id() -> Id {
    Id::ROOT.with("pgui.active_field_part")
}
