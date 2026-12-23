//! A vertical list of pages with a marker that slides to the chosen one.

use std::hash::Hash;

use crate::style::visuals::{LIFT, LIFT_STRONG};
use crate::style::{Icon, TextStyle};
use crate::ui::{Align2, Id, Response, Sense, Ui, Widget};
use crate::{Rect, Vec2};

const ROW_HEIGHT: f32 = 34.0;
const MIN_ROW_HEIGHT: f32 = 26.0;
const GAP: f32 = 2.0;
const PADDING: f32 = 10.0;
const ICON: f32 = 16.0;
const ICON_GAP: f32 = 11.0;

/// The pages of a settings screen or any other list one item is picked from.
///
/// Rows shrink to a minimum height when the list has little room.
#[derive(Debug)]
#[must_use = "add it with `ui.add(...)`"]
pub struct NavList<'a, T> {
    selected: &'a mut T,
    items: Vec<(T, Icon, String)>,
    id_salt: Id,
}

impl<'a, T: PartialEq + Copy + Hash> NavList<'a, T> {
    /// A list without items yet. Add them with [`NavList::item`].
    pub fn new(id_salt: impl Hash, selected: &'a mut T) -> Self {
        Self {
            selected,
            items: Vec::new(),
            id_salt: Id::new(id_salt),
        }
    }

    /// Adds a page.
    pub fn item(mut self, value: T, icon: Icon, label: impl Into<String>) -> Self {
        self.items.push((value, icon, label.into()));
        self
    }
}

impl<T: PartialEq + Copy + Hash> Widget for NavList<'_, T> {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        let count = self.items.len().max(1) as f32;
        let shared = (ui.available_height() + GAP) / count - GAP;
        let row_height = shared.floor().clamp(MIN_ROW_HEIGHT, ROW_HEIGHT);

        let id = ui.make_id(("nav_list", self.id_salt));
        let size = Vec2::new(ui.available_width(), count * (row_height + GAP) - GAP);
        let area = ui.allocate_space(size);
        let mut response = ui.interact(area, id, Sense::HOVER);

        let row_at = |slot: f32| {
            let y = area.y + slot * (row_height + GAP);
            Rect::new(area.x, y, area.w, row_height)
        };

        let theme = *ui.theme();
        let radius = ui.style().radii.card;
        let was_selected = *self.selected;
        let chosen = self
            .items
            .iter()
            .position(|(value, _, _)| *value == was_selected);

        if let Some(chosen) = chosen {
            let slot = ui.ctx_mut().animate(id.with("marker"), chosen as f32);
            ui.painter()
                .rect(row_at(slot), radius, theme.tint(LIFT_STRONG));
        }

        for (index, (value, icon, label)) in self.items.iter().enumerate() {
            let row = row_at(index as f32);
            let row_id = id.with(value);
            let touch = ui.interact(row, row_id, Sense::CLICK);
            let hover = ui.ctx_mut().animate_bool(row_id, touch.hovered);

            let is_chosen = chosen == Some(index);
            let lit = if is_chosen { 1.0 } else { hover };
            let ink = theme.text_dim.mix(theme.text, lit);

            let mut content = row.inset_xy(PADDING, 0.0);
            let icon_area = content.split_left(ICON).centered(ICON, ICON);
            content.split_left(ICON_GAP);

            let mut painter = ui.painter();
            if !is_chosen {
                painter.rect(row, radius, theme.tint(LIFT * hover));
            }

            painter.icon(icon_area, *icon, ink);
            painter.text_in(content, Align2::LEFT_CENTER, TextStyle::Body, label, ink);

            if touch.clicked() && *value != was_selected {
                *self.selected = *value;
                response.mark_changed();
            }
        }

        response
    }
}
