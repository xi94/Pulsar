//! Keyboard state that window events do not carry.

/// Whether Caps Lock is on right now. Always `false` where the system gives no way to ask.
#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "the only way Windows tells a key's toggle state"
)]
pub(crate) fn is_caps_lock_on() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CAPITAL};

    /// The lowest bit of a key's state says whether it is toggled on.
    const TOGGLED: i16 = 1;

    // SAFETY: The call takes any key code, touches no memory of ours and cannot fail.
    let state = unsafe { GetKeyState(i32::from(VK_CAPITAL.0)) };

    state & TOGGLED != 0
}

#[cfg(target_os = "macos")]
pub(crate) fn is_caps_lock_on() -> bool {
    use objc2_app_kit::{NSEvent, NSEventModifierFlags};

    NSEvent::modifierFlags_class().contains(NSEventModifierFlags::CapsLock)
}

#[cfg(not(any(windows, target_os = "macos")))]
pub(crate) fn is_caps_lock_on() -> bool {
    false
}
