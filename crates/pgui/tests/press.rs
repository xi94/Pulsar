//! Checks that buttons give way under a press, written against the public API.

use std::time::{Duration, Instant};

use pgui::RawInput;
use pgui::prelude::*;

const MIDDLE: Vec2 = Vec2::new(40.0, 20.0);

/// Draws `add` until it has settled after `events`.
fn settled(events: &[InputEvent], add: impl Fn(&mut Ui<'_>)) -> Context {
    let mut ctx = Context::new();
    let mut time = Instant::now();

    let mut frame = |events| {
        time += Duration::from_millis(100);
        let input = RawInput {
            screen_size: Vec2::new(300.0, 200.0),
            events,
            time,
            ..RawInput::default()
        };

        ctx.run(input, &add);
    };

    frame(vec![]);
    for event in events {
        frame(vec![event.clone()]);
    }

    for _ in 0..20 {
        frame(vec![]);
    }

    ctx
}

/// The width of what `add` draws in front of the window's background.
fn drawn_width(events: &[InputEvent], add: impl Fn(&mut Ui<'_>)) -> f32 {
    let background = settled(events, |_| {}).draw_list().vertices().len();
    let drawn = settled(events, add);

    let across = drawn.draw_list().vertices()[background..]
        .iter()
        .map(|vertex| vertex.position[0]);

    let (left, right) = across.fold((f32::MAX, f32::MIN), |(left, right), x| {
        (left.min(x), right.max(x))
    });

    right - left
}

fn hover() -> InputEvent {
    InputEvent::PointerMove { position: MIDDLE }
}

fn press() -> InputEvent {
    InputEvent::PointerDown {
        position: MIDDLE,
        modifiers: Modifiers::default(),
    }
}

#[test]
fn a_button_gives_way_while_it_is_held() {
    let add = |ui: &mut Ui<'_>| {
        ui.add(Button::new("Save").height(40.0));
    };

    let resting = drawn_width(&[hover()], add);
    let held = drawn_width(&[hover(), press()], add);

    assert!(held < resting - 1.0, "{held} of {resting}");
    assert!(held > resting * 0.92, "{held} of {resting}");
}

#[test]
fn an_icon_button_gives_way_too() {
    let add = |ui: &mut Ui<'_>| {
        ui.add(
            IconButton::new(Icon::Edit)
                .size(60.0)
                .kind(ButtonKind::Soft),
        );
    };

    let resting = drawn_width(&[hover()], add);
    let held = drawn_width(&[hover(), press()], add);

    assert!(held < resting - 1.0, "{held} of {resting}");
}

#[test]
fn a_disabled_button_stays_as_it_is() {
    let add = |ui: &mut Ui<'_>| {
        ui.add(Button::new("Save").height(40.0).enabled(false));
    };

    let resting = drawn_width(&[hover()], add);
    let held = drawn_width(&[hover(), press()], add);

    assert_eq!(held, resting);
}
