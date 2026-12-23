//! The application: what is open, what is on screen and what every command does.

mod account_commands;
mod banners;
mod client_search;
mod login;
mod ranks;
mod saving;
mod tray;
mod updates;
mod vault;

use std::time::{Instant, SystemTime, UNIX_EPOCH};

use pgui::prelude::*;
use pgui::tray::TrayEvent;
use pgui::{GraphicsApi, Waker};

use crate::VERSION;
use crate::art::{self, Art, Picture};
use crate::command::{Command, Commands};
use crate::logging::DiagnosticLog;
use crate::look;
use crate::screens::account_search::AccountSearch;
use crate::screens::library::{self, LibraryScreen, LibraryView};
use crate::screens::lock::{LockRequest, LockScreen, Purpose};
use crate::screens::login::LoginCard;
use crate::screens::rail::{self, RailView};
use crate::screens::settings::{SettingsScreen, SettingsView};
use crate::screens::updates as update_screen;
use crate::settings::Settings;
use crate::setup;
use crate::storage::Storage;

use self::account_commands::{CopiedPassword, DeletedAccounts};
use self::banners::Banners;
use self::client_search::ClientSearch;
use self::login::{Logins, Target};
use self::ranks::Ranks;
use self::tray::TrayState;
use self::updates::Updates;
use self::vault::Vault;

/// The height of the window's buttons. Pages start below them.
const TITLE_BAR: f32 = 34.0;

/// The room that the system's own window buttons take on macOS.
const NATIVE_TITLE_BAR: f32 = 40.0;

/// What the app starts with.
pub(crate) struct Launch {
    pub(crate) adds_demo_accounts: bool,

    /// Whether the system started Pulsar, and not the user.
    pub(crate) is_autostart: bool,
    pub(crate) storage: Storage,
    pub(crate) settings: Settings,
    pub(crate) log: DiagnosticLog,
}

pub(crate) struct Pulsar {
    adds_demo_accounts: bool,
    storage: Storage,
    log: DiagnosticLog,
    waker: Waker,

    settings: Settings,

    /// The settings as they are on disk.
    saved_settings: Settings,
    save_due: Option<Instant>,
    has_told_saving_failed: bool,
    has_told_unreadable: bool,

    vault: Vault,
    deleted: Option<DeletedAccounts>,
    copied_password: Option<CopiedPassword>,
    lock: LockScreen,

    /// When the user last did something in one of the windows or with the tray icon.
    last_activity: Instant,

    /// Whether the window is on the desktop, and not minimized or in the tray.
    is_on_screen: bool,

    art: Art,
    banners: Banners,
    client_search: ClientSearch,
    logins: Logins,
    login_card: LoginCard,
    library: LibraryScreen,
    settings_screen: SettingsScreen,
    account_search: AccountSearch,
    ranks: Ranks,
    updates: Updates,
    tray: TrayState,
    commands: Commands,
    shows_settings: bool,

    /// Whether Pulsar starts with the system, where it can.
    starts_with_system: Option<bool>,

    /// The graphics API that draws the window, and the one that was asked for.
    graphics: GraphicsApi,
    wanted_graphics: GraphicsApi,
    is_hidden_from_capture: Option<bool>,
}

impl Pulsar {
    pub(crate) fn new(app: &mut AppContext<'_>, mut launch: Launch) -> Self {
        tracing::info!(
            version = VERSION,
            graphics = app.graphics_description(),
            "pulsar started"
        );

        let purpose = if launch.settings.master_key.is_some() {
            Purpose::Unlock
        } else {
            Purpose::NewPassword
        };

        // An earlier run may have ended while it kept the client out of sight.
        riot_client::show_forgotten_client();

        let banners = Banners::new(launch.storage.banners());
        let saved_settings = launch.settings.clone();
        let updates = Updates::start(&mut launch.settings, app.waker());

        let starts_out_of_sight = launch.is_autostart && launch.settings.start_minimized;

        let pulsar = Self {
            adds_demo_accounts: launch.adds_demo_accounts,
            log: launch.log,
            waker: app.waker(),
            saved_settings,
            graphics: app.graphics_api(),
            wanted_graphics: look::graphics_api(launch.settings.renderer),
            settings: launch.settings,
            save_due: None,
            has_told_saving_failed: false,
            has_told_unreadable: false,
            vault: Vault::default(),
            deleted: None,
            copied_password: None,
            lock: LockScreen::new(purpose),
            last_activity: Instant::now(),
            is_on_screen: false,
            art: art::load(app.waker(), &launch.storage),
            ranks: Ranks::new(launch.storage.profile_pictures(), app.waker()),
            banners,
            storage: launch.storage,
            client_search: ClientSearch::default(),
            logins: Logins::default(),
            login_card: LoginCard::default(),
            library: LibraryScreen::default(),
            settings_screen: SettingsScreen::default(),
            account_search: AccountSearch::default(),
            updates,
            tray: TrayState::default(),
            commands: Commands::default(),
            shows_settings: false,
            starts_with_system: None,
            is_hidden_from_capture: None,
        };

        app.tray().show(pulsar.tray_icon());
        if starts_out_of_sight {
            pulsar.leave_screen(app);
        }

        pulsar
    }

