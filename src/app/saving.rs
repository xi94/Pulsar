//! Writing changes to disk.

use std::time::{Duration, Instant};

use pgui::prelude::*;

use super::Pulsar;
use super::vault::Vault;
use crate::settings::Settings;
use crate::storage::{self, Storage};

/// Changes are saved once they have settled for this long, so dragging a slider writes one file.
const SAVE_DELAY: Duration = Duration::from_millis(500);

/// The delay before another attempt after saving failed.
const SAVE_RETRY: Duration = Duration::from_secs(10);

/// Brings the files up to date with what changed, and remembers what the user knows about it.
pub(super) struct Saving {
    pub(super) storage: Storage,

    /// The settings as they are on disk.
    saved_settings: Settings,

    due: Option<Instant>,
    has_told_failure: bool,
    has_told_unreadable: bool,
}

impl Saving {
    /// `saved_settings` are the ones that were loaded from `storage`.
    pub(super) fn new(storage: Storage, saved_settings: Settings) -> Self {
        Self {
            storage,
            saved_settings,
            due: None,
            has_told_failure: false,
            has_told_unreadable: false,
        }
    }

    /// Reads the settings once more, after they did not load.
    pub(super) fn load_settings_again(&mut self) -> storage::Result<Settings> {
        let settings = self.storage.load_settings()?;
        self.saved_settings = settings.clone();
        Ok(settings)
    }

    /// Saves the accounts and the settings, and tries again later if that does not work. Returns
    /// whether everything that may be saved is saved.
    fn save(&mut self, vault: &Vault, settings: &Settings) -> bool {
        let saved_accounts = self.save_accounts(vault);
        let saved_settings = self.save_settings(settings);
        let is_saved = saved_accounts && saved_settings;

        self.due = (!is_saved).then(|| Instant::now() + SAVE_RETRY);
        is_saved
    }

    /// Returns whether every account that may be saved is saved. While the vault is locked, that is
    /// about the ones that could not be written before.
    fn save_accounts(&mut self, vault: &Vault) -> bool {
        if !self.storage.can_save_accounts() {
            return true;
        }

        let saved = match &vault.key {
            Some(key) => self.storage.save_library(&vault.library, key),
            None => self.storage.save_unsaved_accounts(),
        };

        saved
            .inspect_err(|error| {
                tracing::error!(
                    error = error as &dyn std::error::Error,
                    "could not save the accounts"
                );
            })
            .is_ok()
    }

    /// Returns whether the settings are saved, if they may be.
    pub(super) fn save_settings(&mut self, settings: &Settings) -> bool {
        let can_save = self.storage.can_save_settings();

        if can_save && let Err(error) = self.storage.save_settings(settings) {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                "could not save the settings"
            );

            return false;
        }

        self.saved_settings = settings.clone();
        true
    }
}

impl Pulsar {
    pub(super) fn request_save(&mut self) {
        self.saving.due = Some(Instant::now() + SAVE_DELAY);
        self.ranks.check_soon();
    }

    pub(super) fn save_when_due(&mut self, ctx: &mut Context) {
        if self.saving.due.is_none() && self.settings != self.saving.saved_settings {
            self.request_save();
        }

        let Some(due) = self.saving.due else {
            return;
        };

        match due.checked_duration_since(Instant::now()) {
            Some(wait) if !wait.is_zero() => ctx.request_repaint_after(wait),
            _ => {
                self.save_everything(ctx);
            }
        }
    }

    /// Saves the accounts and the settings. Tells the user once when that stops working and keeps
    /// trying. Returns whether everything that may be saved is saved.
    pub(super) fn save_everything(&mut self, ctx: &mut Context) -> bool {
        let is_saved = self.saving.save(&self.vault, &self.settings);

        let was_told = std::mem::replace(&mut self.saving.has_told_failure, !is_saved);
        if !is_saved && !was_told {
            ctx.toast(Toast::error("Your changes could not be saved"));
        }

        is_saved
    }

    pub(super) fn save_before_ending(&mut self) {
        self.saving.save(&self.vault, &self.settings);
    }

    /// Warns about a vault that did not load. The lock screen says it when the settings did not.
    pub(super) fn tell_when_unreadable(&mut self, ctx: &mut Context) {
        let is_open = self.vault.key.is_some();
        let is_readable = self.saving.storage.can_save_accounts();

        if is_open && !is_readable && !self.saving.has_told_unreadable {
            self.saving.has_told_unreadable = true;
            ctx.toast(Toast::error(
                "Saved data could not be read. Changes will not be kept.",
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::Arc;

    use vault::DataKey;

    use super::*;
    use crate::accounts::games::Game;
    use crate::accounts::library::{AccountDetails, Library};

    #[test]
    fn changes_that_could_not_be_saved_survive_locking() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let in_the_way = folder.path().join("accounts.vault.tmp");
        let open = || Storage::open(folder.path().to_owned()).expect("open");

        let (key, params) = DataKey::create("a password").expect("a key");
        let key = Arc::new(key);
        let mut settings = Settings::default();
        settings.master_key = Some(params);

        let mut vault = Vault {
            key: Some(key.clone()),
            ..Vault::default()
        };

        vault
            .library
            .add(Game::League, AccountDetails::default())
            .expect("room");

        // Nothing can be written while a folder has the name of the new file.
        fs::create_dir(&in_the_way).expect("a folder");
        let mut saving = Saving::new(open(), settings.clone());
        assert!(!saving.save(&vault, &settings));

        let locked = Vault::default();
        assert!(!saving.save(&locked, &settings), "it is still in the way");
        assert!(saving.due.is_some());

        fs::remove_dir(&in_the_way).expect("it is empty");
        assert!(saving.save(&locked, &settings));
        assert!(saving.due.is_none());

        let mut storage = open();
        storage.load_settings().expect("settings");
        let library: Library = storage.load_library(&key).expect("library");
        assert_eq!(library.len(), 1);
    }
}
