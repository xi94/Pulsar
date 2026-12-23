//! Shows the progress of an update for long enough to be seen.

use std::time::{Duration, Instant};

use updater::{Progress, Stage};

/// How long the bar takes to fill up at least.
const SHORTEST: Duration = Duration::from_millis(1100);

/// How long the full bar stays before the new version starts.
const FULL_STAYS: Duration = Duration::from_millis(150);

/// Follows an update that is under way.
///
/// On a fast connection an update is over before its window has even opened. This holds the bar back
/// a little, but never lets it get ahead of what has really happened.
#[derive(Debug, Clone, Copy)]
pub(super) struct UpdatePace {
    since: Instant,
}

impl UpdatePace {
    /// Follows `stage`, starting over with each new update. Returns nothing when none is under way.
    pub(super) fn follow(current: Option<Self>, stage: &Stage, now: Instant) -> Option<Self> {
        let is_under_way = matches!(
            stage,
            Stage::Downloading(_) | Stage::Verifying | Stage::Installing | Stage::Installed { .. }
        );

        is_under_way.then(|| current.unwrap_or(Self { since: now }))
    }

    /// How much longer the bar is shown at least.
    pub(super) fn time_left(self, now: Instant) -> Duration {
        (SHORTEST + FULL_STAYS).saturating_sub(self.shown_for(now))
    }

    /// The download, held back to where it would be if it took as long as the bar does.
    pub(super) fn slowed(self, download: Progress, now: Instant) -> Progress {
        let share = self.shown_for(now).div_duration_f64(SHORTEST).min(1.0);
        let size = download.total.unwrap_or(download.received);
        let most = (size as f64 * share) as u64;

        Progress {
            received: download.received.min(most),
            ..download
        }
    }

    fn shown_for(self, now: Instant) -> Duration {
        now.saturating_duration_since(self.since)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn progress(received: u64) -> Progress {
        Progress {
            received,
            total: Some(1000),
            bytes_per_second: 0.0,
        }
    }

    #[test]
    fn an_instant_download_still_fills_the_bar() {
        let start = Instant::now();
        let pace = UpdatePace { since: start };
        let received = |share| {
            let now = start + SHORTEST.mul_f64(share);
            pace.slowed(progress(1000), now).received
        };

        assert_eq!(received(0.0), 0);
        assert_eq!(received(0.5), 500);
        assert_eq!(received(2.0), 1000);
    }

    #[test]
    fn a_slow_download_is_shown_as_it_is() {
        let start = Instant::now();
        let pace = UpdatePace { since: start };
        let late = start + Duration::from_secs(60);

        assert_eq!(pace.slowed(progress(300), late).received, 300);
        assert!(pace.time_left(late).is_zero(), "it adds nothing to that");
    }

    #[test]
    fn it_goes_on_until_the_update_ends() {
        let start = Instant::now();
        let later = start + SHORTEST;

        let pace = UpdatePace::follow(None, &Stage::Verifying, start);
        let pace = UpdatePace::follow(pace, &Stage::Installing, later);
        assert_eq!(pace.map(|pace| pace.since), Some(start));

        assert!(UpdatePace::follow(pace, &Stage::Cancelled, later).is_none());
    }
}
