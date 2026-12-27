//! Pick one of a few: the segmented control and the icon switch.

use crate::choice::SelectOption;
use crate::geometry::{fair_shares, lerp};
use crate::overlays::tooltip;
use crate::style::{Icon, TextStyle};
use crate::ui::visuals::{FieldLook, FieldState, HAIR_STRONG, LIFT_STRONG};
use crate::ui::{Align2, Id, Response, Sense, Ui, Widget, visuals};
use crate::{Rect, Vec2};

const INSET: f32 = 3.0;
const GAP: f32 = 2.0;
const PADDING: f32 = 12.0;

/// A row of labels with a marker that slides under the chosen one. None of them is marked while the
/// value is not one of the options.
///
/// ```
/// use pgui::prelude::*;
///
/// fn mode_choice(ui: &mut Ui<'_>, is_light: &mut bool) {
///     ui.segmented(is_light, [(false, "Dark"), (true, "Light")]);
/// }
/// ```
#[derive(Debug)]
#[must_use = "add it with `ui.add(...)`"]
pub struct Segmented<'a, T> {
    selected: &'a mut T,
    options: Vec<(T, String)>,
    id_salt: Id,
    fill_width: bool,
}

impl<'a, T: PartialEq + Clone> Segmented<'a, T> {
    /// A segmented control that writes the chosen option to `selected`.
    #[track_caller]
    pub fn new(
        selected: &'a mut T,
        options: impl IntoIterator<Item = impl SelectOption<T>>,
    ) -> Self {
        let options = options.into_iter().map(SelectOption::into_parts).collect();

        Self {
            selected,
            options,
            id_salt: Id::of_caller(),
            fill_width: false,
        }
    }

    /// Stretches the control across the available width. The segments are equal as long as every
    /// label fits.
    pub fn fill_width(mut self) -> Self {
        self.fill_width = true;
        self
    }

    /// The width that shows every label in full.
    pub fn natural_width(&self, ui: &Ui<'_>) -> f32 {
        self.segment_widths(ui).iter().sum::<f32>() + self.gaps() + INSET * 2.0
    }

    /// The space between the segments, all together.
    fn gaps(&self) -> f32 {
        GAP * self.options.len().saturating_sub(1) as f32
    }

    fn segment_widths(&self, ui: &Ui<'_>) -> Vec<f32> {
        self.options
            .iter()
            .map(|(_, label)| {
                ui.ctx().text_width(TextStyle::Secondary, label).ceil() + PADDING * 2.0
            })
            .collect()
    }

    fn chosen_index(&self) -> Option<usize> {
        self.options
            .iter()
            .position(|(value, _)| *value == *self.selected)
    }
}

impl<T: PartialEq + Clone> Widget for Segmented<'_, T> {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        const HEIGHT: f32 = 32.0;
        const SQUEEZED_PADDING: f32 = 4.0;
        const SHADOW_BLUR: f32 = 2.0;
        const SHADOW_SHARE: f32 = 0.18;

        let id = ui.widget_id("segmented", self.id_salt);
        let count = self.options.len();
        let gaps = self.gaps();

        let natural_widths = self.segment_widths(ui);
        let natural = natural_widths.iter().sum::<f32>() + gaps + INSET * 2.0;

        let available = ui.available_width();
        let shares_room = self.fill_width || natural.floor() > available;
        let (width, widths) = if shares_room {
            let room = available - INSET * 2.0 - gaps;
            (available, fair_shares(&natural_widths, room))
        } else {
            (natural, natural_widths)
        };

        let area = ui.allocate_space(Vec2::new(width, HEIGHT));
        let mut response = ui.interact(area, id, Sense::HOVER);

        let mut segments = Vec::with_capacity(count);
        let mut x = area.x + INSET;
        for width in widths {
            segments.push(Rect::new(x, area.y + INSET, width, HEIGHT - INSET * 2.0));
            x += width + GAP;
        }

        let mut lit = Vec::with_capacity(count);
        for (index, ((value, _), segment)) in self.options.iter().zip(&segments).enumerate() {
            let segment_id = id.with(index);
            let touch_area = segment.inset_xy(-GAP * 0.5, -INSET);
            let touch = ui.interact(touch_area, segment_id, Sense::CLICK);

            if touch.clicked() && *self.selected != *value {
                self.selected.clone_from(value);
                response.mark_changed();
            }

            lit.push(ui.ctx_mut().animate_bool(segment_id, touch.hovered));
        }

        let chosen = self.chosen_index();
        let is_chosen = ui
            .ctx_mut()
            .animate_bool(id.with("chosen"), chosen.is_some());

        // A marker without an option fades out where it was.
        let slot_id = id.with("slot");
        let last_slot = ui.ctx().memory().get::<usize>(slot_id).unwrap_or(0);
        let next_slot = chosen.unwrap_or(last_slot);

        ui.ctx_mut().memory_mut().insert(slot_id, next_slot);
        let slot = ui.ctx_mut().animate(id.with("marker"), next_slot as f32);

        let theme = *ui.theme();
        let radius = ui.style().radii.control;
        let field_radius = ui.style().radii.field;

        let mut painter = ui.painter();
        visuals::field_surface(
            &mut painter,
            area,
            field_radius,
            FieldLook::Quiet,
            FieldState::default(),
        );

        if let Some(marker) = between_segments(&segments, slot) {
            let shadow = theme.shadow.faded_by(SHADOW_SHARE * is_chosen);
            painter.shadow(marker, radius, SHADOW_BLUR, shadow);
            painter.rect(marker, radius, theme.control_hover.faded_by(is_chosen));
        }

        for (index, (_, label)) in self.options.iter().enumerate() {
            let lit = if Some(index) == chosen {
                1.0
            } else {
                lit[index]
            };

            painter.text_in(
                segments[index].inset_xy(SQUEEZED_PADDING, 0.0),
                Align2::CENTER,
                TextStyle::Secondary,
                label,
                theme.text_dim.mix(theme.text, lit),
            );
        }

        response
    }
}

