//! Letters that fade in as they are typed.

use crate::ui::Context;

/// The pace of the fade, at every animation speed. It is faster than everything else, so that
/// typing never feels late.
const RATE: f32 = 49.5;

/// The letters before the caret that were typed a moment ago, and how much of each one shows.
///
/// It counts letters and never holds them, because they may belong to a password.
#[derive(Debug, Clone, Default)]
pub(super) struct TypedLetters {
    /// The number of letters up to the last one that was typed.
    end: usize,

    /// The opacity of the last letters before `end`, from 0 to 1.
    opacities: Vec<f32>,
}

impl TypedLetters {
    /// Adds a letter that was just typed, with `end` letters up to and including it.
    pub(super) fn push(&mut self, end: usize) {
        if end != self.end + 1 {
            self.opacities.clear();
        }

        self.end = end;
        self.opacities.push(0.0);
    }

    /// Shows every letter in full, for changes other than typing.
    pub(super) fn clear(&mut self) {
        self.opacities.clear();
    }

    /// Fades the letters in by one frame.
    pub(super) fn advance(&mut self, ctx: &Context) {
        let delta = ctx.input().delta_seconds;

        ctx.animator().at_default_speed(|animator| {
            for opacity in &mut self.opacities {
                *opacity = animator.ease_toward(*opacity, 1.0, RATE, delta);
            }
        });

        self.opacities.retain(|opacity| *opacity < 1.0);
    }

    /// The opacity of the letter at `index`, counted in letters.
    pub(super) fn opacity(&self, index: usize) -> f32 {
        let start = self.end.saturating_sub(self.opacities.len());

        index
            .checked_sub(start)
            .and_then(|recent| self.opacities.get(recent))
            .copied()
            .unwrap_or(1.0)
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;
    use crate::ui::RawInput;

    #[test]
    fn only_letters_typed_a_moment_ago_fade_in() {
        const FRAME: Duration = Duration::from_millis(16);
        const FRAMES: usize = 60;

        let mut ctx = Context::new();
        let mut typed = TypedLetters::default();

        // Every step below takes as long as the second frame.
        let start = Instant::now();
        for time in [start, start + FRAME] {
            let input = RawInput {
                time,
                ..RawInput::default()
            };

            ctx.run(input, |_| {});
        }

        typed.push(3);
        typed.advance(&ctx);
        typed.push(4);
        typed.advance(&ctx);

        assert_eq!(typed.opacity(1), 1.0);
        assert!(typed.opacity(3) > 0.0);
        assert!(typed.opacity(3) < typed.opacity(2));
        assert_eq!(typed.opacity(4), 1.0);

        for _ in 0..FRAMES {
            typed.advance(&ctx);
        }

        assert_eq!(typed.opacity(3), 1.0);
    }

    #[test]
    fn typing_somewhere_else_starts_over() {
        let mut typed = TypedLetters::default();

        typed.push(5);
        typed.push(2);

        assert_eq!(typed.opacity(1), 0.0);
        assert_eq!(typed.opacity(0), 1.0);
        assert_eq!(typed.opacity(4), 1.0);
    }
}
