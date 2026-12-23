//! The client's page: seeing what it shows, filling in the form and pressing its buttons.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::UI::Accessibility::{
    UIA_ButtonControlTypeId, UIA_EditControlTypeId, UIA_ToolTipControlTypeId,
};
use zeroize::Zeroizing;

use super::Shared;
use super::automation::{Automation, Button, Element};
use super::background::wait_unless_cancelled;
use super::keyboard;
use super::window::{self, Window};
use crate::arrow::{Bounds, FormButton, find_sign_in_arrow};
use crate::watch::ClientView;

const USERNAME_FIELD: &str = "USERNAME";
const PASSWORD_FIELD: &str = "PASSWORD";
const PLAY_BUTTON: &str = "Play";
const UPDATE_BUTTON_START: &str = "Update";
const LOGIN_ERROR: &str = "Login error";

/// How long the page of a window is used before it is looked up again.
const PAGE_LIFETIME: Duration = Duration::from_secs(2);

const FOCUS_PATIENCE: Duration = Duration::from_millis(500);
const FOCUS_POLL: Duration = Duration::from_millis(20);

/// How long the arrow may take to become enabled after the form was filled in.
const ARROW_PATIENCE: Duration = Duration::from_secs(5);
const ARROW_POLL: Duration = Duration::from_millis(50);

/// How long the form may take to react to a press before it counts as lost.
const PRESS_PATIENCE: Duration = Duration::from_millis(2500);
const PRESS_POLL: Duration = Duration::from_millis(40);
const MAX_PRESSES: u32 = 3;

type Job = Box<dyn FnOnce(&mut Reader) + Send>;

/// The client's page, on a thread of its own that can be left behind when the client is stuck.
///
/// Dropping it ends the thread after what it is doing, without waiting for that.
pub(super) struct Page {
    shared: Arc<Shared>,
    jobs: Sender<Job>,
}

impl Page {
    /// Starts UI Automation, which only fails when Windows itself is in trouble.
    pub(super) fn open(shared: &Arc<Shared>) -> windows::core::Result<Self> {
        let (jobs, waiting) = mpsc::channel::<Job>();
        let (sender, opened) = mpsc::channel();

        let for_thread = Arc::clone(shared);
        thread::Builder::new()
            .name("riot client page".to_owned())
            .spawn(move || {
                let mut reader = match Automation::new() {
                    Ok(automation) => Reader::new(automation, for_thread),
                    Err(error) => {
                        let _ = sender.send(Err(error));
                        return;
                    }
                };

                let _ = sender.send(Ok(()));
                for job in waiting {
                    job(&mut reader);
                }
            })?;

        // The thread always answers, since nothing it does until then involves the client.
        if let Ok(opened) = opened.recv() {
            opened?;
        }

        Ok(Self {
            shared: Arc::clone(shared),
            jobs,
        })
    }

    pub(super) fn look(&self) -> ClientView {
        self.ask(Reader::look).unwrap_or_default()
    }

    pub(super) fn fill_and_submit(&self, username: &str, password: &str) -> bool {
        let username = username.to_owned();
        let password = Zeroizing::new(password.to_owned());

        self.ask(move |reader| reader.fill_and_submit(&username, &password))
            .unwrap_or_default()
    }

    pub(super) fn press_play(&self) {
        self.ask(Reader::press_play);
    }

    /// Empties the password field if what is in it was never sent. A client that is stuck gets this
    /// done later, so nobody waits longer than `patience`.
    pub(super) fn clear_password(&self, patience: Duration) {
        let (sender, cleared) = mpsc::channel();
        let job = move |reader: &mut Reader| {
            reader.clear_password();
            let _ = sender.send(());
        };

        if self.jobs.send(Box::new(job)).is_err() {
            return;
        }

        if cleared.recv_timeout(patience) == Err(RecvTimeoutError::Timeout) {
            tracing::warn!("the client is stuck, so its password field may not be empty yet");
        }
    }

    /// Has the thread do something, and waits for it unless the login is cancelled.
    fn ask<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut Reader) -> T + Send + 'static,
    ) -> Option<T> {
        if self.shared.cancel.is_cancelled() {
            return None;
        }

        let (sender, answer) = mpsc::channel();
        let job = move |reader: &mut Reader| {
            let _ = sender.send(work(reader));
        };

        self.jobs.send(Box::new(job)).ok()?;

        wait_unless_cancelled(&self.shared.cancel, &answer)
    }
}

/// The two fields of the sign-in form.
struct Fields {
    username: Element,
    password: Element,

    /// Whether they have the names that they have in English.
    are_named: bool,
}

/// Does the actual reading. It never leaves its thread.
struct Reader {
    automation: Automation,
    shared: Arc<Shared>,
    page: Option<KnownPage>,
}

/// The page that was found last.
struct KnownPage {
    window: Window,
    page: Element,
    found: Instant,
}

