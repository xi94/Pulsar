//! The update status beside the menu, and the window with everything about it.

use std::io::ErrorKind;
use std::time::{Duration, Instant};

use pgui::prelude::*;
use updater::{Error, Progress, Stage, Updater};

use crate::VERSION;
use crate::art::{Art, Picture};
use crate::command::{Command, Commands};
use crate::screens::update_pace::UpdatePace;

/// The space between the edges of the window and what is in it.
const PADDING: f32 = 24.0;

/// What is new in the version that was just installed.
#[derive(Debug, Clone)]
pub(crate) struct ReleaseNotes {
    pub(crate) version: String,
    pub(crate) text: String,
}

#[derive(Debug, Default)]
pub(crate) struct UpdateStatus {
    is_open: bool,

    /// Whether the window opens as soon as no other dialog is in the way.
    wants_to_open: bool,

    /// Whether something is going on that the window must not get in the way of.
    is_held: bool,

    /// Whether the user asked for a check and has not seen its answer yet.
    awaits_answer: bool,

    /// Until when a check seems to go on. One that is answered at once would only flash up.
    checking_until: Option<Instant>,

    /// Until when an answer without an update stays up.
    lingers_until: Option<Instant>,

    /// Shown in place of the updater's stage, until the window closes.
    release_notes: Option<ReleaseNotes>,

    /// Whether the new version is in place, but did not start by itself.
    needs_restart: bool,

    /// How far the bar of an update is while one is under way.
    pace: Option<UpdatePace>,

    /// What the window showed when its update was cancelled. It fades out with that.
    cancelled_at: Option<Stage>,
}

/// What the status and the window are about.
#[derive(Debug, Clone, Copy)]
enum Subject<'a> {
    ReleaseNotes(&'a ReleaseNotes),
    Checking,
    NeedsRestart,
    Stage(&'a Stage),
}

/// Everything in the window.
#[derive(Debug, Default)]
struct Content<'a> {
    title: String,
    detail: String,
    is_busy: bool,
    progress: Option<Download>,
    message: Option<Message>,
    notes: &'a str,

    /// The main button comes last.
    buttons: Vec<(Button, Action)>,
}

#[derive(Debug)]
enum Message {
    Hint(&'static str),
    Failure(String),
}

/// How far the update is, with a text for each end of the bar.
#[derive(Debug, Default)]
struct Download {
    fraction: f32,
    caption: String,
    speed: String,
}

#[derive(Debug, Clone, PartialEq)]
enum Action {
    Close,
    Run(Command),
}

/// The updater's stage in a few words, for the app menu.
pub(crate) fn summary(stage: &Stage) -> &'static str {
    match stage {
        Stage::UpToDate => "Up to date",
        Stage::Available | Stage::ManualUpgrade | Stage::Cancelled => "Update available",
        Stage::Checking => "Checking...",
        Stage::Downloading(_) | Stage::Verifying | Stage::Installing => "Updating...",
        Stage::Installed { .. } => "Restart to update",
        Stage::Idle | Stage::CheckFailed(_) | Stage::Failed(_) => "",
    }
}

impl UpdateStatus {
    /// Shows that a check the user asked for is going on.
    pub(crate) fn begin_check(&mut self) {
        const SHORTEST_CHECK: Duration = Duration::from_millis(400);

        self.close();
        self.awaits_answer = true;
        self.checking_until = Some(Instant::now() + SHORTEST_CHECK);
        self.lingers_until = None;
    }

    /// Opens the window, once nothing else is open that has to be answered first.
    pub(crate) fn open(&mut self, ctx: &Context) {
        self.wants_to_open = true;
        ctx.request_repaint();
    }

    pub(crate) fn close(&mut self) {
        self.is_open = false;
        self.wants_to_open = false;
    }

    /// Keeps the window away while something fragile goes on, such as a login. One that is open
    /// steps aside, and comes back afterwards.
    pub(crate) fn hold(&mut self, is_held: bool) {
        self.is_held = is_held;

        if is_held && self.is_open {
            self.is_open = false;
            self.wants_to_open = true;
        }
    }

    /// Whether the window is open and keeps the rest of Pulsar from being used.
    pub(crate) fn is_open(&self) -> bool {
        self.is_open
    }

    /// Opens the window with what is new.
    pub(crate) fn show_release_notes(&mut self, ctx: &Context, notes: ReleaseNotes) {
        self.release_notes = Some(notes);
        self.open(ctx);
    }

