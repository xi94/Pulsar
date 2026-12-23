//! The options about how Pulsar looks and moves.

use pgui::prelude::*;

use super::{Options, named};
use crate::accounts::games::Game;
use crate::art::Picture;
use crate::look;
use crate::screens::library::LibraryView;
use crate::settings::{
    ANIMATION_SPEED, CaretShape, CustomTheme, FONT_SIZE, GLASS_TINT, Palette, Pattern, ROUNDNESS,
    Rgba, SECONDARY_FONT_SIZE, Settings, ThemePart, WEATHER_ANGLE, WEATHER_SPEED, Weather,
};

const WHOLE: std::ops::RangeInclusive<f32> = 0.0..=1.0;
const MAX_COLUMNS: usize = 5;

impl Options<'_, '_> {
    // ---- Theme --------------------------------------------------------------------------------

    pub(super) fn show_theme(&mut self, page: &mut OptionsUi<'_>) {
        page.group("Theme");
        self.show_theme_choice(page);

        let accent = OptionRow::new("Accent color")
            .description("Buttons, focus rings, markers and progress.")
            .keywords("colour highlight buttons custom picker");

        let before = look::color(self.settings.accent);
        let mut color = before;
        let is_default = has_default_accent(self.settings);

        if page.color(accent, &mut color, is_default) {
            set_accent(self.settings, None);
        } else if color != before {
            set_accent(self.settings, Some(look::rgba(color)));
        }

        let corners = OptionRow::new("Corner roundness")
            .description("From sharp edges to soft ones.")
            .keywords("radius rounded corners sharp soft");

        page.slider(
            corners,
            &mut self.settings.roundness,
            self.defaults.roundness,
            ROUNDNESS,
            ValueFormat::Percent,
        );
    }

    /// The theme is picked in two steps: dark or light, and the colours that come in both.
    fn show_theme_choice(&mut self, page: &mut OptionsUi<'_>) {
        let was_light = look::is_light(self.settings);
        let themes = &self.settings.custom_themes;
        let before = match themes.used {
            Some(index) => ThemeChoice::Custom(index),
            None => ThemeChoice::BuiltIn(look::theme_kind(self.settings.theme).family()),
        };

        let mut is_light = was_light;
        let mut choice = before;

        let mode = OptionRow::new("Mode")
            .description("Every theme comes in both.")
            .keywords("dark light theme bright night day");

        page.choice(
            mode,
            &mut is_light,
            false,
            [(false, "Dark"), (true, "Light")],
        );

        let theme = OptionRow::new("Theme")
            .description("The colors of all of Pulsar.")
            .keywords(
                "palette colour colors interface look custom own forest ocean blossom pink gruvbox \
                 catppuccin mocha latte nord dracula tokyo night rose pine",
            );

        let built_in = ThemeFamily::ALL.iter().map(|&family| {
            let name = look::family_name(family).to_owned();
            (ThemeChoice::BuiltIn(family), name)
        });

        let own = themes
            .list
            .iter()
            .enumerate()
            .map(|(index, theme)| (ThemeChoice::Custom(index), theme.name.clone()));

        page.pick(
            theme,
            &mut choice,
            ThemeChoice::default(),
            built_in.chain(own),
        );

        let edit = OptionRow::new("Name and colors")
            .keywords("theme own custom palette edit change rename delete editor")
            .detail()
            .shown(themes.used.is_some());

        if page.button(edit, "Edit", Icon::Edit) {
            self.theme_editor.edit(self.settings);
        }

        let create = OptionRow::new("Your own theme")
            .description("Starts with the colors you have now, and joins the list above.")
            .keywords("custom palette create new make add editor colour");

        if page.button(create, "New theme", Icon::Add) {
            self.theme_editor.create(self.settings);
        }

        if (is_light, choice) == (was_light, before) {
            return;
        }

        match choice {
            ThemeChoice::BuiltIn(family) => use_built_in_theme(self.settings, family, is_light),
            ThemeChoice::Custom(index) => look::use_custom_theme(self.settings, index, is_light),
        }
    }

    // ---- Background ---------------------------------------------------------------------------

