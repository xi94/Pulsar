//! Keeping the client out of sight while it signs in, and noticing when the user wants it back.
//!
//! Windows tells a thread of its own about every new window before it is drawn, so the client never
//! shows up even for a moment. Nothing is put into the client itself.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize,
};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Shell::{ITaskbarList, TaskbarList};
use windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, DispatchMessageW, EVENT_OBJECT_CREATE, EVENT_OBJECT_SHOW,
    EVENT_SYSTEM_FOREGROUND, GW_HWNDNEXT, GetMessageW, GetTopWindow, GetWindow,
    GetWindowTextLengthW, MSG, OBJID_WINDOW, PM_NOREMOVE, PeekMessageW, PostThreadMessageW,
    SetForegroundWindow, SetTimer, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_APP,
    WM_TIMER, WS_EX_TOOLWINDOW,
};

use super::invisible::{self, InvisibleWindow, Restore};
use super::live_view::LiveView;
use super::processes;
use super::window::{self, SharedInput, Window};
use crate::client::HandBack;
use crate::location::EXECUTABLE_NAME;

/// Programs of Windows that people open other programs from.
const SHELL_PROGRAMS: [&str; 6] = [
    "explorer.exe",
    "StartMenuExperienceHost.exe",
    "SearchHost.exe",
    "SearchApp.exe",
    "ShellExperienceHost.exe",
    "ShellHost.exe",
];

/// Tells the thread that there is a new order.
const ORDER_WAITING: u32 = WM_APP + 1;

/// The time the thread gets for an order. It usually takes a few milliseconds.
const ORDER_PATIENCE: Duration = Duration::from_secs(5);

/// The interval between checks whether the client was started again.
const LAUNCH_CHECK_MS: u32 = 250;

/// The time the client is left to settle before anything it does counts as the user's doing.
const USER_WATCH_DELAY: Duration = Duration::from_secs(1);

/// The time in which the client may come to the front because of something that this program did.
const OWN_ACTION_GRACE: Duration = Duration::from_millis(750);

/// The state of the hiding, shared by all parts of a login.
#[derive(Debug, Default)]
pub(super) struct HidingState {
    is_active: AtomicBool,
    is_opened_by_user: AtomicBool,
    last_own_action: Mutex<Option<Instant>>,
}

impl HidingState {
    /// Whether the client is out of sight right now.
    pub(super) fn is_active(&self) -> bool {
        self.is_active.load(Ordering::Acquire)
    }

    pub(super) fn was_opened_by_user(&self) -> bool {
        self.is_opened_by_user.load(Ordering::Acquire)
    }

    /// Call this right before using the client, which can bring it to the front.
    pub(super) fn note_own_action(&self) {
        *self
            .last_own_action
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(Instant::now());
    }

    fn has_recent_own_action(&self) -> bool {
        self.last_own_action
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some_and(|action| action.elapsed() < OWN_ACTION_GRACE)
    }
}

/// An order to the hiding thread.
#[derive(Clone, Copy)]
enum Order {
    HideOpenWindows,
    WatchForUser,

    /// Shows the client again and ends the thread.
    HandBack(HandBack),
}

/// An order, and where to say that it is done.
type Waiting = (Order, Sender<()>);

/// Hides the client for as long as it lives. Dropping it shows the client again.
pub(super) struct Hiding {
    thread: u32,
    orders: Sender<Waiting>,
    live_view: Option<Arc<LiveView>>,
    is_handed_back: bool,
}

impl Hiding {
    /// Starts to hide the client, both what is open and what comes later. That fails when another
    /// login is still at it, or when Windows doesn't tell about new windows.
    pub(super) fn start(state: &Arc<HidingState>, shows_live_view: bool) -> Option<Self> {
        invisible::prepare_for_crash();

        let turn = Turn::take()?;
        let live_view = shows_live_view.then(LiveView::open);
        let (orders, waiting) = mpsc::channel();
        let (sender, ready) = mpsc::channel();

        let watcher = NewWatcher {
            state: Arc::clone(state),
            live_view: live_view.clone(),
        };

        thread::Builder::new()
            .name("riot client hiding".to_owned())
            .spawn(move || {
                let _turn = turn;
                watch_windows(watcher, &waiting, &sender);
            })
            .inspect_err(|error| tracing::error!(%error, "could not start a thread for hiding"))
            .ok()?;

        // The thread hangs up without an answer when it can't do its work.
        let Ok(thread) = ready.recv() else {
            if let Some(live_view) = live_view {
                live_view.close_now();
            }

            return None;
        };

        let hiding = Self {
            thread,
            orders,
            live_view,
            is_handed_back: false,
        };

        hiding.order(Order::HideOpenWindows);
        Some(hiding)
    }

    pub(super) fn watch_for_user(&self) {
        self.order(Order::WatchForUser);
    }

