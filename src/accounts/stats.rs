//! Ranks, levels and profile icons, as they were last looked up.

use serde::{Deserialize, Serialize};

use crate::accounts::decay::{self, Before};
use crate::accounts::games::{Game, RankedGame};

const NAME_MAX_CHARACTERS: usize = 16;
const TAG_MAX_CHARACTERS: usize = 5;

/// The profile icon shown while the real one is unknown.
pub(crate) const DEFAULT_PROFILE_ICON: u32 = 29;

/// Set on the keys of Valorant cards, so they never meet a League icon number.
const CARD_KEY_FLAG: u32 = 1 << 31;

/// A Riot ID in its two parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RiotId<'a> {
    /// The part before the `#`.
    pub(crate) name: &'a str,

    /// The part after the `#`.
    pub(crate) tag: &'a str,
}

impl<'a> RiotId<'a> {
    /// Reads `Name#TAG`, splitting at the last `#`. Anything Riot would not accept gives nothing.
    pub(crate) fn parse(text: &'a str) -> Option<Self> {
        let (name, tag) = text.trim().rsplit_once('#')?;
        let (name, tag) = (name.trim(), tag.trim());

        let name_fits = (1..=NAME_MAX_CHARACTERS).contains(&name.chars().count());
        let tag_fits = (1..=TAG_MAX_CHARACTERS).contains(&tag.chars().count());
        (name_fits && tag_fits).then_some(Self { name, tag })
    }
}

/// A competitive tier, lowest first. Valorant's own tiers come last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub(crate) enum Tier {
    #[default]
    Unranked,
    Iron,
    Bronze,
    Silver,
    Gold,
    Platinum,
    Emerald,
    Diamond,
    Master,
    Grandmaster,
    Challenger,
    Ascendant,
    Immortal,
    Radiant,
}

impl Tier {
    /// Every tier, lowest first.
    pub(crate) const ALL: [Self; 14] = [
        Self::Unranked,
        Self::Iron,
        Self::Bronze,
        Self::Silver,
        Self::Gold,
        Self::Platinum,
        Self::Emerald,
        Self::Diamond,
        Self::Master,
        Self::Grandmaster,
        Self::Challenger,
        Self::Ascendant,
        Self::Immortal,
        Self::Radiant,
    ];

    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Unranked => "Unranked",
            Self::Iron => "Iron",
            Self::Bronze => "Bronze",
            Self::Silver => "Silver",
            Self::Gold => "Gold",
            Self::Platinum => "Platinum",
            Self::Emerald => "Emerald",
            Self::Diamond => "Diamond",
            Self::Master => "Master",
            Self::Grandmaster => "Grandmaster",
            Self::Challenger => "Challenger",
            Self::Ascendant => "Ascendant",
            Self::Immortal => "Immortal",
            Self::Radiant => "Radiant",
        }
    }

    /// The tier called `name` in any case. Names this version does not know read as unranked.
    pub(crate) fn from_name(name: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|tier| tier.name().eq_ignore_ascii_case(name))
            .unwrap_or_default()
    }

    /// Whether the tier is split into divisions.
    pub(crate) const fn has_divisions(self) -> bool {
        !matches!(
            self,
            Self::Unranked | Self::Master | Self::Grandmaster | Self::Challenger | Self::Radiant
        )
    }
}

impl Serialize for Tier {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.name().to_ascii_uppercase())
    }
}

impl<'de> Deserialize<'de> for Tier {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer).map(|name| Self::from_name(&name))
    }
}

/// A standing in one ranked queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct QueueRank {
    pub(crate) tier: Tier,

    /// The division within the tier, or 0 where there is none. League counts down to 1 and
    /// Valorant counts up to 3.
    pub(crate) division: u8,

    /// League points.
    pub(crate) lp: u16,

    /// Games won, or finished in the top four in Teamfight Tactics.
    pub(crate) wins: u32,

    /// The other games.
    pub(crate) losses: u32,
}

impl QueueRank {
    /// The number of games played.
    pub(crate) fn games(&self) -> u32 {
        self.wins.saturating_add(self.losses)
    }

    /// The share of games won in whole percent, once there are any.
    pub(crate) fn win_rate(&self) -> Option<u32> {
        let games = u64::from(self.wins) + u64::from(self.losses);
        (u64::from(self.wins) * 100 + games / 2)
            .checked_div(games)
            .map(|percent| percent as u32)
    }

    /// The tier with its division, such as "Gold II", or "Gold 2" in Valorant.
    pub(crate) fn label(&self, game: RankedGame) -> String {
        const NUMERALS: [&str; 4] = ["I", "II", "III", "IV"];

        let name = self.tier.name();
        if !self.tier.has_divisions() || !(1..=4).contains(&self.division) {
            return name.to_owned();
        }

        if game == RankedGame::Valorant {
            format!("{name} {}", self.division)
        } else {
            format!("{name} {}", NUMERALS[usize::from(self.division) - 1])
        }
    }

