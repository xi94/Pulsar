//! The Riot Client on Windows, used through UI Automation.

#![expect(
    unsafe_code,
    reason = "using the windows of another program takes the functions of Windows"
)]

mod automation;
mod background;
mod hiding;
mod install;
mod invisible;
mod keyboard;
mod live_view;
mod page;
mod processes;
mod window;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::thread;
use std::time::Duration;

use crate::client::{CancelToken, HandBack, RiotClient};
use crate::error::{Error, Result};
use crate::product::Product;
use crate::stored_sign_in;
use crate::watch::ClientView;

use self::background::run_unless_cancelled;
use self::hiding::{Hiding, HidingState};
use self::page::Page;
use self::window::Window;

/// Everything that has to end before the client starts anew.
const CLIENT_PROGRAMS: [&str; 7] = [
    "Riot Client.exe",
    "RiotClientServices.exe",
    "RiotClientUx.exe",
    "RiotClientUxRender.exe",
    "LeagueClient.exe",
    "LeagueClientUx.exe",
    "LoR.exe",
];

/// Games that would be lost if the client was ended.
const PLAYED_GAMES: [(&str, Product); 3] = [
    ("VALORANT-Win64-Shipping.exe", Product::Valorant),
    ("League of Legends.exe", Product::LeagueOfLegends),
    ("TFTClient-Win64-Shipping.exe", Product::TeamfightTactics),
];

/// Programs that only run once a game was started.
const STARTED_GAMES: [&str; 8] = [
    "LeagueClient.exe",
    "LeagueClientUx.exe",
    "League of Legends.exe",
    "VALORANT.exe",
    "VALORANT-Win64-Shipping.exe",
    "TFTClient.exe",
    "TFTClient-Win64-Shipping.exe",
    "LoR.exe",
];

const WINDOW_POLL: Duration = Duration::from_millis(100);

/// The time that handing the client back waits for its password field to be empty.
const CLEAR_PATIENCE: Duration = Duration::from_secs(2);

/// Whether logins for `product` work on this system.
pub fn supports(_product: Product) -> bool {
    true
}

/// Opens the system's settings where the user can let this program control others. Windows needs no
/// permission for that.
pub fn open_permission_settings() {}

/// Shows a client that an earlier run hid and never showed again, such as after a crash.
pub fn show_forgotten_client() {
    invisible::show_forgotten_windows();
}

/// The state shared by the threads of one login.
struct Shared {
    cancel: CancelToken,
    hiding: Arc<HidingState>,

    /// Whether the password field has a password that was never sent.
    password_unsent: AtomicBool,

    /// The process that was started for this login, or zero.
    launched_process: AtomicU32,
}

impl Shared {
    fn launched_process(&self) -> Option<u32> {
        let id = self.launched_process.load(Ordering::Relaxed);
        (id != 0).then_some(id)
    }
}

/// The client that a login uses.
pub(crate) struct Client {
    shared: Arc<Shared>,
    page: Option<Page>,
    hiding: Option<Hiding>,

    /// The games that were running before the client was hidden.
    earlier_games: Vec<u32>,
}

impl Client {
    pub(crate) fn new(cancel: CancelToken) -> Self {
        Self {
            shared: Arc::new(Shared {
                cancel,
                hiding: Arc::default(),
                password_unsent: AtomicBool::new(false),
                launched_process: AtomicU32::new(0),
            }),
            page: None,
            hiding: None,
            earlier_games: Vec::new(),
        }
    }

    fn window(&self) -> Option<Window> {
        window::of_client_or(self.shared.launched_process())
    }

    /// Waits for a window that reacts, which a client that updates itself has very late.
    fn wait_for_window(&self) -> Option<Window> {
        while !self.shared.cancel.is_cancelled() {
            let window = self.window().filter(|window| window.is_responsive());
            if window.is_some() {
                return window;
            }

            thread::sleep(WINDOW_POLL);
        }

        None
    }
}

impl RiotClient for Client {
    fn running_game(&mut self) -> Option<Product> {
        let running = processes::running();

        PLAYED_GAMES
            .into_iter()
            .find(|(program, _)| running.iter().any(|process| process.is_any_of(&[program])))
            .map(|(_, game)| game)
    }

    fn find(&mut self, remembered: Option<&Path>) -> Option<PathBuf> {
        install::find(remembered)
    }

    fn can_be_taken_over(&mut self) -> bool {
        self.window().is_some_and(Window::is_responsive)
    }

    fn quit(&mut self) {
        processes::end_all(&CLIENT_PROGRAMS, &self.shared.cancel);
    }

    fn forget_sign_in(&mut self) {
        stored_sign_in::forget_of_this_user();
    }

    fn launch(&mut self, executable: &Path, product: Product) -> Result<()> {
        let product = product.launch_name();
        let client = Command::new(executable)
            .arg(format!("--launch-product={product}"))
            .arg("--launch-patchline=live")
            .spawn()
            .map_err(Error::NotLaunched)?;

        tracing::info!(product, process = client.id(), "started the client");
        self.shared
            .launched_process
            .store(client.id(), Ordering::Relaxed);

        Ok(())
    }

    fn bring_to_front(&mut self) {
        let Some(window) = self.wait_for_window() else {
            return;
        };

        // Activating a window waits for the client to react to it.
        run_unless_cancelled(&self.shared.cancel, move || window.activate(false));
    }

    fn connect(&mut self) -> Result<()> {
        let page = Page::open(&self.shared)
            .map_err(|error| Error::AutomationUnavailable(Box::new(error)))?;

        self.page = Some(page);
        Ok(())
    }

    fn disconnect(&mut self) {
        self.page = None;
    }

    fn look(&mut self) -> ClientView {
        self.page.as_ref().map_or_default(Page::look)
    }

    fn fill_and_submit(&mut self, username: &str, password: &str) -> bool {
        self.page
            .as_ref()
            .is_some_and(|page| page.fill_and_submit(username, password))
    }

    fn press_play(&mut self) {
        if let Some(page) = &self.page {
            page.press_play();
        }
    }

    fn hide(&mut self, shows_live_view: bool) -> bool {
        self.earlier_games = processes::ids_of(&STARTED_GAMES);
        self.hiding = Hiding::start(&self.shared.hiding, shows_live_view);

        self.hiding.is_some()
    }

    fn is_hidden(&self) -> bool {
        self.shared.hiding.is_active()
    }

    fn watch_for_user(&mut self) {
        if let Some(hiding) = &self.hiding {
            hiding.watch_for_user();
        }
    }

    fn was_opened_by_user(&self) -> bool {
        self.shared.hiding.was_opened_by_user()
    }

    fn has_game_started(&mut self) -> bool {
        processes::ids_of(&STARTED_GAMES)
            .iter()
            .any(|game| !self.earlier_games.contains(game))
    }

    fn show_progress(&mut self, progress: &str) {
        if let Some(hiding) = &self.hiding {
            hiding.show_progress(progress);
        }
    }

    fn hand_back(&mut self, how: HandBack) {
        // Whoever looks at the client next must not find a password in it.
        let has_password = self.shared.password_unsent.load(Ordering::Acquire);
        if how == HandBack::Shown
            && has_password
            && let Some(page) = &self.page
        {
            page.clear_password(CLEAR_PATIENCE);
        }

        if let Some(hiding) = self.hiding.take() {
            hiding.hand_back(how);
        }
    }
}

#[cfg(test)]
mod tests;
