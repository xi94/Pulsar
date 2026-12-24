//! What can go wrong while Pulsar is installed or removed.

use std::io;

/// What every task of the setup returns.
pub(super) type Result<T, E = Error> = std::result::Result<T, E>;

/// Why Pulsar could not be installed or removed. The messages are for the log, and
/// [`advice`](Error::advice) has the words for the user.
#[derive(Debug, thiserror::Error)]
pub(super) enum Error {
    /// The system had no room for another thread.
    #[error("the setup thread could not start")]
    StartThread(#[from] io::Error),

    /// Pulsar did not close in time, so its files cannot be removed.
    #[error("Pulsar is still open")]
    StillOpen,

    /// A step of the installer failed.
    #[error(transparent)]
    Installer(#[from] installer::Error),
}

impl Error {
    /// Tells the user what went wrong and what they can do about it.
    pub(super) fn advice(&self) -> &'static str {
        match self {
            Self::StillOpen => "Pulsar is still open. Close it and try again.",
            Self::Installer(installer::Error::CreateFolder { .. }) => {
                "Pulsar can't create that folder. Pick another one."
            }
            Self::Installer(installer::Error::Copy { source, .. }) => copy_advice(source),
            Self::Installer(installer::Error::Delete { .. }) => {
                "Pulsar's files are in use. Close it and try again."
            }
            Self::Installer(installer::Error::Registry(_)) => {
                "Pulsar couldn't be added to your apps list."
            }
            Self::StartThread(_) | Self::Installer(_) => "Something went wrong. Try again.",
        }
    }
}

fn copy_advice(error: &io::Error) -> &'static str {
    /// Another program has the file open, or a part of it.
    const IN_USE: [i32; 2] = [32, 33];

    let is_in_use = error
        .raw_os_error()
        .is_some_and(|code| IN_USE.contains(&code));

    match error.kind() {
        io::ErrorKind::PermissionDenied => "Pulsar can't write to that folder. Pick another one.",
        io::ErrorKind::StorageFull => "There isn't enough space on that drive.",
        _ if is_in_use => "Pulsar is open from that folder. Close it and try again.",
        _ => "Pulsar couldn't be copied there. Pick another folder.",
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn a_program_in_use_is_told_apart_from_a_folder_without_access() {
        let advice = |code: i32| {
            let error = Error::from(installer::Error::Copy {
                path: PathBuf::from("Pulsar.exe"),
                source: io::Error::from_raw_os_error(code),
            });

            error.advice()
        };

        assert!(advice(32).contains("open from that folder"));
        assert!(advice(5).contains("can't write"));
        assert!(advice(112).contains("enough space"));
    }
}
