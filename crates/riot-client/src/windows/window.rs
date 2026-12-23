//! Windows of other programs, and which of them belong to the Riot Client.

use std::path::Path;

use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, EnumWindows, GA_PARENT, GA_ROOT, GW_OWNER, GetAncestor, GetClassNameW,
    GetDesktopWindow, GetForegroundWindow, GetWindow, GetWindowPlacement, GetWindowRect,
    GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, SMTO_ABORTIFHUNG, SMTO_BLOCK,
    SW_RESTORE, SendMessageTimeoutW, SetForegroundWindow, ShowWindow, WINDOWPLACEMENT, WM_NULL,
};
use windows::core::BOOL;

use super::processes;

/// The programs that draw the client. Others of its programs have windows that nobody sees.
const INTERFACE_PROGRAMS: [&str; 2] = ["Riot Client.exe", "RiotClientUx.exe"];

/// The window class of everything that is built on Chromium.
const INTERFACE_CLASS: &str = "Chrome_WidgetWin_1";

/// How long a window may take to answer before it counts as busy.
const PROBE_MS: u32 = 750;

/// Narrower windows are helpers that nobody is supposed to see.
const MIN_REAL_WIDTH: i32 = 50;

/// The window of any program. It may be gone at any moment, and then nothing here does anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Window(HWND);

// SAFETY: A window handle is only a number to the system, which every thread may use.
unsafe impl Send for Window {}

impl Window {
    /// The window behind a handle, unless the handle is empty.
    pub(super) fn from_handle(handle: HWND) -> Option<Self> {
        (!handle.is_invalid()).then_some(Self(handle))
    }

    pub(super) fn handle(self) -> HWND {
        self.0
    }

    /// The window that the user is in.
    pub(super) fn in_front() -> Option<Self> {
        // SAFETY: Takes nothing and returns a handle that may be empty.
        Self::from_handle(unsafe { GetForegroundWindow() }).map(Self::root)
    }

    /// The window that this one is a part of, or itself.
    pub(super) fn root(self) -> Self {
        // SAFETY: A handle that is no longer valid gives an empty one.
        Self::from_handle(unsafe { GetAncestor(self.0, GA_ROOT) }).unwrap_or(self)
    }

    pub(super) fn exists(self) -> bool {
        // SAFETY: Made for handles that may not be valid.
        unsafe { IsWindow(Some(self.0)) }.as_bool()
    }

    /// Whether the window is open, which it also is when it is minimized or see-through.
    pub(super) fn is_visible(self) -> bool {
        // SAFETY: A handle that is no longer valid counts as not visible.
        unsafe { IsWindowVisible(self.0) }.as_bool()
    }

    pub(super) fn is_minimized(self) -> bool {
        // SAFETY: A handle that is no longer valid counts as not minimized.
        unsafe { IsIconic(self.0) }.as_bool()
    }

    /// Whether it belongs to another window, as dialogs do.
    pub(super) fn has_owner(self) -> bool {
        // SAFETY: A handle that is no longer valid has no owner.
        unsafe { GetWindow(self.0, GW_OWNER) }.is_ok_and(|owner| !owner.is_invalid())
    }

    pub(super) fn process(self) -> u32 {
        self.thread_and_process().1
    }

    fn thread_and_process(self) -> (u32, u32) {
        let mut process = 0;
        // SAFETY: `process` is written before the call returns.
        let thread = unsafe { GetWindowThreadProcessId(self.0, Some(&raw mut process)) };

        (thread, process)
    }

    /// Where the window is on the screen, with its frame.
    pub(super) fn bounds(self) -> Option<RECT> {
        let mut bounds = RECT::default();
        // SAFETY: `bounds` is written before the call returns.
        unsafe { GetWindowRect(self.0, &raw mut bounds) }.ok()?;

        Some(bounds)
    }

    /// The window's area when it is neither minimized nor maximized.
    fn normal_area(self) -> i64 {
        let Some(WINDOWPLACEMENT {
            rcNormalPosition: normal,
            ..
        }) = self.placement()
        else {
            return 0;
        };

        i64::from(normal.right - normal.left) * i64::from(normal.bottom - normal.top)
    }

    pub(super) fn placement(self) -> Option<WINDOWPLACEMENT> {
        let mut placement = WINDOWPLACEMENT {
            length: size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };

        // SAFETY: The placement has its size filled in, as the call needs it.
        unsafe { GetWindowPlacement(self.0, &raw mut placement) }.ok()?;

        Some(placement)
    }

    /// Whether the window lies on the desktop itself and is built like the client's.
    pub(super) fn looks_like_client(self) -> bool {
        // SAFETY: Both only return handles, which are compared and nothing else.
        let is_top_level = unsafe { GetAncestor(self.0, GA_PARENT) == GetDesktopWindow() };

        let mut class = [0; INTERFACE_CLASS.len() + 2];
        // SAFETY: The buffer's length goes along with it.
        let length = unsafe { GetClassNameW(self.0, &mut class) };
        let class = String::from_utf16_lossy(&class[..length.max(0) as usize]);

        is_top_level && class == INTERFACE_CLASS
    }

