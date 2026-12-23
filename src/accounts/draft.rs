//! An account being written in a form, before it is saved.
//!
//! The rules live here rather than on the screen, so every form that edits accounts agrees on
//! what is complete.

use zeroize::Zeroizing;

use crate::accounts::games::{Game, GameSet};
use crate::accounts::library::AccountDetails;
use crate::accounts::stats::RiotId;
use crate::accounts::{Account, Secret};

/// The text in an account form.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct AccountDraft {
    /// The sign-in name.
    pub(crate) username: String,

    pub(crate) password: DraftPassword,

    /// The user's own words.
    pub(crate) note: String,

    /// The Riot ID before the `#`.
    pub(crate) riot_name: String,

    /// The Riot ID after the `#`.
    pub(crate) riot_tag: String,

    /// The region's code, or empty.
    pub(crate) region: String,

    /// The games to show the account in. Never empty.
    pub(crate) shown_in: GameSet,
}

/// The password being typed, wiped when the form closes.
#[derive(Clone, Default, PartialEq, Eq)]
pub(crate) struct DraftPassword(pub Zeroizing<String>);

impl std::fmt::Debug for DraftPassword {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("DraftPassword(..)")
    }
}

/// Something that keeps a form from being saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Problem {
    /// The username is empty.
    NoUsername,

    /// The password is empty.
    NoPassword,

    /// The Riot ID is incomplete or too long.
    BadRiotId,

    /// There is a Riot ID, but no region to look it up in.
    NoRegion,
}

impl Problem {
    /// What to tell the user next to the field.
    pub(crate) const fn message(self) -> &'static str {
        match self {
            Self::NoUsername | Self::NoPassword => "Required",
            Self::BadRiotId => "Add the name and tag",
            Self::NoRegion => "Pick a region",
        }
    }
}

impl AccountDraft {
    /// An empty form for a new account in `game`.
    pub(crate) fn new(game: Game) -> Self {
        Self {
            shown_in: GameSet::only(game),
            ..Self::default()
        }
    }

    /// A form filled in with an account that belongs to `home`.
    pub(crate) fn from_account(account: &Account, home: Game) -> Self {
        // A Riot ID that does not parse goes into the name field whole, so nothing is lost.
        let (name, tag) = account
            .parsed_riot_id()
            .map_or((account.riot_id.as_str(), ""), |id| (id.name, id.tag));

        Self {
            username: account.username.clone(),
            password: DraftPassword(Zeroizing::new(account.password.expose().to_owned())),
            note: account.note.clone(),
            riot_name: name.to_owned(),
            riot_tag: tag.to_owned(),
            region: account.region.clone(),
            shown_in: account.visible_games(home),
        }
    }

    /// `Name#TAG` from the two fields, or empty when both are.
    pub(crate) fn riot_id(&self) -> String {
        match (self.riot_name.trim(), self.riot_tag.trim()) {
            ("", "") => String::new(),
            (name, tag) => format!("{name}#{tag}"),
        }
    }

    /// Spreads a whole Riot ID typed or pasted into one field over both. A lone `#` at the end of
    /// the name is dropped. Returns whether the tag field should now have the keyboard.
    pub(crate) fn split_riot_id(&mut self) -> bool {
        if let Some((name, tag)) = self.riot_name.split_once('#') {
            let (name, tag) = (name.trim().to_owned(), tag.trim().to_owned());
            self.riot_name = name;
            if !tag.is_empty() {
                self.riot_tag = tag;
            }

            return true;
        }

        if let Some((name, tag)) = self.riot_tag.split_once('#') {
            let (name, tag) = (name.trim().to_owned(), tag.trim().to_owned());
            if tag.is_empty() {
                self.riot_tag = name;
            } else {
                if !name.is_empty() {
                    self.riot_name = name;
                }

                self.riot_tag = tag;
            }

            return true;
        }

        false
    }

    /// Whether `game` is the only one left, which cannot be turned off.
    pub(crate) fn is_only_game(&self, game: Game) -> bool {
        self.shown_in == GameSet::only(game)
    }