    // ---- What is on screen --------------------------------------------------------------------

    fn show(&mut self, ui: &mut Ui<'_>) {
        let window = ui.max_rect();
        let native_buttons = ui.ctx().window().native_buttons;
        let top_margin = if native_buttons {
            NATIVE_TITLE_BAR
        } else {
            0.0
        };

        // Everything after this lies on top of it and keeps its clicks.
        let title_bar = window.with_size(window.w, TITLE_BAR.max(top_margin));
        ui.window_drag_area(title_bar);

        self.lock.animate(ui);
        let covered = self.lock.cover();
        let settings_id = ui.make_id("settings_page");
        let settings_shown = ui.ctx_mut().animate_bool(settings_id, self.shows_settings);
        let library_shown = (1.0 - settings_shown) * (1.0 - covered);
        let (library_page, settings_page) = one_after_the_other(settings_shown);

        let view = library_view(
            &self.vault,
            &self.settings,
            &self.art,
            &self.banners,
            &self.ranks,
        );

        if library_shown > 0.0 {
            let mut backdrop = ui.child(window, Layout::top_down());
            backdrop.multiply_opacity(library_shown);
            self.library.show_banner(&mut backdrop, &view, window);
        }

        let page_top = title_bar.bottom();
        if covered < 1.0 {
            let rail = RailView {
                games: &self.settings.ordered_games(),
                selected: self.settings.game(),
                art: &self.art,
                top_margin,
                games_top: page_top + library::toolbar_top(ui),
                library_shown,
                settings_shown,
                update_summary: update_screen::summary(self.updates.updater.stage()),
            };

            // It slides out of the window as the lock screen comes in.
            let strip = window
                .with_size(rail::WIDTH, window.h)
                .translate(Vec2::new(-rail::WIDTH * covered, 0.0));

            let mut side = ui.child(strip, Layout::top_down());
            side.set_inert(covered > 0.0);
            rail.show(&mut side, &mut self.commands);
        }

        // It lies over the page, but comes first so it gets the keys before the page does.
        if !self.lock.is_active() {
            let mut area = window;
            area.split_top(title_bar.h);
            self.account_search
                .show(ui, &view, area, window, &mut self.commands);
        }

        if library_shown > 0.0 {
            let mut page = window;
            page.split_left(rail::WIDTH);
            page.split_top(title_bar.h);

            let mut page = ui.child(page, Layout::top_down());
            page.multiply_opacity(library_page * (1.0 - covered));
            page.set_inert(library_shown < 1.0);

            let look = self.settings.banner_look(view.game);
            let glass = look::library_glass(page.style().glass, look);
            page.with_glass(glass, |page| {
                self.library.show(page, &view, window, &mut self.commands);
            });
        }

        let mut edited_settings = None;
        if settings_shown > 0.0 && covered < 1.0 {
            let mut page = window;
            page.split_left(rail::WIDTH);
            page.split_top(title_bar.h);

            let mut page = ui.child(page, Layout::top_down());
            page.multiply_opacity(settings_page * (1.0 - covered));
            page.set_inert(!self.shows_settings || self.lock.is_active());

            // The page edits a copy, since its samples still show the settings of this frame.
            let mut settings = self.settings.clone();
            let settings_view = SettingsView {
                library: view,
                graphics: self.graphics,
                wanted_graphics: self.wanted_graphics,
                starts_with_system: self.starts_with_system,
            };

            self.settings_screen
                .show(&mut page, &settings_view, &mut settings, &mut self.commands);

            edited_settings = Some(settings);
        }

        // The login goes on behind the lock screen, but nobody gets to see whose it is.
        let login = self
            .logins
            .view(self.settings.launch_game)
            .filter(|_| !self.lock.is_active());

        self.login_card.show(ui, &view, login, &mut self.commands);

        if let Some(settings) = edited_settings {
            self.settings = settings;
        }

        self.show_lock_screen(ui, title_bar.h);
        self.show_update_status(ui, top_margin);
        show_window_buttons(ui, title_bar);
    }

