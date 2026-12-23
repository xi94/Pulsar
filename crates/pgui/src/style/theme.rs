//! Colour themes and the fade between them.
//!
//! A [`Theme`] is a flat set of named colours every widget draws with. [`ThemeKind`] lists the built-in
//! presets. [`ThemeState`] holds the active theme and fades smoothly from one theme to another.

use crate::Color;
use crate::animation::Animator;
use crate::color::to_alpha;

/// How quickly a theme change fades in. Higher is faster.
const FADE_RATE: f32 = 13.5;

/// Surfaces brighter than this count as light.
const LIGHT_SURFACE: f32 = 0.3;

/// The colours the interface is drawn with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    /// The window background behind everything.
    pub window: Color,

    /// The title bar and side rail.
    pub chrome: Color,

    /// The thin line where the chrome meets the content.
    pub chrome_seam: Color,

    /// Panels and cards.
    pub surface: Color,

    /// Menus, popups and dialogs.
    pub popup: Color,

    /// Text fields.
    pub field: Color,

    /// Buttons and other controls at rest.
    pub control: Color,

    /// Controls under the pointer.
    pub control_hover: Color,

    /// Outlines of fields and controls.
    pub border: Color,

    /// Lines between rows and sections.
    pub separator: Color,

    /// A list row under the pointer.
    pub row_hover: Color,

    /// The selected list row.
    pub row_selected: Color,

    /// The unfilled part of sliders and switches.
    pub track: Color,

    /// Primary text.
    pub text: Color,

    /// Secondary text.
    pub text_dim: Color,

    /// Hints, placeholders and disabled text.
    pub text_faint: Color,

    /// Scroll bar thumbs.
    pub scroll_thumb: Color,

    /// The dimming layer behind modal dialogs.
    pub scrim: Color,

    /// The colour shadows are drawn in. Widgets set the alpha.
    pub shadow: Color,

    /// Success messages and indicators.
    pub success: Color,

    /// Error messages and destructive actions.
    pub error: Color,

    /// The accent used until the user picks their own.
    pub default_accent: Color,
}

impl Theme {
    /// Every colour blended from `self` towards `to` by `amount` in `0..=1`.
    pub fn blend(&self, to: &Self, amount: f32) -> Self {
        let mut colors = self.colors();
        for (color, target) in colors.iter_mut().zip(to.colors()) {
            *color = blend(*color, target, amount);
        }

        Self::from_colors(colors)
    }

    fn colors(&self) -> [Color; 22] {
        [
            self.window,
            self.chrome,
            self.chrome_seam,
            self.surface,
            self.popup,
            self.field,
            self.control,
            self.control_hover,
            self.border,
            self.separator,
            self.row_hover,
            self.row_selected,
            self.track,
            self.text,
            self.text_dim,
            self.text_faint,
            self.scroll_thumb,
            self.scrim,
            self.shadow,
            self.success,
            self.error,
            self.default_accent,
        ]
    }

    fn from_colors(colors: [Color; 22]) -> Self {
        let [
            window,
            chrome,
            chrome_seam,
            surface,
            popup,
            field,
            control,
            control_hover,
            border,
            separator,
            row_hover,
            row_selected,
            track,
            text,
            text_dim,
            text_faint,
            scroll_thumb,
            scrim,
            shadow,
            success,
            error,
            default_accent,
        ] = colors;

        Self {
            window,
            chrome,
            chrome_seam,
            surface,
            popup,
            field,
            control,
            control_hover,
            border,
            separator,
            row_hover,
            row_selected,
            track,
            text,
            text_dim,
            text_faint,
            scroll_thumb,
            scrim,
            shadow,
            success,
            error,
            default_accent,
        }
    }

    /// Whether this is a light theme, with dark text on light surfaces.
    pub fn is_light(&self) -> bool {
        self.window.luminance() > self.text.luminance()
    }

    /// The text colour at `share` opacity: lifts, hairlines and dividers that read on any theme.
    pub fn tint(&self, share: f32) -> Color {
        self.text.with_alpha(to_alpha(share))
    }

