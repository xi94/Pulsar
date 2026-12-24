//! The icon in the tray, its menu, and the notice about a login while the window is hidden.

use pgui::Flyout;
use pgui::prelude::*;
use pgui::tray::{Tray, TrayEvent, TrayIcon, TrayMenuItem};
use updater::Stage;

use super::logins::Target;
use super::{Pulsar, library_view};
use crate::accounts::games::Game;
use crate::art::game_icon;
use crate::command::Command;
use crate::screens::login_card::LoginState;
use crate::screens::tray::{
    LoginNotice, MENU_SIZE, NOTICE_SIZE, TrayMenu, TrayRequest, TrayView, UpdateState, VaultState,
};

/// The menu bar of macOS only uses the shape, so it gets the bare star.
const ICON: &[u8] = if cfg!(target_os = "macos") {
    include_bytes!("../../assets/app-mark.png")
} else {
    include_bytes!("../../assets/app-icon-64.png")
};

const MENU: &str = "tray menu";
const NOTICE: &str = "login notice";

/// The numbers of the items in the system's own menu. The accounts come after them.
const SHOW_ITEM: u32 = 0;
const QUIT_ITEM: u32 = 1;
const FIRST_ACCOUNT_ITEM: u32 = 2;

/// Everything about the tray that outlives a frame.
#[derive(Debug, Default)]
pub(super) struct TrayState {
    pub(super) menu: TrayMenu,

    /// The notice while it is open.
    notice: Option<LoginNotice>,

    /// The accounts in the system's own menu, in its order.
    menu_accounts: Vec<Target>,
}

impl Pulsar {
    /// Keeps the icon and the notice up to date.
    pub(super) fn follow_tray(&mut self, app: &mut AppContext<'_>) {
        app.tray().show(self.tray_icon());

        if Tray::HAS_SYSTEM_MENU {
            let (items, accounts) = self.system_menu();
            app.tray().set_menu(items);
            self.tray.menu_accounts = accounts;
        } else {
            self.open_notice_when_hidden(app);
        }
    }

    pub(super) fn tray_icon(&self) -> TrayIcon {
        let is_locked = self.vault.key.is_none();
        let tooltip = if is_locked {
            "Pulsar (locked)"
        } else {
            "Pulsar"
        };

        TrayIcon::new(ICON, tooltip).dimmed(is_locked)
    }

    /// Opens the notice for a login that goes on while nobody can see the window. It then stays with
    /// that login, even if the window comes back.
    fn open_notice_when_hidden(&mut self, app: &mut AppContext<'_>) {
        if self.tray.notice.is_some() || self.vault.key.is_none() || !app.window().is_hidden() {
            return;
        }

        let login = self.logins.view(self.settings.launch_game);
        if login.is_some_and(|login| login.state == LoginState::Running) {
            self.tray.notice = Some(LoginNotice::default());
            app.open_flyout(Flyout::notice(NOTICE, NOTICE_SIZE));
        }
    }

    pub(super) fn answer_tray(&mut self, event: TrayEvent, app: &mut AppContext<'_>) {
        match event {
            TrayEvent::Clicked => {
                app.close_flyout(MENU);
                app.show_window();
            }
            TrayEvent::MenuRequested(icon) => {
                self.updates.check_quietly();
                app.open_flyout(Flyout::menu(MENU, icon, MENU_SIZE));
            }

            TrayEvent::MenuItem(SHOW_ITEM) => app.show_window(),
            TrayEvent::MenuItem(QUIT_ITEM) => self.commands.push(Command::Quit),
            TrayEvent::MenuItem(item) => {
                let row = item.checked_sub(FIRST_ACCOUNT_ITEM);
                let target = row.and_then(|row| self.tray.menu_accounts.get(row as usize));

                if let Some(&Target { account, game }) = target {
                    self.commands.push(Command::LogIn { account, game });
                }
            }
        }
    }

    // ---- Flyouts --------------------------------------------------------------------------------

    pub(super) fn show_flyout(
        &mut self,
        name: &'static str,
        ui: &mut Ui<'_>,
        app: &mut AppContext<'_>,
    ) {
        match name {
            MENU => self.show_menu(ui, app),
            NOTICE => self.show_notice(ui, app),
            _ => {}
        }
    }

