//! The rail of games along the left edge, with the app menu above it and the settings below.

use pgui::prelude::*;

use crate::VERSION;
use crate::accounts::games::Game;
use crate::art::{Art, Picture};
use crate::command::{Command, Commands};
use crate::setup;

/// How wide the rail is.
pub(crate) const WIDTH: f32 = 60.0;

const MENU_TOP: f32 = 5.0;
const TILE: f32 = 40.0;
const BOTTOM_PADDING: f32 = 12.0;

/// What the rail shows.
pub(crate) struct RailView<'a> {
    pub(crate) games: &'a [Game],
    pub(crate) selected: Game,
    pub(crate) art: &'a Art,

    /// The room the window's own buttons need above the rail.
    pub(crate) top_margin: f32,

    /// How far down the first game is, so that it lines up with the page.
    pub(crate) games_top: f32,

    /// How much of the library and of the settings is on screen, from 0 to 1.
    pub(crate) library_shown: f32,
    pub(crate) settings_shown: f32,

    /// What there is to say about updates, or nothing.
    pub(crate) update_summary: &'a str,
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
        const MENU_WIDTH: f32 = 236.0;

        /// From the tile to a little way past the rail.
        const MENU_GAP: f32 = 16.0;

        let button = ui.add(RailButton::mark(self.art.get(&Picture::AppMark), "Menu"));
        let menu = button.id.with("menu");
        if button.clicked() {
            ui.ctx_mut().toggle_popup(menu);
        }

        let popup = Popup::beside(menu, button.rect)
            .min_width(MENU_WIDTH)
            .gap(MENU_GAP);

        popup.show(ui, |ui| {
            let check = MenuItem::new("Check for updates").icon(Icon::Update);
            if ui.add(check).clicked() {
                commands.push(Command::CheckForUpdates);
            }

            ui.menu_separator();
            let open_folder = MenuItem::new("Open data folder").icon(Icon::FolderOpen);
            if ui.add(open_folder).clicked() {
                commands.push(Command::OpenDataFolder);
            }

            ui.menu_separator();
            let lock = MenuItem::new("Lock now")
                .icon(Icon::Lock)
                .shortcut(pgui::shortcut_label("L"));

            if ui.add(lock).clicked() {
                commands.push(Command::Lock);
            }

            if setup::IS_SUPPORTED {
                ui.menu_separator();
                let setup = MenuItem::new("Setup").logo(self.art.get(&Picture::AppMark));
                if ui.add(setup).clicked() {
                    commands.push(Command::OpenSetup);
                }
            }

            ui.menu_footer(&format!("Pulsar {VERSION}"), self.update_summary);
        });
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
