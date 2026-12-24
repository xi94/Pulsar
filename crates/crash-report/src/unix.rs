//! Systems that write their own reports.

use std::path::PathBuf;

use crate::{CrashReports, Error, Result};

#[expect(
    unsafe_code,
    reason = "the limits of a program can only be set directly"
)]
#[expect(clippy::unnecessary_wraps, reason = "it can fail on Windows")]
pub(super) fn install(_reports: CrashReports) -> Result<()> {
    let nothing = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };

    // A core dump is a copy of the whole memory, passwords included.
    // SAFETY: The limit is only read during the call.
    if unsafe { libc::setrlimit(libc::RLIMIT_CORE, &raw const nothing) } != 0 {
        let error = std::io::Error::last_os_error();
        tracing::warn!(%error, "a crash may leave a copy of the memory behind");
    }

    Ok(())
}

pub(super) fn write_snapshot(_kind: &str) -> Result<PathBuf> {
    Err(Error::Unsupported)
}

pub(super) fn show_message_if_asked(_program: &str, _version: &str) -> bool {
    false
}
