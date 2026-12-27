//! Translation from native window events to toolkit input events.

use winit::event::{ElementState, Ime, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::keyboard::{Key as NativeKey, ModifiersState, NamedKey};

use crate::Vec2;
use crate::input::{InputEvent, Key, Modifiers};
use crate::platform::window::Window;

/// Trackpads report scrolling in pixels. This many logical pixels count as one wheel notch.
const PIXELS_PER_SCROLL_LINE: f64 = 48.0;

/// Per-window state needed to translate events: native button events carry no position, and key
/// events carry no modifiers.
#[derive(Debug, Clone)]
pub(crate) struct InputTranslator {
    scale_factor: f64,
    pointer: Option<Vec2>,
    modifiers: ModifiersState,
}

impl InputTranslator {
    pub(crate) fn new(scale_factor: f32) -> Self {
        Self {
            scale_factor: f64::from(scale_factor),
            pointer: None,
            modifiers: ModifiersState::empty(),
        }
    }

    pub(crate) fn set_scale_factor(&mut self, scale_factor: f64) {
        self.scale_factor = scale_factor;
    }

    /// Forgets held modifiers, whose release is never seen while another window has focus.
    pub(crate) fn forget_modifiers(&mut self) {
        self.modifiers = ModifiersState::empty();
    }

    /// Calls `emit` for every input event `event` produces, in order.
    pub(crate) fn translate(&mut self, event: &WindowEvent, mut emit: impl FnMut(InputEvent)) {
        match event {
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            WindowEvent::CursorMoved { position, .. } => {
                let position = Window::to_logical(*position, self.scale_factor);
                self.pointer = Some(position);
                emit(InputEvent::PointerMove { position });
            }
            WindowEvent::CursorLeft { .. } => {
                self.pointer = None;
                emit(InputEvent::PointerLeave);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if let Some(input) = self.pointer_button(*state, *button) {
                    emit(input);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let lines = match *delta {
                    MouseScrollDelta::LineDelta(_, lines) => lines,
                    MouseScrollDelta::PixelDelta(pixels) => {
                        (pixels.y / self.scale_factor / PIXELS_PER_SCROLL_LINE) as f32
                    }
                };

                if let Some(position) = self.pointer
                    && lines != 0.0
                {
                    emit(InputEvent::Scroll {
                        position,
                        delta: lines,
                    });
                }
            }

            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } => self.keyboard(event, &mut emit),
            WindowEvent::Ime(event) => emit(input_method(event)),
            _ => {}
        }
    }

    fn pointer_button(&self, state: ElementState, button: MouseButton) -> Option<InputEvent> {
        let position = self.pointer?;

        match (button, state) {
            (MouseButton::Left, ElementState::Pressed) => Some(InputEvent::PointerDown {
                position,
                modifiers: self.modifiers(),
            }),
            (MouseButton::Left, ElementState::Released) => Some(InputEvent::PointerUp { position }),
            (MouseButton::Right, ElementState::Pressed) => {
                Some(InputEvent::RightClick { position })
            }
            _ => None,
        }
    }

    fn keyboard(&self, event: &KeyEvent, emit: &mut impl FnMut(InputEvent)) {
        if event.state != ElementState::Pressed {
            return;
        }

        let modifiers = self.modifiers();
        if let Some(key) = map_key(&event.logical_key) {
            emit(InputEvent::KeyDown { key, modifiers });
        }

        if is_typing(self.modifiers)
            && let Some(text) = &event.text
        {
            for character in text.chars().filter(|character| !character.is_control()) {
                emit(InputEvent::Character(character));
            }
        }
    }

    fn modifiers(&self) -> Modifiers {
        map_modifiers(self.modifiers)
    }
}

/// Translates what an input method reports, which comes instead of key presses while it is at work.
fn input_method(event: &Ime) -> InputEvent {
    match event {
        Ime::Enabled => InputEvent::CompositionStart,
        Ime::Preedit(text, clause) => {
            let (start, end) = clause.unwrap_or((text.len(), text.len()));

            InputEvent::Composition {
                text: text.clone(),
                clause: start..end,
            }
        }
        Ime::Commit(text) => InputEvent::Committed(text.clone()),
        Ime::Disabled => InputEvent::Composition {
            text: String::new(),
            clause: 0..0,
        },
    }
}

/// Maps physical modifier keys to their meaning on this platform.
fn map_modifiers(state: ModifiersState) -> Modifiers {
    let (shortcut, word_step) = if cfg!(target_os = "macos") {
        (state.super_key(), state.alt_key())
    } else {
        (state.control_key(), state.control_key())
    };

    Modifiers {
        shift: state.shift_key(),
        shortcut,
        word_step,
        control: state.control_key(),
        alt: state.alt_key(),
    }
}

/// Whether a key press with these modifiers types text, rather than being a shortcut.
///
/// Ctrl+Alt is AltGr on Windows keyboards, which types characters such as `@` on many layouts.
fn is_typing(state: ModifiersState) -> bool {
    if cfg!(target_os = "macos") {
        !state.super_key() && !state.control_key()
    } else {
        !state.control_key() || state.alt_key()
    }
}

fn map_key(key: &NativeKey) -> Option<Key> {
    match key {
        NativeKey::Named(named) => map_named_key(*named),
        NativeKey::Character(text) => {
            let mut characters = text.chars();
            let character = characters.next()?;
            if characters.next().is_some() {
                return None;
            }

            match character {
                ',' => Some(Key::Comma),
                ' ' => Some(Key::Space),
                letter => Key::letter(letter),
            }
        }
        _ => None,
    }
}

fn map_named_key(key: NamedKey) -> Option<Key> {
    let key = match key {
        NamedKey::Backspace => Key::Backspace,
        NamedKey::Tab => Key::Tab,
        NamedKey::Enter => Key::Enter,
        NamedKey::Escape => Key::Escape,
        NamedKey::Space => Key::Space,
        NamedKey::Delete => Key::ForwardDelete,
        NamedKey::ArrowLeft => Key::Left,
        NamedKey::ArrowRight => Key::Right,
        NamedKey::ArrowUp => Key::Up,
        NamedKey::ArrowDown => Key::Down,
        NamedKey::Home => Key::Home,
        NamedKey::End => Key::End,
        NamedKey::PageUp => Key::PageUp,
        NamedKey::PageDown => Key::PageDown,
        NamedKey::F1 => Key::F1,
        NamedKey::F2 => Key::F2,
        _ => return None,
    };

    Some(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_are_lowercased() {
        assert_eq!(
            map_key(&NativeKey::Character("A".into())),
            Some(Key::Letter('a'))
        );

        assert_eq!(map_key(&NativeKey::Character(",".into())), Some(Key::Comma));
        assert_eq!(map_key(&NativeKey::Character("1".into())), None);
    }

    #[test]
    fn named_keys_map() {
        assert_eq!(
            map_key(&NativeKey::Named(NamedKey::Delete)),
            Some(Key::ForwardDelete)
        );

        assert_eq!(map_key(&NativeKey::Named(NamedKey::F12)), None);
    }

    #[test]
    fn input_methods_report_their_steps() {
        let mut translator = InputTranslator::new(1.0);
        let mut inputs = Vec::new();

        for ime in [
            Ime::Enabled,
            Ime::Preedit("한".into(), Some((0, 3))),
            Ime::Preedit("한그".into(), None),
            Ime::Preedit(String::new(), None),
            Ime::Commit("한글".into()),
            Ime::Disabled,
        ] {
            translator.translate(&WindowEvent::Ime(ime), |input| inputs.push(input));
        }

        let composed = |text: &str, clause| InputEvent::Composition {
            text: text.into(),
            clause,
        };

        assert_eq!(
            inputs,
            [
                InputEvent::CompositionStart,
                composed("한", 0..3),
                composed("한그", 6..6),
                composed("", 0..0),
                InputEvent::Committed("한글".into()),
                composed("", 0..0),
            ]
        );
    }

    #[test]
    fn altgr_still_types() {
        assert!(is_typing(ModifiersState::empty()));
        if !cfg!(target_os = "macos") {
            assert!(!is_typing(ModifiersState::CONTROL));
            assert!(is_typing(ModifiersState::CONTROL | ModifiersState::ALT));
        }
    }
}