    /// Whichever of the theme's own window and text colours reads best on `background`.
    pub fn contrasting_text(&self, background: Color) -> Color {
        const LIGHT_BACKGROUND: f32 = 0.35;

        let is_light_background = background.luminance() > LIGHT_BACKGROUND;

        if is_light_background == self.is_light() {
            self.text
        } else {
            self.window
        }
    }

    /// The deeper red of a destructive action that is waiting for its second click.
    pub fn confirm_red(&self) -> Color {
        const RED_LIFT: u8 = 12;
        const GREEN_SHARE: f32 = 0.62;
        const BLUE_SHARE: f32 = 0.85;

        let cool = f32::from(self.error.g.min(self.error.b));

        Color::rgb(
            self.error.r.saturating_add(RED_LIFT),
            (cool * GREEN_SHARE) as u8,
            (cool * BLUE_SHARE) as u8,
        )
    }

    /// The amber of warnings that are not errors.
    pub fn caution(&self) -> Color {
        const ON_LIGHT: Color = Color::rgb(176, 112, 16);
        const ON_DARK: Color = Color::rgb(240, 190, 90);

        if self.surface.luminance() > LIGHT_SURFACE {
            ON_LIGHT
        } else {
            ON_DARK
        }
    }
}

/// A slightly brighter or darker `base` for hover feedback: light colours darken, dark ones lighten.
pub fn hovered(base: Color) -> Color {
    const DARKEN: f32 = 0.06;
    const LIGHTEN: f32 = 0.08;

    if base.luminance() > LIGHT_SURFACE {
        base.mix(Color::rgb(0, 0, 0), DARKEN)
    } else {
        base.mix(Color::rgb(255, 255, 255), LIGHTEN)
    }
}

fn blend(from: Color, to: Color, amount: f32) -> Color {
    let channel = |from: u8, to: u8| {
        (f32::from(from) + (f32::from(to) - f32::from(from)) * amount).round() as u8
    };

    Color::rgba(
        channel(from.r, to.r),
        channel(from.g, to.g),
        channel(from.b, to.b),
        channel(from.a, to.a),
    )
}

/// The built-in themes. Each comes from a [`ThemeFamily`], which has a dark and a light one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ThemeKind {
    #[default]
    Dark,
    Light,
    Forest,
    ForestLight,
    Ocean,
    OceanLight,
    Pink,
    Blossom,
    Gruvbox,
    GruvboxLight,
    CatppuccinMocha,
    CatppuccinLatte,
    Nord,
    NordLight,
    Dracula,
    DraculaLight,
    TokyoNight,
    TokyoNightDay,
    RosePine,
    RosePineDawn,
}

impl ThemeKind {
    /// Every theme, with the dark and the light one of a family next to each other.
    pub const ALL: [Self; 20] = [
        Self::Dark,
        Self::Light,
        Self::Forest,
        Self::ForestLight,
        Self::Ocean,
        Self::OceanLight,
        Self::Pink,
        Self::Blossom,
        Self::Gruvbox,
        Self::GruvboxLight,
        Self::CatppuccinMocha,
        Self::CatppuccinLatte,
        Self::Nord,
        Self::NordLight,
        Self::Dracula,
        Self::DraculaLight,
        Self::TokyoNight,
        Self::TokyoNightDay,
        Self::RosePine,
        Self::RosePineDawn,
    ];

