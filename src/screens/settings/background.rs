//! The section about what is behind the games: pattern, light, grain, weather and banners.

use pgui::prelude::*;

use super::{Options, searchable};
use crate::accounts::games::Game;
use crate::art::Picture;
use crate::screens::library::LibraryView;
use crate::settings::{SHARE, WEATHER_ANGLE, WEATHER_SPEED, Weather};

const MAX_COLUMNS: usize = 5;

impl Options<'_, '_> {
    pub(super) fn show_background(&mut self, page: &mut OptionsUi<'_>) {
        let (settings, defaults) = (&mut *self.settings, &self.defaults);

        page.group("Window");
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

        let strength = OptionRow::new("Strength")
            .keywords("pattern background intensity opacity subtle")
            .detail()
            .shown(settings.pattern != BackgroundStyle::None);

        page.slider(
            strength,
            &mut settings.pattern_strength,
            defaults.pattern_strength,
            SHARE,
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
            Weather::labelled(),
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
}
