//! One copy at a time on Windows: a named mutex that the running copy holds, and messages to its
//! window.

#![expect(
    unsafe_code,
    reason = "mutexes with a name and messages between programs are only reachable directly"
)]

use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::Duration;

use windows::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM, LRESULT, WAIT_OBJECT_0,
    WPARAM,
};
use windows::Win32::System::Threading::{
    CreateMutexW, GetCurrentProcessId, OpenProcess, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, QueryFullProcessImageNameW,
    WaitForSingleObject,
};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, FindWindowW, GetWindowThreadProcessId, PostMessageW,
    RegisterWindowMessageW, WM_QUERYENDSESSION,
};
use windows::core::{HSTRING, PWSTR};

use super::{AppIdentity, Signal, SingleInstance, wait_until};
use crate::platform::{Waker, Window, win32};

/// Room for the longest path that Windows has.
const PATH_CAPACITY: usize = 32_768;

/// Tells this change to a window's behaviour from others that may be made to it.
const SUBCLASS: usize = 3;

/// A mutex that exists for as long as the running copy does. Windows removes it even after a crash.
pub(super) struct Lock {
    _mutex: Handle,
}

impl Lock {
    pub(super) fn take(identity: &AppIdentity) -> Option<Self> {
        // Every user who is signed in gets a copy of their own.
        let name = HSTRING::from(format!("Local\\{}", identity.lock));

        // SAFETY: The name ends with a zero and is only read during the call. The error is read
        // before anything else can change it.
        let (mutex, error) = unsafe { (CreateMutexW(None, true, &name), GetLastError()) };
        let lock = Self {
            _mutex: Handle(mutex.ok()?),
        };

        (error != ERROR_ALREADY_EXISTS).then_some(lock)
    }
}

/// Something of the system's that is closed when it is no longer needed.
struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: The handle belongs to this value alone.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

// ---- The other copy ----------------------------------------------------------------------------

/// The window of another copy, together with its process.
fn window_of_other(identity: &AppIdentity) -> Option<(HWND, u32)> {
    let class = HSTRING::from(identity.window_class.as_str());

    // SAFETY: The class name ends with a zero, and the process id is written before the call
    // returns.
    unsafe {
        let window = FindWindowW(&class, None).ok()?;
        let mut process = 0;
        GetWindowThreadProcessId(window, Some(&raw mut process));

        (process != 0 && process != GetCurrentProcessId()).then_some((window, process))
    }
}

pub(super) fn is_running(identity: &AppIdentity) -> bool {
    window_of_other(identity).is_some()
}

pub(super) fn ask_to_show(identity: &AppIdentity) -> bool {
    let Some((window, process)) = window_of_other(identity) else {
        return false;
    };

    // Only the program the user just started may bring a window to the front. This passes it on.
    // SAFETY: The call only takes a number.
    let _ = unsafe { AllowSetForegroundWindow(process) };

    post(window, &identity.show_message)
}

pub(super) fn quit(identity: &AppIdentity, patience: Duration) -> bool {
    let Some((window, process)) = window_of_other(identity) else {
        return true;
    };

    // The window closes before the program is gone, and its file stays in use until then.
    // SAFETY: The call only takes numbers.
    let process = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, process) }.map(Handle);
    post(window, &identity.quit_message);

    let Ok(process) = process else {
        return wait_until(patience, || !is_running(identity));
    };

    let milliseconds = patience.as_millis().try_into().unwrap_or(u32::MAX);

    // SAFETY: The process stays open during the call.
    unsafe { WaitForSingleObject(process.0, milliseconds) == WAIT_OBJECT_0 }
}

pub(super) fn program_of(identity: &AppIdentity) -> Option<PathBuf> {
    let (_, process) = window_of_other(identity)?;
    let mut path = vec![0; PATH_CAPACITY];
    let mut length = path.len() as u32;

    // SAFETY: The path has as much room as the length says, and the process stays open until the
    // end of the block.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let process = Handle(process);
        let text = PWSTR(path.as_mut_ptr());

        QueryFullProcessImageNameW(process.0, PROCESS_NAME_WIN32, text, &raw mut length).ok()?;
    }

    path.truncate(length as usize);
    Some(String::from_utf16(&path).ok()?.into())
}

fn post(window: HWND, message: &str) -> bool {
    // SAFETY: The message carries nothing, and a window that is gone only makes the call fail.
    unsafe { PostMessageW(Some(window), message_number(message), WPARAM(0), LPARAM(0)) }.is_ok()
}

/// The number that Windows gave to a message with this name. Every program gets the same one.
fn message_number(name: &str) -> u32 {
    // SAFETY: The name ends with a zero and is only read during the call.
    unsafe { RegisterWindowMessageW(&HSTRING::from(name)) }
}

// ---- Listening ---------------------------------------------------------------------------------

/// What other programs and Windows want of the application. They tell its window.
#[derive(Debug)]
pub(crate) struct Signals {
    window: HWND,
    state: Box<State>,
}

/// What the window's procedure works with.
#[derive(Debug)]
struct State {
    /// The numbers of the messages. 0 stands for none, and no other program can send that one.
    show_message: u32,
    quit_message: u32,

    signals: RefCell<VecDeque<Signal>>,
    waker: Waker,
}

impl Signals {
    /// Listens for as long as this is alive. Without an `instance`, only Windows has something to
    /// say.
    pub(crate) fn listen(
        window: &Window,
        instance: Option<&SingleInstance>,
        waker: Waker,
    ) -> Option<Self> {
        let window = win32::handle_of(window.native())?;
        let number = |name: fn(&AppIdentity) -> &String| {
            instance.map_or(0, |instance| message_number(name(instance.identity())))
        };

        let state = Box::new(State {
            show_message: number(|identity| &identity.show_message),
            quit_message: number(|identity| &identity.quit_message),
            signals: RefCell::default(),
            waker,
        });

        let data = &raw const *state as usize;

        // SAFETY: The window belongs to this thread. The state is boxed, so it stays where it is
        // until the procedure is taken off again.
        let is_set = unsafe { SetWindowSubclass(window, Some(procedure), SUBCLASS, data) };

        is_set.as_bool().then_some(Self { window, state })
    }

    pub(crate) fn take(&self) -> Option<Signal> {
        self.state.signals.borrow_mut().pop_front()
    }
}

impl Drop for Signals {
    fn drop(&mut self) {
        // SAFETY: The call fails for a window that is gone, which needs no procedure either.
        let _ = unsafe { RemoveWindowSubclass(self.window, Some(procedure), SUBCLASS) };
    }
}

impl State {
    fn push(&self, signal: Signal) {
        self.signals.borrow_mut().push_back(signal);
        self.waker.wake();
    }
}

unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    data: usize,
) -> LRESULT {
    // SAFETY: The state lives until this procedure is taken off the window, and only this thread
    // uses it.
    let state = unsafe { &*(data as *const State) };

    match message {
        // Nobody sends message 0, but it would match when there is nothing to listen for.
        0 => {}
        message if message == state.show_message => state.push(Signal::Show),
        message if message == state.quit_message => state.push(Signal::Quit),

        // Windows asks every program first, which leaves time to save before the end comes.
        WM_QUERYENDSESSION => state.push(Signal::SessionEnds),
        _ => {}
    }

    // SAFETY: This passes on the values that Windows called with.
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}
