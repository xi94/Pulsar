//! The themes that come with the library.
//!
//! A new one is a line in [`ThemeKind`] for its dark and its light side each, with their colours at
//! the end, and a [`ThemeFamily`] that has the two. All of them are in order of their names, after
//! the default.

use super::Theme;
use crate::{Choice, Color, choices};

choices! {
    /// The built-in themes. Each comes from a [`ThemeFamily`], which has a dark and a light one.
    pub enum ThemeKind {
        #[default]
        Dark = "dark", "Dark";
        Light = "light", "Light";
        Pink = "pink", "Pink";
        Blossom = "blossom", "Blossom";
        CatppuccinMocha = "catppuccin_mocha", "Catppuccin Mocha";
        CatppuccinLatte = "catppuccin_latte", "Catppuccin Latte";
        Crimson = "crimson", "Crimson";
        CrimsonLight = "crimson_light", "Crimson Light";
        Dracula = "dracula", "Dracula";
        DraculaLight = "dracula_light", "Dracula Light";
        Forest = "forest", "Forest";
        ForestLight = "forest_light", "Forest Light";
        Gruvbox = "gruvbox", "Gruvbox";
        GruvboxLight = "gruvbox_light", "Gruvbox Light";
        Mono = "mono", "Mono";
        MonoLight = "mono_light", "Mono Light";
        Nord = "nord", "Nord";
        NordLight = "nord_light", "Nord Light";
        Ocean = "ocean", "Ocean";
        OceanLight = "ocean_light", "Ocean Light";
        RosePine = "rose_pine", "Rosé Pine";
        RosePineDawn = "rose_pine_dawn", "Rosé Pine Dawn";
        TokyoNight = "tokyo_night", "Tokyo Night";
        TokyoNightDay = "tokyo_night_day", "Tokyo Night Day";
    }
}

choices! {
    /// Two themes that belong together, a dark and a light one.
    ///
    /// ```
    /// use pgui::prelude::*;
    ///
    /// // Switches between the dark and the light theme and stays in the family.
    /// fn counterpart(kind: ThemeKind) -> ThemeKind {
    ///     let is_light = kind.theme().is_light();
    ///     kind.family().theme(!is_light)
    /// }
    ///
    /// assert_eq!(counterpart(ThemeKind::Nord), ThemeKind::NordLight);
    /// assert_eq!(counterpart(ThemeKind::NordLight), ThemeKind::Nord);
    /// ```
    pub enum ThemeFamily {
        /// The plain dark and light themes.
        #[default]
        Classic = "classic", "Default";
        Blossom = "blossom", "Blossom";
        Catppuccin = "catppuccin", "Catppuccin";
        Crimson = "crimson", "Crimson";
        Dracula = "dracula", "Dracula";
        Forest = "forest", "Forest";
        Gruvbox = "gruvbox", "Gruvbox";
        /// Black, white and almost nothing in between.
        Mono = "mono", "Mono";
        Nord = "nord", "Nord";
        Ocean = "ocean", "Ocean";
        RosePine = "rose_pine", "Rosé Pine";
        TokyoNight = "tokyo_night", "Tokyo Night";
    }
}

impl ThemeFamily {
    /// The light or the dark theme of the family.
    pub fn theme(self, is_light: bool) -> ThemeKind {
        let (dark, light) = self.themes();
        if is_light { light } else { dark }
    }

    fn themes(self) -> (ThemeKind, ThemeKind) {
        match self {
            Self::Classic => (ThemeKind::Dark, ThemeKind::Light),
            Self::Blossom => (ThemeKind::Pink, ThemeKind::Blossom),
            Self::Catppuccin => (ThemeKind::CatppuccinMocha, ThemeKind::CatppuccinLatte),
            Self::Crimson => (ThemeKind::Crimson, ThemeKind::CrimsonLight),
            Self::Dracula => (ThemeKind::Dracula, ThemeKind::DraculaLight),
            Self::Forest => (ThemeKind::Forest, ThemeKind::ForestLight),
            Self::Gruvbox => (ThemeKind::Gruvbox, ThemeKind::GruvboxLight),
            Self::Mono => (ThemeKind::Mono, ThemeKind::MonoLight),
            Self::Nord => (ThemeKind::Nord, ThemeKind::NordLight),
            Self::Ocean => (ThemeKind::Ocean, ThemeKind::OceanLight),
            Self::RosePine => (ThemeKind::RosePine, ThemeKind::RosePineDawn),
            Self::TokyoNight => (ThemeKind::TokyoNight, ThemeKind::TokyoNightDay),
        }
    }
}

impl ThemeKind {
    /// The family with this theme and its dark or light counterpart.
    pub fn family(self) -> ThemeFamily {
        let has_this = |family: &ThemeFamily| {
            let (dark, light) = family.themes();
            self == dark || self == light
        };

        ThemeFamily::ALL
            .iter()
            .copied()
            .find(has_this)
            .unwrap_or_default()
    }

