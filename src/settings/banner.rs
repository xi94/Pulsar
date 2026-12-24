//! The look of each game's banner, and the part of it that shows.

use pgui::{Choice as _, choices};
use serde::{Deserialize, Serialize};

use super::Settings;
use crate::accounts::games::Game;

choices! {
    /// The ready-made ways for a banner to fill the window.
    pub(crate) enum BannerLayout {
        #[default]
        Top = "top", "Top";
        Side = "side", "Side";
        Full = "full", "Full";
        Dimmed = "dimmed", "Dimmed";
    }
}

/// The layout of a game's banner in the window. Every number is a share from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct BannerLook {
    /// Whether there is a banner at all.
    #[serde(rename = "shown")]
    pub(crate) is_shown: bool,

    pub(crate) strength: f32,

    /// The share of the window's height it covers.
    pub(crate) height: f32,

    /// The share of the banner that the fade from each edge takes.
    pub(crate) fade_top: f32,
    pub(crate) fade_bottom: f32,
    pub(crate) fade_left: f32,
    pub(crate) fade_right: f32,
}

impl Default for BannerLook {
    fn default() -> Self {
        Self {
            is_shown: true,
            strength: 0.58,
            height: 0.56,
            fade_top: 0.12,
            fade_bottom: 1.0,
            fade_left: 0.55,
            fade_right: 0.0,
        }
    }
}

impl BannerLook {
    /// Nothing but the banner behind the whole window.
    pub(crate) const FULL_WINDOW: Self = Self {
        is_shown: true,
        strength: 1.0,
        height: 1.0,
        fade_top: 0.0,
        fade_bottom: 0.0,
        fade_left: 0.0,
        fade_right: 0.0,
    };

    /// The look of a ready-made layout.
    pub(crate) fn of(layout: BannerLayout) -> Self {
        match layout {
            BannerLayout::Top => Self::default(),
            BannerLayout::Side => Self {
                strength: 0.9,
                fade_left: 1.0,
                ..Self::FULL_WINDOW
            },
            BannerLayout::Full => Self::FULL_WINDOW,
            BannerLayout::Dimmed => Self {
                strength: 0.3,
                ..Self::FULL_WINDOW
            },
        }
    }

    /// The layout that looks like this, unless the user made their own.
    pub(crate) fn layout(self) -> Option<BannerLayout> {
        let shown = Self {
            is_shown: true,
            ..self
        };

        BannerLayout::ALL
            .iter()
            .copied()
            .find(|&layout| Self::of(layout) == shown)
    }
}

/// Which part of a banner shows, from 0 at its left and top to 1 at its right and bottom.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BannerPosition {
    pub(crate) across: f32,
    pub(crate) down: f32,
}

impl Settings {
    /// Which part of `game`'s banner shows, unless the user left it where it was.
    pub(crate) fn banner_position(&self, game: Game) -> Option<BannerPosition> {
        const MIDDLE: f32 = 0.5;

        let title = game.title();
        let across = self.banner_positions_across.get(title).copied();
        let down = self.banner_positions.get(title).copied();
        if across.is_none() && down.is_none() {
            return None;
        }

        Some(BannerPosition {
            across: across.unwrap_or(MIDDLE),
            down: down.unwrap_or_else(|| game.banner_focus()),
        })
    }

    /// Shows another part of `game`'s banner, or its usual part.
    pub(crate) fn move_banner(&mut self, game: Game, position: Option<BannerPosition>) {
        let title = game.title();

        if let Some(BannerPosition { across, down }) = position {
            self.banner_positions.insert(title.to_owned(), down);
            self.banner_positions_across
                .insert(title.to_owned(), across);
        } else {
            self.banner_positions.remove(title);
            self.banner_positions_across.remove(title);
        }
    }

    pub(crate) fn banner_look(&self, game: Game) -> BannerLook {
        self.banner_looks
            .get(game.title())
            .copied()
            .unwrap_or_default()
    }

    pub(crate) fn set_banner_look(&mut self, game: Game, look: BannerLook) {
        self.banner_looks.insert(game.title().to_owned(), look);
    }

    /// Makes the banners of all games fill the window like the one of `game`.
    pub(crate) fn share_banner_look(&mut self, game: Game) {
        let look = self.banner_look(game);

        for game in Game::ALL {
            self.set_banner_look(game, look);
        }
    }

    /// Whether all banners fill the window like the one of `game`.
    pub(crate) fn is_banner_look_shared(&self, game: Game) -> bool {
        let look = self.banner_look(game);
        Game::ALL.iter().all(|&game| self.banner_look(game) == look)
    }

    /// Whether `game` has an image behind its accounts.
    pub(crate) fn shows_banner(&self, game: Game) -> bool {
        self.show_banners && self.banner_look(game).is_shown
    }

    /// Whether the banner of `game` was moved or fills the window in another way than usual.
    pub(crate) fn is_banner_changed(&self, game: Game) -> bool {
        self.banner_position(game).is_some() || self.banner_look(game) != BannerLook::default()
    }

    /// Puts the banner of `game` back in place, with its usual look. The image stays.
    pub(crate) fn reset_banner(&mut self, game: Game) {
        self.move_banner(game, None);
        self.banner_looks.remove(game.title());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_layout_is_recognised_by_its_look() {
        for &layout in BannerLayout::ALL {
            assert_eq!(BannerLook::of(layout).layout(), Some(layout));
        }

        let own = BannerLook {
            height: 0.4,
            ..BannerLook::default()
        };

        assert_eq!(own.layout(), None);
    }

    #[test]
    fn games_can_go_without_a_banner_one_by_one_or_all_at_once() {
        let mut settings = Settings::default();
        let hidden = BannerLook {
            is_shown: false,
            ..BannerLook::default()
        };

        settings.set_banner_look(Game::League, hidden);
        assert!(!settings.shows_banner(Game::League));
        assert!(settings.shows_banner(Game::Valorant));

        settings.share_banner_look(Game::Valorant);
        assert!(settings.is_banner_look_shared(Game::League));
        assert!(settings.shows_banner(Game::League));

        settings.show_banners = false;
        assert!(!settings.shows_banner(Game::Valorant));
    }

    #[test]
    fn resetting_a_banner_leaves_the_others_alone() {
        let mut settings = Settings::default();
        let look = BannerLook::FULL_WINDOW;
        let position = BannerPosition {
            across: 0.2,
            down: 0.7,
        };

        for game in [Game::League, Game::Valorant] {
            settings.move_banner(game, Some(position));
            settings.set_banner_look(game, look);
        }

        settings.reset_banner(Game::League);

        assert!(!settings.is_banner_changed(Game::League));
        assert_eq!(settings.banner_position(Game::Valorant), Some(position));
        assert!(settings.is_banner_changed(Game::Valorant));
        assert_eq!(settings.banner_look(Game::Valorant), look);
    }
}
