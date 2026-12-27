//! Time that a control has left in a state of its own, such as a button that waits for a second
//! click.

use std::time::{Duration, Instant};

use crate::ui::{Id, Ui};

/// A countdown that runs under an [`Id`].
///
/// It ends as soon as nobody asks for it in a frame, so a menu that is closed and opened again
/// never starts out with one.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Countdown {
    started_at: Instant,
    seen_frame: u64,
}

impl Countdown {
    /// Starts the countdown of `id`, or starts it over.
    pub(crate) fn start(ui: &mut Ui<'_>, id: Id) {
        let countdown = Self {
            started_at: ui.input().time,
            seen_frame: ui.ctx().memory().frame(),
        };

        ui.ctx_mut().memory_mut().insert(id, countdown);
        ui.ctx().request_repaint();
    }

    /// Ends the countdown of `id` early.
    pub(crate) fn stop(ui: &mut Ui<'_>, id: Id) {
        ui.ctx_mut().memory_mut().remove::<Self>(id);
    }

    /// The share of `lasts` that is left, from 1 down to 0, or `None` while no countdown runs.
    pub(crate) fn remaining(ui: &mut Ui<'_>, id: Id, lasts: Duration) -> Option<f32> {
        let countdown = ui.ctx().memory().get::<Self>(id)?;
        let frame = ui.ctx().memory().frame();
        let passed = ui
            .input()
            .time
            .saturating_duration_since(countdown.started_at);

        if passed >= lasts || frame > countdown.seen_frame + 1 {
            Self::stop(ui, id);
            return None;
        }

        let seen = Self {
            seen_frame: frame,
            ..countdown
        };

        ui.ctx_mut().memory_mut().insert(id, seen);
        ui.ctx().request_repaint();

        Some(1.0 - passed.as_secs_f32() / lasts.as_secs_f32())
    }
}
