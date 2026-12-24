//! Errors of reading and writing Pulsar's files.

use std::io;
use std::path::{Path, PathBuf};

/// The result of reading or writing Pulsar's files.
pub(crate) type Result<T, E = Error> = std::result::Result<T, E>;

/// An error from reading, writing, encrypting or decrypting a file.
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
        /// The action that failed, such as "read".
        action: &'static str,

        /// The file or folder.
        path: PathBuf,

        /// The underlying system error.
        source: io::Error,
    },

    /// A file is not in the format it should be.
    #[error("{} is damaged", path.display())]
    Damaged {
        /// The file.
        path: PathBuf,

        /// The position of the first error.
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

    /// The accounts could not be encrypted or decrypted.
    #[error(transparent)]
    Crypto(#[from] vault::Error),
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
