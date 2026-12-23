//! When a window draws next.

use std::time::{Duration, Instant};

/// When the next frame should be drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NextFrame {
    /// As soon as possible.
    Now,

    /// At this time, for an animation timer such as a caret blink.
    At(Instant),

    /// Not until something happens.
    Idle,
}

impl NextFrame {
    /// The longest a window sleeps when nothing asked for a frame.
    const IDLE_LIMIT: Duration = Duration::from_secs(3600);

    /// The frame that is due `wait` after `now`.
    pub(super) fn after(wait: Duration, now: Instant) -> Self {
        match wait {
            Duration::ZERO => Self::Now,
            wait if wait >= Self::IDLE_LIMIT => Self::Idle,
            wait => Self::At(now + wait),
        }
    }

    /// The earlier of two schedules.
    pub(super) fn min_with(self, other: Self) -> Self {
        match (self, other) {
            (Self::Now, _) | (_, Self::Now) => Self::Now,
            (Self::At(a), Self::At(b)) => Self::At(a.min(b)),
            (Self::At(at), Self::Idle) | (Self::Idle, Self::At(at)) => Self::At(at),
            (Self::Idle, Self::Idle) => Self::Idle,
        }
    }

    /// How long it is until the frame is due, or nothing if none is planned.
    pub(super) fn wait(self) -> Option<Duration> {
        match self {
            Self::Now => Some(Duration::ZERO),
            Self::At(at) => Some(at.saturating_duration_since(Instant::now())),
            Self::Idle => None,
        }
    }

    pub(super) fn is_due(self) -> bool {
        self.wait() == Some(Duration::ZERO)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_earlier_schedule_wins() {
        let now = Instant::now();
        let soon = NextFrame::At(now + Duration::from_secs(1));
        let later = NextFrame::At(now + Duration::from_secs(2));

        assert_eq!(later.min_with(soon), soon);
        assert_eq!(soon.min_with(NextFrame::Idle), soon);
        assert_eq!(soon.min_with(NextFrame::Now), NextFrame::Now);
    }

    #[test]
    fn a_very_long_wait_is_no_schedule_at_all() {
        let now = Instant::now();

        assert_eq!(NextFrame::after(Duration::ZERO, now), NextFrame::Now);
        assert_eq!(
            NextFrame::after(NextFrame::IDLE_LIMIT, now),
            NextFrame::Idle
        );
    }
}
