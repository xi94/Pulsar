//! Tests against a stand-in for the client: a program with the client's name and window class, the
//! fields and buttons of its form, and a Play button.
//!
//! They open windows and use whatever looks like the client, so they only run when asked for, and
//! never while the real client is open:
//!
//! ```text
//! cargo test -p riot-client -- --ignored --test-threads=1 stand_in
//! ```

use std::cell::Cell;
use std::fs;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EN_CHANGE, ES_PASSWORD,
    GetMessageW, GetWindowTextLengthW, GetWindowTextW, KillTimer, MSG, RegisterClassW,
    SW_SHOWNOACTIVATE, SendMessageW, SetTimer, ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE,
    WM_COMMAND, WM_SETTEXT, WM_TIMER, WNDCLASSW, WS_CHILD, WS_EX_LAYERED, WS_EX_TOOLWINDOW,
    WS_EX_TRANSPARENT, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};
use windows::core::{PCWSTR, w};

use super::*;
use crate::location::EXECUTABLE_NAME;

const USERNAME: &str = "ada";
const PASSWORD: &str = "pässword 🔑";

/// Set for the process that plays the client.
const PLAYS_CLIENT: &str = "RIOT_LOGIN_PLAYS_CLIENT";

const PATIENCE: Duration = Duration::from_secs(10);

/// The running stand-in, which ends together with its test.
struct StandIn {
    process: Child,
    folder: PathBuf,
}

impl StandIn {
    fn start(test: &str) -> Self {
        assert!(
            processes::ids_of(&CLIENT_PROGRAMS).is_empty(),
            "the real client is open, and these tests would use it"
        );

        // The client is recognised by the name of its program, so this test gets that name.
        let folder =
            std::env::temp_dir().join(format!("riot-client-{test}-{}", std::process::id()));

        fs::create_dir_all(&folder).expect("the folder can be created");
        let program = folder.join("Riot Client.exe");
        let own_program = std::env::current_exe().expect("a test has an executable");
        fs::copy(own_program, &program).expect("the program can be copied");

        let process = Command::new(&program)
            .args(["--ignored", "--exact", "system::tests::play_the_client"])
            .env(PLAYS_CLIENT, "1")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("the stand-in starts");

        let stand_in = Self { process, folder };

        wait_until("its window opens", || window::main_of_client().is_some());
        stand_in
    }
}