    /// Shows or hides the account in `game`, keeping at least one game.
    pub(crate) fn toggle_game(&mut self, game: Game) {
        if !self.is_only_game(game) {
            self.shown_in.toggle(game);
        }
    }

    /// Whether the Riot ID needs a region. Valorant looks accounts up without one.
    fn needs_region(&self) -> bool {
        !self.riot_id().is_empty() && self.shown_in != GameSet::only(Game::Valorant)
    }

    /// Everything that is missing, in the order the form shows it.
    pub(crate) fn problems(&self) -> Vec<Problem> {
        let riot_id = self.riot_id();
        let bad_riot_id = !riot_id.is_empty() && RiotId::parse(&riot_id).is_none();

        [
            (self.username.is_empty(), Problem::NoUsername),
            (self.password.0.is_empty(), Problem::NoPassword),
            (bad_riot_id, Problem::BadRiotId),
            (
                self.needs_region() && self.region.is_empty(),
                Problem::NoRegion,
            ),
        ]
        .into_iter()
        .filter_map(|(missing, problem)| missing.then_some(problem))
        .collect()
    }

    /// The account the form describes.
    pub(crate) fn details(&self) -> AccountDetails {
        AccountDetails {
            username: self.username.clone(),
            password: Secret::from(self.password.0.as_str()),
            note: self.note.clone(),
            region: self.region.clone(),
            riot_id: self.riot_id(),
            shown_in: self.shown_in,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn complete() -> AccountDraft {
        let mut draft = AccountDraft::new(Game::League);
        draft.username = "user".to_owned();
        draft.password.0.push_str("secret");
        draft
    }

    #[test]
    fn only_the_sign_in_is_required() {
        assert_eq!(complete().problems(), []);
        assert_eq!(
            AccountDraft::new(Game::League).problems(),
            [Problem::NoUsername, Problem::NoPassword]
        );
    }

    #[test]
    fn a_riot_id_needs_both_parts_and_a_region() {
        let mut draft = complete();
        draft.riot_name = "Side Note".to_owned();
        assert_eq!(draft.problems(), [Problem::BadRiotId, Problem::NoRegion]);

        draft.riot_tag = "EUW".to_owned();
        assert_eq!(draft.problems(), [Problem::NoRegion]);

        draft.region = "EUW".to_owned();
        assert_eq!(draft.problems(), []);
        assert_eq!(draft.details().riot_id, "Side Note#EUW");
    }

    #[test]
    fn an_account_that_is_only_in_valorant_needs_no_region() {
        let mut draft = complete();
        draft.shown_in = GameSet::only(Game::Valorant);
        draft.riot_name = "Side Note#EUW".to_owned();
        assert!(draft.split_riot_id());
        assert_eq!(draft.problems(), []);

        draft.toggle_game(Game::League);
        assert_eq!(draft.problems(), [Problem::NoRegion]);
    }

    #[test]
    fn a_whole_riot_id_in_either_field_fills_both() {
        let mut draft = complete();
        draft.riot_tag = "Side Note # Pijon".to_owned();
        assert!(draft.split_riot_id());
        assert_eq!(
            (draft.riot_name.as_str(), draft.riot_tag.as_str()),
            ("Side Note", "Pijon")
        );

        draft.riot_name = "Other#".to_owned();
        assert!(draft.split_riot_id());
        assert_eq!(
            (draft.riot_name.as_str(), draft.riot_tag.as_str()),
            ("Other", "Pijon")
        );

        draft.riot_tag = "#New".to_owned();
        assert!(draft.split_riot_id());
        assert_eq!(
            (draft.riot_name.as_str(), draft.riot_tag.as_str()),
            ("Other", "New")
        );

        assert!(!draft.split_riot_id());
    }

    #[test]
    fn the_last_game_cannot_be_turned_off() {
        let mut draft = AccountDraft::new(Game::Tactics);
        draft.toggle_game(Game::Tactics);
        assert!(draft.is_only_game(Game::Tactics));

        draft.toggle_game(Game::League);
        draft.toggle_game(Game::Tactics);
        assert!(draft.is_only_game(Game::League));
    }
}
