//! A picture along the top of a panel, with text over it.

use crate::color::to_alpha;
use crate::geometry::lerp;
use crate::graphics::{Gradient, Texture, UvRect};
use crate::ui::{Layout, Painter, Ui};
use crate::{Color, CornerRadii, Rect, Vec2};

/// How much of the picture shows where it does not fade.
const OPACITY: f32 = 0.85;

/// How much of the picture is left at a share of the way across or down it.
type Falloff = &'static [(f32, f32)];

const EVEN: Falloff = &[(0.0, 1.0), (1.0, 1.0)];
const TOWARD_BOTTOM: Falloff = &[(0.0, 1.0), (0.55, 0.45), (1.0, 0.0)];
const TOWARD_LEFT: Falloff = &[(0.0, 0.0), (0.34, 0.0), (0.72, 0.45), (1.0, 0.85)];
const ABOVE_FLOOR: Falloff = &[(0.0, 1.0), (0.6, 1.0), (1.0, 0.0)];

/// A wide picture along the top of a panel. It fades into the panel, so text over it stays
/// readable.
///
/// ```
/// use pgui::prelude::*;
///
/// fn album(ui: &mut Ui<'_>, cover: Option<Texture>, title: &str) {
///     const HEIGHT: f32 = 92.0;
///
///     Banner::new(cover).focus(Vec2::new(0.5, 0.3)).show(ui, HEIGHT, |ui| {
///         ui.with_layout(Layout::bottom_up(), |ui| {
///             ui.add(Label::new(title).over_picture());
///         });
///     });
/// }
/// ```
#[derive(Debug, Clone, Copy)]
#[must_use = "show it with `.show(ui, ...)`"]
pub struct Banner {
    picture: Option<Texture>,
    focus: Vec2,
    across: Falloff,
    down: Falloff,
    radii: CornerRadii,
}

impl Banner {
    /// A picture that fades out toward its bottom. Without one, only the contents show.
    pub fn new(picture: Option<Texture>) -> Self {
        Self {
            picture,
            focus: Vec2::new(0.5, 0.5),
            across: EVEN,
            down: TOWARD_BOTTOM,
            radii: CornerRadii::SQUARE,
        }
    }

    /// Fades the picture out toward the left, for a banner with its text there.
    pub fn fading_left(mut self) -> Self {
        self.across = TOWARD_LEFT;
        self.down = ABOVE_FLOOR;
        self
    }

    /// Picks the part that shows when the picture has another shape than the banner, from 0 for
    /// its left and top to 1 for its right and bottom.
    pub fn focus(mut self, focus: Vec2) -> Self {
        self.focus = focus;
        self
    }

    /// Rounds the corners that lie in those of the panel.
    pub fn corners(mut self, radii: CornerRadii) -> Self {
        self.radii = radii;
        self
    }

    /// Shows the banner across the width left, `height` high, with what `add` shows on top of it.
    pub fn show<R>(self, ui: &mut Ui<'_>, height: f32, add: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        let size = Vec2::new(ui.available_width(), height);

        ui.allocate_ui(size, Layout::top_down().with_spacing(0.0), |ui| {
            let id = ui.make_id("banner");
            let shown = ui.ctx_mut().animate_bool(id, self.picture.is_some());

            if let Some(picture) = self.picture {
                let area = ui.max_rect();
                self.paint(&mut ui.painter(), area, picture, OPACITY * shown);
            }

            add(ui)
        })
        .inner
    }

    fn paint(&self, painter: &mut Painter<'_>, area: Rect, picture: Texture, opacity: f32) {
        let crop = UvRect::cover_focused(area.w / area.h.max(1.0), picture.aspect(), self.focus);

        for row in self.down.windows(2) {
            for column in self.across.windows(2) {
                let ((left, at_left), (right, at_right)) = (column[0], column[1]);
                let ((top, at_top), (bottom, at_bottom)) = (row[0], row[1]);

                let cell = Rect::new(
                    area.x + area.w * left,
                    area.y + area.h * top,
                    area.w * (right - left),
                    area.h * (bottom - top),
                );

                let uv = UvRect {
                    u0: lerp(crop.u0, crop.u1, left),
                    v0: lerp(crop.v0, crop.v1, top),
                    u1: lerp(crop.u0, crop.u1, right),
                    v1: lerp(crop.v0, crop.v1, bottom),
                };

                let tint = |across: f32, down: f32| {
                    Color::WHITE.with_alpha(to_alpha(opacity * across * down))
                };

                let shade = Gradient {
                    top_left: tint(at_left, at_top),
                    top_right: tint(at_right, at_top),
                    bottom_left: tint(at_left, at_bottom),
                    bottom_right: tint(at_right, at_bottom),
                };

                let radii = self.radii_of(left, top, right, bottom);
                painter.shaded_image(cell, picture.id, radii, uv, shade);
            }
        }
    }

    /// The rounding of a part of the picture, which only the parts in a corner have.
    fn radii_of(&self, left: f32, top: f32, right: f32, bottom: f32) -> CornerRadii {
        let [top_left, top_right, bottom_right, bottom_left] = self.radii.to_array();
        let corner = |x: f32, y: f32, radius: f32| {
            let is_outer = (x == 0.0 || x == 1.0) && (y == 0.0 || y == 1.0);
            if is_outer { radius } else { 0.0 }
        };

        CornerRadii::new(
            corner(left, top, top_left),
            corner(right, top, top_right),
            corner(right, bottom, bottom_right),
            corner(left, bottom, bottom_left),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_parts_in_a_corner_are_rounded() {
        let banner = Banner::new(None).corners(CornerRadii::new(0.0, 6.0, 0.0, 0.0));

        assert_eq!(
            banner.radii_of(0.0, 0.0, 1.0, 0.55).to_array(),
            [0.0, 6.0, 0.0, 0.0]
        );

        assert!(banner.radii_of(0.0, 0.55, 1.0, 1.0).is_square());
        assert!(banner.radii_of(0.0, 0.0, 0.34, 0.6).is_square());
    }
}
