//! Title-bar and frame behaviour for windows that draw their own chrome.
//!
//! Without a system frame a window loses dragging, double-click to maximize and edge resizing.
//! [`WindowChrome`] restores them. The application offers it every input event twice: before the
//! widgets, so resize borders win over whatever is under them, and after, so a title-bar press that
//! no widget claimed (a button, a search field) moves the window.

use std::time::Instant;

use winit::window::{CursorIcon, ResizeDirection};

use crate::Vec2;
use crate::input::{CursorKind, InputEvent};
use crate::platform::DOUBLE_CLICK_TIME;
use crate::platform::window::Window;

/// The width of the resize border inside the window's edge, in logical pixels. Matches the
/// invisible frame Windows gives framed windows at 100 % scaling.
const RESIZE_BORDER: f32 = 8.0;

/// Corners are easier to grab than edges: this much along each side counts as the corner.
const RESIZE_CORNER: f32 = 16.0;

/// The distance the pointer may move between the clicks of a double-click, in logical pixels.
const DOUBLE_CLICK_SLOP: f32 = 4.0;

/// An edge or corner a window can be resized from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum ResizeEdge {
    Top,
    Bottom,
    Left,
    Right,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl ResizeEdge {
    /// The edge under `point` in a window of `size`, or `None` away from the border.
    pub(crate) fn at(point: Vec2, size: Vec2) -> Option<Self> {
        let near_left = point.x < RESIZE_BORDER;
        let near_right = point.x >= size.x - RESIZE_BORDER;
        let near_top = point.y < RESIZE_BORDER;
        let near_bottom = point.y >= size.y - RESIZE_BORDER;

        let corner_left = point.x < RESIZE_CORNER;
        let corner_right = point.x >= size.x - RESIZE_CORNER;
        let corner_top = point.y < RESIZE_CORNER;
        let corner_bottom = point.y >= size.y - RESIZE_CORNER;

        let edge = if (near_top && corner_left) || (near_left && corner_top) {
            Self::TopLeft
        } else if (near_top && corner_right) || (near_right && corner_top) {
            Self::TopRight
        } else if (near_bottom && corner_left) || (near_left && corner_bottom) {
            Self::BottomLeft
        } else if (near_bottom && corner_right) || (near_right && corner_bottom) {
            Self::BottomRight
        } else if near_top {
            Self::Top
        } else if near_bottom {
            Self::Bottom
        } else if near_left {
            Self::Left
        } else if near_right {
            Self::Right
        } else {
            return None;
        };

        Some(edge)
    }

    pub(crate) fn direction(self) -> ResizeDirection {
        match self {
            Self::Top => ResizeDirection::North,
            Self::Bottom => ResizeDirection::South,
            Self::Left => ResizeDirection::West,
            Self::Right => ResizeDirection::East,
            Self::TopLeft => ResizeDirection::NorthWest,
            Self::TopRight => ResizeDirection::NorthEast,
            Self::BottomLeft => ResizeDirection::SouthWest,
            Self::BottomRight => ResizeDirection::SouthEast,
        }
    }

    pub(crate) fn cursor(self) -> CursorIcon {
        match self {
            Self::Top | Self::Bottom => CursorIcon::NsResize,
            Self::Left | Self::Right => CursorIcon::EwResize,
            Self::TopLeft | Self::BottomRight => CursorIcon::NwseResize,
            Self::TopRight | Self::BottomLeft => CursorIcon::NeswResize,
        }
    }
}

/// Gives a frameless window its title-bar and border behaviour back.
#[derive(Debug, Clone)]
pub(crate) struct WindowChrome {
    title_bar_height: f32,
    hovered_edge: Option<ResizeEdge>,
    last_title_click: Option<(Instant, Vec2)>,
}

impl WindowChrome {
    /// Chrome for a title bar `title_bar_height` logical pixels tall.
    pub(crate) fn new(title_bar_height: f32) -> Self {
        Self {
            title_bar_height,
            hovered_edge: None,
            last_title_click: None,
        }
    }

