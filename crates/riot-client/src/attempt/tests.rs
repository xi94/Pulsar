use std::cell::Cell;
use std::collections::VecDeque;
use std::rc::Rc;

use zeroize::Zeroizing;

use super::*;
use crate::error::Result;
use crate::product::Product;
use crate::watch::ClientView;

const INSTALLED: &str = "Riot Client/RiotClientServices.exe";
const BUSY: &str = "Sorry, we're having trouble signing you in right now.";
const WRONG: &str = "Your login credentials don't match an account in our system.";

/// The time the made-up client takes to show its next screen.
const LOADING: Duration = Duration::from_secs(1);

/// A clock that only moves when someone sleeps, and can cancel the login at a set time.
struct FakeClock {
    start: Instant,
    now: Rc<Cell<Instant>>,
    cancel_after: Option<Duration>,
    cancel: CancelToken,
}

impl Clock for FakeClock {
    fn now(&self) -> Instant {
        self.now.get()
    }

    fn sleep(&self, duration: Duration) {
        self.now.set(self.now.get() + duration);

        let elapsed = self.now.get() - self.start;
        if self.cancel_after.is_some_and(|after| elapsed >= after) {
            self.cancel.cancel();
        }
    }
}

/// Riot's answer when the form is submitted.
#[derive(Clone, Copy)]
enum Answer {
    Accept,
    Refuse(&'static str),

    /// The press never reaches the client.
    Nothing,
}

/// The page that the made-up client shows after signing in.
#[derive(Clone, Copy, PartialEq)]
enum GamePage {
    Play,
    PlayThatNeverGetsReady,
    Update,
}

/// An action that a login took on the client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Quit,
    ForgetSignIn,
    Hide,
    Launch,
    Submit,
    PressPlay,
    HandBack(HandBack),
}

/// A client that behaves as a test tells it to.
struct Script {
    is_permitted: bool,
    is_installed: bool,
    running_game: Option<Product>,

    /// Whether a client is open already, and shows its form.
    is_open: bool,

    /// Whether the client signs itself in and never shows a form.
    is_signed_in: bool,
    can_hide: bool,

    /// The loading time before the form appears.
    loading: Duration,

    /// The answers in their order. Riot accepts everything after the last one.
    answers: Vec<Answer>,
    page: GamePage,
    starts_game_after_press: Option<Duration>,
    user_opens_after: Option<Duration>,
}

impl Default for Script {
    fn default() -> Self {
        Self {
            is_permitted: true,
            is_installed: true,
            running_game: None,
            is_open: false,
            is_signed_in: false,
            can_hide: true,
            loading: LOADING,
            answers: Vec::new(),
            page: GamePage::Play,
            starts_game_after_press: Some(Duration::from_secs(4)),
            user_opens_after: None,
        }
    }
}

struct ScriptedClient {
    script: Script,
    answers: VecDeque<Answer>,
    start: Instant,
    now: Rc<Cell<Instant>>,
    acts: Vec<Act>,

    opened: Option<Instant>,
    is_hidden: bool,
    watches_for_user: bool,
    answered: Option<(Answer, Instant)>,

    /// The error that is on the form, which stays there until the next answer.
    error: Option<&'static str>,
    play_pressed: Option<Instant>,
}

impl ScriptedClient {
    fn since(&self, moment: Instant) -> Duration {
        self.now.get() - moment
    }

    fn game_page(&self) -> ClientView {
        let is_pressed = self.play_pressed.is_some();

        ClientView {
            window_shown: true,
            play_shown: self.script.page != GamePage::Update,
            play_enabled: self.script.page == GamePage::Play && !is_pressed,
            update_shown: self.script.page == GamePage::Update,
            ..ClientView::default()
        }
    }
}

impl RiotClient for ScriptedClient {
    fn is_permitted(&mut self) -> bool {
        self.script.is_permitted
    }

    fn running_game(&mut self) -> Option<Product> {
        self.script.running_game
    }

    fn find(&mut self, _remembered: Option<&Path>) -> Option<PathBuf> {
        self.script.is_installed.then(|| INSTALLED.into())
    }

    fn can_be_taken_over(&mut self) -> bool {
        self.script.is_open
    }

    fn quit(&mut self) {
        self.acts.push(Act::Quit);
    }

    fn forget_sign_in(&mut self) {
        self.acts.push(Act::ForgetSignIn);
    }

    fn launch(&mut self, executable: &Path, _product: Product) -> Result<()> {
        assert_eq!(executable, Path::new(INSTALLED));
        self.acts.push(Act::Launch);
        self.opened.get_or_insert(self.now.get());
        Ok(())
    }