    /// The theme's colours.
    pub fn theme(self) -> &'static Theme {
        match self {
            Self::Dark => &DARK,
            Self::Light => &LIGHT,
            Self::Pink => &PINK,
            Self::Blossom => &BLOSSOM,
            Self::CatppuccinMocha => &CATPPUCCIN_MOCHA,
            Self::CatppuccinLatte => &CATPPUCCIN_LATTE,
            Self::Crimson => &CRIMSON,
            Self::CrimsonLight => &CRIMSON_LIGHT,
            Self::Dracula => &DRACULA,
            Self::DraculaLight => &DRACULA_LIGHT,
            Self::Forest => &FOREST,
            Self::ForestLight => &FOREST_LIGHT,
            Self::Gruvbox => &GRUVBOX,
            Self::GruvboxLight => &GRUVBOX_LIGHT,
            Self::Mono => &MONO,
            Self::MonoLight => &MONO_LIGHT,
            Self::Nord => &NORD,
            Self::NordLight => &NORD_LIGHT,
            Self::Ocean => &OCEAN,
            Self::OceanLight => &OCEAN_LIGHT,
            Self::RosePine => &ROSE_PINE,
            Self::RosePineDawn => &ROSE_PINE_DAWN,
            Self::TokyoNight => &TOKYO_NIGHT,
            Self::TokyoNightDay => &TOKYO_NIGHT_DAY,
        }
    }
}

impl From<ThemeKind> for Theme {
    fn from(kind: ThemeKind) -> Self {
        *kind.theme()
    }
}

const DARK: Theme = Theme {
    window: Color::rgba(18, 18, 20, 255),
    chrome: Color::rgba(24, 24, 27, 255),
    chrome_seam: Color::rgba(46, 46, 50, 255),
    surface: Color::rgba(26, 26, 29, 255),
    popup: Color::rgba(32, 32, 36, 255),
    field: Color::rgba(20, 20, 23, 255),
    control: Color::rgba(42, 42, 47, 255),
    control_hover: Color::rgba(56, 56, 62, 255),
    border: Color::rgba(64, 64, 70, 255),
    separator: Color::rgba(50, 50, 56, 255),
    row_hover: Color::rgba(38, 38, 43, 255),
    row_selected: Color::rgba(52, 52, 58, 255),
    track: Color::rgba(70, 70, 76, 255),
    text: Color::rgba(232, 232, 236, 255),
    text_dim: Color::rgba(150, 150, 158, 255),
    text_faint: Color::rgba(108, 108, 116, 255),
    scroll_thumb: Color::rgba(120, 120, 128, 190),
    scrim: Color::rgba(0, 0, 0, 150),
    shadow: Color::rgba(0, 0, 0, 255),
    success: Color::rgba(80, 200, 120, 255),
    error: Color::rgba(220, 90, 80, 255),
    default_accent: Color::rgba(119, 140, 221, 255),
};

const LIGHT: Theme = Theme {
    window: Color::rgba(236, 237, 241, 255),
    chrome: Color::rgba(248, 248, 250, 255),
    chrome_seam: Color::rgba(220, 221, 227, 255),
    surface: Color::rgba(252, 252, 253, 255),
    popup: Color::rgba(255, 255, 255, 255),
    field: Color::rgba(243, 244, 247, 255),
    control: Color::rgba(233, 234, 239, 255),
    control_hover: Color::rgba(221, 223, 230, 255),
    border: Color::rgba(210, 212, 220, 255),
    separator: Color::rgba(228, 229, 235, 255),
    row_hover: Color::rgba(242, 243, 247, 255),
    row_selected: Color::rgba(230, 231, 238, 255),
    track: Color::rgba(196, 198, 208, 255),
    text: Color::rgba(24, 25, 30, 255),
    text_dim: Color::rgba(92, 95, 108, 255),
    text_faint: Color::rgba(146, 149, 162, 255),
    scroll_thumb: Color::rgba(150, 152, 165, 170),
    scrim: Color::rgba(18, 20, 32, 80),
    shadow: Color::rgba(30, 34, 60, 255),
    success: Color::rgba(28, 150, 82, 255),
    error: Color::rgba(206, 60, 52, 255),
    default_accent: Color::rgba(119, 140, 221, 255),
};

const PINK: Theme = Theme {
    window: Color::rgba(15, 10, 14, 255),
    chrome: Color::rgba(21, 13, 19, 255),
    chrome_seam: Color::rgba(54, 26, 46, 255),
    surface: Color::rgba(25, 15, 23, 255),
    popup: Color::rgba(32, 18, 29, 255),
    field: Color::rgba(17, 10, 16, 255),
    control: Color::rgba(46, 24, 40, 255),
    control_hover: Color::rgba(64, 33, 56, 255),
    border: Color::rgba(80, 38, 68, 255),
    separator: Color::rgba(54, 27, 47, 255),
    row_hover: Color::rgba(40, 21, 35, 255),
    row_selected: Color::rgba(60, 30, 52, 255),
    track: Color::rgba(86, 44, 74, 255),
    text: Color::rgba(248, 228, 240, 255),
    text_dim: Color::rgba(196, 150, 178, 255),
    text_faint: Color::rgba(134, 94, 118, 255),
    scroll_thumb: Color::rgba(176, 98, 150, 190),
    scrim: Color::rgba(8, 0, 6, 160),
    shadow: Color::rgba(10, 0, 8, 255),
    success: Color::rgba(130, 222, 170, 255),
    error: Color::rgba(255, 92, 112, 255),
    default_accent: Color::rgba(255, 62, 158, 255),
};

