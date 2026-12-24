//! Tells about work that hangs, while the diagnostic log is on.
//!
//! A log normally only says what happened. When a program freezes, the interesting part is what did
//! not happen. So everything that can get stuck, such as a call into the Riot Client or a frame of
//! the interface, runs inside a `tracing` span, and the watchdog looks from its own thread for
//! spans that stay open too long.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use tracing::Subscriber;
use tracing::span::Id;
use tracing_subscriber::layer::{Context, Layer};
use tracing_subscriber::registry::LookupSpan;

/// The interval between checks.
const INTERVAL: Duration = Duration::from_millis(500);

/// Work that took longer than this is worth a line once it is done.
const SLOW: Duration = Duration::from_millis(250);

/// Work that takes longer than this counts as stuck. It is reported again after twice the time, so
/// that something that never ends does not fill the log.
const STUCK: Duration = Duration::from_secs(2);
const MAX_REPORT_INTERVAL: Duration = Duration::from_mins(1);

/// Work that is stuck for this long gets a report about what every thread is doing.
const HANGING: Duration = Duration::from_secs(20);

/// Notices work that takes too long. Clones watch the same work.
#[derive(Debug, Clone, Default)]
pub(super) struct Watchdog {
    is_on: Arc<AtomicBool>,
    work: Arc<Mutex<Work>>,
    thread: Arc<Mutex<Option<JoinHandle<()>>>>,
}

#[derive(Debug, Default)]
struct Work {
    open: HashMap<Id, OpenWork>,

    /// Slow work that has finished since the last look.
    slow: Vec<(&'static str, Duration)>,
}

#[derive(Debug)]
struct OpenWork {
    name: &'static str,
    thread: String,
    since: Instant,

    /// The time until the next report.
    patience: Duration,
}

/// Work that takes too long.
#[derive(Debug, PartialEq, Eq)]
struct StuckWork {
    name: &'static str,
    thread: String,
    time: Duration,
}

impl Work {
    fn begin(&mut self, id: Id, name: &'static str, now: Instant) {
        let thread = thread::current().name().unwrap_or("unnamed").to_owned();

        self.open.insert(
            id,
            OpenWork {
                name,
                thread,
                since: now,
                patience: STUCK,
            },
        );
    }

    fn end(&mut self, id: &Id, now: Instant) {
        let Some(work) = self.open.remove(id) else {
            return;
        };

        let time = now.saturating_duration_since(work.since);
        if time >= SLOW {
            self.slow.push((work.name, time));
        }
    }

    /// Whether something has been stuck for so long that it will hardly end on its own.
    fn is_hanging(&self, now: Instant) -> bool {
        self.open
            .values()
            .any(|work| now.saturating_duration_since(work.since) >= HANGING)
    }

    /// The work whose next report is due.
    fn take_stuck(&mut self, now: Instant) -> Vec<StuckWork> {
        let mut stuck = Vec::new();

        for work in self.open.values_mut() {
            let time = now.saturating_duration_since(work.since);
            if time < work.patience {
                continue;
            }

            work.patience = time + work.patience.min(MAX_REPORT_INTERVAL);
            stuck.push(StuckWork {
                name: work.name,
                thread: work.thread.clone(),
                time,
            });
        }

        stuck
    }
}

impl Watchdog {
    /// Starts or stops looking.
    pub(super) fn set_enabled(&self, enabled: bool) {
        let mut thread = self.thread.lock().unwrap_or_else(PoisonError::into_inner);
        if self.is_on.swap(enabled, Ordering::Relaxed) == enabled {
            return;
        }

        if !enabled {
            if let Some(thread) = thread.take() {
                thread.thread().unpark();
                let _ = thread.join();
            }

            *self.lock_work() = Work::default();
            return;
        }

        let watchdog = self.clone();
        let started = thread::Builder::new()
            .name("watchdog".to_owned())
            .spawn(move || watchdog.watch());

        match started {
            Ok(started) => *thread = Some(started),
            Err(error) => tracing::warn!(%error, "could not start the watchdog"),
        }
    }

