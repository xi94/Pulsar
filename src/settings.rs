//! The user's settings: what the settings page edits, plus what the app remembers between runs.
//!
//! They are saved as plain JSON under the names that every version of Pulsar uses. A missing value
//! keeps its default, a number out of range is moved into it, and a value this version does not
//! know is written back as it was.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

use crate::accounts::games::Game;
use crate::storage::crypto::KeyParams;

const FORMAT_VERSION: u32 = 1;

/// The smallest window the layout works in, in points.
pub(crate) const MIN_WINDOW_SIZE: (u32, u32) = (640, 440);

/// How fast animations can run, 1 being normal.
pub(crate) const ANIMATION_SPEED: RangeInclusive<f32> = 0.25..=3.0;

/// How round corners can be, 1 being normal.
pub(crate) const ROUNDNESS: RangeInclusive<f32> = 0.0..=1.5;

/// How opaque glass can be. Text on anything clearer is hard to read.
pub(crate) const GLASS_TINT: RangeInclusive<f32> = 0.3..=1.0;

/// How fast snow and rain can fall, 1 being normal.
pub(crate) const WEATHER_SPEED: RangeInclusive<f32> = 0.25..=2.0;

/// How far snow and rain can lean, in degrees.
pub(crate) const WEATHER_ANGLE: RangeInclusive<f32> = -45.0..=45.0;

/// The sizes of the main text, in pixels.
pub(crate) const FONT_SIZE: RangeInclusive<f32> = 10.0..=24.0;

/// The sizes of the secondary text, in pixels.
pub(crate) const SECONDARY_FONT_SIZE: RangeInclusive<f32> = 8.0..=18.0;

pub(crate) const SHARE: RangeInclusive<f32> = 0.0..=1.0;

/// Below this a banner would look like it is missing.
pub(crate) const BANNER_STRENGTH: RangeInclusive<f32> = 0.1..=1.0;

/// As a share of the window's height, up to all of it.
pub(crate) const BANNER_HEIGHT: RangeInclusive<f32> = 0.25..=1.0;

/// The accents that used to come with the dark and the light default theme.
const FORMER_DARK_ACCENTS: [Rgba; 3] = [
    Rgba([203, 166, 247, 255]),
    Rgba([176, 178, 248, 255]),
    Rgba([0, 146, 255, 255]),
];

const FORMER_LIGHT_ACCENTS: [Rgba; 2] = [Rgba([88, 72, 212, 255]), Rgba([0, 146, 255, 255])];

/// A colour as red, green, blue and opacity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct Rgba(pub [u8; 4]);

