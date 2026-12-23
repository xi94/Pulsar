//! Pieces of the library that the settings page shows as previews.

use pgui::prelude::*;

use super::{LibraryView, card, standing};
use crate::accounts::games::{Game, RankedGame};
use crate::accounts::library::{AccountDetails, Library};
use crate::accounts::stats::{AccountStats, QueueRank, Tier};
use crate::accounts::{Account, Standing};
use crate::settings::{RankBorder, RankEmblem};

/// A made-up account, for showing how ranks look to someone who has no ranked account.
#[derive(Debug, Default)]
pub(crate) struct SampleAccounts {
    library: Library,
}

impl SampleAccounts {
    /// An account for showing how ranks look: the user's own first ranked one in League, or else a
    /// made-up one.
    pub(crate) fn ranked<'a>(&'a mut self, library: &'a Library) -> Option<&'a Account> {
        let own = library
            .belonging_to(Game::League)
            .iter()
            .find(|account| account.standing(RankedGame::League) == Standing::Ranked);

        own.or_else(|| self.made_up())
    }

    fn made_up(&mut self) -> Option<&Account> {
        if self.library.belonging_to(Game::League).is_empty() {
            self.make_up();
        }

        self.library.belonging_to(Game::League).first()
    }

    fn make_up(&mut self) {
        let details = AccountDetails {
            username: "Pulsar".to_owned(),
            riot_id: "Pulsar#EUW".to_owned(),
            region: "EUW".to_owned(),
            ..AccountDetails::default()
        };

        let added = self.library.add(Game::League, details);
        let Some(account) = added.ok().and_then(|id| self.library.get_mut(id)) else {
            return;
        };

        account.stats = AccountStats {
            level: 212,
            fetched_at: 1,
            solo: QueueRank {
                tier: Tier::Diamond,
                division: 2,
                lp: 64,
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

/// Shows an account as the card it is in the library.
pub(crate) fn show_card_sample(ui: &mut Ui<'_>, view: &LibraryView<'_>, account: &Account) {
    let size = Vec2::new(card::min_width(ui, view), card::height(ui, view));

    Frame::card()
        .margin(Margin::default())
        .size(size)
        .show(ui, |ui| card::show(ui, view, account, 0.0));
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
    fn the_made_up_account_is_ranked_and_only_made_up_once() {
        let library = Library::default();
        let mut samples = SampleAccounts::default();

        for _ in 0..2 {
            let account = samples.ranked(&library);
            let standing = account.map(|account| account.standing(RankedGame::League));

            assert_eq!(standing, Some(Standing::Ranked));
        }

        assert_eq!(samples.library.belonging_to(Game::League).len(), 1);
    }
}
