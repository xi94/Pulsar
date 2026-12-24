//! One copy at a time on macOS and Linux: a locked file, and a socket beside it that takes
//! requests.

use std::fs::{self, File};
use std::io::{self, Read as _, Write as _};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;
use std::{env, thread};

use super::{AppIdentity, Signal, SingleInstance, wait_until};
use crate::platform::{Waker, Window};

const SHOW: u8 = b's';
const QUIT: u8 = b'q';

/// The time a connected program gets to send its request.
const READ_PATIENCE: Duration = Duration::from_secs(1);

/// A locked file. The system lets go of it when the program ends, even after a crash.
pub(super) struct Lock(File);

impl Lock {
    pub(super) fn take(identity: &AppIdentity) -> Option<Self> {
        let file = open_lock(identity)
            .inspect_err(|error| tracing::warn!(%error, "could not open the lock file"))
            .ok()?;

        file.try_lock().ok()?;
        Some(Self(file))
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        // Closing the file does the same, unless a program that was started here still has it open.
        let _ = self.0.unlock();
    }
}

fn open_lock(identity: &AppIdentity) -> io::Result<File> {
    File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path_of(identity, "lock"))
}

/// A file of this user that belongs to the running copy.
fn path_of(identity: &AppIdentity, ending: &str) -> PathBuf {
    let folder = env::var_os("XDG_RUNTIME_DIR").map_or_else(env::temp_dir, PathBuf::from);
    folder.join(format!("{}.{ending}", identity.lock))
}

// ---- The other copy -----------------------------------------------------------------------------

pub(super) fn is_running(identity: &AppIdentity) -> bool {
    open_lock(identity).is_ok_and(|file| match file.try_lock() {
        Ok(()) => {
            let _ = file.unlock();
            false
        }
        Err(_) => true,
    })
}

pub(super) fn ask_to_show(identity: &AppIdentity) -> bool {
    send(identity, SHOW).is_ok()
}

pub(super) fn quit(identity: &AppIdentity, patience: Duration) -> bool {
    if let Err(error) = send(identity, QUIT) {
        tracing::debug!(%error, "the running copy could not be asked to quit");
    }

    wait_until(patience, || !is_running(identity))
}

pub(super) fn program_of(_identity: &AppIdentity) -> Option<PathBuf> {
    None
}

fn send(identity: &AppIdentity, request: u8) -> io::Result<()> {
    UnixStream::connect(path_of(identity, "sock"))?.write_all(&[request])
}

// ---- Listening ----------------------------------------------------------------------------------

/// Requests from other copies of the application.
#[derive(Debug)]
pub(crate) struct Signals {
    received: Receiver<Signal>,
}

impl Signals {
    /// Listens for as long as the application runs. Without an `instance` there is nobody to
    /// listen to.
    pub(crate) fn listen(
        _window: &Window,
        instance: Option<&SingleInstance>,
        waker: Waker,
    ) -> Option<Self> {
        Self::listen_to(instance?.identity(), waker)
            .inspect_err(|error| tracing::warn!(%error, "other copies cannot be heard"))
            .ok()
    }

    fn listen_to(identity: &AppIdentity, waker: Waker) -> io::Result<Self> {
        let path = path_of(identity, "sock");

        // The copy before this one may have crashed. This one holds the lock, so nobody uses it.
        match fs::remove_file(&path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }

        let listener = UnixListener::bind(path)?;
        let (sender, received) = mpsc::channel();

        thread::Builder::new()
            .name("pgui-instance".to_owned())
            .spawn(move || {
                for stream in listener.incoming().flatten() {
                    let Some(signal) = read_signal(stream) else {
                        continue;
                    };

                    if sender.send(signal).is_err() {
                        return;
                    }

                    waker.wake();
                }
            })?;

        Ok(Self { received })
    }

    pub(crate) fn take(&self) -> Option<Signal> {
        self.received.try_recv().ok()
    }
}

fn read_signal(mut stream: UnixStream) -> Option<Signal> {
    let mut request = [0];
    stream.set_read_timeout(Some(READ_PATIENCE)).ok()?;
    stream.read_exact(&mut request).ok()?;

    match request[0] {
        SHOW => Some(Signal::Show),
        QUIT => Some(Signal::Quit),
        _ => None,
    }
}
