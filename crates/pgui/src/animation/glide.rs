use super::{Animator, STANDARD_SECONDS, settle_curve};
use crate::geometry::Vec2;

/// How far something is from the place it belongs, on its way there.
///
/// When a list changes its order, every tile first stays where it was by starting a glide from its
/// old place. The offset then shrinks to nothing along [`settle_curve`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Glide {
    start: Vec2,
    progress: f32,
}

impl Default for Glide {
    fn default() -> Self {
        Self {
            start: Vec2::ZERO,
            progress: 1.0,
        }
    }
}

impl Glide {
    /// A glide that is `offset` away from its place.
    pub(crate) fn from(offset: Vec2) -> Self {
        Self {
            start: offset,
            progress: 0.0,
        }
    }

    /// The distance left.
    pub(crate) fn offset(&self) -> Vec2 {
        self.start * (1.0 - settle_curve(self.progress))
    }

    pub(crate) fn advance(&mut self, animator: &Animator, delta_seconds: f32) {
        self.progress = animator.step_toward(self.progress, 1.0, STANDARD_SECONDS, delta_seconds);
    }

    pub(crate) fn is_resting(&self) -> bool {
        self.progress >= 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_starts_where_it_was_and_ends_where_it_belongs() {
        let animator = Animator::default();
        let mut glide = Glide::from(Vec2::new(100.0, 0.0));
        assert_eq!(glide.offset(), Vec2::new(100.0, 0.0));

        glide.advance(&animator, 0.05);
        let left = glide.offset().x;
        assert!(left > 0.0 && left < 100.0);

        for _ in 0..60 {
            glide.advance(&animator, 1.0 / 60.0);
        }

        assert_eq!(glide.offset(), Vec2::ZERO);
        assert!(glide.is_resting());
    }
}
