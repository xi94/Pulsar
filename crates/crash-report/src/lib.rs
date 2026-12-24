//! Writes down what a program was doing when it crashed or hung.
//!
//! On Windows the report is a minidump, which debuggers can open. It holds what every thread was
//! doing, but not the rest of the memory, since that can hold passwords. The user is told with a
//! message, and nothing is ever sent anywhere.
//!
//! The crashed program only writes the report. The message comes from a second copy of it, which
//! still works when the first one is badly broken. That is why `main` starts with
//! [`show_message_if_asked`]:
//!
//! ```no_run
//! use std::path::PathBuf;
//!
//! use crash_report::CrashReports;
//!
//! fn main() -> crash_report::Result<()> {
//!     if crash_report::show_message_if_asked("Notes", "1.2.0") {
//!         return Ok(());
//!     }
//!
//!     CrashReports {
//!         program: "Notes",
//!         version: "1.2.0",
//!         folder: PathBuf::from("crashes"),
//!     }
//!     .install()?;
//!
//!     // Start the program.
//!     Ok(())
//! }
//! ```
//!
//! macOS writes its own reports without the program's memory. There, installing only makes sure
//! that no complete copy of the memory is written beside them.

mod error;

#[cfg_attr(windows, path = "windows/mod.rs")]
#[cfg_attr(not(windows), path = "unix.rs")]
mod system;

use std::path::PathBuf;

pub use error::{Error, Result};

/// The naming and the location of crash reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrashReports {
    /// The name of the program. Files and messages start with it.
    pub program: &'static str,

    /// The version of the program, which every report mentions.
    pub version: &'static str,

    /// The folder for the reports. It is made when there is something to put in it.
    pub folder: PathBuf,
}

impl CrashReports {
    /// Reports every crash from now on, including panics that end the program.
    ///
    /// Code that has to clean up after a crash can still set its own panic hook or exception
    /// handler afterwards. It has to call the one before it, and then runs first.
    ///
    /// # Errors
    ///
    /// Fails when this was called before, or the system refuses what is needed for it.
    pub fn install(self) -> Result<()> {
        system::install(self)
    }
}

/// Writes a report about a program that still runs, for example because something in it hangs.
/// `kind` becomes a part of the file's name. Returns where the report is.
///
/// ```no_run
/// match crash_report::write_snapshot("hang") {
///     Ok(path) => println!("see {}", path.display()),
///     Err(error) => println!("{error}"),
/// }
/// ```
///
/// # Errors
///
/// Fails when [`CrashReports::install`] was not called, when the file cannot be written, and on
/// systems that only write reports about programs that ended.
pub fn write_snapshot(kind: &str) -> Result<PathBuf> {
    system::write_snapshot(kind)
}

/// Shows the message about a crash if that is what this copy of the program was started for. Call
/// it first thing in `main`, and end the program when it returns `true`.
pub fn show_message_if_asked(program: &str, version: &str) -> bool {
    system::show_message_if_asked(program, version)
}