    /// Tells the user to start the new version, since it did not start by itself.
    pub(crate) fn ask_for_restart(&mut self) {
        self.needs_restart = true;
    }

    /// Keeps up with an update that is under way. This has to go on while the window is out of sight
    /// as well, since the new version waits for it.
    pub(crate) fn follow(&mut self, ctx: &Context, stage: &Stage) {
        let now = Instant::now();
        self.pace = UpdatePace::follow(self.pace, stage, now);

        if let Some(left) = self.pace.map(|pace| pace.time_left(now))
            && !left.is_zero()
        {
            ctx.request_repaint_after(left);
        }
    }

    /// Whether the update is installed and its bar was seen filling up.
    pub(crate) fn is_ready_to_restart(&self, stage: &Stage) -> bool {
        let was_seen = |pace: UpdatePace| pace.time_left(Instant::now()).is_zero();
        matches!(stage, Stage::Installed { .. }) && self.pace.is_some_and(was_seen)
    }

    /// Whether the user sees what happens to the update without being told.
    pub(crate) fn is_watched(&self) -> bool {
        self.awaits_answer || self.lingers_until.is_some() || self.is_open
    }

    /// Whether an update is under way, during which nothing else can be done.
    pub(crate) fn blocks_app(&self, stage: &Stage) -> bool {
        let is_under_way = matches!(
            stage,
            Stage::Downloading(_) | Stage::Verifying | Stage::Installing | Stage::Installed { .. }
        );

        is_under_way && !self.needs_restart
    }

    /// Shows the status at `place`, and the window in the middle of everything.
    pub(crate) fn show(
        &mut self,
        ui: &mut Ui<'_>,
        place: Rect,
        updater: &Updater,
        art: &Art,
        commands: &mut Commands,
    ) {
        let stage = updater.stage();
        let is_checking = self.advance(ui.ctx_mut(), stage);
        let is_blocking = self.blocks_app(stage);
        self.is_open |= is_blocking;

        // Checking and replacing the files take a moment at most, so all of it is one bar.
        let now = Instant::now();
        let paced = self
            .pace
            .map(|pace| Stage::Downloading(pace.slowed(updater.download(), now)));

        // The bar fills up by itself, so it needs every frame.
        if self.pace.is_some_and(|pace| !pace.time_left(now).is_zero()) {
            ui.ctx().request_repaint();
        }

        let shown = self.cancelled_at.as_ref().or(paced.as_ref());
        let subject = match &self.release_notes {
            Some(notes) => Subject::ReleaseNotes(notes),
            None if is_checking => Subject::Checking,
            None if self.needs_restart => Subject::NeedsRestart,
            None => Subject::Stage(shown.unwrap_or(stage)),
        };

        let is_wanted = stage.has_update() || self.is_watched();

        let id = ui.make_id("update_status");
        let is_clicked = ui.on_layer(Layer::Foreground, id, place, |ui| {
            // Another dialog has to be answered first.
            ui.set_inert(ui.ctx().is_dialog_open());

            let pill = pill(subject).selected(self.is_open).show(ui, is_wanted);
            pill.is_some_and(|pill| pill.clicked())
        });

        let content = describe(subject, updater);
        let event = show_window(ui, self.is_open, is_blocking, content, art);

        if is_clicked {
            self.open(ui.ctx());
        }

        match event {
            WindowEvent::None => {}
            // One that only stepped aside still has the same to say.
            WindowEvent::Gone if self.wants_to_open => {}
            WindowEvent::Gone => {
                self.release_notes = None;
                self.cancelled_at = None;
            }
            WindowEvent::Chosen(Action::Close) => self.close(),
            WindowEvent::Chosen(Action::Run(command)) => {
                if command == Command::CancelUpdate {
                    self.cancelled_at = paced;
                    self.close();
                }

                commands.push(command);
            }
        }
    }

    /// Moves on when it is time to. Returns whether a check should be shown.
    fn advance(&mut self, ctx: &mut Context, stage: &Stage) -> bool {
        const UP_TO_DATE_STAYS: Duration = Duration::from_millis(2500);
        const FAILURE_STAYS: Duration = Duration::from_secs(5);

        let now = Instant::now();
        let is_held = is_ahead(ctx, &mut self.checking_until, now);
        is_ahead(ctx, &mut self.lingers_until, now);

        let is_checking = is_held || matches!(stage, Stage::Checking);
        if !is_checking && std::mem::take(&mut self.awaits_answer) {
            // The window only opens by itself when there is something to do in it.
            match stage {
                stage if stage.has_update() => self.wants_to_open = true,
                Stage::UpToDate => self.lingers_until = Some(now + UP_TO_DATE_STAYS),
                Stage::CheckFailed(_) => self.lingers_until = Some(now + FAILURE_STAYS),
                _ => {}
            }
        }

        self.open_when_possible(ctx);
        is_checking
    }