    pub(super) fn show_progress(&self, progress: &str) {
        if let Some(live_view) = &self.live_view {
            live_view.set_status(progress);
        }
    }

    /// Shows the client again and stops looking after it.
    pub(super) fn hand_back(mut self, how: HandBack) {
        self.end(how);
    }

    fn end(&mut self, how: HandBack) {
        if self.is_handed_back {
            return;
        }

        self.is_handed_back = true;
        self.order(Order::HandBack(how));
        if let Some(live_view) = &self.live_view {
            live_view.close_soon();
        }
    }

    /// Gives the thread an order and waits until it is done. If a stuck client holds the thread up,
    /// it is done as soon as that is over.
    fn order(&self, order: Order) {
        let (sender, done) = mpsc::channel();
        if self.orders.send((order, sender)).is_err() {
            return;
        }

        // SAFETY: Only passes on numbers, and fails if the thread is gone.
        let posted =
            unsafe { PostThreadMessageW(self.thread, ORDER_WAITING, WPARAM(0), LPARAM(0)) };

        if let Err(error) = posted {
            tracing::warn!(%error, "the thread that hides the client can't be reached");
            return;
        }

        if done.recv_timeout(ORDER_PATIENCE) == Err(mpsc::RecvTimeoutError::Timeout) {
            tracing::warn!("the client holds up the thread that hides it");
        }
    }
}

impl Drop for Hiding {
    fn drop(&mut self) {
        self.end(HandBack::Shown);
    }
}

/// The right to hide the client, which only one login has at a time.
struct Turn;

static IS_TAKEN: AtomicBool = AtomicBool::new(false);

impl Turn {
    fn take() -> Option<Self> {
        let was_taken = IS_TAKEN.swap(true, Ordering::AcqRel);
        (!was_taken).then_some(Self)
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        IS_TAKEN.store(false, Ordering::Release);
    }
}

// ---- The thread ---------------------------------------------------------------------------------

/// The parts for the thread's watcher, which has to be created on the thread that uses it.
struct NewWatcher {
    state: Arc<HidingState>,
    live_view: Option<Arc<LiveView>>,
}

/// Looks after the windows of the client. It lives on the thread that Windows tells about them.
struct Watcher {
    state: Arc<HidingState>,
    live_view: Option<Arc<LiveView>>,
    taskbar: Option<ITaskbarList>,

    hidden: RefCell<Vec<InvisibleWindow>>,

    /// Which processes draw the client. Asking Windows every time would be slow.
    interface_processes: RefCell<HashMap<u32, bool>>,

    /// The window that the user was in last, and its process.
    last_other: Cell<Option<(Window, u32)>>,

    /// Looks for the user opening the client, once that is asked for.
    user_watch: RefCell<Option<UserWatch>>,
}

struct UserWatch {
    from: Instant,

    /// The client's launchers that were running from the start.
    known_launchers: Vec<u32>,
}

thread_local! {
    /// The watcher of this thread, for the function that Windows calls.
    static WATCHER: RefCell<Option<Rc<Watcher>>> = const { RefCell::new(None) };
}

/// Runs until the client is handed back. `ready` hears the thread's id, or hangs up.
fn watch_windows(new: NewWatcher, orders: &Receiver<Waiting>, ready: &Sender<u32>) {
    let _apartment = Apartment::enter();

    let watcher = Rc::new(Watcher {
        state: new.state,
        live_view: new.live_view,
        taskbar: taskbar(),
        hidden: RefCell::default(),
        interface_processes: RefCell::default(),
        last_other: Cell::new(window_of_user().map(|window| (window, window.process()))),
        user_watch: RefCell::default(),
    });

    WATCHER.set(Some(Rc::clone(&watcher)));

    let hooks = [
        Hook::install(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, 0),
        Hook::install(
            EVENT_OBJECT_CREATE,
            EVENT_OBJECT_SHOW,
            WINEVENT_SKIPOWNPROCESS,
        ),
    ];

    if hooks.iter().any(Option::is_none) {
        tracing::warn!("Windows doesn't tell about new windows, so the client can't be hidden");
        return;
    }

    let mut message = MSG::default();
    // SAFETY: Looking for a message gives this thread its queue, which orders are sent to.
    let _ = unsafe { PeekMessageW(&raw mut message, None, WM_APP, WM_APP, PM_NOREMOVE) };

    watcher.state.is_active.store(true, Ordering::Release);
    // SAFETY: Takes nothing and returns a number.
    let _ = ready.send(unsafe { GetCurrentThreadId() });

    // SAFETY: The message is written before the call returns.
    while unsafe { GetMessageW(&raw mut message, None, 0, 0) }.0 > 0 {
        match message.message {
            ORDER_WAITING => {
                for (order, done) in orders.try_iter() {
                    let is_last = matches!(order, Order::HandBack(_));
                    watcher.follow(order);
                    let _ = done.send(());

                    if is_last {
                        return;
                    }
                }
            }
            WM_TIMER => watcher.check_for_new_launch(),

            // SAFETY: The message is the one that Windows just gave out.
            _ => unsafe {
                DispatchMessageW(&raw const message);
            },
        }
    }
}