    fn bring_to_front(&mut self) {
        assert!(!self.is_hidden, "a hidden client stays in the back");
    }

    fn connect(&mut self) -> Result<()> {
        Ok(())
    }

    fn disconnect(&mut self) {}

    fn look(&mut self) -> ClientView {
        let opened = self.opened.filter(|_| !self.script.is_open);
        let is_loading = opened.is_some_and(|opened| self.since(opened) < self.script.loading);
        if is_loading {
            return ClientView::default();
        }

        if self.script.is_signed_in {
            return self.game_page();
        }

        if let Some((answer, submitted)) = self.answered {
            let is_answered = self.since(submitted) >= LOADING;

            match answer {
                Answer::Accept if is_answered => return self.game_page(),
                Answer::Refuse(words) if is_answered => self.error = Some(words),
                Answer::Nothing => {}

                // The form is gone while the client talks to Riot.
                Answer::Accept | Answer::Refuse(_) => {
                    self.error = None;
                    return ClientView {
                        window_shown: true,
                        ..ClientView::default()
                    };
                }
            }
        }

        ClientView {
            window_shown: true,
            login_form_shown: true,
            login_error: self.error.map(str::to_owned),
            ..ClientView::default()
        }
    }

    fn fill_and_submit(&mut self, username: &str, password: &str) -> bool {
        assert_eq!((username, password), ("ada", "secret"));
        self.acts.push(Act::Submit);

        let answer = self.answers.pop_front().unwrap_or(Answer::Accept);
        self.answered = Some((answer, self.now.get()));
        true
    }

    fn press_play(&mut self) {
        self.acts.push(Act::PressPlay);
        self.play_pressed = Some(self.now.get());
    }

    fn hide(&mut self, _shows_live_view: bool) -> bool {
        self.acts.push(Act::Hide);
        self.is_hidden = self.script.can_hide;
        self.is_hidden
    }

    fn is_hidden(&self) -> bool {
        self.is_hidden
    }

    fn watch_for_user(&mut self) {
        self.watches_for_user = true;
    }

    fn was_opened_by_user(&self) -> bool {
        let after = self.script.user_opens_after;
        self.watches_for_user && after.is_some_and(|after| self.since(self.start) >= after)
    }

    fn has_game_started(&mut self) -> bool {
        self.play_pressed
            .zip(self.script.starts_game_after_press)
            .is_some_and(|(pressed, after)| self.since(pressed) >= after)
    }

    fn hand_back(&mut self, how: HandBack) {
        self.acts.push(Act::HandBack(how));
        self.is_hidden = false;
    }
}

/// The record of a scripted login.
struct Report {
    outcome: Outcome,
    acts: Vec<Act>,
    news: Vec<News>,
    took: Duration,
}

impl Report {
    /// A short description of the result.
    fn message(&self) -> String {
        match &self.outcome {
            Outcome::Succeeded { left_to_user: None } => "Logged in".to_owned(),
            Outcome::Succeeded {
                left_to_user: Some(left),
            } => format!("Logged in, {left:?}"),
            Outcome::Failed(error) => error.to_string(),
            Outcome::Cancelled => "Cancelled".to_owned(),
        }
    }

    fn count(&self, act: Act) -> usize {
        self.acts.iter().filter(|&&other| other == act).count()
    }

    fn handed_back(&self) -> HandBack {
        match self.acts.last() {
            Some(Act::HandBack(how)) => *how,
            other => panic!("the client was not handed back, the last act was {other:?}"),
        }
    }
}

fn hidden() -> Options {
    Options {
        product: Product::LeagueOfLegends,
        starts_game: true,
        hides_client: true,
        shows_live_view: false,
        remembered_client: Some(INSTALLED.into()),
    }
}

fn shown() -> Options {
    Options {
        hides_client: false,
        ..hidden()
    }
}

fn log_in(script: Script, options: &Options) -> Report {
    log_in_until(script, options, None)
}

/// Logs in, and cancels after a while.
fn log_in_until(script: Script, options: &Options, cancel_after: Option<Duration>) -> Report {
    let start = Instant::now();
    let now = Rc::new(Cell::new(start));
    let cancel = CancelToken::default();
    let clock = FakeClock {
        start,
        now: Rc::clone(&now),
        cancel_after,
        cancel: cancel.clone(),
    };

    let mut client = ScriptedClient {
        answers: script.answers.iter().copied().collect(),
        script,
        start,
        now,
        acts: Vec::new(),
        opened: None,
        is_hidden: false,
        watches_for_user: false,
        answered: None,
        error: None,
        play_pressed: None,
    };

    let credentials = Credentials {
        username: "ada".to_owned(),
        password: Zeroizing::new("secret".to_owned()),
    };

    let mut news = Vec::new();
    let outcome = Attempt {
        client: &mut client,
        clock: &clock,
        credentials: &credentials,
        options,
        cancel: &cancel,
        tell: &mut |new| news.push(new),
    }
    .run();

    Report {
        outcome,
        acts: client.acts,
        news,
        took: clock.now() - start,
    }
}