/// Defines a setting with a fixed set of choices, each with the id that is saved. A name after the
/// id is what the choice is called on screen. An id this version does not know reads as the default.
macro_rules! choices {
    ($(#[$meta:meta])* $name:ident { $($(#[$choice_meta:meta])* $choice:ident = $id:literal, $label:literal;)+ }) => {
        choices! { $(#[$meta])* $name { $($(#[$choice_meta])* $choice = $id;)+ } }

        impl $name {
            /// The name to show.
            pub(crate) const fn label(self) -> &'static str {
                match self { $(Self::$choice => $label,)+ }
            }
        }
    };

    ($(#[$meta:meta])* $name:ident { $($(#[$choice_meta:meta])* $choice:ident = $id:literal;)+ }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
        pub(crate) enum $name { $($(#[$choice_meta])* $choice,)+ }

        impl $name {
            /// Every choice, in the order lists show them.
            pub(crate) const ALL: &'static [Self] = &[$(Self::$choice),+];

            /// The saved id.
            pub(crate) const fn id(self) -> &'static str {
                match self { $(Self::$choice => $id,)+ }
            }
        }

        impl Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.id())
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let id = String::deserialize(deserializer)?;
                Ok(Self::ALL.iter().copied().find(|choice| choice.id() == id).unwrap_or_default())
            }
        }
    };
}

choices! {
    Theme {
        #[default]
        Dark = "dark";
        Light = "light";
        Forest = "forest";
        ForestLight = "forest_light";
        Ocean = "ocean";
        OceanLight = "ocean_light";
        Pink = "pink";
        Blossom = "blossom";
        Gruvbox = "gruvbox";
        GruvboxLight = "gruvbox_light";
        CatppuccinMocha = "catppuccin_mocha";
        CatppuccinLatte = "catppuccin_latte";
        Nord = "nord";
        NordLight = "nord_light";
        Dracula = "dracula";
        DraculaLight = "dracula_light";
        TokyoNight = "tokyo_night";
        TokyoNightDay = "tokyo_night_day";
        RosePine = "rose_pine";
        RosePineDawn = "rose_pine_dawn";
    }
}

choices! {
    /// A colour that people can choose for a theme of their own.
    ThemePart {
        #[default]
        Window = "background", "Background";
        Panel = "panels", "Panels";
        Card = "cards", "Cards";
        Control = "buttons", "Buttons";
        Field = "fields", "Fields";
        Line = "lines", "Lines";
        Accent = "accent", "Accent";
        Text = "text", "Main text";
        DimText = "details", "Details";
        FaintText = "hints", "Hints";
        Success = "success", "Success";
        Error = "error", "Error";
    }
}

/// The colours of a theme in one mode.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Palette {
    /// The theme that every colour comes from that the user did not choose.
    pub(crate) base: Theme,

    /// The colours the user chose, by the id of their part.
    colors: BTreeMap<String, Rgba>,
}

impl Palette {
    /// The colours of `base`.
    pub(crate) fn new(base: Theme) -> Self {
        Self {
            base,
            colors: BTreeMap::new(),
        }
    }

    /// The colour the user chose for `part`, if they did.
    pub(crate) fn color(&self, part: ThemePart) -> Option<Rgba> {
        self.colors.get(part.id()).copied()
    }

    /// Chooses a colour, or goes back to the one that comes on its own.
    pub(crate) fn set_color(&mut self, part: ThemePart, color: Option<Rgba>) {
        if let Some(color) = color {
            self.colors.insert(part.id().to_owned(), color);
        } else {
            self.colors.remove(part.id());
        }
    }

    /// Whether any colour is the user's own.
    pub(crate) fn is_changed(&self) -> bool {
        !self.colors.is_empty()
    }

    pub(crate) fn reset_colors(&mut self) {
        self.colors.clear();
    }
}

/// A theme that the user made. Like every other theme it comes in both modes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct CustomTheme {
    pub(crate) name: String,
    pub(crate) dark: Palette,
    pub(crate) light: Palette,
}

impl Default for CustomTheme {
    fn default() -> Self {
        Self {
            name: Self::FIRST_NAME.to_owned(),
            dark: Palette::new(Theme::Dark),
            light: Palette::new(Theme::Light),
        }
    }
}

impl CustomTheme {
    /// What the first theme of the user's own is called until they name it.
    pub(crate) const FIRST_NAME: &str = "My theme";

    pub(crate) fn palette(&self, is_light: bool) -> &Palette {
        if is_light { &self.light } else { &self.dark }
    }

    pub(crate) fn palette_mut(&mut self, is_light: bool) -> &mut Palette {
        if is_light {
            &mut self.light
        } else {
            &mut self.dark
        }
    }
}

/// The themes the user made.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct CustomThemes {
    /// Which one of the list is used, if it isn't a built-in theme.
    pub(crate) used: Option<usize>,

    pub(crate) list: Vec<CustomTheme>,
}

impl CustomThemes {
    /// The theme in use, if it is one of these.
    pub(crate) fn current(&self) -> Option<&CustomTheme> {
        self.list.get(self.used?)
    }

    pub(crate) fn current_mut(&mut self) -> Option<&mut CustomTheme> {
        self.list.get_mut(self.used?)
    }

    /// A name that none of them has yet.
    pub(crate) fn free_name(&self) -> String {
        let first = CustomTheme::FIRST_NAME;
        let numbered = (2..).map(|number| format!("{first} {number}"));

        std::iter::once(first.to_owned())
            .chain(numbered)
            .find(|name| self.list.iter().all(|theme| theme.name != *name))
            .unwrap_or_default()
    }
}

choices! {
    /// The pattern behind everything.
    Pattern {
        #[default]
        None = "none", "None";
        Dots = "dots", "Dots";
        Grid = "grid", "Grid";
        Lines = "lines", "Lines";
        Polka = "polka", "Polka";
        Topography = "topography", "Topography";
        Starfield = "starfield", "Starfield";
        Scanlines = "scanlines", "Scanlines";
        Crosshatch = "crosshatch", "Crosshatch";
        BarbedWire = "barbed_wire", "Barbed wire";
        Waves = "waves", "Waves";
        Checker = "checker", "Checker";
        Triangles = "triangles", "Triangles";
        Herringbone = "herringbone", "Herringbone";
        Scales = "scales", "Scales";
        Bricks = "bricks", "Bricks";
    }
}

