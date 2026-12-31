//! The window where the banner of a game is picked, moved and faded.

use std::ops::RangeInclusive;

use pgui::prelude::*;

use crate::accounts::games::Game;
use crate::command::{Command, Commands};
use crate::screens::library::{self, LibraryView};
use crate::settings::{
    BANNER_HEIGHT, BANNER_STRENGTH, BannerLayout, BannerLook, PatternPlace, SHARE, Settings,
};

const PADDING: f32 = 20.0;
const ROW_GAP: f32 = 8.0;

const SLIDER_WIDTH: f32 = 216.0;

/// The longest names of what can be changed about an image.
const POSITION: &str = "Position";
const STRENGTH: &str = "Strength";

/// The window, which keeps its game while it fades out.
#[derive(Debug, Default)]
pub(super) struct BannerEditor {
    game: Option<Game>,
    is_open: bool,
}

/// The action of a button in the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EditorAction {
    Reset,
    Close,
}

impl BannerEditor {
    pub(super) fn open(&mut self, game: Game) {
        self.game = Some(game);
        self.is_open = true;
    }

    pub(super) fn close(&mut self) {
        self.is_open = false;
    }

    /// Shows the window while it is open or fading out. Changes go into `settings` right away.
    pub(super) fn show(
        &mut self,
        ui: &mut Ui<'_>,
        view: &LibraryView<'_>,
        settings: &mut Settings,
        commands: &mut Commands,
    ) {
        const WIDTH: f32 = 1040.0;

        let Some(game) = self.game else {
            return;
        };

        let view = LibraryView { game, ..*view };
        let dialog = Modal::new()
            .width(WIDTH)
            .padding(0.0)
            .spacing(0.0)
            .growing()
            .show(ui, self.is_open, |ui| {
                show_content(ui, &view, settings, commands)
            });

        let Some(dialog) = dialog else {
            return;
        };

        match dialog.inner {
            Some(EditorAction::Reset) => settings.reset_banner(game),
            Some(EditorAction::Close) => self.close(),
            None if dialog.close_requested => self.close(),
            None => {}
        }
    }
}

fn show_content(
    ui: &mut Ui<'_>,
    view: &LibraryView<'_>,
    settings: &mut Settings,
    commands: &mut Commands,
) -> Option<EditorAction> {
    const FOOTER: f32 = 64.0;
    const TITLE_GAP: f32 = 2.0;
    const COLUMN_GAP: f32 = 24.0;
    const MIN_PREVIEW: f32 = 200.0;
    const HIDDEN_OPACITY: f32 = 0.35;

    /// The body cuts off what sticks out of it, and the first button has a shadow.
    const SHADOW_ROOM: f32 = 10.0;

    let head = Margin {
        left: PADDING,
        right: PADDING,
        top: 18.0,
        bottom: 14.0 - SHADOW_ROOM,
    };

    Frame::none().margin(head).show(ui, |ui| {
        ui.set_spacing(TITLE_GAP);
        ui.add(Label::new(format!("{} banner", view.game.title())).style(TextStyle::TitleStrong));

        let hint = "Drag the image to choose which part of it shows.";
        ui.add(Label::new(hint).style(TextStyle::Secondary).dim());
    });

    let body = Margin {
        left: PADDING,
        right: PADDING,
        top: SHADOW_ROOM,
        bottom: PADDING,
    };

    ui.dialog_body(FOOTER, body, |ui| {
        let controls = controls_width(ui);

        ui.beside_column(MIN_PREVIEW, controls, COLUMN_GAP, |ui, preview_width| {
            show_preview(ui, preview_width, view, settings);

            ui.vertical(|ui| {
                ui.set_spacing(ROW_GAP);
                show_switch(ui, view.game, settings);

                // Without an image there is nothing to change about it.
                let is_shown = settings.banner_look(view.game).is_shown;
                let id = ui.make_id("image_options");
                let shown = ui.ctx_mut().animate_bool(id, is_shown);

                ui.set_inert(!is_shown);
                ui.multiply_opacity(HIDDEN_OPACITY + (1.0 - HIDDEN_OPACITY) * shown);

                show_image_buttons(ui, view, commands);
                show_layouts(ui, view.game, settings);
                show_sliders(ui, view.game, settings);
            });
        });
    });

    let reset = Button::neutral("Reset all").enabled(settings.is_banner_changed(view.game));
    match ui.dialog_buttons(PADDING, vec![reset, Button::primary("Done")]) {
        Some(0) => Some(EditorAction::Reset),
        Some(_) => Some(EditorAction::Close),
        None => None,
    }
}