impl Reader {
    fn new(automation: Automation, shared: Arc<Shared>) -> Self {
        Self {
            automation,
            shared,
            page: None,
        }
    }

    // ---- Seeing what is there -----------------------------------------------------------------

    fn look(&mut self) -> ClientView {
        let Some(page) = self.current_page() else {
            return ClientView::default();
        };

        if let Some(fields) = self.fields(&page) {
            return ClientView {
                window_shown: true,
                login_form_shown: true,
                login_error: self.login_error(&page, fields.are_named),
                ..ClientView::default()
            };
        }

        let play = self.play_button(&page);
        ClientView {
            window_shown: true,
            play_shown: play.is_some(),
            play_enabled: play.as_ref().is_some_and(Element::is_enabled),
            update_shown: play.is_none()
                && self.automation.buttons(&page).iter().any(is_update_button),
            ..ClientView::default()
        }
    }

    fn current_page(&mut self) -> Option<Element> {
        let window = self.client_window()?;

        let known = self
            .page
            .as_ref()
            .filter(|known| known.window == window && known.found.elapsed() < PAGE_LIFETIME);

        if let Some(known) = known {
            return Some(known.page.clone());
        }

        self.page = self.automation.page_of(window).map(|page| KnownPage {
            window,
            page,
            found: Instant::now(),
        });

        self.page.as_ref().map(|known| known.page.clone())
    }

    fn client_window(&self) -> Option<Window> {
        window::of_client_or(self.shared.launched_process())
    }

    fn fields(&self, page: &Element) -> Option<Fields> {
        let named = |name| {
            self.automation
                .find_named_of(page, name, UIA_EditControlTypeId)
        };

        if let Some(username) = named(USERNAME_FIELD)
            && let Some(password) = named(PASSWORD_FIELD)
        {
            return Some(Fields {
                username,
                password,
                are_named: true,
            });
        }

        // The names differ in other languages, but there is always one field that hides its text.
        let password = self.automation.find_field(page, true)?;
        let username = self.automation.find_field(page, false)?;
        Some(Fields {
            username,
            password,
            are_named: false,
        })
    }

    /// What the form says went wrong, which is empty when its words can't be read.
    fn login_error(&self, page: &Element, is_english: bool) -> Option<String> {
        let tooltip = || {
            self.automation
                .find_named_of(page, LOGIN_ERROR, UIA_ToolTipControlTypeId)
        };

        let error = match self.automation.find_named(page, LOGIN_ERROR) {
            Some(named) => tooltip().unwrap_or(named),

            // In other languages it has another name, but it is the only tooltip on the form.
            None if !is_english => self.automation.find_of(page, UIA_ToolTipControlTypeId)?,
            None => return None,
        };

        Some(self.automation.text_inside(&error, LOGIN_ERROR))
    }

    fn play_button(&self, page: &Element) -> Option<Element> {
        self.automation
            .find_named_of(page, PLAY_BUTTON, UIA_ButtonControlTypeId)
    }

    // ---- The form -----------------------------------------------------------------------------

    fn fill_and_submit(&mut self, username: &str, password: &str) -> bool {
        let form = self
            .current_page()
            .and_then(|page| self.fields(&page).map(|fields| (page, fields)));

        let Some((page, fields)) = form else {
            tracing::warn!("the form went away before it was filled in");
            return false;
        };

        let is_submitted = self.fill_and_submit_fields(&page, &fields, username, password);

        // Nobody waits for this anymore after a cancel, so the password has to go from here.
        if self.should_stop() && self.shared.password_unsent.load(Ordering::Acquire) {
            self.empty(&fields.password);
        }

        is_submitted
    }

    fn fill_and_submit_fields(
        &self,
        page: &Element,
        fields: &Fields,
        username: &str,
        password: &str,
    ) -> bool {
        let before = form_buttons(&self.automation.buttons(page));

        if self.should_stop() || !self.fill(&fields.username, username) {
            return false;
        }

        if self.should_stop() {
            return false;
        }

        self.shared.password_unsent.store(true, Ordering::Release);
        if !self.fill(&fields.password, password) {
            return false;
        }

        self.press_arrow(page, &fields.password, &before) || self.submit_with_enter(fields)
    }

    fn fill(&self, field: &Element, text: &str) -> bool {
        self.shared.hiding.note_own_action();

        let Err(error) = field.set_text(text) else {
            return true;
        };

        tracing::info!(%error, "a field of the form doesn't take text directly");

        if self.shared.hiding.is_active() {
            tracing::warn!("nothing is typed into a hidden client, so the form stays empty");
            return false;
        }

        self.bring_to_front(field) && keyboard::type_text(text)
    }

