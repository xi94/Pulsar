//! The Riot Client on macOS, used through the system's accessibility interface.
//!
//! The user has to allow that once, and again after every update of the program. The client can't
//! be hidden here, so a login goes on with it shown.

mod accessibility;
mod application;
mod keyboard;
mod processes;

use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication, NSWorkspace};
use objc2_foundation::{NSString, NSURL};

use crate::client::{CancelToken, RiotClient};
use crate::error::{Error, Result};
use crate::form;
use crate::location::{self, DEFAULT_FOLDER, Place};
use crate::product::Product;
use crate::stored_sign_in;
use crate::watch::ClientView;

use self::accessibility::{Element, Page};

const INSTALLS_FILE: &str = "/Users/Shared/Riot Games/RiotClientInstalls.json";
const DEFAULT_BUNDLE: &str = "Riot Client.app";

/// The path of the executable in the client's bundle.
const EXECUTABLE_IN_BUNDLE: &str = "Contents/MacOS/RiotClientServices";

const PERMISSION_SETTINGS: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility";

const WINDOW_POLL: Duration = Duration::from_millis(100);

/// The time the client's window is used before it is looked up again.
const WINDOW_LIFETIME: Duration = Duration::from_secs(2);

const FOCUS_PATIENCE: Duration = Duration::from_millis(500);
const FOCUS_POLL: Duration = Duration::from_millis(20);

/// Whether logins for `product` work on this system, which is so for the games that Riot makes for
/// it.
pub fn supports(product: Product) -> bool {
    matches!(
        product,
        Product::LeagueOfLegends | Product::TeamfightTactics
    )
}

/// Opens the system's settings where the user can let this program control others.
pub fn open_permission_settings() {
    let url = NSURL::URLWithString(&NSString::from_str(PERMISSION_SETTINGS));

    let is_opened = url.is_some_and(|url| NSWorkspace::sharedWorkspace().openURL(&url));
    if !is_opened {
        tracing::warn!("could not open the settings for the Accessibility permission");
    }
}

/// Shows a client that an earlier run hid and never showed again. Nothing is ever hidden on macOS.
pub fn show_forgotten_client() {}

/// The Riot Client during one login.
pub(crate) struct Client {
    cancel: CancelToken,

    /// The process that has the client's window.
    process: Option<libc::pid_t>,
    application: Option<Element>,
    window: Option<KnownWindow>,
}

/// The window that was found last.
struct KnownWindow {
    window: Element,
    found: Instant,
}

impl Client {
    pub(crate) fn new(cancel: CancelToken) -> Self {
        Self {
            cancel,
            process: None,
            application: None,
            window: None,
        }
    }

    /// Reads what is in the client's window, unless there is none.
    fn read_page(&mut self) -> Option<Page> {
        let window = self.current_window()?;
        Some(window.read(&self.cancel))
    }

    fn current_window(&mut self) -> Option<Element> {
        if let Some(known) = &self.window
            && known.found.elapsed() < WINDOW_LIFETIME
        {
            return Some(known.window.clone());
        }

        self.window = self
            .application
            .as_ref()?
            .window()
            .map(|window| KnownWindow {
                window,
                found: Instant::now(),
            });

        self.window.as_ref().map(|known| known.window.clone())
    }

    /// Waits until the client has a window, however long a slow computer needs for it.
    fn wait_for_window(&self) -> Option<libc::pid_t> {
        while !self.cancel.is_cancelled() {
            let process = processes::with_client_window();
            if process.is_some() {
                return process;
            }

            thread::sleep(WINDOW_POLL);
        }

        None
    }

    fn fill(&self, process: libc::pid_t, field: &Element, text: &str) {
        if field.set_text(text) {
            return;
        }

        tracing::info!("a field of the form doesn't take text directly, so it is typed");
        self.focus(field);
        keyboard::type_text(process, text);
    }

    fn focus(&self, field: &Element) {
        field.focus();

        let deadline = Instant::now() + FOCUS_PATIENCE;
        while !field.has_focus() && Instant::now() < deadline && !self.cancel.is_cancelled() {
            thread::sleep(FOCUS_POLL);
        }
    }