const BLOSSOM: Theme = Theme {
    window: Color::rgba(250, 236, 241, 255),
    chrome: Color::rgba(255, 244, 248, 255),
    chrome_seam: Color::rgba(242, 214, 226, 255),
    surface: Color::rgba(255, 250, 252, 255),
    popup: Color::rgba(255, 253, 254, 255),
    field: Color::rgba(253, 240, 245, 255),
    control: Color::rgba(249, 226, 236, 255),
    control_hover: Color::rgba(244, 212, 226, 255),
    border: Color::rgba(238, 200, 216, 255),
    separator: Color::rgba(246, 224, 233, 255),
    row_hover: Color::rgba(252, 238, 244, 255),
    row_selected: Color::rgba(248, 222, 234, 255),
    track: Color::rgba(232, 196, 212, 255),
    text: Color::rgba(88, 50, 74, 255),
    text_dim: Color::rgba(150, 106, 132, 255),
    text_faint: Color::rgba(178, 132, 158, 255),
    scroll_thumb: Color::rgba(226, 170, 196, 190),
    scrim: Color::rgba(120, 60, 90, 60),
    shadow: Color::rgba(150, 70, 110, 255),
    success: Color::rgba(82, 176, 132, 255),
    error: Color::rgba(224, 84, 110, 255),
    default_accent: Color::rgba(238, 118, 168, 255),
};

const CATPPUCCIN_MOCHA: Theme = Theme {
    window: Color::rgba(24, 24, 37, 255),
    chrome: Color::rgba(17, 17, 27, 255),
    chrome_seam: Color::rgba(49, 50, 68, 255),
    surface: Color::rgba(30, 30, 46, 255),
    popup: Color::rgba(36, 36, 54, 255),
    field: Color::rgba(24, 24, 37, 255),
    control: Color::rgba(49, 50, 68, 255),
    control_hover: Color::rgba(69, 71, 90, 255),
    border: Color::rgba(69, 71, 90, 255),
    separator: Color::rgba(49, 50, 68, 255),
    row_hover: Color::rgba(40, 40, 58, 255),
    row_selected: Color::rgba(49, 50, 68, 255),
    track: Color::rgba(88, 91, 112, 255),
    text: Color::rgba(205, 214, 244, 255),
    text_dim: Color::rgba(166, 173, 200, 255),
    text_faint: Color::rgba(108, 112, 134, 255),
    scroll_thumb: Color::rgba(127, 132, 156, 200),
    scrim: Color::rgba(17, 17, 27, 160),
    shadow: Color::rgba(10, 10, 18, 255),
    success: Color::rgba(166, 227, 161, 255),
    error: Color::rgba(243, 139, 168, 255),
    default_accent: Color::rgba(203, 166, 247, 255),
};

const CATPPUCCIN_LATTE: Theme = Theme {
    window: Color::rgba(230, 233, 239, 255),
    chrome: Color::rgba(239, 241, 245, 255),
    chrome_seam: Color::rgba(204, 208, 218, 255),
    surface: Color::rgba(239, 241, 245, 255),
    popup: Color::rgba(245, 246, 249, 255),
    field: Color::rgba(230, 233, 239, 255),
    control: Color::rgba(220, 224, 232, 255),
    control_hover: Color::rgba(204, 208, 218, 255),
    border: Color::rgba(188, 192, 204, 255),
    separator: Color::rgba(220, 224, 232, 255),
    row_hover: Color::rgba(230, 233, 239, 255),
    row_selected: Color::rgba(220, 224, 232, 255),
    track: Color::rgba(172, 176, 190, 255),
    text: Color::rgba(76, 79, 105, 255),
    text_dim: Color::rgba(108, 111, 133, 255),
    text_faint: Color::rgba(140, 143, 161, 255),
    scroll_thumb: Color::rgba(156, 160, 176, 200),
    scrim: Color::rgba(76, 79, 105, 70),
    shadow: Color::rgba(76, 79, 105, 255),
    success: Color::rgba(64, 160, 43, 255),
    error: Color::rgba(210, 15, 57, 255),
    default_accent: Color::rgba(136, 57, 239, 255),
};

