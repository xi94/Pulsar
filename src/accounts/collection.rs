//! Every account, by the game it belongs to.

use std::cmp::Reverse;

use crate::accounts::games::{GAME_COUNT, Game, GameSet};
use crate::accounts::stats::AccountStats;
use crate::accounts::{Account, AccountId, Secret};
use crate::text::find_ignoring_case;

/// The most accounts one game holds. Older versions of Pulsar stop reading a game's list there.
pub(crate) const MAX_ACCOUNTS_PER_GAME: usize = 32;

/// A game holds as many accounts as it can.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("this game can't hold any more accounts")]
pub(crate) struct GameFull;

/// Every account.
#[derive(Debug)]
pub(crate) struct Accounts {
    /// Each game's own accounts, in the order they are saved.
    homes: [Vec<Account>; GAME_COUNT],

    /// The saved entries of games this version does not list, exactly as they were, so saving
    /// never loses them. They hold passwords, like the rest.
    pub(crate) unlisted: Vec<Secret>,

    next_id: u64,
    next_order: u32,
}

/// The details entered in the account form.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct AccountDetails {
    /// See [`Account::username`].
    pub(crate) username: String,

    /// See [`Account::password`].
    pub(crate) password: Secret,

    /// See [`Account::note`].
    pub(crate) note: String,

    /// See [`Account::region`].
    pub(crate) region: String,

    /// See [`Account::riot_id`].
    pub(crate) riot_id: String,

    /// See [`Account::shown_in`].
    pub(crate) shown_in: GameSet,
}

/// An account that was taken out, with what it takes to put it back.
#[derive(Debug)]
pub(crate) struct Removed {
    home: Game,
    index: usize,
    account: Account,
}

impl Removed {
    pub(crate) fn account(&self) -> &Account {
        &self.account
    }
}

impl Default for Accounts {
    fn default() -> Self {
        Self {
            homes: Default::default(),
            unlisted: Vec::new(),
            next_id: 0,
            next_order: 1,
        }
    }
}

impl Accounts {
    /// Adds an account as it was saved, giving it an id. Accounts past the limit are refused.
    pub(crate) fn load(&mut self, home: Game, mut account: Account) {
        if self.homes[home.index()].len() < MAX_ACCOUNTS_PER_GAME {
            account.id = self.new_id();
            self.homes[home.index()].push(account);
        }
    }

    /// Gives accounts without a place in "Your order" the next free ones. Run after loading.
    pub(crate) fn number_unordered(&mut self) {
        let highest = self
            .all()
            .map(|(_, account)| account.order)
            .max()
            .unwrap_or(0);

        self.next_order = highest + 1;

        for account in self
            .homes
            .iter_mut()
            .flatten()
            .filter(|account| account.order == 0)
        {
            account.order = self.next_order;
            self.next_order += 1;
        }
    }

    fn new_id(&mut self) -> AccountId {
        self.next_id += 1;
        AccountId(self.next_id)
    }

    /// The accounts that belong to `game`, in the order they are saved.
    pub(crate) fn belonging_to(&self, game: Game) -> &[Account] {
        &self.homes[game.index()]
    }

    /// Every account with the game it belongs to.
    pub(crate) fn all(&self) -> impl Iterator<Item = (Game, &Account)> {
        Game::ALL.into_iter().flat_map(|game| {
            self.belonging_to(game)
                .iter()
                .map(move |account| (game, account))
        })
    }

    /// The number of accounts.
    pub(crate) fn len(&self) -> usize {
        self.homes.iter().map(Vec::len).sum()
    }

    /// Whether there are no accounts.
    pub(crate) fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn place_of(&self, id: AccountId) -> Option<(Game, usize)> {
        Game::ALL.into_iter().find_map(|game| {
            let index = self
                .belonging_to(game)
                .iter()
                .position(|account| account.id == id)?;

            Some((game, index))
        })
    }

    /// The game the account belongs to.
    pub(crate) fn home_of(&self, id: AccountId) -> Option<Game> {
        self.place_of(id).map(|(game, _)| game)
    }

    /// The account with this id, unless it was deleted.
    pub(crate) fn get(&self, id: AccountId) -> Option<&Account> {
        let (game, index) = self.place_of(id)?;
        self.homes[game.index()].get(index)
    }

    /// The account with this id, to change it.
    pub(crate) fn get_mut(&mut self, id: AccountId) -> Option<&mut Account> {
        let (game, index) = self.place_of(id)?;
        self.homes[game.index()].get_mut(index)
    }

    pub(crate) fn visible_games(&self, id: AccountId) -> GameSet {
        self.home_of(id)
            .zip(self.get(id))
            .map_or_else(GameSet::default, |(home, account)| {
                account.visible_games(home)
            })
    }

