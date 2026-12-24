//! What the theme editor shows of a theme: pages of Pulsar in its colours.

use pgui::choices;
use pgui::prelude::*;

use super::{NAV_GAP, NAV_MARGIN, NAV_WIDTH, Section};
use crate::accounts::games::Game;
use crate::command::Commands;
use crate::screens::library::{LibraryScreen, LibraryView, SampleAccounts};
use crate::screens::rail::{self, RailView};

/// How far down the games of the rail start.
const RAIL_GAMES_TOP: f32 = 64.0;

choices! {
    /// The part of Pulsar in the preview.
    pub(super) enum PreviewScene {
        #[default]
        Library = "library", "Library";
        Settings = "settings", "Settings";
        Windows = "windows", "Windows";
    }
}

/// The theme in the preview, in one of its modes.
#[derive(Debug)]
pub(super) struct ShownTheme<'a> {
    pub(super) name: &'a str,
    pub(super) is_light: bool,
    pub(super) colors: Theme,
}

/// A small Pulsar made of its real pages. Nothing in it can be clicked.
#[derive(Debug, Default)]
pub(super) struct ThemePreview {
    pub(super) scene: PreviewScene,
    library: LibraryScreen,
}

impl ThemePreview {
    /// Shows the scene in the colours of `theme`, as wide as `width`.
    pub(super) fn show(
        &mut self,
        ui: &mut Ui<'_>,
        width: f32,
        theme: &ShownTheme<'_>,
        view: &LibraryView<'_>,
        samples: &mut SampleAccounts,
    ) {
        /// The size of the window that is shown smaller.
        const SIZE: Vec2 = Vec2::new(900.0, 640.0);

        let view = LibraryView {
            game: Game::League,
            library: samples.library(view.library),
            ..*view
        };

        // The colours are easier to judge without the pattern.
        let preview = Preview::new(SIZE)
            .fit_width(width)
            .on_window(1.0)
            .pattern(false)
            .theme(theme.colors);

        preview.show(ui, |ui| {
            ui.push_id(self.scene, |ui| {
                let window = ui.max_rect();
                let strip = ui.cut(Side::Left, rail::WIDTH);

                match self.scene {
                    PreviewScene::Library => self.show_library(ui, &view, window),
                    PreviewScene::Settings => show_settings(ui, theme),
                    PreviewScene::Windows => show_windows(ui),
                }

                show_rail(ui, &view, strip, self.scene);
            });
        });
    }

    fn show_library(&mut self, ui: &mut Ui<'_>, view: &LibraryView<'_>, window: Rect) {
        let mut backdrop = ui.child(window, Layout::top_down());
        self.library.show_banner(&mut backdrop, view, window);
        drop(backdrop);

        // Nobody can click anything here, so there are no commands to carry out.
        self.library
            .show(ui, view, window, &mut Commands::default());
    }
}

fn show_rail(ui: &mut Ui<'_>, view: &LibraryView<'_>, strip: Rect, scene: PreviewScene) {
    let games = view.settings.ordered_games();
    let settings_shown = if scene == PreviewScene::Settings {
        1.0
    } else {
        0.0
    };

    let rail = RailView {
        games: &games,
        selected: view.game,
        art: view.art,
        top_margin: 0.0,
        games_top: strip.y + RAIL_GAMES_TOP,
        library_shown: 1.0 - settings_shown,
        settings_shown,
        update_summary: "",
    };

    rail.show(
        &mut ui.child(strip, Layout::top_down()),
        &mut Commands::default(),
    );
}

// ---- The settings -----------------------------------------------------------------------------

fn show_settings(ui: &mut Ui<'_>, theme: &ShownTheme<'_>) {
    const TITLE_BOTTOM: f32 = 14.0;
    const SEARCH_HEIGHT: f32 = 34.0;

    let nav = Frame::none().margin(NAV_MARGIN);
    let section = Section::Appearance;

    SidePanel::left(NAV_WIDTH).frame(nav).show(ui, |ui| {
        ui.set_spacing(0.0);
        ui.display("Settings");
        ui.add_space(TITLE_BOTTOM);

        TextEdit::new(&mut String::new())
            .hint("Search settings")
            .search()
            .text_style(TextStyle::Secondary)
            .height(SEARCH_HEIGHT)
            .show(ui);

        ui.add_space(NAV_GAP);

        let mut chosen = section;
        let mut list = NavList::new("sections", &mut chosen);
        for section in Section::ALL {
            list = list.item(section, section.icon(), section.name());
        }

        ui.add(list);
    });

    OptionsPage::new("options", section).show(ui, |page| {
        page.title(section.name(), section.blurb());
        show_options(page, theme);
    });
}