choices! {
    /// What falls in front of the background.
    Weather {
        #[default]
        Off = "off", "Off";
        Snow = "snow", "Snow";
        Rain = "rain", "Rain";
    }
}

choices! {
    /// The shape of the text cursor.
    CaretShape {
        #[default]
        Bar = "bar", "Bar";
        Block = "block", "Block";
        Underline = "underline", "Underline";
    }
}

choices! {
    /// What frames the profile picture of a ranked account.
    RankBorder {
        #[default]
        Wings = "wings", "Wings";
        Off = "off", "Off";
    }
}

choices! {
    RankEmblem {
        #[default]
        Classic = "classic", "Classic";
        Helmet = "helmet", "Helmet";
    }
}

choices! {
    /// The order of a game's list.
    AccountSort {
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
    Arrangement {
        #[default]
        Cards = "cards", "Cards";
        List = "list", "List";
    }
}

choices! {
    /// Which graphics system draws the window.
    GraphicsApi {
        #[default]
        Native = "native";
        OpenGl = "opengl";
    }
}

/// Everything Pulsar saves outside the vault.
/// How the banner of a game fills the window. All of it is a share from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct BannerLook {
    pub(crate) strength: f32,

    /// How much of the window's height it covers.
    pub(crate) height: f32,

    /// How much of the banner the fade from each edge takes.
    pub(crate) fade_top: f32,
    pub(crate) fade_bottom: f32,
    pub(crate) fade_left: f32,
    pub(crate) fade_right: f32,
}

