//! [`Grid`]: uniform items in as many columns as fit, drawn only when visible.
//!
//! Card libraries, galleries and tile pickers are grids of same-sized items. The grid works out the
//! column count from a minimum item width, stretches the items to fill the row as far as they may
//! grow, and skips items outside the clip rectangle, so a scroll area over thousands of items costs
//! only what is visible.

use std::hash::Hash;

use crate::ui::{Id, Layout, Response, Ui};
use crate::{Rect, Vec2};

/// The geometry a grid settled on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridLayout {
    /// The number of items in a row.
    pub columns: usize,

    /// The width of each item.
    pub item_width: f32,

    /// The height of each item.
    pub item_height: f32,

    /// The space between columns.
    pub gap: f32,

    /// The space between rows.
    pub row_gap: f32,
}

impl GridLayout {
    /// The rectangle of item `index`, relative to the grid's top-left corner.
    pub fn item_rect(&self, index: usize) -> Rect {
        let column = index % self.columns;
        let row = index / self.columns;
        Rect::new(
            column as f32 * (self.item_width + self.gap),
            row as f32 * (self.item_height + self.row_gap),
            self.item_width,
            self.item_height,
        )
    }

    /// The item whose place is nearest to `corner`, the top-left corner of something being dragged.
    /// The result can lie past the last item.
    pub(crate) fn nearest_item(&self, corner: Vec2) -> usize {
        let last_column = self.columns.saturating_sub(1) as f32;
        let column = (corner.x / (self.item_width + self.gap)).round();
        let row = (corner.y / (self.item_height + self.row_gap)).round();

        row.max(0.0) as usize * self.columns + column.clamp(0.0, last_column) as usize
    }

    /// The height of the grid with `count` items.
    pub fn height(&self, count: usize) -> f32 {
        let rows = count.div_ceil(self.columns.max(1));
        if rows == 0 {
            0.0
        } else {
            rows as f32 * (self.item_height + self.row_gap) - self.row_gap
        }
    }
}

/// Same-sized items in as many columns as fit.
#[derive(Debug, Clone, Copy)]
#[must_use = "show it with `.show(ui, ...)`"]
pub struct Grid {
    id: Id,
    min_item_width: f32,
    max_item_width: f32,
    item_height: f32,
    gap: f32,
    row_gap: Option<f32>,
    max_columns: usize,

    /// The number of items to spread over the rows evenly.
    balanced: Option<usize>,
}

impl Grid {
    /// A grid of items at least `min_item_width` wide and `item_height` tall.
    pub fn new(id_salt: impl Hash, min_item_width: f32, item_height: f32) -> Self {
        Self {
            id: Id::new(id_salt),
            min_item_width,
            max_item_width: f32::INFINITY,
            item_height,
            gap: 12.0,
            row_gap: None,
            max_columns: usize::MAX,
            balanced: None,
        }
    }

    /// Sets the space between items, 12 by default.
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /// Sets another space between rows than between columns.
    pub fn row_gap(mut self, gap: f32) -> Self {
        self.row_gap = Some(gap);
        self
    }

    /// Sets how far items grow to fill a row. Space they leave stays empty at its end.
    pub fn max_item_width(mut self, width: f32) -> Self {
        self.max_item_width = width.max(self.min_item_width);
        self
    }

    /// Sets how many columns there are at most, however much room there is.
    pub fn max_columns(mut self, columns: usize) -> Self {
        self.max_columns = columns.max(1);
        self
    }

    /// Spreads `count` items evenly, so that none is left alone in the last row. Five of them that
    /// do not fit next to each other are shown as three and two.
    pub fn balanced(mut self, count: usize) -> Self {
        self.balanced = Some(count);
        self
    }

    /// Computes the layout of a grid that is `width` wide.
    pub fn layout_for(&self, width: f32) -> GridLayout {
        let fits = ((width + self.gap) / (self.min_item_width + self.gap))
            .floor()
            .max(1.0) as usize;

        let mut columns = fits.min(self.max_columns);
        if let Some(count) = self.balanced.filter(|&count| count > 0) {
            let rows = count.div_ceil(columns);
            columns = count.div_ceil(rows);
        }

        // Whole pixels, so the edges of every column are equally crisp.
        let gaps = self.gap * (columns as f32 - 1.0);
        let share = (width - gaps) / columns as f32;
        let item_width = share.min(self.max_item_width).floor().max(0.0);

        GridLayout {
            columns,
            item_width,
            item_height: self.item_height,
            gap: self.gap,
            row_gap: self.row_gap.unwrap_or(self.gap),
        }
    }

    /// Shows `count` items, calling `item` with each visible item's index in a `Ui` covering it.
    pub fn show(
        self,
        ui: &mut Ui<'_>,
        count: usize,
        mut item: impl FnMut(&mut Ui<'_>, usize),
    ) -> Response {
        let available = ui.available_rect();
        let layout = self.layout_for(available.w);
        let origin = available.origin();
        let size = Vec2::new(available.w, layout.height(count));
        let area = ui.allocate_space(size);
        let id = ui.make_id(("grid", self.id));

        for index in 0..count {
            let rect = layout.item_rect(index).translate(origin);
            if !ui.is_visible(rect) {
                continue;
            }

            let mut cell = ui.child(rect, Layout::top_down().with_cross_justify(true));
            cell.push_id(index, |cell| item(cell, index));
        }

        Response::inert(id, area)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_fill_the_width() {
        let layout = Grid::new("cards", 210.0, 280.0).gap(12.0).layout_for(900.0);

        assert_eq!(layout.columns, 4);
        assert_eq!(layout.item_width, 216.0);
        assert_eq!(
            layout.item_rect(5),
            Rect::new(layout.item_width + 12.0, 292.0, layout.item_width, 280.0)
        );

        assert_eq!(layout.height(5), 572.0);
    }

    #[test]
    fn balanced_items_leave_none_alone() {
        let grid = Grid::new("banners", 100.0, 80.0).gap(10.0).balanced(5);

        assert_eq!(grid.layout_for(540.0).columns, 5);
        assert_eq!(grid.layout_for(530.0).columns, 3);
        assert_eq!(grid.layout_for(210.0).columns, 2);
        assert_eq!(grid.layout_for(100.0).columns, 1);
    }

    #[test]
    fn items_grow_no_further_than_their_maximum() {
        let grid = Grid::new("cards", 200.0, 100.0)
            .gap(10.0)
            .max_item_width(230.0);

        // One column that is too narrow, one with room to spare, and two that fill the width.
        assert_eq!(grid.layout_for(180.0).item_width, 180.0);
        assert_eq!(grid.layout_for(390.0).item_width, 230.0);
        assert_eq!(grid.layout_for(440.0).item_width, 215.0);

        let spread = grid.layout_for(600.0);
        assert_eq!(spread.columns, 2);
        assert_eq!(spread.item_rect(1), Rect::new(240.0, 0.0, 230.0, 100.0));
    }

    #[test]
    fn narrow_space_still_has_one_column() {
        assert_eq!(Grid::new("cards", 210.0, 10.0).layout_for(100.0).columns, 1);
    }
}