const CRIMSON: Theme = Theme {
    window: Color::rgba(34, 14, 19, 255),
    chrome: Color::rgba(40, 17, 22, 255),
    chrome_seam: Color::rgba(76, 34, 42, 255),
    surface: Color::rgba(45, 19, 25, 255),
    popup: Color::rgba(54, 23, 30, 255),
    field: Color::rgba(30, 12, 17, 255),
    control: Color::rgba(70, 31, 39, 255),
    control_hover: Color::rgba(88, 40, 50, 255),
    border: Color::rgba(98, 46, 57, 255),
    separator: Color::rgba(72, 32, 41, 255),
    row_hover: Color::rgba(60, 26, 34, 255),
    row_selected: Color::rgba(80, 36, 45, 255),
    track: Color::rgba(108, 52, 63, 255),
    text: Color::rgba(248, 232, 234, 255),
    text_dim: Color::rgba(200, 156, 163, 255),
    text_faint: Color::rgba(152, 106, 114, 255),
    scroll_thumb: Color::rgba(178, 110, 121, 190),
    scrim: Color::rgba(14, 0, 4, 150),
    shadow: Color::rgba(12, 0, 3, 255),
    success: Color::rgba(112, 214, 146, 255),
    error: Color::rgba(255, 140, 92, 255),
    default_accent: Color::rgba(232, 58, 84, 255),
};

const CRIMSON_LIGHT: Theme = Theme {
    window: Color::rgba(243, 231, 232, 255),
    chrome: Color::rgba(250, 242, 243, 255),
    chrome_seam: Color::rgba(228, 208, 211, 255),
    surface: Color::rgba(253, 249, 249, 255),
    popup: Color::rgba(255, 252, 252, 255),
    field: Color::rgba(247, 238, 239, 255),
    control: Color::rgba(239, 223, 225, 255),
    control_hover: Color::rgba(230, 209, 212, 255),
    border: Color::rgba(218, 191, 195, 255),
    separator: Color::rgba(235, 219, 221, 255),
    row_hover: Color::rgba(249, 240, 241, 255),
    row_selected: Color::rgba(239, 222, 225, 255),
    track: Color::rgba(207, 177, 182, 255),
    text: Color::rgba(52, 24, 30, 255),
    text_dim: Color::rgba(118, 80, 87, 255),
    text_faint: Color::rgba(160, 126, 132, 255),
    scroll_thumb: Color::rgba(178, 140, 147, 190),
    scrim: Color::rgba(46, 14, 22, 80),
    shadow: Color::rgba(74, 28, 38, 255),
    success: Color::rgba(34, 148, 84, 255),
    error: Color::rgba(196, 84, 20, 255),
    default_accent: Color::rgba(190, 28, 58, 255),
};

const DRACULA: Theme = Theme {
    window: Color::rgba(33, 34, 44, 255),
    chrome: Color::rgba(25, 26, 33, 255),
    chrome_seam: Color::rgba(68, 71, 90, 255),
    surface: Color::rgba(40, 42, 54, 255),
    popup: Color::rgba(46, 48, 62, 255),
    field: Color::rgba(33, 34, 44, 255),
    control: Color::rgba(68, 71, 90, 255),
    control_hover: Color::rgba(84, 88, 112, 255),
    border: Color::rgba(68, 71, 90, 255),
    separator: Color::rgba(52, 55, 70, 255),
    row_hover: Color::rgba(50, 52, 66, 255),
    row_selected: Color::rgba(68, 71, 90, 255),
    track: Color::rgba(84, 88, 112, 255),
    text: Color::rgba(248, 248, 242, 255),
    text_dim: Color::rgba(170, 175, 200, 255),
    text_faint: Color::rgba(98, 114, 164, 255),
    scroll_thumb: Color::rgba(98, 114, 164, 200),
    scrim: Color::rgba(12, 12, 18, 150),
    shadow: Color::rgba(10, 10, 15, 255),
    success: Color::rgba(80, 250, 123, 255),
    error: Color::rgba(255, 85, 85, 255),
    default_accent: Color::rgba(189, 147, 249, 255),
};

const DRACULA_LIGHT: Theme = Theme {
    window: Color::rgba(244, 239, 220, 255),
    chrome: Color::rgba(250, 246, 230, 255),
    chrome_seam: Color::rgba(224, 218, 196, 255),
    surface: Color::rgba(255, 251, 235, 255),
    popup: Color::rgba(255, 253, 243, 255),
    field: Color::rgba(248, 244, 227, 255),
    control: Color::rgba(236, 231, 211, 255),
    control_hover: Color::rgba(224, 218, 196, 255),
    border: Color::rgba(207, 201, 178, 255),
    separator: Color::rgba(234, 229, 209, 255),
    row_hover: Color::rgba(249, 245, 228, 255),
    row_selected: Color::rgba(236, 231, 211, 255),
    track: Color::rgba(189, 183, 160, 255),
    text: Color::rgba(31, 31, 31, 255),
    text_dim: Color::rgba(92, 87, 66, 255),
    text_faint: Color::rgba(142, 136, 112, 255),
    scroll_thumb: Color::rgba(158, 152, 128, 200),
    scrim: Color::rgba(40, 36, 20, 80),
    shadow: Color::rgba(60, 54, 30, 255),
    success: Color::rgba(20, 113, 10, 255),
    error: Color::rgba(203, 58, 42, 255),
    default_accent: Color::rgba(100, 74, 201, 255),
};

