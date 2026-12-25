//! Opening, locking and deleting the vault.

use std::sync::Arc;
use std::time::{Duration, Instant};

use pgui::prelude::*;
use vault::{DataKey, Error, KeyParams};
use zeroize::Zeroizing;

use super::{Pulsar, unix_now};
use crate::accounts::library::Library;
use crate::background::{Background, Progress};
use crate::demo;
use crate::screens::lock::{LockProblem, Purpose, SettingsProblem};
use crate::settings::Settings;
use crate::storage;

/// The key that the background thread derived from a password.
pub(super) enum NewKey {
    Unlocked(DataKey),
    Created(DataKey, KeyParams),

    /// The same key under a new password.
    Rewrapped(KeyParams),
}

/// The accounts while they are readable.
#[derive(Default)]
pub(super) struct Vault {
    /// Gone while the vault is locked.
    pub(super) key: Option<Arc<DataKey>>,

    /// Empty while the vault is locked, except for the moment until the lock screen covers it.
    pub(super) library: Library,

    /// Turns a password into a key. That is slow on purpose.
    pub(super) deriving: Option<Background<vault::Result<NewKey>>>,
}

/// The purpose of the lock screen with settings that did load.
pub(super) fn purpose_for(settings: &Settings) -> Purpose {
    if settings.master_key.is_some() {
        Purpose::Unlock
    } else {
        Purpose::NewPassword
    }
}

/// The lock screen's description of settings that did not load.
pub(super) fn settings_problem(error: &storage::Error) -> SettingsProblem {
    match error {
        storage::Error::VaultWithoutKey => SettingsProblem::Missing,
        _ => SettingsProblem::Unreadable,
    }
}

impl Pulsar {
    pub(super) fn unlock(&mut self, password: Zeroizing<String>) {
        let Some(params) = self.settings.master_key.clone() else {
            self.refuse(LockProblem::Failed);
            return;
        };

        self.derive(move || DataKey::unlock(&password, &params).map(NewKey::Unlocked));
    }

    pub(super) fn set_password(&mut self, password: Zeroizing<String>) {
        match self.vault.key.clone() {
            Some(key) => self.derive(move || key.rewrap(&password).map(NewKey::Rewrapped)),
            None => self.derive(move || {
                DataKey::create(&password).map(|(key, params)| NewKey::Created(key, params))
            }),
        }
    }

    fn derive(&mut self, work: impl FnOnce() -> vault::Result<NewKey> + Send + 'static) {
        match Background::start("pulsar-key", self.waker.clone(), work) {
            Ok(work) => self.vault.deriving = Some(work),
            Err(error) => {
                tracing::error!(%error, "could not start the key thread");
                self.refuse(LockProblem::Failed);
            }
        }
    }