impl Watcher {
    fn follow(&self, order: Order) {
        match order {
            Order::HideOpenWindows => self.hide_open_windows(),
            Order::WatchForUser => self.watch_for_user(),
            Order::HandBack(how) => self.show_again(how),
        }
    }

    // ---- Hiding ---------------------------------------------------------------------------------

    fn hide_open_windows(&self) {
        for window in window::of_client() {
            if !window.is_visible() {
                continue;
            }

            let is_minimized = window.is_minimized();
            self.hide(window);
            if is_minimized {
                invisible::wake_up(window);
            }
        }

        if Window::in_front().is_some_and(|front| self.is_of_client(front)) {
            self.give_front_back();
        }
    }

    fn hide(&self, window: Window) {
        let is_hidden = self
            .hidden
            .borrow()
            .iter()
            .any(|hidden| hidden.window == window);

        if is_hidden {
            return;
        }

        let hidden = InvisibleWindow::hide(window, self.taskbar.as_ref());
        self.hidden.borrow_mut().push(hidden);
        tracing::info!(?window, "hid a window of the client");
    }

    fn show_again(&self, how: HandBack) {
        if !self.state.is_active.swap(false, Ordering::AcqRel) {
            return;
        }

        let main_window = window::main_of_client();
        let hidden = self.hidden.take();
        tracing::info!(?how, windows = hidden.len(), "handing the client back");

        for hidden in hidden {
            let how = match how {
                _ if Some(hidden.window) != main_window => Restore::AsItWas,
                HandBack::Minimized => Restore::Minimized,
                HandBack::Shown => Restore::Shown,
            };

            hidden.restore(how, self.taskbar.as_ref());
        }

        invisible::forget_for_crash();
    }

    // ---- What Windows tells ---------------------------------------------------------------------

    fn on_event(&self, event: u32, window: Window, object: i32, child: i32) {
        match event {
            EVENT_SYSTEM_FOREGROUND => self.on_window_in_front(window),

            EVENT_OBJECT_CREATE | EVENT_OBJECT_SHOW => {
                let is_window = object == OBJID_WINDOW.0 && child == CHILDID_SELF as i32;

                if is_window
                    && self.state.is_active()
                    && window.looks_like_client()
                    && self.is_of_client(window)
                {
                    self.hide(window);
                }
            }

            _ => {}
        }
    }

    fn on_window_in_front(&self, window: Window) {
        if !self.is_of_client(window) {
            self.last_other.set(Some((window.root(), window.process())));
            return;
        }

        if !self.state.is_active() {
            return;
        }

        if self.is_watching_for_user() && self.was_shell_in_front() {
            self.leave_to_user("it came to the front right after the taskbar or the desktop");
        } else {
            self.give_front_back();
        }
    }

    /// Puts the window in front that the user was in.
    fn give_front_back(&self) {
        let last = self.last_other.get().map(|(window, _)| window);
        let Some(target) = last.filter(|last| last.exists()).or_else(window_of_user) else {
            tracing::info!("the client came to the front, and there is nothing to go back to");
            return;
        };

        let _shared = Window::in_front().and_then(SharedInput::with);
        // SAFETY: Fails for a window that is gone.
        let is_given = unsafe { SetForegroundWindow(target.handle()) }.as_bool();
        tracing::info!(
            is_given,
            "the client came to the front, so it was sent back"
        );

        if let Some(live_view) = &self.live_view {
            live_view.count_front_given_back();
        }
    }

    // ---- The user -------------------------------------------------------------------------------

    fn watch_for_user(&self) {
        self.user_watch.replace(Some(UserWatch {
            from: Instant::now() + USER_WATCH_DELAY,
            known_launchers: processes::ids_of(&[EXECUTABLE_NAME]),
        }));

        // SAFETY: Without a window the timer belongs to this thread and ends with it.
        if unsafe { SetTimer(None, 0, LAUNCH_CHECK_MS, None) } == 0 {
            tracing::warn!("without a timer, a second start of the client goes unnoticed");
        }
    }

    fn is_watching_for_user(&self) -> bool {
        let has_started = self
            .user_watch
            .borrow()
            .as_ref()
            .is_some_and(|watch| Instant::now() >= watch.from);

        has_started && !self.state.has_recent_own_action()
    }

    fn was_shell_in_front(&self) -> bool {
        self.last_other
            .get()
            .and_then(|(_, process)| processes::executable_of(process))
            .and_then(|path| Some(path.file_name()?.to_str()?.to_owned()))
            .is_some_and(|name| processes::is_any_of(&name, &SHELL_PROGRAMS))
    }

