use std::io;
use std::path::PathBuf;

/// What every fallible function in this crate returns.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Why something could not be installed or removed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The folder for the program could not be created.
    #[error("could not create {}", path.display())]
    CreateFolder {
        path: PathBuf,

        /// What the system said.
        source: io::Error,
    },

    /// The program could not be copied, for example because it runs from there already.
    #[error("could not copy the program to {}", path.display())]
    Copy {
        path: PathBuf,

        /// What the system said.
        source: io::Error,
    },

    /// A file could not be deleted, most likely because it is in use.
    #[error("could not delete {}", path.display())]
    Delete {
        path: PathBuf,

        /// What the system said.
        source: io::Error,
    },

    /// A shortcut could not be created.
    #[error("could not create the shortcut {}", path.display())]
    Shortcut {
        path: PathBuf,

        /// What the system said.
        source: windows::core::Error,
    },

    /// The registry could not be changed.
    #[error("could not change the registry")]
    Registry(#[source] windows::core::Error),

    /// The system does not say where one of its folders is.
    #[error("could not find one of the system's folders")]
    FindFolder(#[source] windows::core::Error),

    /// The shell that deletes the program after it has ended could not start.
    #[error("could not start the shell that cleans up")]
    StartCleanup(#[source] io::Error),

    /// The system does not say where the running program is.
    #[error("could not find the running program")]
    FindProgram(#[source] io::Error),
}
