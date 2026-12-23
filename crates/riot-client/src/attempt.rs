//! The steps of one login, from start to end.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::client::{CancelToken, HandBack, RiotClient};
use crate::error::Error;
use crate::login::{Credentials, LeftToUser, Options, Outcome};
use crate::timeline::Step;
use crate::watch::{FormWait, FormWatch, PlayStep, PlayWatch, SignInAnswer, SignInWatch};

/// How often to look at the client.
const LOOK_INTERVAL: Duration = Duration::from_millis(100);

/// How long an open client has to show its form before it is restarted instead.
const OPEN_FORM_GRACE: Duration = Duration::from_millis(1500);

/// How long an open client takes to choose the game it was told to.
const TAKEN_OVER_SETTLE: Duration = Duration::from_secs(1);

/// How long a client stays hidden without its form. It may be updating, which the user should see.
const HIDDEN_FORM_PATIENCE: Duration = Duration::from_mins(1);

const BUSY_RETRY_PAUSE: Duration = Duration::from_secs(3);
const MAX_BUSY_RETRIES: u32 = 2;
const MAX_UNANSWERED_RETRIES: u32 = 2;

/// How long a game may take to start after Play was pressed.
const GAME_START_PATIENCE: Duration = Duration::from_mins(1);

/// How long a hidden client is left alone after the game has started.
const GAME_START_SETTLE: Duration = Duration::from_millis(1500);

/// Where the time comes from, so that tests don't have to wait.
pub(crate) trait Clock {
    fn now(&self) -> Instant;
    fn sleep(&self, duration: Duration);
}

/// The real time.
#[derive(Debug)]
pub(crate) struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }

    fn sleep(&self, duration: Duration) {
        std::thread::sleep(duration);
    }
}

/// What a login tells while it is going on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum News {
    Began(Step),

    /// The client is somewhere else than the last time.
    FoundClient(PathBuf),
}

/// Why a login ended early.
enum Stop {
    Cancelled,
    Failed(Error),
}

impl From<Error> for Stop {
    fn from(error: Error) -> Self {
        Self::Failed(error)
    }
}

type Flow<T = ()> = Result<T, Stop>;

/// One login that is going on.
pub(crate) struct Attempt<'a, Client, Time> {
    pub(crate) client: &'a mut Client,
    pub(crate) clock: &'a Time,
    pub(crate) credentials: &'a Credentials,
    pub(crate) options: &'a Options,
    pub(crate) cancel: &'a CancelToken,
    pub(crate) tell: &'a mut dyn FnMut(News),
}

