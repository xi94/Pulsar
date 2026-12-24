//! A login that goes on in the background.

use std::fmt;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use zeroize::Zeroizing;

use crate::attempt::{Attempt, News, SystemClock};
use crate::client::{CancelToken, RiotClient};
use crate::error::Error;
use crate::product::Product;
use crate::timeline::{StepState, Timeline};

/// The time a cancelled login gets to stop before it is left on its own.
const CANCEL_GRACE: Duration = Duration::from_secs(5);

/// The time the program waits for a login when it ends.
const EXIT_GRACE: Duration = Duration::from_secs(3);

/// The account to sign in with.
#[derive(Clone)]
pub struct Credentials {
    /// The name to sign in with, which is not the one that others see.
    pub username: String,

    /// The password, which is wiped from memory when it is dropped.
    pub password: Zeroizing<String>,
}

/// Leaves out the username, so that it can't end up in a log.
impl fmt::Debug for Credentials {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Credentials")
            .finish_non_exhaustive()
    }
}

/// The options of a login.
#[derive(Debug, Clone)]
pub struct Options {
    /// The game that the client opens with.
    pub product: Product,

    /// Whether to start the game after signing in.
    pub starts_game: bool,

    /// Whether to keep the client out of sight meanwhile. Not every system can.
    pub hides_client: bool,

    /// Whether to show what a hidden client looks like, for finding out what went wrong.
    pub shows_live_view: bool,

    /// The last known location of the client.
    pub remembered_client: Option<PathBuf>,
}

/// A step left for the user in the client after a successful login.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftToUser {
    /// Play never became ready, so it has to be pressed.
    PressPlay,

    /// The game has to be updated before it can start.
    UpdateNeeded,

    /// Play was pressed, but no game has started.
    GameNotStarted,
}

/// The result of a login.
#[derive(Debug)]
pub enum Outcome {
    #[expect(missing_docs, reason = "described with the outcome")]
    /// The account is signed in, though there may be something `left_to_user`.
    Succeeded { left_to_user: Option<LeftToUser> },

    /// The account is not signed in.
    Failed(Error),

    /// The login was stopped before it was over.
    Cancelled,
}

/// A login that goes on in the background.
///
/// Call [`poll`](Self::poll) in every frame until it returns an [`Outcome`]. Dropping a login
/// cancels it, and waits a moment so that a hidden client is shown again.
///
/// ```no_run
/// use riot_client::{Credentials, Login, Options, Outcome, Product};
/// use zeroize::Zeroizing;
///
/// let credentials = Credentials {
///     username: "ada".to_owned(),
///     password: Zeroizing::new("a long password".to_owned()),
/// };
/// let options = Options {
///     product: Product::LeagueOfLegends,
///     starts_game: true,
///     hides_client: true,
///     shows_live_view: false,
///     remembered_client: None,
/// };
/// let mut login = Login::start(credentials, options, || println!("there is news"));
///
/// // In every frame:
/// match login.poll() {
///     None => println!("still going on"),
///     Some(Outcome::Failed(error)) => println!("{error}"),
///     Some(_) => println!("done"),
/// }
/// ```
#[derive(Debug)]
pub struct Login {
    progress: Arc<Mutex<Progress>>,
    cancel: CancelToken,
    cancelled_at: Option<Instant>,
    answer: Receiver<Outcome>,
    outcome: Option<Outcome>,
}

/// The progress that a running login shares.
#[derive(Debug)]
struct Progress {
    timeline: Timeline,
    found_client: Option<PathBuf>,
}

impl Login {
    /// Starts to log in. `wake` is called from another thread whenever there is something new.
    pub fn start(
        credentials: Credentials,
        options: Options,
        wake: impl Fn() + Send + 'static,
    ) -> Self {
        Self::with_client(credentials, options, wake, crate::system::Client::new)
    }

