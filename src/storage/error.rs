//! What can go wrong with the files.

use std::io;
use std::path::{Path, PathBuf};

/// What everything that reads or writes the files returns.
pub(crate) type Result<T, E = Error> = std::result::Result<T, E>;

/// Why a file could not be read, written, encrypted or decrypted.
///
/// Each message describes only its own step, and the cause stays available through
/// [`source`](std::error::Error::source). Whoever handles the error decides whether to show or
/// log the whole chain. No message ever contains a password, a key or text out of the vault.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub(crate) enum Error {
    /// A file or folder could not be used.
    #[error("could not {action} {}", path.display())]
    File {
        /// What was being done, such as "read".
        action: &'static str,

        /// The file or folder.
        path: PathBuf,

        /// What the system said.
        source: io::Error,
    },

    /// A file is not in the format it should be.
    #[error("{} is damaged", path.display())]
    Damaged {
        /// The file.
        path: PathBuf,

        /// Where it stopped making sense.
        source: serde_json::Error,
    },

    /// The vault decrypted, but what was inside is not a list of accounts. The parser's own
    /// message could quote a password, so only the position is kept.
    #[error("the vault's contents are damaged at line {line}, column {column}")]
    DamagedContents {
        /// The line, from 1.
        line: usize,

        /// The column, from 1.
        column: usize,
    },

    /// There is a vault, but the settings that hold its wrapped key are gone.
    #[error("there is a vault, but the settings that open it are missing")]
    VaultWithoutKey,

    /// The file did not load, so saving is off to protect what is on disk.
    #[error("{} did not load, so it is not being overwritten", path.display())]
    SavingPaused {
        /// The file.
        path: PathBuf,
    },

    /// Settings or accounts could not be turned into text to save.
    #[error("could not prepare the data for saving")]
    Encode(#[source] serde_json::Error),

    /// The master password is wrong, or its wrapped key was changed.
    #[error("the master password is wrong")]
    WrongPassword,

    /// Argon2 could not run, because of unusable limits or too little memory.
    #[error("could not derive a key from the master password")]
    KeyDerivation(#[source] argon2::Error),

    /// The system could not give random numbers, which every key is made of.
    #[error("the system has no random numbers")]
    Randomness(#[source] getrandom::Error),

    /// The data could not be encrypted.
    #[error("could not encrypt the data")]
    Encryption,

    /// The data was changed, or was encrypted with another key.
    #[error("the vault was changed or belongs to another key")]
    Decryption,
}

impl Error {
    /// Wraps what the system said about `path`.
    pub(crate) fn file(action: &'static str, path: &Path) -> impl FnOnce(io::Error) -> Self {
        move |source| Self::File {
            action,
            path: path.to_owned(),
            source,
        }
    }

    /// Whether a file or folder simply is not there.
    pub(crate) fn is_missing_file(&self) -> bool {
        matches!(self, Self::File { source, .. } if source.kind() == io::ErrorKind::NotFound)
    }
}