// ---- Logins that work ---------------------------------------------------------------------------

#[test]
fn a_hidden_client_goes_through_every_step_and_ends_minimized() {
    let report = log_in(Script::default(), &hidden());

    assert_eq!(report.message(), "Logged in");
    assert_eq!(
        report.acts,
        [
            Act::Quit,
            Act::ForgetSignIn,
            Act::Hide,
            Act::Launch,
            Act::Submit,
            Act::PressPlay,
            Act::HandBack(HandBack::Minimized),
        ]
    );

    assert_eq!(
        report.news,
        [
            News::Began(Step::StartClient),
            News::Began(Step::SignIn),
            News::Began(Step::StartGame),
        ]
    );
}

#[test]
fn a_client_that_is_shown_is_done_once_play_was_taken() {
    let script = Script {
        starts_game_after_press: None,
        ..Script::default()
    };

    let report = log_in(script, &shown());

    assert_eq!(report.message(), "Logged in");
    assert_eq!(report.count(Act::Hide), 0);
}

#[test]
fn a_client_that_can_not_be_hidden_is_used_as_it_is() {
    let script = Script {
        can_hide: false,
        starts_game_after_press: None,
        ..Script::default()
    };

    assert_eq!(log_in(script, &hidden()).message(), "Logged in");
}

#[test]
fn without_starting_a_game_the_login_ends_after_signing_in() {
    let options = Options {
        starts_game: false,
        ..hidden()
    };

    let report = log_in(Script::default(), &options);

    assert_eq!(report.message(), "Logged in");
    assert_eq!(report.count(Act::PressPlay), 0);
    assert!(!report.news.contains(&News::Began(Step::StartGame)));
}

#[test]
fn an_open_client_on_its_form_is_taken_over() {
    let script = Script {
        is_open: true,
        ..Script::default()
    };

    let report = log_in(script, &hidden());

    assert_eq!(report.message(), "Logged in");
    assert_eq!(report.count(Act::Quit), 0);
    assert_eq!(report.acts[..2], [Act::Hide, Act::Launch]);
}

#[test]
fn an_open_client_without_its_form_is_restarted() {
    let script = Script {
        is_open: true,
        is_signed_in: true,
        ..Script::default()
    };

    assert_eq!(log_in(script, &hidden()).count(Act::Quit), 1);
}

#[test]
fn a_client_in_another_place_is_told() {
    let options = Options {
        remembered_client: None,
        ..hidden()
    };

    let report = log_in(Script::default(), &options);

    assert!(report.news.contains(&News::FoundClient(INSTALLED.into())));
}

#[test]
fn a_hidden_client_that_loads_for_long_is_shown_and_waited_for() {
    let script = Script {
        loading: Duration::from_mins(5),
        ..Script::default()
    };

    let report = log_in(script, &hidden());

    assert_eq!(report.message(), "Logged in");
    assert_eq!(report.count(Act::HandBack(HandBack::Shown)), 1);
}

// ---- What is left to the user -------------------------------------------------------------------

#[test]
fn an_update_is_left_to_the_user() {
    let script = Script {
        page: GamePage::Update,
        ..Script::default()
    };

    let report = log_in(script, &hidden());

    assert_eq!(report.message(), "Logged in, UpdateNeeded");
    assert_eq!(report.handed_back(), HandBack::Shown);
}

#[test]
fn play_that_never_gets_ready_is_left_to_the_user() {
    let script = Script {
        page: GamePage::PlayThatNeverGetsReady,
        ..Script::default()
    };

    let report = log_in(script, &hidden());

    assert_eq!(report.message(), "Logged in, PressPlay");
    assert_eq!(report.handed_back(), HandBack::Shown);
}

#[test]
fn a_game_that_never_starts_is_left_to_the_user() {
    let script = Script {
        starts_game_after_press: None,
        ..Script::default()
    };

    let report = log_in(script, &hidden());

    assert_eq!(report.message(), "Logged in, GameNotStarted");
    assert!(report.took >= GAME_START_PATIENCE);
    assert_eq!(report.handed_back(), HandBack::Shown);
}

// ---- Logins that fail ---------------------------------------------------------------------------

