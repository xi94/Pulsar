//! The commands that concern accounts.

use std::time::{Duration, Instant};

use pgui::prelude::*;

use super::Pulsar;
use crate::accounts::games::{Game, RankedGame};
use crate::accounts::view::AccountSort;
use crate::accounts::{AccountId, Removed};
use crate::command::{FormPlace, ProfileSite, SavedAccount};
use crate::ranks::pages;

/// Accounts that were just deleted, for as long as the message about it offers to undo that.
#[derive(Debug)]
pub(super) struct DeletedAccounts {
    message: ToastId,
    accounts: Vec<Removed>,
}

/// A password that is on the clipboard.
#[derive(Debug, Clone, Copy)]
pub(super) struct CopiedPassword {
    expires: Instant,
}

impl Pulsar {
    pub(super) fn copy_username(&self, ctx: &mut Context, account: AccountId) {
        let Some(account) = self.vault.accounts.get(account) else {
            return;
        };

        ctx.clipboard().set_text(&account.username);
        self.notify(ctx, Toast::success("Username copied"));
    }

    /// Copies the password and takes it off the clipboard again after a while.
    pub(super) fn copy_password(&mut self, ctx: &mut Context, account: AccountId) {
        const LIFETIME: Duration = Duration::from_secs(30);

        let Some(account) = self.vault.accounts.get(account) else {
            return;
        };

        ctx.clipboard().set_secret(account.password.expose());
        self.copied_password = Some(CopiedPassword {
            expires: Instant::now() + LIFETIME,
        });

        let message = Toast::success("Password copied").countdown("Clears in", LIFETIME);
        self.notify(ctx, message);
    }

    pub(super) fn clear_copied_password(&mut self, ctx: &mut Context) {
        let Some(copied) = self.copied_password else {
            return;
        };

        match copied.expires.checked_duration_since(Instant::now()) {
            Some(left) if !left.is_zero() => ctx.request_repaint_after(left),
            _ => self.forget_copied_password(ctx),
        }
    }

    /// Takes the password off the clipboard now, unless something else was copied since.
    pub(super) fn forget_copied_password(&mut self, ctx: &mut Context) {
        if self.copied_password.take().is_some() {
            ctx.clipboard().clear_secret();
        }
    }

    pub(super) fn open_profile(
        &self,
        ctx: &mut Context,
        account: AccountId,
        game: Game,
        site: ProfileSite,
    ) {
        let Some(account) = self.vault.accounts.get(account) else {
            return;
        };

        let Some(riot_id) = account.parsed_riot_id() else {
            return;
        };

        let page = match site {
            ProfileSite::Dpm => pages::dpm(riot_id),
            ProfileSite::OpGg if game.ranked() == Some(RankedGame::Tactics) => {
                pages::tactics(riot_id, &account.region)
            }
            ProfileSite::OpGg => pages::league(riot_id, &account.region),
        };

        if let Err(error) = open::that_detached(page) {
            tracing::warn!(%error, "could not open the browser");
            ctx.toast(Toast::error("The page could not be opened"));
        }
    }

    pub(super) fn save_account(
        &mut self,
        ctx: &mut Context,
        account: SavedAccount,
        place: FormPlace,
    ) {
        let accounts = &mut self.vault.accounts;

        let id = if let Some(id) = account.id {
            accounts.update(id, account.details);
            id
        } else {
            match accounts.add(account.game, account.details) {
                Ok(id) => id,
                Err(error) => {
                    tracing::info!(%error, "could not add the account");
                    ctx.toast(Toast::error("This game can't hold any more accounts"));
                    return;
                }
            }
        };

        // The window may show a form of its own, which has nothing to do with the one in the tray.
        if place == FormPlace::Window {
            self.screens
                .library
                .finish_form(id, &self.vault.accounts, self.settings.game());
        }

        self.request_save();
    }

    pub(super) fn reorder_accounts(&mut self, order: &[AccountId]) {
        self.vault.accounts.order_as(order);
        self.settings.account_sort = AccountSort::YourOrder;
        self.request_save();
    }

    pub(super) fn delete_accounts(&mut self, ctx: &mut Context, accounts: &[AccountId]) {
        const TIME_TO_UNDO: Duration = Duration::from_secs(6);

        let removed = self.vault.accounts.remove(accounts);
        let message = match removed.as_slice() {
            [] => return,
            [one] => format!("{} deleted", one.account().display_name().0),
            several => format!("{} accounts deleted", several.len()),
        };

        let message = Toast::new(message)
            .icon(Icon::Trash)
            .action("Undo")
            .lifetime(TIME_TO_UNDO);

        let message = ctx.toast(message);
        self.deleted = Some(DeletedAccounts {
            message,
            accounts: removed,
        });
        self.request_save();
    }

    /// Puts deleted accounts back once the message about them is clicked, and forgets them for good
    /// once it is gone.
    pub(super) fn undo_delete_on_click(&mut self, ctx: &mut Context) {
        let Some(message) = self.deleted.as_ref().map(|deleted| deleted.message) else {
            return;
        };

        let is_clicked = ctx.take_toast_click(message);
        if !is_clicked && ctx.is_toast_showing(message) {
            return;
        }

        let Some(deleted) = self.deleted.take().filter(|_| is_clicked) else {
            return;
        };

        let wanted = deleted.accounts.len();
        let restored = self.vault.accounts.restore(deleted.accounts);
        if restored.len() < wanted {
            ctx.toast(Toast::error(if wanted == 1 {
                "There's no room left to restore that account"
            } else {
                "There's no room left to restore them all"
            }));
        }

        self.screens.library.point_out(&restored);
        self.request_save();
        ctx.request_repaint();
    }

    /// Shows a message that people can turn off in the settings. It would be old news by the time
    /// that a hidden window comes back.
    pub(super) fn notify(&self, ctx: &mut Context, toast: Toast) {
        if self.settings.notifications && self.is_on_screen {
            ctx.toast(toast);
        }
    }
}
