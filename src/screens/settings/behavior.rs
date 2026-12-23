//! The options about what Pulsar does.

use pgui::GraphicsApi;
use pgui::prelude::*;

use super::Options;
use crate::art::Picture;
use crate::command::{Command, Commands};
use crate::look;
use crate::screens::library;
use crate::settings::{self, RankBorder, RankEmblem, Settings};

const TOOL_HEIGHT: f32 = 30.0;

/// The times the vault can lock after, in minutes. 0 is never.
const AUTO_LOCK: [(u32, &str); 8] = [
    (1, "1 minute"),
    (2, "2 minutes"),
    (5, "5 minutes"),
    (10, "10 minutes"),
    (15, "15 minutes"),
    (30, "30 minutes"),
    (60, "1 hour"),
    (NEVER, "Never"),
];

const NEVER: u32 = 0;

impl Options<'_, '_> {
    // ---- Accounts -----------------------------------------------------------------------------

    pub(super) fn show_accounts(&mut self, page: &mut OptionsUi<'_>) {
        page.group("Ranks");
        let ranks = OptionRow::new("Ranks and icons")
            .description("Looks up each Riot ID on OP.GG for its icon, level and rank.")
            .keywords("opgg op.gg profile icon level rank tier lp lookup online stats");

        page.toggle(
            ranks,
            &mut self.settings.look_up_ranks,
            self.defaults.look_up_ranks,
        );

        self.show_rank_looks(page);

        page.group("Adding accounts");
        let riot_id = OptionRow::new("Ask for a Riot ID")
            .description("New accounts start with the Riot ID and region fields.")
            .keywords("riot id name tag region new add account form");

        page.toggle(
            riot_id,
            &mut self.settings.ask_for_riot_id,
            self.defaults.ask_for_riot_id,
        );
    }

    fn show_rank_looks(&mut self, page: &mut OptionsUi<'_>) {
        let view = &self.view.library;
        let (settings, defaults) = (&mut *self.settings, &self.defaults);
        let tile_size = Vec2::new(150.0, 118.0);

        let emblem = OptionRow::new("Rank emblem")
            .description("The art beside each rank.")
            .keywords("emblem helmet classic crest icon tier badge art style")
            .shown(settings.look_up_ranks);

        page.gallery(
            emblem,
            &mut settings.rank_emblem,
            defaults.rank_emblem,
            |picked| {
                let tile = |emblem: RankEmblem, size| {
                    let note = match emblem {
                        RankEmblem::Classic => "Full emblems",
                        RankEmblem::Helmet => "Helmet crests",
                    };

                    SelectableTile::new(emblem.label(), size, move |ui| {
                        library::show_emblem_sample(ui, view, emblem);
                    })
                    .note(note)
                };

                Gallery::new("emblem", picked, RankEmblem::ALL, tile).tile_size(tile_size)
            },
        );

        let border = OptionRow::new("Rank border")
            .description("Frames each profile icon with its rank.")
            .keywords("wings frame border avatar profile icon tier decoration")
            .shown(settings.look_up_ranks);

        let account = self.samples.ranked(view.library);
        page.gallery(
            border,
            &mut settings.rank_border,
            defaults.rank_border,
            |picked| {
                let tile = move |border: RankBorder, size| {
                    let note = match border {
                        RankBorder::Wings => "Tier wings",
                        RankBorder::Off => "Plain icon",
                    };

                    SelectableTile::new(border.label(), size, move |ui| {
                        library::show_border_sample(ui, view, border, account);
                    })
                    .note(note)
                };

                Gallery::new("border", picked, RankBorder::ALL, tile).tile_size(tile_size)
            },
        );

        let levels = OptionRow::new("Show levels")
            .description("The account level on profile icons and unranked accounts.")
            .keywords("level number badge profile icon hide avatar")
            .shown(settings.look_up_ranks);

        page.toggle(levels, &mut settings.show_levels, defaults.show_levels);
    }

    // ---- Login --------------------------------------------------------------------------------

    pub(super) fn show_login(&mut self, page: &mut OptionsUi<'_>) {
        let (settings, defaults) = (&mut *self.settings, &self.defaults);

        page.group("Logging in");
        let launch = OptionRow::new("Launch game after login")
            .description("Presses Play once you're signed in.")
            .keywords("auto play autoplay start game launch automatically play button");

        page.toggle(launch, &mut settings.launch_game, defaults.launch_game);

        let hide = OptionRow::new("Hide Riot Client during login")
            .description("Signs in out of sight. Shows the client if it needs you.")
            .keywords("invisible background stealth focus steal hidden window minimized quiet");

        page.toggle(
            hide,
            &mut settings.hide_riot_client,
            defaults.hide_riot_client,
        );

        let live_view = OptionRow::new("Live view of hidden client")
            .description("Mirrors the hidden Riot Client in a corner while logging in.")
            .keywords("debug preview mirror watch see hidden riot client login window")
            .detail()
            .shown(settings.hide_riot_client);

        page.toggle(live_view, &mut settings.live_view, defaults.live_view);

        page.group("Riot Client");
        self.show_client_location(page);
    }

