//! The application: what is open, what is on screen and what every command does.

mod account_commands;
mod banners;
mod client_search;
mod logins;
mod ranks;
mod saving;
mod themes;
mod tray_icon;
mod updates;
mod vault;
mod window;

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use pgui::prelude::*;
use pgui::tray::TrayEvent;
use pgui::{GraphicsApi, Waker};

use crate::VERSION;
use crate::art::{self, Art};
use crate::command::{Command, Commands};
use crate::logging::DiagnosticLog;
use crate::renderer_trial::RendererTrial;
use crate::screens::library::LibraryView;
use crate::screens::lock::{LockScreen, Purpose};
use crate::settings::Settings;
use crate::setup;
use crate::storage::{self, Storage};
use crate::style;

use self::account_commands::{CopiedPassword, DeletedAccounts};
use self::banners::Banners;
use self::client_search::ClientSearch;
use self::logins::{Logins, Target};
use self::ranks::Ranks;
use self::saving::Saving;
use self::themes::ThemeFiles;
use self::tray_icon::TrayState;
use self::updates::Updates;
use self::vault::Vault;
use self::window::Screens;

/// The state the app starts with.
pub(crate) struct Launch {
    pub(crate) adds_demo_accounts: bool,

    /// Whether the system started Pulsar, and not the user.
    pub(crate) is_autostart: bool,
    pub(crate) storage: Storage,
    pub(crate) settings: Settings,

    /// The error that kept the saved settings from loading, if `settings` are only the defaults.
    pub(crate) settings_error: Option<storage::Error>,
    pub(crate) renderer_trial: RendererTrial,
    pub(crate) log: DiagnosticLog,
}

pub(crate) struct Pulsar {
    adds_demo_accounts: bool,
    log: DiagnosticLog,
    waker: Waker,

    settings: Settings,
    saving: Saving,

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
    theme_files: ThemeFiles,
    client_search: ClientSearch,
    logins: Logins,
    screens: Screens,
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
    renderer_trial: RendererTrial,
    is_hidden_from_capture: Option<bool>,
}

impl Pulsar {
    pub(crate) fn new(app: &mut AppContext<'_>, mut launch: Launch) -> Self {
        tracing::info!(
            version = VERSION,
            graphics = app.graphics_description(),
            "pulsar started"
        );

        let purpose = match &launch.settings_error {
            Some(error) => Purpose::Rescue(vault::settings_problem(error)),
            None => vault::purpose_for(&launch.settings),
        };

        // An earlier run may have ended while it kept the client out of sight.
        riot_client::show_forgotten_client();

        let banners = Banners::new(launch.storage.banners());
        let saved_settings = launch.settings.clone();
        let updates = Updates::start(&mut launch.settings, app.waker());

        // A renderer that failed its trial is not the choice any more.
        launch.settings.renderer = launch.renderer_trial.renderer();

        let starts_out_of_sight = launch.is_autostart && launch.settings.start_minimized;

        let pulsar = Self {
            adds_demo_accounts: launch.adds_demo_accounts,
            log: launch.log,
            waker: app.waker(),
            graphics: app.graphics_api(),
            wanted_graphics: launch.settings.renderer,
            renderer_trial: launch.renderer_trial,
            settings: launch.settings,
            vault: Vault::default(),
            deleted: None,
            copied_password: None,
            lock: LockScreen::new(purpose),
            last_activity: Instant::now(),
            is_on_screen: false,
            art: art::load(app.waker(), &launch.storage),
            ranks: Ranks::new(launch.storage.profile_pictures(), app.waker()),
            banners,
            theme_files: ThemeFiles::default(),
            saving: Saving::new(launch.storage, saved_settings),
            client_search: ClientSearch::default(),
            logins: Logins::default(),
            screens: Screens::default(),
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

    // ---- Commands -------------------------------------------------------------------------------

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
                if self.screens.account_search.is_open() {
                    self.screens.account_search.close();
                } else {
                    self.screens.account_search.open();
                }
            }
            Command::EditAccount(account) => {
                self.screens
                    .library
                    .edit_account(&self.vault.accounts, account);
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
            Command::ImportTheme(place) => self.import_theme(ctx, place),
            Command::ExportTheme(theme, place) => self.export_theme(ctx, theme, place),

            Command::OpenSettings => {
                ctx.close_popup();
                self.screens.account_search.close();
                self.screens.settings.open();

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
            Command::ShowAbout => self.screens.about.open(),
            Command::ShowReleaseNotes => self.show_release_notes(ctx),
            Command::OpenPage(page) => self.open_page(ctx, page),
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
                    ctx.toast(Toast::error("The setup could not be opened"));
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
            ctx.toast(Toast::error("That could not be changed"));
        }

        self.starts_with_system = setup::starts_with_system();
    }

    fn open_data_folder(&self, ctx: &mut Context) {
        if let Err(error) = open::that_detached(self.saving.storage.folder()) {
            tracing::warn!(%error, "could not open the data folder");
            ctx.toast(Toast::error("The data folder could not be opened"));
        }
    }

    // ---- The window -----------------------------------------------------------------------------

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

    /// Hides the window if the user wants that and there is a tray icon to bring it back, and
    /// minimizes it otherwise.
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

    /// Lets the renderer prove itself while the window is on screen, and tells the user when the one
    /// they picked was given up on.
    fn follow_renderer_trial(&mut self, ctx: &mut Context) {
        const TIME_TO_READ: Duration = Duration::from_secs(10);

        if !self.is_on_screen {
            return;
        }

        if let Some(left) = self.renderer_trial.drawn(Instant::now()) {
            ctx.request_repaint_after(left);
        }

        if let Some(failed) = self.renderer_trial.take_failed() {
            let (failed, running) = (failed.name(), self.graphics.name());
            let message = format!("Pulsar didn't start with {failed}, so it uses {running} again");
            ctx.toast(Toast::error(message).lifetime(TIME_TO_READ));
        }
    }
}

impl App for Pulsar {
    /// Goes on with everything that does not depend on the window, which may be in the tray.
    fn update(&mut self, ctx: &mut Context, app: &mut AppContext<'_>) {
        style::apply(&self.settings, ctx);
        self.log.set_enabled(self.settings.diagnostic_log);
        self.art.update(ctx, app);

        self.follow_window(app);

        self.finish_deriving(ctx);
        self.take_chosen_banner(ctx, app);
        self.follow_theme_files(ctx, app);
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
        self.follow_renderer_trial(ui.ctx_mut());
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
        self.save_before_ending();
        self.renderer_trial.pass();
    }

    fn on_graphics_restored(&mut self, app: &mut AppContext<'_>) {
        self.graphics = app.graphics_api();
        self.art.reload();
    }
}

/// The screens' view of the accounts. It takes the parts of the app one by one, so the screens
/// themselves can still be changed.
fn library_view<'a>(
    vault: &'a Vault,
    settings: &'a Settings,
    art: &'a Art,
    banners: &Banners,
    ranks: &Ranks,
) -> LibraryView<'a> {
    LibraryView {
        accounts: &vault.accounts,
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