    pub(super) fn show_background(&mut self, page: &mut OptionsUi<'_>) {
        let (settings, defaults) = (&mut *self.settings, &self.defaults);

        page.group("Window");
        let pattern = OptionRow::new("Pattern")
            .description("A texture behind everything.")
            .keywords(
                "background backdrop texture dots grid lines polka topography starfield stars \
                 scanlines crosshatch barbed wire fence waves checker checkerboard chess \
                 triangles herringbone zigzag scales seigaiha japanese bricks \
                 wallpaper",
            );

        page.gallery(pattern, &mut settings.pattern, defaults.pattern, |picked| {
            Gallery::new("pattern", picked, Pattern::ALL, |pattern, size| {
                SelectableTile::pattern(pattern.label(), look::pattern(pattern), size)
            })
        });

        let strength = OptionRow::new("Strength")
            .keywords("pattern background intensity opacity subtle")
            .detail()
            .shown(settings.pattern != Pattern::None);

        page.slider(
            strength,
            &mut settings.pattern_strength,
            defaults.pattern_strength,
            WHOLE,
            ValueFormat::Percent,
        );

        let light = OptionRow::new("Soft light")
            .description("A gentle glow from the top of the window.")
            .keywords("background backdrop glow gradient top light depth");

        page.toggle(light, &mut settings.light, defaults.light);

        let strength = OptionRow::new("Strength")
            .keywords("soft light glow intensity")
            .detail()
            .shown(settings.light);

        page.slider(
            strength,
            &mut settings.light_strength,
            defaults.light_strength,
            WHOLE,
            ValueFormat::Percent,
        );

        let grain = OptionRow::new("Grain")
            .description("Fine film noise that keeps dark gradients smooth.")
            .keywords("background backdrop noise film texture");

        page.toggle(grain, &mut settings.grain, defaults.grain);

        let strength = OptionRow::new("Strength")
            .keywords("grain noise intensity")
            .detail()
            .shown(settings.grain);

        page.slider(
            strength,
            &mut settings.grain_strength,
            defaults.grain_strength,
            WHOLE,
            ValueFormat::Percent,
        );

        self.show_weather(page);
        self.show_banners(page);
    }

    fn show_weather(&mut self, page: &mut OptionsUi<'_>) {
        page.group("Weather");

        let (settings, defaults) = (&mut *self.settings, &self.defaults);

        let weather = OptionRow::new("Weather")
            .description("Snow or rain behind your games.")
            .keywords("snow rain winter snowfall rainfall storm seasonal christmas effect");

        page.choice(
            weather,
            &mut settings.weather,
            defaults.weather,
            named!(Weather::ALL),
        );

        let snows = settings.weather == Weather::Snow;
        let speed = OptionRow::new("Speed")
            .keywords("snow weather fall falling fast slow")
            .detail()
            .shown(snows);

        page.slider(
            speed,
            &mut settings.snow_speed,
            defaults.snow_speed,
            WEATHER_SPEED,
            ValueFormat::Multiplier(2),
        );

        let direction = OptionRow::new("Direction")
            .keywords("snow weather wind angle lean slant drift")
            .detail()
            .shown(snows);

        page.slider(
            direction,
            &mut settings.snow_angle,
            defaults.snow_angle,
            WEATHER_ANGLE,
            ValueFormat::Degrees,
        );

        let rains = settings.weather == Weather::Rain;
        let speed = OptionRow::new("Speed")
            .keywords("rain weather fall falling fast slow")
            .detail()
            .shown(rains);

        page.slider(
            speed,
            &mut settings.rain_speed,
            defaults.rain_speed,
            WEATHER_SPEED,
            ValueFormat::Multiplier(2),
        );

        let direction = OptionRow::new("Direction")
            .keywords("rain weather wind angle lean slant")
            .detail()
            .shown(rains);

        page.slider(
            direction,
            &mut settings.rain_angle,
            defaults.rain_angle,
            WEATHER_ANGLE,
            ValueFormat::Degrees,
        );
    }