const FOREST: Theme = Theme {
    window: Color::rgba(17, 36, 26, 255),
    chrome: Color::rgba(20, 42, 31, 255),
    chrome_seam: Color::rgba(40, 74, 57, 255),
    surface: Color::rgba(23, 47, 35, 255),
    popup: Color::rgba(28, 56, 42, 255),
    field: Color::rgba(15, 33, 24, 255),
    control: Color::rgba(36, 70, 53, 255),
    control_hover: Color::rgba(46, 86, 66, 255),
    border: Color::rgba(54, 96, 74, 255),
    separator: Color::rgba(38, 72, 55, 255),
    row_hover: Color::rgba(31, 62, 47, 255),
    row_selected: Color::rgba(42, 80, 61, 255),
    track: Color::rgba(60, 104, 81, 255),
    text: Color::rgba(228, 244, 234, 255),
    text_dim: Color::rgba(150, 188, 166, 255),
    text_faint: Color::rgba(104, 142, 120, 255),
    scroll_thumb: Color::rgba(116, 166, 138, 190),
    scrim: Color::rgba(0, 12, 6, 150),
    shadow: Color::rgba(0, 10, 4, 255),
    success: Color::rgba(110, 226, 150, 255),
    error: Color::rgba(232, 104, 92, 255),
    default_accent: Color::rgba(88, 210, 136, 255),
};

const FOREST_LIGHT: Theme = Theme {
    window: Color::rgba(228, 238, 231, 255),
    chrome: Color::rgba(240, 246, 241, 255),
    chrome_seam: Color::rgba(205, 221, 210, 255),
    surface: Color::rgba(248, 251, 248, 255),
    popup: Color::rgba(252, 254, 252, 255),
    field: Color::rgba(236, 243, 238, 255),
    control: Color::rgba(221, 233, 225, 255),
    control_hover: Color::rgba(207, 223, 212, 255),
    border: Color::rgba(188, 209, 196, 255),
    separator: Color::rgba(216, 229, 220, 255),
    row_hover: Color::rgba(238, 245, 240, 255),
    row_selected: Color::rgba(221, 234, 225, 255),
    track: Color::rgba(174, 198, 183, 255),
    text: Color::rgba(24, 45, 34, 255),
    text_dim: Color::rgba(82, 112, 95, 255),
    text_faint: Color::rgba(130, 156, 140, 255),
    scroll_thumb: Color::rgba(138, 168, 150, 190),
    scrim: Color::rgba(16, 40, 26, 80),
    shadow: Color::rgba(30, 60, 42, 255),
    success: Color::rgba(34, 150, 84, 255),
    error: Color::rgba(200, 62, 54, 255),
    default_accent: Color::rgba(38, 148, 88, 255),
};

const GRUVBOX: Theme = Theme {
    window: Color::rgba(29, 32, 33, 255),
    chrome: Color::rgba(40, 40, 40, 255),
    chrome_seam: Color::rgba(60, 56, 54, 255),
    surface: Color::rgba(40, 40, 40, 255),
    popup: Color::rgba(50, 48, 47, 255),
    field: Color::rgba(29, 32, 33, 255),
    control: Color::rgba(60, 56, 54, 255),
    control_hover: Color::rgba(80, 73, 69, 255),
    border: Color::rgba(80, 73, 69, 255),
    separator: Color::rgba(60, 56, 54, 255),
    row_hover: Color::rgba(50, 48, 47, 255),
    row_selected: Color::rgba(60, 56, 54, 255),
    track: Color::rgba(102, 92, 84, 255),
    text: Color::rgba(235, 219, 178, 255),
    text_dim: Color::rgba(168, 153, 132, 255),
    text_faint: Color::rgba(124, 111, 100, 255),
    scroll_thumb: Color::rgba(124, 111, 100, 200),
    scrim: Color::rgba(0, 0, 0, 150),
    shadow: Color::rgba(0, 0, 0, 255),
    success: Color::rgba(184, 187, 38, 255),
    error: Color::rgba(251, 73, 52, 255),
    default_accent: Color::rgba(254, 128, 25, 255),
};

const GRUVBOX_LIGHT: Theme = Theme {
    window: Color::rgba(242, 229, 188, 255),
    chrome: Color::rgba(251, 241, 199, 255),
    chrome_seam: Color::rgba(224, 208, 168, 255),
    surface: Color::rgba(251, 241, 199, 255),
    popup: Color::rgba(253, 246, 214, 255),
    field: Color::rgba(246, 234, 193, 255),
    control: Color::rgba(235, 219, 178, 255),
    control_hover: Color::rgba(224, 206, 163, 255),
    border: Color::rgba(213, 196, 161, 255),
    separator: Color::rgba(235, 219, 178, 255),
    row_hover: Color::rgba(246, 235, 194, 255),
    row_selected: Color::rgba(235, 219, 178, 255),
    track: Color::rgba(189, 174, 147, 255),
    text: Color::rgba(60, 56, 54, 255),
    text_dim: Color::rgba(102, 92, 84, 255),
    text_faint: Color::rgba(146, 131, 116, 255),
    scroll_thumb: Color::rgba(168, 153, 132, 200),
    scrim: Color::rgba(60, 48, 30, 80),
    shadow: Color::rgba(80, 60, 30, 255),
    success: Color::rgba(121, 116, 14, 255),
    error: Color::rgba(157, 0, 6, 255),
    default_accent: Color::rgba(214, 93, 14, 255),
};