    /// Starting the client again is how people open one that seems to be missing.
    fn check_for_new_launch(&self) {
        if !self.state.is_active() {
            return;
        }

        let launchers = processes::ids_of(&[EXECUTABLE_NAME]);
        let is_new = self.user_watch.borrow().as_ref().is_some_and(|watch| {
            launchers
                .iter()
                .any(|launcher| !watch.known_launchers.contains(launcher))
        });

        if is_new {
            self.leave_to_user("it was started again");
        }
    }

    fn leave_to_user(&self, reason: &str) {
        tracing::info!(reason, "the user opened the client, so the login stops");

        self.state.is_opened_by_user.store(true, Ordering::Release);
        self.show_again(HandBack::Shown);
    }

    fn is_of_client(&self, window: Window) -> bool {
        let process = window.process();

        *self
            .interface_processes
            .borrow_mut()
            .entry(process)
            .or_insert_with(|| window::is_interface_process(process))
    }
}

/// The window that the user is in. While that is the client, it is the topmost ordinary window
/// below it.
fn window_of_user() -> Option<Window> {
    let is_of_client = |window: Window| window::is_interface_process(window.process());

    if let Some(front) = Window::in_front()
        && !is_of_client(front)
    {
        return Some(front);
    }

    // SAFETY: Without a window this starts at the top of the desktop.
    let mut next = unsafe { GetTopWindow(None) };
    while let Ok(handle) = next
        && let Some(window) = Window::from_handle(handle)
    {
        if is_ordinary(window) && !is_of_client(window) {
            return Some(window);
        }

        // SAFETY: Fails when the window is gone, which ends the search.
        next = unsafe { GetWindow(handle, GW_HWNDNEXT) };
    }

    None
}

/// Whether people would call this a window.
fn is_ordinary(window: Window) -> bool {
    let is_tool = invisible::style_of(window) & WS_EX_TOOLWINDOW.0 as isize != 0;
    // SAFETY: A window that is gone has no title.
    let has_title = unsafe { GetWindowTextLengthW(window.handle()) } > 0;

    window.is_visible()
        && !window.is_minimized()
        && !window.has_owner()
        && !is_tool
        && has_title
        && !is_cloaked(window)
}

/// Whether Windows keeps the window from being seen, such as on another virtual desktop.
fn is_cloaked(window: Window) -> bool {
    let mut cloaked = 0_u32;

    // SAFETY: The value has the size that goes along with it.
    let result = unsafe {
        DwmGetWindowAttribute(
            window.handle(),
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast(),
            size_of::<u32>() as u32,
        )
    };

    result.is_ok() && cloaked != 0
}

/// The object that adds and removes buttons of the taskbar.
fn taskbar() -> Option<ITaskbarList> {
    // SAFETY: The thread is in an apartment, and the object is ready after `HrInit`.
    unsafe {
        let taskbar: ITaskbarList =
            CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER).ok()?;

        taskbar.HrInit().ok()?;

        Some(taskbar)
    }
}

/// Being told about some events of all windows.
struct Hook(HWINEVENTHOOK);

impl Hook {
    fn install(first: u32, last: u32, flags: u32) -> Option<Self> {
        // SAFETY: `on_event` stays where it is, and the hook is removed on this same thread.
        let hook = unsafe {
            SetWinEventHook(
                first,
                last,
                None,
                Some(on_event),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | flags,
            )
        };

        (!hook.is_invalid()).then_some(Self(hook))
    }
}

impl Drop for Hook {
    fn drop(&mut self) {
        // SAFETY: The hook was installed by this thread and is removed only once.
        let _ = unsafe { UnhookWinEvent(self.0) };
    }
}

unsafe extern "system" fn on_event(
    _hook: HWINEVENTHOOK,
    event: u32,
    window: HWND,
    object: i32,
    child: i32,
    _thread: u32,
    _time: u32,
) {
    // The watcher is only borrowed to copy it, since following an event can lead to the next one.
    let watcher = WATCHER.with_borrow(Option::clone);

    if let Some(watcher) = watcher
        && let Some(window) = Window::from_handle(window)
    {
        watcher.on_event(event, window, object, child);
    }
}

/// The thread's own apartment, which the taskbar needs.
struct Apartment {
    is_entered: bool,
}

impl Apartment {
    fn enter() -> Self {
        // SAFETY: Paired with the call in `drop`, on the same thread.
        let result = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };

        Self {
            is_entered: result.is_ok(),
        }
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        // The taskbar object has to be gone before its apartment is.
        WATCHER.set(None);

        if self.is_entered {
            // SAFETY: Paired with the call in `enter`, on the same thread.
            unsafe { CoUninitialize() };
        }
    }
}
