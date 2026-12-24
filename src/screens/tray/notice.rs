//! The notice in the corner of the screen about a login, for as long as the window is hidden.

use std::time::{Duration, Instant};

use pgui::prelude::*;
use riot_client::{StepState, TimedStep};

use crate::accounts::Account;
use crate::accounts::games::Game;
use crate::art::Picture;
use crate::command::{Command, Commands};
use crate::screens::library::{LibraryView, tier_ringed_avatar};
use crate::screens::login_card::{LoginState, LoginView};
use crate::text::{ElapsedStyle, elapsed_time};

/// The most room that the notice takes, with a message and the buttons under it.
pub(crate) const NOTICE_SIZE: Vec2 = Vec2::new(300.0, 180.0);

const SUMMARY_HEIGHT: f32 = 70.0;
const PADDING: f32 = 14.0;
const PICTURE: f32 = 40.0;

/// The room for the ring around the picture.
const RING_ROOM: f32 = 3.0;
const TEXT_GAP: f32 = 12.0;

/// Where the texts start.
const TEXT_INSET: f32 = PADDING + PICTURE + RING_ROOM * 2.0 + TEXT_GAP;

/// The notice about one login after the other.
#[derive(Debug, Default)]
pub(crate) struct LoginNotice {
    /// The login it is about. It stays until the notice has faded out.
    login: Option<LoginView>,

    /// How far the bar is filled, from 0 to 1.
    filled: f32,

    /// How long the notice stays after the end of the login.
    time_left: Duration,
    last_seen: Option<Instant>,
    is_leaving: bool,
}

impl LoginNotice {
    /// Shows the notice for as long as there is a `login`, and a moment after its end. Returns
    /// whether it is gone.
    pub(crate) fn show(
        &mut self,
        ui: &mut Ui<'_>,
        view: &LibraryView<'_>,
        login: Option<LoginView>,
        commands: &mut Commands,
    ) -> bool {
        const SLIDE: f32 = 14.0;

        self.follow(login);
        let Some(login) = self.login.clone() else {
            return true;
        };

        let Some(account) = view.library.get(login.account) else {
            return true;
        };

        let view = LibraryView {
            game: login.game,
            ..*view
        };

        let steps: Vec<TimedStep> = login.timeline.steps(Instant::now()).collect();
        self.fill(ui, &login.state, &steps);

        let outcome = match login.state {
            LoginState::Running => None,
            LoginState::Succeeded | LoginState::LeftToUser(_) => Some(ui.theme().success),
            LoginState::Failed(_) | LoginState::NeedsPermission => Some(ui.theme().error),
        };

        let panel = FlyoutPanel::new()
            .sliding(SLIDE)
            .leaving(self.is_leaving)
            .progress(self.filled, outcome);

        let shown = panel.show(ui, |ui| {
            let contents = Frame::none().sense(Sense::CLICK).show(ui, |ui| {
                ui.set_spacing(0.0);
                show_summary(ui, &view, account, &login.state, &steps);

                login
                    .state
                    .message()
                    .and_then(|message| show_details(ui, &login.state, message))
            });

            let command = contents
                .inner
                .or(contents.response.clicked().then_some(Command::OpenPulsar));

            if let Some(command) = command {
                self.is_leaving = command == Command::OpenPulsar;
                commands.push(command);
            }

            contents.response.rect.h
        });

        if login.state != LoginState::Running {
            self.count_down(ui, shown.contains_pointer);
        }

        shown.is_gone
    }

    /// Whether it is about a login that worked, so there is nothing left to say about it.
    pub(crate) fn is_about_success(&self) -> bool {
        self.login
            .as_ref()
            .is_some_and(|login| login.state == LoginState::Succeeded)
    }

