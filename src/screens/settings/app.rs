//! The section about Pulsar itself: startup, closing, the renderer, the log and updates.

use pgui::GraphicsApi;
use pgui::prelude::*;

use super::{Options, TOOL_HEIGHT};
use crate::art::Picture;
use crate::command::{Command, Commands};
use crate::settings::Settings;

impl Options<'_, '_> {
    pub(super) fn show_app(&mut self, page: &mut OptionsUi<'_>) {
        self.show_startup_and_closing(page);
        self.show_graphics(page);
        self.show_diagnostic_log(page);
        self.show_about(page);
    }

    fn show_startup_and_closing(&mut self, page: &mut OptionsUi<'_>) {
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
    }

    fn show_graphics(&mut self, page: &mut OptionsUi<'_>) {
        let (settings, defaults) = (&mut *self.settings, &self.defaults);
        let (running, wanted) = (self.view.graphics, self.view.wanted_graphics);
        let note = renderer_note(running, wanted, settings.renderer);

        page.group("Graphics");
        let renderer = OptionRow::new("Renderer")
            .description(note)
            .keywords("graphics gpu direct3d directx metal opengl driver");

        page.choice(
            renderer,
            &mut settings.renderer,
            defaults.renderer,
            GraphicsApi::labelled(),
        );
    }

    fn show_diagnostic_log(&mut self, page: &mut OptionsUi<'_>) {
        const GAP: f32 = 8.0;
        const TOGGLE_WIDTH: f32 = 36.0;

        page.group("Troubleshooting");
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

    fn show_about(&mut self, page: &mut OptionsUi<'_>) {
        const VERSION: &str = concat!("Pulsar ", env!("CARGO_PKG_VERSION"));

        page.group("About");
        let about = OptionRow::new(VERSION)
            .description("Check for updates to see if a newer version is out.")
            .keywords("about version update updates release")
            .logo(self.view.library.art.get(&Picture::AppMark));

        if page.button(about, "Check for updates", Icon::Update) {
            self.commands.push(Command::CheckForUpdates);
        }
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

/// Says what it takes to get the chosen renderer, or that it did not work out.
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
