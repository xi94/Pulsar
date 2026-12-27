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
//!
//! The central panel and the ones at the sides scroll when there is more in them than fits.

use crate::containers::{Frame, ScrollArea};
use crate::ui::{Id, InnerResponse, Layout, Side, Ui};
use crate::{Margin, Rect};

/// The space around what is in the central panel.
const MARGIN: f32 = 20.0;

/// The most space between the contents and the scroll bar. With the usual margin, the bar is then
/// clear of the window's edge, where dragging resizes the window.
const BAR_GAP: f32 = 4.0;

/// A strip along one edge of the remaining region.
#[derive(Debug, Clone, Copy)]
#[must_use = "show it with `.show(ui, ...)`"]
pub struct SidePanel {
    side: Side,
    size: f32,
    body: Body,
}

impl SidePanel {
    /// A panel `width` wide along the left edge.
    pub fn left(width: f32) -> Self {
        Self {
            side: Side::Left,
            size: width,
            body: Body::default(),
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
        .without_scrolling()
    }

    /// A panel `height` tall along the bottom edge.
    pub fn bottom(height: f32) -> Self {
        Self {
            side: Side::Bottom,
            ..Self::left(height)
        }
        .without_scrolling()
    }

    /// Sets the panel's frame (none by default).
    pub fn frame(mut self, frame: Frame) -> Self {
        self.body.frame = frame;
        self
    }

    /// Sets how the contents are laid out (top to bottom by default).
    pub fn layout(mut self, layout: Layout) -> Self {
        self.body.layout = layout;
        self
    }

    /// Keeps the contents where they are when there are too many, for a panel that divides its room
    /// itself.
    pub fn without_scrolling(mut self) -> Self {
        self.body.scrolls = false;
        self
    }

    /// Cuts the panel off its side of `ui` and shows it with the contents that `add` adds.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # fn show(ui: &mut Ui<'_>) {
    /// SidePanel::left(200.0).show(ui, |ui| ui.heading("Folders"));
    /// CentralPanel::default().show(ui, |ui| ui.label("Files"));
    /// # }
    /// ```
    #[track_caller]
    pub fn show<R>(self, ui: &mut Ui<'_>, add: impl FnOnce(&mut Ui<'_>) -> R) -> InnerResponse<R> {
        let area = ui.cut(self.side, self.size);
        self.body.show(ui, area, Id::of_caller(), add)
    }
}

/// The region left after the panels. Most windows have nothing else.
#[derive(Debug, Clone, Copy)]
#[must_use = "show it with `.show(ui, ...)`"]
pub struct CentralPanel {
    body: Body,
}

impl Default for CentralPanel {
    fn default() -> Self {
        Self {
            body: Body {
                frame: Frame::none().margin(Margin::same(MARGIN)),
                ..Body::default()
            },
        }
    }
}

impl CentralPanel {
    /// Sets the panel's frame. It has no background and a margin of 20 pixels by default.
    pub fn frame(mut self, frame: Frame) -> Self {
        self.body.frame = frame;
        self
    }

    /// Sets how the contents are laid out (top to bottom by default).
    pub fn layout(mut self, layout: Layout) -> Self {
        self.body.layout = layout;
        self
    }

    /// Keeps the contents where they are when there are too many, for a page that divides its room
    /// itself.
    pub fn without_scrolling(mut self) -> Self {
        self.body.scrolls = false;
        self
    }

    /// Shows the panel over everything left.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # fn show(ui: &mut Ui<'_>) {
    /// CentralPanel::default().show(ui, |ui| {
    ///     ui.heading("Hello");
    ///     ui.label("Everything in the window goes here.");
    /// });
    /// # }
    /// ```
    #[track_caller]
    pub fn show<R>(self, ui: &mut Ui<'_>, add: impl FnOnce(&mut Ui<'_>) -> R) -> InnerResponse<R> {
        let area = ui.available_rect();
        self.body.show(ui, area, Id::of_caller(), add)
    }
}

/// What the panels have in common: a frame around contents that scroll once they are too tall.
#[derive(Debug, Clone, Copy)]
struct Body {
    frame: Frame,
    layout: Layout,
    scrolls: bool,
}

impl Default for Body {
    fn default() -> Self {
        Self {
            frame: Frame::none(),
            layout: Layout::top_down(),
            scrolls: true,
        }
    }
}

impl Body {
    fn show<R>(
        self,
        ui: &mut Ui<'_>,
        area: Rect,
        id_salt: Id,
        add: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> InnerResponse<R> {
        let frame = self.frame.layout(self.layout);
        if !self.scrolls {
            return frame.show_at(ui, area, add);
        }

        frame.show_at(ui, area, |ui| {
            let inside = ui.max_rect();
            let margin = [
                inside.x - area.x,
                inside.y - area.y,
                area.right() - inside.right(),
                area.bottom() - inside.bottom(),
            ]
            .into_iter()
            .fold(f32::INFINITY, f32::min);

            // The bar is in the margin beside the contents, which go through the margin above and
            // below.
            let bar = bar_beside(inside, area.right(), ui.style().spacing.scrollbar_width);

            ScrollArea::vertical()
                .id_salt(id_salt)
                .layout(self.layout)
                .bar(bar)
                .bleed(margin)
                .unclipped_when_fitting()
                .show(ui, add)
                .inner
        })
    }
}

/// The place for a scroll bar between `contents` and the panel's `right` edge. It covers the
/// contents only if the margin is narrower than the bar.
fn bar_beside(contents: Rect, right: f32, width: f32) -> Rect {
    let spare = right - contents.right() - width;
    let gap = if spare < 0.0 {
        spare
    } else {
        (spare * 0.5).min(BAR_GAP)
    };

    Rect::new(contents.right() + gap, contents.y, width, contents.h)
}