impl Default for BannerLook {
    fn default() -> Self {
        Self {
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
        strength: 1.0,
        height: 1.0,
        fade_top: 0.0,
        fade_bottom: 0.0,
        fade_left: 0.0,
        fade_right: 0.0,
    };
}

/// Which part of a banner shows, from 0 at its left and top to 1 at its right and bottom.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BannerPosition {
    pub(crate) across: f32,
    pub(crate) down: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Settings {
    format_version: u32,

    /// The window's width in points.
    pub(crate) window_width: u32,

    /// The window's height in points.
    pub(crate) window_height: u32,

    /// Where the window's top left corner was on the desktop, in physical pixels.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) window_position: Option<(i32, i32)>,

    /// The built-in theme, or the one that the user's own is based on.
    pub(crate) theme: Theme,

    pub(crate) custom_themes: CustomThemes,

    /// The colour of buttons and highlights.
    #[serde(rename = "accent_color", deserialize_with = "color_or_default")]
    pub(crate) accent: Rgba,

    /// How round corners are, within [`ROUNDNESS`].
    #[serde(rename = "corner_roundness")]
    pub(crate) roundness: f32,

    /// The pattern behind everything.
    #[serde(rename = "background")]
    pub(crate) pattern: Pattern,

    /// How strong the pattern is, from 0 to 1.
    #[serde(rename = "background_intensity")]
    pub(crate) pattern_strength: f32,

    /// Whether the background is lit from above.
    #[serde(rename = "background_light")]
    pub(crate) light: bool,

    /// How strong the light is, from 0 to 1.
    #[serde(rename = "background_light_intensity")]
    pub(crate) light_strength: f32,

    /// Whether the background has a fine grain.
    #[serde(rename = "background_grain")]
    pub(crate) grain: bool,

    /// How strong the grain is, from 0 to 1.
    #[serde(rename = "background_grain_intensity")]
    pub(crate) grain_strength: f32,

    /// What falls in front of the background.
    pub(crate) weather: Weather,

    /// How fast snow falls, within [`WEATHER_SPEED`].
    pub(crate) snow_speed: f32,

    /// How far snow leans, within [`WEATHER_ANGLE`].
    pub(crate) snow_angle: f32,

    /// How fast rain falls, within [`WEATHER_SPEED`].
    pub(crate) rain_speed: f32,

    /// How far rain leans, within [`WEATHER_ANGLE`].
    pub(crate) rain_angle: f32,

    /// Whether panels let the background shine through.
    pub(crate) glass: bool,

    /// How blurred the background is behind glass, from 0 to 1.
    pub(crate) glass_blur: f32,

    /// How opaque glass is, within [`GLASS_TINT`].
    pub(crate) glass_tint: f32,

    /// Whether anything moves at all.
    #[serde(rename = "animations_enabled")]
    pub(crate) animations: bool,

    /// How fast things move, within [`ANIMATION_SPEED`].
    pub(crate) animation_speed: f32,

    /// The interface font, by file name.
    #[serde(rename = "font_name")]
    pub(crate) font: String,

    /// The size of the main text, within [`FONT_SIZE`].
    #[serde(rename = "font_pixel_size")]
    pub(crate) font_size: f32,

    /// The size of the secondary text, within [`SECONDARY_FONT_SIZE`].
    #[serde(rename = "secondary_font_pixel_size")]
    pub(crate) secondary_font_size: f32,

    /// The shape of the text cursor.
    #[serde(rename = "caret_style")]
    pub(crate) caret_shape: CaretShape,

    /// The colour of the text cursor, or the accent when there is none.
    #[serde(deserialize_with = "color_or_default")]
    pub(crate) caret_color: Option<Rgba>,

    /// Whether the text cursor blinks.
    pub(crate) caret_blink: bool,

    /// Whether the text cursor leaves a trail when it jumps.
    pub(crate) caret_trail: bool,

    /// How long the trail is, from 0 to 1.
    pub(crate) caret_trail_strength: f32,

    pub(crate) look_up_ranks: bool,

    /// Whether the form for a new account asks for its Riot ID.
    pub(crate) ask_for_riot_id: bool,

    /// What frames the profile picture of a ranked account.
    pub(crate) rank_border: RankBorder,

    pub(crate) rank_emblem: RankEmblem,

    /// Whether the levels of accounts are shown.
    pub(crate) show_levels: bool,

    /// The order of a game's list.
    pub(crate) account_sort: AccountSort,

    /// How a game's list is laid out.
    #[serde(rename = "account_arrangement")]
    pub(crate) arrangement: Arrangement,

    /// Where the Riot Client is, or empty to find it.
    pub(crate) riot_client_path: String,

    /// Whether the game starts once the login is through.
    #[serde(rename = "launch_game_after_login")]
    pub(crate) launch_game: bool,

    /// Whether the Riot Client stays out of sight during a login.
    #[serde(rename = "hide_riot_client_during_login")]
    pub(crate) hide_riot_client: bool,

    /// Whether Pulsar may show notifications.
    #[serde(rename = "show_notifications")]
    pub(crate) notifications: bool,

    /// Whether closing the window leaves Pulsar running in the tray.
    pub(crate) close_to_tray: bool,

    /// Whether Pulsar stays in the tray when it starts with the system.
    pub(crate) start_minimized: bool,

    /// Which graphics system draws the window.
    pub(crate) renderer: GraphicsApi,

    /// Minutes without input before the vault locks, or 0 for never.
    pub(crate) auto_lock_minutes: u32,

    /// Whether screenshots and recordings leave the window out.
    #[serde(rename = "exclude_account_list_from_capture")]
    pub(crate) hide_from_capture: bool,

    /// Whether overlays are kept from loading into Pulsar.
    pub(crate) block_overlay_injection: bool,

    /// Whether the hidden Riot Client is shown live during a login. Debug builds keep their own
    /// value for this and the next one, so trying things out leaves the real settings alone.
    #[cfg_attr(
        debug_assertions,
        serde(rename = "debug_build_show_live_view_of_hidden_client")
    )]
    #[cfg_attr(
        not(debug_assertions),
        serde(rename = "show_live_view_of_hidden_client")
    )]
    pub(crate) live_view: bool,

    /// Whether a diagnostic log is written.
    #[cfg_attr(debug_assertions, serde(rename = "debug_build_write_diagnostic_log"))]
    #[cfg_attr(not(debug_assertions), serde(rename = "write_diagnostic_log"))]
    pub(crate) diagnostic_log: bool,

    /// The version that ran last, for telling when an update went through.
    pub(crate) last_run_version: String,

    /// The version that `release_notes` belongs to.
    pub(crate) release_notes_version: String,

    /// What is new in that version.
    pub(crate) release_notes: String,

    /// The selected game, by its place in [`Game::ALL`].
    #[serde(rename = "carousel_selected_banner")]
    pub(crate) selected_game: usize,

    /// The titles of the games in the order the user put them.
    #[serde(rename = "carousel_order")]
    pub(crate) game_order: Vec<String>,

    /// How far down the part of a game's banner that shows is, by title, for the banners the user
    /// moved.
    pub(crate) banner_positions: BTreeMap<String, f32>,

    /// How far across it is.
    pub(crate) banner_positions_across: BTreeMap<String, f32>,

    /// How a game's banner fills the window, by title, for the banners the user changed.
    pub(crate) banner_looks: BTreeMap<String, BannerLook>,

    /// How the vault's key is wrapped, once there is a master password.
    #[serde(rename = "master_password", with = "master_password")]
    pub(crate) master_key: Option<KeyParams>,

    /// Values this version does not know, kept so that saving does not lose them.
    #[serde(flatten)]
    unknown: Map<String, Value>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            format_version: FORMAT_VERSION,
            window_width: 1042,
            window_height: 675,
            window_position: None,
            theme: Theme::Dark,
            custom_themes: CustomThemes::default(),
            accent: Rgba([119, 140, 221, 255]),
            roundness: 1.0,
            pattern: Pattern::None,
            pattern_strength: 0.5,
            light: true,
            light_strength: 0.5,
            grain: true,
            grain_strength: 0.5,
            weather: Weather::Off,
            snow_speed: 1.0,
            snow_angle: 20.0,
            rain_speed: 1.0,
            rain_angle: 9.0,
            glass: true,
            glass_blur: 0.3,
            glass_tint: 0.64,
            animations: true,
            animation_speed: 1.0,
            font: DEFAULT_FONT.to_owned(),
            font_size: 13.0,
            secondary_font_size: 12.0,
            caret_shape: CaretShape::Bar,
            caret_color: None,
            caret_blink: true,
            caret_trail: true,
            caret_trail_strength: 0.5,
            look_up_ranks: true,
            ask_for_riot_id: true,
            rank_border: RankBorder::Wings,
            rank_emblem: RankEmblem::Classic,
            show_levels: true,
            account_sort: AccountSort::YourOrder,
            arrangement: Arrangement::Cards,
            riot_client_path: String::new(),
            launch_game: true,
            hide_riot_client: true,
            notifications: true,
            close_to_tray: false,
            start_minimized: true,
            renderer: GraphicsApi::Native,
            auto_lock_minutes: 0,
            hide_from_capture: true,
            block_overlay_injection: true,
            live_view: cfg!(debug_assertions),
            diagnostic_log: cfg!(debug_assertions),
            last_run_version: String::new(),
            release_notes_version: String::new(),
            release_notes: String::new(),
            selected_game: 0,
            game_order: Vec::new(),
            banner_positions: BTreeMap::new(),
            banner_positions_across: BTreeMap::new(),
            banner_looks: BTreeMap::new(),
            master_key: None,
            unknown: Map::new(),
        }
    }
}

