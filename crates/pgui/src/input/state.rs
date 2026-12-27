//! One frame's worth of input.
//!
//! The runtime queues platform events between frames. [`InputState`] folds them into what widgets
//! ask about: where the pointer is, whether it was pressed or released this frame, how far the
//! wheel turned, and which keys and characters arrived. Events stay available in order for widgets
//! that need them (text fields), and can be *consumed* so a shortcut handled once is not handled
//! again.

use std::time::{Duration, Instant};

use crate::input::{InputEvent, Key, Modifiers};
use crate::{Rect, Vec2};

/// The longest gap between presses that still counts as a double click.
pub(crate) const MULTI_CLICK_TIME: Duration = Duration::from_millis(500);

/// The distance the pointer may move between the presses of a double click.
const MULTI_CLICK_SLOP: f32 = 4.0;

/// The distance the pointer must move with the button held before a press becomes a drag.
pub(crate) const DRAG_THRESHOLD: f32 = 4.0;

/// A primary-button press.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointerPress {
    /// The position of the press.
    pub position: Vec2,

    /// 1 for a click, 2 for a double click, 3 for a triple click.
    pub click_count: u8,

    /// The modifier keys that were held.
    pub modifiers: Modifiers,
}

/// The pointer as of this frame.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PointerState {
    /// The position of the pointer, if it is over the window.
    pub position: Option<Vec2>,

    /// The movement since the last frame.
    pub delta: Vec2,

    /// The first primary press this frame.
    pub press: Option<PointerPress>,

    /// The position at which the primary button was last released this frame.
    pub release: Option<Vec2>,

    /// The position at which the secondary button was clicked this frame.
    pub secondary_click: Option<Vec2>,

    /// Whether the primary button is held at the end of the frame.
    pub is_down: bool,

    /// The position at which the primary button went down, while it is held.
    pub press_origin: Option<Vec2>,
}

impl PointerState {
    /// Whether the pointer has moved far enough with the button held to count as dragging.
    pub fn is_dragging(&self) -> bool {
        match (self.press_origin, self.position) {
            (Some(origin), Some(position)) => {
                self.is_down && origin.distance(position) >= DRAG_THRESHOLD
            }
            _ => false,
        }
    }
}

/// Wheel movement this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WheelInput {
    /// The position of the pointer.
    pub position: Vec2,

    /// Lines scrolled. Positive scrolls up.
    pub lines: f32,
}

/// Everything that happened since the previous frame.
#[derive(Debug, Clone)]
pub struct InputState {
    /// The state of the pointer and its buttons.
    pub pointer: PointerState,

    /// The modifier keys most recently reported.
    pub modifiers: Modifiers,

    /// Whether Caps Lock is on, for a warning beside a password.
    pub is_caps_lock_on: bool,

    /// Seconds since the previous frame, capped so a frame after a long idle does not jump.
    pub delta_seconds: f32,

    /// When this frame started.
    pub time: Instant,

    wheel: Option<WheelInput>,
    events: Vec<InputEvent>,
    consumed: Vec<bool>,
    last_press: Option<(Instant, Vec2, u8)>,
}

impl Default for InputState {
    fn default() -> Self {
        Self {
            pointer: PointerState::default(),
            modifiers: Modifiers::default(),
            is_caps_lock_on: false,
            delta_seconds: 0.0,
            time: Instant::now(),
            wheel: None,
            events: Vec::new(),
            consumed: Vec::new(),
            last_press: None,
        }
    }
}

impl InputState {
    /// Folds `events` into a new frame's state, keeping what carries over (pointer position, held
    /// button, double-click timing).
    pub(crate) fn begin_frame(
        &mut self,
        events: impl IntoIterator<Item = InputEvent>,
        time: Instant,
        delta_seconds: f32,
    ) {
        let previous_position = self.pointer.position;

        self.time = time;
        self.delta_seconds = delta_seconds;
        self.wheel = None;
        self.events.clear();
        self.pointer.press = None;
        self.pointer.release = None;
        self.pointer.secondary_click = None;
        if !self.pointer.is_down {
            self.pointer.press_origin = None;
        }

        for event in events {
            self.apply(&event);
            self.events.push(event);
        }

        self.consumed.clear();
        self.consumed.resize(self.events.len(), false);
        self.pointer.delta = match (previous_position, self.pointer.position) {
            (Some(from), Some(to)) => to - from,
            _ => Vec2::ZERO,
        };
    }

    fn apply(&mut self, event: &InputEvent) {
        match *event {
            InputEvent::PointerMove { position } => self.pointer.position = Some(position),
            InputEvent::PointerLeave => self.pointer.position = None,
            InputEvent::PointerDown {
                position,
                modifiers,
            } => {
                self.pointer.position = Some(position);
                self.pointer.is_down = true;
                self.pointer.press_origin = Some(position);
                self.modifiers = modifiers;

                let click_count = self.click_count(position);
                self.last_press = Some((self.time, position, click_count));
                self.pointer.press.get_or_insert(PointerPress {
                    position,
                    click_count,
                    modifiers,
                });
            }
            InputEvent::PointerUp { position } => {
                self.pointer.position = Some(position);
                self.pointer.is_down = false;
                self.pointer.release = Some(position);
            }
            InputEvent::RightClick { position } => {
                self.pointer.position = Some(position);
                self.pointer.secondary_click = Some(position);
            }
            InputEvent::Scroll { position, delta } => {
                let lines = self.wheel.map_or(0.0, |wheel| wheel.lines) + delta;
                self.wheel = Some(WheelInput { position, lines });
            }
            InputEvent::KeyDown { modifiers, .. } => self.modifiers = modifiers,
            InputEvent::Character(_)
            | InputEvent::CompositionStart
            | InputEvent::Composition { .. }
            | InputEvent::Committed(_)
            | InputEvent::MenuItem(_) => {}
        }
    }