    /// Logs in with the client that `open` makes. That happens on the thread of the login, since
    /// some clients can't leave the thread they were made on.
    fn with_client<Client: RiotClient>(
        credentials: Credentials,
        options: Options,
        wake: impl Fn() + Send + 'static,
        open: impl FnOnce(CancelToken) -> Client + Send + 'static,
    ) -> Self {
        let cancel = CancelToken::default();
        let progress = Arc::new(Mutex::new(Progress {
            timeline: Timeline::new(options.starts_game),
            found_client: None,
        }));

        let (sender, answer) = mpsc::channel();

        tracing::info!(
            product = ?options.product,
            starts_game = options.starts_game,
            hides_client = options.hides_client,
            "login started"
        );

        let shared = Arc::clone(&progress);
        let token = cancel.clone();
        let work = move || {
            let mut client = open(token.clone());
            let mut tell = |news| {
                take_in(&shared, news);
                wake();
            };

            let outcome = Attempt {
                client: &mut client,
                clock: &SystemClock,
                credentials: &credentials,
                options: &options,
                cancel: &token,
                tell: &mut tell,
            }
            .run();

            let _ = sender.send(outcome);
            wake();
        };

        // Without a thread the sender is gone, which reads as a login that broke off.
        if let Err(error) = thread::Builder::new().name("login".to_owned()).spawn(work) {
            tracing::error!(%error, "could not start a thread for the login");
        }

        Self {
            progress,
            cancel,
            cancelled_at: None,
            answer,
            outcome: None,
        }
    }

    /// Returns the result once the login has ended.
    pub fn poll(&mut self) -> Option<&Outcome> {
        if self.outcome.is_none()
            && let Some(outcome) = self.take_answer()
        {
            tracing::info!(?outcome, "login ended");
            let state = match &outcome {
                Outcome::Succeeded { left_to_user: None } => StepState::Done,
                Outcome::Succeeded { .. } => StepState::LeftToUser,
                Outcome::Failed(_) | Outcome::Cancelled => StepState::Failed,
            };

            lock(&self.progress).timeline.finish(state, Instant::now());
            self.outcome = Some(outcome);
        }

        self.outcome.as_ref()
    }

    /// Stops the login. It can take a moment until [`poll`](Self::poll) says that it has ended.
    pub fn cancel(&mut self) {
        if self.outcome.is_some() || self.cancelled_at.is_some() {
            return;
        }

        tracing::info!("login cancelled");
        self.cancel.cancel();
        self.cancelled_at = Some(Instant::now());
    }

    /// The steps so far, with their times.
    pub fn timeline(&self) -> Timeline {
        lock(&self.progress).timeline.clone()
    }

    /// The location of the client, if it differs from the last known one.
    pub fn found_client(&self) -> Option<PathBuf> {
        lock(&self.progress).found_client.clone()
    }

    fn take_answer(&self) -> Option<Outcome> {
        match self.answer.try_recv() {
            Ok(outcome) => Some(outcome),
            Err(TryRecvError::Disconnected) => Some(Outcome::Failed(Error::Interrupted)),
            Err(TryRecvError::Empty) => {
                let is_ignored = self
                    .cancelled_at
                    .is_some_and(|cancelled_at| cancelled_at.elapsed() >= CANCEL_GRACE);

                is_ignored.then(|| {
                    tracing::warn!("the login ignores that it was cancelled, so it is left alone");
                    Outcome::Cancelled
                })
            }
        }
    }
}

impl Drop for Login {
    fn drop(&mut self) {
        self.cancel.cancel();

        if self.outcome.is_none() {
            let _ = self.answer.recv_timeout(EXIT_GRACE);
        }
    }
}

fn take_in(progress: &Mutex<Progress>, news: News) {
    let mut progress = lock(progress);

    match news {
        News::Began(step) => progress.timeline.begin(step, Instant::now()),
        News::FoundClient(client) => progress.found_client = Some(client),
    }
}

