//! The card that shows how a login goes.

use std::time::Instant;

use pgui::prelude::*;
use riot_client::{Error, LeftToUser, Outcome, StepState, TimedStep, Timeline};

use super::library::{LibraryView, small_winged_avatar};
use crate::accounts::games::Game;
use crate::accounts::{Account, AccountId};
use crate::art::Picture;
use crate::command::{Command, Commands};
use crate::text::{ElapsedStyle, elapsed_time};

/// The space between the edges of the card and what is in it.
const PADDING: f32 = 24.0;

/// A login as the card shows it.
#[derive(Debug, Clone)]
pub(crate) struct LoginView {
    pub(crate) account: AccountId,
    pub(crate) game: Game,
    pub(crate) timeline: Timeline,
    pub(crate) state: LoginState,
}

/// How far a login is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LoginState {
    Running,
    Succeeded,

    /// It worked, but the message says what is left to do in the Riot Client.
    LeftToUser(&'static str),
    Failed(String),

    /// The system does not let Pulsar control the Riot Client.
    NeedsPermission,
}

impl LoginState {
    /// The state of a login that ended with `outcome`, or that has not ended yet.
    pub(crate) fn of(outcome: Option<&Outcome>) -> Self {
        match outcome {
            None => Self::Running,

            Some(Outcome::Succeeded { left_to_user: None }) => Self::Succeeded,
            Some(Outcome::Succeeded {
                left_to_user: Some(rest),
            }) => Self::LeftToUser(describe(*rest)),

            Some(Outcome::Failed(Error::PermissionMissing)) => Self::NeedsPermission,
            Some(Outcome::Failed(error)) => Self::Failed(explain(error)),
            Some(Outcome::Cancelled) => Self::Failed("Cancelled.".to_owned()),
        }
    }

    /// How the login to `game` stands, in one line.
    fn headline(&self, game: Game) -> String {
        let game = game.title();

        match self {
            Self::Running => format!("Logging in to {game}"),
            Self::Succeeded | Self::LeftToUser(_) => format!("Logged in to {game}"),
            Self::Failed(_) | Self::NeedsPermission => format!("Not logged in to {game}"),
        }
    }

    pub(crate) fn message(&self) -> Option<&str> {
        const NEEDS_PERMISSION: &str = "Pulsar needs the Accessibility permission to sign in. If \
            it's already on in System Settings, remove Pulsar from the list and add it again.";

        match self {
            Self::Running | Self::Succeeded => None,
            Self::LeftToUser(message) => Some(message),
            Self::Failed(message) => Some(message),
            Self::NeedsPermission => Some(NEEDS_PERMISSION),
        }
    }
}

fn describe(rest: LeftToUser) -> &'static str {
    match rest {
        LeftToUser::PressPlay => "Logged in. Press Play in the Riot Client.",
        LeftToUser::UpdateNeeded => "Logged in. An update is available in the Riot Client.",
        LeftToUser::GameNotStarted => {
            "Logged in, but the game didn't start. Check the Riot Client."
        }
    }
}

/// Why a login failed, in words for the user.
fn explain(error: &Error) -> String {
    let text = match error {
        Error::GameRunning(product) => {
            let game = Game::from_product(*product).map_or("the running game", Game::short_title);
            return format!("Close {game} first to switch accounts.");
        }
        Error::Refused(words) => return format!("Riot Client: {words}"),

        Error::ClientNotFound => "Riot Client not found. Set it in Settings.",
        Error::NotLaunched(_) => "The Riot Client wouldn't start.",
        Error::AutomationUnavailable(_) => "Couldn't connect to the Riot Client. Try again.",
        Error::AlreadySignedIn => {
            "The Riot Client is signed in to another account. Sign out there first."
        }
        Error::WrongCredentials => "Wrong username or password.",
        Error::RiotBusy => "Riot's servers are busy. Try again soon.",
        Error::RefusedWithoutReason => "Sign-in failed. Unrecognized error.",
        Error::NoAnswer => "The Riot Client didn't respond to the sign-in. Try again.",
        Error::OpenedByUser => "You opened the Riot Client, so Pulsar stopped logging in.",
        Error::Interrupted => "The Riot Client stopped responding.",
        _ => "Something went wrong.",
    };

    text.to_owned()
}

/// The card over the library while somebody logs in.
#[derive(Debug, Default)]
pub(crate) struct LoginCard {
    /// The login on the card. It stays until the card has faded out.
    shown: Option<LoginView>,
}

impl LoginCard {
    /// Shows the card for as long as there is a `login`, and fades it out afterwards.
    pub(crate) fn show(
        &mut self,
        ui: &mut Ui<'_>,
        view: &LibraryView<'_>,
        login: Option<LoginView>,
        commands: &mut Commands,
    ) {
        const WIDTH: f32 = 440.0;

        let is_open = login.is_some();
        if is_open {
            self.shown = login;
        }

        let Some(login) = &self.shown else {
            return;
        };

        let card = Modal::new("login")
            .width(WIDTH)
            .padding(0.0)
            .spacing(0.0)
            .growing()
            .closes_beside(false)
            .show(ui, is_open, |ui| {
                if let Some(account) = view.library.get(login.account) {
                    show_head(ui, view, login, account);
                    ui.add(Separator::default().spacing(1.0));
                }

                show_steps(ui, login);
                show_buttons(ui, &login.state)
            });

        let Some(card) = card else {
            self.shown = None;
            return;
        };

        let command = if card.close_requested {
            Some(Command::LeaveLogin)
        } else {
            card.inner
        };

        if let Some(command) = command.filter(|_| is_open) {
            commands.push(command);
        }
    }
}

