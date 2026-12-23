//! Placeholders for contents that are still loading.

use crate::graphics::Gradient;
use crate::ui::{Response, Sense, Ui, Widget};
use crate::{Rect, Vec2};

/// A soft block with a sheen running through it, in the place of something that is still loading.
///
/// ```
/// use pgui::prelude::*;
///
/// fn score(ui: &mut Ui<'_>, score: Option<u32>) {
///     match score {
///         Some(score) => ui.label(score.to_string()),
///         None => ui.add(Skeleton::new(Vec2::new(40.0, 10.0))),
///     };
/// }
/// ```
#[derive(Debug, Clone, Copy)]
#[must_use = "add it with `ui.add(...)`"]
pub struct Skeleton {
    size: Vec2,
}

impl Skeleton {
    pub fn new(size: Vec2) -> Self {
        Self { size }
    }
}

impl Widget for Skeleton {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        const RADIUS: f32 = 4.0;
        const TINT: f32 = 0.08;
        const SHEEN_TINT: f32 = 0.1;
        const SHEEN_SECONDS: f32 = 1.3;
        const SHEEN_SHARE: f32 = 0.6;
        const MIN_SHEEN: f32 = 24.0;

        let response = ui.allocate(self.size, Sense::DISPLAY);
        let block = response.rect;
        let is_animated = ui.ctx().animator().is_enabled();
        let progress = (ui.ctx().seconds() / SHEEN_SECONDS).fract();

        let mut painter = ui.painter();
        let theme = *painter.theme();
        painter.rect(block, RADIUS, theme.tint(TINT));

        if !is_animated {
            return response;
        }

        let width = (block.w * SHEEN_SHARE).max(MIN_SHEEN);
        let left = block.x - width + (block.w + width) * progress;
        let mut sheen = Rect::new(left, block.y, width, block.h);
        let rising = sheen.split_left(width * 0.5);

        let peak = theme.tint(SHEEN_TINT);
        let edge = peak.with_alpha(0);
        painter.clipped(block, |painter| {
            painter.gradient(rising, Gradient::horizontal(edge, peak));
            painter.gradient(sheen, Gradient::horizontal(peak, edge));
        });

        ui.ctx().request_repaint();

        response
    }
}