    fn follow(&mut self, login: Option<LoginView>) {
        const SHORT: Duration = Duration::from_secs(2);
        const LONG: Duration = Duration::from_secs(5);

        let Some(login) = login else {
            self.is_leaving = true;
            return;
        };

        let was_over = self
            .login
            .as_ref()
            .is_some_and(|login| login.state != LoginState::Running);

        let is_running = login.state == LoginState::Running;

        // Another try starts from the beginning.
        if was_over && is_running {
            *self = Self::default();
        }

        if !was_over {
            let has_message = login.state.message().is_some();
            self.time_left = if has_message { LONG } else { SHORT };
        }

        self.login = Some(login);
    }

    /// Moves the bar toward how far the login is.
    fn fill(&mut self, ui: &Ui<'_>, state: &LoginState, steps: &[TimedStep]) {
        const RATE: f32 = 12.0;

        let target = match state {
            LoginState::Succeeded => 1.0,
            LoginState::Failed(_) | LoginState::NeedsPermission => self.filled,
            LoginState::Running | LoginState::LeftToUser(_) => progress_of(steps),
        };

        let delta = ui.input().delta_seconds;
        let filled = ui
            .ctx()
            .animator()
            .ease_toward(self.filled, target, RATE, delta);

        if filled != self.filled {
            ui.ctx().request_repaint();
        }

        self.filled = filled;
    }

    /// Lets the notice go after a while, but not while the pointer is on it.
    fn count_down(&mut self, ui: &Ui<'_>, is_held: bool) {
        let now = ui.input().time;
        let since = self.last_seen.replace(now).unwrap_or(now);

        if !is_held {
            self.time_left = self
                .time_left
                .saturating_sub(now.saturating_duration_since(since));
        }

        if self.time_left.is_zero() {
            self.is_leaving = true;
            ui.ctx().request_repaint();
        } else if !is_held {
            ui.ctx().request_repaint_after(self.time_left);
        }
    }
}

/// How far a login is, from 0 to 1. Nobody knows how long a step takes, so the one that is going on
/// gets ever slower toward its end.
fn progress_of(steps: &[TimedStep]) -> f32 {
    const REACH: f32 = 0.85;
    const SECONDS: f32 = 2.5;

    let done: f32 = steps
        .iter()
        .map(|step| match step.state {
            StepState::Done => 1.0,
            StepState::Running | StepState::LeftToUser => {
                REACH * (1.0 - (-step.time.as_secs_f32() / SECONDS).exp())
            }
            StepState::Waiting | StepState::Failed => 0.0,
        })
        .sum();

    done / steps.len().max(1) as f32
}

/// Shows who logs in, and what is going on, over the game's art.
fn show_summary(
    ui: &mut Ui<'_>,
    view: &LibraryView<'_>,
    account: &Account,
    state: &LoginState,
    steps: &[TimedStep],
) {
    const PANEL_CORNERS: CornerRadii = CornerRadii::new(6.0, 6.0, 0.0, 0.0);
    const LINE_GAP: f32 = 1.0;
    const MARGIN: Margin = Margin {
        left: PADDING + RING_ROOM,
        right: PADDING,
        top: 0.0,
        bottom: 0.0,
    };

    let banner = Banner::new(view.banner())
        .focus(view.banner_focus())
        .fading_left()
        .corners(PANEL_CORNERS);

    banner.show(ui, SUMMARY_HEIGHT, |ui| {
        Frame::none().margin(MARGIN).show(ui, |ui| {
            ui.row(SUMMARY_HEIGHT, |ui| {
                ui.set_spacing(0.0);
                show_picture(ui, view, account);
                ui.add_space(RING_ROOM + TEXT_GAP);

                let styles = [TextStyle::BodyStrong, TextStyle::Secondary];
                ui.text_block(ui.available_width(), &styles, LINE_GAP, |ui| {
                    ui.add(TextLine::new(name_parts(account)));
                    show_status(ui, state, steps);
                });
            });
        });
    });
}

/// Shows the profile picture, or the game's icon if the game has no profiles.
fn show_picture(ui: &mut Ui<'_>, view: &LibraryView<'_>, account: &Account) {
    const ICON_RADIUS: f32 = 4.0;

    let size = Vec2::new(PICTURE, PICTURE);
    let icon = |game: Game| view.art.get(&Picture::GameIcon(game));

    if view.game.ranked().is_some() {
        ui.add(tier_ringed_avatar(view, account, PICTURE));
    } else if let Some(icon) = icon(view.game) {
        ui.add(Image::new(icon, size).radius(ICON_RADIUS));
    } else {
        ui.allocate_space(size);
    }
}