    fn show_client_location(&mut self, page: &mut OptionsUi<'_>) {
        const GAP: f32 = 10.0;

        let row = OptionRow::new("Location")
            .description("Found automatically when you log in.")
            .keywords(
                "riot client path folder install exe riotclientservices browse locate find \
                 launcher",
            )
            .block(TOOL_HEIGHT);

        let commands = &mut *self.commands;

        page.setting(
            row,
            &mut self.settings.riot_client_path,
            &self.defaults.riot_client_path,
            |space, path| {
                space.block(|ui| {
                    ui.with_layout(Layout::right_to_left().with_spacing(GAP), |ui| {
                        let browse = Button::tool(Icon::Folder, "Browse").height(TOOL_HEIGHT);
                        if ui.add(browse).clicked() {
                            commands.push(Command::LocateRiotClient);
                        }

                        let shown = if path.is_empty() {
                            "Not found yet"
                        } else {
                            path.as_str()
                        };

                        let label = Label::new(shown).style(TextStyle::Secondary).faint();
                        ui.add(label.cut_start().width(ui.available_width()));
                    });
                });
            },
        );
    }

    // ---- App ----------------------------------------------------------------------------------

    pub(super) fn show_app(&mut self, page: &mut OptionsUi<'_>) {
        let note = self.renderer_note();
        let (settings, defaults) = (&mut *self.settings, &self.defaults);

        page.group("Startup and closing");
        if let Some(is_on) = self.view.starts_with_system {
            show_startup(page, settings, defaults, is_on, self.commands);
        }

        let closing = OptionRow::new("When closing")
            .keywords("close tray minimize quit exit background system hide");

        page.choice(
            closing,
            &mut settings.close_to_tray,
            defaults.close_to_tray,
            [(true, "Keep in tray"), (false, "Quit")],
        );

        let notifications = OptionRow::new("Notifications")
            .description("Small confirmations in the corner, like Copied.")
            .keywords("toast popup alert confirmation messages");

        page.toggle(
            notifications,
            &mut settings.notifications,
            defaults.notifications,
        );

        page.group("Graphics");
        let renderer = OptionRow::new("Renderer")
            .description(note)
            .keywords("graphics gpu direct3d directx metal opengl driver");

        let choices = settings::GraphicsApi::ALL
            .iter()
            .map(|&api| (api, look::graphics_api(api).name()));

        page.choice(renderer, &mut settings.renderer, defaults.renderer, choices);
    }

    /// Says what it takes to get the chosen renderer, or that it did not work out.
    fn renderer_note(&self) -> String {
        let running = self.view.graphics;
        let wanted = self.view.wanted_graphics;
        let chosen = look::graphics_api(self.settings.renderer);

        renderer_note(running, wanted, chosen)
    }

    // ---- Privacy and security -----------------------------------------------------------------

    pub(super) fn show_security(&mut self, page: &mut OptionsUi<'_>) {
        page.group("Vault");
        show_auto_lock(page, self.settings, &self.defaults);

        let password = OptionRow::new("Master password")
            .description("Encrypts saved passwords.")
            .keywords("change reset vault encryption");

        if page.button(password, "Change password", Icon::Key) {
            self.commands.push(Command::ChangePassword);
        }

        let (settings, defaults) = (&mut *self.settings, &self.defaults);

        page.group("Protection");
        let hide = OptionRow::new("Hide from screen capture")
            .description("Hide Pulsar from screenshares, recordings and screenshots.")
            .keywords("stream record share obs discord privacy");

        page.toggle(
            hide,
            &mut settings.hide_from_capture,
            defaults.hide_from_capture,
        );

        let block = OptionRow::new("Block overlay injection")
            .description("Block overlays and keyloggers. Restart to apply.")
            .keywords("inject dll keylogger");

        page.toggle(
            block,
            &mut settings.block_overlay_injection,
            defaults.block_overlay_injection,
        );
    }

    // ---- Diagnostics --------------------------------------------------------------------------

    pub(super) fn show_diagnostics(&mut self, page: &mut OptionsUi<'_>) {
        const VERSION: &str = concat!("Pulsar ", env!("CARGO_PKG_VERSION"));

        page.group("Troubleshooting");
        self.show_diagnostic_log(page);

        page.group("About");
        let about = OptionRow::new(VERSION)
            .description("Check for updates to see if a newer version is out.")
            .keywords("about version update updates release")
            .logo(self.view.library.art.get(&Picture::AppMark));

        if page.button(about, "Check for updates", Icon::Update) {
            self.commands.push(Command::CheckForUpdates);
        }
    }