    fn show_banners(&mut self, page: &mut OptionsUi<'_>) {
        const HEIGHT: f32 = 86.0;
        const EDIT: &str = "Edit";

        page.group("Games");
        let grid = Grid::new("banners", 100.0, HEIGHT)
            .gap(10.0)
            .max_columns(MAX_COLUMNS);

        let height = grid.layout_for(page.width()).height(Game::ALL.len());

        let row = OptionRow::new("Banners")
            .description(
                "Pick an image of your own for any game, move it into place and set how it fades.",
            )
            .keywords(
                "banner image picture wallpaper custom png jpeg jpg gif animated art background \
                 game position fade shade brightness gradient",
            )
            .block(height);

        let library = &self.view.library;
        let editor = &mut *self.banner_editor;

        page.row(row, |space| {
            space.block(|ui| {
                grid.show(ui, Game::ALL.len(), |ui, index| {
                    let game = Game::ALL[index];
                    let view = LibraryView { game, ..*library };

                    let mut tile = PictureTile::new(game.title(), view.banner())
                        .focus(view.banner_focus())
                        .icon(view.art.get(&Picture::GameIcon(game)))
                        .action(EDIT);

                    if view.has_custom_banner() {
                        tile = tile.badge("CUSTOM");
                    }

                    let size = Vec2::new(ui.available_width(), HEIGHT);
                    if tile.show(ui, size).is_some() {
                        editor.open(game);
                    }
                });
            });
        });
    }

    // ---- Text and cursor ----------------------------------------------------------------------

    pub(super) fn show_text(&mut self, page: &mut OptionsUi<'_>) {
        let (settings, defaults) = (&mut *self.settings, &self.defaults);

        page.group("Text");
        let font = OptionRow::new("Font")
            .description("Any font installed on this computer.")
            .keywords("typeface family text");

        page.font(font, &mut settings.font, &defaults.font);

        let size = OptionRow::new("Font size").keywords("text scale zoom bigger interface");
        show_font_size(
            page,
            size,
            &mut settings.font_size,
            defaults.font_size,
            FONT_SIZE,
        );

        let size = OptionRow::new("Small text size")
            .description("Labels, hints and secondary lines.")
            .keywords("secondary font scale smaller");

        show_font_size(
            page,
            size,
            &mut settings.secondary_font_size,
            defaults.secondary_font_size,
            SECONDARY_FONT_SIZE,
        );

        page.group("Cursor");
        self.show_cursor(page);
    }

    fn show_cursor(&mut self, page: &mut OptionsUi<'_>) {
        let (settings, defaults) = (&mut *self.settings, &self.defaults);

        show_cursor_style(page, &mut settings.caret_shape, defaults.caret_shape);

        let color = OptionRow::new("Cursor color")
            .description("Follows the accent unless you pick a color of its own.")
            .keywords("caret colour typing custom picker");

        let shown = look::color(settings.caret_color.unwrap_or(settings.accent));
        let mut picked = shown;
        if page.color(color, &mut picked, settings.caret_color.is_none()) {
            settings.caret_color = None;
        } else if picked != shown {
            settings.caret_color = Some(look::rgba(picked));
        }

        let blink = OptionRow::new("Blinking cursor")
            .description("Turn off to keep the cursor steady.")
            .keywords("caret blink flash flicker steady solid");

        page.toggle(blink, &mut settings.caret_blink, defaults.caret_blink);

        let trail = OptionRow::new("Cursor trail")
            .description("The cursor glides between letters as you type.")
            .keywords("caret typing smooth smear glide hop");

        page.toggle(trail, &mut settings.caret_trail, defaults.caret_trail);

        let length = OptionRow::new("Length")
            .keywords("caret trail strength")
            .detail()
            .shown(settings.caret_trail);

        page.slider(
            length,
            &mut settings.caret_trail_strength,
            defaults.caret_trail_strength,
            WHOLE,
            ValueFormat::Percent,
        );
    }

    // ---- Glass and motion ---------------------------------------------------------------------

    pub(super) fn show_effects(&mut self, page: &mut OptionsUi<'_>) {
        const DEMO_HEIGHT: f32 = 92.0;
        const TOGGLE: Vec2 = Vec2::new(36.0, 20.0);

        let library = &self.view.library;
        let (settings, defaults) = (&mut *self.settings, &self.defaults);

        page.group("Glass");
        let glass = OptionRow::new("Frosted glass")
            .description("Blurs what sits behind cards, menus and popups.")
            .keywords("blur popups menus translucent transparent acrylic vibrancy frost")
            .control(TOGGLE)
            .block(DEMO_HEIGHT);

        page.setting(
            glass,
            &mut settings.glass,
            &defaults.glass,
            |space, glass| {
                space.control(|ui| ui.add(Toggle::new(glass)));
                space.block(|ui| show_glass_sample(ui, library, *glass));
            },
        );

        let blur = OptionRow::new("Blur")
            .keywords("glass frost strength")
            .detail()
            .shown(settings.glass);

        page.slider(
            blur,
            &mut settings.glass_blur,
            defaults.glass_blur,
            WHOLE,
            ValueFormat::Percent,
        );

        let tint = OptionRow::new("Tint")
            .keywords("glass popups menus opacity darkness transparency see through")
            .detail()
            .shown(settings.glass);

        page.slider(
            tint,
            &mut settings.glass_tint,
            defaults.glass_tint,
            GLASS_TINT,
            ValueFormat::Percent,
        );

        page.group("Motion");
        let animations = OptionRow::new("Animations")
            .description("Turn off to make every change instant.")
            .keywords("motion effects reduce animate popups");

        page.toggle(animations, &mut settings.animations, defaults.animations);

        let speed = OptionRow::new("Speed")
            .keywords("animation motion fast slow")
            .detail()
            .shown(settings.animations);

        page.slider(
            speed,
            &mut settings.animation_speed,
            defaults.animation_speed,
            ANIMATION_SPEED,
            ValueFormat::Multiplier(2),
        );
    }
}

