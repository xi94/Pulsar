//! The icon in the notification area of the Windows taskbar.
//!
//! Windows reports clicks as messages to a window, so the icon has a hidden one of its own. The
//! event loop hands messages to it like to every other window.

#![expect(
    unsafe_code,
    reason = "the notification area is only reachable through window messages"
)]

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;

use windows::Win32::Foundation::{
    ERROR_CLASS_ALREADY_EXISTS, GetLastError, HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFY_ICON_MESSAGE,
    NOTIFYICONDATAW, NOTIFYICONIDENTIFIER, Shell_NotifyIconGetRect, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIcon, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyWindow, GWLP_USERDATA,
    GetCursorPos, GetSystemMetrics, GetWindowLongPtrW, HICON, KillTimer, RegisterClassExW,
    RegisterWindowMessageW, SM_CXSMICON, SetTimer, SetWindowLongPtrW, WINDOW_EX_STYLE,
    WINDOW_STYLE, WM_APP, WM_CONTEXTMENU, WM_LBUTTONUP, WM_RBUTTONUP, WM_TIMER, WNDCLASSEXW,
};
use windows::core::{Error as WindowsError, PCWSTR, Result as WindowsResult, w};

use super::{TrayEvent, TrayIcon, TrayMenuItem};
use crate::Error;
use crate::color::to_alpha;
use crate::graphics::ImageData;
use crate::platform::{ScreenRect, Waker};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

const CLASS_NAME: PCWSTR = w!("PguiTray");

/// What Windows sends to the hidden window when something happens to the icon.
const CALLBACK_MESSAGE: u32 = WM_APP + 1;

/// The hidden window has one icon and one timer.
const ICON_ID: u32 = 1;
const RETRY_TIMER: usize = 1;

/// The taskbar may not be there yet when the application starts with Windows.
const RETRY_INTERVAL_MS: u32 = 1000;
const MAX_ATTEMPTS: u32 = 10;

const DIMMED_OPACITY: f32 = 0.55;

/// The icon, for as long as this is alive.
#[derive(Debug)]
pub(super) struct SystemTray {
    // The window goes first, since its procedure uses the state.
    _window: HiddenWindow,
    state: Box<State>,
}

/// What the procedure of the hidden window works with.
#[derive(Debug)]
struct State {
    window: Cell<HWND>,

    /// What Windows sends to every window when the taskbar starts again.
    taskbar_created: u32,

    icon: RefCell<IconHandle>,
    tooltip: RefCell<String>,
    is_added: Cell<bool>,
    attempts: Cell<u32>,

    events: RefCell<VecDeque<TrayEvent>>,
    waker: Waker,
}

#[derive(Debug)]
struct HiddenWindow(HWND);

impl Drop for HiddenWindow {
    fn drop(&mut self) {
        // SAFETY: The window belongs to this thread. Nothing is left to do if it is gone already.
        if let Err(error) = unsafe { DestroyWindow(self.0) } {
            tracing::debug!(%error, "the window of the tray icon could not be closed");
        }
    }
}

#[derive(Debug)]
struct IconHandle(HICON);

impl Drop for IconHandle {
    fn drop(&mut self) {
        // SAFETY: The icon was made by this application, and Windows keeps a copy of what it shows.
        if let Err(error) = unsafe { DestroyIcon(self.0) } {
            tracing::debug!(%error, "an icon could not be freed");
        }
    }
}

