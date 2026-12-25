//! Logging in with an account: which login is going on, which one waits, and what comes of them.

use std::time::Instant;

use pgui::prelude::*;
use riot_client::{Credentials, Error, Login, Options, Outcome, Timeline};
use zeroize::Zeroizing;

use super::{Pulsar, unix_now};
use crate::accounts::AccountId;
use crate::accounts::games::Game;
use crate::accounts::library::Library;
use crate::demo::Rehearsal;
use crate::logging::masked;
use crate::screens::login_card::{LoginState, LoginView};

/// An account and the game to open with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Target {
    pub(super) account: AccountId,
    pub(super) game: Game,
}

/// The logins that were asked for. Only one at a time can use the Riot Client.
#[derive(Debug, Default)]
pub(super) struct Logins {
    /// The account and game of the open card.
    shown: Option<Target>,

    current: Option<Current>,

    /// Starts once the current login has stopped.
    queued: Option<Target>,

    /// The number of rehearsed logins, since each of those ends in another way.
    rehearsals: usize,
}

/// The login that uses the Riot Client, or did last.
#[derive(Debug)]
struct Current {
    target: Target,
    work: Work,

    /// When it ended, in Unix seconds.
    ended_at: Option<i64>,

    /// Whether the app has taken in what came of it.
    is_settled: bool,

    /// The game and username that identify the account after the vault was locked.
    account_while_locked: Option<(Game, String)>,
}

#[derive(Debug)]
enum Work {
    Real(Login),
    Rehearsed(Rehearsal),
}

impl Work {
    fn poll(&mut self) -> Option<&Outcome> {
        match self {
            Self::Real(login) => login.poll(),
            Self::Rehearsed(rehearsal) => rehearsal.poll(Instant::now()),
        }
    }

    fn cancel(&mut self) {
        match self {
            Self::Real(login) => login.cancel(),
            Self::Rehearsed(rehearsal) => rehearsal.cancel(),
        }
    }

    fn timeline(&self) -> Timeline {
        match self {
            Self::Real(login) => login.timeline(),
            Self::Rehearsed(rehearsal) => rehearsal.timeline(),
        }
    }
}

impl Logins {
    /// Opens the card for `target` and stops the login that is going on, if there is one. Returns
    /// whether the new one can start right away.
    fn request(&mut self, target: Target) -> bool {
        self.shown = Some(target);
        self.queued = None;

        let Some(current) = self.running() else {
            self.current = None;
            return true;
        };

        current.work.cancel();
        self.queued = Some(target);
        false
    }

    /// Whether a login is going on, even if its card is closed.
    pub(super) fn is_running(&self) -> bool {
        self.current
            .as_ref()
            .is_some_and(|current| current.ended_at.is_none())
    }

    /// The current login, unless it has ended.
    fn running(&mut self) -> Option<&mut Current> {
        self.current
            .as_mut()
            .filter(|current| current.ended_at.is_none())
    }

    fn begin(&mut self, target: Target, work: Work) {
        self.current = Some(Current {
            target,
            work,
            ended_at: None,
            is_settled: false,
            account_while_locked: None,
        });
    }

    /// Closes the card, and stops the login if it is still going on.
    pub(super) fn leave(&mut self) {
        self.shown = None;
        self.queued = None;

        match self.running() {
            Some(current) => current.work.cancel(),
            None => self.current = None,
        }
    }

    /// Notices when the current login ends.
    fn poll(&mut self) {
        if let Some(current) = self.running()
            && current.work.poll().is_some()
        {
            current.ended_at = Some(unix_now());
        }
    }

    /// The login that waited, once the one before it has ended.
    fn take_next(&mut self) -> Option<Target> {
        if self.running().is_some() {
            return None;
        }

        self.queued.take()
    }

    pub(super) fn is_card_open(&self) -> bool {
        self.shown.is_some()
    }

    /// The contents of the card.
    pub(super) fn view(&mut self, starts_game: bool) -> Option<LoginView> {
        let shown = self.shown?;

        let (timeline, state) = match &mut self.current {
            Some(current) if self.queued.is_none() => {
                let state = LoginState::of(current.work.poll());
                (current.work.timeline(), state)
            }
            _ => (Timeline::new(starts_game), LoginState::Running),
        };

        Some(LoginView {
            account: shown.account,
            game: shown.game,
            timeline,
            state,
        })
    }

