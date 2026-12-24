//! The threads that answer lookups.

use std::collections::VecDeque;
use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use http_client::Client;

use crate::ranks::error::{Error, Result};
use crate::ranks::lookup::{Finding, Lookup};
use crate::ranks::opgg;
use crate::storage::ProfilePictures;

const MAX_WORKERS: usize = 4;

/// The delay for every lookup after OP.GG said it is busy.
const COOLDOWN: Duration = Duration::from_mins(1);

/// The outcome of a lookup.
#[derive(Debug)]
pub(crate) struct Answer {
    pub(crate) lookup: Lookup,
    pub(crate) finding: Result<Finding>,
}

/// Answers lookups in the background.
///
/// Dropping it stops the threads after the lookup they are on, without waiting for them.
#[derive(Debug)]
pub(crate) struct RankService {
    shared: Arc<Shared>,
}

/// Finds out about one player.
type Ask = dyn Fn(&Lookup) -> Result<Finding> + Send + Sync;

/// The state shared by the app and the threads.
struct Shared {
    state: Mutex<State>,

    /// Rings when there is something to do, or when it is time to stop.
    bell: Condvar,
    ask: Box<Ask>,
    wake: Box<dyn Fn() + Send + Sync>,
    cooldown: Duration,
}

#[derive(Debug, Default)]
struct State {
    waiting: VecDeque<Lookup>,
    in_progress: Vec<Lookup>,
    answers: Vec<Answer>,
    workers: usize,
    paused_until: Option<Instant>,
    is_closing: bool,
}

impl RankService {
    /// A service that keeps profile pictures in `pictures`, and calls `wake` from another thread
    /// whenever there is an answer.
    pub(crate) fn new(
        user_agent: &str,
        pictures: ProfilePictures,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        let client = Client::new(user_agent);
        let ask = move |lookup: &Lookup| opgg::look_up(&client, &pictures, lookup);

        Self::asking(ask, COOLDOWN, wake)
    }

    fn asking(
        ask: impl Fn(&Lookup) -> Result<Finding> + Send + Sync + 'static,
        cooldown: Duration,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        Self {
            shared: Arc::new(Shared {
                state: Mutex::default(),
                bell: Condvar::new(),
                ask: Box::new(ask),
                wake: Box::new(wake),
                cooldown,
            }),
        }
    }

    /// Looks a player up as soon as a thread is free. One that is being looked up already is not
    /// asked about twice.
    pub(crate) fn request(&self, lookup: Lookup) {
        let mut state = self.shared.state();
        if state.waiting.contains(&lookup) || state.in_progress.contains(&lookup) {
            return;
        }

        state.waiting.push_back(lookup);

        let wanted = state.waiting.len() + state.in_progress.len();
        if state.workers < wanted.min(MAX_WORKERS) {
            let shared = Arc::clone(&self.shared);
            let started = thread::Builder::new()
                .name("ranks".to_owned())
                .spawn(move || shared.work());

            match started {
                Ok(_) => state.workers += 1,
                Err(error) => tracing::error!(%error, "could not start a thread for ranks"),
            }
        }

        // Without any thread the lookup would wait forever, and look like it is going on.
        if state.workers == 0 {
            state.waiting.clear();
        }

        drop(state);
        self.shared.bell.notify_one();
    }

    /// Drops everything that was not answered or not taken yet, such as when the vault is locked.
    pub(crate) fn forget_pending(&self) {
        let mut state = self.shared.state();
        state.waiting.clear();
        state.answers.clear();
    }

    /// The answers since the last call.
    pub(crate) fn take_answers(&self) -> Vec<Answer> {
        std::mem::take(&mut self.shared.state().answers)
    }

    /// Whether anything is being looked up.
    pub(crate) fn is_busy(&self) -> bool {
        let state = self.shared.state();
        !state.waiting.is_empty() || !state.in_progress.is_empty()
    }
}

impl Drop for RankService {
    fn drop(&mut self) {
        self.shared.state().is_closing = true;
        self.shared.bell.notify_all();
    }
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Answers one lookup after the other until the service is dropped.
    fn work(&self) {
        while let Some(lookup) = self.next() {
            let finding = catch_unwind(AssertUnwindSafe(|| (self.ask)(&lookup)))
                .unwrap_or(Err(Error::Unanswerable));

            self.finish(lookup, finding);
            (self.wake)();
        }
    }