impl SystemTray {
    pub(super) fn show(icon: &TrayIcon, waker: Waker) -> Result<Self> {
        let state = Box::new(State {
            window: Cell::new(HWND::default()),
            // SAFETY: The name is a constant that ends with a zero.
            taskbar_created: unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) },
            icon: RefCell::new(icon_handle(icon)?),
            tooltip: RefCell::new(icon.tooltip.clone()),
            is_added: Cell::new(false),
            attempts: Cell::new(0),
            events: RefCell::default(),
            waker,
        });

        let window = create_window()?;
        state.window.set(window.0);

        // SAFETY: The state is boxed, so it stays where it is, and it outlives the window.
        unsafe { SetWindowLongPtrW(window.0, GWLP_USERDATA, &raw const *state as isize) };
        state.add_icon();

        Ok(Self {
            _window: window,
            state,
        })
    }

    pub(super) fn change(&mut self, icon: &TrayIcon) -> Result<()> {
        self.state.icon.replace(icon_handle(icon)?);
        self.state.tooltip.replace(icon.tooltip.clone());
        self.state.update_icon();

        Ok(())
    }

    pub(super) fn is_visible(&self) -> bool {
        self.state.is_added.get()
    }

    /// The application shows its own menu, which can be more than a list.
    #[expect(clippy::unused_self, reason = "the menu is only the system's on macOS")]
    pub(super) fn set_menu(&self, _items: &[TrayMenuItem]) {}

    pub(super) fn take_event(&self) -> Option<TrayEvent> {
        self.state.events.borrow_mut().pop_front()
    }
}

impl Drop for SystemTray {
    fn drop(&mut self) {
        self.state.remove_icon();
    }
}

impl State {
    fn describe(&self) -> NOTIFYICONDATAW {
        let mut description = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.window.get(),
            uID: ICON_ID,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: CALLBACK_MESSAGE,
            hIcon: self.icon.borrow().0,
            ..NOTIFYICONDATAW::default()
        };

        // The last place stays zero, which ends the text.
        let tooltip = self.tooltip.borrow();
        let room = description.szTip.len() - 1;
        for (to, unit) in description.szTip[..room]
            .iter_mut()
            .zip(tooltip.encode_utf16())
        {
            *to = unit;
        }

        description
    }

    /// Tells the taskbar about the icon. Returns whether it listened.
    fn notify(&self, change: NOTIFY_ICON_MESSAGE) -> bool {
        let description = self.describe();

        // SAFETY: The description names a living window and is copied during the call.
        unsafe { Shell_NotifyIconW(change, &raw const description) }.as_bool()
    }

    /// Adds the icon, and tries again a little later if there is no taskbar to add it to.
    fn add_icon(&self) {
        if self.is_added.get() {
            return;
        }

        let attempt = self.attempts.get() + 1;
        self.attempts.set(attempt);

        let is_added = self.notify(NIM_ADD);
        self.is_added.set(is_added);

        if is_added || attempt >= MAX_ATTEMPTS {
            // SAFETY: The window is alive. There may be no timer, which is fine.
            let _ = unsafe { KillTimer(Some(self.window.get()), RETRY_TIMER) };
        }

        if is_added {
            tracing::debug!(attempt, "the tray icon is there");
            self.waker.wake();
        } else if attempt < MAX_ATTEMPTS {
            // SAFETY: The window is alive and handles the timer itself.
            unsafe {
                SetTimer(
                    Some(self.window.get()),
                    RETRY_TIMER,
                    RETRY_INTERVAL_MS,
                    None,
                )
            };
        } else {
            tracing::warn!(attempt, "there is no taskbar to put the tray icon on");
        }
    }

    fn update_icon(&self) {
        if self.is_added.get() {
            self.notify(NIM_MODIFY);
        }
    }

    fn remove_icon(&self) {
        if self.is_added.replace(false) {
            self.notify(NIM_DELETE);
        }
    }

    /// Reacts to a message to the hidden window. Returns whether it was about the icon.
    fn handle(&self, message: u32, wparam: WPARAM, lparam: LPARAM) -> bool {
        if message == self.taskbar_created {
            tracing::debug!("the taskbar started again");
            self.is_added.set(false);
            self.attempts.set(0);
            self.add_icon();
            return true;
        }

        match message {
            CALLBACK_MESSAGE => {
                /// The part of the number that says what happened.
                const EVENT: isize = 0xFFFF;

                match (lparam.0 & EVENT) as u32 {
                    WM_LBUTTONUP => self.report(TrayEvent::Clicked),
                    WM_RBUTTONUP | WM_CONTEXTMENU => {
                        self.report(TrayEvent::MenuRequested(self.area()));
                    }
                    _ => {}
                }

                true
            }
            WM_TIMER if wparam.0 == RETRY_TIMER => {
                self.add_icon();
                true
            }
            _ => false,
        }
    }

    /// Where the icon is, or the mouse pointer if Windows does not say.
    fn area(&self) -> ScreenRect {
        let icon = NOTIFYICONIDENTIFIER {
            cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
            hWnd: self.window.get(),
            uID: ICON_ID,
            ..NOTIFYICONIDENTIFIER::default()
        };

        // SAFETY: The description names a living window and is only read during the call.
        match unsafe { Shell_NotifyIconGetRect(&raw const icon) } {
            Ok(area) => ScreenRect {
                left: area.left,
                top: area.top,
                right: area.right,
                bottom: area.bottom,
            },
            Err(error) => {
                tracing::debug!(%error, "the place of the tray icon is unknown");
                pointer_area()
            }
        }
    }

    fn report(&self, event: TrayEvent) {
        self.events.borrow_mut().push_back(event);
        self.waker.wake();
    }
}