    /// The name shown to the user.
    pub fn label(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
            Self::Forest => "Forest",
            Self::ForestLight => "Forest Light",
            Self::Ocean => "Ocean",
            Self::OceanLight => "Ocean Light",
            Self::Pink => "Pink",
            Self::Blossom => "Blossom",
            Self::Gruvbox => "Gruvbox",
            Self::GruvboxLight => "Gruvbox Light",
            Self::CatppuccinMocha => "Catppuccin Mocha",
            Self::CatppuccinLatte => "Catppuccin Latte",
            Self::Nord => "Nord",
            Self::NordLight => "Nord Light",
            Self::Dracula => "Dracula",
            Self::DraculaLight => "Dracula Light",
            Self::TokyoNight => "Tokyo Night",
            Self::TokyoNightDay => "Tokyo Night Day",
            Self::RosePine => "Rosé Pine",
            Self::RosePineDawn => "Rosé Pine Dawn",
        }
    }

    /// The family with this theme and its dark or light counterpart.
    pub fn family(self) -> ThemeFamily {
        match self {
            Self::Dark | Self::Light => ThemeFamily::Classic,
            Self::Forest | Self::ForestLight => ThemeFamily::Forest,
            Self::Ocean | Self::OceanLight => ThemeFamily::Ocean,
            Self::Pink | Self::Blossom => ThemeFamily::Blossom,
            Self::Gruvbox | Self::GruvboxLight => ThemeFamily::Gruvbox,
            Self::CatppuccinMocha | Self::CatppuccinLatte => ThemeFamily::Catppuccin,
            Self::Nord | Self::NordLight => ThemeFamily::Nord,
            Self::Dracula | Self::DraculaLight => ThemeFamily::Dracula,
            Self::TokyoNight | Self::TokyoNightDay => ThemeFamily::TokyoNight,
            Self::RosePine | Self::RosePineDawn => ThemeFamily::RosePine,
        }
    }

    /// The theme's colours.
    pub fn theme(self) -> &'static Theme {
        match self {
            Self::Dark => &DARK,
            Self::Light => &LIGHT,
            Self::Forest => &FOREST,
            Self::ForestLight => &FOREST_LIGHT,
            Self::Ocean => &OCEAN,
            Self::OceanLight => &OCEAN_LIGHT,
            Self::Pink => &PINK,
            Self::Blossom => &BLOSSOM,
            Self::Gruvbox => &GRUVBOX,
            Self::GruvboxLight => &GRUVBOX_LIGHT,
            Self::CatppuccinMocha => &CATPPUCCIN_MOCHA,
            Self::CatppuccinLatte => &CATPPUCCIN_LATTE,
            Self::Nord => &NORD,
            Self::NordLight => &NORD_LIGHT,
            Self::Dracula => &DRACULA,
            Self::DraculaLight => &DRACULA_LIGHT,
            Self::TokyoNight => &TOKYO_NIGHT,
            Self::TokyoNightDay => &TOKYO_NIGHT_DAY,
            Self::RosePine => &ROSE_PINE,
            Self::RosePineDawn => &ROSE_PINE_DAWN,
        }
    }
}

impl From<ThemeKind> for Theme {
    fn from(kind: ThemeKind) -> Self {
        *kind.theme()
    }
}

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
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ThemeFamily {
    /// The plain dark and light themes.
    #[default]
    Classic,
    Forest,
    Ocean,
    Blossom,
    Gruvbox,
    Catppuccin,
    Nord,
    Dracula,
    TokyoNight,
    RosePine,
}

impl ThemeFamily {
    /// Every family, in the order lists show them.
    pub const ALL: [Self; 10] = [
        Self::Classic,
        Self::Forest,
        Self::Ocean,
        Self::Blossom,
        Self::Gruvbox,
        Self::Catppuccin,
        Self::Nord,
        Self::Dracula,
        Self::TokyoNight,
        Self::RosePine,
    ];

