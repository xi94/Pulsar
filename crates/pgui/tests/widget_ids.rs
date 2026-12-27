//! Widgets are told apart without the application naming them.

use pgui::prelude::*;
use pgui::{RawInput, Vec2};

/// Runs one frame of a window with `events`.
fn frame(ctx: &mut Context, events: Vec<InputEvent>, show: impl FnOnce(&mut Ui<'_>)) {
    let input = RawInput {
        events,
        screen_size: Vec2::new(800.0, 600.0),
        ..RawInput::default()
    };

    ctx.run(input, show);
}

/// A press and a release of the left button in the middle of `target`.
fn click(target: Rect) -> Vec<InputEvent> {
    let position = target.center();

    vec![
        InputEvent::PointerMove { position },
        InputEvent::PointerDown {
            position,
            modifiers: Modifiers::default(),
        },
        InputEvent::PointerUp { position },
    ]
}

#[test]
fn text_goes_into_the_clicked_field_only() {
    let mut ctx = Context::new();
    let (mut first, mut second) = (String::new(), String::new());
    let mut show_fields = |events| {
        let mut second_area = Rect::ZERO;
        frame(&mut ctx, events, |ui| {
            ui.text_edit(&mut first);
            second_area = ui.text_edit(&mut second).rect;
        });

        second_area
    };

    let target = show_fields(Vec::new());
    show_fields(click(target));
    show_fields(vec![InputEvent::Character('a')]);

    assert_eq!(first, "");
    assert_eq!(second, "a");
}

#[test]
fn a_button_in_every_row_reports_only_its_own_click() {
    const ROWS: usize = 3;

    let mut ctx = Context::new();
    let mut targets = [Rect::ZERO; ROWS];
    let mut clicked = Vec::new();

    for _ in 0..2 {
        let events = if targets[1] == Rect::ZERO {
            vec![]
        } else {
            click(targets[1])
        };

        frame(&mut ctx, events, |ui| {
            for (row, target) in targets.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    let delete = ui.button("Delete");
                    *target = delete.rect;

                    if delete.clicked() {
                        clicked.push(row);
                    }
                });
            }
        });
    }

    assert_eq!(clicked, [1]);
}

#[test]
fn a_field_keeps_the_keyboard_when_something_appears_above_it() {
    let mut ctx = Context::new();
    let mut name = String::new();
    let mut show_form = |events, has_error: bool| {
        let mut area = Rect::ZERO;
        frame(&mut ctx, events, |ui| {
            if has_error {
                ui.label("Enter a name");
                ui.button("Help");
            }

            area = ui.text_edit(&mut name).rect;
        });

        area
    };

    let target = show_form(Vec::new(), false);
    show_form(click(target), false);
    show_form(vec![InputEvent::Character('a')], true);
    show_form(vec![InputEvent::Character('b')], true);

    assert_eq!(name, "ab");
}

#[test]
fn a_button_that_says_something_new_is_still_the_same_one() {
    let mut ctx = Context::new();
    let mut ids = Vec::new();

    for count in 0..2 {
        frame(&mut ctx, Vec::new(), |ui| {
            ids.push(ui.button(format!("Clicked {count} times")).id);
        });
    }

    assert_eq!(ids[0], ids[1]);
}
