//! Which ranks have to be looked up, and which accounts an answer belongs to.

use std::collections::HashSet;

use crate::accounts::games::{Game, RankedGame};
use crate::accounts::stats::{AccountStats, ValorantStats};
use crate::accounts::{Account, Accounts};

/// The lifetime of an answer, in seconds.
const MAX_AGE: i64 = 30 * 60;

/// A question about one player. Accounts that share a Riot ID share it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Lookup {
    /// The player, as `Name#TAG`.
    pub(crate) riot_id: String,

    /// The code of the player's region. Valorant does without one.
    pub(crate) region: String,

    /// The game to ask for. An answer for Teamfight Tactics has the League ranks as well.
    pub(crate) game: RankedGame,
}

/// The finding of a lookup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Finding {
    Player(Box<AccountStats>),

    /// There is nobody with that Riot ID.
    Nobody,
}

impl Accounts {
    /// The lookups for all accounts whose ranks are missing or older than half an hour.
    pub(crate) fn stale_lookups(&self, now: i64) -> Vec<Lookup> {
        let mut seen = HashSet::new();

        self.all()
            .flat_map(|(_, account)| {
                self.lookups_for(account)
                    .into_iter()
                    .filter(move |lookup| !is_fresh(&account.stats, lookup.game, now))
            })
            .filter(|lookup| seen.insert(lookup.clone()))
            .collect()
    }

    /// The lookups that bring every account on the page of `game` up to date.
    pub(crate) fn lookups_in(&self, game: Game) -> Vec<Lookup> {
        let mut seen = HashSet::new();

        self.visible_in(game)
            .into_iter()
            .flat_map(|account| self.lookups_for(account))
            .filter(|lookup| seen.insert(lookup.clone()))
            .collect()
    }

    /// Notes what `lookup` found out on every account it is about. Returns whether there was one.
    pub(crate) fn apply_finding(&mut self, lookup: &Lookup, finding: &Finding, now: i64) -> bool {
        let concerned: Vec<_> = self
            .all()
            .filter(|(_, account)| self.concerns(lookup, account))
            .map(|(_, account)| account.id)
            .collect();

        for &id in &concerned {
            if let Some(account) = self.get_mut(id) {
                note(account, lookup.game, finding, now);
            }
        }

        !concerned.is_empty()
    }

    fn lookups_for(&self, account: &Account) -> Vec<Lookup> {
        let mut lookups = Vec::new();
        if account.riot_id.is_empty() {
            return lookups;
        }

        let league = if self.shows_ranks_of(account, RankedGame::Tactics) {
            Some(RankedGame::Tactics)
        } else if self.shows_ranks_of(account, RankedGame::League) {
            Some(RankedGame::League)
        } else {
            None
        };

        if let Some(game) = league.filter(|_| !account.region.is_empty()) {
            lookups.push(Lookup {
                riot_id: account.riot_id.clone(),
                region: account.region.clone(),
                game,
            });
        }

        if self.shows_ranks_of(account, RankedGame::Valorant) {
            lookups.push(Lookup {
                riot_id: account.riot_id.clone(),
                region: String::new(),
                game: RankedGame::Valorant,
            });
        }

        lookups
    }

    fn shows_ranks_of(&self, account: &Account, ranked: RankedGame) -> bool {
        let shown_in = self.visible_games(account.id);

        Game::ALL
            .into_iter()
            .any(|game| shown_in.contains(game) && game.ranked() == Some(ranked))
    }

    fn concerns(&self, lookup: &Lookup, account: &Account) -> bool {
        if lookup.riot_id != account.riot_id {
            return false;
        }

        match lookup.game {
            RankedGame::Valorant => true,
            RankedGame::Tactics => lookup.region == account.region,

            // An answer without the Tactics ranks would take them away from this account.
            RankedGame::League => {
                lookup.region == account.region
                    && !self.shows_ranks_of(account, RankedGame::Tactics)
            }
        }
    }
}

fn is_fresh(stats: &AccountStats, game: RankedGame, now: i64) -> bool {
    stats.covers(game) && now - stats.fetched_time(game) < MAX_AGE
}

