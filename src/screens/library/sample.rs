//! Pieces of the library that the settings page shows as previews.

use pgui::prelude::*;

use super::{LibraryView, standing};
use crate::accounts::games::{Game, RankedGame};
use crate::accounts::stats::{AccountStats, QueueRank, Tier};
use crate::accounts::{Account, AccountDetails, Accounts, Standing};
use crate::settings::{RankBorder, RankEmblem};

/// Made-up accounts, for showing how things look to someone who has none like that.
#[derive(Debug, Default)]
pub(crate) struct SampleAccounts {
    accounts: Accounts,
}

impl SampleAccounts {
    /// An account for showing how ranks look: the user's own first ranked one in League, or else a
    /// made-up one.
    pub(crate) fn ranked<'a>(&'a mut self, accounts: &'a Accounts) -> Option<&'a Account> {
        let own = accounts
            .belonging_to(Game::League)
            .iter()
            .find(|account| account.standing(RankedGame::League) == Standing::Ranked);

        own.or_else(|| self.made_up())
    }

    /// Accounts for showing how the library looks: the user's own, or else made-up ones.
    pub(crate) fn accounts<'a>(&'a mut self, own: &'a Accounts) -> &'a Accounts {
        if own.visible_in(Game::League).is_empty() {
            self.make_up_once();
            &self.accounts
        } else {
            own
        }
    }

    fn made_up(&mut self) -> Option<&Account> {
        self.make_up_once();
        self.accounts.belonging_to(Game::League).first()
    }

    fn make_up_once(&mut self) {
        const SAMPLES: [(&str, Tier, u16); 3] = [
            ("Pulsar", Tier::Diamond, 64),
            ("Quasar", Tier::Gold, 21),
            ("Nebula", Tier::Emerald, 87),
        ];

        if self.accounts.belonging_to(Game::League).is_empty() {
            for (name, tier, lp) in SAMPLES {
                self.make_up(name, tier, lp);
            }
        }
    }

    fn make_up(&mut self, name: &str, tier: Tier, lp: u16) {
        let details = AccountDetails {
            username: name.to_owned(),
            riot_id: format!("{name}#EUW"),
            region: "EUW".to_owned(),
            ..AccountDetails::default()
        };

        let added = self.accounts.add(Game::League, details);
        let Some(account) = added.ok().and_then(|id| self.accounts.get_mut(id)) else {
            return;
        };

        account.stats = AccountStats {
            level: 212,
            fetched_at: 1,
            solo: QueueRank {
                tier,
                division: 2,
                lp,
                wins: 118,
                losses: 97,
            },
            ..AccountStats::default()
        };
    }
}

/// Shows what an emblem looks like in the space of `ui`.
pub(crate) fn show_emblem_sample(ui: &mut Ui<'_>, view: &LibraryView<'_>, emblem: RankEmblem) {
    const SIZE: Vec2 = Vec2::new(70.0, 70.0);
    const TIER: Tier = Tier::Emerald;

    let mut settings = view.settings.clone();
    settings.rank_emblem = emblem;
    let view = LibraryView {
        settings: &settings,
        game: Game::League,
        ..*view
    };

    show_centered(ui, |ui| {
        if let Some(picture) = standing::emblem(&view, TIER, 3) {
            ui.add(Image::new(picture, SIZE).contain().glowing());
        }
    });
}

/// Shows what an account's profile picture looks like in its rank's border.
pub(crate) fn show_border_sample(
    ui: &mut Ui<'_>,
    view: &LibraryView<'_>,
    border: RankBorder,
    account: Option<&Account>,
) {
    const SIZE: f32 = 56.0;

    let mut settings = view.settings.clone();
    settings.rank_border = border;
    let view = LibraryView {
        settings: &settings,
        game: Game::League,
        ..*view
    };

    show_centered(ui, |ui| {
        if let Some(account) = account {
            ui.add(standing::winged_avatar(&view, account, SIZE).with_ornament_room());
        }
    });
}

/// Shows something in the middle of a card that fills the space.
fn show_centered(ui: &mut Ui<'_>, add: impl FnOnce(&mut Ui<'_>)) {
    let size = ui.available_size();
    let layout = Layout::top_down().with_cross_align(Align::Center);

    Frame::card()
        .margin(Margin::default())
        .size(size)
        .show(ui, |ui| ui.centered_block("sample", 0.0, layout, add));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn made_up_accounts_are_ranked_and_only_made_up_once() {
        let accounts = Accounts::default();
        let mut samples = SampleAccounts::default();

        for _ in 0..2 {
            let account = samples.ranked(&accounts);
            let standing = account.map(|account| account.standing(RankedGame::League));

            assert_eq!(standing, Some(Standing::Ranked));
        }

        assert_eq!(samples.accounts.belonging_to(Game::League).len(), 3);
        assert!(!std::ptr::eq(
            samples.accounts(&accounts),
            &raw const accounts
        ));
    }
}