/// The font every install of the system has.
#[cfg(target_os = "macos")]
pub(crate) const DEFAULT_FONT: &str = "SFNS.ttf";

/// The font every install of the system has.
#[cfg(not(target_os = "macos"))]
pub(crate) const DEFAULT_FONT: &str = "segoeui.ttf";

impl Settings {
    /// Reads a settings file, bringing values from older versions up to date.
    pub(crate) fn from_json(bytes: &[u8]) -> serde_json::Result<Self> {
        let mut values: Map<String, Value> = serde_json::from_slice(bytes)?;
        migrate(&mut values);

        let mut settings: Self = serde_json::from_value(Value::Object(values))?;
        settings.format_version = FORMAT_VERSION;
        settings.move_into_range();
        Ok(settings)
    }

    fn move_into_range(&mut self) {
        for (value, range) in [
            (&mut self.roundness, ROUNDNESS),
            (&mut self.pattern_strength, SHARE),
            (&mut self.light_strength, SHARE),
            (&mut self.grain_strength, SHARE),
            (&mut self.snow_speed, WEATHER_SPEED),
            (&mut self.snow_angle, WEATHER_ANGLE),
            (&mut self.rain_speed, WEATHER_SPEED),
            (&mut self.rain_angle, WEATHER_ANGLE),
            (&mut self.glass_blur, SHARE),
            (&mut self.glass_tint, GLASS_TINT),
            (&mut self.animation_speed, ANIMATION_SPEED),
            (&mut self.font_size, FONT_SIZE),
            (&mut self.secondary_font_size, SECONDARY_FONT_SIZE),
            (&mut self.caret_trail_strength, SHARE),
        ] {
            *value = value.clamp(*range.start(), *range.end());
        }

        let down = self.banner_positions.values_mut();
        for position in down.chain(self.banner_positions_across.values_mut()) {
            *position = position.clamp(*SHARE.start(), *SHARE.end());
        }

        for look in self.banner_looks.values_mut() {
            for (value, range) in [
                (&mut look.strength, BANNER_STRENGTH),
                (&mut look.height, BANNER_HEIGHT),
                (&mut look.fade_top, SHARE),
                (&mut look.fade_bottom, SHARE),
                (&mut look.fade_left, SHARE),
                (&mut look.fade_right, SHARE),
            ] {
                *value = value.clamp(*range.start(), *range.end());
            }
        }

        if self.custom_themes.current().is_none() {
            self.custom_themes.used = None;
        }

        self.window_width = self.window_width.max(MIN_WINDOW_SIZE.0);
        self.window_height = self.window_height.max(MIN_WINDOW_SIZE.1);
    }