    /// Shows the update status beside the button of the app menu, and the window about it.
    fn show_update_status(&mut self, ui: &mut Ui<'_>, top_margin: f32) {
        const GAP: f32 = 2.0;
        const TOP: f32 = 10.0;

        let mut place = ui.max_rect();
        place.split_left(rail::WIDTH + GAP);
        place.split_top(top_margin + TOP);

        let Updates {
            updater, status, ..
        } = &mut self.updates;

        // An update in progress keeps new logins from starting, so it never has to step aside.
        status.hold(self.logins.is_running() && !status.blocks_app(updater.stage()));
        status.show(ui, place, updater, &self.art, &mut self.commands);
    }

    fn show_lock_screen(&mut self, ui: &mut Ui<'_>, top: f32) {
        let mut area = ui.max_rect();
        area.split_top(top);

        let is_busy = self.vault.deriving.is_some();
        let mut screen = ui.child(area, Layout::top_down());
        let logo = self.art.get(&Picture::Logo);
        let request = self.lock.show(&mut screen, logo, is_busy);

        match request {
            Some(LockRequest::Unlock(password)) => self.unlock(password),
            Some(LockRequest::SetPassword(password)) => self.set_password(password),
            Some(LockRequest::DeleteVault) => self.delete_vault(),
            None => {}
        }
    }

    fn take_shortcuts(&mut self, ui: &mut Ui<'_>) {
        if self.lock.is_active() || self.updates.status.is_open() {
            return;
        }

        if ui.input_mut().consume_shortcut(Key::Letter('l')) {
            self.commands.push(Command::Lock);
        }

        // The login card covers everything else.
        if self.logins.is_card_open() {
            return;
        }

        if ui.input_mut().consume_shortcut(Key::Comma) {
            self.commands.push(if self.shows_settings {
                Command::CloseSettings
            } else {
                Command::OpenSettings
            });
        }

        let is_on_library = !self.shows_settings && self.library.is_free();
        if is_on_library && ui.input_mut().consume_shortcut(Key::Letter('f')) {
            self.commands.push(Command::ToggleSearch);
        }

        let is_free = ui.ctx().focused().is_none()
            && !ui.ctx().any_popup_open()
            && !ui.ctx().is_dialog_open();

        if is_free && is_on_library {
            if ui.input_mut().consume_key(Key::Up) {
                self.select_neighbour(-1);
            } else if ui.input_mut().consume_key(Key::Down) {
                self.select_neighbour(1);
            }
        }
    }

    fn select_neighbour(&mut self, offset: isize) {
        let games = self.settings.ordered_games();
        let selected = self.settings.game();

        let neighbour = games
            .iter()
            .position(|&game| game == selected)
            .and_then(|position| position.checked_add_signed(offset))
            .and_then(|position| games.get(position));

        if let Some(&game) = neighbour {
            self.commands.push(Command::SelectGame(game));
        }
    }

    // ---- Commands -----------------------------------------------------------------------------

    fn run_commands(&mut self, ctx: &mut Context, app: &mut AppContext<'_>) {
        for command in self.commands.take() {
            self.run(ctx, app, command);
            ctx.request_repaint();
        }
    }