/// Whose login it is and how it stands, between the profile picture and the game.
fn show_head(ui: &mut Ui<'_>, view: &LibraryView<'_>, login: &LoginView, account: &Account) {
    const MARGIN: Margin = Margin {
        left: PADDING,
        right: PADDING,
        top: 20.0,
        bottom: 18.0,
    };

    const GAP: f32 = 16.0;
    const LINE_GAP: f32 = 3.0;
    const GAME_ICON: f32 = 28.0;

    // Games without ranks have no pictures of their players either, so League's stands in.
    let pictured = LibraryView {
        game: login.game.ranked().map_or(Game::League, |_| login.game),
        ..*view
    };

    let avatar = small_winged_avatar(&pictured, account);
    let height = avatar.size().y;

    Frame::none().margin(MARGIN).show(ui, |ui| {
        ui.row(height, |ui| {
            ui.set_spacing(GAP);

            let place = ui
                .cut(Side::Right, GAME_ICON)
                .centered(GAME_ICON, GAME_ICON);

            if let Some(icon) = view.art.get(&Picture::GameIcon(login.game)) {
                ui.put(place, Image::new(icon, Vec2::new(GAME_ICON, GAME_ICON)));
            }

            ui.add(avatar);

            let width = ui.available_width();
            let styles = [TextStyle::TitleStrong, TextStyle::Secondary];
            let progress = login.state.headline(login.game);

            ui.text_block(width, &styles, LINE_GAP, |ui| {
                ui.add(TextLine::new(name_parts(account)));
                ui.fading_in(&progress, |ui| {
                    ui.add(Label::new(&progress).style(TextStyle::Secondary).dim());
                });
            });
        });
    });
}

fn name_parts(account: &Account) -> Vec<Label> {
    let (name, tag) = account.display_name();

    let mut parts = vec![Label::new(name).style(TextStyle::TitleStrong)];
    if let Some(tag) = tag {
        let tag = Label::new(format!("#{tag}")).style(TextStyle::Title);
        parts.push(tag.faint());
    }

    parts
}

fn show_steps(ui: &mut Ui<'_>, login: &LoginView) {
    const MARGIN: Margin = Margin {
        left: PADDING,
        right: PADDING,
        top: 10.0,
        bottom: 12.0,
    };

    let steps: Vec<TimedStep> = login.timeline.steps(Instant::now()).collect();
    let last_reached = steps
        .iter()
        .rposition(|step| step.state != StepState::Waiting)
        .unwrap_or(0);

    Frame::none().margin(MARGIN).show(ui, |ui| {
        ui.set_spacing(0.0);

        for (index, step) in steps.into_iter().enumerate() {
            let mut row = TaskRow::new(step.step.label(step.state), status_of(step.state));

            if let Some(time) = time_of(step) {
                row = row.detail(time);
            }

            if let Some(message) = login.state.message().filter(|_| index == last_reached) {
                row = row.message(message);
            }

            ui.add(row);
        }
    });
}

fn status_of(state: StepState) -> TaskStatus {
    match state {
        StepState::Waiting => TaskStatus::Waiting,
        StepState::Running => TaskStatus::Running,
        StepState::Done => TaskStatus::Done,
        StepState::LeftToUser => TaskStatus::NeedsAttention,
        StepState::Failed => TaskStatus::Failed,
    }
}

/// How long a step took. The time of a running one would flicker with tenths.
fn time_of(step: TimedStep) -> Option<String> {
    let style = match step.state {
        StepState::Waiting => return None,
        StepState::Running => ElapsedStyle::WholeSeconds,
        StepState::Done | StepState::Failed | StepState::LeftToUser => ElapsedStyle::Tenths,
    };

    Some(elapsed_time(step.time.as_secs_f32(), style))
}

/// The buttons that fit the state. Returns what the clicked one does.
fn show_buttons(ui: &mut Ui<'_>, state: &LoginState) -> Option<Command> {
    let back = (Button::neutral("Back"), Command::LeaveLogin);

    // The main button comes last.
    let buttons = match state {
        LoginState::Running => vec![(Button::neutral("Cancel"), Command::LeaveLogin)],
        LoginState::Succeeded | LoginState::LeftToUser(_) => {
            vec![(Button::primary("Done"), Command::LeaveLogin)]
        }
        LoginState::Failed(_) => {
            vec![back, (Button::primary("Try again"), Command::RetryLogin)]
        }
        LoginState::NeedsPermission => {
            let open = Button::primary("Open settings");
            vec![back, (open, Command::OpenPermissionSettings)]
        }
    };

    let (buttons, mut commands): (Vec<_>, Vec<_>) = buttons.into_iter().unzip();
    let clicked = ui.dialog_buttons(PADDING, buttons);

    clicked.map(|index| commands.swap_remove(index))
}

#[cfg(test)]
mod tests {
    use riot_client::Product;

    use super::*;

    #[test]
    fn a_running_game_is_called_by_its_short_name() {
        let error = Error::GameRunning(Product::TeamfightTactics);
        assert_eq!(explain(&error), "Close TFT first to switch accounts.");
    }

    #[test]
    fn riots_own_words_are_passed_on() {
        let state = LoginState::of(Some(&Outcome::Failed(Error::Refused(
            "Your account has been locked.".to_owned(),
        ))));

        assert_eq!(
            state.message(),
            Some("Riot Client: Your account has been locked.")
        );
    }

    #[test]
    fn a_login_that_worked_has_nothing_to_say() {
        let outcome = Outcome::Succeeded { left_to_user: None };

        assert_eq!(LoginState::of(Some(&outcome)).message(), None);
        assert_eq!(LoginState::of(None).message(), None);
    }
}