    /// The games in the user's order. Games the order does not mention follow in their own.
    pub(crate) fn ordered_games(&self) -> Vec<Game> {
        let mut games: Vec<Game> = Vec::with_capacity(Game::ALL.len());
        let ordered = self
            .game_order
            .iter()
            .filter_map(|title| Game::from_title(title));

        for game in ordered.chain(Game::ALL) {
            if !games.contains(&game) {
                games.push(game);
            }
        }

        games
    }

    /// Remembers `games` as the user's order.
    pub(crate) fn set_game_order(&mut self, games: &[Game]) {
        self.game_order = games.iter().map(|game| game.title().to_owned()).collect();
    }

    /// The selected game, or the first when the file names one that does not exist.
    pub(crate) fn game(&self) -> Game {
        Game::ALL
            .get(self.selected_game)
            .copied()
            .unwrap_or(Game::ALL[0])
    }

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

/// Renames and converts what older versions wrote.
fn migrate(values: &mut Map<String, Value>) {
    if let Some(close_to_tray) = values.remove("minimize_to_tray") {
        values.entry("close_to_tray").or_insert(close_to_tray);
    }

    if values.remove("rounded_corners_enabled") == Some(Value::Bool(false)) {
        values.insert("corner_roundness".to_owned(), Value::from(0.0));
    }

    if values.remove("snow") == Some(Value::Bool(true)) {
        values
            .entry("weather")
            .or_insert_with(|| Value::from(Weather::Snow.id()));
    }

    if let Some(pattern) = values.get_mut("background") {
        let successor = match pattern.as_str() {
            Some("hexagons") => Some(Pattern::BarbedWire),
            Some("plus") => Some(Pattern::Checker),
            Some("diamonds") => Some(Pattern::Herringbone),
            Some("rings") => Some(Pattern::Scales),
            _ => None,
        };

        if let Some(successor) = successor {
            *pattern = Value::from(successor.id());
        }
    }

    if let Some(themes) = values.get_mut("custom_themes") {
        migrate_custom_themes(themes);
    }

    // A theme of the user's own is newer than those accents, so one in there was picked on purpose.
    let has_custom_theme = values
        .get("custom_themes")
        .and_then(|themes| themes.get("used"))
        .is_some_and(|used| !used.is_null());

    if has_custom_theme {
        return;
    }

    // Whoever had the accent that came with the theme gets the new one.
    let former_accents: &[Rgba] = match values.get("theme") {
        None => &FORMER_DARK_ACCENTS,
        Some(theme) if theme == Theme::Dark.id() => &FORMER_DARK_ACCENTS,
        Some(theme) if theme == Theme::Light.id() => &FORMER_LIGHT_ACCENTS,
        Some(_) => &[],
    };

    let has_former_accent = values.get("accent_color").is_some_and(|accent| {
        former_accents
            .iter()
            .any(|former| *accent == Value::from(former.0.as_slice()))
    });

    if has_former_accent {
        values.remove("accent_color");
    }
}

/// There used to be a single theme of the user's own, without a name.
fn migrate_custom_themes(themes: &mut Value) {
    let Some(former) = themes.as_object_mut() else {
        return;
    };

    let (Some(dark), Some(light)) = (former.remove("dark"), former.remove("light")) else {
        return;
    };

    let is_used = former.remove("is_used") == Some(Value::Bool(true));
    let has_colors = |palette: &Value| {
        palette
            .get("colors")
            .and_then(Value::as_object)
            .is_some_and(|colors| !colors.is_empty())
    };

    if is_used || has_colors(&dark) || has_colors(&light) {
        *themes = serde_json::json!({
            "used": is_used.then_some(0),
            "list": [{"name": CustomTheme::FIRST_NAME, "dark": dark, "light": light}],
        });
    }
}

/// Reads a colour, or the default when the value has another shape.
fn color_or_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: serde::de::DeserializeOwned + ColorSetting,
{
    let value = Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).unwrap_or_else(|_| T::fallback()))
}

trait ColorSetting {
    fn fallback() -> Self;
}