impl Drop for StandIn {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn wait_until(what: &str, mut is_so: impl FnMut() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !is_so() {
        assert!(Instant::now() < deadline, "waited in vain until {what}");
        thread::sleep(Duration::from_millis(20));
    }
}

fn connected() -> Client {
    let mut client = Client::new(CancelToken::default());
    client.connect().expect("UI Automation starts");
    client
}

fn is_see_through(window: Window) -> bool {
    let bits = (WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW).0 as isize;
    invisible::style_of(window) & bits == bits && invisible::alpha_of(window) == Some(0)
}

fn sign_in_and_play(client: &mut Client) {
    wait_until("the form is there", || client.look().login_form_shown);
    assert_eq!(client.look().login_error, None);

    assert!(client.fill_and_submit(USERNAME, "wrong"));
    wait_until("the error is there", || client.look().login_error.is_some());

    assert!(client.fill_and_submit(USERNAME, PASSWORD));
    assert!(!client.shared.password_unsent.load(Ordering::Acquire));
    wait_until("Play is there", || client.look().play_enabled);

    client.press_play();
    wait_until("Play was pressed", || !client.look().play_shown);
}

#[test]
#[ignore = "opens windows"]
fn stand_in_is_signed_in_while_it_is_shown() {
    let _stand_in = StandIn::start("shown");
    sign_in_and_play(&mut connected());
}

#[test]
#[ignore = "opens windows"]
fn stand_in_is_signed_in_while_it_is_hidden() {
    let _stand_in = StandIn::start("hidden");
    let window = window::main_of_client().expect("the stand-in is open");
    let style = invisible::style_of(window);

    let mut client = connected();
    assert!(client.hide(true));
    assert!(client.is_hidden());
    assert!(is_see_through(window));

    client.show_progress("Signing in");
    client.watch_for_user();
    sign_in_and_play(&mut client);
    assert!(is_see_through(window));
    assert!(!client.was_opened_by_user());

    client.hand_back(HandBack::Minimized);
    assert!(!client.is_hidden());
    assert!(window.is_minimized());
    assert_eq!(invisible::style_of(window), style);
}

#[test]
#[ignore = "opens windows"]
fn stand_in_that_opens_later_is_hidden_until_the_user_starts_it_again() {
    let mut client = Client::new(CancelToken::default());
    assert!(client.hide(false));

    let stand_in = StandIn::start("later");
    let window = window::main_of_client().expect("the stand-in is open");
    wait_until("it is hidden", || is_see_through(window));
    assert_ne!(Window::in_front(), Some(window));

    client.watch_for_user();
    assert!(!client.was_opened_by_user());

    // Any program will do, as long as it has the launcher's name and runs for a while.
    let launcher = stand_in.folder.join(EXECUTABLE_NAME);
    fs::copy(r"C:\Windows\System32\PING.EXE", &launcher).expect("the program can be copied");
    let mut launcher = Command::new(launcher)
        .args(["-n", "10", "127.0.0.1"])
        .stdout(Stdio::null())
        .spawn()
        .expect("the launcher starts");

    wait_until("the user is noticed", || client.was_opened_by_user());
    wait_until("it is shown", || !is_see_through(window));
    assert!(!client.is_hidden());
    assert!(window.is_visible() && !window.is_minimized());

    let _ = launcher.kill();
    let _ = launcher.wait();
}

#[test]
#[ignore = "opens windows"]
fn stand_in_is_shown_again_when_the_login_is_dropped() {
    let _stand_in = StandIn::start("dropped");
    let window = window::main_of_client().expect("the stand-in is open");
    let style = invisible::style_of(window);

    let mut client = Client::new(CancelToken::default());
    assert!(client.hide(false));
    assert!(!Client::new(CancelToken::default()).hide(false));
    drop(client);

    assert_eq!(invisible::style_of(window), style);
    assert!(window.is_visible() && !window.is_minimized());
}

#[test]
#[ignore = "opens windows"]
fn stand_in_that_was_forgotten_is_shown_again() {
    let _stand_in = StandIn::start("forgotten");
    let window = window::main_of_client().expect("the stand-in is open");
    let style = invisible::style_of(window);

    // Hidden by a program that then went away without a word.
    invisible::InvisibleWindow::hide(window, None);
    assert!(is_see_through(window));

    show_forgotten_client();
    assert_eq!(invisible::style_of(window), style);
    assert!(window.is_visible());

    // And by one that crashed.
    invisible::InvisibleWindow::hide(window, None);
    invisible::show_after_crash();
    assert_eq!(invisible::style_of(window), style);
    assert!(window.is_visible());
}

#[test]
#[ignore = "opens windows"]
fn stand_in_keeps_no_password_that_was_never_sent() {
    let _stand_in = StandIn::start("unsent");
    let mut client = connected();
    wait_until("the form is there", || client.look().login_form_shown);

    // Without a username the arrow stays disabled, so the password can't be sent.
    let page = client.page.as_ref().expect("the client is connected");
    let shared = Arc::clone(&client.shared);
    let submitting = thread::scope(|scope| {
        let submitting = scope.spawn(|| page_submits(page));
        wait_until("the password is typed", || {
            shared.password_unsent.load(Ordering::Acquire)
        });

        thread::sleep(Duration::from_millis(300));
        shared.cancel.cancel();
        submitting.join().expect("submitting doesn't panic")
    });

    assert!(!submitting);

    wait_until("the password is gone", || {
        !shared.password_unsent.load(Ordering::Acquire)
    });

    client.hand_back(HandBack::Shown);
}

fn page_submits(page: &Page) -> bool {
    page.fill_and_submit("", PASSWORD)
}

// ---- The stand-in itself ----------------------------------------------------------------------

/// Not a test of its own: the stand-in runs this until it is ended.
#[test]
#[ignore = "only for the program that plays the client"]
fn play_the_client() {
    if std::env::var_os(PLAYS_CLIENT).is_none() {
        return;
    }

    // SAFETY: Plain calls with texts that are constants, all on this one thread.
    unsafe {
        let class = WNDCLASSW {
            lpfnWndProc: Some(on_message),
            lpszClassName: w!("Chrome_WidgetWin_1"),
            ..Default::default()
        };

        assert_ne!(RegisterClassW(&raw const class), 0);

        let window = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class.lpszClassName,
            w!("Stand-in for the Riot Client"),
            WS_OVERLAPPEDWINDOW,
            40,
            40,
            420,
            320,
            None,
            None,
            None,
            None,
        )
        .expect("the window can be made");

        FORM.set(Some(Form::on(window)));
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);

