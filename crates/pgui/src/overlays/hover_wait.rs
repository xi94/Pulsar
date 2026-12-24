//! The wait before something shows under a resting pointer.

use std::time::{Duration, Instant};

use crate::animation::STANDARD_RATE;
use crate::ui::Ui;

/// The opacity something counts as gone at.
const HIDDEN: f32 = 0.01;

/// Waits until the pointer has rested on something, then fades in what belongs to it.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct HoverWait {
    /// Since when the pointer has been resting without a break.
    since: Option<Instant>,

    /// How much there is to see, from 0 to 1.
    shown: f32,
}

impl HoverWait {
    /// The pointer is on something else than before. What shows already swaps its text without
    /// waiting again.
    pub(super) fn move_on(&mut self) {
        if self.shown <= HIDDEN {
            self.since = None;
        }
    }

    /// The pointer rests on something at `now`.
    pub(super) fn rest(&mut self, now: Instant) {
        self.since.get_or_insert(now);
    }

    /// The pointer rests on nothing.
    pub(super) fn stop(&mut self) {
        self.since = None;
    }

    /// Moves the fade one frame on. Returns the opacity, or `None` while there is nothing to see.
    pub(super) fn advance(&mut self, ui: &Ui<'_>, delay: Duration) -> Option<f32> {
        let left = self.since.map(|since| {
            let waited = ui.input().time.saturating_duration_since(since);
            delay.saturating_sub(waited)
        });

        let is_due = left.is_some_and(|left| left.is_zero());

        if let Some(left) = left
            && !is_due
        {
            ui.ctx().request_repaint_after(left);
        }

        let target = if is_due { 1.0 } else { 0.0 };
        let delta = ui.input().delta_seconds;
        self.shown = ui
            .ctx()
            .animator()
            .ease_toward(self.shown, target, STANDARD_RATE, delta);

        (self.shown > HIDDEN).then_some(self.shown)
    }
}