/// The width that the controls need for their longest texts.
fn controls_width(ui: &Ui<'_>) -> f32 {
    const MIN_WIDTH: f32 = 310.0;

    let row = name_width(ui) + UndoButton::SIZE + SLIDER_WIDTH;

    row.max(share_button().natural_width(ui)).max(MIN_WIDTH)
}

/// The width of the column with the names, which all sliders start after.
fn name_width(ui: &Ui<'_>) -> f32 {
    const MIN_WIDTH: f32 = 58.0;

    [POSITION, STRENGTH]
        .into_iter()
        .map(|name| ui.ctx().text_width(TextStyle::Secondary, name).ceil())
        .fold(MIN_WIDTH, f32::max)
}

/// The banner on the background of the window, as it looks behind the library.
fn show_preview(ui: &mut Ui<'_>, width: f32, view: &LibraryView<'_>, settings: &mut Settings) {
    const MIN_HEIGHT: f32 = 120.0;

    /// The space for the rest of the dialog and around it.
    const REST: f32 = 210.0;

    // It gets smaller in a low window, so that all of it stays in view.
    let window = ui.ctx().screen_rect();
    let highest = (window.h - REST).max(MIN_HEIGHT);
    let scale = (width / window.w).min(highest / window.h);
    let size = Vec2::new((window.w * scale).round(), (window.h * scale).round());

    let mut focus = view.banner_focus();
    let mut art = Rect::default();

    // The page around the dialog can go without the pattern that the library has.
    let has_pattern = settings.pattern_place != PatternPlace::Settings;
    let preview = Preview::new(size).on_window(scale).pattern(has_pattern);

    let area = preview.show(ui, |ui| {
        let frame = ui.max_rect();
        art = view.banner_area(frame);

        let id = ui.make_id("image_shown");
        let is_shown = settings.banner_look(view.game).is_shown;
        let shown = ui.ctx_mut().animate_bool(id, is_shown);
        ui.multiply_opacity(shown);

        HeroArt::new((view.game, view.has_custom_banner()), view.banner())
            .focus(focus)
            .look(view.banner_look())
            .framed(frame, ui.style().radii.panel)
            .window_scale(scale)
            .show(ui, art);
    });

    if settings.banner_look(view.game).is_shown
        && let Some(picture) = view.banner()
        && HeroArt::reposition(ui, picture, art, area, &mut focus)
    {
        let position = library::banner_position(focus);
        settings.move_banner(view.game, Some(position));
    }
}

/// Whether the game has an image at all.
fn show_switch(ui: &mut Ui<'_>, game: Game, settings: &mut Settings) {
    const HEIGHT: f32 = 28.0;

    let mut look = settings.banner_look(game);
    let was_shown = look.is_shown;

    ui.row(HEIGHT, |ui| {
        ui.add(Label::new("Show an image").style(TextStyle::SecondaryStrong));
        ui.with_layout(Layout::right_to_left(), |ui| ui.toggle(&mut look.is_shown));
    });

    if look.is_shown != was_shown {
        settings.set_banner_look(game, look);
    }
}

/// The ready-made layouts. The list says so once the user changed something themselves.
fn show_layouts(ui: &mut Ui<'_>, game: Game, settings: &mut Settings) {
    const HEIGHT: f32 = 32.0;
    const WIDTH: f32 = 150.0;
    const CHANGED: &str = "Custom";

    let before = settings.banner_look(game).layout();
    let mut layout = before;
    let options = BannerLayout::ALL
        .iter()
        .map(|&layout| (Some(layout), layout.label()));

    ui.row(HEIGHT, |ui| {
        ui.add(Label::new("Layout").style(TextStyle::SecondaryStrong));

        ui.with_layout(Layout::right_to_left(), |ui| {
            let mut dropdown = Dropdown::new(&mut layout, options)
                .width(WIDTH)
                .height(HEIGHT);

            if before.is_none() {
                dropdown = dropdown.value_text(CHANGED);
            }

            ui.add(dropdown);
        });
    });

    if let Some(layout) = layout.filter(|_| layout != before) {
        settings.set_banner_look(game, BannerLook::of(layout));
    }
}

