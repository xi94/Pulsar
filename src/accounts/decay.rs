//! Estimating when a rank starts to decay.
//!
//! High ranks lose points every day once their days off are used up, and ranked games earn new days
//! off. Nobody tells how many days an account has left, so they are counted along: a lookup shows
//! how many games were played since the one before. The first lookup cannot know what came before
//! it and assumes the most days there can be, so the real decay may start sooner, never later.

use super::games::RankedGame;
use super::stats::{QueueRank, Tier};

const DAY: i64 = 24 * 60 * 60;

/// The last days before the decay, in which there is a warning.
const WARNING_DAYS: i64 = 5;

/// The days off that a rank earns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DaysOff {
    per_game: i64,

    /// The most that can be saved up, which is also what a new rank starts with.
    limit: i64,
}

impl DaysOff {
    const DIAMOND: Self = Self {
        per_game: 7,
        limit: 28,
    };

    const APEX: Self = Self {
        per_game: 1,
        limit: 14,
    };

    /// The days off of `tier`, unless it never decays.
    fn of(game: RankedGame, tier: Tier) -> Option<Self> {
        match (game, tier) {
            (RankedGame::League, Tier::Diamond) => Some(Self::DIAMOND),
            (
                RankedGame::League | RankedGame::Tactics,
                Tier::Master | Tier::Grandmaster | Tier::Challenger,
            ) => Some(Self::APEX),
            _ => None,
        }
    }
}

/// The points that a day without days off costs.
fn daily_loss(game: RankedGame, tier: Tier) -> i64 {
    match (game, tier) {
        (RankedGame::Tactics, Tier::Challenger) => 250,
        (RankedGame::Tactics, Tier::Grandmaster) => 150,
        (RankedGame::League, Tier::Master | Tier::Grandmaster | Tier::Challenger) => 75,
        _ => 50,
    }
}

/// What the last lookup left behind.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Before<'a> {
    pub(crate) rank: &'a QueueRank,

    /// The estimate from back then, as [`safe_until`] gave it.
    pub(crate) safe_until: i64,
}

/// How a rank decays, or is about to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Decay {
    /// It starts after this many whole days.
    Ahead { days: i64 },

    /// It costs points every day.
    Underway,
}

impl Decay {
    /// The state at `now` of a rank that is safe until then, if it is worth a warning.
    pub(crate) fn at(safe_until: i64, now: i64) -> Option<Self> {
        if safe_until == 0 {
            return None;
        }

        let left = safe_until - now;
        if left <= 0 {
            return Some(Self::Underway);
        }

        (left <= WARNING_DAYS * DAY).then_some(Self::Ahead { days: left / DAY })
    }

    /// The warning in a few words, such as "Decays in 3 days".
    pub(crate) fn label(self) -> String {
        match self {
            Self::Ahead { days: 0 } => "Decays today".to_owned(),
            Self::Ahead { days: 1 } => "Decays tomorrow".to_owned(),
            Self::Ahead { days } => format!("Decays in {days} days"),
            Self::Underway => "Decaying".to_owned(),
        }
    }

    /// Every warning there is, for measuring.
    pub(crate) fn labels() -> impl Iterator<Item = String> {
        (0..=WARNING_DAYS)
            .map(|days| Self::Ahead { days })
            .chain([Self::Underway])
            .map(Self::label)
    }

    /// What it costs, or what puts it off.
    pub(crate) fn hint(self, game: RankedGame, tier: Tier) -> String {
        if self == Self::Underway {
            let loss = daily_loss(game, tier);
            return format!("Costs {loss} LP a day until the next ranked game.");
        }

        match DaysOff::of(game, tier) {
            Some(DaysOff { per_game: 1, .. }) => {
                "An estimate. A ranked game adds a day.".to_owned()
            }
            Some(DaysOff { per_game, .. }) => {
                format!("An estimate. A ranked game adds {per_game} days.")
            }
            None => String::new(),
        }
    }
}

