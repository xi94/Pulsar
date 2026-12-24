//! The operations a login needs from the Riot Client on every system.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::error::Result;
use crate::product::Product;
use crate::watch::ClientView;

/// Tells a login to stop. Clones stop together.
#[derive(Debug, Clone, Default)]
pub(crate) struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    pub(crate) fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub(crate) fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// The state in which a login leaves the client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HandBack {
    Minimized,
    Shown,
}

/// The Riot Client, seen and used through its window.
///
/// The parts about hiding do nothing unless a system supports it.
pub(crate) trait RiotClient {
    /// Whether this program may use other programs' windows. Asks the user when it may not.
    fn is_permitted(&mut self) -> bool {
        true
    }

    /// The game that is being played.
    fn running_game(&mut self) -> Option<Product>;

    /// Finds the client's executable, starting with the place where it was the last time.
    fn find(&mut self, remembered: Option<&Path>) -> Option<PathBuf>;

    /// Whether a client is open that a login can go on with instead of starting a new one.
    fn can_be_taken_over(&mut self) -> bool {
        false
    }

    /// Ends every process of the client, and waits until they are gone.
    fn quit(&mut self);

    /// Makes the client open at its form. It has to be closed.
    fn forget_sign_in(&mut self);

    /// Starts the client with `product` chosen. An open client is told to choose it instead.
    fn launch(&mut self, executable: &Path, product: Product) -> Result<()>;

    fn bring_to_front(&mut self);

    /// Gets ready to look at the client and to press its buttons.
    fn connect(&mut self) -> Result<()>;

    fn disconnect(&mut self);

    fn look(&mut self) -> ClientView;

    /// Fills in the form and submits it. Returns whether that worked, not whether Riot agreed.
    fn fill_and_submit(&mut self, username: &str, password: &str) -> bool;

    fn press_play(&mut self);

    /// Keeps the client's windows out of sight from now on. Returns whether that works.
    fn hide(&mut self, _shows_live_view: bool) -> bool {
        false
    }

    fn is_hidden(&self) -> bool {
        false
    }

    /// Starts to look out for the user opening the hidden client.
    fn watch_for_user(&mut self) {}

    fn was_opened_by_user(&self) -> bool {
        false
    }

    /// Whether a game was started since the client was hidden.
    fn has_game_started(&mut self) -> bool {
        false
    }

    /// Shows in the live view of a hidden client what the login is doing.
    fn show_progress(&mut self, _progress: &str) {}

    /// Leaves the client to the user, and shows it again if it was hidden.
    fn hand_back(&mut self, _how: HandBack) {}
}
