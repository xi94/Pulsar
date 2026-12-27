//! Checks of the title bar, written against the public API.

use pgui::prelude::*;
use pgui::{InputEvent, Modifiers, RawInput, ViewportCommand, WindowState};

const WINDOW: Vec2 = Vec2::new(400.0, 300.0);

/// Shows a window with a title bar, and returns what it asked for and where the page starts.
fn frame(
    ctx: &mut Context,
    events: Vec<InputEvent>,
    has_dialog: bool,
) -> (Vec<ViewportCommand>, f32) {
    let input = RawInput {
        screen_size: WINDOW,
        events,
        ..RawInput::default()
    };

    let mut page_top = 0.0;
    let output = ctx.run(input, |ui| {
        TitleBar::new("Notes").show(ui);
        page_top = ui.available_rect().y;

        Modal::new().show(ui, has_dialog, |ui| ui.label("Really?"));
    });

    (output.commands, page_top)
}

fn click_close_button(has_dialog: bool) -> Vec<ViewportCommand> {
    let mut ctx = Context::new();
    let position = Vec2::new(WINDOW.x - 10.0, 10.0);
    let modifiers = Modifiers::default();

    for _ in 0..3 {
        frame(
            &mut ctx,
            vec![InputEvent::PointerMove { position }],
            has_dialog,
        );
    }

    let press = InputEvent::PointerDown {
        position,
        modifiers,
    };
    frame(&mut ctx, vec![press], has_dialog);
    frame(
        &mut ctx,
        vec![InputEvent::PointerUp { position }],
        has_dialog,
    )
    .0
}

#[test]
fn the_page_starts_below_the_title_bar() {
    let (_, page_top) = frame(&mut Context::new(), Vec::new(), false);
    assert_eq!(page_top, TitleBar::HEIGHT);
}

#[test]
fn the_window_can_be_closed_even_while_a_dialog_is_open() {
    for has_dialog in [false, true] {
        let commands = click_close_button(has_dialog);
        assert_eq!(commands, [ViewportCommand::Close], "dialog: {has_dialog}");
    }
}

#[test]
fn a_mac_window_has_no_second_set_of_buttons() {
    let input = RawInput {
        screen_size: WINDOW,
        window: WindowState {
            native_buttons: true,
            native_buttons_width: 70.0,
            ..WindowState::default()
        },
        ..RawInput::default()
    };

    let mut width = 0.0;
    Context::new().run(input, |ui| {
        width = ui.add(WindowControls::default()).rect.w;
    });

    assert_eq!(width, 0.0);
}
