//! The error type of the library.

use std::io;
use std::path::PathBuf;

/// The result type of every fallible function in this crate.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// An error from installing the reporter or writing a report.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// [`CrashReports::install`](crate::CrashReports::install) was called twice.
    #[error("crashes are reported already")]
    AlreadyInstalled,

    /// [`CrashReports::install`](crate::CrashReports::install) was not called yet.
    #[error("nobody said where reports go")]
    NotInstalled,

    /// The thread that writes reports could not start.
    #[error("the reporting thread could not start")]
    StartThread(#[source] io::Error),

    /// The report's file could not be made.
    #[error("could not write to {}", path.display())]
    File {
        /// The report that was being written.
        path: PathBuf,

        /// The underlying system error.
        source: io::Error,
    },

    /// The system could not describe the state of the program.
    #[error("the state of the program could not be written down")]
    Describe(#[source] io::Error),

    /// This system writes its own reports, and only when a program ends.
    #[error("this system writes its own reports")]
    Unsupported,
}