    fn click_count(&self, position: Vec2) -> u8 {
        match self.last_press {
            Some((at, last, count))
                if self.time.duration_since(at) <= MULTI_CLICK_TIME
                    && last.distance(position) <= MULTI_CLICK_SLOP =>
            {
                (count % 3) + 1
            }
            _ => 1,
        }
    }

    /// Every event this frame that has not been consumed, in order.
    pub fn events(&self) -> impl Iterator<Item = &InputEvent> {
        self.events
            .iter()
            .zip(&self.consumed)
            .filter(|(_, consumed)| !**consumed)
            .map(|(event, _)| event)
    }

    /// Whether `key` was pressed this frame, with any modifiers.
    pub fn key_pressed(&self, key: Key) -> bool {
        self.events().any(
            |event| matches!(*event, InputEvent::KeyDown { key: pressed, .. } if pressed == key),
        )
    }

    /// Consumes a press of `key` with exactly the `shortcut` modifier (Cmd on macOS, Ctrl
    /// elsewhere) held, if there was one. Returns whether it happened.
    pub fn consume_shortcut(&mut self, key: Key) -> bool {
        self.consume_press(key, |modifiers| modifiers.shortcut && !modifiers.alt)
    }

    /// Consumes a press of `key` without the shortcut modifier, if there was one.
    pub fn consume_key(&mut self, key: Key) -> bool {
        self.consume_press(key, |modifiers| !modifiers.shortcut)
    }

    fn consume_press(&mut self, wanted: Key, suits: impl Fn(Modifiers) -> bool) -> bool {
        self.consume_where(|event| match *event {
            InputEvent::KeyDown { key, modifiers } => key == wanted && suits(modifiers),
            _ => false,
        })
    }

    /// Consumes the first unconsumed event `matches` accepts. Returns whether there was one.
    pub fn consume_where(&mut self, mut matches: impl FnMut(&InputEvent) -> bool) -> bool {
        for (event, consumed) in self.events.iter().zip(self.consumed.iter_mut()) {
            if !*consumed && matches(event) {
                *consumed = true;
                return true;
            }
        }

        false
    }

    /// Takes the keys and characters the focused text field handles. Keys a single line has no use
    /// for stay, so Enter can save a dialog and the arrows can move through search results.
    pub(crate) fn take_text_events(&mut self) -> Vec<InputEvent> {
        let mut taken = Vec::new();

        for (event, consumed) in self.events.iter().zip(self.consumed.iter_mut()) {
            let is_for_text = match event {
                InputEvent::Character(_)
                | InputEvent::Composition { .. }
                | InputEvent::Committed(_) => true,
                InputEvent::KeyDown { key, .. } => !matches!(
                    key,
                    Key::Enter
                        | Key::Escape
                        | Key::Tab
                        | Key::Up
                        | Key::Down
                        | Key::PageUp
                        | Key::PageDown
                ),
                _ => false,
            };

            if is_for_text && !*consumed {
                *consumed = true;
                taken.push(event.clone());
            }
        }

        taken
    }

    /// Wheel movement this frame that nothing has consumed yet.
    pub fn wheel(&self) -> Option<WheelInput> {
        self.wheel
    }

    /// Takes this frame's wheel movement if the pointer was inside `area`, so outer scroll areas do
    /// not scroll too.
    pub fn take_wheel_in(&mut self, area: Rect) -> Option<f32> {
        let wheel = self.wheel.filter(|wheel| area.contains(wheel.position))?;
        self.wheel = None;
        Some(wheel.lines)
    }
}

/// The way a shortcut with `key` is written on this system, such as "Ctrl+C" or "Cmd+C".
///
/// ```
/// let label = pgui::shortcut_label("C");
/// assert!(label.ends_with("+C"));
/// ```
pub fn shortcut_label(key: &str) -> String {
    const MODIFIER: &str = if cfg!(target_os = "macos") {
        "Cmd"
    } else {
        "Ctrl"
    };

    format!("{MODIFIER}+{key}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(position: Vec2) -> InputEvent {
        InputEvent::PointerDown {
            position,
            modifiers: Modifiers::default(),
        }
    }

    #[test]
    fn a_click_within_one_frame_reports_press_and_release() {
        let mut input = InputState::default();
        let point = Vec2::new(10.0, 10.0);
        input.begin_frame(
            [press(point), InputEvent::PointerUp { position: point }],
            Instant::now(),
            0.016,
        );

        assert_eq!(input.pointer.press.map(|press| press.position), Some(point));
        assert_eq!(input.pointer.release, Some(point));
        assert!(!input.pointer.is_down);
    }

    #[test]
    fn quick_presses_count_as_double_clicks() {
        let mut input = InputState::default();
        let point = Vec2::new(5.0, 5.0);
        let now = Instant::now();

        input.begin_frame(
            [press(point), InputEvent::PointerUp { position: point }],
            now,
            0.016,
        );

        input.begin_frame([press(point)], now + Duration::from_millis(120), 0.016);

        assert_eq!(input.pointer.press.map(|press| press.click_count), Some(2));
    }

    #[test]
    fn consumed_shortcuts_are_seen_once() {
        let mut input = InputState::default();
        let modifiers = Modifiers {
            shortcut: true,
            ..Modifiers::default()
        };

        input.begin_frame(
            [InputEvent::KeyDown {
                key: Key::Letter('f'),
                modifiers,
            }],
            Instant::now(),
            0.016,
        );

        assert!(input.consume_shortcut(Key::Letter('f')));
        assert!(!input.consume_shortcut(Key::Letter('f')));
    }
}
