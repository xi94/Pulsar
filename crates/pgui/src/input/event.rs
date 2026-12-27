//! Platform-neutral input events.
//!
//! The platform layer translates native events into these types, so widgets never see a
//! platform-specific key code or event struct.

use std::ops::Range;

use crate::geometry::Vec2;

/// A keyboard key the toolkit reacts to.
///
/// Only keys with a meaning in the interface are listed. Everything else arrives as
/// [`InputEvent::Character`] if it types text, or not at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[expect(missing_docs, reason = "most keys are called what is printed on them")]
pub enum Key {
    Backspace,
    Tab,
    Enter,
    Escape,
    Space,

    /// The Delete key, which deletes what comes after the caret.
    ForwardDelete,

    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    Comma,
    F1,
    F2,

    /// A letter key, always stored lowercase (`'a'..='z'`).
    Letter(char),
}

impl Key {
    /// The key for a letter, or `None` if `letter` is not an ASCII letter.
    pub fn letter(letter: char) -> Option<Self> {
        letter
            .is_ascii_alphabetic()
            .then(|| Self::Letter(letter.to_ascii_lowercase()))
    }
}

/// The modifier keys held during an event, already mapped to their meaning on the current platform.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Modifiers {
    /// Whether Shift is held.
    pub shift: bool,

    /// The shortcut modifier: Ctrl on Windows and Linux, Command on macOS.
    pub shortcut: bool,

    /// The modifier that moves the caret a word at a time: Ctrl on Windows and Linux, Option on
    /// macOS.
    pub word_step: bool,

    /// The physical Ctrl key on every platform.
    pub control: bool,

    /// Alt on Windows and Linux, Option on macOS.
    pub alt: bool,
}

/// One input event, in logical pixels relative to the window's top-left corner.
#[derive(Debug, Clone, PartialEq)]
pub enum InputEvent {
    /// The primary button went down.
    PointerDown {
        /// The position of the pointer.
        position: Vec2,

        /// The modifier keys that were held.
        modifiers: Modifiers,
    },

    /// The primary button was let go.
    PointerUp {
        /// The position of the pointer.
        position: Vec2,
    },

    /// The pointer moved over the window.
    PointerMove {
        /// The new position.
        position: Vec2,
    },

    /// The pointer left the window.
    PointerLeave,

    /// The secondary button was clicked.
    RightClick {
        /// The position of the pointer.
        position: Vec2,
    },

    /// The wheel or trackpad scrolled.
    Scroll {
        /// The position of the pointer.
        position: Vec2,

        /// Distance in lines. Positive scrolls the content up, revealing what is above.
        delta: f32,
    },

    /// A key went down or auto-repeated.
    KeyDown {
        /// Which key.
        key: Key,

        /// The modifier keys that were held.
        modifiers: Modifiers,
    },

    /// Text was typed. Arrives after the matching [`InputEvent::KeyDown`].
    Character(char),

    /// An input method, such as the ones for Chinese, Japanese and Korean, starts to put text
    /// together.
    CompositionStart,

    /// The text that an input method has put together so far. It is not final: the next one of
    /// these events replaces it, and an empty one takes it away.
    Composition {
        /// All of the text.
        text: String,

        /// The bytes of `text` that are being converted. The caret belongs at the end of them, and
        /// most of the time they are empty.
        clause: Range<usize>,
    },

    /// An input method is done with some text, which takes the place of the composition.
    Committed(String),

    /// An item in the native application menu (macOS menu bar) was chosen.
    MenuItem(u32),
}

impl InputEvent {
    /// The pointer position the event carries, if any.
    pub fn position(&self) -> Option<Vec2> {
        match *self {
            Self::PointerDown { position, .. }
            | Self::PointerUp { position }
            | Self::PointerMove { position }
            | Self::RightClick { position }
            | Self::Scroll { position, .. } => Some(position),
            Self::PointerLeave
            | Self::KeyDown { .. }
            | Self::Character(_)
            | Self::CompositionStart
            | Self::Composition { .. }
            | Self::Committed(_)
            | Self::MenuItem(_) => None,
        }
    }
}

/// The mouse cursor a widget wants while the pointer is over it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum CursorKind {
    /// The usual arrow.
    #[default]
    Arrow,

    /// A pointing hand, over something clickable.
    Hand,

    /// A text caret, over editable text.
    IBeam,

    /// A closed hand, while dragging something.
    Grabbing,

    /// A four-way arrow, over something that can be moved.
    Move,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letter_keys_are_case_insensitive() {
        assert_eq!(Key::letter('A'), Some(Key::Letter('a')));
        assert_eq!(Key::letter('1'), None);
    }

    #[test]
    fn position_is_reported_for_pointer_events_only() {
        let point = Vec2::new(4.0, 5.0);

        assert_eq!(
            InputEvent::PointerMove { position: point }.position(),
            Some(point)
        );

        assert_eq!(InputEvent::Character('x').position(), None);
    }
}
