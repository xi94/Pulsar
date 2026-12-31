//! Checks how dragged tiles look, written against the public API.

use std::time::{Duration, Instant};

use pgui::prelude::*;
use pgui::{RawInput, ShaderKind};

/// The height of the header above the list.
const HEADER: f32 = 200.0;

const CARD: Vec2 = Vec2::new(300.0, 100.0);

/// The middle of the first card, before it is dragged.
const FIRST: Vec2 = Vec2::new(100.0, HEADER + 50.0);

/// The number of frames after which everything has come to rest.
const SETTLED: usize = 60;

/// A window with a list of cards below a header.
struct Window {
    ctx: Context,
    now: Instant,

    /// The cards that were shown in the last frame.
    shown: Vec<u8>,
}

/// The last glass of a frame, which is the card that is drawn above the others.
struct TopGlass {
    area: Rect,
    clip: Rect,
}

impl Window {
    fn new() -> Self {
        let mut window = Self {
            ctx: Context::new(),
            now: Instant::now(),
            shown: vec![],
        };

        window.settle();
        window
    }

    fn frame(&mut self, events: Vec<InputEvent>) {
        self.now += Duration::from_millis(16);
        let input = RawInput {
            screen_size: Vec2::new(CARD.x, 600.0),
            events,
            time: self.now,
            ..RawInput::default()
        };

        self.shown.clear();
        self.ctx.run(input, |ui| {
            let keys: Vec<u8> = (1..=20).collect();
            let mut list = ui.max_rect();
            list.split_top(HEADER);

            TileList::cards(CARD.x, CARD.y).reorderable(true).show(
                &mut ui.child(list, Layout::top_down()),
                &keys,
                |_, tile| self.shown.push(tile.key),
            );
        });
    }

    fn settle(&mut self) {
        for _ in 0..SETTLED {
            self.frame(vec![]);
        }
    }

    fn drag(&mut self, to: Vec2) {
        self.frame(vec![InputEvent::PointerMove { position: FIRST }]);
        self.frame(vec![InputEvent::PointerDown {
            position: FIRST,
            modifiers: Modifiers::default(),
        }]);

        self.frame(vec![InputEvent::PointerMove { position: to }]);
    }

    fn top_glass(&self) -> TopGlass {
        /// Round shapes reach this much further than anyone can see, for the sake of smooth edges.
        const UNSEEN_EDGE: f32 = 0.75;

        let list = self.ctx.draw_list();
        let is_glass = |shader| shader == ShaderKind::BackdropBlur;
        let glass = list
            .commands()
            .iter()
            .rfind(|command| is_glass(command.shader))
            .expect("cards are glass");

        let first = glass.index_offset as usize;
        let points = list.indices()[first..first + glass.index_count as usize]
            .iter()
            .map(|&index| list.vertices()[index as usize].position);

        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        for point in points {
            low = [low[0].min(point[0]), low[1].min(point[1])];
            high = [high[0].max(point[0]), high[1].max(point[1])];
        }

        let reach = Rect::new(low[0], low[1], high[0] - low[0], high[1] - low[1]);
        TopGlass {
            area: reach.inset(UNSEEN_EDGE),
            clip: glass.clip.unwrap_or(self.ctx.screen_rect()),
        }
    }
}

#[test]
fn a_card_dragged_above_the_list_stays_in_sight() {
    let mut window = Window::new();
    window.drag(Vec2::new(FIRST.x, 80.0));
    window.settle();

    let card = window.top_glass();
    assert!(card.area.y < HEADER);
    assert!(card.clip.y <= card.area.y, "cut off at {}", card.clip.y);

    // It is not cut off on its way back down either.
    window.frame(vec![InputEvent::PointerUp {
        position: Vec2::new(FIRST.x, 80.0),
    }]);

    while window.top_glass().area.y < HEADER - 1.0 {
        let card = window.top_glass();
        assert!(
            card.clip.y <= card.area.y,
            "a card at {} cut off at {}",
            card.area.y,
            card.clip.y
        );

        window.frame(vec![]);
    }
}

#[test]
fn a_card_grows_while_it_is_dragged_and_shrinks_again() {
    const TO: Vec2 = Vec2::new(FIRST.x, FIRST.y + 20.0);

    let mut window = Window::new();
    window.drag(TO);
    window.frame(vec![]);
    let growing = window.top_glass().area.w;

    window.settle();
    let dragged = window.top_glass().area.w;

    window.frame(vec![InputEvent::PointerUp { position: TO }]);
    window.frame(vec![]);
    let shrinking = window.top_glass().area.w;

    window.settle();
    let resting = window.top_glass().area.w;

    assert!(
        dragged > resting * 1.025 && dragged < resting * 1.05,
        "{dragged} of {resting}"
    );
    assert!(resting < growing && growing < dragged, "{growing}");
    assert!(resting < shrinking && shrinking < dragged, "{shrinking}");
}

#[test]
fn the_wheel_scrolls_while_a_card_is_dragged() {
    let mut window = Window::new();
    let held = Vec2::new(FIRST.x, FIRST.y + 100.0);
    window.drag(held);
    window.settle();
    assert!(window.shown.contains(&2));

    window.frame(vec![InputEvent::Scroll {
        position: held,
        delta: -6.0,
    }]);

    window.settle();
    assert!(!window.shown.contains(&2));
}
