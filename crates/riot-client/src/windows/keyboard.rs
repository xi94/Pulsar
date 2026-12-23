//! Typing for the user.
//!
//! Keys go to whatever window is in front. Only use this right after checking that it is the
//! client, or a password ends up somewhere else.

use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, SendInput, VIRTUAL_KEY, VK_RETURN,
};

/// Types a text. Returns whether Windows let it through.
pub(super) fn type_text(text: &str) -> bool {
    let mut is_typed = true;

    for unit in text.encode_utf16() {
        is_typed &= press(VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE);
    }

    if !is_typed {
        tracing::warn!("Windows blocked the typing");
    }

    is_typed
}

/// Presses Enter. Returns whether Windows let it through.
pub(super) fn press_enter() -> bool {
    let is_pressed = press(VK_RETURN, 0, KEYBD_EVENT_FLAGS(0));

    if !is_pressed {
        tracing::warn!("Windows blocked the Enter key");
    }

    is_pressed
}

fn press(key: VIRTUAL_KEY, scan_code: u16, flags: KEYBD_EVENT_FLAGS) -> bool {
    let event = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                wScan: scan_code,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };

    let events = [event(flags), event(flags | KEYEVENTF_KEYUP)];

    // SAFETY: The events are complete, and the size is that of one of them.
    let sent = unsafe { SendInput(&events, size_of::<INPUT>() as i32) };
    sent as usize == events.len()
}
