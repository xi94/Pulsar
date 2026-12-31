//! One saved account.

use std::fmt;

use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::accounts::decay::Decay;
use crate::accounts::games::{GAME_COUNT, Game, GameSet, RankedGame};
use crate::accounts::region;
use crate::accounts::stats::{AccountStats, RiotId, Tier};
use crate::text::contains_ignoring_case;

/// The longest username, in bytes. Older versions of Pulsar keep every field in a buffer of a fixed
/// size, so anything longer would be cut off when they open the vault.
pub(crate) const USERNAME_MAX: usize = 63;

/// The longest password, in bytes.
pub(crate) const PASSWORD_MAX: usize = 127;

/// The longest note, in bytes.
pub(crate) const NOTE_MAX: usize = 31;

/// The longest Riot ID with its tag, in bytes.
pub(crate) const RIOT_ID_MAX: usize = 79;

/// Text that is wiped from memory when it is dropped, and never shows up in logs.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(transparent)]
pub(crate) struct Secret(String);

impl Secret {
    pub(crate) fn new(text: String) -> Self {
        Self(text)
    }

    /// The text itself. Keep what this returns as short-lived as possible.
    pub(crate) fn expose(&self) -> &str {
        &self.0
    }
}

impl From<&str> for Secret {
    fn from(text: &str) -> Self {
        Self(text.to_owned())
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Secret(..)")
    }
}

/// Names an account for as long as the app runs. It stays the same when accounts move or others
/// are deleted, and it is never saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct AccountId(pub(crate) u64);

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Account {
    /// The account's name within this run of the app.
    pub(crate) id: AccountId,

    /// The name to sign in with, which nobody else sees in the games.
    pub(crate) username: String,

    /// The password to sign in with.
    pub(crate) password: Secret,

    /// The user's own words about the account.
    pub(crate) note: String,

    /// The region's code, or empty. A code this version does not know is kept as it is.
    pub(crate) region: String,

    /// `Name#TAG`, or empty. Kept as it was typed even when it does not parse.
    pub(crate) riot_id: String,

    /// The games that show the account. Empty means only the game it belongs to.
    pub(crate) shown_in: GameSet,

    /// When each game was last played with it, in Unix seconds, or 0 for never.
    pub(crate) last_played: [i64; GAME_COUNT],

    /// The place in "Your order", in every game that shows the account.
    pub(crate) order: u32,

    /// The result of the last lookup.
    pub(crate) stats: AccountStats,
}

/// The state of an account's rank.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Standing {
    /// There is no Riot ID to look up.
    NoRiotId,

    /// The Riot ID needs a region before it can be looked up.
    NoRegion,

    /// The lookup said there is no such Riot ID.
    NotFound,

    /// Nothing has come back yet.
    LookingUp,

    /// The account has no rank.
    Unranked,

    /// The account has a rank.
    Ranked,
}

impl Account {
    /// The Riot ID in its two parts, if there is a proper one.
    pub(crate) fn parsed_riot_id(&self) -> Option<RiotId<'_>> {
        RiotId::parse(&self.riot_id)
    }

    /// The name to show, with the `#TAG` apart: the Riot ID when there is one, else the username.
    pub(crate) fn display_name(&self) -> (&str, Option<&str>) {
        match self.parsed_riot_id() {
            Some(id) => (id.name, Some(id.tag)),
            None => (&self.username, None),
        }
    }

    /// Whether the username, note, region or Riot ID contains `query`, ignoring case.
    pub(crate) fn matches(&self, query: &str) -> bool {
        [&self.username, &self.note, &self.region, &self.riot_id]
            .into_iter()
            .any(|field| contains_ignoring_case(field, query))
    }

    /// The games that show the account, for one that belongs to `home`.
    pub(crate) fn visible_games(&self, home: Game) -> GameSet {
        if self.shown_in.is_empty() {
            GameSet::only(home)
        } else {
            self.shown_in
        }
    }

    /// When `game` was last played with the account, in Unix seconds.
    pub(crate) fn last_played_in(&self, game: Game) -> Option<i64> {
        Some(self.last_played[game.index()]).filter(|&when| when != 0)
    }

    /// When any game was last played with the account, in Unix seconds, or 0 for never.
    pub(crate) fn last_played_anywhere(&self) -> i64 {
        self.last_played.into_iter().max().unwrap_or(0)
    }

    /// The state of the account's rank in `game`.
    pub(crate) fn standing(&self, game: RankedGame) -> Standing {
        if self.riot_id.is_empty() {
            Standing::NoRiotId
        } else if self.stats.is_unknown(game) {
            Standing::NotFound
        } else if self.stats.covers(game) {
            match self.stats.main_rank(game).tier {
                Tier::Unranked => Standing::Unranked,
                _ => Standing::Ranked,
            }
        } else if game != RankedGame::Valorant && !region::is_known(&self.region) {
            Standing::NoRegion
        } else {
            Standing::LookingUp
        }
    }

    /// How the account's rank in `game` decays, if that is worth a warning.
    pub(crate) fn decay(&self, game: RankedGame, now: i64) -> Option<Decay> {
        if self.standing(game) != Standing::Ranked {
            return None;
        }

        Decay::at(self.stats.safe_until(game), now)
    }

    /// The tier `game` shows, which is unranked for as long as nothing better is known.
    pub(crate) fn shown_tier(&self, game: RankedGame) -> Tier {
        match self.standing(game) {
            Standing::Ranked => self.stats.main_rank(game).tier,
            _ => Tier::Unranked,
        }
    }
}