    /// Prepares for the accounts to go away while the vault is locked. A login that is going on
    /// keeps going, since the user has already asked for it.
    pub(super) fn hide_accounts(&mut self, library: &Library) {
        if self.queued.take().is_some() || self.running().is_none() {
            self.shown = None;
        }

        if let Some(current) = self.running() {
            let id = current.target.account;
            current.account_while_locked = library
                .home_of(id)
                .zip(library.get(id))
                .map(|(home, account)| (home, account.username.clone()));
        }
    }

    /// Finds the account of the current login again in a vault that was just opened.
    pub(super) fn find_account_again(&mut self, library: &Library) {
        let Some(current) = &mut self.current else {
            return;
        };

        let found = current
            .account_while_locked
            .take()
            .and_then(|(home, username)| {
                library
                    .belonging_to(home)
                    .iter()
                    .find(|account| account.username == username)
            });

        if let Some(account) = found {
            current.target.account = account.id;
            self.shown = self.shown.and(Some(current.target));
        } else {
            current.is_settled = true;
            self.shown = None;
        }
    }
}

impl Pulsar {
    /// Logs in with an account, and shows how that goes.
    pub(super) fn log_in(&mut self, ctx: &mut Context, target: Target) {
        if self.vault.key.is_none() || self.vault.library.get(target.account).is_none() {
            return;
        }

        ctx.close_popup();
        ctx.clear_focus();
        self.screens.account_search.close();
        self.screens.about.close();
        self.shows_settings = false;

        if self.logins.request(target) {
            self.start_login(target);
        }
    }

    pub(super) fn retry_login(&mut self, ctx: &mut Context) {
        if let Some(target) = self.logins.shown {
            self.log_in(ctx, target);
        }
    }

    fn start_login(&mut self, target: Target) {
        let Some(account) = self.vault.library.get(target.account) else {
            self.logins.leave();
            return;
        };

        let work = if self.adds_demo_accounts {
            let rehearsal = Rehearsal::new(self.logins.rehearsals, self.settings.launch_game);
            self.logins.rehearsals += 1;

            Work::Rehearsed(rehearsal)
        } else {
            tracing::info!(
                account = masked(&account.username),
                game = target.game.title(),
                "logging in"
            );

            let credentials = Credentials {
                username: account.username.clone(),
                password: Zeroizing::new(account.password.expose().to_owned()),
            };

            let waker = self.waker.clone();

            Work::Real(Login::start(
                credentials,
                self.login_options(target.game),
                move || {
                    waker.wake();
                },
            ))
        };

        self.logins.begin(target, work);
    }

    fn login_options(&self, game: Game) -> Options {
        let client = &self.settings.riot_client_path;

        Options {
            product: game.product(),
            starts_game: self.settings.launch_game,
            hides_client: self.settings.hide_riot_client,
            shows_live_view: self.settings.live_view,
            remembered_client: (!client.is_empty()).then(|| client.into()),
        }
    }

    /// Goes on with the logins, and takes in what came of the one that ended.
    pub(super) fn follow_logins(&mut self) {
        self.logins.poll();

        // What came of it waits for the vault, which is where it is kept.
        if self.vault.key.is_none() {
            return;
        }

        self.settle_login();

        if let Some(target) = self.logins.take_next() {
            self.start_login(target);
        }
    }