/// What the list of themes offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum ThemeChoice {
    BuiltIn(ThemeFamily),

    /// One of the user's own, by its place in their list.
    Custom(usize),
}

impl Default for ThemeChoice {
    fn default() -> Self {
        Self::BuiltIn(ThemeFamily::default())
    }
}

/// Switches to a built-in theme. An accent of the user's own stays, the old theme's makes way for
/// the new one's.
pub(super) fn use_built_in_theme(settings: &mut Settings, family: ThemeFamily, is_light: bool) {
    let follows_theme = has_theme_accent(settings);

    settings.custom_themes.used = None;
    settings.theme = look::saved_theme(family.theme(is_light));

    if follows_theme {
        settings.accent = theme_accent(settings);
    }
}

/// A theme for the user to make their own, which looks like the one in use.
pub(super) fn new_custom_theme(settings: &Settings) -> CustomTheme {
    let name = settings.custom_themes.free_name();

    if let Some(current) = settings.custom_themes.current() {
        return CustomTheme {
            name,
            ..current.clone()
        };
    }

    let family = look::theme_kind(settings.theme).family();
    let own_accent = (!has_theme_accent(settings)).then_some(settings.accent);

    let palette = |is_light| {
        let mut palette = Palette::new(look::saved_theme(family.theme(is_light)));
        palette.set_color(ThemePart::Accent, own_accent);
        palette
    };

    CustomTheme {
        name,
        dark: palette(false),
        light: palette(true),
    }
}

/// Changes the accent, or goes back to the one that comes with the theme. In the user's own theme it
/// is one of its colours.
fn set_accent(settings: &mut Settings, accent: Option<Rgba>) {
    let is_light = look::is_light(settings);

    if let Some(custom) = settings.custom_themes.current_mut() {
        let palette = custom.palette_mut(is_light);
        palette.set_color(ThemePart::Accent, accent);
    }

    settings.accent = accent.unwrap_or_else(|| theme_accent(settings));
}

fn theme_accent(settings: &Settings) -> Rgba {
    look::rgba(look::theme(settings).default_accent)
}

/// Whether the accent is the one that comes with the theme. How opaque it is does not count.
fn has_theme_accent(settings: &Settings) -> bool {
    let [own @ .., _] = settings.accent.0;
    let [theme @ .., _] = theme_accent(settings).0;

    own == theme
}

/// Whether there is no accent of the user's own to go back from.
fn has_default_accent(settings: &Settings) -> bool {
    match settings.custom_themes.current() {
        Some(custom) => {
            let palette = custom.palette(look::is_light(settings));
            palette.color(ThemePart::Accent).is_none()
        }
        None => has_theme_accent(settings),
    }
}

/// Font sizes are saved with decimals but chosen in whole pixels.
fn show_font_size(
    page: &mut OptionsUi<'_>,
    row: OptionRow,
    size: &mut f32,
    default: f32,
    range: std::ops::RangeInclusive<f32>,
) {
    let whole = |size: f32| size.round() as i32;
    let range = whole(*range.start())..=whole(*range.end());

    let mut pixels = whole(*size);
    page.stepper(row, &mut pixels, whole(default), range, " px");

    if pixels != whole(*size) {
        *size = pixels as f32;
    }
}

