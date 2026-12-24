//! Whether other windows hide one completely, so that nobody sees what moves in it.

use winit::window::Window;

/// Whether a window in front of `window` hides all of it, such as a game that fills the screen.
///
/// Several windows that only hide it together don't count.
pub(crate) fn is_covered(window: &Window) -> bool {
    system::is_covered(window)
}

#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "the windowing library does not know about windows of other programs"
)]
mod system {
    use std::iter;

    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Dwm::{
        DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DWMWINDOWATTRIBUTE, DwmGetWindowAttribute,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GW_HWNDPREV, GWL_EXSTYLE, GetWindow, GetWindowLongW, IsIconic, IsWindowVisible,
        WINDOW_EX_STYLE, WS_EX_LAYERED, WS_EX_TRANSPARENT,
    };
    use winit::window::Window;

    use crate::platform::screen::ScreenRect;
    use crate::platform::win32::handle_of;

    pub(super) fn is_covered(window: &Window) -> bool {
        /// Windows can change places while they are counted, so the search has to end by itself.
        const MOST_WINDOWS: usize = 1000;

        let Some(window) = handle_of(window) else {
            return false;
        };

        let Some(area) = visible_area(window) else {
            return false;
        };

        iter::successors(Some(window), |window| in_front_of(*window))
            .skip(1)
            .take(MOST_WINDOWS)
            .filter(|other| is_solid(*other))
            .filter_map(visible_area)
            .any(|other| other.covers(area))
    }

    fn in_front_of(window: HWND) -> Option<HWND> {
        // SAFETY: The call takes any handle and fails for a window that is gone.
        unsafe { GetWindow(window, GW_HWNDPREV) }.ok()
    }

    /// Whether nothing behind `window` can be seen through it.
    fn is_solid(window: HWND) -> bool {
        // SAFETY: The calls take any handle and answer with nothing for a window that is gone.
        let (is_shown, style) = unsafe {
            (
                IsWindowVisible(window).as_bool() && !IsIconic(window).as_bool(),
                WINDOW_EX_STYLE(GetWindowLongW(window, GWL_EXSTYLE) as u32),
            )
        };

        // Windows keeps some windows invisible that say they are shown, such as those of apps that
        // sleep and those on other desktops.
        is_shown
            && !style.contains(WS_EX_LAYERED)
            && !style.contains(WS_EX_TRANSPARENT)
            && attribute(window, DWMWA_CLOAKED) == Some(0_u32)
    }

    /// The area that `window` fills on the screen, without the shadow around it.
    fn visible_area(window: HWND) -> Option<ScreenRect> {
        let area: RECT = attribute(window, DWMWA_EXTENDED_FRAME_BOUNDS)?;

        Some(ScreenRect {
            left: area.left,
            top: area.top,
            right: area.right,
            bottom: area.bottom,
        })
    }

    /// Asks the compositor about `window`. `T` has to be the type that `name` is documented with.
    fn attribute<T: Default>(window: HWND, name: DWMWINDOWATTRIBUTE) -> Option<T> {
        let mut value = T::default();

        // SAFETY: The call writes at most the size it is given, which is that of the value.
        unsafe {
            DwmGetWindowAttribute(window, name, (&raw mut value).cast(), size_of::<T>() as u32)
        }
        .ok()?;

        Some(value)
    }
}

/// Other systems don't hand out pictures to draw into while nobody would see them.
#[cfg(not(windows))]
mod system {
    use winit::window::Window;

    pub(super) fn is_covered(_window: &Window) -> bool {
        false
    }
}