    fn run(&mut self, ctx: &mut Context, app: &mut AppContext<'_>, command: Command) {
        match command {
            Command::SelectGame(game) => {
                self.settings.selected_game = game.index();
                self.shows_settings = false;
            }
            Command::ReorderGames(order) => self.settings.set_game_order(&order),

            // The tray could still ask for it, so the window says why nothing happens.
            Command::LogIn { .. } if self.is_updating() => app.show_window(),
            Command::LogIn { account, game } => self.log_in(ctx, Target { account, game }),
            Command::RetryLogin => self.retry_login(ctx),
            Command::LeaveLogin => self.logins.leave(),
            Command::OpenPermissionSettings => riot_client::open_permission_settings(),
            Command::CopyUsername(account) => self.copy_username(ctx, account),
            Command::CopyPassword(account) => self.copy_password(ctx, account),
            Command::OpenProfile {
                account,
                game,
                site,
            } => self.open_profile(ctx, account, game, site),
            Command::ToggleSearch => {
                ctx.close_popup();
                if self.account_search.is_open() {
                    self.account_search.close();
                } else {
                    self.account_search.open();
                }
            }
            Command::EditAccount(account) => {
                self.library.edit_account(&self.vault.library, account);
            }
            Command::SaveAccount(account, place) => self.save_account(ctx, *account, place),
            Command::DeleteAccounts(accounts) => self.delete_accounts(ctx, &accounts),
            Command::ReorderAccounts(order) => self.reorder_accounts(&order),

            Command::SetSort(sort) => self.settings.account_sort = sort,
            Command::SetArrangement(arrangement) => self.settings.arrangement = arrangement,
            Command::RefreshRanks(game) => self.refresh_ranks(game),

            Command::MoveBanner(game, position) => self.settings.move_banner(game, position),
            Command::ChooseBanner(game) => self.banners.choose(game),
            Command::RemoveBanner(game) => self.remove_banner(ctx, game),

            Command::OpenSettings => {
                ctx.close_popup();
                self.account_search.close();
                self.settings_screen.open();

                // The setup window and Windows' own settings can change it as well.
                self.starts_with_system = setup::starts_with_system();
                self.shows_settings = true;
            }
            Command::CloseSettings => {
                ctx.close_popup();
                ctx.clear_focus();
                self.shows_settings = false;
            }
            Command::LocateRiotClient => self.client_search.ask(),
            Command::ChangePassword => self.ask_for_new_password(ctx),

            Command::CheckForUpdates => self.check_for_updates(ctx),
            Command::InstallUpdate => self.updates.updater.install(),
            Command::CancelUpdate => self.updates.updater.cancel(),
            Command::OpenReleases => self.open_releases(ctx),
            Command::OpenDataFolder => self.open_data_folder(ctx),
            Command::Lock => self.lock_vault(ctx),

            Command::OpenPulsar => app.show_window(),
            Command::ShowUpdate => {
                app.show_window();
                self.updates.status.open(ctx);
            }
            Command::OpenSetup => {
                ctx.close_popup();
                if let Err(error) = setup::open() {
                    tracing::warn!(%error, "could not open the setup");
                    ctx.toast(Toast::new("The setup could not be opened."));
                }
            }
            Command::StartWithSystem(is_wanted) => self.start_with_system(ctx, is_wanted),
            Command::Quit => app.exit(),
        }
    }

    fn start_with_system(&mut self, ctx: &mut Context, is_wanted: bool) {
        if let Err(error) = setup::set_starts_with_system(is_wanted) {
            let error: &(dyn std::error::Error + 'static) = error.as_ref();
            tracing::warn!(error, "could not change what starts with the system");
            ctx.toast(Toast::new("That could not be changed."));
        }

        self.starts_with_system = setup::starts_with_system();
    }

    fn open_data_folder(&self, ctx: &mut Context) {
        if let Err(error) = open::that_detached(self.storage.folder()) {
            tracing::warn!(%error, "could not open the data folder");
            ctx.toast(Toast::new("The data folder could not be opened."));
        }
    }

    // ---- The window ---------------------------------------------------------------------------

    fn follow_window(&mut self, app: &AppContext<'_>) {
        let window = app.window();
        self.is_on_screen = window.is_on_screen();

        let is_resting = self.is_on_screen && !window.is_maximized();
        let size = window.size();

        if is_resting && size.x >= 1.0 && size.y >= 1.0 {
            self.settings.window_width = size.x.round() as u32;
            self.settings.window_height = size.y.round() as u32;
        }

        if is_resting && let Some(place) = window.position() {
            self.settings.window_position = Some((place.x, place.y));
        }

        let hide = self.settings.hide_from_capture;
        if self.is_hidden_from_capture.replace(hide) != Some(hide) {
            window.set_hidden_from_capture(hide);
        }
    }

    /// Leaves only the icon in the tray, if the user wants that and there is an icon to come back
    /// from, and minimizes the window otherwise.
    fn leave_screen(&self, app: &mut AppContext<'_>) {
        if self.stays_in_tray(app) {
            app.hide_window();
        } else {
            app.minimize_window();
        }
    }

    fn stays_in_tray(&self, app: &mut AppContext<'_>) -> bool {
        self.settings.close_to_tray && app.tray().is_visible()
    }
}

impl App for Pulsar {
    /// Goes on with everything that does not depend on the window, which may be in the tray.
    fn update(&mut self, ctx: &mut Context, app: &mut AppContext<'_>) {
        look::apply(&self.settings, ctx);
        self.log.set_enabled(self.settings.diagnostic_log);
        self.art.update(ctx, app);

        self.follow_window(app);

        self.finish_deriving(ctx);
        self.take_chosen_banner(ctx, app);
        self.take_chosen_client(ctx, app);
        self.undo_delete_on_click(ctx);
        self.clear_copied_password(ctx);
        self.follow_updates(ctx, app);
        self.follow_ranks(ctx);
        self.follow_logins();
        self.run_commands(ctx, app);

        self.lock_when_idle(ctx);
        self.wipe_when_covered();
        self.follow_tray(app);
        self.tell_when_unreadable(ctx);
        self.announce_new_version(ctx);
        self.save_when_due(ctx);
    }