const MONO: Theme = Theme {
    window: Color::rgba(8, 8, 8, 255),
    chrome: Color::rgba(12, 12, 12, 255),
    chrome_seam: Color::rgba(34, 34, 34, 255),
    surface: Color::rgba(15, 15, 15, 255),
    popup: Color::rgba(20, 20, 20, 255),
    field: Color::rgba(11, 11, 11, 255),
    control: Color::rgba(30, 30, 30, 255),
    control_hover: Color::rgba(44, 44, 44, 255),
    border: Color::rgba(54, 54, 54, 255),
    separator: Color::rgba(36, 36, 36, 255),
    row_hover: Color::rgba(26, 26, 26, 255),
    row_selected: Color::rgba(42, 42, 42, 255),
    track: Color::rgba(62, 62, 62, 255),
    text: Color::rgba(242, 242, 242, 255),
    text_dim: Color::rgba(156, 156, 156, 255),
    text_faint: Color::rgba(106, 106, 106, 255),
    scroll_thumb: Color::rgba(120, 120, 120, 190),
    scrim: Color::rgba(0, 0, 0, 170),
    shadow: Color::rgba(0, 0, 0, 255),
    success: Color::rgba(158, 196, 168, 255),
    error: Color::rgba(214, 112, 108, 255),
    default_accent: Color::rgba(226, 226, 226, 255),
};

const MONO_LIGHT: Theme = Theme {
    window: Color::rgba(242, 242, 242, 255),
    chrome: Color::rgba(250, 250, 250, 255),
    chrome_seam: Color::rgba(216, 216, 216, 255),
    surface: Color::rgba(253, 253, 253, 255),
    popup: Color::rgba(255, 255, 255, 255),
    field: Color::rgba(246, 246, 246, 255),
    control: Color::rgba(232, 232, 232, 255),
    control_hover: Color::rgba(218, 218, 218, 255),
    border: Color::rgba(200, 200, 200, 255),
    separator: Color::rgba(224, 224, 224, 255),
    row_hover: Color::rgba(245, 245, 245, 255),
    row_selected: Color::rgba(229, 229, 229, 255),
    track: Color::rgba(186, 186, 186, 255),
    text: Color::rgba(14, 14, 14, 255),
    text_dim: Color::rgba(88, 88, 88, 255),
    text_faint: Color::rgba(142, 142, 142, 255),
    scroll_thumb: Color::rgba(140, 140, 140, 190),
    scrim: Color::rgba(0, 0, 0, 90),
    shadow: Color::rgba(44, 44, 44, 255),
    success: Color::rgba(66, 118, 82, 255),
    error: Color::rgba(170, 58, 54, 255),
    default_accent: Color::rgba(24, 24, 24, 255),
};

const NORD: Theme = Theme {
    window: Color::rgba(46, 52, 64, 255),
    chrome: Color::rgba(39, 44, 54, 255),
    chrome_seam: Color::rgba(59, 66, 82, 255),
    surface: Color::rgba(52, 59, 73, 255),
    popup: Color::rgba(59, 66, 82, 255),
    field: Color::rgba(46, 52, 64, 255),
    control: Color::rgba(67, 76, 94, 255),
    control_hover: Color::rgba(76, 86, 106, 255),
    border: Color::rgba(76, 86, 106, 255),
    separator: Color::rgba(59, 66, 82, 255),
    row_hover: Color::rgba(59, 66, 82, 255),
    row_selected: Color::rgba(67, 76, 94, 255),
    track: Color::rgba(76, 86, 106, 255),
    text: Color::rgba(236, 239, 244, 255),
    text_dim: Color::rgba(170, 180, 198, 255),
    text_faint: Color::rgba(124, 135, 156, 255),
    scroll_thumb: Color::rgba(110, 122, 145, 200),
    scrim: Color::rgba(20, 24, 30, 150),
    shadow: Color::rgba(15, 18, 24, 255),
    success: Color::rgba(163, 190, 140, 255),
    error: Color::rgba(191, 97, 106, 255),
    default_accent: Color::rgba(136, 192, 208, 255),
};