    /// Whether the window reacts. Calls into one that doesn't would never return.
    pub(super) fn is_responsive(self) -> bool {
        let _span = tracing::info_span!("ask a window whether it reacts").entered();

        // SAFETY: The message means nothing to any window, and nothing is written.
        let answer = unsafe {
            SendMessageTimeoutW(
                self.0,
                WM_NULL,
                WPARAM(0),
                LPARAM(0),
                SMTO_ABORTIFHUNG | SMTO_BLOCK,
                PROBE_MS,
                None,
            )
        };

        answer.0 != 0
    }

    /// Brings the window to the front, and gives it the keyboard if `takes_focus`.
    pub(super) fn activate(self, takes_focus: bool) {
        let _span = tracing::info_span!("bring a window to the front").entered();

        // Windows ignores both requests from a thread that doesn't share the window's input.
        let _shared = SharedInput::with(self);

        // SAFETY: All of these do nothing for a window that is gone.
        unsafe {
            if self.is_minimized() {
                let _ = ShowWindow(self.0, SW_RESTORE);
            }

            let _ = SetForegroundWindow(self.0);
            let _ = BringWindowToTop(self.0);
            if takes_focus {
                let _ = SetFocus(Some(self.0));
            }
        }
    }
}

/// While this lives, the current thread and the one of a window share their input.
pub(super) struct SharedInput {
    own_thread: u32,
    other_thread: u32,
}

impl SharedInput {
    pub(super) fn with(window: Window) -> Option<Self> {
        if !window.is_responsive() {
            tracing::debug!("the window is busy, so its input is not shared");
            return None;
        }

        let (other_thread, _) = window.thread_and_process();
        // SAFETY: Takes nothing and returns a number.
        let own_thread = unsafe { GetCurrentThreadId() };
        if other_thread == 0 || other_thread == own_thread {
            return None;
        }

        // SAFETY: Fails for threads that are gone, and dropping this undoes it.
        let is_shared = unsafe { AttachThreadInput(own_thread, other_thread, true) }.as_bool();
        is_shared.then_some(Self {
            own_thread,
            other_thread,
        })
    }
}

impl Drop for SharedInput {
    fn drop(&mut self) {
        // SAFETY: Undoes what `with` did, and fails if the other thread is gone.
        let _ = unsafe { AttachThreadInput(self.own_thread, self.other_thread, false) };
    }
}

/// Whether the process is one that draws the client.
pub(super) fn is_interface_process(id: u32) -> bool {
    processes::executable_of(id)
        .as_deref()
        .and_then(Path::file_name)
        .and_then(|name| name.to_str())
        .is_some_and(|name| processes::is_any_of(name, &INTERFACE_PROGRAMS))
}

/// Every window of the client that lies on the desktop, whether it can be seen or not.
pub(super) fn of_client() -> Vec<Window> {
    all_windows()
        .into_iter()
        .filter(|window| window.looks_like_client() && is_interface_process(window.process()))
        .collect()
}

/// The window with the form and the Play button: the largest one that stands on its own.
pub(super) fn main_of_client() -> Option<Window> {
    of_client()
        .into_iter()
        .filter(|window| window.is_visible() && !window.has_owner())
        .filter(|window| window.normal_area() > 0)
        .max_by_key(|window| window.normal_area())
}

/// The client's main window, or any proper window of the client that was `launched`. The second
/// is for clients that name their programs in another way.
pub(super) fn of_client_or(launched: Option<u32>) -> Option<Window> {
    main_of_client().or_else(|| {
        let family = processes::family_of(launched?);

        all_windows().into_iter().find(|window| {
            family.contains(&window.process())
                && !window.has_owner()
                && window.is_visible()
                && window
                    .bounds()
                    .is_some_and(|bounds| bounds.right - bounds.left >= MIN_REAL_WIDTH)
        })
    })
}

fn all_windows() -> Vec<Window> {
    unsafe extern "system" fn collect(window: HWND, windows: LPARAM) -> BOOL {
        // SAFETY: This is the list from below, which nothing else uses while it is filled.
        let windows = unsafe { &mut *(windows.0 as *mut Vec<Window>) };
        windows.extend(Window::from_handle(window));

        true.into()
    }

    let mut windows: Vec<Window> = Vec::new();
    // SAFETY: The list outlives the call, and `collect` treats it as what it is.
    let listed = unsafe { EnumWindows(Some(collect), LPARAM(&raw mut windows as isize)) };
    if let Err(error) = listed {
        tracing::warn!(%error, "could not list all open windows");
    }

    windows
}