    fn open_when_possible(&mut self, ctx: &mut Context) {
        let is_in_the_way = ctx.is_dialog_open() && !self.is_open;
        if !self.wants_to_open || self.is_held || is_in_the_way {
            return;
        }

        self.wants_to_open = false;
        self.is_open = true;
        self.cancelled_at = None;

        ctx.close_popup();
        ctx.clear_focus();
    }
}

/// Whether `moment` is still to come. It is cleared once it is over, and the window wakes up for
/// that.
fn is_ahead(ctx: &Context, moment: &mut Option<Instant>, now: Instant) -> bool {
    match moment.map(|moment| moment.saturating_duration_since(now)) {
        Some(left) if !left.is_zero() => {
            ctx.request_repaint_after(left);
            true
        }
        _ => {
            *moment = None;
            false
        }
    }
}

fn pill(subject: Subject<'_>) -> StatusPill {
    let stage = match subject {
        Subject::ReleaseNotes(_) => return StatusPill::new("What's new"),
        Subject::Checking => return StatusPill::new("Checking for updates").busy(),
        Subject::NeedsRestart => return StatusPill::new("Restart to update"),
        Subject::Stage(stage) => stage,
    };

    match stage {
        Stage::Idle | Stage::Checking => StatusPill::new("Checking for updates").busy(),
        Stage::UpToDate => StatusPill::new("Up to date")
            .icon(Icon::Check)
            .icon_tone(TextTone::Success),
        Stage::CheckFailed(_) => StatusPill::new("Couldn't check").tone(TextTone::Error),
        Stage::Available | Stage::ManualUpgrade | Stage::Cancelled => {
            StatusPill::new("Update available")
                .icon(Icon::Download)
                .tone(TextTone::Normal)
                .icon_tone(TextTone::Success)
        }
        Stage::Downloading(progress) => {
            StatusPill::new(format!("{:.0}%", (progress.fraction() * 100.0).floor()))
                .icon(Icon::Download)
                .room_for("100%")
        }
        Stage::Verifying | Stage::Installing | Stage::Installed { .. } => {
            StatusPill::new("Updating").busy()
        }
        Stage::Failed(_) => StatusPill::new("Update failed").tone(TextTone::Error),
    }
}