const NORD_LIGHT: Theme = Theme {
    window: Color::rgba(229, 233, 240, 255),
    chrome: Color::rgba(236, 239, 244, 255),
    chrome_seam: Color::rgba(208, 214, 225, 255),
    surface: Color::rgba(244, 246, 250, 255),
    popup: Color::rgba(250, 251, 253, 255),
    field: Color::rgba(236, 239, 244, 255),
    control: Color::rgba(222, 228, 237, 255),
    control_hover: Color::rgba(208, 216, 228, 255),
    border: Color::rgba(190, 200, 216, 255),
    separator: Color::rgba(219, 225, 234, 255),
    row_hover: Color::rgba(236, 240, 245, 255),
    row_selected: Color::rgba(222, 228, 237, 255),
    track: Color::rgba(172, 184, 203, 255),
    text: Color::rgba(46, 52, 64, 255),
    text_dim: Color::rgba(88, 99, 120, 255),
    text_faint: Color::rgba(134, 145, 166, 255),
    scroll_thumb: Color::rgba(142, 155, 177, 200),
    scrim: Color::rgba(46, 52, 64, 80),
    shadow: Color::rgba(46, 52, 64, 255),
    success: Color::rgba(94, 140, 88, 255),
    error: Color::rgba(191, 75, 86, 255),
    default_accent: Color::rgba(94, 129, 172, 255),
};

const OCEAN: Theme = Theme {
    window: Color::rgba(5, 37, 41, 255),
    chrome: Color::rgba(7, 44, 49, 255),
    chrome_seam: Color::rgba(18, 66, 72, 255),
    surface: Color::rgba(9, 49, 54, 255),
    popup: Color::rgba(12, 57, 63, 255),
    field: Color::rgba(5, 40, 44, 255),
    control: Color::rgba(17, 70, 77, 255),
    control_hover: Color::rgba(25, 87, 95, 255),
    border: Color::rgba(28, 88, 96, 255),
    separator: Color::rgba(19, 66, 73, 255),
    row_hover: Color::rgba(14, 60, 66, 255),
    row_selected: Color::rgba(21, 78, 86, 255),
    track: Color::rgba(33, 95, 103, 255),
    text: Color::rgba(222, 241, 243, 255),
    text_dim: Color::rgba(134, 178, 184, 255),
    text_faint: Color::rgba(88, 134, 140, 255),
    scroll_thumb: Color::rgba(104, 158, 165, 190),
    scrim: Color::rgba(0, 12, 14, 150),
    shadow: Color::rgba(0, 10, 12, 255),
    success: Color::rgba(82, 214, 152, 255),
    error: Color::rgba(232, 104, 92, 255),
    default_accent: Color::rgba(48, 192, 204, 255),
};

const OCEAN_LIGHT: Theme = Theme {
    window: Color::rgba(226, 237, 240, 255),
    chrome: Color::rgba(239, 246, 248, 255),
    chrome_seam: Color::rgba(201, 219, 224, 255),
    surface: Color::rgba(247, 251, 252, 255),
    popup: Color::rgba(252, 254, 254, 255),
    field: Color::rgba(234, 242, 245, 255),
    control: Color::rgba(218, 231, 235, 255),
    control_hover: Color::rgba(202, 220, 226, 255),
    border: Color::rgba(183, 206, 213, 255),
    separator: Color::rgba(213, 227, 232, 255),
    row_hover: Color::rgba(236, 244, 246, 255),
    row_selected: Color::rgba(218, 232, 236, 255),
    track: Color::rgba(168, 194, 202, 255),
    text: Color::rgba(16, 42, 50, 255),
    text_dim: Color::rgba(74, 108, 118, 255),
    text_faint: Color::rgba(122, 152, 161, 255),
    scroll_thumb: Color::rgba(130, 164, 174, 190),
    scrim: Color::rgba(8, 36, 46, 80),
    shadow: Color::rgba(22, 56, 68, 255),
    success: Color::rgba(30, 150, 100, 255),
    error: Color::rgba(204, 62, 58, 255),
    default_accent: Color::rgba(14, 140, 160, 255),
};

const ROSE_PINE: Theme = Theme {
    window: Color::rgba(25, 23, 36, 255),
    chrome: Color::rgba(21, 19, 31, 255),
    chrome_seam: Color::rgba(38, 35, 58, 255),
    surface: Color::rgba(31, 29, 46, 255),
    popup: Color::rgba(38, 35, 58, 255),
    field: Color::rgba(25, 23, 36, 255),
    control: Color::rgba(48, 45, 68, 255),
    control_hover: Color::rgba(64, 61, 82, 255),
    border: Color::rgba(64, 61, 82, 255),
    separator: Color::rgba(38, 35, 58, 255),
    row_hover: Color::rgba(36, 33, 52, 255),
    row_selected: Color::rgba(48, 45, 68, 255),
    track: Color::rgba(82, 79, 103, 255),
    text: Color::rgba(224, 222, 244, 255),
    text_dim: Color::rgba(144, 140, 170, 255),
    text_faint: Color::rgba(110, 106, 134, 255),
    scroll_thumb: Color::rgba(110, 106, 134, 200),
    scrim: Color::rgba(10, 8, 16, 150),
    shadow: Color::rgba(8, 6, 14, 255),
    success: Color::rgba(156, 207, 216, 255),
    error: Color::rgba(235, 111, 146, 255),
    default_accent: Color::rgba(235, 188, 186, 255),
};

