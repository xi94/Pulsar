//! Following a download, and stopping it.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Stops a request from another thread. All clones belong to the same request.
///
/// ```
/// use http_client::Cancel;
///
/// let cancel = Cancel::new();
/// let for_the_worker = cancel.clone();
///
/// cancel.cancel();
/// assert!(for_the_worker.is_cancelled());
/// ```
#[derive(Debug, Clone, Default)]
pub struct Cancel {
    is_cancelled: Arc<AtomicBool>,
}

impl Cancel {
    /// A signal that nobody has given yet. Clones share it.
    pub fn new() -> Self {
        Self::default()
    }

    /// Ends the request the next time some of its answer arrives.
    pub fn cancel(&self) {
        self.is_cancelled.store(true, Ordering::Relaxed);
    }

    /// Whether [`cancel`](Self::cancel) was called on this or on a clone.
    pub fn is_cancelled(&self) -> bool {
        self.is_cancelled.load(Ordering::Relaxed)
    }
}

/// The progress of a download.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Progress {
    /// The bytes that have arrived.
    pub received: u64,

    /// All bytes, if the server said how many there are.
    pub total: Option<u64>,

    /// The average speed so far. It is 0 for the first moments, which say nothing about it yet.
    pub bytes_per_second: f64,
}

impl Progress {
    /// The part that has arrived, from 0 to 1. It is 0 for as long as the total is not known.
    ///
    /// ```
    /// let half = http_client::Progress { received: 50, total: Some(100), ..Default::default() };
    /// assert_eq!(half.fraction(), 0.5);
    /// ```
    pub fn fraction(&self) -> f32 {
        match self.total {
            Some(total) if total > 0 => (self.received as f64 / total as f64).min(1.0) as f32,
            _ => 0.0,
        }
    }
}

/// Tells someone how far a download is, but not for every little piece of it.
pub(crate) struct Reporter<F> {
    report: F,
    started: Instant,
    last: Option<Instant>,
}

impl<F: FnMut(Progress)> Reporter<F> {
    const INTERVAL: Duration = Duration::from_millis(33);

    /// What was already on its way arrives at once, and would look like an absurd speed.
    const MEASURING: Duration = Duration::from_millis(300);

    pub(crate) fn new(report: F) -> Self {
        Self {
            report,
            started: Instant::now(),
            last: None,
        }
    }

    pub(crate) fn update(&mut self, received: usize, total: Option<u64>) {
        let now = Instant::now();
        let is_done = total == Some(received as u64);
        let is_due = self
            .last
            .is_none_or(|last| now.duration_since(last) >= Self::INTERVAL);

        if !is_due && !is_done {
            return;
        }

        self.last = Some(now);

        let elapsed = now.duration_since(self.started);
        let bytes_per_second = if elapsed >= Self::MEASURING {
            received as f64 / elapsed.as_secs_f64()
        } else {
            0.0
        };

        (self.report)(Progress {
            received: received as u64,
            total,
            bytes_per_second,
        });
    }
}
