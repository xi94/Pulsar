//! The arrow at the end of a button that opens a list.

use crate::ui::{Painter, Pointing};
use crate::{Color, Rect, Vec2};

/// The size of the arrow, and its distance from the content before it.
#[derive(Debug, Clone, Copy)]
pub(super) struct ListArrow {
    pub(super) size: Vec2,
    pub(super) gap: f32,
}

impl ListArrow {
    /// The width that the arrow takes from the button's contents.
    pub(super) fn width(self) -> f32 {
        self.gap + self.size.x
    }

    /// Takes the room for the arrow from the end of `content` and returns where the arrow goes.
    pub(super) fn split_from(self, content: &mut Rect) -> Rect {
        let place = content
            .split_right(self.size.x)
            .centered(self.size.x, self.size.y);

        content.split_right(self.gap);
        place
    }
}

/// Draws the arrow at `place`. It points to where the list goes with the next click.
pub(super) fn paint_list_arrow(painter: &mut Painter<'_>, place: Rect, is_open: bool, ink: Color) {
    const STROKE: f32 = 1.5;

    let pointing = if is_open {
        Pointing::Up
    } else {
        Pointing::Down
    };

    painter.chevron(place, pointing, STROKE, ink);
}