/// The mouse pointer as an area without a size.
fn pointer_area() -> ScreenRect {
    let mut position = POINT::default();

    // SAFETY: The call only fills in the point. It stays at zero when there is no pointer.
    let _ = unsafe { GetCursorPos(&raw mut position) };

    ScreenRect {
        left: position.x,
        top: position.y,
        right: position.x,
        bottom: position.y,
    }
}

fn create_window() -> WindowsResult<HiddenWindow> {
    // SAFETY: The class and the window use constants and a procedure that live as long as the
    // program. The window only gets messages and is never on screen.
    unsafe {
        let instance = HINSTANCE::from(GetModuleHandleW(None)?);
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(window_procedure),
            hInstance: instance,
            lpszClassName: CLASS_NAME,
            ..WNDCLASSEXW::default()
        };

        if RegisterClassExW(&raw const class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return Err(WindowsError::from_thread());
        }

        // A window that only gets messages is not told that the taskbar started again, so this is
        // an ordinary one that is never shown.
        let window = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            CLASS_NAME,
            PCWSTR::null(),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )?;

        Ok(HiddenWindow(window))
    }
}

/// What Windows calls with every message to the hidden window.
unsafe extern "system" fn window_procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: The pointer is either not set yet or points to the state, which outlives the window
    // and is only used on this thread.
    let state = unsafe { (GetWindowLongPtrW(window, GWLP_USERDATA) as *const State).as_ref() };

    if state.is_some_and(|state| state.handle(message, wparam, lparam)) {
        return LRESULT(0);
    }

    // SAFETY: These are the values that Windows called with.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

/// Makes an icon in the size that the taskbar shows.
fn icon_handle(icon: &TrayIcon) -> Result<IconHandle> {
    // SAFETY: The call takes any number.
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(1) as u32;
    let mut image = ImageData::decode(icon.png)?
        .square_thumbnail(size)
        .ok_or(Error::TextureSizeMismatch)?;

    let opacity = if icon.is_dimmed { DIMMED_OPACITY } else { 1.0 };
    for pixel in image.pixels.as_chunks_mut::<4>().0 {
        // Windows wants blue first.
        pixel.swap(0, 2);
        pixel[3] = to_alpha(f32::from(pixel[3]) / 255.0 * opacity);
    }

    // The mask only counts on displays without transparency. Rows of it are whole words.
    let mask = vec![0_u8; size.div_ceil(16) as usize * 2 * size as usize];

    // SAFETY: Both images have as many bytes as the size and the depths ask for.
    let handle = unsafe {
        CreateIcon(
            None,
            size as i32,
            size as i32,
            1,
            32,
            mask.as_ptr(),
            image.pixels.as_ptr(),
        )?
    };

    Ok(IconHandle(handle))
}
