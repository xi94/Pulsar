//! Errors of rank lookups.

/// The result of a lookup.
pub(crate) type Result<T, E = Error> = std::result::Result<T, E>;

/// An error from a lookup. Except for [`PlayerNotFound`](Error::PlayerNotFound), none of these say
/// anything about the player, so what was known before still holds.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub(crate) enum Error {
    /// OP.GG is busy or has had too many questions. Other lookups wait a while as well.
    #[error("OP.GG is busy")]
    Busy,

    /// The request did not work out.
    #[error("OP.GG could not be asked")]
    Request(#[source] http_client::Error),

    /// The answer is not even JSON.
    #[error("OP.GG's answer is not JSON")]
    NotJson(#[source] serde_json::Error),

    /// The answer makes no sense, which happens when OP.GG changes its pages.
    #[error("OP.GG's answer could not be read")]
    Unreadable,

    /// OP.GG knows no player with this Riot ID.
    #[error("OP.GG knows no player with this Riot ID")]
    PlayerNotFound,

    /// The lookup is not about a player, such as one with a malformed Riot ID.
    #[error("this Riot ID or region can't be looked up")]
    Unanswerable,
}

impl From<http_client::Error> for Error {
    fn from(error: http_client::Error) -> Self {
        const TOO_MANY_REQUESTS: u16 = 429;
        const SERVER_ERRORS: u16 = 500;

        match error {
            http_client::Error::Status(TOO_MANY_REQUESTS | SERVER_ERRORS..) => Self::Busy,
            error => Self::Request(error),
        }
    }
}
