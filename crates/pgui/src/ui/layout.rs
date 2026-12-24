//! The placement of widgets in a [`Ui`](crate::Ui).
//!
//! Layout is single-pass, like egui's: each widget asks for a size, the layout gives it a rectangle
//! at the cursor and moves the cursor on. A [`Layout`] is a main-axis direction, an alignment on
//! the cross axis and the gap between items.

use crate::{Rect, Vec2};

/// Placement along one axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Align {
    /// The left or top.
    #[default]
    Start,

    /// The middle.
    Center,

    /// The right or bottom.
    End,
}

impl Align {
    /// The start of a span of `size` inside `start..start + room` with this alignment.
    pub fn place(self, start: f32, room: f32, size: f32) -> f32 {
        match self {
            Self::Start => start,
            Self::Center => start + (room - size) * 0.5,
            Self::End => start + room - size,
        }
    }
}

/// Placement in both axes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Align2 {
    /// Horizontal placement.
    pub x: Align,

    /// Vertical placement.
    pub y: Align,
}

impl Align2 {
    /// The top-left corner.
    pub const LEFT_TOP: Self = Self {
        x: Align::Start,
        y: Align::Start,
    };

    /// Vertically centred on the left.
    pub const LEFT_CENTER: Self = Self {
        x: Align::Start,
        y: Align::Center,
    };

    /// Centred.
    pub const CENTER: Self = Self {
        x: Align::Center,
        y: Align::Center,
    };

    /// Vertically centred on the right.
    pub const RIGHT_CENTER: Self = Self {
        x: Align::End,
        y: Align::Center,
    };

    /// The top-right corner.
    pub const RIGHT_TOP: Self = Self {
        x: Align::End,
        y: Align::Start,
    };

    /// Horizontally centred at the top.
    pub const CENTER_TOP: Self = Self {
        x: Align::Center,
        y: Align::Start,
    };

    /// Horizontally centred at the bottom.
    pub const CENTER_BOTTOM: Self = Self {
        x: Align::Center,
        y: Align::End,
    };

    /// The bottom-left corner.
    pub const LEFT_BOTTOM: Self = Self {
        x: Align::Start,
        y: Align::End,
    };

    /// The bottom-right corner.
    pub const RIGHT_BOTTOM: Self = Self {
        x: Align::End,
        y: Align::End,
    };

    /// A rectangle of `size` placed inside `outer` with this alignment.
    pub fn place(self, outer: Rect, size: Vec2) -> Rect {
        Rect::new(
            self.x.place(outer.x, outer.w, size.x),
            self.y.place(outer.y, outer.h, size.y),
            size.x,
            size.y,
        )
    }
}

/// A side of a window or a region.
#[expect(missing_docs, reason = "there is nothing to add to the names")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

/// The main axis and its direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Direction {
    /// Items stack downwards.
    #[default]
    TopDown,

    /// Items stack upwards from the bottom.
    BottomUp,

    /// Items go to the right.
    LeftToRight,

    /// Items go to the left, starting at the right end.
    RightToLeft,
}

impl Direction {
    /// Whether the main axis is horizontal.
    pub fn is_horizontal(self) -> bool {
        matches!(self, Self::LeftToRight | Self::RightToLeft)
    }
}

/// The placement of items: direction, cross-axis alignment and spacing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    /// The main axis.
    pub direction: Direction,

    /// Placement across the main axis.
    pub cross_align: Align,

    /// Stretch items to fill the cross axis instead of aligning them.
    pub cross_justify: bool,

    /// The gap between items. `None` uses the style's item spacing.
    pub spacing: Option<f32>,
}

impl Default for Layout {
    fn default() -> Self {
        Self::top_down()
    }
}

impl Layout {
    /// A column from the top, left-aligned.
    pub const fn top_down() -> Self {
        Self {
            direction: Direction::TopDown,
            cross_align: Align::Start,
            cross_justify: false,
            spacing: None,
        }
    }

    /// A column from the bottom, left-aligned.
    pub const fn bottom_up() -> Self {
        Self {
            direction: Direction::BottomUp,
            ..Self::top_down()
        }
    }

    /// A row from the left, vertically centred.
    pub const fn left_to_right() -> Self {
        Self {
            direction: Direction::LeftToRight,
            cross_align: Align::Center,
            cross_justify: false,
            spacing: None,
        }
    }

    /// A row from the right, vertically centred.
    pub const fn right_to_left() -> Self {
        Self {
            direction: Direction::RightToLeft,
            ..Self::left_to_right()
        }
    }

    /// Sets the cross-axis alignment.
    #[must_use]
    pub const fn with_cross_align(mut self, align: Align) -> Self {
        self.cross_align = align;
        self
    }

