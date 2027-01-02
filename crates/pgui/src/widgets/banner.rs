//! A picture along the top of a panel, with text over it.

use crate::color::to_alpha;
use crate::graphics::{Gradient, Texture, UvRect};
use crate::ui::{Id, Layout, Painter, Ui};
use crate::{Color, CornerRadii, Rect, Vec2};

/// The opacity of the picture where it does not fade.
const OPACITY: f32 = 0.85;

/// The opacity of the picture at a position, given as a share of its width or height.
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

    /// Picks the part of the picture that shows when it has another shape than the banner.
    ///
    /// 0 is the left or the top, and 1 is the right or the bottom.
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
            let id = ui.widget_id("banner", Id::ROOT);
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

                let cell = painter.strip_of(area, (left, right), (top, bottom));
                let uv = crop.part(cell, area);

                let tint = |across: f32, down: f32| {
                    Color::WHITE.with_alpha(to_alpha(opacity * across * down))
                };

                let shade = Gradient {
                    top_left: tint(at_left, at_top),
                    top_right: tint(at_right, at_top),
                    bottom_left: tint(at_left, at_bottom),
                    bottom_right: tint(at_right, at_bottom),
                };

                let radii = self.radii.for_part(cell, area);
                painter.shaded_image(cell, picture.id, radii, uv, shade);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::{ShaderKind, TextureId};
    use crate::{Context, RawInput};

    #[test]
    fn the_strips_of_the_picture_meet_between_two_pixels() {
        /// Fading starts in the middle of a pixel at this height.
        const AREA: Rect = Rect::new(0.0, 0.0, 361.0, 208.0);

        let picture = Texture {
            id: TextureId::from_raw(0),
            width: 800,
            height: 400,
        };

        for banner in [
            Banner::new(Some(picture)),
            Banner::new(Some(picture)).fading_left(),
        ] {
            let mut ctx = Context::new();
            let input = RawInput {
                screen_size: Vec2::new(AREA.w, AREA.h),
                ..RawInput::default()
            };

            ctx.run(input, |ui| {
                banner.paint(&mut ui.painter(), AREA, picture, 1.0);
            });

            let list = ctx.draw_list();
            let strips = list
                .commands()
                .iter()
                .filter(|command| command.shader == ShaderKind::Textured);

            let mut corners = 0;
            for strip in strips {
                let first = strip.index_offset as usize;
                let indices = &list.indices()[first..first + strip.index_count as usize];

                for &index in indices {
                    let [x, y] = list.vertices()[index as usize].position;
                    assert_eq!((x.fract(), y.fract()), (0.0, 0.0));
                    corners += 1;
                }
            }

            assert_ne!(corners, 0);
        }
    }
}