/// The shape of the cursor beside a field that shows it at work, or above it in a narrow window.
fn show_cursor_style(page: &mut OptionsUi<'_>, shape: &mut CaretShape, default: CaretShape) {
    const SAMPLE: Vec2 = Vec2::new(220.0, 34.0);
    const GAP: f32 = 14.0;
    const CHOICE_HEIGHT: f32 = 32.0;
    const TEXT: &str = "Hamsters Love Fika";

    let choice = Segmented::new("shape", shape, named!(CaretShape::ALL)).natural_width(page.ui());
    let is_side_by_side = choice + GAP + SAMPLE.x <= page.width();
    let height = if is_side_by_side {
        SAMPLE.y
    } else {
        CHOICE_HEIGHT + GAP + SAMPLE.y
    };

    let row = OptionRow::new("Cursor style")
        .keywords("caret text typing shape bar beam line block underline")
        .block(height);

    page.setting(row, shape, &default, |space, shape| {
        space.block(|ui| {
            let layout = if is_side_by_side {
                Layout::left_to_right()
            } else {
                Layout::top_down()
            };

            ui.with_layout(layout.with_spacing(GAP), |ui| {
                ui.add(Segmented::new("shape", shape, named!(CaretShape::ALL)));

                let width = ui.available_width().min(SAMPLE.x);
                ui.add(CaretSample::new(TEXT, Vec2::new(width, SAMPLE.y)));
            });
        });
    });
}

/// A pane of glass in front of the banner.
fn show_glass_sample(ui: &mut Ui<'_>, view: &LibraryView<'_>, is_on: bool) {
    const PANE_SHARE: f32 = 0.62;
    const PANE_HEIGHT: f32 = 52.0;

    Preview::new(ui.available_size()).show(ui, |ui| {
        let area = ui.max_rect();
        HeroArt::new("glass", view.banner())
            .focus(view.banner_focus())
            .look(view.banner_look())
            .show(ui, area);

        let pane = Vec2::new((area.w * PANE_SHARE).floor(), PANE_HEIGHT);
        let centered = Layout::top_down()
            .with_cross_align(Align::Center)
            .with_spacing(0.0);

        ui.centered_block("pane", 0.0, centered, |ui| {
            let card = Frame::card().margin(Margin::default()).size(pane);

            card.show(ui, |ui| {
                ui.centered_block("texts", 0.0, centered, |ui| {
                    ui.strong("Frosted glass");

                    let state = if is_on { "on" } else { "off" };
                    ui.add(Label::new(state).style(TextStyle::Secondary).dim());
                });
            });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWN: Rgba = Rgba([200, 20, 20, 255]);

    /// Saves a new theme as the editor does, and puts it in use.
    fn add_custom_theme(settings: &mut Settings, is_light: bool) {
        let custom = new_custom_theme(settings);
        settings.custom_themes.list.push(custom);

        let last = settings.custom_themes.list.len() - 1;
        look::use_custom_theme(settings, last, is_light);
    }

    #[test]
    fn a_new_custom_theme_looks_like_the_one_before_it() {
        let mut settings = Settings::default();
        set_accent(&mut settings, Some(OWN));

        let mut before = look::theme(&settings);
        before.default_accent = look::color(OWN);

        add_custom_theme(&mut settings, false);
        assert_eq!(look::theme(&settings), before);
        assert_eq!(settings.accent, OWN);
    }

    #[test]
    fn a_custom_theme_is_kept_while_a_built_in_one_is_used() {
        let mut settings = Settings::default();
        use_built_in_theme(&mut settings, ThemeFamily::Nord, false);
        add_custom_theme(&mut settings, false);
        set_accent(&mut settings, Some(OWN));

        use_built_in_theme(&mut settings, ThemeFamily::Forest, false);
        assert_eq!(look::theme(&settings), *ThemeKind::Forest.theme());
        assert_eq!(settings.accent, theme_accent(&settings));

        look::use_custom_theme(&mut settings, 0, false);
        assert_eq!(look::theme(&settings).text, ThemeKind::Nord.theme().text);
        assert_eq!(settings.accent, OWN);
    }

    #[test]
    fn a_new_theme_starts_as_a_copy_of_the_own_one_in_use() {
        let mut settings = Settings::default();
        add_custom_theme(&mut settings, false);
        set_accent(&mut settings, Some(OWN));

        let copy = new_custom_theme(&settings);
        assert_ne!(copy.name, settings.custom_themes.list[0].name);
        assert_eq!(copy.dark, settings.custom_themes.list[0].dark);
    }
}
