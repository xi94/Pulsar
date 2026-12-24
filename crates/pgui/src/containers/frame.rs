//! [`Frame`]: a background and padding around a group of widgets.

use crate::style::{GlassSurface, visuals};
use crate::ui::{Id, InnerResponse, Layout, Sense, Ui};
use crate::{Color, CornerRadii, Rect, Vec2};

/// Space around the four sides of something.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[expect(
    missing_docs,
    reason = "each is the space on the side it is named after"
)]
pub struct Margin {
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
}

impl Margin {
    /// The same margin on every side.
    pub const fn same(amount: f32) -> Self {
        Self {
            left: amount,
            right: amount,
            top: amount,
            bottom: amount,
        }
    }

    /// `x` on the left and right, `y` on the top and bottom.
    pub const fn symmetric(x: f32, y: f32) -> Self {
        Self {
            left: x,
            right: x,
            top: y,
            bottom: y,
        }
    }

    /// The left and the right margin together.
    pub fn horizontal(self) -> f32 {
        self.left + self.right
    }

    /// The top and the bottom margin together.
    pub fn vertical(self) -> f32 {
        self.top + self.bottom
    }

    /// `rect` shrunk by the margin.
    pub fn shrink(self, rect: Rect) -> Rect {
        Rect::new(
            rect.x + self.left,
            rect.y + self.top,
            (rect.w - self.horizontal()).max(0.0),
            (rect.h - self.vertical()).max(0.0),
        )
    }
}

/// The fill of a [`Frame`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FrameFill {
    /// Nothing.
    None,

    /// A solid colour, with an optional hairline edge of the text colour at this share.
    Solid(Color, f32),

    /// A card: glass and a hairline that firms on hover.
    Card,

    /// A glass panel of the given kind with a hairline edge.
    Glass(GlassSurface),

    /// A menu or popup surface.
    Popup,

    /// A glass strip along the window's left edge, with a line where the page begins.
    Rail,
}

/// Padding and a background around a group of widgets. The background is sized to the contents
/// after they are laid out.
///
/// ```
/// use pgui::prelude::*;
///
/// fn track_card(ui: &mut Ui<'_>, title: &str, artist: &str) {
///     Frame::card().show(ui, |ui| {
///         ui.strong(title);
///         ui.weak(artist);
///     });
/// }
/// ```
#[derive(Debug, Clone, Copy)]
#[must_use = "show it with `.show(ui, ...)`"]
pub struct Frame {
    fill: FrameFill,
    margin: Margin,
    radius: Option<f32>,
    size: Option<Vec2>,
    fill_width: bool,
    sense: Sense,
    id_salt: Option<Id>,
    layout: Layout,
}

impl Frame {
    /// No background or padding: just a group.
    pub fn none() -> Self {
        Self {
            fill: FrameFill::None,
            margin: Margin::default(),
            radius: None,
            size: None,
            fill_width: true,
            sense: Sense::HOVER,
            id_salt: None,
            layout: Layout::top_down(),
        }
    }

    /// A card with hover feedback.
    pub fn card() -> Self {
        Self {
            fill: FrameFill::Card,
            margin: Margin::same(12.0),
            ..Self::none()
        }
    }

    /// A glass panel.
    pub fn panel() -> Self {
        Self {
            fill: FrameFill::Glass(GlassSurface::Panel),
            margin: Margin::same(12.0),
            ..Self::none()
        }
    }

    /// The strip beside a page that holds a [`Rail`](crate::widgets::Rail).
    pub fn rail() -> Self {
        Self {
            fill: FrameFill::Rail,
            ..Self::none()
        }
    }

    /// A group of settings rows: a faint rounded surface without padding.
    pub fn group() -> Self {
        Self {
            fill: FrameFill::Glass(GlassSurface::Card),
            ..Self::none()
        }
    }

    /// A popup surface.
    pub fn popup() -> Self {
        Self {
            fill: FrameFill::Popup,
            margin: Margin::same(5.0),
            ..Self::none()
        }
    }

    /// Sets what the frame is filled with.
    pub fn fill(mut self, fill: FrameFill) -> Self {
        self.fill = fill;
        self
    }

    /// Sets the padding inside the frame.
    pub fn margin(mut self, margin: Margin) -> Self {
        self.margin = margin;
        self
    }