    /// The line under the tier: points, or the mode in Valorant, which does not share them.
    pub(crate) fn detail(&self, game: RankedGame) -> String {
        if game == RankedGame::Valorant {
            "Competitive".to_owned()
        } else {
            format!("{} LP", self.lp)
        }
    }

    /// The games behind the win rate, such as "60W 52L" or "112 games".
    pub(crate) fn record(&self, game: RankedGame) -> String {
        if game == RankedGame::Tactics {
            format!("{} games", self.games())
        } else {
            format!("{}W {}L", self.wins, self.losses)
        }
    }

    /// The fill of the points bar. Above Diamond there is no fixed end, so the bar starts part full
    /// and takes many more points to fill.
    pub(crate) fn progress(&self) -> f32 {
        const DIVISION_POINTS: f32 = 100.0;
        const APEX_START: f32 = 0.4;
        const APEX_POINTS: f32 = 2500.0;

        let points = f32::from(self.lp);
        if self.tier.has_divisions() {
            (points / DIVISION_POINTS).min(1.0)
        } else {
            APEX_START + (1.0 - APEX_START) * (points / APEX_POINTS).min(1.0)
        }
    }

    /// A number that puts ranks in order, higher being better.
    pub(crate) fn score(&self, game: RankedGame) -> i64 {
        const DIVISION_STEPS: i64 = 8;
        const POINT_STEPS: i64 = 10_000;
        const LOWEST_DIVISION: i64 = 4;

        let division = i64::from(self.division);
        let climbed = if game == RankedGame::Valorant {
            division
        } else {
            LOWEST_DIVISION + 1 - division
        };

        (self.tier as i64 * DIVISION_STEPS + climbed) * POINT_STEPS + i64::from(self.lp)
    }
}

/// The stats of an account in Valorant.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ValorantStats {
    pub(crate) rank: QueueRank,
    pub(crate) level: u32,

    /// The player card, which serves as the profile picture.
    #[serde(rename = "card")]
    pub(crate) card_id: String,

    /// When this was looked up, in Unix seconds, or 0.
    pub(crate) fetched_at: i64,

    /// Whether the lookup said there is no such Riot ID.
    pub(crate) unknown_riot_id: bool,
}

/// The stats of an account in every ranked game.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct AccountStats {
    /// The League account level.
    pub(crate) level: u32,

    /// The League profile icon, or 0.
    #[serde(rename = "icon")]
    pub(crate) icon_id: u32,

    /// Riot's own id for the player.
    pub(crate) puuid: String,

    /// When this was looked up, in Unix seconds, or 0.
    pub(crate) fetched_at: i64,

    /// Whether the lookup said there is no such Riot ID.
    pub(crate) unknown_riot_id: bool,

    /// League's solo queue.
    pub(crate) solo: QueueRank,

    /// When the solo queue rank starts to decay by estimate, in Unix seconds, or 0 for never.
    pub(crate) solo_safe_until: i64,

    /// League's flex queue.
    pub(crate) flex: QueueRank,

    /// Teamfight Tactics.
    pub(crate) tft: QueueRank,

    /// When the Teamfight Tactics rank starts to decay, as in `solo_safe_until`.
    pub(crate) tft_safe_until: i64,

    /// Teamfight Tactics in pairs.
    pub(crate) double_up: QueueRank,

    /// Whether the two Teamfight Tactics ranks were part of the lookup.
    pub(crate) has_tft_ranks: bool,

    /// Valorant, which is looked up on its own.
    pub(crate) valorant: ValorantStats,
}

impl AccountStats {
    /// Whether any League or Teamfight Tactics lookup has finished.
    pub(crate) fn was_fetched(&self) -> bool {
        self.fetched_at != 0
    }

    /// Whether the last lookup answers for `game`.
    pub(crate) fn covers(&self, game: RankedGame) -> bool {
        match game {
            RankedGame::League => self.was_fetched(),
            RankedGame::Tactics => self.was_fetched() && self.has_tft_ranks,
            RankedGame::Valorant => self.valorant.fetched_at != 0,
        }
    }

    /// Whether the lookup for `game` said there is no such Riot ID.
    pub(crate) fn is_unknown(&self, game: RankedGame) -> bool {
        match game {
            RankedGame::Valorant => self.valorant.unknown_riot_id,
            RankedGame::League | RankedGame::Tactics => self.unknown_riot_id,
        }
    }

