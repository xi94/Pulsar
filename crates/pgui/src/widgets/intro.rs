//! The opening of a window: its logo comes first, and lets the rest in.

use std::hash::Hash;
use std::ops::Range;

use crate::animation::{MAX_ENTRANCE_STEP, ease_in_out, ease_out_cubic};
use crate::geometry::lerp;
use crate::graphics::{Texture, UvRect};
use crate::ui::{Response, Sense, Ui, Widget};
use crate::{Color, Rect, Vec2};

/// The duration of the whole opening, in seconds.
const LENGTH: f32 = 0.61;

/// When each part of it plays, in seconds from the start.
const LOGO_ARRIVES: Range<f32> = 0.0..0.2;
const LOGO_MOVES: Range<f32> = 0.24..0.48;
const REST_ARRIVES: Range<f32> = 0.43..LENGTH;

/// The opening of a window. Its logo appears alone in the middle and rests for a moment, then moves
/// to its place while everything else fades in.
///
/// The rest of the window already works while it is on its way, so nobody has to wait to type.
///
/// ```
/// use pgui::prelude::*;
///
/// fn welcome(ui: &mut Ui<'_>, logo: Option<Texture>) {
///     let intro = ui.intro("welcome");
///
///     ui.add(intro.logo(logo, 72.0));
///     ui.multiply_opacity(intro.rest());
///     ui.heading("Welcome back");
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Intro {
    seconds: f32,
}

impl Intro {
    /// The logo, `size` wide and high once it is in its place. Its space stays empty while the
    /// picture is loading.
    pub fn logo(self, texture: Option<Texture>, size: f32) -> IntroLogo {
        IntroLogo {
            intro: self,
            texture,
            size,
        }
    }

    /// The opacity of everything but the logo, from 0 to 1.
    pub fn rest(self) -> f32 {
        ease_out_cubic(self.part(REST_ARRIVES))
    }

    /// The progress of one part of the opening, from 0 to 1.
    fn part(self, part: Range<f32>) -> f32 {
        ((self.seconds - part.start) / (part.end - part.start)).clamp(0.0, 1.0)
    }
}

/// The logo of an [`Intro`].
#[derive(Debug, Clone, Copy)]
#[must_use = "add it with `ui.add(...)`"]
pub struct IntroLogo {
    intro: Intro,
    texture: Option<Texture>,
    size: f32,
}

impl Widget for IntroLogo {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        /// The scale of the logo while it is alone.
        const ALONE_SCALE: f32 = 1.6;
        const START_SCALE: f32 = 0.9;

        let response = ui.allocate(Vec2::new(self.size, self.size), Sense::DISPLAY);
        let Some(texture) = self.texture else {
            return response;
        };

        let arrived = ease_out_cubic(self.intro.part(LOGO_ARRIVES));
        let moved = ease_in_out(self.intro.part(LOGO_MOVES));

        let place = response.rect.center();
        let middle = ui.ctx().screen_rect().center();
        let center = Vec2::new(
            lerp(middle.x, place.x, moved),
            lerp(middle.y, place.y, moved),
        );

        let size = self.size * lerp(ALONE_SCALE, 1.0, moved) * lerp(START_SCALE, 1.0, arrived);
        let area = Rect::new(center.x - size * 0.5, center.y - size * 0.5, size, size);

        ui.painter().faded(arrived, |painter| {
            painter.image(area, texture.id, Color::WHITE, 0.0, UvRect::FULL);
        });

        response
    }
}

impl Ui<'_> {
    /// Plays the opening of a window, once for each `id_salt`. A new one plays it again. See
    /// [`Intro`].
    pub fn intro(&mut self, id_salt: impl Hash) -> Intro {
        let id = self.make_id(("intro", id_salt));
        let delta = self.input().delta_seconds.min(MAX_ENTRANCE_STEP);

        let ctx = self.ctx_mut();
        let progress = ctx.memory().get::<f32>(id).unwrap_or(0.0);
        let progress = ctx.animator().step_toward(progress, 1.0, LENGTH, delta);

        ctx.memory_mut().insert(id, progress);

        Intro {
            seconds: progress * LENGTH,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_logo_comes_before_the_rest() {
        let start = Intro { seconds: 0.3 };

        assert_eq!(start.part(LOGO_ARRIVES), 1.0);
        assert_eq!(start.rest(), 0.0);
    }

    #[test]
    fn everything_is_in_its_place_at_the_end() {
        let end = Intro { seconds: LENGTH };

        for part in [LOGO_ARRIVES, LOGO_MOVES, REST_ARRIVES] {
            assert_eq!(end.part(part), 1.0);
        }

        assert_eq!(end.rest(), 1.0);
    }
}