    /// Presses the arrow until the form reacts. That needs no focus, so nothing can end up in
    /// another window.
    fn press_arrow(&self, page: &Element, password: &Element, before: &[FormButton]) -> bool {
        let Some(password_box) = password.bounds() else {
            return false;
        };

        for press in 1..=MAX_PRESSES {
            let Some(arrow) = self.wait_for_arrow(page, password_box, before) else {
                tracing::warn!("the sign-in arrow never became enabled");
                return false;
            };

            let had_error = self.has_named_error(page);
            if self.should_stop() {
                return false;
            }

            self.shared.hiding.note_own_action();
            if let Err(error) = arrow.press() {
                tracing::warn!(press, %error, "the sign-in arrow could not be pressed");
                continue;
            }

            self.shared.password_unsent.store(false, Ordering::Release);

            if self.has_taken_press(page, had_error) {
                tracing::info!(press, "the form was submitted with its arrow");
                return true;
            }

            tracing::info!(press, "the form did not react to its arrow");
        }

        false
    }

    fn wait_for_arrow(
        &self,
        page: &Element,
        password_box: Bounds,
        before: &[FormButton],
    ) -> Option<Element> {
        let deadline = Instant::now() + ARROW_PATIENCE;

        while Instant::now() < deadline && !self.should_stop() {
            let mut buttons = self.automation.buttons(page);
            if let Some(arrow) = find_sign_in_arrow(before, &form_buttons(&buttons), password_box) {
                return Some(buttons.swap_remove(arrow).element);
            }

            thread::sleep(ARROW_POLL);
        }

        None
    }

    /// Whether the form starts to load, which hides the password field, or shows a new error.
    fn has_taken_press(&self, page: &Element, had_error: bool) -> bool {
        let deadline = Instant::now() + PRESS_PATIENCE;

        while Instant::now() < deadline && !self.should_stop() {
            if self.automation.find_field(page, true).is_none() {
                return true;
            }

            if !had_error && self.has_named_error(page) {
                return true;
            }

            thread::sleep(PRESS_POLL);
        }

        false
    }

    fn has_named_error(&self, page: &Element) -> bool {
        self.automation.find_named(page, LOGIN_ERROR).is_some()
    }

    fn submit_with_enter(&self, fields: &Fields) -> bool {
        if self.should_stop() {
            return false;
        }

        if self.shared.hiding.is_active() {
            tracing::warn!("Enter is not pressed in a hidden client");
            return false;
        }

        if !self.bring_to_front(&fields.password) {
            tracing::warn!("Enter is not pressed, since the client is not in front");
            return false;
        }

        tracing::info!("submitting the form with Enter");
        let is_submitted = keyboard::press_enter();
        self.shared
            .password_unsent
            .store(!is_submitted, Ordering::Release);

        is_submitted
    }

    /// Gives the keyboard to a field of the client. Returns whether the client really is in front.
    fn bring_to_front(&self, field: &Element) -> bool {
        let Some(window) = self.client_window() else {
            return false;
        };

        let is_in_front = || Window::in_front() == Some(window);

        if !is_in_front() || !field.has_focus() {
            window.activate(true);
            if let Err(error) = field.focus() {
                tracing::debug!(%error, "the field did not take the keyboard");
            }

            let deadline = Instant::now() + FOCUS_PATIENCE;
            while !field.has_focus() && Instant::now() < deadline {
                thread::sleep(FOCUS_POLL);
            }
        }

        is_in_front() && !self.should_stop()
    }

    fn clear_password(&mut self) {
        if !self.shared.password_unsent.load(Ordering::Acquire) {
            return;
        }

        let password = self
            .current_page()
            .and_then(|page| self.automation.find_field(&page, true));

        if let Some(password) = password {
            self.empty(&password);
        }
    }

    fn empty(&self, password: &Element) {
        match password.set_text("") {
            Ok(()) => {
                self.shared.password_unsent.store(false, Ordering::Release);
                tracing::info!("emptied the password field");
            }
            Err(error) => tracing::warn!(%error, "could not empty the password field"),
        }
    }

    // ---- Play ---------------------------------------------------------------------------------

    fn press_play(&mut self) {
        let play = self.current_page().and_then(|page| self.play_button(&page));
        let Some(play) = play else {
            tracing::info!("Play went away before it could be pressed");
            return;
        };

        self.shared.hiding.note_own_action();
        if let Err(error) = play.press() {
            tracing::warn!(%error, "Play could not be pressed");
        }
    }

    fn should_stop(&self) -> bool {
        self.shared.cancel.is_cancelled() || self.shared.hiding.was_opened_by_user()
    }
}

fn form_buttons(buttons: &[Button]) -> Vec<FormButton> {
    buttons
        .iter()
        .map(|button| FormButton {
            bounds: button.bounds,
            is_named: !button.name.is_empty(),
            is_invokable: button.is_invokable,
            is_enabled: button.is_enabled,
        })
        .collect()
}

fn is_update_button(button: &Button) -> bool {
    let start = button.name.get(..UPDATE_BUTTON_START.len());

    button.is_invokable
        && start.is_some_and(|start| start.eq_ignore_ascii_case(UPDATE_BUTTON_START))
}