fn show_image_buttons(ui: &mut Ui<'_>, view: &LibraryView<'_>, commands: &mut Commands) {
    const HEIGHT: f32 = 32.0;
    const GAP: f32 = 8.0;

    let choose = Button::new("Choose image")
        .icon(Icon::FolderOpen)
        .height(HEIGHT);

    let remove = Button::new("Use original").icon(Icon::Reset).height(HEIGHT);
    let both = choose.natural_width(ui) + GAP + remove.natural_width(ui);

    let layout = if both <= ui.available_width() {
        Layout::left_to_right()
    } else {
        Layout::top_down()
    };

    ui.with_layout(
        layout.with_cross_align(Align::Start).with_spacing(GAP),
        |ui| {
            if ui.add(choose).clicked() {
                commands.push(Command::ChooseBanner(view.game));
            }

            if view.has_custom_banner() && ui.add(remove).clicked() {
                commands.push(Command::RemoveBanner(view.game));
            }
        },
    );

    let formats = Label::new("PNG, JPEG or looping GIF").style(TextStyle::Caption);
    ui.add(formats.faint());
}

fn show_sliders(ui: &mut Ui<'_>, game: Game, settings: &mut Settings) {
    const GROUP_GAP: f32 = 6.0;

    let mut look = settings.banner_look(game);
    let before = look;
    let usual = BannerLook::default();

    ui.add_space(GROUP_GAP);
    ui.add(Label::new("Image").style(TextStyle::SecondaryStrong));
    show_position(ui, game, settings);
    show_slider(ui, "Height", &mut look.height, usual.height, BANNER_HEIGHT);
    show_slider(
        ui,
        STRENGTH,
        &mut look.strength,
        usual.strength,
        BANNER_STRENGTH,
    );

    ui.add_space(GROUP_GAP);
    ui.add(Label::new("Fade from each side").style(TextStyle::SecondaryStrong));

    for (side, fade, usual) in [
        ("Top", &mut look.fade_top, usual.fade_top),
        ("Bottom", &mut look.fade_bottom, usual.fade_bottom),
        ("Left", &mut look.fade_left, usual.fade_left),
        ("Right", &mut look.fade_right, usual.fade_right),
    ] {
        show_slider(ui, side, fade, usual, SHARE);
    }

    if look != before {
        settings.set_banner_look(game, look);
    }

    ui.add_space(GROUP_GAP);
    let share = share_button()
        .enabled(!settings.is_banner_look_shared(game))
        .fill_width();

    if ui.add(share).clicked() {
        settings.share_banner_look(game);
    }
}

fn share_button() -> Button {
    const HEIGHT: f32 = 32.0;
    Button::new("Use this look for all games").height(HEIGHT)
}

/// Whether the image was dragged, with the way back.
fn show_position(ui: &mut Ui<'_>, game: Game, settings: &mut Settings) {
    let is_moved = settings.banner_position(game).is_some();

    let is_reset = show_value(ui, POSITION, is_moved, |ui| {
        let state = if is_moved { "Moved" } else { "Not moved" };
        ui.add(Label::new(state).style(TextStyle::Secondary).faint());
    });

    if is_reset {
        settings.move_banner(game, None);
    }
}

fn show_slider(
    ui: &mut Ui<'_>,
    name: &str,
    value: &mut f32,
    usual: f32,
    range: RangeInclusive<f32>,
) {
    let is_changed = *value != usual;
    let is_reset = show_value(ui, name, is_changed, |ui| {
        let slider = Slider::new(value, range).width(SLIDER_WIDTH).id_salt(name);
        ui.add(slider);
    });

    if is_reset {
        *value = usual;
    }
}

/// A row with a name, a control at its right end, and a way back in between once the value was
/// changed. Returns whether that was used.
fn show_value(
    ui: &mut Ui<'_>,
    name: &str,
    is_changed: bool,
    add: impl FnOnce(&mut Ui<'_>),
) -> bool {
    const HEIGHT: f32 = 28.0;

    ui.row(HEIGHT, |ui| {
        ui.set_spacing(0.0);

        let name_space = Vec2::new(name_width(ui), HEIGHT);
        ui.allocate_ui(name_space, Layout::left_to_right(), |ui| {
            ui.add(Label::new(name).style(TextStyle::Secondary).dim());
        });

        let undo = UndoButton::new(is_changed).tooltip("Back to the usual");
        let is_reset = ui.add(undo).clicked();

        ui.with_layout(Layout::right_to_left(), add);
        is_reset
    })
    .inner
}