    fn submit(&self, process: libc::pid_t, page: &Page, password: &Element) {
        let button = form::find_sign_in_button(&page.nodes).map(|place| &page.elements[place]);
        if button.is_some_and(|button| button.is_enabled() && button.press()) {
            tracing::info!("the form was submitted with its button");
            return;
        }

        // The key goes straight to the client, so it can't end up in another program.
        self.focus(password);
        tracing::info!(
            has_focus = password.has_focus(),
            "submitting the form with Return"
        );

        keyboard::press_return(process);
    }
}

impl RiotClient for Client {
    /// Asks macOS, which also puts this program on the list in the settings. The permission only
    /// counts for one exact build, so after an update it looks as if it was given while it wasn't.
    fn is_permitted(&mut self) -> bool {
        accessibility::ask_for_permission()
    }

    fn running_game(&mut self) -> Option<Product> {
        processes::played_game()
    }

    fn find(&mut self, remembered: Option<&Path>) -> Option<PathBuf> {
        const PLACES: [Place; 4] = [
            ("installs file", || {
                location::in_installs_file(Path::new(INSTALLS_FILE))
            }),
            ("known applications", application::installed),
            ("running programs", processes::client_executables),
            ("default folder", || {
                let bundle = Path::new(DEFAULT_FOLDER).join(DEFAULT_BUNDLE);
                vec![bundle.join(EXECUTABLE_IN_BUNDLE)]
            }),
        ];

        location::find(remembered, &PLACES)
    }

    fn quit(&mut self) {
        processes::end_client(&self.cancel);
    }

    fn forget_sign_in(&mut self) {
        stored_sign_in::forget_of_this_user();
    }

    /// Lets macOS start the client as a program of its own. Otherwise the client's questions for
    /// permissions would come in the name of this program.
    fn launch(&mut self, executable: &Path, product: Product) -> Result<()> {
        let product = product.launch_name();
        let arguments = [
            &format!("--launch-product={product}"),
            "--launch-patchline=live",
        ];

        let process = application::open(executable, &arguments).map_err(Error::NotLaunched)?;
        tracing::info!(product, process, "started the client");
        Ok(())
    }

    fn bring_to_front(&mut self) {
        self.process = self.wait_for_window();

        let application = self
            .process
            .and_then(NSRunningApplication::runningApplicationWithProcessIdentifier);

        if let Some(application) = application {
            application.activateWithOptions(NSApplicationActivationOptions::ActivateAllWindows);
        }
    }

    fn connect(&mut self) -> Result<()> {
        if !accessibility::is_permitted() {
            return Err(Error::PermissionMissing);
        }

        let process = self
            .process
            .or_else(processes::with_client_window)
            .ok_or_else(|| {
                let error = io::Error::new(io::ErrorKind::NotFound, "the client has no window");
                Error::AutomationUnavailable(error.into())
            })?;

        self.process = Some(process);
        self.application = Some(Element::of_application(process));
        Ok(())
    }

    fn disconnect(&mut self) {
        self.window = None;
        self.application = None;
    }

    fn look(&mut self) -> ClientView {
        let Some(page) = self.read_page() else {
            return ClientView::default();
        };

        form::view_of(&page.nodes, |place| page.elements[place].is_enabled())
    }

    fn fill_and_submit(&mut self, username: &str, password: &str) -> bool {
        let Some(process) = self.process else {
            return false;
        };

        let form = self
            .read_page()
            .and_then(|page| form::find_fields(&page.nodes).map(|fields| (page, fields)));

        let Some((page, fields)) = form else {
            tracing::warn!("the form went away before it was filled in");
            return false;
        };

        let username_field = &page.elements[fields.username];
        let password_field = &page.elements[fields.password];

        self.fill(process, username_field, username);
        if self.cancel.is_cancelled() {
            return false;
        }

        self.fill(process, password_field, password);
        if self.cancel.is_cancelled() {
            password_field.set_text("");
            return false;
        }

        self.submit(process, &page, password_field);
        true
    }

    fn press_play(&mut self) {
        let is_pressed = self.read_page().is_some_and(|page| {
            form::find_play_button(&page.nodes).is_some_and(|place| page.elements[place].press())
        });

        if !is_pressed {
            tracing::warn!("Play could not be pressed");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_games_that_exist_for_macos_are_supported() {
        assert!(supports(Product::LeagueOfLegends));
        assert!(supports(Product::TeamfightTactics));
        assert!(!supports(Product::Valorant));
    }
}