    /// Sets the designed corner radius (the style's card radius by default).
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = Some(radius);
        self
    }

    /// Makes the frame exactly `size`, whatever its contents.
    pub fn size(mut self, size: Vec2) -> Self {
        self.size = Some(size);
        self
    }

    /// Fits the frame to its contents' width instead of filling the available width.
    pub fn fit_width(mut self) -> Self {
        self.fill_width = false;
        self
    }

    /// Makes the whole frame clickable (or draggable). Its response reports it.
    pub fn sense(mut self, sense: Sense) -> Self {
        self.sense = sense;
        self
    }

    /// Gives the frame a stable id for its hover fade and response.
    pub fn id_salt(mut self, salt: impl std::hash::Hash) -> Self {
        self.id_salt = Some(Id::new(salt));
        self
    }

    /// Sets how the contents are laid out (top to bottom by default).
    pub fn layout(mut self, layout: Layout) -> Self {
        self.layout = layout;
        self
    }

    /// Shows the frame with `add` laying out its contents.
    pub fn show<R>(self, ui: &mut Ui<'_>, add: impl FnOnce(&mut Ui<'_>) -> R) -> InnerResponse<R> {
        if let Some(size) = self.size {
            let region = ui.allocate_space(size);
            self.show_in(ui, region, true, add)
        } else {
            let region = ui.available_rect();
            let shown = self.show_in(ui, region, false, add);
            ui.advance_past(shown.response.rect);
            shown
        }
    }

    /// Shows the frame filling exactly `rect`, without moving the cursor. Panels use this.
    pub fn show_at<R>(
        self,
        ui: &mut Ui<'_>,
        rect: Rect,
        add: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> InnerResponse<R> {
        self.show_in(ui, rect, true, add)
    }

    fn show_in<R>(
        self,
        ui: &mut Ui<'_>,
        region: Rect,
        exact: bool,
        add: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> InnerResponse<R> {
        let id = match self.id_salt {
            Some(salt) => ui.make_id(("frame", salt)),
            None => ui.next_auto_id(),
        };

        let hit = (self.sense != Sense::HOVER).then(|| ui.reserve_interaction());
        let background = ui.reserve_background();
        let content = self.margin.shrink(region);
        let (inner, used) = {
            let mut child = ui.child(content, self.layout);
            let inner = add(&mut child);
            (inner, child.min_rect())
        };

        let rect = if exact {
            region
        } else {
            let width = if self.fill_width {
                region.w
            } else {
                (used.right() - region.x + self.margin.right).max(self.margin.horizontal())
            };

            let height =
                (used.bottom() - region.y + self.margin.bottom).max(self.margin.vertical());

            Rect::new(region.x, region.y, width, height)
        };

        let response = match hit {
            Some(hit) => ui.fill_interaction(hit, rect, id, self.sense),
            None => ui.hover_response(rect, id),
        };

        let hover = if self.fill == FrameFill::Card {
            ui.ctx_mut()
                .animate_bool(id.with("hover"), response.contains_pointer)
        } else {
            0.0
        };

        let radius = self.radius.unwrap_or(ui.style().radii.card);
        let fill = self.fill;
        ui.fill_background(background, |painter| match fill {
            FrameFill::None => {}
            FrameFill::Solid(color, edge) => {
                painter.rect(rect, radius, color);
                if edge > 0.0 {
                    let theme = *painter.theme();
                    painter.outline(rect, radius, 1.0, theme.tint(edge));
                }
            }
            FrameFill::Card => visuals::card_surface(painter, rect, radius, hover),
            FrameFill::Glass(surface) => {
                let theme = *painter.theme();
                let radii = painter.radii(radius);
                painter.glass(rect, radii, surface);
                painter.outline_with_radii(rect, radii, 1.0, theme.tint(visuals::HAIR));
            }
            FrameFill::Popup => visuals::popup_surface(painter, rect, radius, 1.0),
            FrameFill::Rail => {
                let seam = painter.theme().separator;
                painter.glass(rect, CornerRadii::default(), GlassSurface::Panel);
                painter.vline(rect.right() - 1.0, rect.y, rect.bottom(), seam);
            }
        });

        InnerResponse { inner, response }
    }
}
