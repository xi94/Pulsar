//! The rail of games along the left edge, with the app menu above it and the settings below.

use pgui::prelude::*;

use crate::VERSION;
use crate::accounts::games::Game;
use crate::art::{Art, Picture};
use crate::command::{Command, Commands};
use crate::screens::update_status::UpdateSummary;
use crate::setup;

/// The width of the rail.
pub(crate) const WIDTH: f32 = 60.0;

const MENU_TOP: f32 = 5.0;
const TILE: f32 = 40.0;
const BOTTOM_PADDING: f32 = 12.0;

/// The contents of the rail.
pub(crate) struct RailView<'a> {
    pub(crate) games: &'a [Game],
    pub(crate) selected: Game,
    pub(crate) art: &'a Art,

    /// The room the window's own buttons need above the rail.
    pub(crate) top_margin: f32,

    /// The top of the first game, which lines up with the page.
    pub(crate) games_top: f32,

    /// The visibility of the library and of the settings, from 0 to 1.
    pub(crate) library_shown: f32,
    pub(crate) settings_shown: f32,

    pub(crate) update: UpdateSummary,
}

impl RailView<'_> {
    /// Shows the rail in the space of `ui`.
    pub(crate) fn show(&self, ui: &mut Ui<'_>, commands: &mut Commands) {
        let strip = ui.max_rect();

        Frame::rail().show_at(ui, strip, |ui| {
            ui.set_spacing(0.0);

            ui.add_space(self.top_margin + MENU_TOP);
            self.show_menu(ui, commands);

            ui.cut(Side::Bottom, BOTTOM_PADDING);
            let settings = ui.cut(Side::Bottom, TILE);
            ui.cut(Side::Bottom, BOTTOM_PADDING);
            self.show_settings_button(ui, settings, commands);

            let games_start = self.games_top - Rail::<Game>::PADDING;
            let above_games = games_start - ui.cursor().y;
            ui.add_space(above_games);
            self.show_games(ui, commands);
        });
    }

    fn show_menu(&self, ui: &mut Ui<'_>, commands: &mut Commands) {
        const MENU_WIDTH: f32 = 256.0;

        /// From the tile to a little way past the rail.
        const MENU_GAP: f32 = 16.0;

        let mut button = RailButton::mark(self.art.get(&Picture::AppMark), "Menu");
        if let Some(sign) = self.update.sign {
            button = button.status(Some(sign)).hint(self.update.text);
        }

        let button = ui.add(button);
        let menu = button.id.with("menu");
        if button.clicked() {
            ui.ctx_mut().toggle_popup(menu);
        }

        let popup = Popup::beside(menu, button.rect)
            .min_width(MENU_WIDTH)
            .gap(MENU_GAP);

        popup.show(ui, |ui| {
            let version = format!("Version {VERSION}");
            ui.menu_header(self.art.get(&Picture::Logo), "Pulsar", &version);

            ui.menu_separator();
            let lock = MenuItem::new("Lock now")
                .icon(Icon::Lock)
                .shortcut(pgui::shortcut_label("L"));

            if ui.add(lock).clicked() {
                commands.push(Command::Lock);
            }

            ui.menu_separator();
            self.show_update_item(ui, commands);

            let open_folder = MenuItem::new("Open data folder").icon(Icon::FolderOpen);
            if ui.add(open_folder).clicked() {
                commands.push(Command::OpenDataFolder);
            }

            if setup::IS_SUPPORTED {
                let setup = MenuItem::new("Setup").logo(self.art.get(&Picture::AppMark));
                if ui.add(setup).clicked() {
                    commands.push(Command::OpenSetup);
                }
            }

            ui.menu_separator();
            let about = MenuItem::new("About Pulsar").icon(Icon::Info);
            if ui.add(about).clicked() {
                commands.push(Command::ShowAbout);
            }
        });
    }

    /// Leads to the update once there is one, and looks for one until then.
    fn show_update_item(&self, ui: &mut Ui<'_>, commands: &mut Commands) {
        let (item, command) = if self.update.has_offer {
            let item = MenuItem::new(self.update.text).icon(Icon::Download);
            (item, Command::ShowUpdate)
        } else {
            let item = MenuItem::new("Check for updates")
                .icon(Icon::Update)
                .detail(self.update.text);

            (item, Command::CheckForUpdates)
        };

        if ui.add(item).clicked() {
            commands.push(command);
        }
    }

    fn show_settings_button(&self, ui: &mut Ui<'_>, place: Rect, commands: &mut Commands) {
        const MOSTLY_SHOWN: f32 = 0.5;

        let button = RailButton::new(Icon::Settings, "Settings").chosen_by(self.settings_shown);

        if ui.put(place, button).clicked() {
            commands.push(if self.settings_shown > MOSTLY_SHOWN {
                Command::CloseSettings
            } else {
                Command::OpenSettings
            });
        }
    }

    fn show_games(&self, ui: &mut Ui<'_>, commands: &mut Commands) {
        let items = self.games.iter().map(|&game| RailItem {
            value: game,
            name: game.title(),
            picture: self.art.get(&Picture::GameIcon(game)),
        });

        let rail = Rail::new("games", items, self.selected)
            .selection_shown(self.library_shown)
            .show(ui);

        if let Some(game) = rail.clicked {
            commands.push(Command::SelectGame(game));
        }

        if let Some(order) = rail.reordered {
            commands.push(Command::ReorderGames(order));
        }
    }
}
