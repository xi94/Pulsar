//! Slow work on its own thread.

use std::io;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use pgui::Waker;

/// Work that runs on another thread while the window keeps drawing.
#[derive(Debug)]
pub(crate) struct Background<T> {
    result: Receiver<T>,
}

/// The state of a piece of [`Background`] work.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Progress<T> {
    Running,
    Finished(T),

    /// The thread ended without a result.
    Lost,
}

impl<T: Send + 'static> Background<T> {
    /// Runs `work` on a thread called `name` and wakes the window once it is done.
    ///
    /// # Errors
    ///
    /// Fails when the system cannot start another thread.
    pub(crate) fn start(
        name: &str,
        waker: Waker,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> io::Result<Self> {
        let (sender, result) = mpsc::channel();

        thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                // Nobody waits for the result anymore when the app has closed.
                let _ = sender.send(work());
                waker.wake();
            })?;

        Ok(Self { result })
    }

    /// Takes the result if it is there. It is handed out once.
    pub(crate) fn poll(&self) -> Progress<T> {
        match self.result.try_recv() {
            Ok(result) => Progress::Finished(result),
            Err(TryRecvError::Empty) => Progress::Running,
            Err(TryRecvError::Disconnected) => Progress::Lost,
        }
    }
}
