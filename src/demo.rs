//! The `--demo` mode: made-up accounts, and logins that are only rehearsed.

use std::time::{Duration, Instant};

use riot_client::{Error, LeftToUser, Outcome, Step, StepState, Timeline};

use crate::accounts::games::{Game, GameSet};
use crate::accounts::stats::{AccountStats, QueueRank, Tier};
use crate::accounts::{AccountDetails, Accounts, Secret};

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

struct Sample {
    game: Game,
    riot_id: &'static str,
    region: &'static str,
    note: &'static str,

    /// Tier, division, LP, wins and losses.
    rank: Option<(Tier, u8, u16, u32, u32)>,
    level: u32,

    /// Seconds since it was last played.
    played: Option<i64>,
}

#[rustfmt::skip]
const SAMPLES: [Sample; 14] = [
    sample(Game::League, "Starling#EUW1", "EUW", "Main", Some((Tier::Diamond, 2, 64, 212, 181)), 412, Some(95 * MINUTE)),
    sample(Game::League, "Quiet Comet#4412", "EUW", "Ranked duo", Some((Tier::Platinum, 1, 12, 96, 88)), 233, Some(26 * HOUR)),
    sample(Game::League, "Low Orbit#NA1", "NA", "Practice", Some((Tier::Gold, 3, 47, 40, 44)), 118, Some(4 * DAY)),
    sample(Game::League, "Halcyon#0007", "EUNE", "", None, 31, None),
    sample(Game::League, "Red Giant#KR9", "KR", "Friends only", Some((Tier::Master, 1, 318, 301, 262)), 655, Some(11 * DAY)),
    sample(Game::League, "Parallax#EUW2", "EUW", "Smurf", Some((Tier::Silver, 1, 88, 22, 17)), 64, Some(12 * DAY)),
    sample(Game::League, "Event Horizon#1999", "NA", "", Some((Tier::Bronze, 2, 5, 14, 19)), 47, Some(7 * HOUR)),
    sample(Game::League, "Kuiper#BELT", "OCE", "Tournament", Some((Tier::Emerald, 4, 0, 150, 141)), 301, Some(30 * HOUR)),
    sample(Game::League, "Perihelion#3141", "EUW", "", Some((Tier::Challenger, 1, 1204, 361, 252)), 780, Some(3 * HOUR)),
    sample(Game::League, "Aphelion#2718", "EUNE", "Alt", None, 12, Some(40 * DAY)),
    sample(Game::Tactics, "Lagrange#L4", "EUW", "Main", Some((Tier::Gold, 1, 92, 77, 61)), 140, Some(40 * MINUTE)),
    sample(Game::Tactics, "Roche Limit#8080", "NA", "", Some((Tier::Silver, 3, 30, 18, 25)), 52, Some(50 * HOUR)),
    sample(Game::Valorant, "Night Shift#VLR", "EUW", "Main", Some((Tier::Ascendant, 2, 41, 34, 28)), 88, Some(5 * HOUR)),
    sample(Game::Valorant, "Solar Wind#9001", "NA", "", Some((Tier::Gold, 3, 77, 12, 15)), 41, None),
];

const fn sample(
    game: Game,
    riot_id: &'static str,
    region: &'static str,
    note: &'static str,
    rank: Option<(Tier, u8, u16, u32, u32)>,
    level: u32,
    played: Option<i64>,
) -> Sample {
    Sample {
        game,
        riot_id,
        region,
        note,
        rank,
        level,
        played,
    }
}

/// Adds the ones that `accounts` does not have yet. Returns how many there were.
pub(crate) fn add_accounts(accounts: &mut Accounts, now: i64) -> usize {
    SAMPLES
        .iter()
        .filter(|sample| {
            let is_known = accounts
                .all()
                .any(|(_, account)| account.riot_id == sample.riot_id);

            !is_known && add(accounts, sample, now)
        })
        .count()
}

fn add(accounts: &mut Accounts, sample: &Sample, now: i64) -> bool {
    let (name, tag) = sample
        .riot_id
        .split_once('#')
        .unwrap_or((sample.riot_id, ""));

    let details = AccountDetails {
        username: name.to_lowercase().replace(' ', "_"),
        password: Secret::new(format!("demo-{tag}")),
        note: sample.note.to_owned(),
        region: sample.region.to_owned(),
        riot_id: sample.riot_id.to_owned(),
        shown_in: GameSet::default(),
    };

    let Ok(id) = accounts.add(sample.game, details) else {
        return false;
    };

    let Some(account) = accounts.get_mut(id) else {
        return false;
    };

    let last_played = sample.played.map(|ago| now - ago);
    account.last_played[sample.game.index()] = last_played.unwrap_or(0);

    let rank = sample.rank.map_or_else(QueueRank::default, |rank| {
        let (tier, division, lp, wins, losses) = rank;
        QueueRank {
            tier,
            division,
            lp,
            wins,
            losses,
        }
    });

    if sample.game == Game::Valorant {
        account.stats.valorant.rank = rank;
        account.stats.valorant.level = sample.level;
        account.stats.valorant.fetched_at = now;
        return true;
    }

    account.stats.level = sample.level;
    account.stats.fetched_at = now;
    if sample.game == Game::Tactics {
        account.stats.tft = rank;
        account.stats.has_tft_ranks = true;
    } else {
        account.stats.solo = rank;
    }

    account
        .stats
        .follow_decay(&AccountStats::default(), |_| last_played, now);

    true
}

/// Stands in for a login. Nobody can sign in with a made-up account, and trying to would sign the
/// user out of the Riot Client.
#[derive(Debug)]
pub(crate) struct Rehearsal {
    timeline: Timeline,
    starts_game: bool,
    script: Script,

