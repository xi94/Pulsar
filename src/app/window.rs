//! The contents of the window, from the banner at the back to the window's own buttons at the
//! front.

use pgui::prelude::*;

use super::updates::Updates;
use super::{Pulsar, library_view};
use crate::art::Picture;
use crate::command::{Command, Commands};
use crate::screens::about::{AboutView, AboutWindow};
use crate::screens::account_search::AccountSearch;
use crate::screens::library::{self, LibraryScreen, LibraryView};
use crate::screens::lock::LockRequest;
use crate::screens::login_card::LoginCard;
use crate::screens::rail::{self, RailView};
use crate::screens::settings::{SettingsScreen, SettingsView};
use crate::screens::update_status::UpdateSummary;
use crate::settings::{PatternPlace, Settings};
use crate::style;

/// The height of the window's buttons. Pages start below them.
const TITLE_BAR: f32 = 34.0;

/// The room that the system's own window buttons take on macOS.
const NATIVE_TITLE_BAR: f32 = 40.0;

/// The placement and visibility of everything in this frame.
struct Scene {
    window: Rect,
    title_bar: Rect,

    /// The room at the top that the system's own window buttons take.
    top_margin: f32,

    /// The transition from the library to the settings, from 0 to 1.
    settings_shown: f32,

    /// The coverage of the lock screen, from 0 to 1.
    covered: f32,
}

impl Scene {
    fn library_shown(&self) -> f32 {
        (1.0 - self.settings_shown) * (1.0 - self.covered)
    }

    /// The visibility of the pattern behind the pages that `place` asks for.
    fn pattern_shown(&self, place: PatternPlace) -> f32 {
        match place {
            PatternPlace::Everywhere => 1.0,
            PatternPlace::Library => self.library_shown(),
            PatternPlace::Settings => self.settings_shown.max(self.covered),
        }
    }

    /// The opacity of the library and of the settings. One is gone before the other comes. Two
    /// pages of text on top of each other look like one that jumps up and down.
    fn page_opacities(&self) -> (f32, f32) {
        let library = 1.0 - self.settings_shown * 2.0;
        let settings = self.settings_shown * 2.0 - 1.0;
        let uncovered = 1.0 - self.covered;

        (library.max(0.0) * uncovered, settings.max(0.0) * uncovered)
    }

    /// The space of a page, beside the rail and below the title bar.
    fn page<'a>(&self, ui: &'a mut Ui<'_>, opacity: f32) -> Ui<'a> {
        let mut area = self.window;
        area.split_left(rail::WIDTH);
        area.split_top(self.title_bar.h);

        let mut page = ui.child(area, Layout::top_down());
        page.multiply_opacity(opacity);
        page
    }
}

/// The screens that show accounts or settings, with everything about them that is not saved.
#[derive(Debug, Default)]
pub(super) struct Screens {
    pub(super) library: LibraryScreen,
    pub(super) settings: SettingsScreen,
    pub(super) account_search: AccountSearch,
    pub(super) login_card: LoginCard,
    pub(super) about: AboutWindow,
}

impl Screens {
    /// Shows the art of the game behind everything, also below the rail and the title bar.
    fn show_banner(&self, ui: &mut Ui<'_>, scene: &Scene, view: &LibraryView<'_>) {
        let shown = scene.library_shown();
        if shown <= 0.0 {
            return;
        }

        let mut backdrop = ui.child(scene.window, Layout::top_down());
        backdrop.multiply_opacity(shown);
        self.library.show_banner(&mut backdrop, view, scene.window);
    }

    fn show_library(
        &mut self,
        ui: &mut Ui<'_>,
        scene: &Scene,
        view: &LibraryView<'_>,
        commands: &mut Commands,
    ) {
        if scene.library_shown() <= 0.0 {
            return;
        }

        let (opacity, _) = scene.page_opacities();
        let mut page = scene.page(ui, opacity);
        page.set_inert(scene.library_shown() < 1.0);

        let usual = page.style().glass;
        let glass = if view.settings.shows_banner(view.game) {
            style::library_glass(usual, view.settings.banner_look(view.game))
        } else {
            usual
        };

        page.with_glass(glass, |page| {
            self.library.show(page, view, scene.window, commands);
        });
    }

    /// Shows the settings and returns them with what the user changed. The page edits a copy, since
    /// its samples still show the settings of this frame.
    fn show_settings(
        &mut self,
        ui: &mut Ui<'_>,
        scene: &Scene,
        view: &SettingsView<'_>,
        is_usable: bool,
        commands: &mut Commands,
    ) -> Option<Settings> {
        if scene.settings_shown <= 0.0 || scene.covered >= 1.0 {
            return None;
        }

        let (_, opacity) = scene.page_opacities();
        let mut page = scene.page(ui, opacity);
        page.set_inert(!is_usable);

        let mut settings = view.library.settings.clone();
        self.settings.show(&mut page, view, &mut settings, commands);

        Some(settings)
    }
}