fn name_parts(account: &Account) -> Vec<Label> {
    let (name, tag) = account.display_name();

    let mut parts = vec![Label::new(name).style(TextStyle::BodyStrong).over_picture()];
    if let Some(tag) = tag {
        parts.push(Label::new(format!("#{tag}")).faint());
    }

    parts
}

fn show_status(ui: &mut Ui<'_>, state: &LoginState, steps: &[TimedStep]) {
    let step = steps
        .iter()
        .rev()
        .find(|step| step.state != StepState::Waiting)
        .or(steps.first());

    let status = step.map_or("", |step| step.step.label(step.state));

    match state {
        LoginState::Running => {
            ui.add(Label::new(status).style(TextStyle::Secondary).dim());
        }
        LoginState::Succeeded => {
            let total: Duration = steps.iter().map(|step| step.time).sum();
            let time = elapsed_time(total.as_secs_f32(), ElapsedStyle::Tenths);
            ui.add(Notice::success(format!("{status} · {time}")));
        }
        LoginState::LeftToUser(_) => {
            ui.add(Notice::success(status));
        }
        LoginState::Failed(_) | LoginState::NeedsPermission => {
            ui.add(Notice::alert(status));
        }
    }
}

/// Shows what went wrong or is left to do. Returns what the clicked button does.
fn show_details(ui: &mut Ui<'_>, state: &LoginState, message: &str) -> Option<Command> {
    const MOST_LINES: usize = 3;
    const MARGIN: Margin = Margin {
        left: TEXT_INSET,
        right: PADDING,
        top: 0.0,
        bottom: PADDING,
    };

    const BUTTONS_GAP: f32 = 10.0;
    const BUTTON_HEIGHT: f32 = 24.0;
    const BUTTON_GAP: f32 = 6.0;
    const BUTTON_RADIUS: f32 = 4.0;

    let details = Frame::none().margin(MARGIN).show(ui, |ui| {
        ui.set_spacing(0.0);

        let message = Label::new(message).style(TextStyle::Secondary).dim();
        ui.add(message.wrap().max_lines(MOST_LINES));

        if matches!(state, LoginState::LeftToUser(_)) {
            return None;
        }

        ui.add_space(BUTTONS_GAP);
        ui.row(BUTTON_HEIGHT, |ui| {
            ui.set_spacing(BUTTON_GAP);
            let button = |button: Button| {
                button
                    .text_style(TextStyle::SecondaryStrong)
                    .height(BUTTON_HEIGHT)
                    .radius(BUTTON_RADIUS)
            };

            let retries = ui.add(button(Button::primary("Try again"))).clicked();
            let opens = ui.add(button(Button::neutral("Open Pulsar"))).clicked();

            if retries {
                Some(Command::RetryLogin)
            } else {
                opens.then_some(Command::OpenPulsar)
            }
        })
        .inner
    });

    details.inner
}

#[cfg(test)]
mod tests {
    use riot_client::Step;

    use super::*;

    fn step(state: StepState, seconds: f32) -> TimedStep {
        TimedStep {
            step: Step::SignIn,
            state,
            time: Duration::from_secs_f32(seconds),
        }
    }

    #[test]
    fn the_bar_never_reaches_the_end_of_a_step_that_goes_on() {
        let steps = [step(StepState::Done, 1.0), step(StepState::Running, 600.0)];

        assert!(progress_of(&steps) > 0.9);
        assert!(progress_of(&steps) < 1.0);
    }

    #[test]
    fn the_bar_starts_empty() {
        let steps = [step(StepState::Running, 0.0), step(StepState::Waiting, 0.0)];

        assert_eq!(progress_of(&steps), 0.0);
        assert_eq!(progress_of(&[]), 0.0);
    }
}
