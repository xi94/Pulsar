//! The section about what is behind the games: pattern, light, grain, weather and banners.

use pgui::prelude::*;

use super::{Options, searchable};
use crate::accounts::games::Game;
use crate::art::Picture;
use crate::screens::library::LibraryView;
use crate::settings::{
    PATTERN_SIZE, PatternPlace, SHARE, WEATHER_AMOUNT, WEATHER_ANGLE, WEATHER_SIZE, WEATHER_SPEED,
    Weather,
};

impl Options<'_, '_> {
    pub(super) fn show_background(&mut self, page: &mut OptionsUi<'_>) {
        self.show_pattern(page);
        self.show_light(page);
        self.show_weather(page);
        self.show_banners(page);
    }

    fn show_pattern(&mut self, page: &mut OptionsUi<'_>) {
        let (settings, defaults) = (&mut *self.settings, &self.defaults);

        page.group("Pattern");
        let pattern = OptionRow::new("Pattern")
            .description("A texture behind everything.")
            .keywords(searchable::<BackgroundStyle>(
                "background backdrop texture stars fence checkerboard chess zigzag seigaiha \
                 japanese wallpaper",
            ));

        page.gallery(pattern, &mut settings.pattern, defaults.pattern, |picked| {
            Gallery::new("pattern", picked, BackgroundStyle::ALL, |pattern, size| {
                SelectableTile::pattern(pattern.label(), pattern, size)
            })
        });

        let has_pattern = settings.pattern != BackgroundStyle::None;
        let strength = OptionRow::new("Strength")
            .keywords("pattern background intensity opacity subtle")
            .detail()
            .shown(has_pattern);

        page.slider(
            strength,
            &mut settings.pattern_strength,
            defaults.pattern_strength,
            SHARE,
            ValueFormat::Percent,
        );

        let size = OptionRow::new("Size")
            .keywords("pattern background scale zoom large small dense")
            .detail()
            .shown(has_pattern);

        page.slider(
            size,
            &mut settings.pattern_size,
            defaults.pattern_size,
            PATTERN_SIZE,
            ValueFormat::Multiplier(2),
        );

        let place = OptionRow::new("Show on")
            .description("Settings includes the lock screen.")
            .keywords("pattern background page library settings lock login only everywhere where")
            .detail()
            .shown(has_pattern);

        page.choice(
            place,
            &mut settings.pattern_place,
            defaults.pattern_place,
            PatternPlace::labelled(),
        );

        let has_banner = settings.show_banners && settings.pattern_place != PatternPlace::Settings;
        let over_banners = OptionRow::new("Over game images")
            .description("Turn it off to keep the pattern to the part without an image.")
            .keywords("pattern background banner image picture behind beside dark part")
            .detail()
            .shown(has_pattern && has_banner);

        page.toggle(
            over_banners,
            &mut settings.pattern_over_banners,
            defaults.pattern_over_banners,
        );
    }

    fn show_light(&mut self, page: &mut OptionsUi<'_>) {
        let (settings, defaults) = (&mut *self.settings, &self.defaults);

        page.group("Light");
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
            SHARE,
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
            SHARE,
            ValueFormat::Percent,
        );
    }

    fn show_weather(&mut self, page: &mut OptionsUi<'_>) {
        page.group("Weather");

        let (settings, defaults) = (&mut *self.settings, &self.defaults);

        let weather = OptionRow::new("Weather")
            .description("Snow or rain behind your games.")
            .keywords(
                "snow rain winter snowfall rainfall storm blizzard seasonal christmas effect",
            );

        page.choice(
            weather,
            &mut settings.weather,
            defaults.weather,
            Weather::labelled(),
        );

        let picked = settings.weather;
        let usual = defaults.weather_look(picked).unwrap_or_default();

        // The rows still fold away for a moment once there is no weather that they belong to.
        let mut no_look = usual;
        let look = settings.weather_look_mut(picked).unwrap_or(&mut no_look);

        let detail = |name: &str| OptionRow::new(name).detail().shown(picked != Weather::Off);

        page.slider(
            detail("Amount").keywords("weather snow rain density more less many few heavy"),
            &mut look.amount,
            usual.amount,
            WEATHER_AMOUNT,
            ValueFormat::Multiplier(2),
        );

        page.slider(
            detail("Size").keywords("weather snow rain flakes drops large small scale"),
            &mut look.size,
            usual.size,
            WEATHER_SIZE,
            ValueFormat::Multiplier(2),
        );

        page.slider(
            detail("Speed").keywords("weather snow rain falling fast slow"),
            &mut look.speed,
            usual.speed,
            WEATHER_SPEED,
            ValueFormat::Multiplier(2),
        );

        page.slider(
            detail("Direction").keywords("weather snow rain angle lean slant"),
            &mut look.angle,
            usual.angle,
            WEATHER_ANGLE,
            ValueFormat::Degrees,
        );

        page.slider(
            detail("Wind").keywords("weather snow rain gusts blow storm drift calm"),
            &mut look.wind,
            usual.wind,
            SHARE,
            ValueFormat::Percent,
        );
    }

    fn show_banners(&mut self, page: &mut OptionsUi<'_>) {
        const MIN_WIDTH: f32 = 100.0;
        const HEIGHT: f32 = 86.0;
        const EDIT: &str = "Edit";

        page.group("Game images");

        let images = OptionRow::new("Show images")
            .description(
                "Art behind the accounts of each game. Without it there is only the background.",
            )
            .keywords("banner image picture wallpaper hide none off no plain art game");

        page.toggle(
            images,
            &mut self.settings.show_banners,
            self.defaults.show_banners,
        );

        let library = &self.view.library;
        let tile_of = |game: Game| {
            let view = LibraryView { game, ..*library };

            let tile = PictureTile::new(game.title(), view.banner())
                .focus(view.banner_focus())
                .icon(view.art.get(&Picture::GameIcon(game)))
                .action(EDIT);

            if !view.settings.shows_banner(game) {
                tile.badge("HIDDEN")
            } else if view.has_custom_banner() {
                tile.badge("CUSTOM")
            } else {
                tile
            }
        };

        let tile_width = Game::ALL
            .iter()
            .map(|&game| tile_of(game).natural_width(page.ui()))
            .fold(MIN_WIDTH, f32::max);

        let grid = Grid::new("banners", tile_width, HEIGHT)
            .gap(10.0)
            .balanced(Game::ALL.len());

        let height = grid.layout_for(page.width()).height(Game::ALL.len());

        let row = OptionRow::new("Banners")
            .description(
                "Pick a game to change its image, how it fills the window and how it fades.",
            )
            .keywords(
                "banner image picture wallpaper custom png jpeg jpg gif animated art background \
                 game position fade shade brightness gradient",
            )
            .block(height)
            .shown(self.settings.show_banners);

        let editor = &mut *self.banner_editor;

        page.row(row, |space| {
            space.block(|ui| {
                grid.show(ui, Game::ALL.len(), |ui, index| {
                    let game = Game::ALL[index];
                    let size = Vec2::new(ui.available_width(), HEIGHT);

                    if tile_of(game).show(ui, size).is_some() {
                        editor.open(game);
                    }
                });
            });
        });
    }
}