    fn watch(&self) {
        let mut has_written_report = false;

        while self.is_on.load(Ordering::Relaxed) {
            thread::park_timeout(INTERVAL);

            // Reporting goes through the watchdog as well, so the lock has to be free by then.
            let (slow, stuck, is_hanging) = {
                let now = Instant::now();
                let mut work = self.lock_work();
                (
                    std::mem::take(&mut work.slow),
                    work.take_stuck(now),
                    work.is_hanging(now),
                )
            };

            for (work, time) in slow {
                tracing::info!(work, ?time, "took long");
            }

            for StuckWork { name, thread, time } in stuck {
                tracing::warn!(work = name, thread, ?time, "still running");
            }

            // One report is enough to see what it waits for.
            if is_hanging && !std::mem::replace(&mut has_written_report, true) {
                write_hang_report();
            }
        }
    }

    fn lock_work(&self) -> MutexGuard<'_, Work> {
        self.work.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn write_hang_report() {
    match crash_report::write_snapshot("hang") {
        Ok(path) => tracing::warn!(path = %path.display(), "wrote a report about the hang"),
        Err(error) => tracing::warn!(
            error = &error as &dyn std::error::Error,
            "could not write a report about the hang"
        ),
    }
}

impl<S: Subscriber + for<'span> LookupSpan<'span>> Layer<S> for Watchdog {
    fn on_enter(&self, id: &Id, context: Context<'_, S>) {
        if !self.is_on.load(Ordering::Relaxed) {
            return;
        }

        if let Some(span) = context.span(id) {
            self.lock_work()
                .begin(id.clone(), span.name(), Instant::now());
        }
    }

    fn on_exit(&self, id: &Id, _context: Context<'_, S>) {
        if self.is_on.load(Ordering::Relaxed) {
            self.lock_work().end(id, Instant::now());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAME: &str = "reading the page";

    fn seconds(seconds: u64) -> Duration {
        Duration::from_secs(seconds)
    }

    #[test]
    fn stuck_work_is_reported_less_and_less_often() {
        let start = Instant::now();
        let mut work = Work::default();
        work.begin(Id::from_u64(1), NAME, start);

        let reported: Vec<u64> = (0..20)
            .filter(|&second| !work.take_stuck(start + seconds(second)).is_empty())
            .collect();

        assert_eq!(reported, [2, 4, 8, 16]);
    }

    #[test]
    fn work_that_never_ends_counts_as_hanging_after_a_while() {
        let start = Instant::now();
        let mut work = Work::default();
        work.begin(Id::from_u64(1), NAME, start);

        assert!(!work.is_hanging(start + HANGING.saturating_sub(seconds(1))));
        assert!(work.is_hanging(start + HANGING));

        work.end(&Id::from_u64(1), start + HANGING);
        assert!(!work.is_hanging(start + HANGING));
    }

    #[test]
    fn only_slow_work_is_worth_a_line_afterwards() {
        let start = Instant::now();
        let mut work = Work::default();

        work.begin(Id::from_u64(1), "quick", start);
        work.end(&Id::from_u64(1), start + Duration::from_millis(20));
        work.begin(Id::from_u64(2), "slow", start);
        work.end(&Id::from_u64(2), start + seconds(1));

        assert_eq!(work.slow, [("slow", seconds(1))]);
        assert!(work.open.is_empty());
    }

    #[test]
    fn spans_are_watched_only_while_it_is_on() {
        use tracing_subscriber::layer::SubscriberExt as _;

        let watchdog = Watchdog::default();
        let subscriber = tracing_subscriber::registry().with(watchdog.clone());

        tracing::subscriber::with_default(subscriber, || {
            let span = tracing::info_span!("work");
            span.in_scope(|| assert_eq!(watchdog.lock_work().open.len(), 0));

            watchdog.set_enabled(true);
            span.in_scope(|| assert_eq!(watchdog.lock_work().open.len(), 1));
            assert_eq!(watchdog.lock_work().open.len(), 0);
            watchdog.set_enabled(false);
        });
    }
}
