//! The window about Pulsar: its version, what is new in it and where to find it.

use pgui::GraphicsApi;
use pgui::prelude::*;

use super::dialog_head::{self, PADDING};
use crate::VERSION;
use crate::art::{Art, Picture};
use crate::command::{Command, Commands, WebPage};

/// The facts in the window.
#[derive(Debug, Clone, Copy)]
pub(crate) struct AboutView {
    pub(crate) graphics: GraphicsApi,

    /// Whether there is something to say about what is new.
    pub(crate) has_release_notes: bool,
}

/// The answer to the window.
#[derive(Debug, Clone, Copy)]
enum Choice {
    Close,
    ShowReleaseNotes,
    OpenRepository,
}

#[derive(Debug, Default)]
pub(crate) struct AboutWindow {
    is_open: bool,
}

impl AboutWindow {
    pub(crate) fn open(&mut self) {
        self.is_open = true;
    }

    pub(crate) fn close(&mut self) {
        self.is_open = false;
    }

    /// Shows the window in the middle of everything while it is open or fading out.
    pub(crate) fn show(
        &mut self,
        ui: &mut Ui<'_>,
        view: AboutView,
        art: &Art,
        commands: &mut Commands,
    ) {
        const WIDTH: f32 = 420.0;

        let dialog = Modal::new("about")
            .width(WIDTH)
            .padding(0.0)
            .spacing(0.0)
            .growing()
            .show(ui, self.is_open, |ui| show_content(ui, view, art));

        let Some(dialog) = dialog else {
            return;
        };

        match dialog.inner {
            Some(Choice::ShowReleaseNotes) => commands.push(Command::ShowReleaseNotes),
            Some(Choice::OpenRepository) => {
                commands.push(Command::OpenPage(WebPage::Repository));
            }
            Some(Choice::Close) => self.close(),
            None if dialog.close_requested => self.close(),
            None => {}
        }
    }
}

fn show_content(ui: &mut Ui<'_>, view: AboutView, art: &Art) -> Option<Choice> {
    const MARGIN: Margin = Margin {
        left: PADDING,
        right: PADDING,
        top: 18.0,
        bottom: 18.0,
    };

    dialog_head::show(ui, "Pulsar", &format!("Version {VERSION}"), false, art);
    ui.add(Separator::default().spacing(1.0));

    let wants_notes = Frame::none()
        .margin(MARGIN)
        .show(ui, |ui| show_facts(ui, view))
        .inner;

    let on_github =
        Button::primary("View on GitHub").leading(Leading::Logo(art.get(&Picture::GitHubMark)));

    let clicked = ui.dialog_buttons(PADDING, vec![Button::neutral("Close"), on_github]);

    match clicked {
        Some(0) => Some(Choice::Close),
        Some(_) => Some(Choice::OpenRepository),
        None => wants_notes.then_some(Choice::ShowReleaseNotes),
    }
}

/// Returns whether the user wants to see what is new.
fn show_facts(ui: &mut Ui<'_>, view: AboutView) -> bool {
    const ROW_GAP: f32 = 8.0;

    let mut wants_notes = false;
    ui.set_spacing(0.0);

    if view.has_release_notes {
        let news = FactRow::new("What's new", "Release notes").link();
        wants_notes = ui.add(news).clicked();
        ui.add_space(ROW_GAP);
    }

    ui.add(FactRow::new("Graphics", view.graphics.name()));
    wants_notes
}
