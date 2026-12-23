//! Writing changes to disk.

use std::time::{Duration, Instant};

use pgui::prelude::*;

use super::Pulsar;

/// Changes are saved once they have settled for this long, so dragging a slider writes one file.
const SAVE_DELAY: Duration = Duration::from_millis(500);

/// How long to wait before trying again after saving failed.
const SAVE_RETRY: Duration = Duration::from_secs(10);

impl Pulsar {
    pub(super) fn request_save(&mut self) {
        self.save_due = Some(Instant::now() + SAVE_DELAY);
        self.ranks.check_soon();
    }

    pub(super) fn save_when_due(&mut self, ctx: &mut Context) {
        if self.save_due.is_none() && self.settings != self.saved_settings {
            self.request_save();
        }

        let Some(due) = self.save_due else {
            return;
        };

        match due.checked_duration_since(Instant::now()) {
            Some(wait) if !wait.is_zero() => ctx.request_repaint_after(wait),
            _ => self.save_everything(ctx),
        }
    }

    /// Saves the accounts and the settings. Tells the user once when that stops working and keeps
    /// trying.
    pub(super) fn save_everything(&mut self, ctx: &mut Context) {
        self.save_due = None;

        let saved_accounts = self.save_accounts();
        let saved_settings = self.save_settings();
        if saved_accounts && saved_settings {
            self.has_told_saving_failed = false;
            return;
        }

        self.save_due = Some(Instant::now() + SAVE_RETRY);
        if !std::mem::replace(&mut self.has_told_saving_failed, true) {
            ctx.toast(Toast::new("Your changes could not be saved."));
        }
    }

    /// Returns whether everything that may be saved is saved.
    pub(super) fn save_accounts(&mut self) -> bool {
        let Some(key) = &self.vault.key else {
            return true;
        };

        if !self.storage.can_save_accounts() {
            return true;
        }

        self.storage
            .save_library(&self.vault.library, key)
            .inspect_err(|error| {
                tracing::error!(
                    error = error as &dyn std::error::Error,
                    "could not save the accounts"
                );
            })
            .is_ok()
    }

    /// Returns whether everything that may be saved is saved.
    pub(super) fn save_settings(&mut self) -> bool {
        let can_save = self.storage.can_save_settings();

        if can_save && let Err(error) = self.storage.save_settings(&self.settings) {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                "could not save the settings"
            );

            return false;
        }

        self.saved_settings = self.settings.clone();
        true
    }

    pub(super) fn tell_when_unreadable(&mut self, ctx: &mut Context) {
        let is_readable = self.storage.can_save_settings() && self.storage.can_save_accounts();

        if !is_readable && !self.has_told_unreadable {
            self.has_told_unreadable = true;
            ctx.toast(Toast::new(
                "Saved data could not be read - changes will not be kept",
            ));
        }
    }
}