    /// When `game` was last looked up, in Unix seconds, or 0.
    pub(crate) fn fetched_time(&self, game: RankedGame) -> i64 {
        match game {
            RankedGame::Valorant => self.valorant.fetched_at,
            RankedGame::League | RankedGame::Tactics => self.fetched_at,
        }
    }

    /// The account level in `game`, or 0.
    pub(crate) fn level_in(&self, game: RankedGame) -> u32 {
        match game {
            RankedGame::Valorant => self.valorant.level,
            RankedGame::League | RankedGame::Tactics => self.level,
        }
    }

    /// The key of the profile picture to show in `game`.
    pub(crate) fn icon_in(&self, game: RankedGame) -> u32 {
        match game {
            RankedGame::Valorant if !self.valorant.card_id.is_empty() => {
                card_key(&self.valorant.card_id)
            }
            RankedGame::League | RankedGame::Tactics if self.icon_id != 0 => self.icon_id,
            _ => DEFAULT_PROFILE_ICON,
        }
    }

    pub(crate) fn main_rank(&self, game: RankedGame) -> &QueueRank {
        match game {
            RankedGame::League => &self.solo,
            RankedGame::Tactics => &self.tft,
            RankedGame::Valorant => &self.valorant.rank,
        }
    }

    /// When the main rank in `game` starts to decay by estimate, in Unix seconds, or 0 for never.
    pub(crate) fn safe_until(&self, game: RankedGame) -> i64 {
        match game {
            RankedGame::League => self.solo_safe_until,
            RankedGame::Tactics => self.tft_safe_until,
            RankedGame::Valorant => 0,
        }
    }

    /// Estimates anew when the ranks start to decay, given the stats from `before`.
    pub(crate) fn follow_decay(
        &mut self,
        before: &Self,
        last_played: impl Fn(Game) -> Option<i64>,
        now: i64,
    ) {
        let estimate = |stats: &Self, ranked, game| {
            let before = Before {
                rank: before.main_rank(ranked),
                safe_until: before.safe_until(ranked),
            };

            decay::safe_until(
                ranked,
                before,
                stats.main_rank(ranked),
                last_played(game),
                now,
            )
        };

        self.solo_safe_until = estimate(self, RankedGame::League, Game::League);
        self.tft_safe_until = estimate(self, RankedGame::Tactics, Game::Tactics);
    }
}

/// The number a Valorant card's picture is kept under. It hashes the id with 32-bit FNV-1a.
pub(crate) fn card_key(card_id: &str) -> u32 {
    const OFFSET: u32 = 2_166_136_261;
    const PRIME: u32 = 16_777_619;

    let hash = card_id.bytes().fold(OFFSET, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(PRIME)
    });

    hash | CARD_KEY_FLAG
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn riot_ids_are_read_from_name_and_tag() {
        let parts = |text| RiotId::parse(text).map(|id| (id.name, id.tag));

        assert_eq!(parts("  Side Note #Pijon "), Some(("Side Note", "Pijon")));
        assert_eq!(parts("fae#T へ T"), Some(("fae", "T へ T")));

        assert_eq!(parts("no tag here"), None);
        assert_eq!(parts("Name#"), None);
        assert_eq!(parts("#TAG"), None);
        assert_eq!(parts("Name#TOOLONG"), None);
        assert_eq!(parts("Seventeen chars!!#TAG"), None);
    }

    #[test]
    fn a_better_rank_scores_higher() {
        let rank = |tier, division, lp| QueueRank {
            tier,
            division,
            lp,
            ..QueueRank::default()
        };

        let league = RankedGame::League;
        let valorant = RankedGame::Valorant;

        assert!(rank(Tier::Gold, 1, 0).score(league) > rank(Tier::Gold, 2, 99).score(league));
        assert!(rank(Tier::Platinum, 4, 0).score(league) > rank(Tier::Gold, 1, 99).score(league));
        assert!(rank(Tier::Master, 0, 1).score(league) > rank(Tier::Diamond, 1, 100).score(league));
        assert!(rank(Tier::Gold, 3, 0).score(valorant) > rank(Tier::Gold, 1, 0).score(valorant));
    }

    #[test]
    fn a_rank_reads_the_way_its_game_writes_it() {
        let rank = QueueRank {
            tier: Tier::Gold,
            division: 2,
            lp: 41,
            wins: 60,
            losses: 52,
        };

        assert_eq!(rank.label(RankedGame::League), "Gold II");
        assert_eq!(rank.label(RankedGame::Valorant), "Gold 2");
        assert_eq!(rank.detail(RankedGame::League), "41 LP");
        assert_eq!(rank.record(RankedGame::League), "60W 52L");
        assert_eq!(rank.record(RankedGame::Tactics), "112 games");
        assert_eq!(rank.win_rate(), Some(54));
        assert_eq!(QueueRank::default().win_rate(), None);
    }
}