const ROSE_PINE_DAWN: Theme = Theme {
    window: Color::rgba(245, 238, 230, 255),
    chrome: Color::rgba(250, 244, 237, 255),
    chrome_seam: Color::rgba(226, 217, 209, 255),
    surface: Color::rgba(255, 250, 243, 255),
    popup: Color::rgba(255, 252, 248, 255),
    field: Color::rgba(250, 244, 237, 255),
    control: Color::rgba(242, 233, 225, 255),
    control_hover: Color::rgba(231, 221, 213, 255),
    border: Color::rgba(215, 205, 200, 255),
    separator: Color::rgba(240, 231, 223, 255),
    row_hover: Color::rgba(250, 244, 237, 255),
    row_selected: Color::rgba(242, 233, 225, 255),
    track: Color::rgba(206, 202, 205, 255),
    text: Color::rgba(70, 66, 97, 255),
    text_dim: Color::rgba(110, 106, 138, 255),
    text_faint: Color::rgba(152, 147, 165, 255),
    scroll_thumb: Color::rgba(152, 147, 165, 200),
    scrim: Color::rgba(70, 66, 97, 70),
    shadow: Color::rgba(87, 82, 121, 255),
    success: Color::rgba(40, 105, 131, 255),
    error: Color::rgba(180, 99, 122, 255),
    default_accent: Color::rgba(215, 130, 126, 255),
};

const TOKYO_NIGHT: Theme = Theme {
    window: Color::rgba(26, 27, 38, 255),
    chrome: Color::rgba(22, 22, 30, 255),
    chrome_seam: Color::rgba(41, 46, 66, 255),
    surface: Color::rgba(31, 33, 46, 255),
    popup: Color::rgba(36, 38, 54, 255),
    field: Color::rgba(22, 22, 30, 255),
    control: Color::rgba(41, 46, 66, 255),
    control_hover: Color::rgba(52, 58, 84, 255),
    border: Color::rgba(52, 58, 84, 255),
    separator: Color::rgba(41, 46, 66, 255),
    row_hover: Color::rgba(36, 40, 58, 255),
    row_selected: Color::rgba(41, 46, 66, 255),
    track: Color::rgba(65, 72, 104, 255),
    text: Color::rgba(192, 202, 245, 255),
    text_dim: Color::rgba(140, 150, 190, 255),
    text_faint: Color::rgba(86, 95, 137, 255),
    scroll_thumb: Color::rgba(86, 95, 137, 200),
    scrim: Color::rgba(10, 10, 16, 150),
    shadow: Color::rgba(8, 8, 14, 255),
    success: Color::rgba(158, 206, 106, 255),
    error: Color::rgba(247, 118, 142, 255),
    default_accent: Color::rgba(122, 162, 247, 255),
};

const TOKYO_NIGHT_DAY: Theme = Theme {
    window: Color::rgba(225, 226, 231, 255),
    chrome: Color::rgba(234, 235, 240, 255),
    chrome_seam: Color::rgba(200, 204, 218, 255),
    surface: Color::rgba(240, 241, 245, 255),
    popup: Color::rgba(247, 248, 251, 255),
    field: Color::rgba(232, 233, 238, 255),
    control: Color::rgba(216, 219, 229, 255),
    control_hover: Color::rgba(202, 207, 221, 255),
    border: Color::rgba(184, 190, 209, 255),
    separator: Color::rgba(213, 216, 226, 255),
    row_hover: Color::rgba(232, 234, 240, 255),
    row_selected: Color::rgba(216, 220, 231, 255),
    track: Color::rgba(168, 174, 203, 255),
    text: Color::rgba(52, 59, 88, 255),
    text_dim: Color::rgba(90, 99, 137, 255),
    text_faint: Color::rgba(132, 140, 170, 255),
    scroll_thumb: Color::rgba(137, 145, 178, 200),
    scrim: Color::rgba(52, 59, 88, 70),
    shadow: Color::rgba(52, 59, 88, 255),
    success: Color::rgba(88, 117, 57, 255),
    error: Color::rgba(214, 42, 86, 255),
    default_accent: Color::rgba(46, 125, 233, 255),
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_belongs_to_the_family_that_has_it() {
        for kind in ThemeKind::ALL.iter().copied() {
            let is_light = kind.theme().is_light();

            assert_eq!(kind.family().theme(is_light), kind);
            assert_ne!(kind.family().theme(!is_light), kind);
        }
    }

    #[test]
    fn the_families_after_the_default_are_in_order_of_their_names() {
        let mut names = ThemeFamily::ALL.iter().map(|family| family.label());

        assert_eq!(names.next(), Some(ThemeFamily::default().label()));
        assert!(names.is_sorted());
    }

    #[test]
    fn light_themes_are_detected() {
        assert!(ThemeKind::Light.theme().is_light());
        assert!(ThemeKind::Blossom.theme().is_light());
        assert!(!ThemeKind::Dracula.theme().is_light());
    }
}
