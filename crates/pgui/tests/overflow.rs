//! Checks that nothing is out of reach when there is more than fits, written against the public
//! API.

use pgui::prelude::*;
use pgui::{InputEvent, RawInput};

const WINDOW: Vec2 = Vec2::new(400.0, 300.0);
const MANY: usize = 30;

fn frame<R>(
    ctx: &mut Context,
    events: Vec<InputEvent>,
    show: impl FnOnce(&mut Ui<'_>) -> R,
) -> Option<R> {
    let input = RawInput {
        screen_size: WINDOW,
        events,
        ..RawInput::default()
    };

    let mut result = None;
    ctx.run(input, |ui| result = Some(show(ui)));
    result
}

/// Shows `count` buttons and returns the area of the last one.
fn buttons(ui: &mut Ui<'_>, count: usize) -> Rect {
    (0..count)
        .map(|number| ui.button(format!("Button {number}")).rect)
        .last()
        .unwrap_or_default()
}

/// Turns the wheel over the middle of the window, all the way down. Returns the last button's area.
fn after_scrolling(mut show: impl FnMut(&mut Ui<'_>) -> Rect) -> Rect {
    const TURNS: usize = 60;

    let mut ctx = Context::new();
    ctx.style_mut().motion.enabled = false;

    let position = WINDOW * 0.5;
    frame(
        &mut ctx,
        vec![InputEvent::PointerMove { position }],
        &mut show,
    );

    let mut last = Rect::ZERO;
    for _ in 0..TURNS {
        let wheel = InputEvent::Scroll {
            position,
            delta: -3.0,
        };

        last = frame(&mut ctx, vec![wheel], &mut show).unwrap_or_default();
    }

    last
}

fn is_in_window(area: Rect) -> bool {
    area.h > 0.0 && area.y >= 0.0 && area.bottom() <= WINDOW.y
}

#[test]
fn a_central_panel_scrolls_when_it_has_too_much() {
    let last = after_scrolling(|ui| {
        CentralPanel::default()
            .show(ui, |ui| buttons(ui, MANY))
            .inner
    });
    assert!(is_in_window(last), "the last button is at {last:?}");
}

#[test]
fn a_central_panel_stays_put_when_everything_fits() {
    let show = |ui: &mut Ui<'_>| CentralPanel::default().show(ui, |ui| buttons(ui, 2)).inner;
    let before = frame(&mut Context::new(), Vec::new(), show);

    assert_eq!(before, Some(after_scrolling(show)));
}

#[test]
fn a_side_panel_scrolls_when_it_has_too_much() {
    let last = after_scrolling(|ui| {
        SidePanel::left(WINDOW.x)
            .show(ui, |ui| buttons(ui, MANY))
            .inner
    });
    assert!(is_in_window(last), "the last button is at {last:?}");
}

#[test]
fn a_dialog_scrolls_when_it_is_taller_than_the_window() {
    let last = after_scrolling(|ui| {
        Modal::new()
            .show(ui, true, |ui| buttons(ui, MANY))
            .map_or_default(|dialog| dialog.inner)
    });

    assert!(is_in_window(last), "the last button is at {last:?}");
}

#[test]
fn a_menu_scrolls_when_it_is_taller_than_the_window() {
    let menu = Id::new("menu");
    let last = after_scrolling(|ui| {
        if !ui.ctx().is_popup_open(menu) {
            ui.ctx_mut().open_popup(menu);
        }

        let button = Rect::new(0.0, 0.0, WINDOW.x, 20.0);
        Popup::below(menu, button)
            .min_width(WINDOW.x)
            .show(ui, |ui| buttons(ui, MANY))
            .unwrap_or_default()
    });

    assert!(is_in_window(last), "the last button is at {last:?}");
}

#[test]
fn the_wheel_beside_a_list_scrolls_the_panel_around_it() {
    let mut chosen = 0;
    let last = after_scrolling(|ui| {
        CentralPanel::default()
            .show(ui, |ui| {
                let options = (0..MANY).map(|number| (number, number.to_string()));
                ui.add(ListBox::new(&mut chosen, options).width(100.0));

                buttons(ui, MANY)
            })
            .inner
    });

    assert!(is_in_window(last), "the last button is at {last:?}");
}

#[test]
fn the_scroll_bar_is_clear_of_the_edge_that_resizes_the_window() {
    // Whoever aims at the window's edge gets the pointer before any widget does.
    const FROM_EDGE: f32 = 15.0;

    let mut ctx = Context::new();
    ctx.style_mut().motion.enabled = false;

    let modifiers = Modifiers::default();
    let top = Vec2::new(WINDOW.x - FROM_EDGE, 25.0);
    let bottom = Vec2::new(top.x, WINDOW.y);
    let mut last = Rect::ZERO;

    for events in [
        vec![InputEvent::PointerMove { position: top }],
        vec![InputEvent::PointerMove { position: top }],
        vec![InputEvent::PointerDown {
            position: top,
            modifiers,
        }],
        vec![InputEvent::PointerMove { position: bottom }],
        vec![],
    ] {
        let shown = frame(&mut ctx, events, |ui| {
            CentralPanel::default()
                .show(ui, |ui| buttons(ui, MANY))
                .inner
        });

        last = shown.unwrap_or_default();
    }

    assert!(is_in_window(last), "the last button is at {last:?}");
}