impl Pulsar {
    /// Shows everything. What comes later lies on top, unless a comment says otherwise.
    pub(super) fn show(&mut self, ui: &mut Ui<'_>) {
        let scene = self.set_scene(ui);
        let is_locked = self.lock.is_active();
        let update = self.advance_update_status(ui);

        // Everything after this keeps its clicks.
        ui.window_drag_area(scene.title_bar);

        let view = library_view(
            &self.vault,
            &self.settings,
            &self.art,
            &self.banners,
            &self.ranks,
        );

        self.screens.show_banner(ui, &scene, &view);

        show_rail(ui, &scene, &view, update, &mut self.commands);

        // It lies over the page, but comes first so it gets the keys before the page does.
        if !is_locked {
            let mut area = scene.window;
            area.split_top(scene.title_bar.h);

            self.screens
                .account_search
                .show(ui, &view, area, scene.window, &mut self.commands);
        }

        self.screens
            .show_library(ui, &scene, &view, &mut self.commands);

        let settings_view = SettingsView {
            library: view,
            graphics: self.graphics,
            wanted_graphics: self.wanted_graphics,
            starts_with_system: self.starts_with_system,
        };

        let edited_settings = self.screens.show_settings(
            ui,
            &scene,
            &settings_view,
            self.shows_settings && !is_locked,
            &mut self.commands,
        );

        // The login goes on behind the lock screen, but nobody gets to see whose it is.
        let login = self
            .logins
            .view(self.settings.launch_game)
            .filter(|_| !is_locked);

        self.screens
            .login_card
            .show(ui, &settings_view.library, login, &mut self.commands);

        let about = AboutView {
            graphics: self.graphics,
            has_release_notes: self.updates.release_notes().is_some(),
        };

        self.screens
            .about
            .show(ui, about, &self.art, &mut self.commands);

        if let Some(settings) = edited_settings {
            self.settings = settings;
        }

        self.show_lock_screen(ui, scene.title_bar.h);
        self.updates
            .status
            .show(ui, &self.updates.updater, &self.art, &mut self.commands);

        show_window_buttons(ui, scene.title_bar);
    }

    fn set_scene(&mut self, ui: &mut Ui<'_>) -> Scene {
        let window = ui.max_rect();
        let top_margin = if ui.ctx().window().native_buttons {
            NATIVE_TITLE_BAR
        } else {
            0.0
        };

        self.lock.animate(ui);
        let settings_id = ui.make_id("settings_page");

        let scene = Scene {
            window,
            title_bar: window.with_size(window.w, TITLE_BAR.max(top_margin)),
            top_margin,
            settings_shown: ui.ctx_mut().animate_bool(settings_id, self.shows_settings),
            covered: self.lock.cover(),
        };

        let pattern_shown = scene.pattern_shown(self.settings.pattern_place);
        let backdrop = &mut ui.ctx_mut().style_mut().backdrop;

        // The background is already drawn when the page is known, so it follows a frame later.
        if backdrop.shown != pattern_shown {
            backdrop.shown = pattern_shown;
            ui.ctx().request_repaint();
        }

        scene
    }

    /// Moves the update status on, and returns what the app menu and its button say about it.
    fn advance_update_status(&mut self, ui: &mut Ui<'_>) -> UpdateSummary {
        let Updates {
            updater, status, ..
        } = &mut self.updates;

        let stage = updater.stage();

        // An update in progress keeps new logins from starting, so it never has to step aside.
        status.hold(self.logins.is_running() && !status.blocks_app(stage));
        status.advance(ui.ctx_mut(), stage);
        status.summary(stage)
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
            Some(LockRequest::TryAgain) => self.load_settings_again(),
            Some(LockRequest::StartFresh) => self.start_fresh(),
            Some(LockRequest::OpenDataFolder) => self.commands.push(Command::OpenDataFolder),
            None => {}
        }
    }

    // ---- Shortcuts ------------------------------------------------------------------------------

    pub(super) fn take_shortcuts(&mut self, ui: &mut Ui<'_>) {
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

        let is_on_library = !self.shows_settings && self.screens.library.is_free();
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
}

/// Shows the games along the left edge. They slide out of the window as the lock screen comes in.
fn show_rail(
    ui: &mut Ui<'_>,
    scene: &Scene,
    view: &LibraryView<'_>,
    update: UpdateSummary,
    commands: &mut Commands,
) {
    if scene.covered >= 1.0 {
        return;
    }

    let rail = RailView {
        games: &view.settings.ordered_games(),
        selected: view.game,
        art: view.art,
        top_margin: scene.top_margin,
        games_top: scene.title_bar.bottom() + library::toolbar_top(ui),
        library_shown: scene.library_shown(),
        settings_shown: scene.settings_shown,
        update,
    };

    let strip = scene
        .window
        .with_size(rail::WIDTH, scene.window.h)
        .translate(Vec2::new(-rail::WIDTH * scene.covered, 0.0));

    let mut side = ui.child(strip, Layout::top_down());
    side.set_inert(scene.covered > 0.0);
    rail.show(&mut side, commands);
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