fn describe<'a>(subject: Subject<'a>, updater: &'a Updater) -> Content<'a> {
    let close = |label: &str| (Button::neutral(label), Action::Close);
    let run = |label: &str, command| (Button::primary(label), Action::Run(command));

    let checking = || Content {
        title: "Checking for updates".to_owned(),
        detail: "This only takes a moment".to_owned(),
        is_busy: true,
        buttons: vec![close("Close")],
        ..Content::default()
    };

    let stage = match subject {
        Subject::ReleaseNotes(notes) => {
            return Content {
                title: "What's new in Pulsar".to_owned(),
                detail: format!("Version {}", notes.version),
                notes: &notes.text,
                buttons: vec![(Button::primary("Got it"), Action::Close)],
                ..Content::default()
            };
        }
        Subject::Checking => return checking(),
        Subject::NeedsRestart => {
            return Content {
                title: "Restart Pulsar".to_owned(),
                detail: "The update is installed".to_owned(),
                message: Some(Message::Hint(
                    "The new version did not start by itself. Quit Pulsar and open it again to use it.",
                )),
                buttons: vec![close("Later"), run("Quit Pulsar", Command::Quit)],
                ..Content::default()
            };
        }
        Subject::Stage(stage) => stage,
    };

    let version = updater
        .manifest()
        .map_or("", |manifest| manifest.version.as_str());

    let new_version = || format!("Version {version}");

    match stage {
        Stage::Idle | Stage::Checking => checking(),
        Stage::UpToDate => Content {
            title: "You're up to date".to_owned(),
            detail: format!("Pulsar {VERSION} is the latest version"),
            buttons: vec![
                close("Close"),
                (
                    Button::neutral("Check again"),
                    Action::Run(Command::CheckForUpdates),
                ),
            ],
            ..Content::default()
        },
        Stage::CheckFailed(error) => Content {
            title: "Couldn't check for updates".to_owned(),
            detail: format!("You have version {VERSION}"),
            message: Some(Message::Failure(explain(error))),
            buttons: vec![close("Close"), run("Try again", Command::CheckForUpdates)],
            ..Content::default()
        },
        Stage::Available | Stage::Cancelled => Content {
            title: "Update available".to_owned(),
            detail: new_version(),
            buttons: vec![
                close("Later"),
                run("Install update", Command::InstallUpdate),
            ],
            ..Content::default()
        },
        Stage::ManualUpgrade => Content {
            title: "Update available".to_owned(),
            detail: new_version(),
            message: Some(Message::Hint(
                "This version has to be downloaded from GitHub.",
            )),
            buttons: vec![close("Later"), run("Open GitHub", Command::OpenReleases)],
            ..Content::default()
        },
        Stage::Downloading(_) | Stage::Verifying | Stage::Installing | Stage::Installed { .. } => {
            // Once files are being replaced, stopping halfway would leave a broken program behind.
            let is_replacing =
                matches!(updater.stage(), Stage::Installing | Stage::Installed { .. });

            let progress = match stage {
                Stage::Downloading(progress) => *progress,
                _ => updater.download(),
            };

            under_way(&progress, !is_replacing, version)
        }
        Stage::Failed(error) => Content {
            title: "Update failed".to_owned(),
            detail: new_version(),
            message: Some(Message::Failure(explain(error))),
            buttons: vec![close("Later"), run("Try again", Command::InstallUpdate)],
            ..Content::default()
        },
    }
}

/// The window from the start of the download until the new version starts.
fn under_way(progress: &Progress, can_cancel: bool, version: &str) -> Content<'static> {
    let cancel = Button::neutral("Cancel").enabled(can_cancel);

    Content {
        title: format!("Updating to version {version}"),
        detail: "Pulsar restarts when it's done".to_owned(),
        progress: Some(download(progress)),
        buttons: vec![(cancel, Action::Run(Command::CancelUpdate))],
        ..Content::default()
    }
}

/// What went wrong, as a sentence for the user.
fn explain(error: &Error) -> String {
    let reason = match error {
        Error::SignatureRejected(_) => {
            "the update isn't signed by Pulsar, so it was refused".to_owned()
        }
        Error::File { source, .. } => match source.kind() {
            ErrorKind::PermissionDenied => {
                "Pulsar isn't allowed to change the folder it is in".to_owned()
            }
            ErrorKind::StorageFull => "there isn't enough space on the disk".to_owned(),
            _ => format!("the program could not be replaced: {source}"),
        },
        _ => error.to_string(),
    };

    let mut letters = reason.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    let sentence: String = first.chain(letters).collect();

    if sentence.ends_with('.') {
        sentence
    } else {
        sentence + "."
    }
}

fn download(progress: &Progress) -> Download {
    let received = size(progress.received as f64);
    let caption = match progress.total {
        Some(total) => format!("{received} of {}", size(total as f64)),
        None => received,
    };

    let speed = if progress.bytes_per_second > 0.0 {
        format!("{}/s", size(progress.bytes_per_second))
    } else {
        String::new()
    };

    Download {
        fraction: progress.fraction(),
        caption,
        speed,
    }
}

fn size(bytes: f64) -> String {
    const KILOBYTE: f64 = 1024.0;
    const MEGABYTE: f64 = KILOBYTE * KILOBYTE;

    if bytes >= MEGABYTE {
        format!("{:.1} MB", bytes / MEGABYTE)
    } else {
        format!("{:.0} KB", bytes / KILOBYTE)
    }
}

/// What came of showing the window.
#[derive(Debug, PartialEq)]
enum WindowEvent {
    None,

    /// It has faded out, or was never open.
    Gone,
    Chosen(Action),
}

/// Shows the window while it is open or fading out. One that `is_blocking` stays until the update
/// is through.
fn show_window(
    ui: &mut Ui<'_>,
    is_open: bool,
    is_blocking: bool,
    content: Content<'_>,
    art: &Art,
) -> WindowEvent {
    const WIDTH: f32 = 460.0;

    let dialog = Modal::new("update_window")
        .width(WIDTH)
        .padding(0.0)
        .spacing(0.0)
        .growing()
        .show(ui, is_open, |ui| show_content(ui, content, art));

    let Some(dialog) = dialog else {
        return WindowEvent::Gone;
    };

    match dialog.inner {
        Some(action) => WindowEvent::Chosen(action),
        None if dialog.close_requested && !is_blocking => WindowEvent::Chosen(Action::Close),
        None => WindowEvent::None,
    }
}

