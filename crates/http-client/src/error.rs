use std::io;

/// What every request returns.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Why a request did not work out.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The server could not be reached, or the connection could not be trusted.
    #[error("the server could not be reached")]
    Unreachable(#[source] Box<ureq::Error>),

    /// The server answered, but not with what was asked for.
    #[error("the server answered with HTTP {0}")]
    Status(u16),

    /// The answer broke off.
    #[error("the connection was interrupted")]
    Interrupted(#[source] io::Error),

    /// The answer is larger than the request allows.
    #[error("the answer is larger than {limit} bytes")]
    TooLarge {
        /// The most the request allows.
        limit: usize,
    },

    /// The request was cancelled.
    #[error("the request was cancelled")]
    Cancelled,
}

impl From<ureq::Error> for Error {
    fn from(error: ureq::Error) -> Self {
        match error {
            ureq::Error::StatusCode(status) => Self::Status(status),
            error => Self::Unreachable(Box::new(error)),
        }
    }
}
