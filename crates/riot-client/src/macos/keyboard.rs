//! Typing into a program. Every key goes to one process, whatever is in front.

#![expect(unsafe_code, reason = "the text of a key is set through a C function")]

use objc2_core_graphics::{CGEvent, CGKeyCode};

const RETURN_KEY: CGKeyCode = 0x24;

/// The key that events with a text of their own are sent as.
const ANY_KEY: CGKeyCode = 0;

pub(super) fn press_return(process: libc::pid_t) {
    send_key(process, RETURN_KEY, &[]);
}

pub(super) fn type_text(process: libc::pid_t, text: &str) {
    for character in text.chars() {
        send_key(process, ANY_KEY, character.encode_utf16(&mut [0; 2]));
    }
}

/// Presses and releases a key, which types `text` if there is any.
fn send_key(process: libc::pid_t, key: CGKeyCode, text: &[u16]) {
    for is_down in [true, false] {
        let event = CGEvent::new_keyboard_event(None, key, is_down);

        if !text.is_empty() {
            // SAFETY: The text is as long as it says, and it is copied before the call returns.
            unsafe {
                CGEvent::keyboard_set_unicode_string(
                    event.as_deref(),
                    text.len() as _,
                    text.as_ptr(),
                );
            }
        }

        CGEvent::post_to_pid(process, event.as_deref());
    }
}
