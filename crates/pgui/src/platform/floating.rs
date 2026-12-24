//! What small windows need from the system besides being a window: staying in front, staying out of
//! the window switcher, and letting clicks through where they show nothing.

use winit::window::Window;

use crate::platform::screen::ScreenRect;

/// Keeps `window` out of the taskbar and the window switcher. Without `takes_focus`, clicks on it
/// also leave the focus where it is.
pub(crate) fn detach(window: &Window, takes_focus: bool) {
    system::detach(window, takes_focus);
}

/// Puts `window` in front of every other window again, without giving it the focus.
pub(crate) fn raise(window: &Window) {
    system::raise(window);
}

/// Limits `window` to `area` of itself. Clicks anywhere else go to what is behind it.
pub(crate) fn limit_to(window: &Window, area: ScreenRect) {
    system::limit_to(window, area);
}

/// Whether a mouse button is down right now somewhere other than on `window`.
pub(crate) fn is_pressed_elsewhere(window: &Window) -> bool {
    system::is_pressed_elsewhere(window)
}

#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "the windowing library has no way to ask Windows for these"
)]
mod system {
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::Graphics::Gdi::{CreateRectRgn, DeleteObject, SetWindowRgn};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VIRTUAL_KEY, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON,
    };
    use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetCursorPos, GetWindowLongW, HWND_TOPMOST, MA_NOACTIVATE, STYLESTRUCT,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SetWindowLongW, SetWindowPos,
        WINDOW_EX_STYLE, WM_MOUSEACTIVATE, WM_STYLECHANGING, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        WindowFromPoint,
    };
    use winit::window::Window;

    use super::ScreenRect;
    use crate::platform::win32::handle_of;

    /// Tells this change to a window's behaviour from others that may be made to it.
    const SUBCLASS_ID: usize = 1;

    pub(super) fn detach(window: &Window, takes_focus: bool) {
        let Some(window) = handle_of(window) else {
            return;
        };

        let mut style = WS_EX_TOOLWINDOW;
        if !takes_focus {
            style |= WS_EX_NOACTIVATE;
        }

        // SAFETY: The window is alive and belongs to this thread, and the procedure stays valid for
        // as long as the program runs. Setting the style again has it go through the procedure.
        unsafe {
            if !SetWindowSubclass(window, Some(procedure), SUBCLASS_ID, style.0 as usize).as_bool()
            {
                tracing::debug!("a small window could not be kept out of the window switcher");
                return;
            }

            let current = GetWindowLongW(window, GWL_EXSTYLE);
            SetWindowLongW(window, GWL_EXSTYLE, current);
        }
    }

    /// Adds the styles in `added_style` to every change of the window's style, which the windowing
    /// library would otherwise take away again.
    unsafe extern "system" fn procedure(
        window: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _id: usize,
        added_style: usize,
    ) -> LRESULT {
        let added_style = WINDOW_EX_STYLE(added_style as u32);

        if message == WM_STYLECHANGING && wparam.0 as i32 == GWL_EXSTYLE.0 {
            // SAFETY: Windows passes a pointer to the styles with this message, to be changed.
            if let Some(styles) = unsafe { (lparam.0 as *mut STYLESTRUCT).as_mut() } {
                styles.styleNew |= added_style.0;
            }
        }

        if message == WM_MOUSEACTIVATE && added_style.contains(WS_EX_NOACTIVATE) {
            return LRESULT(MA_NOACTIVATE as isize);
        }

        // SAFETY: These are the values that Windows called with.
        unsafe { DefSubclassProc(window, message, wparam, lparam) }
    }

    pub(super) fn raise(window: &Window) {
        let Some(window) = handle_of(window) else {
            return;
        };

        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER;

        // SAFETY: The window is alive. Only its place in the stack changes.
        if let Err(error) = unsafe { SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, flags) } {
            tracing::debug!(%error, "a small window could not be raised");
        }
    }

    pub(super) fn limit_to(window: &Window, area: ScreenRect) {
        let Some(window) = handle_of(window) else {
            return;
        };

        // SAFETY: The window is alive. It owns the region after the call, unless that fails.
        unsafe {
            let region = CreateRectRgn(area.left, area.top, area.right, area.bottom);
            if SetWindowRgn(window, Some(region), false) == 0 {
                let _ = DeleteObject(region.into());
            }
        }
    }

    pub(super) fn is_pressed_elsewhere(window: &Window) -> bool {
        let is_down = |button: VIRTUAL_KEY| {
            // SAFETY: The call takes any key code. A negative answer means that it is down.
            unsafe { GetAsyncKeyState(i32::from(button.0)) < 0 }
        };

        if ![VK_LBUTTON, VK_RBUTTON, VK_MBUTTON]
            .into_iter()
            .any(is_down)
        {
            return false;
        }

        let mut pointer = POINT::default();
        // SAFETY: The calls only fill in the point and look up what is there.
        let pressed = unsafe {
            if GetCursorPos(&raw mut pointer).is_err() {
                return false;
            }

            WindowFromPoint(pointer)
        };

        handle_of(window) != Some(pressed)
    }
}

/// Other systems do all of this from the options that a window is created with.
#[cfg(not(windows))]
mod system {
    use winit::window::Window;

    use super::ScreenRect;

    pub(super) fn detach(_window: &Window, _takes_focus: bool) {}

    pub(super) fn raise(_window: &Window) {}

    pub(super) fn limit_to(_window: &Window, _area: ScreenRect) {}

    pub(super) fn is_pressed_elsewhere(_window: &Window) -> bool {
        false
    }
}
