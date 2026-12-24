//! The error type of the library.

use std::io;

use crate::product::Product;

/// The result type of every fallible function in this crate.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// The reason a login failed.
///
/// The messages say what happened, for a log. What to tell the user is up to the program.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The system does not let this program control others. See
    /// [`open_permission_settings`](crate::open_permission_settings).
    #[error("the system does not let this program control others")]
    PermissionMissing,

    /// A game is being played, and restarting the client would end it.
    #[error("a game is being played: {0:?}")]
    GameRunning(Product),

    /// The Riot Client is not where it was last time, nor where it usually is.
    #[error("the Riot Client was not found")]
    ClientNotFound,

    /// The Riot Client was found, but the system could not start it.
    #[error("the Riot Client could not be started")]
    NotLaunched(#[source] io::Error),

    /// The system's interface for screen readers can't be used.
    #[error("the system's accessibility interface is not available")]
    AutomationUnavailable(#[source] Box<dyn std::error::Error + Send + Sync>),

    /// An account is already signed in, so the sign-in form never appears.
    #[error("the Riot Client is signed in to another account")]
    AlreadySignedIn,

    /// Riot does not know this username with this password.
    #[error("the username or password is wrong")]
    WrongCredentials,

    /// Riot asked to try again later.
    #[error("Riot's servers are busy")]
    RiotBusy,

    /// Refused for another reason, in Riot's own words.
    #[error("the Riot Client refused the sign-in: {0}")]
    Refused(String),

    /// Refused, but the client's words could not be read.
    #[error("the Riot Client refused the sign-in without a readable reason")]
    RefusedWithoutReason,

    /// Nothing happened after the form was sent.
    #[error("the Riot Client did not respond to the sign-in")]
    NoAnswer,

    /// The user opened the hidden client, so it is theirs again.
    #[error("the user opened the Riot Client")]
    OpenedByUser,

    /// The login broke off without an answer.
    #[error("the login broke off")]
    Interrupted,
}

impl Error {
    /// Sorts what the client says into the reasons that are known. Riot can change its words at any
    /// time, so this only looks for a few of them.
    pub(crate) fn from_riot(words: &str) -> Self {
        let lowercase = words.to_lowercase();

        if lowercase.contains("credentials") {
            Self::WrongCredentials
        } else if lowercase.contains("trouble signing you in") {
            Self::RiotBusy
        } else if words.is_empty() {
            Self::RefusedWithoutReason
        } else {
            Self::Refused(words.to_owned())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn riots_words_are_sorted_into_known_reasons() {
        let wrong = "Your login credentials don't match an account in our system.";
        let busy = "Sorry, we're having trouble signing you in right now. Please try again later.";
        let locked = "Your account has been locked.";

        assert!(matches!(Error::from_riot(wrong), Error::WrongCredentials));
        assert!(matches!(Error::from_riot(busy), Error::RiotBusy));
        assert!(matches!(Error::from_riot(""), Error::RefusedWithoutReason));
        assert!(matches!(Error::from_riot(locked), Error::Refused(words) if words == locked));
    }
}