/// A few options of every kind.
fn show_options(page: &mut OptionsUi<'_>, theme: &ShownTheme<'_>) {
    const STRENGTH: f32 = 0.6;

    page.group("Colors");
    let modes = [(false, "Dark"), (true, "Light")];
    let mode = OptionRow::new("Mode").description("Every theme comes in both.");
    page.choice(mode, &mut { theme.is_light }, theme.is_light, modes);

    let row = OptionRow::new("Theme").description("The colors of all of Pulsar.");
    page.pick(row, &mut 0, 0, [(0, theme.name.to_owned())]);

    let mut accent = page.ui().style().accent;
    let row = OptionRow::new("Accent").description("Buttons, switches and what is selected.");
    page.color(row, &mut accent, true);

    page.group("Glass");
    let glass = OptionRow::new("Glass").description("Lets the background shine through.");
    page.toggle(glass, &mut true, true);

    let blur = OptionRow::new("Blur").detail();
    page.slider(
        blur,
        &mut { STRENGTH },
        STRENGTH,
        0.0..=1.0,
        ValueFormat::Percent,
    );

    let animations = OptionRow::new("Animations").description("Turn them off to save power.");
    page.toggle(animations, &mut false, false);
}

// ---- The windows ------------------------------------------------------------------------------

/// A dialog, a menu and what happens to be said on the way, all at once.
fn show_windows(ui: &mut Ui<'_>) {
    const DIALOG_WIDTH: f32 = 400.0;
    const MENU_WIDTH: f32 = 250.0;
    const HEIGHT: f32 = 430.0;
    const GAP: f32 = 28.0;

    let page = ui.max_rect();
    let size = Vec2::new(DIALOG_WIDTH + GAP + MENU_WIDTH, HEIGHT);
    let mut area = page.centered(size.x, size.y);

    let dialog = area.split_left(DIALOG_WIDTH);
    area.split_left(GAP);

    show_dialog(&mut ui.child(dialog, Layout::top_down()));
    show_menu_and_messages(&mut ui.child(area, Layout::top_down()));
}

fn show_dialog(ui: &mut Ui<'_>) {
    const PADDING: f32 = 20.0;
    const GAP: f32 = 10.0;
    const FIELD_HEIGHT: f32 = 34.0;
    const FIELD_GAP: f32 = 4.0;
    const BUTTON_HEIGHT: f32 = 36.0;

    let frame = Frame::popup().margin(Margin::same(PADDING));
    frame.show(ui, |ui| {
        ui.set_spacing(GAP);
        ui.add(Label::new("Add account").style(TextStyle::TitleStrong));

        let hint = "Saved in your vault, on this computer only.";
        ui.add(Label::new(hint).style(TextStyle::Secondary).dim());

        for (label, text, is_wrong) in [
            ("Username", "starling", false),
            ("Password", "", false),
            ("Riot ID", "Starling", true),
        ] {
            ui.vertical(|ui| {
                ui.set_spacing(FIELD_GAP);
                ui.add(Label::new(label).style(TextStyle::Secondary).dim());

                TextEdit::new(&mut text.to_owned())
                    .id_salt(label)
                    .hint("Required")
                    .failed(is_wrong)
                    .height(FIELD_HEIGHT)
                    .show(ui);
            });
        }

        ui.add(Notice::alert("Add the tag as well, like Starling#EUW."));

        let buttons = vec![Button::neutral("Cancel"), Button::primary("Add account")];
        ui.button_row(BUTTON_HEIGHT, buttons);
    });
}

fn show_menu_and_messages(ui: &mut Ui<'_>) {
    const GAP: f32 = 18.0;
    const PROGRESS: f32 = 0.6;

    ui.set_spacing(GAP);

    Frame::popup().show(ui, |ui| {
        ui.set_spacing(0.0);

        ui.add(MenuItem::new("Edit").icon(Icon::Edit).shortcut("E"));
        ui.add(MenuItem::new("Copy username").icon(Icon::Copy));
        ui.add(
            MenuItem::new("Not available")
                .icon(Icon::File)
                .enabled(false),
        );

        ui.menu_separator();
        ui.add(MenuItem::new("Delete").icon(Icon::Trash).destructive());
    });

    ui.vertical(|ui| {
        ui.set_spacing(0.0);
        ui.add(TaskRow::new("Riot Client started", TaskStatus::Done).detail("2.4s"));
        ui.add(TaskRow::new("Signing in", TaskStatus::Running).detail("1s"));
        ui.add(TaskRow::new("Starting game", TaskStatus::Waiting));
    });

    ui.add(ProgressBar::new(PROGRESS));
    ui.add(Notice::success("Theme saved"));
}
