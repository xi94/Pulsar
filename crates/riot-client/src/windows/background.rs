//! Waiting for work that another program can hold up.
//!
//! Many calls into the client only return once it answers, and a busy client can take very long.
//! Nothing here has a time limit, since a slow computer would then fail logins that were about to
//! work. Only a cancel gives up on an answer.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use crate::client::CancelToken;

/// The interval between checks for a cancel.
const CANCEL_POLL: Duration = Duration::from_millis(20);

/// Does some work on another thread and waits for it. After a cancel the work is left on its own.
pub(super) fn run_unless_cancelled<T: Send + 'static>(
    cancel: &CancelToken,
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let (sender, answer) = mpsc::channel();

    thread::Builder::new()
        .name("riot client call".to_owned())
        .spawn(move || {
            let _ = sender.send(work());
        })
        .inspect_err(|error| tracing::error!(%error, "could not start a thread"))
        .ok()?;

    wait_unless_cancelled(cancel, &answer)
}

/// Waits for an answer until there is one, the other side is gone or the login is cancelled.
pub(super) fn wait_unless_cancelled<T>(cancel: &CancelToken, answer: &Receiver<T>) -> Option<T> {
    loop {
        match answer.recv_timeout(CANCEL_POLL) {
            Ok(answer) => return Some(answer),
            Err(RecvTimeoutError::Disconnected) => return None,
            Err(RecvTimeoutError::Timeout) if cancel.is_cancelled() => {
                tracing::debug!("cancelled while the client was still answering");
                return None;
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_of_the_work_is_returned() {
        let answer = run_unless_cancelled(&CancelToken::default(), || 7);
        assert_eq!(answer, Some(7));
    }

    #[test]
    fn a_cancel_leaves_work_that_never_ends() {
        let cancel = CancelToken::default();
        cancel.cancel();

        let (_hold, stuck) = mpsc::channel::<()>();
        let answer = run_unless_cancelled(&cancel, move || stuck.recv());
        assert!(answer.is_none());
    }
}