    /// The accounts `game` shows, its own and others', in "Your order".
    pub(crate) fn visible_in(&self, game: Game) -> Vec<&Account> {
        let mut shown: Vec<&Account> = self
            .all()
            .filter(|(home, account)| account.visible_games(*home).contains(game))
            .map(|(_, account)| account)
            .collect();

        shown.sort_by_key(|account| account.order);
        shown
    }

    /// Adds an account to `game`, last in "Your order".
    ///
    /// # Errors
    ///
    /// Fails when the game is full.
    pub(crate) fn add(
        &mut self,
        game: Game,
        details: AccountDetails,
    ) -> Result<AccountId, GameFull> {
        if self.belonging_to(game).len() >= MAX_ACCOUNTS_PER_GAME {
            return Err(GameFull);
        }

        let id = self.new_id();
        let order = self.next_order;
        self.next_order += 1;

        self.homes[game.index()].push(Account {
            id,
            username: details.username,
            password: details.password,
            note: details.note,
            region: details.region,
            riot_id: details.riot_id,
            shown_in: details.shown_in,
            last_played: [0; GAME_COUNT],
            order,
            stats: AccountStats::default(),
        });

        Ok(id)
    }

    /// Changes an account in place. Its ranks are forgotten when it now names another player.
    /// Does nothing if the account is gone.
    pub(crate) fn update(&mut self, id: AccountId, details: AccountDetails) {
        let Some(account) = self.get_mut(id) else {
            return;
        };

        if account.riot_id != details.riot_id || account.region != details.region {
            account.stats = AccountStats::default();
        }

        account.username = details.username;
        account.password = details.password;
        account.note = details.note;
        account.region = details.region;
        account.riot_id = details.riot_id;
        account.shown_in = details.shown_in;
    }

    /// Takes accounts out. Give the result to [`Accounts::restore`] to undo it.
    pub(crate) fn remove(&mut self, ids: &[AccountId]) -> Vec<Removed> {
        ids.iter()
            .filter_map(|&id| {
                let (home, index) = self.place_of(id)?;
                let account = self.homes[home.index()].remove(index);
                Some(Removed {
                    home,
                    index,
                    account,
                })
            })
            .collect()
    }

    /// Puts removed accounts back where they were and returns the ids of those there was room for.
    pub(crate) fn restore(&mut self, removed: Vec<Removed>) -> Vec<AccountId> {
        let mut restored = Vec::with_capacity(removed.len());

        // Going backwards undoes one removal at a time, so every saved position is right again.
        for Removed {
            home,
            index,
            account,
        } in removed.into_iter().rev()
        {
            let accounts = &mut self.homes[home.index()];
            if accounts.len() < MAX_ACCOUNTS_PER_GAME {
                restored.push(account.id);
                accounts.insert(index.min(accounts.len()), account);
            }
        }

        restored
    }

    /// Makes `sequence` the order of those accounts. They share out the places they already had,
    /// so accounts that are not in it stay where they are.
    pub(crate) fn order_as(&mut self, sequence: &[AccountId]) {
        let known: Vec<(AccountId, u32)> = sequence
            .iter()
            .filter_map(|&id| Some((id, self.get(id)?.order)))
            .collect();

        let mut places: Vec<u32> = known.iter().map(|&(_, place)| place).collect();
        places.sort_unstable();

        for ((id, _), place) in known.into_iter().zip(places) {
            if let Some(account) = self.get_mut(id) {
                account.order = place;
            }
        }
    }

