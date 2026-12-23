//! The games Pulsar signs in to.

use riot_client::Product;

/// How many games Pulsar knows.
pub(crate) const GAME_COUNT: usize = 5;

/// One of the games. The order is the default order of the rail, and the position of each game is
/// what old vaults call it by, so new games go at the end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Game {
    /// League of Legends.
    League,

    /// Teamfight Tactics.
    Tactics,

    Valorant,

    /// 2XKO.
    TwoXko,

    /// Legends of Runeterra.
    Runeterra,
}

/// The games that have ranks to look up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum RankedGame {
    /// League of Legends, by its solo queue.
    League,

    /// Teamfight Tactics.
    Tactics,

    /// Valorant's competitive mode.
    Valorant,
}

impl Game {
    /// Every game, in the default order.
    pub(crate) const ALL: [Self; GAME_COUNT] = [
        Self::League,
        Self::Tactics,
        Self::Valorant,
        Self::TwoXko,
        Self::Runeterra,
    ];

    /// The full name. Saved files identify games by it, so it never changes.
    pub(crate) const fn title(self) -> &'static str {
        match self {
            Self::League => "League of Legends",
            Self::Tactics => "Teamfight Tactics",
            Self::Valorant => "Valorant",
            Self::TwoXko => "2XKO",
            Self::Runeterra => "Legends of Runeterra",
        }
    }

    /// The name used where room is short.
    pub(crate) const fn short_title(self) -> &'static str {
        match self {
            Self::League => "LoL",
            Self::Tactics => "TFT",
            Self::Valorant => "Valorant",
            Self::TwoXko => "2XKO",
            Self::Runeterra => "LoR",
        }
    }

    /// What files that belong to the game are called.
    pub(crate) const fn file_name(self) -> &'static str {
        match self {
            Self::League => "league_of_legends",
            Self::Tactics => "teamfighttactics",
            Self::Valorant => "valorant",
            Self::TwoXko => "lion",
            Self::Runeterra => "bacon",
        }
    }

    /// The game as the Riot Client knows it.
    pub(crate) const fn product(self) -> Product {
        match self {
            Self::League => Product::LeagueOfLegends,
            Self::Tactics => Product::TeamfightTactics,
            Self::Valorant => Product::Valorant,
            Self::TwoXko => Product::TwoXko,
            Self::Runeterra => Product::LegendsOfRuneterra,
        }
    }

    /// Which part of the banner stays in view, from 0 at the top to 1 at the bottom.
    pub(crate) const fn banner_focus(self) -> f32 {
        match self {
            Self::League => 0.18,
            Self::Tactics => 0.24,
            Self::Valorant => 0.31,
            Self::TwoXko => 0.23,
            Self::Runeterra => 0.38,
        }
    }

    /// Which ranks the game shows, for the games that have them.
    pub(crate) const fn ranked(self) -> Option<RankedGame> {
        match self {
            Self::League => Some(RankedGame::League),
            Self::Tactics => Some(RankedGame::Tactics),
            Self::Valorant => Some(RankedGame::Valorant),
            Self::TwoXko | Self::Runeterra => None,
        }
    }

    /// The game's position in [`Game::ALL`].
    pub(crate) const fn index(self) -> usize {
        self as usize
    }

    /// The game with this full name.
    pub(crate) fn from_title(title: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|game| game.title() == title)
    }

    /// The game that the Riot Client calls `product`.
    pub(crate) fn from_product(product: Product) -> Option<Self> {
        Self::ALL.into_iter().find(|game| game.product() == product)
    }
}

/// A set of games.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct GameSet(u16);

impl GameSet {
    pub(crate) const fn only(game: Game) -> Self {
        Self(1 << game as u16)
    }

    /// Reads the bit set old vaults used, where bit 0 is the first game. Bits for games this
    /// version does not know are dropped.
    pub(crate) fn from_mask(mask: u16) -> Self {
        Game::ALL
            .into_iter()
            .filter(|game| mask & (1 << *game as u16) != 0)
            .collect()
    }

    pub(crate) const fn contains(self, game: Game) -> bool {
        self.0 & (1 << game as u16) != 0
    }

    /// Whether the set has no games.
    pub(crate) const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Adds `game`, or takes it out if it was in.
    pub(crate) fn toggle(&mut self, game: Game) {
        self.0 ^= 1 << game as u16;
    }

    /// The games in the set, in the default order.
    pub(crate) fn iter(self) -> impl Iterator<Item = Game> {
        Game::ALL
            .into_iter()
            .filter(move |game| self.contains(*game))
    }
}

impl FromIterator<Game> for GameSet {
    fn from_iter<I: IntoIterator<Item = Game>>(games: I) -> Self {
        let mut set = Self::default();
        for game in games {
            set.0 |= 1 << game as u16;
        }

        set
    }
}
