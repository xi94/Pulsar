//! Making windows of the client invisible without stopping what happens in them.
//!
//! A client that is minimized or closed to the tray stops drawing, and then never shows its form.
//! So its windows stay open, but fully see-through, and let every click through.

use std::panic;
use std::sync::atomic::{AtomicIsize, AtomicPtr, Ordering};
use std::sync::{Once, OnceLock};

use windows::Win32::Foundation::{COLORREF, HWND, POINT};
use windows::Win32::Graphics::Gdi::{RDW_ALLCHILDREN, RDW_FRAME, RDW_INVALIDATE, RedrawWindow};
use windows::Win32::System::Diagnostics::Debug::{
    EXCEPTION_POINTERS, LPTOP_LEVEL_EXCEPTION_FILTER, SetUnhandledExceptionFilter,
};
use windows::Win32::UI::Shell::ITaskbarList;
use windows::Win32::UI::WindowsAndMessaging::{
    FLASHW_TIMERNOFG, FLASHW_TRAY, FLASHWINFO, FlashWindowEx, GWL_EXSTYLE,
    GetLayeredWindowAttributes, GetWindowLongPtrW, HWND_NOTOPMOST, HWND_TOPMOST, LWA_ALPHA,
    SET_WINDOW_POS_FLAGS, SW_HIDE, SW_SHOWMINNOACTIVE, SW_SHOWNA, SW_SHOWNOACTIVATE,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER,
    SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPlacement, SetWindowPos, ShowWindow,
    WPF_SETMINPOSITION, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT,
};

use super::window::{self, Window};

const LAYERED: isize = WS_EX_LAYERED.0 as isize;
const TRANSPARENT: isize = WS_EX_TRANSPARENT.0 as isize;
const TOPMOST: isize = WS_EX_TOPMOST.0 as isize;

/// The extended styles of an invisible window. It can be see-through, lets clicks through, never
/// comes to the front by itself and has no button in the taskbar.
const INVISIBLE: isize =
    LAYERED | TRANSPARENT | WS_EX_NOACTIVATE.0 as isize | WS_EX_TOOLWINDOW.0 as isize;

const OPAQUE: u8 = 255;

/// Changes a window without moving, resizing or activating it.
const IN_PLACE: SET_WINDOW_POS_FLAGS =
    SET_WINDOW_POS_FLAGS(SWP_NOMOVE.0 | SWP_NOSIZE.0 | SWP_NOACTIVATE.0 | SWP_NOOWNERZORDER.0);

/// The position Windows gives to minimized windows.
const OFF_SCREEN: POINT = POINT {
    x: -32_000,
    y: -32_000,
};

/// A window that was made invisible.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct InvisibleWindow {
    pub(super) window: Window,

    /// The extended style that it had before.
    original_style: isize,
}

/// The way to show a window again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Restore {
    /// As it was, for windows that the user never looks for.
    AsItWas,

    Minimized,

    /// Open, but behind what the user is doing, with a flashing button in the taskbar.
    Shown,
}

impl InvisibleWindow {
    /// Makes a window invisible. It comes back by itself if this program crashes.
    pub(super) fn hide(window: Window, taskbar: Option<&ITaskbarList>) -> Self {
        let hidden = Self {
            window,
            original_style: style_of(window),
        };

        after_crash::remember(hidden);

        set_style(window, hidden.original_style | INVISIBLE);
        set_alpha(window, 0);
        apply_style(window);
        set_topmost(window, true);

        if let Some(taskbar) = taskbar {
            // SAFETY: A plain call into an object that lives long enough.
            let _ = unsafe { taskbar.DeleteTab(window.handle()) };
        }

        hidden
    }

    /// Shows the window again, without taking the keyboard from the user.
    pub(super) fn restore(self, how: Restore, taskbar: Option<&ITaskbarList>) {
        let window = self.window;
        if !window.exists() {
            return;
        }

        let is_visible = window.is_visible();
        let is_minimized = window.is_minimized();
        let add_to_taskbar = || {
            if let Some(taskbar) = taskbar {
                // SAFETY: A plain call into an object that lives long enough.
                let _ = unsafe { taskbar.AddTab(window.handle()) };
            }
        };

        // It stays see-through until everything else is done, so that nothing flickers.
        set_topmost(window, false);
        let topmost = style_of(window) & TOPMOST;
        set_style(
            window,
            ((self.original_style | LAYERED) & !TOPMOST) | topmost,
        );

        if is_visible && how != Restore::AsItWas {
            add_to_taskbar();
        }

        match how {
            Restore::Minimized if is_visible => minimize(window),
            Restore::AsItWas if is_visible && is_minimized => minimize(window),
            Restore::Shown if !is_visible => {
                show(window, SW_SHOWNA);
                add_to_taskbar();
            }
            Restore::Shown if is_minimized => show(window, SW_SHOWNOACTIVATE),
            _ => {}
        }

        set_alpha(window, OPAQUE);
        if self.original_style & LAYERED == 0 {
            set_style(window, style_of(window) & !LAYERED);
        }

        apply_style(window);
        redraw(window);

        if how == Restore::Shown {
            flash(window);
        }
    }