    /// Whether the pointer is over a resize border, where widgets should not show hover effects.
    pub(crate) fn is_over_resize_border(&self) -> bool {
        self.hovered_edge.is_some()
    }

    /// Offers `event` to the window frame before the widgets see it. Returns `true` when the frame
    /// used it (the pointer is on a resize border) and the widgets must not get it.
    pub(crate) fn before_widgets(&mut self, window: &Window, event: &InputEvent) -> bool {
        match *event {
            InputEvent::PointerMove { position } => self.track_border(window, position),
            InputEvent::PointerLeave => {
                self.hovered_edge = None;
                false
            }
            InputEvent::PointerDown { .. } => match self.hovered_edge {
                Some(edge) => {
                    window.drag_resize(edge);
                    true
                }
                None => false,
            },
            _ => false,
        }
    }

    /// Offers `event` to the window frame after the widgets, where `used` says whether a widget
    /// used it. A press in the title bar that no widget claimed moves the window, and a
    /// double-click there maximizes it. Returns `true` when the frame used the event.
    pub(crate) fn after_widgets(
        &mut self,
        window: &Window,
        event: &InputEvent,
        used: bool,
    ) -> bool {
        let InputEvent::PointerDown { position, .. } = *event else {
            return false;
        };

        if used || position.y >= self.title_bar_height {
            self.last_title_click = None;
            return false;
        }

        if self.is_double_click(position) {
            self.last_title_click = None;
            window.toggle_maximized();
        } else {
            self.last_title_click = Some((Instant::now(), position));
            window.drag_move();
        }

        true
    }

    fn track_border(&mut self, window: &Window, position: Vec2) -> bool {
        let edge = if window.needs_resize_borders() && !window.is_maximized() {
            ResizeEdge::at(position, window.size())
        } else {
            None
        };

        let was_over = self.hovered_edge.is_some();
        self.hovered_edge = edge;

        if let Some(edge) = edge {
            window.set_resize_cursor(edge);
            return true;
        }

        // Leaving the border: the widgets set their own cursor again on the next frame.
        if was_over {
            window.set_cursor(CursorKind::Arrow);
        }

        false
    }

    fn is_double_click(&self, position: Vec2) -> bool {
        self.last_title_click.is_some_and(|(time, first)| {
            time.elapsed() <= DOUBLE_CLICK_TIME
                && (position.x - first.x).abs() <= DOUBLE_CLICK_SLOP
                && (position.y - first.y).abs() <= DOUBLE_CLICK_SLOP
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Vec2 = Vec2::new(800.0, 600.0);

    #[test]
    fn interior_points_are_not_borders() {
        assert_eq!(ResizeEdge::at(Vec2::new(400.0, 300.0), SIZE), None);
    }

    #[test]
    fn edges_and_corners_are_found() {
        assert_eq!(
            ResizeEdge::at(Vec2::new(400.0, 2.0), SIZE),
            Some(ResizeEdge::Top)
        );

        assert_eq!(
            ResizeEdge::at(Vec2::new(799.0, 300.0), SIZE),
            Some(ResizeEdge::Right)
        );

        assert_eq!(
            ResizeEdge::at(Vec2::new(2.0, 2.0), SIZE),
            Some(ResizeEdge::TopLeft)
        );

        assert_eq!(
            ResizeEdge::at(Vec2::new(2.0, 590.0), SIZE),
            Some(ResizeEdge::BottomLeft)
        );
    }

    #[test]
    fn corners_extend_along_the_edges() {
        assert_eq!(
            ResizeEdge::at(Vec2::new(12.0, 2.0), SIZE),
            Some(ResizeEdge::TopLeft)
        );

        assert_eq!(
            ResizeEdge::at(Vec2::new(797.0, 590.0), SIZE),
            Some(ResizeEdge::BottomRight)
        );
    }
}
