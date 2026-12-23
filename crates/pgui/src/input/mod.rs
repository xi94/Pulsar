//! Keyboard and pointer input: the events the platform delivers, and what widgets see of them.

pub(crate) mod event;
pub(crate) mod state;

pub use event::{CursorKind, InputEvent, Key, Modifiers};
pub use state::{InputState, PointerPress, PointerState, WheelInput, shortcut_label};