    /// Goes on with a password once its key is there.
    pub(super) fn finish_deriving(&mut self, ctx: &mut Context) {
        let Some(deriving) = &self.vault.deriving else {
            return;
        };

        let result = match deriving.poll() {
            Progress::Running => return,
            Progress::Finished(result) => Some(result),
            Progress::Lost => None,
        };

        self.vault.deriving = None;

        match result {
            Some(Ok(NewKey::Unlocked(key))) => self.open_vault(key),
            Some(Ok(NewKey::Created(key, params))) => self.create_vault(key, params),
            Some(Ok(NewKey::Rewrapped(params))) => self.change_password(ctx, params),

            Some(Err(Error::WrongPassword)) => {
                tracing::info!("the master password was wrong");
                self.refuse(LockProblem::WrongPassword);
            }
            Some(Err(error)) => {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    "could not derive the vault's key"
                );

                self.refuse(LockProblem::Failed);
            }
            None => {
                tracing::error!("the key thread ended without an answer");
                self.refuse(LockProblem::Failed);
            }
        }
    }

    /// Says that a password did not work, wherever it was typed.
    fn refuse(&mut self, problem: LockProblem) {
        self.lock.fail(problem);
        self.tray.menu.refuse_password();
    }

    fn open_vault(&mut self, key: DataKey) {
        // An unreadable vault opens empty and is never written, so nothing in it gets lost.
        self.vault.library = self
            .saving
            .storage
            .load_library(&key)
            .unwrap_or_else(|error| {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    "could not read the vault"
                );

                Library::default()
            });

        self.enter(key);
    }

    fn create_vault(&mut self, key: DataKey, params: KeyParams) {
        self.settings.master_key = Some(params);
        self.vault.library = Library::default();

        // The vault can only be opened with what the settings say about its key, so they come
        // first.
        if !self.saving.save_settings(&self.settings) {
            self.settings.master_key = None;
            self.lock.fail(LockProblem::Failed);
            return;
        }

        self.enter(key);
        self.request_save();
    }

    fn enter(&mut self, key: DataKey) {
        self.vault.key = Some(Arc::new(key));
        self.logins.find_account_again(&self.vault.library);
        self.ranks.check_soon();
        self.last_activity = Instant::now();
        self.lock.leave();

        if self.adds_demo_accounts && demo::add_accounts(&mut self.vault.library, unix_now()) > 0 {
            self.request_save();
        }

        tracing::info!(accounts = self.vault.library.len(), "the vault is open");
    }

    fn change_password(&mut self, ctx: &mut Context, params: KeyParams) {
        let previous = self.settings.master_key.replace(params);

        if !self.saving.save_settings(&self.settings) {
            self.settings.master_key = previous;
            ctx.toast(Toast::error(
                "Your vault could not be saved, so the password was not changed.",
            ));
        } else if let Err(error) = self.saving.storage.renew_settings_backup() {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "the old master password still fits the settings' backup"
            );
        }

        self.lock.leave();
    }

    /// Asks for a new master password. The vault stays open until there is one.
    pub(super) fn ask_for_new_password(&mut self, ctx: &mut Context) {
        self.shows_settings = false;
        self.lock.arrive(Purpose::NewPassword);

        ctx.close_popup();
        ctx.clear_focus();
    }

    pub(super) fn lock_vault(&mut self, ctx: &mut Context) {
        if self.vault.key.is_none() {
            return;
        }

        // Whatever the last message was about, it is not for everybody. That saving failed is.
        ctx.dismiss_toast();
        self.save_everything(ctx);

        self.logins.hide_accounts(&self.vault.library);
        self.vault.key = None;
        self.shows_settings = false;
        self.screens.account_search.close();
        self.screens.about.close();
        self.updates.status.close();
        self.lock.arrive(Purpose::Unlock);

        self.ranks.forget_pending();
        self.forget_copied_password(ctx);
        self.deleted = None;
        ctx.close_popup();
        ctx.clear_focus();

        tracing::info!("the vault is locked");
    }

    pub(super) fn delete_vault(&mut self) {
        if let Err(error) = self.saving.storage.delete_vault() {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                "could not delete the vault"
            );

            self.lock.fail(LockProblem::Failed);
            return;
        }

        self.vault = Vault::default();
        self.settings.master_key = None;
        self.saving.save_settings(&self.settings);
        self.lock.arrive(Purpose::NewPassword);
    }

    /// Goes on with the saved settings if they load by now.
    pub(super) fn load_settings_again(&mut self) {
        match self.saving.load_settings_again() {
            Ok(mut settings) => {
                self.lock.arrive(purpose_for(&settings));
                self.updates.remember_version(&mut settings);
                self.settings = settings;
            }
            Err(error) => {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    "the settings still do not load"
                );

                self.lock.fail_rescue(settings_problem(&error));
            }
        }
    }

    /// Begins with a new vault, and keeps the one that cannot be opened in a folder of its own.
    pub(super) fn start_fresh(&mut self) {
        if let Err(error) = self.saving.storage.set_vault_aside() {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                "could not set the old vault aside"
            );

            self.lock.fail(LockProblem::Failed);
            return;
        }

        tracing::info!("the old vault was set aside");
        self.load_settings_again();
    }

    /// Forgets the accounts of a locked vault. They stay until the lock screen covers them, so
    /// the page does not empty before it fades.
    pub(super) fn wipe_when_covered(&mut self) {
        if !self.is_on_screen {
            self.lock.skip_animation();
        }

        let is_covered = self.lock.cover() >= 1.0;
        if self.vault.key.is_none() && is_covered && !self.vault.library.is_empty() {
            self.vault.library = Library::default();
            self.screens.library.reset();
        }
    }

    /// Notices that the user is there, which holds back the automatic lock.
    pub(super) fn note_activity(&mut self, ui: &Ui<'_>) {
        if ui.input().events().next().is_some() {
            self.last_activity = Instant::now();
        }
    }

    pub(super) fn lock_when_idle(&mut self, ctx: &mut Context) {
        const MINUTE: Duration = Duration::from_secs(60);

        if self.settings.auto_lock_minutes == 0 {
            self.last_activity = Instant::now();
        }

        if self.settings.auto_lock_minutes == 0 || self.vault.key.is_none() {
            return;
        }

        let limit = MINUTE * self.settings.auto_lock_minutes;
        match limit.checked_sub(self.last_activity.elapsed()) {
            Some(left) if !left.is_zero() => ctx.request_repaint_after(left),
            _ => self.lock_vault(ctx),
        }
    }
}