    fn ui(&mut self, ui: &mut Ui<'_>, app: &mut AppContext<'_>) {
        self.note_activity(ui);
        self.take_shortcuts(ui);
        ui.opening(|ui| self.show(ui));
        self.run_commands(ui.ctx_mut(), app);
    }

    fn flyout_ui(&mut self, name: &'static str, ui: &mut Ui<'_>, app: &mut AppContext<'_>) {
        self.note_activity(ui);
        self.show_flyout(name, ui, app);
    }

    fn on_flyout_closed(
        &mut self,
        name: &'static str,
        _ctx: &mut Context,
        _app: &mut AppContext<'_>,
    ) {
        self.forget_flyout(name);
    }

    fn on_tray(&mut self, event: TrayEvent, _ctx: &mut Context, app: &mut AppContext<'_>) {
        self.last_activity = Instant::now();
        self.answer_tray(event, app);
    }

    /// Closing the window may only put Pulsar in the tray.
    fn on_close_requested(&mut self, _ctx: &mut Context, app: &mut AppContext<'_>) -> bool {
        if self.stays_in_tray(app) {
            app.hide_window();
            return false;
        }

        true
    }

    fn on_ending(&mut self, ctx: &mut Context, app: &mut AppContext<'_>) {
        self.follow_window(app);
        self.forget_copied_password(ctx);
        self.save_accounts();
        self.save_settings();
    }

    fn on_graphics_restored(&mut self, _app: &mut AppContext<'_>) {
        self.art.reload();
    }
}

/// How visible the library and the settings are, `progress` of the way from the first to the second.
/// One is gone before the other comes. Two pages of text on top of each other look like one that
/// jumps up and down.
fn one_after_the_other(progress: f32) -> (f32, f32) {
    let library = 1.0 - progress * 2.0;
    let settings = progress * 2.0 - 1.0;

    (library.max(0.0), settings.max(0.0))
}

/// The window's own buttons, above everything that opens in the window.
fn show_window_buttons(ui: &mut Ui<'_>, title_bar: Rect) {
    let id = ui.make_id("window_buttons");

    ui.on_layer(Layer::Foreground, id, title_bar, |ui| {
        ui.with_layout(Layout::right_to_left().with_spacing(0.0), |ui| {
            ui.add(WindowControls::default());
        });
    });
}

/// What the screens get to see of the accounts. It takes the parts of the app one by one, so the
/// screens themselves can still be changed.
fn library_view<'a>(
    vault: &'a Vault,
    settings: &'a Settings,
    art: &'a Art,
    banners: &Banners,
    ranks: &Ranks,
) -> LibraryView<'a> {
    LibraryView {
        library: &vault.library,
        settings,
        art,
        game: settings.game(),
        custom_banners: banners.games(),
        is_refreshing: ranks.is_busy(),
        now: unix_now(),
    }
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs().cast_signed())
}