    pub(super) fn forget_flyout(&mut self, name: &'static str) {
        match name {
            MENU => self.tray.menu.close(),
            NOTICE => self.tray.notice = None,
            _ => {}
        }
    }

    fn show_menu(&mut self, ui: &mut Ui<'_>, app: &mut AppContext<'_>) {
        let vault = match (&self.vault.key, &self.settings.master_key) {
            (Some(_), _) => VaultState::Open,
            (None, Some(_)) => VaultState::Locked {
                is_checking: self.vault.deriving.is_some(),
            },
            (None, None) => VaultState::Missing,
        };

        let view = TrayView {
            library: library_view(
                &self.vault,
                &self.settings,
                &self.art,
                &self.banners,
                &self.ranks,
            ),
            vault,
            update: update_state(self.updates.updater.stage()),
        };

        match self.tray.menu.show(ui, &view, &mut self.commands) {
            Some(TrayRequest::Unlock(password)) => self.unlock(password),
            Some(TrayRequest::Close) => app.close_flyout(MENU),
            None => {}
        }
    }

    fn show_notice(&mut self, ui: &mut Ui<'_>, app: &mut AppContext<'_>) {
        let Some(notice) = &mut self.tray.notice else {
            return;
        };

        let login = self.logins.view(self.settings.launch_game);
        let view = library_view(
            &self.vault,
            &self.settings,
            &self.art,
            &self.banners,
            &self.ranks,
        );

        if !notice.show(ui, &view, login, &mut self.commands) {
            return;
        }

        // Someone who opens the window later has already heard that it worked.
        if notice.is_about_success() && app.window().is_hidden() {
            self.logins.leave();
        }

        app.close_flyout(NOTICE);
    }

    // ---- The system's own menu --------------------------------------------------------------------

    /// The menu under the icon on macOS, and the accounts in it.
    fn system_menu(&self) -> (Vec<TrayMenuItem>, Vec<Target>) {
        let action = |id, label: &str| TrayMenuItem::Action {
            id,
            label: label.to_owned(),
        };

        let mut accounts = Vec::new();
        let mut items = Vec::new();

        if self.vault.key.is_some() {
            for game in self.settings.ordered_games() {
                items.push(self.game_menu(game, &mut accounts));
            }
        } else if self.settings.master_key.is_some() {
            items.push(action(SHOW_ITEM, "Unlock Pulsar…"));
        } else {
            items.push(TrayMenuItem::Note("Vault locked".to_owned()));
        }

        items.push(TrayMenuItem::Separator);
        items.push(action(SHOW_ITEM, "Show Pulsar"));
        items.push(action(QUIT_ITEM, "Quit Pulsar"));

        (items, accounts)
    }

    /// The accounts of a game, which are added to `accounts` as well.
    fn game_menu(&self, game: Game, accounts: &mut Vec<Target>) -> TrayMenuItem {
        let mut items = Vec::new();

        for account in self.vault.library.visible_in(game) {
            items.push(TrayMenuItem::Action {
                id: FIRST_ACCOUNT_ITEM + accounts.len() as u32,
                label: account.username.clone(),
            });

            accounts.push(Target {
                account: account.id,
                game,
            });
        }

        if items.is_empty() {
            items.push(TrayMenuItem::Note("No accounts".to_owned()));
        }

        TrayMenuItem::Submenu {
            label: game.title().to_owned(),
            icon_png: Some(game_icon(game)),
            items,
        }
    }
}

fn update_state(stage: &Stage) -> UpdateState {
    match stage {
        Stage::Idle | Stage::Checking | Stage::UpToDate | Stage::CheckFailed(_) => {
            UpdateState::None
        }
        Stage::Available | Stage::ManualUpgrade | Stage::Failed(_) | Stage::Cancelled => {
            UpdateState::Available
        }
        Stage::Downloading(_) | Stage::Verifying | Stage::Installing | Stage::Installed { .. } => {
            UpdateState::Installing
        }
    }
}