    /// The duration of every step.
    pace: Duration,

    /// The step that goes on, and when it is over.
    running: Option<(Step, Instant)>,
    is_cancelled: bool,
    outcome: Option<Outcome>,
}

/// The ending of a rehearsed login.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Script {
    Success,
    WrongPassword,
    UpdateNeeded,
    AlreadySignedIn,
    NoPermission,
}

impl Script {
    const ALL: [Self; 5] = [
        Self::Success,
        Self::WrongPassword,
        Self::UpdateNeeded,
        Self::AlreadySignedIn,
        Self::NoPermission,
    ];

    /// The result of the login if it ends with `step`.
    fn outcome_after(self, step: Step, is_last: bool) -> Option<Outcome> {
        match (self, step) {
            (Self::NoPermission, Step::StartClient) => {
                Some(Outcome::Failed(Error::PermissionMissing))
            }
            (Self::WrongPassword, Step::SignIn) => Some(Outcome::Failed(Error::WrongCredentials)),
            (Self::AlreadySignedIn, Step::SignIn) => Some(Outcome::Failed(Error::AlreadySignedIn)),
            (Self::UpdateNeeded, Step::StartGame) => Some(Outcome::Succeeded {
                left_to_user: Some(LeftToUser::UpdateNeeded),
            }),
            _ => is_last.then_some(Outcome::Succeeded { left_to_user: None }),
        }
    }
}

impl Rehearsal {
    /// The rehearsal after `earlier` others. Each one ends in another way, so that all of them can
    /// be seen by logging in a few times.
    pub(crate) fn new(earlier: usize, starts_game: bool) -> Self {
        const PACE: Duration = Duration::from_millis(1800);

        Self {
            timeline: Timeline::new(starts_game),
            starts_game,
            script: Script::ALL[earlier % Script::ALL.len()],
            pace: PACE,
            running: None,
            is_cancelled: false,
            outcome: None,
        }
    }

    /// The first rehearsal, without any pauses.
    #[cfg(test)]
    pub(crate) fn instant() -> Self {
        Self {
            pace: Duration::ZERO,
            ..Self::new(0, true)
        }
    }

    /// Goes on to where the login would be at `now`. Returns what came of it once it has ended.
    pub(crate) fn poll(&mut self, now: Instant) -> Option<&Outcome> {
        if self.outcome.is_some() {
            return self.outcome.as_ref();
        }

        if self.is_cancelled {
            self.end(Outcome::Cancelled, now);
            return self.outcome.as_ref();
        }

        match self.running {
            None => self.begin(Step::StartClient, now),
            Some((step, over_at)) if now >= over_at => self.finish(step, now),
            Some(_) => {}
        }

        self.outcome.as_ref()
    }

    pub(crate) fn cancel(&mut self) {
        self.is_cancelled = true;
    }

    pub(crate) fn timeline(&self) -> Timeline {
        self.timeline.clone()
    }

    fn begin(&mut self, step: Step, now: Instant) {
        self.timeline.begin(step, now);
        self.running = Some((step, now + self.pace));
    }

    fn finish(&mut self, step: Step, now: Instant) {
        let next = match step {
            Step::StartClient => Some(Step::SignIn),
            Step::SignIn => self.starts_game.then_some(Step::StartGame),
            Step::StartGame => None,
        };

        if let Some(outcome) = self.script.outcome_after(step, next.is_none()) {
            self.end(outcome, now);
        } else if let Some(next) = next {
            self.begin(next, now);
        }
    }

    fn end(&mut self, outcome: Outcome, now: Instant) {
        let state = match &outcome {
            Outcome::Succeeded { left_to_user: None } => StepState::Done,
            Outcome::Succeeded { .. } => StepState::LeftToUser,
            Outcome::Failed(_) | Outcome::Cancelled => StepState::Failed,
        };

        self.timeline.finish(state, now);
        self.outcome = Some(outcome);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_accounts_are_added_once() {
        let mut accounts = Accounts::default();

        assert_eq!(add_accounts(&mut accounts, 1_000_000), SAMPLES.len());
        assert_eq!(add_accounts(&mut accounts, 1_000_000), 0);
        assert_eq!(accounts.len(), SAMPLES.len());
    }

    /// Runs a rehearsal to its end.
    fn play(mut rehearsal: Rehearsal) -> Outcome {
        let start = Instant::now();

        for second in 0..60 {
            let _ = rehearsal.poll(start + Duration::from_secs(second));
        }

        rehearsal.outcome.expect("a minute is long enough")
    }

    #[test]
    fn every_rehearsal_ends_in_another_way() {
        let endings: Vec<String> = (0..Script::ALL.len())
            .map(|earlier| format!("{:?}", play(Rehearsal::new(earlier, true))))
            .collect();

        let mut different = endings.clone();
        different.sort();
        different.dedup();
        assert_eq!(different.len(), endings.len());
    }

    #[test]
    fn a_rehearsal_that_starts_no_game_can_still_work_out() {
        let outcome = play(Rehearsal::new(0, false));
        assert!(matches!(outcome, Outcome::Succeeded { left_to_user: None }));
    }

    #[test]
    fn a_cancelled_rehearsal_ends_at_once() {
        let start = Instant::now();
        let mut rehearsal = Rehearsal::new(0, true);

        assert!(rehearsal.poll(start).is_none());
        rehearsal.cancel();
        assert!(matches!(rehearsal.poll(start), Some(Outcome::Cancelled)));
    }
}