    /// The accounts of every game that match `query`. Those whose note or username starts with it
    /// come first, then the most recently played.
    pub(crate) fn search(&self, query: &str) -> Vec<(Game, &Account)> {
        let starts_with_query = |account: &Account| {
            !query.is_empty()
                && [&account.note, &account.username]
                    .into_iter()
                    .any(|field| find_ignoring_case(field, query) == Some(0))
        };

        let mut found: Vec<(Game, &Account)> = self
            .all()
            .filter(|(_, account)| account.matches(query))
            .collect();

        found.sort_by_key(|(_, account)| {
            (
                !starts_with_query(account),
                Reverse(account.last_played_anywhere()),
            )
        });

        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::Account;

    const GAME: Game = Game::League;

    /// One game whose accounts are named a, b, c... in the order they were added.
    fn accounts_with(count: u8) -> Accounts {
        let mut accounts = Accounts::default();
        for offset in 0..count {
            accounts
                .add(GAME, details(&char::from(b'a' + offset).to_string()))
                .expect("room");
        }

        accounts
    }

    fn details(username: &str) -> AccountDetails {
        AccountDetails {
            username: username.to_owned(),
            password: "password".into(),
            ..AccountDetails::default()
        }
    }

    fn order_of(accounts: &Accounts) -> String {
        accounts
            .visible_in(GAME)
            .iter()
            .map(|account| account.username.as_str())
            .collect()
    }

    fn id_of(accounts: &Accounts, row: usize) -> AccountId {
        accounts.visible_in(GAME)[row].id
    }

    fn account_named(accounts: &Accounts, name: &str) -> Account {
        accounts.search(name)[0].1.clone()
    }

    #[test]
    fn ordering_accounts_as_they_were_shown_makes_that_their_order() {
        let mut accounts = accounts_with(4);
        let sorted = [2, 0, 3, 1].map(|row| id_of(&accounts, row));

        accounts.order_as(&sorted);
        assert_eq!(order_of(&accounts), "cadb");
    }

    #[test]
    fn ordering_some_accounts_leaves_the_others_where_they_are() {
        let mut accounts = accounts_with(5);
        let swapped = [3, 1].map(|row| id_of(&accounts, row));

        accounts.order_as(&swapped);
        assert_eq!(order_of(&accounts), "adcbe");

        accounts.order_as(&[]);
        assert_eq!(order_of(&accounts), "adcbe");
    }

    #[test]
    fn deleted_accounts_in_an_order_are_ignored() {
        let mut accounts = accounts_with(4);
        let reversed = [3, 2, 1, 0].map(|row| id_of(&accounts, row));

        accounts.remove(&[reversed[1]]);
        accounts.order_as(&reversed);
        assert_eq!(order_of(&accounts), "dba");
    }

    #[test]
    fn deleting_several_accounts_and_putting_them_back_restores_the_list() {
        let mut accounts = accounts_with(6);
        let doomed = [1, 4, 2].map(|row| id_of(&accounts, row));

        let removed = accounts.remove(&doomed);
        assert_eq!(order_of(&accounts), "adf");

        assert_eq!(accounts.restore(removed).len(), 3);
        let saved: String = accounts
            .belonging_to(GAME)
            .iter()
            .map(|account| account.username.as_str())
            .collect();

        assert_eq!(saved, "abcdef");
    }

    #[test]
    fn saving_a_new_account_adds_it_with_every_detail() {
        let mut accounts = accounts_with(1);
        let saved = accounts
            .add(
                GAME,
                AccountDetails {
                    note: "Main".to_owned(),
                    region: "EUW".to_owned(),
                    ..details("haku")
                },
            )
            .expect("room");

        let account = accounts.get(saved).expect("saved");
        assert_eq!(account.username, "haku");
        assert_eq!(account.password.expose(), "password");
        assert_eq!(account.note, "Main");
        assert_eq!(account.region, "EUW");
        assert_eq!(order_of(&accounts), "ahaku");
    }

    #[test]
    fn saving_over_an_account_changes_it_in_place() {
        let mut accounts = accounts_with(2);
        let first = id_of(&accounts, 0);

        accounts.update(
            first,
            AccountDetails {
                password: "new".into(),
                ..details("renamed")
            },
        );

        assert_eq!(order_of(&accounts), "renamedb");
        assert_eq!(accounts.get(first).expect("kept").password.expose(), "new");
    }

    #[test]
    fn a_full_game_refuses_another_account() {
        let mut accounts = accounts_with(0);
        for number in 0..MAX_ACCOUNTS_PER_GAME {
            accounts
                .add(GAME, details(&number.to_string()))
                .expect("room");
        }

        assert_eq!(accounts.add(GAME, details("one more")), Err(GameFull));
        assert!(accounts.add(Game::Valorant, details("elsewhere")).is_ok());
    }

    #[test]
    fn playing_an_account_in_one_game_leaves_it_unplayed_in_the_others() {
        let accounts = accounts_with(1);
        let mut account = account_named(&accounts, "a");
        account.last_played[Game::Tactics.index()] = 1000;

        assert_eq!(account.last_played_in(Game::League), None);
        assert_eq!(account.last_played_in(Game::Tactics), Some(1000));
        assert_eq!(account.last_played_anywhere(), 1000);
    }

    #[test]
    fn a_search_puts_names_that_start_with_it_before_recent_ones() {
        let mut accounts = Accounts::default();
        let recent = accounts.add(GAME, details("my main")).expect("room");
        accounts
            .add(Game::Valorant, details("main two"))
            .expect("room");

        accounts.get_mut(recent).expect("added").last_played[0] = 5000;

        let names = |query: &str| -> Vec<String> {
            accounts
                .search(query)
                .iter()
                .map(|(_, account)| account.username.clone())
                .collect()
        };

        assert_eq!(names("MAIN"), ["main two", "my main"]);
        assert_eq!(names(""), ["my main", "main two"]);
    }
}