    /// Waits for a lookup. Returns nothing once the service is dropped.
    fn next(&self) -> Option<Lookup> {
        let mut state = self.state();

        loop {
            if state.is_closing {
                return None;
            }

            let pause = state
                .paused_until
                .map(|end| end.saturating_duration_since(Instant::now()))
                .filter(|pause| !pause.is_zero());

            if let Some(pause) = pause {
                let (woken, _) = self
                    .bell
                    .wait_timeout(state, pause)
                    .unwrap_or_else(PoisonError::into_inner);

                state = woken;
            } else if let Some(lookup) = state.waiting.pop_front() {
                state.in_progress.push(lookup.clone());
                return Some(lookup);
            } else {
                state = self
                    .bell
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner);
            }
        }
    }

    fn finish(&self, lookup: Lookup, finding: Result<Finding>) {
        let mut state = self.state();

        if matches!(finding, Err(Error::Busy)) {
            state.paused_until = Some(Instant::now() + self.cooldown);
        }

        state.in_progress.retain(|other| *other != lookup);
        state.answers.push(Answer { lookup, finding });
    }
}

impl fmt::Debug for Shared {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Shared")
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{self, Receiver, Sender};

    use crate::accounts::games::RankedGame;

    use super::*;

    const PATIENCE: Duration = Duration::from_secs(10);

    /// A service whose lookups wait until the test answers them.
    struct Bench {
        service: RankService,
        asked: Receiver<String>,
        answer: Sender<Result<Finding>>,
        woken: Receiver<()>,
    }

    impl Bench {
        fn new(cooldown: Duration) -> Self {
            let (ask, asked) = mpsc::channel();
            let (answer, answers) = mpsc::channel();
            let (wake, woken) = mpsc::channel();
            let answers = Mutex::new(answers);

            let service = RankService::asking(
                move |lookup| {
                    ask.send(lookup.riot_id.clone()).expect("the test runs");
                    let answers = answers.lock().expect("no test fails in here");
                    answers.recv().unwrap_or(Err(Error::Unanswerable))
                },
                cooldown,
                move || {
                    let _ = wake.send(());
                },
            );

            Self {
                service,
                asked,
                answer,
                woken,
            }
        }

        fn asked(&self) -> String {
            self.asked.recv_timeout(PATIENCE).expect("a lookup starts")
        }

        fn answer(&self, finding: Result<Finding>) {
            self.answer.send(finding).expect("a thread waits");
            self.woken.recv_timeout(PATIENCE).expect("it is answered");
        }
    }

    fn lookup(riot_id: &str) -> Lookup {
        Lookup {
            riot_id: riot_id.to_owned(),
            region: "EUW".to_owned(),
            game: RankedGame::League,
        }
    }

    #[test]
    fn the_same_player_is_asked_about_once() {
        let bench = Bench::new(COOLDOWN);
        bench.service.request(lookup("Ada#EUW"));
        assert_eq!(bench.asked(), "Ada#EUW");
        bench.service.request(lookup("Ada#EUW"));
        assert!(bench.service.is_busy());

        bench.answer(Ok(Finding::Nobody));
        assert!(!bench.service.is_busy());

        let answers = bench.service.take_answers();
        assert_eq!(answers.len(), 1);
        assert_eq!(answers[0].lookup, lookup("Ada#EUW"));
        assert!(bench.service.take_answers().is_empty());
    }

    #[test]
    fn everything_waits_while_opgg_is_busy() {
        const COOLDOWN: Duration = Duration::from_millis(200);

        let bench = Bench::new(COOLDOWN);
        bench.service.request(lookup("Ada#EUW"));
        bench.asked();

        let start = Instant::now();
        bench.answer(Err(Error::Busy));
        bench.service.request(lookup("Grace#EUW"));

        assert_eq!(bench.asked(), "Grace#EUW");
        assert!(start.elapsed() >= COOLDOWN);
    }

    #[test]
    fn what_is_forgotten_is_not_asked() {
        let bench = Bench::new(COOLDOWN);
        for index in 0..MAX_WORKERS + 3 {
            bench.service.request(lookup(&format!("Ada#{index}")));
        }

        for _ in 0..MAX_WORKERS {
            bench.asked();
        }

        bench.service.forget_pending();
        for _ in 0..MAX_WORKERS {
            bench.answer(Ok(Finding::Nobody));
        }

        assert!(!bench.service.is_busy());
        assert!(bench.asked.try_recv().is_err());
    }

    #[test]
    fn a_lookup_that_panics_does_not_stop_the_others() {
        let (wake, woken) = mpsc::channel();
        let service = RankService::asking(
            |lookup| {
                assert_ne!(lookup.riot_id, "Bad#EUW", "this one is meant to fail");
                Ok(Finding::Nobody)
            },
            COOLDOWN,
            move || {
                let _ = wake.send(());
            },
        );

        for riot_id in ["Bad#EUW", "Ada#EUW"] {
            service.request(lookup(riot_id));
            woken.recv_timeout(PATIENCE).expect("it is answered");
        }

        let answers = service.take_answers();
        assert!(answers[0].finding.is_err());
        assert!(answers[1].finding.is_ok());
    }
}