/// Estimates when `rank` starts to decay, in Unix seconds, or 0 for a rank that never does.
///
/// `last_played` is when the account was last used for the game, if that is known.
pub(crate) fn safe_until(
    game: RankedGame,
    before: Before<'_>,
    rank: &QueueRank,
    last_played: Option<i64>,
    now: i64,
) -> i64 {
    let Some(days_off) = DaysOff::of(game, rank.tier) else {
        return 0;
    };

    let full = now + days_off.limit * DAY;
    if before.safe_until == 0 {
        // A rank from below was reached just now, whenever it was that Pulsar logged in.
        let is_promoted =
            before.rank.tier != Tier::Unranked && DaysOff::of(game, before.rank.tier).is_none();

        return last_played
            .filter(|_| !is_promoted)
            .map(|when| when.min(now) + days_off.limit * DAY)
            .filter(|&end| end > now)
            .unwrap_or(full);
    }

    if DaysOff::of(game, before.rank.tier) != Some(days_off) {
        return full;
    }

    // There are only fewer games than before in a new season.
    let Some(new_games) = rank.games().checked_sub(before.rank.games()) else {
        return full;
    };

    if new_games == 0 {
        let lost = points(before.rank) - points(rank);
        let is_decaying = lost >= daily_loss(game, before.rank.tier);

        return if is_decaying {
            before.safe_until.min(now)
        } else {
            before.safe_until
        };
    }

    let earned = i64::from(new_games) * days_off.per_game * DAY;
    (before.safe_until.max(now) + earned).min(full)
}

