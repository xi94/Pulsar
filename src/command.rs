//! Commands from the screens to the app.
//!
//! A screen never changes accounts, files or the clipboard itself. It pushes a [`Command`], and
//! the app carries it out once the frame is built. That keeps every side effect in one place, and
//! an action works the same from a card, a menu or a shortcut.

use crate::accounts::AccountId;
use crate::accounts::games::Game;
use crate::accounts::library::AccountDetails;
use crate::settings::{AccountSort, Arrangement, BannerPosition, CustomTheme};

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Command {
    SelectGame(Game),
    ReorderGames(Vec<Game>),

    LogIn {
        account: AccountId,
        game: Game,
    },

    /// Logs in again with the account on the login card.
    RetryLogin,

    /// Closes the login card, and stops the login if it is still going on.
    LeaveLogin,

    /// Opens the system's settings where the user can let Pulsar control the Riot Client.
    OpenPermissionSettings,
    CopyUsername(AccountId),
    CopyPassword(AccountId),
    OpenProfile {
        account: AccountId,
        game: Game,
        site: ProfileSite,
    },

    /// Opens the form of an account of any game.
    EditAccount(AccountId),
    SaveAccount(Box<SavedAccount>, FormPlace),
    DeleteAccounts(Vec<AccountId>),

    /// Puts accounts in this order. Those it does not mention keep their places after them.
    ReorderAccounts(Vec<AccountId>),
    SetSort(AccountSort),
    SetArrangement(Arrangement),
    RefreshRanks(Game),

    /// Shows a part of the game's banner, from 0 for its top to 1 for its bottom, or its usual
    /// part.
    MoveBanner(Game, Option<BannerPosition>),
    ChooseBanner(Game),
    RemoveBanner(Game),

    /// Opens a theme that somebody shared in the editor.
    ImportTheme(SharePlace),
    ExportTheme(Box<CustomTheme>, SharePlace),

    /// Opens the search over all accounts, or closes it.
    ToggleSearch,
    OpenSettings,
    CloseSettings,

    /// Lets the user show where the Riot Client is.
    LocateRiotClient,
    ChangePassword,

    CheckForUpdates,

    /// Downloads and installs the update that was found.
    InstallUpdate,
    CancelUpdate,

    /// Opens the window about Pulsar.
    ShowAbout,

    /// Opens a page about Pulsar in the browser.
    OpenPage(WebPage),
    OpenDataFolder,
    Lock,

    /// Shows the window, for someone who is at the tray.
    OpenPulsar,

    /// Shows the window with what there is to know about an update.
    ShowUpdate,

    /// Opens the window that installs and removes Pulsar.
    OpenSetup,

    /// Has the system start Pulsar when the user signs in, or not.
    StartWithSystem(bool),

    /// Ends Pulsar, even if closing the window only puts it in the tray.
    Quit,
}

/// The contents of a submitted account form.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SavedAccount {
    /// The account that was edited, or nothing for a new one.
    pub(crate) id: Option<AccountId>,

    /// The game a new account belongs to.
    pub(crate) game: Game,

    pub(crate) details: AccountDetails,
}

/// The source or destination of a shared theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SharePlace {
    File,
    Clipboard,
}

/// The place where an account form was filled in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FormPlace {
    Window,
    TrayMenu,
}

/// A page about Pulsar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WebPage {
    Repository,

    /// The page to download the newest version from, with what is new in it.
    NewestRelease,
}

/// A website with a page for every player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProfileSite {
    OpGg,
    Dpm,
}

/// The commands of one frame, oldest first.
#[derive(Debug, Default)]
pub(crate) struct Commands {
    queue: Vec<Command>,
}

impl Commands {
    pub(crate) fn push(&mut self, command: Command) {
        self.queue.push(command);
    }

    pub(crate) fn extend(&mut self, commands: impl IntoIterator<Item = Command>) {
        self.queue.extend(commands);
    }

    pub(crate) fn take(&mut self) -> Vec<Command> {
        std::mem::take(&mut self.queue)
    }
}
