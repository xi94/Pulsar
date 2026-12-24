//! Frames while the user drags or resizes a window.
//!
//! Windows keeps the event loop to itself from the moment a drag begins until the button is let go.
//! Timers still arrive in that time, so one of them asks for the frames that the event loop cannot.

/// Keeps `window` drawing while the user moves or resizes it.
#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "the start and the end of a drag only reach the window's procedure"
)]
pub(crate) fn keep_coming(window: &winit::window::Window) {
    use windows::Win32::UI::Shell::SetWindowSubclass;

    let Some(window) = super::win32::handle_of(window) else {
        return;
    };

    // SAFETY: The window is alive and belongs to this thread, and the procedure stays valid for as
    // long as the program runs.
    let is_set = unsafe { SetWindowSubclass(window, Some(system::procedure), system::ID, 0) };
    if !is_set.as_bool() {
        tracing::debug!("animations will pause while the window is dragged");
    }
}

/// Other systems leave the event loop running.
#[cfg(not(windows))]
pub(crate) fn keep_coming(_window: &winit::window::Window) {}

#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "Windows calls the procedure and takes the timer"
)]
mod system {
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::Graphics::Gdi::{RDW_INTERNALPAINT, RDW_UPDATENOW, RedrawWindow};
    use windows::Win32::UI::Shell::DefSubclassProc;
    use windows::Win32::UI::WindowsAndMessaging::{
        KillTimer, SetTimer, USER_TIMER_MINIMUM, WM_ENTERSIZEMOVE, WM_EXITSIZEMOVE, WM_TIMER,
    };

    /// Tells this change to a window's behaviour from others that may be made to it.
    pub(super) const ID: usize = 2;

    /// Far from the small numbers that the windowing library may use for its own timers.
    const TIMER: usize = 0x5047;

    pub(super) unsafe extern "system" fn procedure(
        window: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _id: usize,
        _data: usize,
    ) -> LRESULT {
        // SAFETY: The window is alive while it gets messages, and the last call passes on the
        // values that Windows called with.
        unsafe {
            match message {
                WM_ENTERSIZEMOVE => {
                    SetTimer(Some(window), TIMER, USER_TIMER_MINIMUM, None);
                }
                WM_EXITSIZEMOVE => {
                    let _ = KillTimer(Some(window), TIMER);
                }
                WM_TIMER if wparam.0 == TIMER => {
                    // A frame that waits for its turn may not get it before the drag is over.
                    let at_once = RDW_INTERNALPAINT | RDW_UPDATENOW;
                    let _ = RedrawWindow(Some(window), None, None, at_once);
                    return LRESULT(0);
                }
                _ => {}
            }

            DefSubclassProc(window, message, wparam, lparam)
        }
    }
}
