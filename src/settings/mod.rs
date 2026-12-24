//! The user's settings: what the settings page edits, plus what the app remembers between runs.
//!
//! They are saved as plain JSON under the names that every version of Pulsar uses. A missing value
//! keeps its default, a number out of range is moved into it, and a value this version does not
//! know is written back as it was.
//!
//! A new setting is a field of [`Settings`] with its default. The page for it is up to the screens.

mod banner;
mod choices;
mod format;
mod limits;
mod older_versions;
mod shared_theme;
mod theme;

use std::collections::BTreeMap;

use pgui::{BackgroundStyle, CaretShape, GraphicsApi, ThemeKind};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::accounts::games::Game;
use crate::storage::crypto::KeyParams;

pub(crate) use self::banner::{BannerLayout, BannerLook, BannerPosition};
pub(crate) use self::choices::{
    AccountSort, Arrangement, PatternPlace, RankBorder, RankEmblem, Weather,
};
pub(crate) use self::limits::{
    ANIMATION_SPEED, BANNER_HEIGHT, BANNER_STRENGTH, FONT_SIZE, GLASS_TINT, MIN_WINDOW_SIZE,
    PATTERN_SIZE, ROUNDNESS, SECONDARY_FONT_SIZE, SHARE, WEATHER_ANGLE, WEATHER_SPEED,
};
pub(crate) use self::shared_theme::MAX_SHARED_THEME_BYTES;
pub(crate) use self::theme::{CustomTheme, CustomThemes, Palette, Rgba};

const FORMAT_VERSION: u32 = 1;

/// Everything Pulsar saves outside the vault.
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
    #[serde(with = "format::choice")]
    pub(crate) theme: ThemeKind,

    pub(crate) custom_themes: CustomThemes,

    /// The colour of buttons and highlights.
    #[serde(rename = "accent_color", deserialize_with = "format::accent")]
    pub(crate) accent: Rgba,

    /// How round corners are, within [`ROUNDNESS`].
    #[serde(rename = "corner_roundness")]
    pub(crate) roundness: f32,

    /// The pattern behind everything.
    #[serde(rename = "background", with = "format::choice")]
    pub(crate) pattern: BackgroundStyle,

    /// How strong the pattern is, from 0 to 1.
    #[serde(rename = "background_intensity")]
    pub(crate) pattern_strength: f32,

    /// How large the pattern is, within [`PATTERN_SIZE`].
    #[serde(rename = "background_size")]
    pub(crate) pattern_size: f32,

    /// The pages with the pattern behind them.
    #[serde(rename = "background_place", with = "format::choice")]
    pub(crate) pattern_place: PatternPlace,

    /// Whether the pattern goes over the images of games, or only shows beside them.
    #[serde(rename = "background_over_banners")]
    pub(crate) pattern_over_banners: bool,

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
    #[serde(with = "format::choice")]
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
    #[serde(rename = "caret_style", with = "format::choice")]
    pub(crate) caret_shape: CaretShape,

    /// The colour of the text cursor, or the accent when there is none.
    #[serde(deserialize_with = "format::optional_color")]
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
    #[serde(with = "format::choice")]
    pub(crate) rank_border: RankBorder,

    #[serde(with = "format::choice")]
    pub(crate) rank_emblem: RankEmblem,

    /// Whether the levels of accounts are shown.
    pub(crate) show_levels: bool,

    /// The order of a game's list.
    #[serde(with = "format::choice")]
    pub(crate) account_sort: AccountSort,

    /// How a game's list is laid out.
    #[serde(rename = "account_arrangement", with = "format::choice")]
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
    #[serde(with = "format::choice")]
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

    /// Whether games have an image behind their accounts.
    pub(crate) show_banners: bool,

    /// How far down the part of a game's banner that shows is, by title, for the banners the user
    /// moved.
    pub(crate) banner_positions: BTreeMap<String, f32>,

    /// How far across it is.
    pub(crate) banner_positions_across: BTreeMap<String, f32>,

    /// How a game's banner fills the window, by title, for the banners the user changed.
    pub(crate) banner_looks: BTreeMap<String, BannerLook>,

    /// How the vault's key is wrapped, once there is a master password.
    #[serde(rename = "master_password", with = "format::master_password")]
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
            theme: ThemeKind::Dark,
            custom_themes: CustomThemes::default(),
            accent: Rgba([119, 140, 221, 255]),
            roundness: 1.0,
            pattern: BackgroundStyle::None,
            pattern_strength: 0.5,
            pattern_size: 1.0,
            pattern_place: PatternPlace::Everywhere,
            pattern_over_banners: true,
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
            show_banners: true,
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
        older_versions::migrate(&mut values);

        let mut settings: Self = serde_json::from_value(Value::Object(values))?;
        settings.format_version = FORMAT_VERSION;
        settings.move_into_range();
        Ok(settings)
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
            theme: ThemeKind::RosePine,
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
