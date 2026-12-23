//! Which ranks have to be looked up, and which accounts an answer belongs to.

use std::collections::HashSet;

use crate::accounts::Account;
use crate::accounts::games::{Game, RankedGame};
use crate::accounts::library::Library;
use crate::accounts::stats::{AccountStats, ValorantStats};

/// How long an answer holds, in seconds.
const MAX_AGE: i64 = 30 * 60;

/// A question about one player. Accounts that share a Riot ID share it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Lookup {
    /// The player, as `Name#TAG`.
    pub(crate) riot_id: String,

    /// The code of the player's region. Valorant does without one.
    pub(crate) region: String,

    /// What to ask for. An answer for Teamfight Tactics has the League ranks as well.
    pub(crate) game: RankedGame,
}

/// What a lookup found out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Finding {
    Player(Box<AccountStats>),

    /// There is nobody with that Riot ID.
    Nobody,
}

impl Library {
    /// What to look up for the accounts whose ranks are missing or older than half an hour.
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

    /// What to look up to bring every account on the page of `game` up to date.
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
                note(&mut account.stats, lookup.game, finding, now);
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
fn note(stats: &mut AccountStats, game: RankedGame, finding: &Finding, now: i64) {
    let found = match finding {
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
        stats.valorant = found.valorant;
    } else {
        *stats = AccountStats {
            valorant: std::mem::take(&mut stats.valorant),
            ..found
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::games::GameSet;
    use crate::accounts::library::AccountDetails;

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
        let mut library = Library::default();
        for _ in 0..2 {
            library
                .add(Game::League, details("Ada#EUW", "EUW", &[Game::League]))
                .expect("there is room");
        }

        let lookups = library.stale_lookups(NOW);
        assert_eq!(games(&lookups), [RankedGame::League]);

        assert!(library.apply_finding(&lookups[0], &player(30), NOW));
        assert!(library.all().all(|(_, account)| account.stats.level == 30));
        assert_eq!(library.stale_lookups(NOW + MAX_AGE - 1), []);
        assert_eq!(library.stale_lookups(NOW + MAX_AGE).len(), 1);
    }

    #[test]
    fn an_account_needs_a_riot_id_and_for_league_a_region() {
        let shown_in = [Game::League, Game::Valorant];
        let mut library = Library::default();
        library
            .add(Game::League, details("", "EUW", &shown_in))
            .expect("there is room");

        assert_eq!(library.stale_lookups(NOW), []);

        library
            .add(Game::League, details("Ada#EUW", "", &shown_in))
            .expect("there is room");

        assert_eq!(games(&library.stale_lookups(NOW)), [RankedGame::Valorant]);
    }

    #[test]
    fn a_league_answer_does_not_take_tactics_ranks_away() {
        let shown_in = [Game::League, Game::Tactics];
        let mut library = Library::default();
        library
            .add(Game::League, details("Ada#EUW", "EUW", &shown_in))
            .expect("there is room");

        let lookups = library.lookups_in(Game::League);
        assert_eq!(games(&lookups), [RankedGame::Tactics]);

        let league = Lookup {
            game: RankedGame::League,
            ..lookups[0].clone()
        };

        assert!(!library.apply_finding(&league, &player(1), NOW));
        assert!(library.apply_finding(&lookups[0], &player(1), NOW));
    }

    #[test]
    fn league_and_valorant_leave_each_other_alone() {
        let shown_in = [Game::League, Game::Valorant];
        let mut library = Library::default();
        let id = library
            .add(Game::League, details("Ada#EUW", "EUW", &shown_in))
            .expect("there is room");

        let lookups = library.stale_lookups(NOW);
        library.apply_finding(&lookups[0], &player(30), NOW);
        library.apply_finding(&lookups[1], &Finding::Nobody, NOW);

        let stats = &library.get(id).expect("it was added").stats;
        assert_eq!(stats.level, 30);
        assert!(!stats.unknown_riot_id);
        assert!(stats.valorant.unknown_riot_id);
    }
}
