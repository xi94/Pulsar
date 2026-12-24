//! The settings with a fixed set of choices. Those about looks that pgui has already, such as its
//! themes and patterns, are saved as they are.

use pgui::choices;

choices! {
    /// Which pages have a pattern behind them. The lock screen goes with the settings.
    pub(crate) enum PatternPlace {
        #[default]
        Everywhere = "everywhere", "Everywhere";
        Library = "library", "Library";
        Settings = "settings", "Settings";
    }
}

choices! {
    /// What falls in front of the background.
    pub(crate) enum Weather {
        #[default]
        Off = "off", "Off";
        Snow = "snow", "Snow";
        Rain = "rain", "Rain";
    }
}

choices! {
    /// What frames the profile picture of a ranked account.
    pub(crate) enum RankBorder {
        #[default]
        Wings = "wings", "Wings";
        Off = "off", "Off";
    }
}

choices! {
    /// The art beside the rank of an account.
    pub(crate) enum RankEmblem {
        #[default]
        Classic = "classic", "Classic";
        Helmet = "helmet", "Helmet";
    }
}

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

choices! {
    /// How a game's list is laid out.
    pub(crate) enum Arrangement {
        #[default]
        Cards = "cards", "Cards";
        WideCards = "wide_cards", "Wide cards";
        List = "list", "List";
    }
}