    /// Shows the window again with nothing but plain calls. Hiding and showing it once is what
    /// brings its button in the taskbar back.
    fn restore_plainly(self) {
        let window = self.window;
        if !window.exists() {
            return;
        }

        let is_visible = window.is_visible();
        set_topmost(window, false);
        set_alpha(window, OPAQUE);
        set_style(window, self.original_style);
        apply_style(window);

        if is_visible {
            show(window, SW_HIDE);
            show(window, SW_SHOWNA);

            if window.is_minimized() {
                minimize(window);
            }
        }
    }
}

/// Shows the client's windows that an earlier run of this program left invisible.
pub(super) fn show_forgotten_windows() {
    for window in window::of_client() {
        let style = style_of(window);
        let is_see_through = style & (LAYERED | TRANSPARENT) == LAYERED | TRANSPARENT;
        if !is_see_through || alpha_of(window) != Some(0) {
            continue;
        }

        tracing::info!(
            ?window,
            "showing a window that an earlier run left invisible"
        );

        InvisibleWindow {
            window,
            original_style: style & !INVISIBLE,
        }
        .restore_plainly();
    }
}

/// Restores a window that was minimized, so that its page goes on. It takes no focus.
pub(super) fn wake_up(window: Window) {
    show(window, SW_SHOWNOACTIVATE);
}

pub(super) use after_crash::forget_all as forget_for_crash;
pub(super) use after_crash::prepare as prepare_for_crash;
#[cfg(test)]
pub(super) use after_crash::show_all as show_after_crash;

/// Showing invisible windows when this program ends in a way that nobody planned.
mod after_crash {
    use super::{
        AtomicIsize, AtomicPtr, EXCEPTION_POINTERS, HWND, InvisibleWindow,
        LPTOP_LEVEL_EXCEPTION_FILTER, Once, OnceLock, Ordering, SetUnhandledExceptionFilter,
        Window, panic,
    };

    /// More windows than the client ever has.
    const MAX_WINDOWS: usize = 8;

    /// A crashed program can neither lock nor allocate, so the windows are kept in plain atomics.
    static WINDOWS: [Slot; MAX_WINDOWS] = [const { Slot::empty() }; MAX_WINDOWS];

    struct Slot {
        /// The window's handle, or null while the slot is free.
        window: AtomicPtr<core::ffi::c_void>,
        original_style: AtomicIsize,
    }

    impl Slot {
        const fn empty() -> Self {
            Self {
                window: AtomicPtr::new(std::ptr::null_mut()),
                original_style: AtomicIsize::new(0),
            }
        }
    }

    pub(super) fn remember(hidden: InvisibleWindow) {
        let free = WINDOWS
            .iter()
            .find(|slot| slot.window.load(Ordering::Acquire).is_null());

        // The style goes first, since a slot counts as soon as it has a window.
        if let Some(slot) = free {
            slot.original_style
                .store(hidden.original_style, Ordering::Release);

            slot.window
                .store(hidden.window.handle().0, Ordering::Release);
        }
    }

    pub(in super::super) fn forget_all() {
        for slot in &WINDOWS {
            slot.window.store(std::ptr::null_mut(), Ordering::Release);
        }
    }

    /// Has the windows shown again after a panic that ends the program, and after a crash.
    pub(in super::super) fn prepare() {
        static PREPARED: Once = Once::new();

        PREPARED.call_once(|| {
            // Where panics unwind, the login ends normally and shows the client itself.
            if cfg!(panic = "abort") {
                let previous = panic::take_hook();
                panic::set_hook(Box::new(move |panic| {
                    show_all();
                    previous(panic);
                }));
            }

            // SAFETY: The handler only uses what a crashed program can still use.
            let previous = unsafe { SetUnhandledExceptionFilter(Some(on_crash)) };
            let _ = PREVIOUS_HANDLER.set(previous);
        });
    }