impl ColorSetting for Rgba {
    fn fallback() -> Self {
        Settings::default().accent
    }
}

impl ColorSetting for Option<Rgba> {
    fn fallback() -> Self {
        None
    }
}

/// The key parameters behind the `enabled` switch that Pulsar's settings have always had.
mod master_password {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use super::{KeyParams, Value};

    #[derive(Serialize)]
    struct Block<'a> {
        enabled: bool,
        #[serde(flatten)]
        key: Option<&'a KeyParams>,
    }

    #[allow(clippy::ref_option, reason = "serde decides how this is called")]
    pub(super) fn serialize<S: Serializer>(
        key: &Option<KeyParams>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        Block {
            enabled: key.is_some(),
            key: key.as_ref(),
        }
        .serialize(serializer)
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<KeyParams>, D::Error> {
        let block = Value::deserialize(deserializer)?;
        if block.get("enabled") != Some(&Value::Bool(true)) {
            return Ok(None);
        }

        KeyParams::deserialize(block)
            .map(Some)
            .map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(json: &str) -> Settings {
        Settings::from_json(json.as_bytes()).expect("readable settings")
    }

    #[test]
    fn an_empty_file_gives_the_defaults() {
        assert_eq!(read("{}"), Settings::default());
    }

    #[test]
    fn settings_read_back_as_they_were_saved() {
        let settings = Settings {
            theme: Theme::RosePine,
            accent: Rgba([1, 2, 3, 255]),
            caret_color: Some(Rgba([9, 8, 7, 200])),
            weather: Weather::Rain,
            auto_lock_minutes: 5,
            game_order: vec!["Valorant".to_owned()],
            banner_looks: BTreeMap::from([(
                "Valorant".to_owned(),
                BannerLook {
                    fade_right: 0.5,
                    ..BannerLook::default()
                },
            )]),
            ..Settings::default()
        };

        let saved = serde_json::to_string_pretty(&settings).expect("encode");
        assert_eq!(read(&saved), settings);
    }

    #[test]
    fn values_out_of_range_are_moved_into_it_and_unknown_ids_keep_the_default() {
        let settings = read(
            r#"{"glass_tint": 0.1, "font_pixel_size": 99, "theme": "from the future",
                "window_width": 10, "accent_color": [1, 2], "banner_positions": {"Valorant": 4},
                "banner_looks": {"Valorant": {"strength": 0, "height": 7}}}"#,
        );

        assert_eq!(settings.glass_tint, 0.3);
        assert_eq!(settings.font_size, 24.0);
        assert_eq!(settings.theme, Theme::Dark);
        assert_eq!(settings.window_width, 640);
        assert_eq!(settings.accent, Settings::default().accent);

        let position = settings.banner_position(Game::Valorant);
        assert_eq!(position.map(|position| position.down), Some(1.0));

        let look = settings.banner_look(Game::Valorant);
        assert_eq!(look.strength, *BANNER_STRENGTH.start());
        assert_eq!(look.height, 1.0);
        assert_eq!(look.fade_left, BannerLook::default().fade_left);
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

    #[test]
    fn values_from_older_versions_are_brought_up_to_date() {
        let old = read(
            r#"{"minimize_to_tray": true, "rounded_corners_enabled": false, "snow": true,
                "accent_color": [203, 166, 247, 255]}"#,
        );

        assert!(old.close_to_tray);
        assert_eq!(old.roundness, 0.0);
        assert_eq!(old.weather, Weather::Snow);
        assert_eq!(old.accent, Settings::default().accent);

        assert_eq!(read(r#"{"background": "rings"}"#).pattern, Pattern::Scales);
        assert_eq!(read(r#"{"background": "plus"}"#).pattern, Pattern::Checker);

        let newer_value_wins = read(
            r#"{"minimize_to_tray": true, "close_to_tray": false, "snow": true, "weather": "off"}"#,
        );

        assert!(!newer_value_wins.close_to_tray);
        assert_eq!(newer_value_wins.weather, Weather::Off);

        let other_theme = read(r#"{"theme": "nord", "accent_color": [203, 166, 247, 255]}"#);
        assert_eq!(other_theme.accent, FORMER_DARK_ACCENTS[0]);
    }

    #[test]
    fn a_former_accent_stays_when_it_was_picked_for_a_custom_theme() {
        let mut settings = Settings {
            accent: FORMER_DARK_ACCENTS[0],
            ..Settings::default()
        };

        settings.custom_themes.list.push(CustomTheme::default());
        settings.custom_themes.used = Some(0);

        let saved = serde_json::to_string(&settings).expect("encode");
        assert_eq!(read(&saved).accent, FORMER_DARK_ACCENTS[0]);
    }

    #[test]
    fn custom_themes_are_saved_with_what_was_changed_only() {
        let red = Rgba([200, 20, 20, 255]);
        let mut custom = CustomTheme {
            name: "Wine".to_owned(),
            dark: Palette::new(Theme::Nord),
            light: Palette::new(Theme::NordLight),
        };

        custom.dark.set_color(ThemePart::Window, Some(red));
        custom.dark.set_color(ThemePart::Text, Some(red));
        custom.dark.set_color(ThemePart::Text, None);

        let mut settings = Settings::default();
        settings.custom_themes.list.push(custom.clone());
        settings.custom_themes.used = Some(0);

        let saved = serde_json::to_value(&settings).expect("encode");
        assert_eq!(
            saved["custom_themes"]["list"][0]["dark"],
            serde_json::json!({"base": "nord", "colors": {"background": [200, 20, 20, 255]}})
        );

        let settings = read(&saved.to_string());
        assert_eq!(settings.custom_themes.current(), Some(&custom));
    }

    #[test]
    fn the_former_single_custom_theme_is_kept() {
        let settings = read(
            r#"{"custom_themes": {"is_used": true,
                "dark": {"base": "nord", "colors": {"background": [200, 20, 20, 255]}},
                "light": {"base": "light", "colors": {}}}}"#,
        );

        let custom = settings.custom_themes.current().expect("a theme in use");
        assert_eq!(custom.name, CustomTheme::FIRST_NAME);
        assert_eq!(custom.dark.base, Theme::Nord);
        assert_eq!(
            custom.dark.color(ThemePart::Window),
            Some(Rgba([200, 20, 20, 255]))
        );

        let untouched = read(
            r#"{"custom_themes": {"is_used": false,
                "dark": {"base": "dark", "colors": {}},
                "light": {"base": "light", "colors": {}}}}"#,
        );

        assert_eq!(untouched.custom_themes, CustomThemes::default());
    }

    #[test]
    fn a_custom_theme_that_is_gone_is_not_in_use() {
        let settings = read(r#"{"custom_themes": {"used": 3, "list": []}}"#);
        assert_eq!(settings.custom_themes.used, None);
    }

    #[test]
    fn new_themes_get_a_name_of_their_own() {
        let mut themes = CustomThemes::default();
        assert_eq!(themes.free_name(), "My theme");

        themes.list.push(CustomTheme::default());
        assert_eq!(themes.free_name(), "My theme 2");
    }

    #[test]
    fn former_default_accents_become_the_new_one() {
        let accent = |text: &str| read(text).accent;
        let new = Settings::default().accent;

        assert_eq!(accent(r#"{"accent_color": [176, 178, 248, 255]}"#), new);
        assert_eq!(accent(r#"{"accent_color": [0, 146, 255, 255]}"#), new);
        assert_eq!(
            accent(r#"{"theme": "light", "accent_color": [88, 72, 212, 255]}"#),
            new
        );

        let own = accent(r#"{"theme": "light", "accent_color": [176, 178, 248, 255]}"#);
        assert_eq!(own, Rgba([176, 178, 248, 255]));
    }

    #[test]
    fn values_this_version_does_not_know_are_written_back() {
        let settings = read(r#"{"from_the_future": {"kept": [1, 2]}}"#);
        let saved = serde_json::to_value(&settings).expect("encode");
        assert_eq!(saved["from_the_future"]["kept"][1], 2);
    }

    #[test]
    fn a_value_of_the_wrong_type_makes_the_file_unreadable() {
        assert!(Settings::from_json(br#"{"glass": "yes"}"#).is_err());
        assert!(Settings::from_json(b"[]").is_err());
        assert!(Settings::from_json(br#"{"master_password": {"enabled": true}}"#).is_err());
    }

    #[test]
    fn games_the_order_does_not_mention_follow_in_their_own() {
        let mut settings = read(r#"{"carousel_order": ["2XKO", "Gone", "Valorant", "2XKO"]}"#);
        let expected = [
            Game::TwoXko,
            Game::Valorant,
            Game::League,
            Game::Tactics,
            Game::Runeterra,
        ];

        assert_eq!(settings.ordered_games(), expected);

        settings.selected_game = 99;
        assert_eq!(settings.game(), Game::League);
    }
}
