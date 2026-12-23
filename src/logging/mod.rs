//! Logging to the console, and to a file when the user turns on the diagnostic log.
//!
//! Passwords and typed text are never logged, and usernames only masked. The file is meant to be
//! attached to bug reports.

mod watchdog;

use std::env;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tracing::level_filters::LevelFilter;
use tracing_subscriber::Layer as _;
use tracing_subscriber::filter::{FilterFn, Targets, filter_fn};
use tracing_subscriber::layer::SubscriberExt as _;
use tracing_subscriber::util::SubscriberInitExt as _;

use self::watchdog::Watchdog;

const FOLDER: &str = "logs";
const FILE: &str = "Pulsar-debug.log";
const PREVIOUS_FILE: &str = "Pulsar-debug.prev.log";

/// Replaces the levels below, written like `info,pgui=debug`.
const FILTER_VARIABLE: &str = "RUST_LOG";

/// Keeps the diagnostic log on for the whole run, whatever the settings say. Its value does not
/// matter.
const ALWAYS_ON_VARIABLE: &str = "PULSAR_DEBUG_LOG";

/// Crates that report far too much at `info`.
const CHATTY_CRATES: [(&str, LevelFilter); 4] = [
    ("naga", LevelFilter::WARN),
    ("wgpu_core", LevelFilter::WARN),
    ("wgpu_hal", LevelFilter::WARN),
    ("wgpu_hal::gles", LevelFilter::ERROR),
];

/// Starts logging. The log file stays closed until [`DiagnosticLog::set_enabled`].
pub(crate) fn start(data_folder: &Path) -> DiagnosticLog {
    let log = DiagnosticLog {
        folder: data_folder.join(FOLDER),
        file: Arc::default(),
        watchdog: Watchdog::default(),
        is_always_on: env::var_os(ALWAYS_ON_VARIABLE).is_some(),
    };

    let filter = wanted_filter().unwrap_or_else(|| {
        Targets::new()
            .with_default(LevelFilter::INFO)
            .with_targets(CHATTY_CRATES)
    });

    let console = tracing_subscriber::fmt::layer()
        .with_writer(io::stderr)
        .with_filter(without_spans());

    let to_file = {
        let log = log.clone();
        tracing_subscriber::fmt::layer()
            .with_ansi(false)
            .with_writer(move || log.clone())
            .with_filter(without_spans())
    };

    tracing_subscriber::registry()
        .with(filter)
        .with(console)
        .with(to_file)
        .with(log.watchdog.clone())
        .init();

    log
}

/// Leaves spans out of the text. They are only there for the watchdog, and would put a word in
/// front of every line.
fn without_spans() -> FilterFn {
    filter_fn(|metadata| !metadata.is_span())
}

/// The levels the user asks for in the environment. One that can't be read counts as not set.
fn wanted_filter() -> Option<Targets> {
    env::var(FILTER_VARIABLE).ok()?.parse().ok()
}

/// The log file. Clones write to the same file, and nothing is written while it is off.
#[derive(Debug, Clone)]
pub(crate) struct DiagnosticLog {
    folder: PathBuf,
    file: Arc<Mutex<LogFile>>,
    watchdog: Watchdog,
    is_always_on: bool,
}

#[derive(Debug, Default)]
struct LogFile {
    /// Whether the log is on. It can be without a file, if that did not open.
    is_wanted: bool,
    file: Option<File>,
}

impl DiagnosticLog {
    /// Starts a new log file or closes the current one. The log of the run before is kept.
    pub(crate) fn set_enabled(&self, enabled: bool) {
        let enabled = enabled || self.is_always_on;

        let opened = {
            let mut log = self.lock_file();
            if log.is_wanted == enabled {
                return;
            }

            log.is_wanted = enabled;
            if enabled {
                self.open().map(|file| log.file = Some(file))
            } else {
                log.file = None;
                Ok(())
            }
        };

        // Logging writes to the file, so this has to wait until the lock is free.
        match opened {
            Ok(()) => tracing::debug!(enabled, "switched the diagnostic log"),
            Err(error) => tracing::warn!(%error, "could not open the diagnostic log"),
        }

        self.watchdog.set_enabled(enabled);
    }

    fn lock_file(&self) -> MutexGuard<'_, LogFile> {
        self.file.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn open(&self) -> io::Result<File> {
        let path = self.folder.join(FILE);
        fs::create_dir_all(&self.folder)?;

        match fs::rename(&path, self.folder.join(PREVIOUS_FILE)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }

        File::create(path)
    }
}

impl Write for DiagnosticLog {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        match self.lock_file().file.as_mut() {
            Some(file) => file.write(bytes),
            None => Ok(bytes.len()),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        self.lock_file().file.as_mut().map_or(Ok(()), Write::flush)
    }
}

/// A username that can be logged: its first letter and nothing about the rest.
pub(crate) fn masked(username: &str) -> String {
    let first = username.chars().next();
    first.map_or_else(|| "(empty)".to_owned(), |letter| format!("{letter}***"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masking_gives_away_only_the_first_letter() {
        assert_eq!(masked("starling"), "s***");
        assert_eq!(masked("so"), "s***");
        assert_eq!(masked(""), "(empty)");
    }
}