#[test]
fn wrong_credentials_fail_at_once() {
    let script = Script {
        answers: vec![Answer::Refuse(WRONG)],
        ..Script::default()
    };

    let report = log_in(script, &hidden());

    assert_eq!(report.message(), "the username or password is wrong");
    assert_eq!(report.count(Act::Submit), 1);
    assert_eq!(report.handed_back(), HandBack::Shown);
}

#[test]
fn a_busy_server_is_asked_again() {
    let script = Script {
        answers: vec![Answer::Refuse(BUSY); 2],
        ..Script::default()
    };

    let report = log_in(script, &hidden());

    assert_eq!(report.message(), "Logged in");
    assert_eq!(report.count(Act::Submit), 3);
}

#[test]
fn a_server_that_stays_busy_is_given_up_on() {
    let script = Script {
        answers: vec![Answer::Refuse(BUSY); 5],
        ..Script::default()
    };

    let report = log_in(script, &hidden());

    assert_eq!(report.message(), "Riot's servers are busy");
    assert_eq!(report.count(Act::Submit), 3);
}

#[test]
fn a_sign_in_without_an_answer_is_repeated() {
    let script = Script {
        answers: vec![Answer::Nothing],
        ..Script::default()
    };

    let report = log_in(script, &hidden());

    assert_eq!(report.message(), "Logged in");
    assert_eq!(report.count(Act::Submit), 2);
}

#[test]
fn a_client_that_never_answers_is_given_up_on() {
    let script = Script {
        answers: vec![Answer::Nothing; 5],
        ..Script::default()
    };

    let report = log_in(script, &hidden());

    assert_eq!(
        report.message(),
        "the Riot Client did not respond to the sign-in"
    );

    assert_eq!(report.count(Act::Submit), 3);
}

/// The error of the first try is still on the form when the second one never reaches the client.
#[test]
fn an_error_from_an_earlier_try_does_not_count_again() {
    let script = Script {
        answers: vec![Answer::Refuse(BUSY), Answer::Nothing],
        ..Script::default()
    };

    let report = log_in(script, &hidden());

    assert_eq!(report.message(), "Logged in");
    assert_eq!(report.count(Act::Submit), 3);
}

#[test]
fn a_client_of_another_account_is_left_alone() {
    let script = Script {
        is_signed_in: true,
        ..Script::default()
    };

    let report = log_in(script, &hidden());

    assert_eq!(
        report.message(),
        "the Riot Client is signed in to another account"
    );

    assert_eq!(report.count(Act::Submit), 0);
}

#[test]
fn nothing_is_touched_when_a_login_can_not_start() {
    let scripts = [
        (
            Script {
                running_game: Some(Product::Valorant),
                ..Script::default()
            },
            "a game is being played: Valorant",
        ),
        (
            Script {
                is_installed: false,
                ..Script::default()
            },
            "the Riot Client was not found",
        ),
        (
            Script {
                is_permitted: false,
                ..Script::default()
            },
            "the system does not let this program control others",
        ),
    ];

    for (script, message) in scripts {
        let report = log_in(script, &hidden());

        assert_eq!(report.message(), message);
        assert_eq!(report.acts, [Act::HandBack(HandBack::Shown)]);
    }
}

// ---- Logins that are stopped --------------------------------------------------------------------

#[test]
fn a_login_can_be_cancelled_at_any_time() {
    let whole = log_in(Script::default(), &hidden()).took;
    let step = Duration::from_millis(300);

    // The very end is left out, since a game that has started is not stopped any more.
    let last = whole.saturating_sub(GAME_START_SETTLE + step).as_millis() / step.as_millis();

    for count in 0..u32::try_from(last).expect("the login is short") {
        let cancel_after = step * count + LOOK_INTERVAL;
        let report = log_in_until(Script::default(), &hidden(), Some(cancel_after));

        assert_eq!(report.message(), "Cancelled", "after {cancel_after:?}");
        assert_eq!(report.handed_back(), HandBack::Shown);
        assert!(report.took <= cancel_after + LOOK_INTERVAL);
    }
}

#[test]
fn cancelling_leaves_an_open_client_running() {
    let script = Script {
        is_open: true,
        ..Script::default()
    };

    let report = log_in_until(script, &hidden(), Some(Duration::from_millis(500)));

    assert_eq!(report.message(), "Cancelled");
    assert_eq!(report.count(Act::Quit), 0);
}

#[test]
fn a_client_that_the_user_opens_is_theirs() {
    // While it signs in, and while it starts the game.
    for seconds in [2, 6] {
        let script = Script {
            user_opens_after: Some(Duration::from_secs(seconds)),
            ..Script::default()
        };

        let report = log_in(script, &hidden());

        assert_eq!(report.message(), "the user opened the Riot Client");
        assert_eq!(report.handed_back(), HandBack::Shown);
    }
}