        let mut message = MSG::default();
        while GetMessageW(&raw mut message, None, 0, 0).0 > 0 {
            DispatchMessageW(&raw const message);
        }
    }
}

thread_local! {
    static FORM: Cell<Option<Form>> = const { Cell::new(None) };
    static PLAY: Cell<Option<HWND>> = const { Cell::new(None) };
}

#[derive(Clone, Copy)]
struct Form {
    username: HWND,
    password: HWND,
    arrow: HWND,
    error: HWND,
}

impl Form {
    fn on(window: HWND) -> Self {
        let plain = WINDOW_STYLE(0);

        control(window, w!("STATIC"), w!("USERNAME"), plain, 20);
        let username = control(window, w!("EDIT"), w!(""), plain, 40);
        control(window, w!("STATIC"), w!("PASSWORD"), plain, 70);
        let password = control(
            window,
            w!("EDIT"),
            w!(""),
            WINDOW_STYLE(ES_PASSWORD as u32),
            90,
        );

        control(window, w!("BUTTON"), w!("Stay signed in"), plain, 120);
        let arrow = control(window, w!("BUTTON"), w!(""), plain, 160);
        let error = control(window, w!("STATIC"), w!(""), plain, 200);

        // SAFETY: The arrow was just made.
        let _ = unsafe { EnableWindow(arrow, false) };
        Self {
            username,
            password,
            arrow,
            error,
        }
    }

    fn close(self) {
        for control in [self.username, self.password, self.arrow, self.error] {
            // SAFETY: The form is only closed once, on the thread that made it.
            let _ = unsafe { DestroyWindow(control) };
        }
    }
}

fn control(window: HWND, class: PCWSTR, text: PCWSTR, style: WINDOW_STYLE, top: i32) -> HWND {
    // SAFETY: The window belongs to this thread, and both texts are constants.
    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class,
            text,
            WS_CHILD | WS_VISIBLE | style,
            20,
            top,
            200,
            20,
            Some(window),
            None,
            None,
            None,
        )
    }
    .expect("the control can be made")
}

fn text_of(control: HWND) -> String {
    // SAFETY: The buffer has room for the text and the zero at its end.
    unsafe {
        let mut text = vec![0; GetWindowTextLengthW(control) as usize + 1];
        GetWindowTextW(control, &mut text);
        processes::text_until_zero(&text)
    }
}

unsafe extern "system" fn on_message(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    const ANSWER_MS: u32 = 300;

    let sender = HWND(lparam.0 as *mut _);
    let notification = (wparam.0 >> 16) as u32;

    // SAFETY: Plain calls for controls that belong to this thread.
    unsafe {
        if message == WM_COMMAND
            && let Some(form) = FORM.get()
        {
            if notification == EN_CHANGE {
                let is_filled = [form.username, form.password]
                    .into_iter()
                    .all(|field| GetWindowTextLengthW(field) > 0);

                let _ = EnableWindow(form.arrow, is_filled);
            } else if sender == form.arrow {
                let is_right =
                    text_of(form.username) == USERNAME && text_of(form.password) == PASSWORD;

                if is_right {
                    FORM.set(None);
                    form.close();
                    SetTimer(Some(window), 1, ANSWER_MS, None);
                } else {
                    let error = w!("Login error");
                    SendMessageW(
                        form.error,
                        WM_SETTEXT,
                        None,
                        Some(LPARAM(error.as_ptr() as isize)),
                    );
                }
            }
        } else if message == WM_COMMAND && PLAY.get() == Some(sender) {
            PLAY.set(None);
            let _ = DestroyWindow(sender);
        } else if message == WM_TIMER && PLAY.get().is_none() {
            let _ = KillTimer(Some(window), 1);
            let play = control(window, w!("BUTTON"), w!("Play"), WINDOW_STYLE(0), 40);
            PLAY.set(Some(play));
        }

        DefWindowProcW(window, message, wparam, lparam)
    }
}