fn lock(progress: &Mutex<Progress>) -> MutexGuard<'_, Progress> {
    progress.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::client::HandBack;
    use crate::error::Result;
    use crate::timeline::Step;
    use crate::watch::ClientView;

    const INSTALLED: &str = "Riot Client/RiotClientServices.exe";
    const PATIENCE: Duration = Duration::from_secs(5);

    /// A client that opens but never shows its form, so a login waits for it.
    struct EndlessClient {
        is_installed: bool,
        handed_back: mpsc::Sender<HandBack>,
    }

    impl RiotClient for EndlessClient {
        fn running_game(&mut self) -> Option<Product> {
            None
        }

        fn find(&mut self, _remembered: Option<&Path>) -> Option<PathBuf> {
            self.is_installed.then(|| INSTALLED.into())
        }

        fn quit(&mut self) {}

        fn forget_sign_in(&mut self) {}

        fn launch(&mut self, _executable: &Path, _product: Product) -> Result<()> {
            Ok(())
        }

        fn bring_to_front(&mut self) {}

        fn connect(&mut self) -> Result<()> {
            Ok(())
        }

        fn disconnect(&mut self) {}

        fn look(&mut self) -> ClientView {
            ClientView::default()
        }

        fn fill_and_submit(&mut self, _username: &str, _password: &str) -> bool {
            false
        }

        fn press_play(&mut self) {}

        fn hand_back(&mut self, how: HandBack) {
            let _ = self.handed_back.send(how);
        }
    }

    /// A login, and what it tells the outside.
    struct Bench {
        login: Login,
        woken: Receiver<()>,
        handed_back: Receiver<HandBack>,
    }

    impl Bench {
        fn start(is_installed: bool) -> Self {
            let (sender, handed_back) = mpsc::channel();
            let (login, woken) = start(move |_| EndlessClient {
                is_installed,
                handed_back: sender,
            });

            Self {
                login,
                woken,
                handed_back,
            }
        }
    }

    fn start<Client: RiotClient>(
        open: impl FnOnce(CancelToken) -> Client + Send + 'static,
    ) -> (Login, Receiver<()>) {
        let credentials = Credentials {
            username: "ada".to_owned(),
            password: Zeroizing::new("secret".to_owned()),
        };

        let options = Options {
            product: Product::LeagueOfLegends,
            starts_game: true,
            hides_client: false,
            shows_live_view: false,
            remembered_client: None,
        };

        let (wake, woken) = mpsc::channel();
        let wake = move || {
            let _ = wake.send(());
        };

        (Login::with_client(credentials, options, wake, open), woken)
    }

    /// Polls whenever the login has news, as a program does, until it ends.
    fn outcome_of<'a>(login: &'a mut Login, woken: &Receiver<()>) -> &'a Outcome {
        while login.poll().is_none() {
            // A login that broke off has no more news, but its end can be polled.
            match woken.recv_timeout(PATIENCE) {
                Ok(()) | Err(mpsc::RecvTimeoutError::Disconnected) => {}
                Err(mpsc::RecvTimeoutError::Timeout) => panic!("the login never ends"),
            }
        }

        login.poll().expect("the login has ended")
    }

    #[test]
    fn a_cancelled_login_ends_and_hands_the_client_back() {
        let mut bench = Bench::start(true);
        bench.woken.recv_timeout(PATIENCE).expect("it has begun");
        assert!(bench.login.poll().is_none());

        bench.login.cancel();
        let outcome = outcome_of(&mut bench.login, &bench.woken);
        assert!(matches!(outcome, Outcome::Cancelled));
        assert_eq!(bench.handed_back.try_recv(), Ok(HandBack::Shown));
    }

    #[test]
    fn dropping_a_login_waits_until_the_client_is_handed_back() {
        let bench = Bench::start(true);
        bench.woken.recv_timeout(PATIENCE).expect("it has begun");

        drop(bench.login);
        assert_eq!(bench.handed_back.try_recv(), Ok(HandBack::Shown));
    }

    #[test]
    fn a_login_tells_where_it_found_the_client() {
        let mut bench = Bench::start(true);
        while bench.login.found_client().is_none() {
            bench.woken.recv_timeout(PATIENCE).expect("there is news");
        }

        assert_eq!(bench.login.found_client(), Some(INSTALLED.into()));
        bench.login.cancel();
    }

    #[test]
    fn a_failed_login_says_why_and_at_which_step() {
        let mut bench = Bench::start(false);
        let outcome = outcome_of(&mut bench.login, &bench.woken);
        assert!(matches!(outcome, Outcome::Failed(Error::ClientNotFound)));

        let timeline = bench.login.timeline();
        let first = timeline.steps(Instant::now()).next().expect("a first step");
        assert_eq!(first.step, Step::StartClient);
        assert_eq!(first.state, StepState::Failed);
    }

    #[test]
    fn a_login_that_panics_counts_as_broken_off() {
        let open = |_| -> EndlessClient { panic!("this belongs to the test") };
        let (mut login, woken) = start(open);

        let outcome = outcome_of(&mut login, &woken);
        assert!(matches!(outcome, Outcome::Failed(Error::Interrupted)));
    }
}