/// Replaces what is known about `game`. Valorant is looked up on its own, so neither touches the
/// other.
fn note(account: &mut Account, game: RankedGame, finding: &Finding, now: i64) {
    let mut found = match finding {
        Finding::Player(found) => AccountStats {
            valorant: ValorantStats {
                fetched_at: now,
                ..found.valorant.clone()
            },
            fetched_at: now,
            has_tft_ranks: game == RankedGame::Tactics,
            ..(**found).clone()
        },
        Finding::Nobody => AccountStats {
            valorant: ValorantStats {
                fetched_at: now,
                unknown_riot_id: true,
                ..ValorantStats::default()
            },
            fetched_at: now,
            has_tft_ranks: game == RankedGame::Tactics,
            unknown_riot_id: true,
            ..AccountStats::default()
        },
    };

    if game == RankedGame::Valorant {
        account.stats.valorant = found.valorant;
        return;
    }

    found.follow_decay(&account.stats, |game| account.last_played_in(game), now);
    account.stats = AccountStats {
        valorant: std::mem::take(&mut account.stats.valorant),
        ..found
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::AccountDetails;
    use crate::accounts::decay::Decay;
    use crate::accounts::games::GameSet;
    use crate::accounts::stats::Tier;

    const NOW: i64 = 1_800_000_000;

    fn details(riot_id: &str, region: &str, shown_in: &[Game]) -> AccountDetails {
        AccountDetails {
            riot_id: riot_id.to_owned(),
            region: region.to_owned(),
            shown_in: shown_in.iter().copied().collect::<GameSet>(),
            ..AccountDetails::default()
        }
    }

    fn player(level: u32) -> Finding {
        Finding::Player(Box::new(AccountStats {
            level,
            ..AccountStats::default()
        }))
    }

    fn games(lookups: &[Lookup]) -> Vec<RankedGame> {
        lookups.iter().map(|lookup| lookup.game).collect()
    }

    #[test]
    fn accounts_that_share_a_player_are_looked_up_once() {
        let mut accounts = Accounts::default();
        for _ in 0..2 {
            accounts
                .add(Game::League, details("Ada#EUW", "EUW", &[Game::League]))
                .expect("there is room");
        }

        let lookups = accounts.stale_lookups(NOW);
        assert_eq!(games(&lookups), [RankedGame::League]);

        assert!(accounts.apply_finding(&lookups[0], &player(30), NOW));
        assert!(accounts.all().all(|(_, account)| account.stats.level == 30));
        assert_eq!(accounts.stale_lookups(NOW + MAX_AGE - 1), []);
        assert_eq!(accounts.stale_lookups(NOW + MAX_AGE).len(), 1);
    }

    #[test]
    fn an_account_needs_a_riot_id_and_for_league_a_region() {
        let shown_in = [Game::League, Game::Valorant];
        let mut accounts = Accounts::default();
        accounts
            .add(Game::League, details("", "EUW", &shown_in))
            .expect("there is room");

        assert_eq!(accounts.stale_lookups(NOW), []);

        accounts
            .add(Game::League, details("Ada#EUW", "", &shown_in))
            .expect("there is room");

        assert_eq!(games(&accounts.stale_lookups(NOW)), [RankedGame::Valorant]);
    }

    #[test]
    fn a_league_answer_does_not_take_tactics_ranks_away() {
        let shown_in = [Game::League, Game::Tactics];
        let mut accounts = Accounts::default();
        accounts
            .add(Game::League, details("Ada#EUW", "EUW", &shown_in))
            .expect("there is room");

        let lookups = accounts.lookups_in(Game::League);
        assert_eq!(games(&lookups), [RankedGame::Tactics]);

        let league = Lookup {
            game: RankedGame::League,
            ..lookups[0].clone()
        };

        assert!(!accounts.apply_finding(&league, &player(1), NOW));
        assert!(accounts.apply_finding(&lookups[0], &player(1), NOW));
    }

    #[test]
    fn lookups_follow_how_long_a_rank_is_safe() {
        const DAY: i64 = 24 * 60 * 60;

        let diamond = |games| {
            let mut stats = AccountStats::default();
            stats.solo.tier = Tier::Diamond;
            stats.solo.division = 2;
            stats.solo.wins = games;
            Finding::Player(Box::new(stats))
        };

        let mut accounts = Accounts::default();
        let id = accounts
            .add(Game::League, details("Ada#EUW", "EUW", &[Game::League]))
            .expect("there is room");

        let account = accounts.get_mut(id).expect("it was added");
        account.last_played[Game::League.index()] = NOW - 25 * DAY;

        let lookup = accounts.stale_lookups(NOW).remove(0);
        let decay_at = |accounts: &Accounts, now| {
            let account = accounts.get(id).expect("it was added");
            account.decay(RankedGame::League, now)
        };

        accounts.apply_finding(&lookup, &diamond(80), NOW);
        assert_eq!(decay_at(&accounts, NOW), Some(Decay::Ahead { days: 3 }));

        accounts.apply_finding(&lookup, &diamond(81), NOW + DAY);
        assert_eq!(decay_at(&accounts, NOW + DAY), None);
        assert_eq!(
            decay_at(&accounts, NOW + 6 * DAY),
            Some(Decay::Ahead { days: 4 })
        );
    }

    #[test]
    fn league_and_valorant_leave_each_other_alone() {
        let shown_in = [Game::League, Game::Valorant];
        let mut accounts = Accounts::default();
        let id = accounts
            .add(Game::League, details("Ada#EUW", "EUW", &shown_in))
            .expect("there is room");

        let lookups = accounts.stale_lookups(NOW);
        accounts.apply_finding(&lookups[0], &player(30), NOW);
        accounts.apply_finding(&lookups[1], &Finding::Nobody, NOW);

        let stats = &accounts.get(id).expect("it was added").stats;
        assert_eq!(stats.level, 30);
        assert!(!stats.unknown_riot_id);
        assert!(stats.valorant.unknown_riot_id);
    }
}