    /// Stretches items across the cross axis.
    #[must_use]
    pub const fn with_cross_justify(mut self, justify: bool) -> Self {
        self.cross_justify = justify;
        self
    }

    /// Sets the gap between items.
    #[must_use]
    pub const fn with_spacing(mut self, spacing: f32) -> Self {
        self.spacing = Some(spacing);
        self
    }

    /// The rectangle for an item of `size` at `cursor`, inside the `region` the layout fills, and
    /// where the cursor moves after it (before spacing).
    pub(crate) fn place(&self, region: Rect, cursor: Vec2, size: Vec2) -> (Rect, Vec2) {
        let (width, height) = if self.cross_justify {
            if self.direction.is_horizontal() {
                (size.x, region.h)
            } else {
                (region.w, size.y)
            }
        } else {
            (size.x, size.y)
        };

        match self.direction {
            Direction::TopDown => {
                let x = self.cross_align.place(region.x, region.w, width);
                (
                    Rect::new(x, cursor.y, width, height),
                    Vec2::new(cursor.x, cursor.y + height),
                )
            }
            Direction::BottomUp => {
                let x = self.cross_align.place(region.x, region.w, width);
                let y = cursor.y - height;
                (Rect::new(x, y, width, height), Vec2::new(cursor.x, y))
            }
            Direction::LeftToRight => {
                let y = self.cross_align.place(region.y, region.h, height);
                (
                    Rect::new(cursor.x, y, width, height),
                    Vec2::new(cursor.x + width, cursor.y),
                )
            }
            Direction::RightToLeft => {
                let y = self.cross_align.place(region.y, region.h, height);
                let x = cursor.x - width;
                (Rect::new(x, y, width, height), Vec2::new(x, cursor.y))
            }
        }
    }

    /// The starting position of the cursor inside `region`.
    pub(crate) fn start(&self, region: Rect) -> Vec2 {
        match self.direction {
            Direction::TopDown | Direction::LeftToRight => region.origin(),
            Direction::BottomUp => Vec2::new(region.x, region.bottom()),
            Direction::RightToLeft => Vec2::new(region.right(), region.y),
        }
    }

    /// The room left along the main axis and across it, from `cursor` to the far edge of `region`.
    pub(crate) fn available(&self, region: Rect, cursor: Vec2) -> Vec2 {
        match self.direction {
            Direction::TopDown => Vec2::new(region.w, region.bottom() - cursor.y),
            Direction::BottomUp => Vec2::new(region.w, cursor.y - region.y),
            Direction::LeftToRight => Vec2::new(region.right() - cursor.x, region.h),
            Direction::RightToLeft => Vec2::new(cursor.x - region.x, region.h),
        }
        .max_zero()
    }

    /// Moves `cursor` on by `amount` along the main axis.
    pub(crate) fn advance(&self, cursor: Vec2, amount: f32) -> Vec2 {
        match self.direction {
            Direction::TopDown => Vec2::new(cursor.x, cursor.y + amount),
            Direction::BottomUp => Vec2::new(cursor.x, cursor.y - amount),
            Direction::LeftToRight => Vec2::new(cursor.x + amount, cursor.y),
            Direction::RightToLeft => Vec2::new(cursor.x - amount, cursor.y),
        }
    }
}

trait MaxZero {
    fn max_zero(self) -> Self;
}

impl MaxZero for Vec2 {
    fn max_zero(self) -> Self {
        Self::new(self.x.max(0.0), self.y.max(0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REGION: Rect = Rect::new(10.0, 10.0, 200.0, 100.0);

    #[test]
    fn columns_stack_and_align() {
        let layout = Layout::top_down().with_cross_align(Align::Center);
        let (rect, next) = layout.place(REGION, layout.start(REGION), Vec2::new(50.0, 20.0));

        assert_eq!(rect, Rect::new(85.0, 10.0, 50.0, 20.0));
        assert_eq!(next, Vec2::new(10.0, 30.0));
    }

    #[test]
    fn right_to_left_rows_grow_from_the_right_edge() {
        let layout = Layout::right_to_left();
        let (rect, next) = layout.place(REGION, layout.start(REGION), Vec2::new(40.0, 20.0));

        assert_eq!(rect, Rect::new(170.0, 50.0, 40.0, 20.0));
        assert_eq!(next.x, 170.0);
        assert_eq!(layout.available(REGION, next).x, 160.0);
    }

    #[test]
    fn justified_items_fill_the_cross_axis() {
        let layout = Layout::top_down().with_cross_justify(true);
        let (rect, _) = layout.place(REGION, layout.start(REGION), Vec2::new(10.0, 30.0));

        assert_eq!(rect.w, REGION.w);
    }
}
