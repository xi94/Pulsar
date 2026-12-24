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
    /// The frame around the profile picture of a ranked account.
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
    /// The layout of a game's list.
    pub(crate) enum Arrangement {
        #[default]
        Cards = "cards", "Cards";
        WideCards = "wide_cards", "Wide cards";
        List = "list", "List";
    }
}
