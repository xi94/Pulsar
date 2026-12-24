//! The update status beside the menu, and the window with everything about it.

mod contents;
mod pace;
mod window;

use std::time::{Duration, Instant};

use pgui::prelude::*;
use updater::{Stage, Updater};

use self::contents::{Action, Subject, describe};
use self::pace::UpdatePace;
use self::window::{WindowEvent, show_window};
use crate::art::Art;
use crate::command::{Command, Commands};

/// The release notes of the version that was just installed.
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

    /// The pace of the progress bar while an update is under way.
    pace: Option<UpdatePace>,

    /// The stage at which the update was cancelled. It fades out with that.
    cancelled_at: Option<Stage>,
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

    /// Keeps up with an update that is under way. This has to go on while the window is out of
    /// sight as well, since the new version waits for it.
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

#[cfg(test)]
mod tests {
    use updater::Progress;

    use super::*;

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
