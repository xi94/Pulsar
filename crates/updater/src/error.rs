//! The error type of the library.

use std::io;
use std::path::{Path, PathBuf};

use crate::release::Version;

/// The result type of every fallible function in this crate.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// An error from checking for or installing an update.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The release or its description could not be downloaded.
    #[error(transparent)]
    Download(#[from] http_client::Error),

    /// The description of the release is not valid.
    #[error("the release's description is damaged")]
    DamagedManifest(#[source] serde_json::Error),

    /// A version in the description of the release is not a version.
    #[error("the release's description names an unreadable version")]
    UnreadableVersion,

    /// The download is not the build that was released.
    #[error("the download doesn't match the manifest's SHA-256, so it may be corrupted")]
    HashMismatch,

    /// The release's signature is not a signature.
    #[error("the update's signature is malformed")]
    MalformedSignature,

    /// The build was signed with another key, or not at all.
    #[error("the update isn't signed by its publisher, so it was refused")]
    SignatureRejected(#[source] ed25519_dalek::SignatureError),

    /// The download is not a program with a version.
    #[error("the download isn't a program")]
    NotAProgram,

    /// The download is an old version, which would bring its old mistakes back.
    #[error("the download is version {offered}, which isn't newer than {current}")]
    NotNewer {
        /// The version of the download.
        offered: Version,

        /// The version that is running.
        current: Version,
    },

    /// The key for signing releases is not a key.
    #[error("the signing key has to be 128 hex characters whose halves belong together")]
    MalformedKey,

    /// The program could not be replaced.
    #[error("could not {action} {}", path.display())]
    File {
        /// The action that failed, such as "write".
        action: &'static str,

        /// The file.
        path: PathBuf,

        /// The underlying system error.
        source: io::Error,
    },

    /// The system does not say where the running program is.
    #[error("could not find the running program")]
    UnknownProgram(#[source] io::Error),

    /// The system could not start another thread.
    #[error("could not start working on the update")]
    Thread(#[source] io::Error),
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
}
