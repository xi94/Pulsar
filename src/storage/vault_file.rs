//! What is inside the vault: every account as JSON, before it is encrypted.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use zeroize::Zeroizing;

use crate::accounts::games::{GAME_COUNT, Game, GameSet};
use crate::accounts::library::Library;
use crate::accounts::region;
use crate::accounts::stats::AccountStats;
use crate::accounts::{Account, AccountId, Secret};
use crate::storage::{Error, Result};

/// The part of a game's entry that says which game it is.
#[derive(Deserialize)]
struct GameTitle {
    #[serde(default)]
    title: String,
}

#[derive(Deserialize)]
struct SavedGame {
    #[serde(default)]
    accounts: Vec<SavedAccount>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SavedAccount {
    username: String,
    note: String,
    region: String,
    riot_id: String,
    password: Secret,
    last_played: Option<BTreeMap<String, i64>>,
    order: u32,
    stats: Option<AccountStats>,
    visible_in: Option<Vec<String>>,

    /// From before each game had its own time.
    last_used: i64,

    /// From before games were named, one bit for each.
    visible_mask: u16,
}

#[derive(Serialize)]
struct GameOut<'a> {
    title: &'a str,
    accounts: Vec<AccountOut<'a>>,
}

#[derive(Serialize)]
struct AccountOut<'a> {
    username: &'a str,
    note: &'a str,
    region: &'a str,
    riot_id: &'a str,
    password: &'a Secret,
    last_played: BTreeMap<&'a str, i64>,
    order: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    stats: Option<&'a AccountStats>,
    #[serde(skip_serializing_if = "Option::is_none")]
    visible_in: Option<Vec<&'a str>>,
}

/// An entry of the saved list.
#[derive(Serialize)]
#[serde(untagged)]
enum EntryOut<'a> {
    Known(GameOut<'a>),
    Unlisted(&'a RawValue),
}

/// Reads the decrypted vault.
pub(crate) fn decode(plain: &[u8]) -> Result<Library> {
    let entries: Vec<&RawValue> = serde_json::from_slice(plain).map_err(damaged_contents)?;
    let mut library = Library::default();

    for entry in entries {
        let GameTitle { title } = serde_json::from_str(entry.get()).map_err(damaged_contents)?;

        if let Some(game) = Game::from_title(&title) {
            let saved: SavedGame = serde_json::from_str(entry.get()).map_err(damaged_contents)?;
            for account in saved.accounts {
                library.load(game, account.into_account(game));
            }
        } else {
            library.unlisted.push(Secret::from(entry.get()));
        }
    }

    library.number_unordered();
    Ok(library)
}

/// Turns the library into what [`decode`] reads.
pub(crate) fn encode(library: &Library) -> Result<Zeroizing<Vec<u8>>> {
    let known = Game::ALL.into_iter().map(|game| {
        let accounts = library
            .belonging_to(game)
            .iter()
            .map(AccountOut::new)
            .collect();

        Ok(EntryOut::Known(GameOut {
            title: game.title(),
            accounts,
        }))
    });

    let unlisted = library.unlisted.iter().map(|entry| {
        serde_json::from_str(entry.expose())
            .map(EntryOut::Unlisted)
            .map_err(Error::Encode)
    });

    let entries: Vec<EntryOut<'_>> = known.chain(unlisted).collect::<Result<_>>()?;

    // Measuring first means the buffer never grows, which would leave copies of the passwords
    // behind in memory that was already freed.
    let mut length = ByteCount(0);
    serde_json::to_writer(&mut length, &entries).map_err(Error::Encode)?;

    let mut plain = Zeroizing::new(Vec::with_capacity(length.0));
    serde_json::to_writer(&mut *plain, &entries).map_err(Error::Encode)?;
    Ok(plain)
}

/// Keeps where the contents stopped making sense and drops the rest of the parser's message,
/// which can quote the text it stumbled over.
#[expect(clippy::needless_pass_by_value, reason = "it is handed to map_err")]
fn damaged_contents(error: serde_json::Error) -> Error {
    Error::DamagedContents {
        line: error.line(),
        column: error.column(),
    }
}

struct ByteCount(usize);

impl std::io::Write for ByteCount {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0 += bytes.len();
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl SavedAccount {
    fn into_account(self, home: Game) -> Account {
        let mut last_played = [0; GAME_COUNT];
        match self.last_played {
            Some(played) => {
                for game in Game::ALL {
                    last_played[game.index()] = played.get(game.title()).copied().unwrap_or(0);
                }
            }
            None => last_played[home.index()] = self.last_used,
        }

        let shown_in = match self.visible_in {
            Some(titles) => titles
                .iter()
                .filter_map(|title| Game::from_title(title))
                .collect(),
            None => GameSet::from_mask(self.visible_mask),
        };

        Account {
            id: AccountId(0),
            username: self.username,
            password: self.password,
            note: self.note,
            region: region::current_code(&self.region).to_owned(),
            riot_id: self.riot_id,
            shown_in,
            last_played,
            order: self.order,
            stats: self.stats.unwrap_or_default(),
        }
    }
}

impl<'a> AccountOut<'a> {
    fn new(account: &'a Account) -> Self {
        let last_played = Game::ALL
            .into_iter()
            .filter_map(|game| Some((game.title(), account.last_played_in(game)?)))
            .collect();

        let has_stats = account.stats.was_fetched() || account.stats.valorant.fetched_at != 0;
        let visible_in = (!account.shown_in.is_empty())
            .then(|| account.shown_in.iter().map(Game::title).collect());

        Self {
            username: &account.username,
            note: &account.note,
            region: &account.region,
            riot_id: &account.riot_id,
            password: &account.password,
            last_played,
            order: account.order,
            stats: has_stats.then_some(&account.stats),
            visible_in,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_damaged_vault_never_quotes_a_password() {
        let plain = br#"[{"title": "Valorant", "accounts": [{"password": "hunter2", "order": "hunter2"}]}]"#;
        let error = decode(plain).expect_err("the order is not a number");

        assert!(matches!(error, Error::DamagedContents { .. }));
        assert!(!format!("{error} {error:?}").contains("hunter2"));
    }

    #[test]
    fn a_game_this_version_does_not_know_is_kept_word_for_word() {
        const ENTRY: &str =
            r#"{"title":"Unheard Of","accounts":[{"password":"hunter2","new":[1]}]}"#;

        let library = decode(format!("[{ENTRY}]").as_bytes()).expect("readable");
        assert!(!format!("{library:?}").contains("hunter2"));

        let saved = encode(&library).expect("encode");
        assert!(String::from_utf8_lossy(&saved).contains(ENTRY));
    }

    #[test]
    fn valorant_ranks_are_saved_without_a_league_lookup() {
        let plain = br#"[{"title": "Valorant", "accounts": [
            {"username": "a", "stats": {"valorant": {"level": 40, "fetched_at": 7}}}]}]"#;

        let saved = encode(&decode(plain).expect("readable")).expect("encode");
        let again = decode(&saved).expect("readable");
        assert_eq!(
            again.belonging_to(Game::Valorant)[0].stats.valorant.level,
            40
        );
    }
}
