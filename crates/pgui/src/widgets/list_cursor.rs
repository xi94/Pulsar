//! The highlighted row of a list that both the arrow keys and the pointer move.

use crate::Vec2;
use crate::input::Key;
use crate::ui::Ui;

/// The highlighted row of a list that both the arrow keys and the pointer move.
///
/// The pointer takes the highlight only by moving, so a list that opens under a resting pointer
/// keeps its own choice.
///
/// ```
/// use pgui::prelude::*;
/// use pgui::widgets::ListCursor;
///
/// fn results(ui: &mut Ui<'_>, cursor: &mut ListCursor, names: &[&str]) {
///     const PAGE: usize = 8;
///     cursor.take_keys(ui, names.len(), PAGE);
///
///     for (row, name) in names.iter().enumerate() {
///         let response = ui.menu_item(*name);
///
///         if response.hovered() {
///             cursor.point_at(ui, row);
///         }
///     }
/// }
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ListCursor {
    row: usize,
}

impl ListCursor {
    /// Starts with `row` highlighted.
    pub fn at(row: usize) -> Self {
        Self { row }
    }

    /// The highlighted row.
    pub fn row(self) -> usize {
        self.row
    }

    /// Moves to the row under the pointer, if the pointer moved in this frame.
    pub fn point_at(&mut self, ui: &Ui<'_>, row: usize) {
        if ui.input().pointer.delta != Vec2::ZERO {
            self.row = row;
        }
    }

    /// Answers the arrow and page keys in a list of `count` rows, of which `page` are visible.
    /// Returns whether the cursor moved.
    pub fn take_keys(&mut self, ui: &mut Ui<'_>, count: usize, page: usize) -> bool {
        let last = count.saturating_sub(1);
        let before = self.row.min(last);
        let input = ui.input_mut();

        self.row = before;
        while input.consume_key(Key::Up) {
            self.row = self.row.saturating_sub(1);
        }

        while input.consume_key(Key::Down) {
            self.row = (self.row + 1).min(last);
        }

        while input.consume_key(Key::PageUp) {
            self.row = self.row.saturating_sub(page);
        }

        while input.consume_key(Key::PageDown) {
            self.row = (self.row + page).min(last);
        }

        self.row != before
    }
}