impl<Client: RiotClient, Time: Clock> Attempt<'_, Client, Time> {
    /// Logs in, and leaves the client to the user whatever comes of it.
    pub(crate) fn run(mut self) -> Outcome {
        let outcome = match self.log_in() {
            Ok(left_to_user) => Outcome::Succeeded { left_to_user },
            Err(Stop::Cancelled) => Outcome::Cancelled,
            Err(Stop::Failed(error)) => Outcome::Failed(error),
        };

        self.client.show_progress(&progress_at_end(&outcome));
        self.client.hand_back(hand_back_after(&outcome));
        self.client.disconnect();

        outcome
    }

    fn log_in(&mut self) -> Flow<Option<LeftToUser>> {
        self.begin(Step::StartClient, "Starting the Riot Client");
        if !self.client.is_permitted() {
            return Err(Error::PermissionMissing.into());
        }

        self.prepare_client()?;
        self.wait_for_form()?;
        self.sign_in()?;

        if self.options.starts_game {
            self.start_game()
        } else {
            Ok(None)
        }
    }

    // ---- Starting the client ------------------------------------------------------------------

    fn prepare_client(&mut self) -> Flow {
        if let Some(product) = self.client.running_game() {
            return Err(Error::GameRunning(product).into());
        }

        self.stop_if_asked()?;

        let remembered = self.options.remembered_client.as_deref();
        let executable = self
            .client
            .find(remembered)
            .ok_or(Error::ClientNotFound)
            .inspect_err(|_| tracing::warn!("no Riot Client was found"))?;

        if Some(executable.as_path()) != remembered {
            (self.tell)(News::FoundClient(executable.clone()));
        }

        if self.take_over_open_client(&executable)? {
            Ok(())
        } else {
            self.restart_client(&executable)
        }
    }

    /// Goes on with an open client if it shows its form already, which saves a slow restart.
    fn take_over_open_client(&mut self, executable: &Path) -> Flow<bool> {
        if !self.client.can_be_taken_over() {
            return Ok(false);
        }

        if let Err(error) = self.client.connect() {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "could not look at the open client"
            );

            return Ok(false);
        }

        let deadline = self.clock.now() + OPEN_FORM_GRACE;
        while self.clock.now() < deadline {
            self.stop_if_asked()?;

            if self.client.look().login_form_shown {
                tracing::info!("the open client is on its form, so it is used as it is");
                self.hide_if_wanted();

                if let Err(error) = self.client.launch(executable, self.options.product) {
                    tracing::warn!(
                        error = &error as &dyn std::error::Error,
                        "the open client could not be told which game to choose"
                    );

                    break;
                }

                self.pause(TAKEN_OVER_SETTLE)?;
                return Ok(true);
            }

            self.clock.sleep(LOOK_INTERVAL);
        }

        self.client.disconnect();
        Ok(false)
    }

    fn restart_client(&mut self, executable: &Path) -> Flow {
        self.stop_if_asked()?;
        self.client.quit();
        self.stop_if_asked()?;

        self.client.forget_sign_in();
        self.hide_if_wanted();
        self.client.launch(executable, self.options.product)?;

        if !self.client.is_hidden() {
            self.client.bring_to_front();
        }

        self.stop_if_asked()?;

        Ok(self.client.connect()?)
    }

    fn hide_if_wanted(&mut self) {
        if !self.options.hides_client || self.client.is_hidden() {
            return;
        }

        if self.client.hide(self.options.shows_live_view) {
            tracing::info!("the client stays hidden during the login");
        } else {
            tracing::info!("the client can't be hidden, so the login goes on with it shown");
        }
    }

    // ---- Signing in ---------------------------------------------------------------------------

    /// Waits without a limit, since a client that updates itself first can take very long.
    fn wait_for_form(&mut self) -> Flow {
        self.client.show_progress("Waiting for the sign-in form");
        tracing::info!("waiting for the form");

        let mut watch = FormWatch::default();
        let started = self.clock.now();

        loop {
            let view = self.client.look();

            match watch.observe(&view, self.clock.now()) {
                Some(FormWait::FormShown) => {
                    self.client.watch_for_user();
                    return Ok(());
                }
                Some(FormWait::AlreadySignedIn) => return Err(Error::AlreadySignedIn.into()),
                None => {}
            }

            self.stop_if_asked()?;

            if self.client.is_hidden() && self.clock.now() - started >= HIDDEN_FORM_PATIENCE {
                tracing::info!("the hidden client still has no form, so it is shown");
                self.client.hand_back(HandBack::Shown);
            }

            self.clock.sleep(LOOK_INTERVAL);
        }
    }

    fn sign_in(&mut self) -> Flow {
        let mut busy_retries = 0;
        let mut unanswered_retries = 0;

        loop {
            self.begin(Step::SignIn, "Signing in");

            match self.submit()? {
                SignInAnswer::SignedIn => return Ok(()),
                SignInAnswer::TimedOut => return Err(Error::NoAnswer.into()),

                SignInAnswer::Unanswered => {
                    if unanswered_retries == MAX_UNANSWERED_RETRIES {
                        return Err(Error::NoAnswer.into());
                    }

                    unanswered_retries += 1;
                    tracing::info!(retry = unanswered_retries, "no answer, so signing in again");
                }

                SignInAnswer::Refused(words) => {
                    let error = Error::from_riot(&words);
                    tracing::warn!(words, "the client refused the sign-in");

                    if !matches!(error, Error::RiotBusy) || busy_retries == MAX_BUSY_RETRIES {
                        return Err(error.into());
                    }

                    busy_retries += 1;
                    tracing::info!(retry = busy_retries, "Riot is busy, so trying again soon");
                    self.pause(BUSY_RETRY_PAUSE)?;
                }
            }
        }
    }

    /// Submits the form once, and waits for what comes of it.
    fn submit(&mut self) -> Flow<SignInAnswer> {
        let before = self.client.look();
        let Credentials { username, password } = self.credentials;
        let is_submitted = self.client.fill_and_submit(username, password);

        self.stop_if_asked()?;
        if !is_submitted {
            return Ok(SignInAnswer::Unanswered);
        }

        let mut watch = SignInWatch::new(before, self.clock.now());
        loop {
            let view = self.client.look();
            self.stop_if_asked()?;

            if let Some(answer) = watch.observe(&view, self.clock.now()) {
                return Ok(answer);
            }

            self.clock.sleep(LOOK_INTERVAL);
        }
    }

    // ---- Starting the game --------------------------------------------------------------------

    fn start_game(&mut self) -> Flow<Option<LeftToUser>> {
        self.begin(Step::StartGame, "Starting the game");

        let mut watch = PlayWatch::new(self.clock.now());
        let mut waiting_since = None;

        loop {
            self.stop_if_asked()?;

            // A hidden client freezes when it is minimized while it still starts the game.
            if self.client.is_hidden() && self.client.has_game_started() {
                tracing::info!("the game has started");
                let _ = self.pause(GAME_START_SETTLE);
                return Ok(None);
            }

            let view = self.client.look();
            let now = self.clock.now();

            match watch.observe(&view, now) {
                PlayStep::Wait => {}

                PlayStep::Press => {
                    tracing::info!(press = watch.presses(), "pressing Play");
                    self.client.press_play();
                }

                PlayStep::Pressed if !self.client.is_hidden() => return Ok(None),
                PlayStep::Pressed => {
                    let since = *waiting_since.get_or_insert(now);
                    if now - since >= GAME_START_PATIENCE {
                        tracing::warn!("Play was pressed, but no game has started");
                        return Ok(Some(LeftToUser::GameNotStarted));
                    }
                }

                PlayStep::UpdateNeeded => {
                    tracing::info!("the game needs an update first");
                    return Ok(Some(LeftToUser::UpdateNeeded));
                }

                PlayStep::NotFound => {
                    tracing::warn!("Play never became ready");
                    return Ok(Some(LeftToUser::PressPlay));
                }

                PlayStep::LoginError(words) => {
                    tracing::warn!(words, "the client went back to its form");
                    return Err(Error::from_riot(&words).into());
                }
            }

            self.clock.sleep(LOOK_INTERVAL);
        }
    }

    // ---- Helpers ------------------------------------------------------------------------------

    fn begin(&mut self, step: Step, progress: &str) {
        tracing::info!(?step, "login goes on");
        self.client.show_progress(progress);
        (self.tell)(News::Began(step));
    }

    fn stop_if_asked(&self) -> Flow {
        if self.cancel.is_cancelled() {
            return Err(Stop::Cancelled);
        }

        if self.client.was_opened_by_user() {
            return Err(Error::OpenedByUser.into());
        }

        Ok(())
    }

    fn pause(&self, duration: Duration) -> Flow {
        let end = self.clock.now() + duration;

        while self.clock.now() < end {
            self.stop_if_asked()?;
            self.clock.sleep(LOOK_INTERVAL);
        }

        self.stop_if_asked()
    }
}

/// The client is only out of the way when nothing is left to do in it.
fn hand_back_after(outcome: &Outcome) -> HandBack {
    match outcome {
        Outcome::Succeeded { left_to_user: None } => HandBack::Minimized,
        _ => HandBack::Shown,
    }
}

fn progress_at_end(outcome: &Outcome) -> String {
    match outcome {
        Outcome::Succeeded { left_to_user: None } => "Done".to_owned(),
        Outcome::Succeeded {
            left_to_user: Some(left),
        } => format!("Done, but left to the user: {left:?}"),
        Outcome::Failed(error) => format!("Failed: {error}"),
        Outcome::Cancelled => "Cancelled".to_owned(),
    }
}

#[cfg(test)]
mod tests;
