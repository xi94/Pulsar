//! The section about how Pulsar looks and moves: theme, text, cursor, glass and motion.

use pgui::prelude::*;

use super::{Options, searchable};
use crate::command::{Command, SharePlace};
use crate::screens::library::LibraryView;
use crate::settings::{
    ANIMATION_SPEED, FONT_SIZE, GLASS_TINT, ROUNDNESS, SECONDARY_FONT_SIZE, SHARE,
};

impl Options<'_, '_> {
    pub(super) fn show_appearance(&mut self, page: &mut OptionsUi<'_>) {
        self.show_theme(page);
        self.show_text(page);
        self.show_effects(page);
    }

    // ---- Theme ----------------------------------------------------------------------------------

    fn show_theme(&mut self, page: &mut OptionsUi<'_>) {
        page.group("Theme");
        self.show_theme_choice(page);

        let accent = OptionRow::new("Accent color")
            .description("Buttons, focus rings, markers and progress.")
            .keywords("colour highlight buttons custom picker");

        let before = Color::from(self.settings.accent);
        let mut color = before;
        let is_default = self.settings.has_default_accent();

        if page.color(accent, &mut color, is_default) {
            self.settings.set_accent(None);
        } else if color != before {
            self.settings.set_accent(Some(color.into()));
        }

        let corners = OptionRow::new("Corner roundness")
            .description("From sharp edges to soft ones.")
            .keywords("radius rounded corners sharp soft");

        page.slider(
            corners,
            Slider::new(&mut self.settings.roundness, ROUNDNESS),
            self.defaults.roundness,
        );
    }

    /// The theme is picked in two steps: dark or light, and the colours that come in both.
    fn show_theme_choice(&mut self, page: &mut OptionsUi<'_>) {
        let was_light = self.settings.is_light();
        let themes = &self.settings.custom_themes;
        let before = match themes.used_index() {
            Some(index) => ThemeChoice::Custom(index),
            None => ThemeChoice::BuiltIn(self.settings.theme.family()),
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
            .keywords(searchable::<ThemeFamily>(
                "palette colour colors interface look custom own pink mocha latte",
            ));

        let built_in = ThemeFamily::ALL
            .iter()
            .map(|&family| (ThemeChoice::BuiltIn(family), family.label().to_owned()));

        let own = themes
            .list()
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
            .shown(themes.used_index().is_some());

        if page.button(edit, "Edit", Icon::Edit) {
            self.theme_editor.edit(self.settings);
        }

        let create = OptionRow::new("Your own theme")
            .description("Starts with the colors you have now, and joins the list above.")
            .keywords("custom palette create new make add editor colour");

        if page.button(create, "New theme", Icon::Add) {
            self.theme_editor.create(self.settings);
        }

        let import = OptionRow::new("Shared theme")
            .description("Opens a theme file, and shows it to you before anything changes.")
            .keywords("import load file custom palette friend download colour");

        if page.button(import, "Import", Icon::FolderOpen) {
            self.commands.push(Command::ImportTheme(SharePlace::File));
        }

        if (is_light, choice) == (was_light, before) {
            return;
        }

        match choice {
            ThemeChoice::BuiltIn(family) => self.settings.use_built_in_theme(family, is_light),
            ThemeChoice::Custom(index) => self.settings.use_custom_theme(index, is_light),
        }
    }

    // ---- Text and cursor ------------------------------------------------------------------------

    fn show_text(&mut self, page: &mut OptionsUi<'_>) {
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

        let shown = Color::from(settings.caret_color.unwrap_or(settings.accent));
        let mut picked = shown;
        if page.color(color, &mut picked, settings.caret_color.is_none()) {
            settings.caret_color = None;
        } else if picked != shown {
            settings.caret_color = Some(picked.into());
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
            Slider::new(&mut settings.caret_trail_strength, SHARE),
            defaults.caret_trail_strength,
        );
    }

    // ---- Glass and motion -----------------------------------------------------------------------

    fn show_effects(&mut self, page: &mut OptionsUi<'_>) {
        const DEMO_HEIGHT: f32 = 92.0;
        const CHOICE_HEIGHT: f32 = 32.0;

        let library = &self.view.library;
        let (settings, defaults) = (&mut *self.settings, &self.defaults);

        page.group("Glass");

        let choice = Segmented::new(&mut settings.glass, GlassKind::ALL).natural_width(page.ui());
        let glass = OptionRow::new("Glass style")
            .description("What cards, menus and popups are made of.")
            .keywords("blur frosted liquid lens translucent transparent acrylic vibrancy")
            .control(Vec2::new(choice.min(page.width()), CHOICE_HEIGHT))
            .block(DEMO_HEIGHT);

        let has_glass = settings.glass != GlassKind::Off;

        page.setting(
            glass,
            &mut settings.glass,
            &defaults.glass,
            |space, glass| {
                space.control(|ui| ui.add(Segmented::new(glass, GlassKind::ALL)));
                space.block(|ui| show_glass_sample(ui, library, *glass));
            },
        );

        let blur = OptionRow::new("Blur")
            .keywords("glass frost strength")
            .detail()
            .shown(has_glass);

        page.slider(
            blur,
            Slider::new(&mut settings.glass_blur, SHARE),
            defaults.glass_blur,
        );

        let tint = OptionRow::new("Tint")
            .keywords("glass popups menus opacity darkness transparency see through")
            .detail()
            .shown(has_glass);

        page.slider(
            tint,
            Slider::new(&mut settings.glass_tint, GLASS_TINT),
            defaults.glass_tint,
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
            Slider::new(&mut settings.animation_speed, ANIMATION_SPEED).kind(SliderKind::Multiply),
            defaults.animation_speed,
        );
    }
}

/// An entry in the list of themes.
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
    page.stepper(
        row,
        Stepper::new(&mut pixels, range).unit(" px"),
        whole(default),
    );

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

    let choice = Segmented::new(shape, CaretShape::ALL).natural_width(page.ui());
    let sample = CaretSample::new(TEXT, SAMPLE).natural_width(page.ui());
    let sample = Vec2::new(sample.max(SAMPLE.x), SAMPLE.y);
    let is_side_by_side = choice + GAP + sample.x <= page.width();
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
                ui.add(Segmented::new(shape, CaretShape::ALL));

                let width = ui.available_width().min(sample.x);
                ui.add(CaretSample::new(TEXT, Vec2::new(width, sample.y)));
            });
        });
    });
}

/// A pane of glass in front of the banner.
fn show_glass_sample(ui: &mut Ui<'_>, view: &LibraryView<'_>, kind: GlassKind) {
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
                ui.centered_block("text", 0.0, centered, |ui| {
                    ui.strong(match kind {
                        GlassKind::Off => "No glass",
                        GlassKind::Frosted => "Frosted glass",
                        GlassKind::Liquid => "Liquid glass",
                    });
                });
            });
        });
    });
}