    static PREVIOUS_HANDLER: OnceLock<LPTOP_LEVEL_EXCEPTION_FILTER> = OnceLock::new();

    unsafe extern "system" fn on_crash(exception: *const EXCEPTION_POINTERS) -> i32 {
        /// Leaves the crash to Windows.
        const CONTINUE_SEARCH: i32 = 0;

        show_all();

        match PREVIOUS_HANDLER.get().copied().flatten() {
            // SAFETY: This gets exactly what Windows would have given it.
            Some(previous) => unsafe { previous(exception) },
            None => CONTINUE_SEARCH,
        }
    }

    pub(in super::super) fn show_all() {
        for slot in &WINDOWS {
            let handle = slot.window.swap(std::ptr::null_mut(), Ordering::AcqRel);

            if let Some(window) = Window::from_handle(HWND(handle)) {
                InvisibleWindow {
                    window,
                    original_style: slot.original_style.load(Ordering::Acquire),
                }
                .restore_plainly();
            }
        }
    }
}

// ---- One change to a window at a time -----------------------------------------------------------
//
// SAFETY of everything below: the calls only take the handle of a window, which may be gone, and
// values or structs that are complete. They fail for a window that is gone, which is fine, since
// there is nothing left to change then.

pub(super) fn style_of(window: Window) -> isize {
    // SAFETY: See above.
    unsafe { GetWindowLongPtrW(window.handle(), GWL_EXSTYLE) }
}

fn set_style(window: Window, style: isize) {
    // SAFETY: See above.
    unsafe { SetWindowLongPtrW(window.handle(), GWL_EXSTYLE, style) };
}

/// Makes Windows look at a changed style.
fn apply_style(window: Window) {
    let flags = IN_PLACE | SWP_NOZORDER | SWP_FRAMECHANGED;
    // SAFETY: See above.
    let _ = unsafe { SetWindowPos(window.handle(), None, 0, 0, 0, 0, flags) };
}

fn set_topmost(window: Window, is_topmost: bool) {
    let place = if is_topmost {
        HWND_TOPMOST
    } else {
        HWND_NOTOPMOST
    };

    // SAFETY: See above.
    let _ = unsafe { SetWindowPos(window.handle(), Some(place), 0, 0, 0, 0, IN_PLACE) };
}

fn set_alpha(window: Window, alpha: u8) {
    // SAFETY: See above.
    let _ = unsafe { SetLayeredWindowAttributes(window.handle(), COLORREF(0), alpha, LWA_ALPHA) };
}

/// The opacity of the whole window, if it was ever set.
pub(super) fn alpha_of(window: Window) -> Option<u8> {
    let mut alpha = OPAQUE;
    let mut set = LWA_ALPHA;

    // SAFETY: See above. Both values are written before the call returns.
    unsafe {
        GetLayeredWindowAttributes(
            window.handle(),
            None,
            Some(&raw mut alpha),
            Some(&raw mut set),
        )
    }
    .ok()?;

    set.contains(LWA_ALPHA).then_some(alpha)
}

fn show(window: Window, how: windows::Win32::UI::WindowsAndMessaging::SHOW_WINDOW_CMD) {
    // SAFETY: See above.
    let _ = unsafe { ShowWindow(window.handle(), how) };
}

/// Minimizes the window without the animation that would give it away.
fn minimize(window: Window) {
    let Some(mut placement) = window.placement() else {
        return;
    };

    placement.flags |= WPF_SETMINPOSITION;
    placement.ptMinPosition = OFF_SCREEN;
    placement.showCmd = SW_SHOWMINNOACTIVE.0 as u32;

    // SAFETY: See above.
    let _ = unsafe { SetWindowPlacement(window.handle(), &raw const placement) };
}

fn redraw(window: Window) {
    let everything = RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_FRAME;
    // SAFETY: See above.
    let _ = unsafe { RedrawWindow(Some(window.handle()), None, None, everything) };
}

/// Has the window's button in the taskbar flash until the user looks at it.
fn flash(window: Window) {
    let flash = FLASHWINFO {
        cbSize: size_of::<FLASHWINFO>() as u32,
        hwnd: window.handle(),
        dwFlags: FLASHW_TRAY | FLASHW_TIMERNOFG,
        ..Default::default()
    };

    // SAFETY: See above.
    let _ = unsafe { FlashWindowEx(&raw const flash) };
}