/// All the points on the way up to `rank`. The tiers above Diamond share one ladder.
fn points(rank: &QueueRank) -> i64 {
    const DIVISION: i64 = 100;
    const DIVISIONS: i64 = 4;

    let (tier, climbed) = if rank.tier.has_divisions() {
        (rank.tier, DIVISIONS - i64::from(rank.division))
    } else {
        (Tier::Master, 0)
    };

    (tier as i64 * DIVISIONS + climbed) * DIVISION + i64::from(rank.lp)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000;
    const LEAGUE: RankedGame = RankedGame::League;
    const TACTICS: RankedGame = RankedGame::Tactics;

    fn rank(tier: Tier, division: u8, lp: u16, games: u32) -> QueueRank {
        QueueRank {
            tier,
            division,
            lp,
            wins: games,
            losses: 0,
        }
    }

    /// The days that are left after a lookup that followed one with `days` left.
    fn days_after(game: RankedGame, before: &QueueRank, days: i64, rank: &QueueRank) -> i64 {
        let before = Before {
            rank: before,
            safe_until: NOW + days * DAY,
        };

        (safe_until(game, before, rank, None, NOW) - NOW) / DAY
    }

    fn first_estimate(rank: &QueueRank, last_played: Option<i64>) -> i64 {
        let before = Before {
            rank: &QueueRank::default(),
            safe_until: 0,
        };

        safe_until(LEAGUE, before, rank, last_played, NOW)
    }

    #[test]
    fn only_high_ranks_decay() {
        assert_eq!(first_estimate(&rank(Tier::Emerald, 1, 90, 50), None), 0);
        assert_ne!(first_estimate(&rank(Tier::Diamond, 4, 0, 50), None), 0);

        let nothing = Before {
            rank: &QueueRank::default(),
            safe_until: 0,
        };

        let diamond = rank(Tier::Diamond, 1, 50, 50);
        let master = rank(Tier::Master, 0, 50, 50);
        let radiant = rank(Tier::Radiant, 0, 50, 50);

        assert_eq!(safe_until(TACTICS, nothing, &diamond, None, NOW), 0);
        assert_ne!(safe_until(TACTICS, nothing, &master, None, NOW), 0);
        assert_eq!(
            safe_until(RankedGame::Valorant, nothing, &radiant, None, NOW),
            0
        );
    }

    #[test]
    fn the_first_estimate_counts_from_the_last_time_it_was_played() {
        let diamond = rank(Tier::Diamond, 2, 40, 100);
        let master = rank(Tier::Master, 0, 40, 100);

        assert_eq!(first_estimate(&diamond, None), NOW + 28 * DAY);
        assert_eq!(first_estimate(&master, None), NOW + 14 * DAY);

        let last_played = Some(NOW - 10 * DAY);
        assert_eq!(first_estimate(&diamond, last_played), NOW + 18 * DAY);
        assert_eq!(first_estimate(&master, last_played), NOW + 4 * DAY);
    }

    /// Nobody keeps a high rank that long without playing, so it was played without Pulsar.
    #[test]
    fn a_rank_that_should_be_long_gone_starts_over() {
        let diamond = rank(Tier::Diamond, 2, 40, 100);
        let last_played = Some(NOW - 90 * DAY);

        assert_eq!(first_estimate(&diamond, last_played), NOW + 28 * DAY);
    }

    #[test]
    fn games_earn_days_up_to_a_limit() {
        let before = rank(Tier::Diamond, 2, 40, 100);
        let after = |games: u32| rank(Tier::Diamond, 2, 60, 100 + games);

        assert_eq!(days_after(LEAGUE, &before, 9, &after(0)), 9);
        assert_eq!(days_after(LEAGUE, &before, 9, &after(1)), 16);
        assert_eq!(days_after(LEAGUE, &before, 9, &after(5)), 28);
        assert_eq!(days_after(LEAGUE, &before, -3, &after(1)), 7);

        let before = rank(Tier::Master, 0, 40, 100);
        let after = rank(Tier::Challenger, 0, 60, 103);

        assert_eq!(days_after(LEAGUE, &before, 2, &after), 5);
        assert_eq!(days_after(TACTICS, &before, 2, &after), 5);
    }

    #[test]
    fn points_lost_without_a_game_are_decay() {
        let before = rank(Tier::Diamond, 2, 20, 100);

        let decayed = rank(Tier::Diamond, 3, 70, 100);
        assert_eq!(days_after(LEAGUE, &before, 12, &decayed), 0);

        let dodged = rank(Tier::Diamond, 2, 5, 100);
        assert_eq!(days_after(LEAGUE, &before, 12, &dodged), 12);

        let lost = rank(Tier::Diamond, 3, 70, 102);
        assert_eq!(days_after(LEAGUE, &before, 12, &lost), 26);
    }

    #[test]
    fn another_way_to_decay_starts_with_all_its_days() {
        let emerald = rank(Tier::Emerald, 1, 90, 100);
        let diamond = rank(Tier::Diamond, 4, 5, 101);
        let master = rank(Tier::Master, 0, 5, 140);

        let promoted = Before {
            rank: &emerald,
            safe_until: 0,
        };

        let last_played = Some(NOW - 9 * DAY);
        assert_eq!(
            safe_until(LEAGUE, promoted, &diamond, last_played, NOW),
            NOW + 28 * DAY
        );

        assert_eq!(days_after(LEAGUE, &diamond, 25, &master), 14);
        assert_eq!(days_after(LEAGUE, &master, 2, &diamond), 28);
    }

    #[test]
    fn a_new_season_starts_over() {
        let before = rank(Tier::Diamond, 2, 40, 300);
        let after = rank(Tier::Diamond, 4, 0, 5);

        assert_eq!(days_after(LEAGUE, &before, 1, &after), 28);
    }

    #[test]
    fn the_warning_comes_in_the_last_days() {
        let decay_in = |seconds| Decay::at(NOW + seconds, NOW);

        assert_eq!(Decay::at(0, NOW), None);
        assert_eq!(decay_in((WARNING_DAYS + 1) * DAY), None);
        assert_eq!(decay_in(WARNING_DAYS * DAY), Some(Decay::Ahead { days: 5 }));
        assert_eq!(decay_in(DAY - 1), Some(Decay::Ahead { days: 0 }));
        assert_eq!(decay_in(0), Some(Decay::Underway));
        assert_eq!(decay_in(-DAY), Some(Decay::Underway));
    }

    #[test]
    fn a_warning_says_when_and_what_helps() {
        let label = |days| Decay::Ahead { days }.label();

        assert_eq!(label(4), "Decays in 4 days");
        assert_eq!(label(1), "Decays tomorrow");
        assert_eq!(label(0), "Decays today");
        assert_eq!(Decay::Underway.label(), "Decaying");

        let ahead = Decay::Ahead { days: 2 };
        let hint = |decay: Decay, game, tier| decay.hint(game, tier);

        assert_eq!(
            hint(ahead, LEAGUE, Tier::Diamond),
            "An estimate. A ranked game adds 7 days."
        );

        assert_eq!(
            hint(ahead, LEAGUE, Tier::Master),
            "An estimate. A ranked game adds a day."
        );
        assert_eq!(
            hint(Decay::Underway, LEAGUE, Tier::Master),
            "Costs 75 LP a day until the next ranked game."
        );

        assert_eq!(
            hint(Decay::Underway, TACTICS, Tier::Challenger),
            "Costs 250 LP a day until the next ranked game."
        );
    }
}