/// Returns what the user chose.
fn show_content(ui: &mut Ui<'_>, content: Content<'_>, art: &Art) -> Option<Action> {
    const BODY_MARGIN: Margin = Margin {
        left: PADDING,
        right: PADDING,
        top: 18.0,
        bottom: 0.0,
    };

    const SECTION_GAP: f32 = 18.0;

    show_head(ui, &content.title, &content.detail, content.is_busy, art);

    let has_body =
        content.progress.is_some() || content.message.is_some() || !content.notes.is_empty();

    if has_body {
        ui.add(Separator::default().spacing(1.0));
    }

    show_progress(ui, content.progress, BODY_MARGIN);

    if let Some(message) = content.message {
        Frame::none().margin(BODY_MARGIN).show(ui, |ui| {
            show_message(ui, message);
        });
    }

    if !content.notes.is_empty() {
        // The space below scrolls along, so the text runs right up to the buttons.
        let margin = Margin {
            bottom: SECTION_GAP,
            ..BODY_MARGIN
        };

        show_notes(ui, content.notes, margin);
    } else if has_body {
        ui.add_space(SECTION_GAP);
    }

    show_buttons(ui, content.buttons)
}

fn show_head(ui: &mut Ui<'_>, title: &str, detail: &str, is_busy: bool, art: &Art) {
    const MARGIN: Margin = Margin {
        left: PADDING,
        right: PADDING,
        top: 20.0,
        bottom: 18.0,
    };

    const LOGO: f32 = 40.0;
    const GAP: f32 = 14.0;
    const LINE_GAP: f32 = 2.0;
    const SPINNER: f32 = 16.0;

    Frame::none().margin(MARGIN).show(ui, |ui| {
        ui.row(LOGO, |ui| {
            ui.set_spacing(GAP);

            if is_busy {
                let place = ui.cut(Side::Right, SPINNER);
                let color = ui.theme().text_dim;
                ui.put(place, Spinner::default().size(SPINNER).color(color));
            }

            ui.picture(art.get(&Picture::Logo), Vec2::new(LOGO, LOGO));

            let width = ui.available_width();
            let styles = [TextStyle::TitleStrong, TextStyle::Secondary];
            ui.text_block(width, &styles, LINE_GAP, |ui| {
                ui.fading_in(title, |ui| {
                    ui.add(Label::new(title).style(TextStyle::TitleStrong));
                    ui.add(Label::new(detail).style(TextStyle::Secondary).dim());
                });
            });
        });
    });
}

fn show_message(ui: &mut Ui<'_>, message: Message) {
    const ERROR_SHARE: f32 = 0.7;

    let theme = ui.theme();
    let (text, color) = match message {
        Message::Hint(text) => (text.to_owned(), theme.text_dim),
        Message::Failure(text) => (text, theme.text_dim.mix(theme.error, ERROR_SHARE)),
    };

    ui.add(Label::new(text).color(color).wrap());
}

/// Shows the bar, which makes room for itself when the download starts. It is gone at once when there
/// is nothing left to wait for, so it never mixes with what went wrong.
fn show_progress(ui: &mut Ui<'_>, download: Option<Download>, margin: Margin) {
    const CAPTION_GAP: f32 = 8.0;
    const BAR_HEIGHT: f32 = 4.0;
    const RATE: f32 = 15.0;

    let id = Id::new("update_progress");
    let shown_id = id.with("shown");

    let Some(download) = download else {
        ui.ctx_mut().forget_animation(id);
        ui.ctx_mut().forget_animation(shown_id);
        return;
    };

    let shown = ui.ctx_mut().animate_in(shown_id, true);
    let fraction = ui.ctx_mut().animate_at(id, download.fraction, RATE);
    let caption = |text: String| Label::new(text).style(TextStyle::Secondary).dim();

    ui.partly_shown(shown, |ui| {
        Frame::none().margin(margin).show(ui, |ui| {
            ui.set_spacing(0.0);
            ui.add(ProgressBar::new(fraction).height(BAR_HEIGHT));
            ui.add_space(CAPTION_GAP);

            let line = ui.ctx().line_height(TextStyle::Secondary);
            ui.row(line, |ui| {
                ui.add(caption(download.caption));
                ui.with_layout(Layout::right_to_left(), |ui| {
                    ui.add(caption(download.speed));
                });
            });
        });
    });
}

