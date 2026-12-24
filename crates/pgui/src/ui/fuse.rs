//! The confirm step of destructive actions: the first click arms the control, and only a second
//! click before the fuse burns down goes through.

use std::time::{Duration, Instant};

use crate::ui::{Id, Ui};

/// The label a control shows while it is armed.
pub(crate) const CONFIRM_LABEL: &str = "Confirm";

/// The burning fuse of an armed control.
///
/// It goes out as soon as the control is not shown for a frame, so a menu that is closed and opened
/// again never starts out armed.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Fuse {
    lit_at: Instant,
    seen_frame: u64,
}

impl Fuse {
    /// Arms the control `id`.
    pub(crate) fn light(ui: &mut Ui<'_>, id: Id) {
        let fuse = Self {
            lit_at: ui.input().time,
            seen_frame: ui.ctx().memory().frame(),
        };

        ui.ctx_mut().memory_mut().insert(id, fuse);
        ui.ctx().request_repaint();
    }

    /// Disarms the control `id`.
    pub(crate) fn put_out(ui: &mut Ui<'_>, id: Id) {
        ui.ctx_mut().memory_mut().remove::<Self>(id);
    }

    /// The remaining share of the fuse, from 1 down to 0, or `None` when `id` is not armed.
    pub(crate) fn remaining(ui: &mut Ui<'_>, id: Id, burns_for: Duration) -> Option<f32> {
        let fuse = ui.ctx().memory().get::<Self>(id)?;
        let frame = ui.ctx().memory().frame();
        let burned = ui.input().time.saturating_duration_since(fuse.lit_at);

        if burned >= burns_for || frame > fuse.seen_frame + 1 {
            Self::put_out(ui, id);
            return None;
        }

        let seen = Self {
            seen_frame: frame,
            ..fuse
        };

        ui.ctx_mut().memory_mut().insert(id, seen);
        ui.ctx().request_repaint();

        Some(1.0 - burned.as_secs_f32() / burns_for.as_secs_f32())
    }
}
