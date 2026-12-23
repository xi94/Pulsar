//! Stands in for the Riot Client on systems that it doesn't run on.

use std::path::{Path, PathBuf};

use crate::client::{CancelToken, RiotClient};
use crate::error::{Error, Result};
use crate::product::Product;
use crate::watch::ClientView;

/// Whether logins for `product` work on this system.
pub fn supports(_product: Product) -> bool {
    false
}

/// Opens the system's settings where the user can let this program control others.
pub fn open_permission_settings() {}

/// Shows a client that an earlier run hid and never showed again, such as after a crash.
pub fn show_forgotten_client() {}

/// A client that is never found.
pub(crate) struct Client;

impl Client {
    pub(crate) fn new(_cancel: CancelToken) -> Self {
        Self
    }
}

impl RiotClient for Client {
    fn running_game(&mut self) -> Option<Product> {
        None
    }

    fn find(&mut self, _remembered: Option<&Path>) -> Option<PathBuf> {
        None
    }

    fn quit(&mut self) {}

    fn forget_sign_in(&mut self) {}

    fn launch(&mut self, _executable: &Path, _product: Product) -> Result<()> {
        Err(Error::ClientNotFound)
    }

    fn bring_to_front(&mut self) {}

    fn connect(&mut self) -> Result<()> {
        Err(Error::ClientNotFound)
    }

    fn disconnect(&mut self) {}

    fn look(&mut self) -> ClientView {
        ClientView::default()
    }

    fn fill_and_submit(&mut self, _username: &str, _password: &str) -> bool {
        false
    }

    fn press_play(&mut self) {}
}