/// Shows what is new. The text scrolls from edge to edge when there is a lot of it.
fn show_notes(ui: &mut Ui<'_>, notes: &str, margin: Margin) {
    const MAX_HEIGHT: f32 = 320.0;

    ScrollArea::vertical()
        .id_salt("notes")
        .max_height(MAX_HEIGHT)
        .fit_contents()
        .show(ui, |ui| {
            Frame::none()
                .margin(margin)
                .show(ui, |ui| ui.add(Notes::new(notes)));
        });
}

fn show_buttons(ui: &mut Ui<'_>, buttons: Vec<(Button, Action)>) -> Option<Action> {
    let (buttons, mut actions): (Vec<_>, Vec<_>) = buttons.into_iter().unzip();
    let clicked = ui.dialog_buttons(PADDING, buttons);

    clicked.map(|index| actions.swap_remove(index))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reasons_are_sentences() {
        assert_eq!(
            explain(&Error::NotAProgram),
            "The download isn't a program."
        );
    }

    #[test]
    fn a_file_that_cannot_be_written_is_explained_without_its_path() {
        let explained = |kind: ErrorKind| {
            explain(&Error::File {
                action: "write",
                path: "C:/a/long/path/Pulsar.exe.update".into(),
                source: kind.into(),
            })
        };

        assert_eq!(
            explained(ErrorKind::PermissionDenied),
            "Pulsar isn't allowed to change the folder it is in."
        );

        assert_eq!(
            explained(ErrorKind::StorageFull),
            "There isn't enough space on the disk."
        );

        assert!(!explained(ErrorKind::Other).contains("path"));
    }

    #[test]
    fn a_download_without_a_total_leaves_it_out() {
        let mut progress = Progress {
            received: 3_250_586,
            total: Some(5 * 1024 * 1024),
            bytes_per_second: 512.0 * 1024.0,
        };

        let shown = download(&progress);
        assert_eq!(shown.caption, "3.1 MB of 5.0 MB");
        assert_eq!(shown.speed, "512 KB/s");

        progress.total = None;
        assert_eq!(download(&progress).caption, "3.1 MB");
    }

    #[test]
    fn the_window_stays_away_until_a_login_is_over() {
        let mut ctx = Context::new();
        let mut status = UpdateStatus::default();

        status.open(&ctx);
        status.advance(&mut ctx, &Stage::Available);
        assert!(status.is_open());

        // A login from the tray starts while the window is open.
        status.hold(true);
        assert!(!status.is_open());

        status.advance(&mut ctx, &Stage::Available);
        assert!(!status.is_open());

        status.hold(false);
        status.advance(&mut ctx, &Stage::Available);
        assert!(status.is_open());
    }

    #[test]
    fn an_answer_is_held_back_until_the_check_was_seen() {
        let mut ctx = Context::new();
        let mut status = UpdateStatus::default();
        status.begin_check();

        assert!(status.advance(&mut ctx, &Stage::UpToDate));
        assert!(status.is_watched());

        status.checking_until = None;
        assert!(!status.advance(&mut ctx, &Stage::UpToDate));
        assert!(status.lingers_until.is_some());
        assert!(!status.awaits_answer);
    }

    #[test]
    fn an_update_that_was_asked_for_opens_the_window() {
        let mut ctx = Context::new();
        let mut status = UpdateStatus::default();

        status.advance(&mut ctx, &Stage::Available);
        assert!(!status.is_open());

        status.awaits_answer = true;
        status.advance(&mut ctx, &Stage::Available);
        assert!(status.is_open());
    }

    #[test]
    fn nothing_else_can_be_done_while_an_update_is_under_way() {
        let mut status = UpdateStatus::default();
        let installed = Stage::Installed {
            program: "Pulsar.exe".into(),
        };

        assert!(!status.blocks_app(&Stage::Available));
        assert!(status.blocks_app(&Stage::Downloading(Progress::default())));
        assert!(status.blocks_app(&Stage::Installing));
        assert!(status.blocks_app(&installed));

        status.ask_for_restart();
        assert!(!status.blocks_app(&installed), "the user has to get out");
    }
}