/// The marker's place at a fractional `slot`, part of the way from one segment to the next.
fn between_segments(segments: &[Rect], slot: f32) -> Option<Rect> {
    let last = segments.len().checked_sub(1)?;
    let slot = slot.clamp(0.0, last as f32);

    let from = slot as usize;
    let to = (from + 1).min(last);

    Some(lerp(segments[from], segments[to], slot.fract()))
}

/// A toolbar control that switches between views shown as icons.
#[derive(Debug)]
#[must_use = "add it with `ui.add(...)`"]
pub struct IconSwitch<'a, T> {
    selected: &'a mut T,
    options: Vec<(T, Icon, String)>,
    id_salt: Id,
}

impl<'a, T: PartialEq + Clone> IconSwitch<'a, T> {
    /// A switch without options yet. Add them with [`IconSwitch::option`].
    #[track_caller]
    pub fn new(selected: &'a mut T) -> Self {
        Self {
            selected,
            options: Vec::new(),
            id_salt: Id::of_caller(),
        }
    }

    /// Adds a view shown as `icon`, with a tooltip.
    pub fn option(mut self, value: T, icon: Icon, tooltip: impl Into<String>) -> Self {
        self.options.push((value, icon, tooltip.into()));
        self
    }
}

impl<T: PartialEq + Clone> Widget for IconSwitch<'_, T> {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        const ICON: f32 = 15.0;

        let id = ui.widget_id("icon_switch", self.id_salt);
        let side = ui.style().spacing.control_height;
        let radius = ui.style().radii.control;

        let size = Vec2::new(side * self.options.len() as f32, side);
        let mut rest = ui.allocate_space(size);
        let mut response = ui.interact(rest, id, Sense::HOVER);

        visuals::quiet_surface(&mut ui.painter(), rest, radius, 0.0);

        let was_selected = self.selected.clone();
        for (index, (value, icon, name)) in self.options.iter().enumerate() {
            let part = rest.split_left(side);
            let part_id = id.with(index);
            let touch = ui.interact(part, part_id, Sense::CLICK);
            let hover = ui.ctx_mut().animate_bool(part_id, touch.hovered);

            let (lift, lit) = if *value == was_selected {
                (HAIR_STRONG, 1.0)
            } else {
                (LIFT_STRONG * hover, hover)
            };

            let theme = *ui.theme();
            let mut painter = ui.painter();
            painter.rect(part.inset(INSET), radius, theme.tint(lift));
            painter.icon(
                part.centered(ICON, ICON),
                *icon,
                theme.text_dim.mix(theme.text, lit),
            );

            tooltip(ui, &touch, name);

            if touch.clicked() && *value != was_selected {
                self.selected.clone_from(value);
                response.mark_changed();
            }
        }

        response
    }
}

impl Ui<'_> {
    /// A row of labels to pick one of `options`. The picked one is written to `selected`.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # struct Form { is_light: bool }
    /// # impl Form { fn show(&mut self, ui: &mut Ui<'_>) {
    /// ui.segmented(&mut self.is_light, [(false, "Dark"), (true, "Light")]);
    /// # }}
    /// ```
    #[track_caller]
    pub fn segmented<T: PartialEq + Clone>(
        &mut self,
        selected: &mut T,
        options: impl IntoIterator<Item = impl SelectOption<T>>,
    ) -> Response {
        self.add(Segmented::new(selected, options))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_marker_slides_between_segments() {
        let segments = [
            Rect::new(0.0, 0.0, 10.0, 10.0),
            Rect::new(20.0, 0.0, 30.0, 10.0),
        ];

        assert_eq!(between_segments(&segments, 0.0), Some(segments[0]));
        assert_eq!(
            between_segments(&segments, 0.5),
            Some(Rect::new(10.0, 0.0, 20.0, 10.0))
        );

        assert_eq!(between_segments(&segments, 5.0), Some(segments[1]));
        assert_eq!(between_segments(&[], 0.0), None);
    }
}
