//! Which accounts a game's list shows, and in what order.

use std::cmp::Reverse;

use pgui::choices;

use crate::accounts::games::{Game, RankedGame};
use crate::accounts::stats::Tier;
use crate::accounts::{Account, AccountId, Accounts};

/// Sorts below every account that has a rank.
const NO_STANDING: i64 = -1;

choices! {
    /// The order of a game's list.
    pub(crate) enum AccountSort {
        #[default]
        YourOrder = "your_order", "Your order";
        Rank = "rank", "Rank";
        LastPlayed = "last_played", "Last played";
        WinRate = "win_rate", "Win rate";
        Level = "level", "Level";
        Name = "name", "Name";
    }
}

/// The search and filters of a game's list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct AccountView {
    pub(crate) query: String,
    pub(crate) tier: Option<Tier>,
    pub(crate) region: Option<String>,
    pub(crate) sort: AccountSort,
}

impl AccountView {
    /// Whether nothing is searched or filtered.
    pub(crate) fn shows_everything(&self) -> bool {
        self.query.is_empty() && self.tier.is_none() && self.region.is_none()
    }

    /// Drops the search and the filters, and keeps the order.
    pub(crate) fn clear(&mut self) {
        *self = Self {
            sort: self.sort,
            ..Self::default()
        };
    }

    /// The accounts to list for `game`.
    pub(crate) fn rows<'a>(&self, accounts: &'a Accounts, game: Game) -> Vec<&'a Account> {
        let ranked = game.ranked();
        let mut rows = accounts.visible_in(game);

        rows.retain(|account| {
            account.matches(&self.query)
                && self
                    .tier
                    .is_none_or(|tier| shown_tier(account, ranked) == tier)
                && self
                    .region
                    .as_ref()
                    .is_none_or(|region| account.region == *region)
        });

        // Sorting is stable, so accounts that are equal keep "Your order".
        match self.sort {
            AccountSort::YourOrder => {}
            AccountSort::Name => rows.sort_by_key(|account| sort_name(account)),
            sort => rows.sort_by_key(|account| Reverse(sort_score(account, game, ranked, sort))),
        }

        rows
    }
}

/// The ids of `rows`, for keeping hold of them past the next change to the accounts.
pub(crate) fn ids(rows: &[&Account]) -> Vec<AccountId> {
    rows.iter().map(|account| account.id).collect()
}

/// The tiers `game`'s accounts have, best first.
pub(crate) fn tiers_in(accounts: &Accounts, game: Game) -> Vec<Tier> {
    let mut tiers: Vec<Tier> = accounts
        .visible_in(game)
        .iter()
        .map(|account| shown_tier(account, game.ranked()))
        .collect();

    tiers.sort_unstable_by(|a, b| b.cmp(a));
    tiers.dedup();
    tiers
}

/// The regions `game`'s accounts have, by code.
pub(crate) fn regions_in(accounts: &Accounts, game: Game) -> Vec<String> {
    let mut regions: Vec<String> = accounts
        .visible_in(game)
        .iter()
        .map(|account| account.region.clone())
        .filter(|region| !region.is_empty())
        .collect();

    regions.sort_unstable();
    regions.dedup();
    regions
}

fn shown_tier(account: &Account, ranked: Option<RankedGame>) -> Tier {
    ranked.map_or(Tier::Unranked, |game| account.shown_tier(game))
}

fn sort_name(account: &Account) -> String {
    let name = if account.riot_id.is_empty() {
        &account.username
    } else {
        &account.riot_id
    };

    name.to_lowercase()
}

fn sort_score(account: &Account, game: Game, ranked: Option<RankedGame>, sort: AccountSort) -> i64 {
    let rank = ranked
        .filter(|&game| account.shown_tier(game) != Tier::Unranked)
        .map(|game| (game, account.stats.main_rank(game)));

    match sort {
        AccountSort::Rank => rank.map_or(NO_STANDING, |(game, rank)| rank.score(game)),
        AccountSort::WinRate => rank
            .and_then(|(_, rank)| rank.win_rate())
            .map_or(NO_STANDING, i64::from),
        AccountSort::LastPlayed => account.last_played[game.index()],
        AccountSort::Level => ranked.map_or(0, |game| i64::from(account.stats.level_in(game))),
        AccountSort::YourOrder | AccountSort::Name => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::AccountDetails;
    use crate::accounts::stats::QueueRank;

    fn sample() -> Accounts {
        let mut accounts = Accounts::default();
        for (name, region, tier, wins) in [
            ("bronze", "EUW", Tier::Bronze, 9),
            ("none", "NA", Tier::Unranked, 0),
            ("Diamond", "EUW", Tier::Diamond, 5),
        ] {
            let details = AccountDetails {
                username: name.to_owned(),
                region: region.to_owned(),
                riot_id: format!("{name}#TAG"),
                ..AccountDetails::default()
            };

            let id = accounts.add(Game::League, details).expect("room");
            let stats = &mut accounts.get_mut(id).expect("added").stats;
            stats.fetched_at = 1;
            stats.solo = QueueRank {
                tier,
                wins,
                losses: 1,
                ..QueueRank::default()
            };
        }

        accounts
    }

    fn names(accounts: &Accounts, view: &AccountView) -> Vec<String> {
        let rows = view.rows(accounts, Game::League);
        rows.iter()
            .map(|account| account.username.clone())
            .collect()
    }

    #[test]
    fn sorting_puts_the_best_first_and_names_from_a_to_z() {
        let accounts = sample();
        let sorted = |sort| {
            names(
                &accounts,
                &AccountView {
                    sort,
                    ..AccountView::default()
                },
            )
        };

        assert_eq!(
            sorted(AccountSort::YourOrder),
            ["bronze", "none", "Diamond"]
        );

        assert_eq!(sorted(AccountSort::Rank), ["Diamond", "bronze", "none"]);
        assert_eq!(sorted(AccountSort::WinRate), ["bronze", "Diamond", "none"]);
        assert_eq!(sorted(AccountSort::Name), ["bronze", "Diamond", "none"]);
        assert_eq!(
            sorted(AccountSort::LastPlayed),
            ["bronze", "none", "Diamond"]
        );
    }

    #[test]
    fn filters_narrow_the_list_and_offer_only_what_is_there() {
        let accounts = sample();
        let mut view = AccountView {
            region: Some("EUW".to_owned()),
            ..AccountView::default()
        };

        assert_eq!(names(&accounts, &view), ["bronze", "Diamond"]);

        view.tier = Some(Tier::Diamond);
        assert_eq!(names(&accounts, &view), ["Diamond"]);
        assert!(!view.shows_everything());

        view.clear();
        assert_eq!(names(&accounts, &view).len(), 3);
        assert_eq!(
            tiers_in(&accounts, Game::League),
            [Tier::Diamond, Tier::Bronze, Tier::Unranked]
        );

        assert_eq!(regions_in(&accounts, Game::League), ["EUW", "NA"]);
    }
}