    fn settle_login(&mut self) {
        let is_watched = self.logins.is_card_open() && self.logins.queued.is_none();
        let Some(current) = &mut self.logins.current else {
            return;
        };

        let Some(ended_at) = current.ended_at.filter(|_| !current.is_settled) else {
            return;
        };

        current.is_settled = true;

        let target = current.target;
        if let Work::Real(login) = &current.work
            && let Some(client) = login.found_client()
        {
            self.settings.riot_client_path = client.to_string_lossy().into_owned();
        }

        match current.work.poll() {
            Some(Outcome::Succeeded { .. }) => {
                if let Some(account) = self.vault.library.get_mut(target.account) {
                    account.last_played[target.game.index()] = ended_at;
                }

                self.request_save();
            }
            Some(Outcome::Failed(Error::ClientNotFound)) if is_watched => {
                self.client_search.ask_and_log_in(target);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::Secret;
    use crate::accounts::games::GameSet;
    use crate::accounts::library::AccountDetails;

    fn library_with(usernames: &[&str]) -> Library {
        let mut library = Library::default();

        for username in usernames {
            let details = AccountDetails {
                username: (*username).to_owned(),
                password: Secret::from("password"),
                note: String::new(),
                region: String::new(),
                riot_id: String::new(),
                shown_in: GameSet::default(),
            };

            library.add(Game::League, details).expect("there is room");
        }

        library
    }

    fn target(library: &Library, row: usize) -> Target {
        Target {
            account: library.belonging_to(Game::League)[row].id,
            game: Game::League,
        }
    }

    fn begin(logins: &mut Logins, target: Target) {
        assert!(logins.request(target));
        logins.begin(target, Work::Rehearsed(Rehearsal::new(0, true)));
        logins.poll();
    }

    fn state(logins: &mut Logins) -> Option<LoginState> {
        logins.view(true).map(|view| view.state)
    }

    #[test]
    fn another_login_waits_until_the_first_has_stopped() {
        let library = library_with(&["ada", "grace"]);
        let (first, second) = (target(&library, 0), target(&library, 1));
        let mut logins = Logins::default();
        begin(&mut logins, first);

        assert!(!logins.request(second));
        assert_eq!(logins.take_next(), None);
        assert_eq!(state(&mut logins), Some(LoginState::Running));

        logins.poll();
        assert_eq!(logins.take_next(), Some(second));
        assert_eq!(logins.take_next(), None);
    }

    #[test]
    fn leaving_stops_the_login_and_what_waits_behind_it() {
        let library = library_with(&["ada", "grace"]);
        let mut logins = Logins::default();
        begin(&mut logins, target(&library, 0));
        logins.request(target(&library, 1));

        logins.leave();
        assert!(!logins.is_card_open());

        logins.poll();
        assert!(logins.running().is_none());
        assert_eq!(logins.take_next(), None);
    }

    #[test]
    fn a_login_that_ended_stays_on_the_card_until_the_user_leaves() {
        let library = library_with(&["ada"]);
        let target = target(&library, 0);
        let mut logins = Logins::default();
        logins.request(target);
        logins.begin(target, Work::Rehearsed(Rehearsal::instant()));

        for _ in 0..10 {
            logins.poll();
        }

        assert_eq!(state(&mut logins), Some(LoginState::Succeeded));

        logins.leave();
        assert_eq!(state(&mut logins), None);
    }

    #[test]
    fn a_login_finds_its_account_again_after_the_vault_was_locked() {
        let library = library_with(&["ada", "grace"]);
        let mut logins = Logins::default();
        begin(&mut logins, target(&library, 1));
        logins.hide_accounts(&library);

        // The vault is read anew, so the account can have another id.
        let library = library_with(&["edsger", "ada", "grace"]);
        logins.find_account_again(&library);

        let view = logins.view(true).expect("the login goes on");
        assert_eq!(view.account, target(&library, 2).account);
    }

    #[test]
    fn a_card_about_a_deleted_account_closes() {
        let library = library_with(&["ada"]);
        let mut logins = Logins::default();
        begin(&mut logins, target(&library, 0));

        logins.hide_accounts(&library);
        logins.find_account_again(&library_with(&["grace"]));

        assert!(!logins.is_card_open());
    }

    #[test]
    fn a_finished_card_does_not_come_back_after_a_lock() {
        let library = library_with(&["ada"]);
        let target = target(&library, 0);
        let mut logins = Logins::default();
        logins.request(target);
        logins.begin(target, Work::Rehearsed(Rehearsal::instant()));
        for _ in 0..10 {
            logins.poll();
        }

        logins.hide_accounts(&library);
        assert!(!logins.is_card_open());
    }
}