    /// The name shown to the user.
    pub fn label(self) -> &'static str {
        match self {
            Self::Classic => "Classic",
            Self::Forest => "Forest",
            Self::Ocean => "Ocean",
            Self::Blossom => "Blossom",
            Self::Gruvbox => "Gruvbox",
            Self::Catppuccin => "Catppuccin",
            Self::Nord => "Nord",
            Self::Dracula => "Dracula",
            Self::TokyoNight => "Tokyo Night",
            Self::RosePine => "Rosé Pine",
        }
    }

    /// The light or the dark theme of the family.
    pub fn theme(self, is_light: bool) -> ThemeKind {
        let (dark, light) = match self {
            Self::Classic => (ThemeKind::Dark, ThemeKind::Light),
            Self::Forest => (ThemeKind::Forest, ThemeKind::ForestLight),
            Self::Ocean => (ThemeKind::Ocean, ThemeKind::OceanLight),
            Self::Blossom => (ThemeKind::Pink, ThemeKind::Blossom),
            Self::Gruvbox => (ThemeKind::Gruvbox, ThemeKind::GruvboxLight),
            Self::Catppuccin => (ThemeKind::CatppuccinMocha, ThemeKind::CatppuccinLatte),
            Self::Nord => (ThemeKind::Nord, ThemeKind::NordLight),
            Self::Dracula => (ThemeKind::Dracula, ThemeKind::DraculaLight),
            Self::TokyoNight => (ThemeKind::TokyoNight, ThemeKind::TokyoNightDay),
            Self::RosePine => (ThemeKind::RosePine, ThemeKind::RosePineDawn),
        };

        if is_light { light } else { dark }
    }
}

/// The active theme, fading towards the chosen one.
#[derive(Debug, Clone)]
pub struct ThemeState {
    current: Theme,
    from: Theme,
    target: Theme,
    progress: f32,
}

impl ThemeState {
    /// Starts on `theme` with no fade.
    pub fn new(theme: Theme) -> Self {
        Self {
            current: theme,
            from: theme,
            target: theme,
            progress: 1.0,
        }
    }

    pub fn current(&self) -> &Theme {
        &self.current
    }

    /// The theme that is showing or being faded to.
    pub fn target(&self) -> &Theme {
        &self.target
    }

    /// Whether a fade is still in progress.
    pub fn is_fading(&self) -> bool {
        self.progress < 1.0
    }

    /// Switches to `theme` immediately.
    pub fn apply(&mut self, theme: Theme) {
        *self = Self::new(theme);
    }

    /// Starts fading from the colours on screen now to `theme`.
    pub fn fade_to(&mut self, theme: Theme) {
        if theme == self.target {
            return;
        }

        self.from = self.current;
        self.target = theme;
        self.progress = 0.0;
    }

    /// Puts `theme` on screen without choosing it. Returns the one that was there.
    pub(crate) fn swap_current(&mut self, theme: Theme) -> Theme {
        std::mem::replace(&mut self.current, theme)
    }

    /// Advances the fade by `delta_seconds`.
    pub fn update(&mut self, animator: &Animator, delta_seconds: f32) {
        if !self.is_fading() {
            return;
        }

        self.progress = animator.ease_toward(self.progress, 1.0, FADE_RATE, delta_seconds);
        self.current = self.from.blend(&self.target, self.progress);
    }
}

impl Default for ThemeState {
    fn default() -> Self {
        Self::new(ThemeKind::default().into())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_belongs_to_the_family_that_has_it() {
        for kind in ThemeKind::ALL {
            let is_light = kind.theme().is_light();

            assert_eq!(kind.family().theme(is_light), kind);
            assert_ne!(kind.family().theme(!is_light), kind);
        }
    }

    #[test]
    fn blending_reaches_both_ends() {
        let dark = ThemeKind::Dark.theme();
        let light = ThemeKind::Light.theme();

        assert_eq!(dark.blend(light, 0.0), *dark);
        assert_eq!(dark.blend(light, 1.0), *light);
    }

    #[test]
    fn fade_settles_on_the_target() {
        let animator = Animator::default();
        let mut state = ThemeState::new(ThemeKind::Dark.into());
        state.fade_to(ThemeKind::Nord.into());

        for _ in 0..240 {
            state.update(&animator, 1.0 / 60.0);
        }

        assert!(!state.is_fading());
        assert_eq!(state.current(), ThemeKind::Nord.theme());
    }

    #[test]
    fn light_themes_are_detected() {
        assert!(ThemeKind::Light.theme().is_light());
        assert!(ThemeKind::Blossom.theme().is_light());
        assert!(!ThemeKind::Dracula.theme().is_light());
    }
}