    fn show_diagnostic_log(&mut self, page: &mut OptionsUi<'_>) {
        const GAP: f32 = 8.0;
        const TOGGLE_WIDTH: f32 = 36.0;

        let folder = Button::tool(Icon::FolderOpen, "Open folder").height(TOOL_HEIGHT);
        let width = folder.natural_width(page.ui()) + GAP + TOGGLE_WIDTH;

        let row = OptionRow::new("Diagnostic log")
            .description("Writes what Pulsar does to its logs folder, for bug reports.")
            .keywords("debug logging log file trace troubleshoot report bug folder")
            .control(Vec2::new(width, TOOL_HEIGHT));

        let commands = &mut *self.commands;

        page.setting(
            row,
            &mut self.settings.diagnostic_log,
            &self.defaults.diagnostic_log,
            |space, is_on| {
                space.control(|ui| {
                    ui.add(Toggle::new(is_on));

                    if ui.add(folder).clicked() {
                        commands.push(Command::OpenDataFolder);
                    }
                });
            },
        );
    }
}

/// How Pulsar starts when the user signs in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Startup {
    Off,
    Minimized,
    Open,
}

/// Lets the user choose how Pulsar starts with Windows. `is_on` says whether it does so far.
fn show_startup(
    page: &mut OptionsUi<'_>,
    settings: &mut Settings,
    defaults: &Settings,
    is_on: bool,
    commands: &mut Commands,
) {
    let chosen = match (is_on, settings.start_minimized) {
        (false, _) => Startup::Off,
        (true, true) => Startup::Minimized,
        (true, false) => Startup::Open,
    };

    let mut picked = chosen;

    let row = OptionRow::new("Start with Windows").keywords(
        "startup boot sign in login launch automatically autostart run minimized tray open hidden",
    );

    page.choice(
        row,
        &mut picked,
        Startup::Off,
        [
            (Startup::Off, "Off"),
            (Startup::Minimized, "Minimized"),
            (Startup::Open, "Open"),
        ],
    );

    if picked == chosen {
        return;
    }

    settings.start_minimized = match picked {
        Startup::Off => defaults.start_minimized,
        Startup::Minimized => true,
        Startup::Open => false,
    };

    commands.push(Command::StartWithSystem(picked != Startup::Off));
}

fn show_auto_lock(page: &mut OptionsUi<'_>, settings: &mut Settings, defaults: &Settings) {
    let row = OptionRow::new("Auto-lock")
        .description("Lock the vault after being idle.")
        .keywords("timeout idle inactive away minutes");

    let shown = closest_auto_lock(settings.auto_lock_minutes);
    let mut picked = shown;
    page.pick(row, &mut picked, defaults.auto_lock_minutes, AUTO_LOCK);

    if picked != shown {
        settings.auto_lock_minutes = picked;
    }
}

/// The choice that stands for a saved time, which may be one that is not offered.
fn closest_auto_lock(minutes: u32) -> u32 {
    if minutes == NEVER {
        return NEVER;
    }

    AUTO_LOCK
        .iter()
        .map(|&(choice, _)| choice)
        .filter(|&choice| choice != NEVER)
        .min_by_key(|choice| choice.abs_diff(minutes))
        .unwrap_or(NEVER)
}

fn renderer_note(running: GraphicsApi, wanted: GraphicsApi, chosen: GraphicsApi) -> String {
    if running != wanted && chosen == wanted {
        let (wanted, running) = (wanted.name(), running.name());
        format!("{wanted} isn't available, so Pulsar uses {running}.")
    } else if chosen != running {
        format!("Restart Pulsar to switch to {}.", chosen.name())
    } else {
        "Restart Pulsar to switch.".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_that_is_not_offered_shows_as_the_closest_one() {
        assert_eq!(closest_auto_lock(7), 5);
        assert_eq!(closest_auto_lock(50), 60);
        assert_eq!(closest_auto_lock(600), 60);
        assert_eq!(closest_auto_lock(NEVER), NEVER);
    }

    #[test]
    fn the_renderer_says_when_a_restart_is_due() {
        use GraphicsApi::{Native, OpenGl};

        assert_eq!(
            renderer_note(Native, Native, Native),
            "Restart Pulsar to switch."
        );

        assert!(renderer_note(Native, Native, OpenGl).ends_with("switch to OpenGL."));
        assert!(renderer_note(Native, OpenGl, OpenGl).starts_with("OpenGL isn't available"));
    }
}
