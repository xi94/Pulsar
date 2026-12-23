/// A game that the Riot Client starts.
///
/// ```
/// use riot_client::Product;
///
/// assert_eq!(Product::LeagueOfLegends.launch_name(), "league_of_legends");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Product {
    LeagueOfLegends,
    TeamfightTactics,
    Valorant,
    TwoXko,
    LegendsOfRuneterra,
}

impl Product {
    /// What Riot calls the game when it is started.
    pub const fn launch_name(self) -> &'static str {
        match self {
            Self::LeagueOfLegends => "league_of_legends",
            Self::TeamfightTactics => "teamfighttactics",
            Self::Valorant => "valorant",
            Self::TwoXko => "lion",
            Self::LegendsOfRuneterra => "bacon",
        }
    }
}
