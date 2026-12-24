//! Panels: strips along the edges of a region, and the central area left between them.
//!
//! Add side and top panels first, then the central panel, which takes what is left:
//!
//! ```
//! use pgui::prelude::*;
//!
//! fn window(ui: &mut Ui<'_>) {
//!     SidePanel::left(60.0).show(ui, |ui| ui.icon_button(Icon::Settings, "Settings"));
//!     CentralPanel::default().show(ui, |ui| ui.heading("Library"));
//! }
//! ```

use crate::containers::frame::Frame;
use crate::ui::{InnerResponse, Layout, Side, Ui};

/// A strip along one edge of the remaining region.
#[derive(Debug, Clone, Copy)]
#[must_use = "show it with `.show(ui, ...)`"]
pub struct SidePanel {
    side: Side,
    size: f32,
    frame: Frame,
    layout: Layout,
}

impl SidePanel {
    /// A panel `width` wide along the left edge.
    pub fn left(width: f32) -> Self {
        Self {
            side: Side::Left,
            size: width,
            frame: Frame::none(),
            layout: Layout::top_down(),
        }
    }

    /// A panel `width` wide along the right edge.
    pub fn right(width: f32) -> Self {
        Self {
            side: Side::Right,
            ..Self::left(width)
        }
    }

    /// A panel `height` tall along the top edge.
    pub fn top(height: f32) -> Self {
        Self {
            side: Side::Top,
            ..Self::left(height)
        }
    }

    /// A panel `height` tall along the bottom edge.
    pub fn bottom(height: f32) -> Self {
        Self {
            side: Side::Bottom,
            ..Self::left(height)
        }
    }

    /// Sets the panel's frame (none by default).
    pub fn frame(mut self, frame: Frame) -> Self {
        self.frame = frame;
        self
    }

    /// Sets how the contents are laid out (top to bottom by default).
    pub fn layout(mut self, layout: Layout) -> Self {
        self.layout = layout;
        self
    }

    /// Cuts the panel off its side of `ui` and shows it with the contents that `add` adds.
    pub fn show<R>(self, ui: &mut Ui<'_>, add: impl FnOnce(&mut Ui<'_>) -> R) -> InnerResponse<R> {
        let rect = ui.cut(self.side, self.size);
        self.frame.layout(self.layout).show_at(ui, rect, add)
    }
}

/// The region left after the panels.
#[derive(Debug, Clone, Copy)]
#[must_use = "show it with `.show(ui, ...)`"]
pub struct CentralPanel {
    frame: Frame,
    layout: Layout,
}

impl Default for CentralPanel {
    fn default() -> Self {
        Self {
            frame: Frame::none(),
            layout: Layout::top_down(),
        }
    }
}

impl CentralPanel {
    /// Sets the panel's frame (none by default).
    pub fn frame(mut self, frame: Frame) -> Self {
        self.frame = frame;
        self
    }

    /// Sets how the contents are laid out (top to bottom by default).
    pub fn layout(mut self, layout: Layout) -> Self {
        self.layout = layout;
        self
    }

    /// Shows the panel over everything left.
    pub fn show<R>(self, ui: &mut Ui<'_>, add: impl FnOnce(&mut Ui<'_>) -> R) -> InnerResponse<R> {
        let rect = ui.available_rect();
        self.frame.layout(self.layout).show_at(ui, rect, add)
    }
}
