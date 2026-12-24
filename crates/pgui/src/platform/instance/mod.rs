//! Keeping an application to one copy at a time, and talking to the copy that runs.

#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(not(windows), path = "unix.rs")]
mod system;

use std::path::PathBuf;
use std::time::{Duration, Instant};
use std::{fmt, thread};

pub(crate) use system::Signals;

/// The time another copy gets to open its window before asking it to show it is given up.
const SHOW_PATIENCE: Duration = Duration::from_secs(3);

/// The polling interval while waiting for another copy.
const POLL_INTERVAL: Duration = Duration::from_millis(100);

/// The names that an application is known by to the system and to other copies of itself.
///
/// [`AppIdentity::new`] makes all of them from one identifier. Change single ones when an earlier
/// version of the application used other names, so that both still find each other.
///
/// ```
/// use pgui::AppIdentity;
///
/// let identity = AppIdentity::new("com.example.Notes");
/// assert_eq!(identity.taskbar_id, "com.example.Notes");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppIdentity {
    /// Tells Windows which windows, shortcuts and pinned icons belong together. A shortcut to the
    /// application needs the same one.
    pub taskbar_id: String,

    /// The name of the lock that the running copy holds.
    pub lock: String,

    /// The class of the application's window on Windows, which is how other copies find it.
    pub window_class: String,

    /// The name of the message that asks the running copy to show its window.
    pub show_message: String,

    /// The name of the message that asks the application to quit.
    pub quit_message: String,
}

impl AppIdentity {
    /// The identity of the application that `id` stands for, such as `com.example.Notes`.
    pub fn new(id: &str) -> Self {
        Self {
            taskbar_id: id.to_owned(),
            lock: format!("{id}.SingleInstance"),
            window_class: format!("{id}.Window"),
            show_message: format!("{id}.Show"),
            quit_message: format!("{id}.Quit"),
        }
    }
}

/// Whether this copy of an application is the only one. The answer of [`SingleInstance::claim`].
#[derive(Debug)]
pub enum Claim {
    /// No other copy runs. None can start until the [`SingleInstance`] is gone.
    First(SingleInstance),

    /// This one runs already.
    Taken(RunningCopy),
}

/// The proof that this is the only running copy of an application.
///
/// Hand it to [`AppOptions::with_instance`](crate::AppOptions::with_instance). The window then
/// comes to the front when someone starts the application again.
///
/// ```no_run
/// use pgui::prelude::*;
/// use pgui::{AppIdentity, Claim, SingleInstance};
///
/// struct Notes;
///
/// impl App for Notes {
///     fn ui(&mut self, ui: &mut Ui<'_>, _app: &mut AppContext<'_>) {
///         ui.label("There is only one of me.");
///     }
/// }
///
/// fn main() -> pgui::Result<()> {
///     let instance = match SingleInstance::claim(AppIdentity::new("com.example.Notes")) {
///         Claim::First(instance) => instance,
///         Claim::Taken(running) => {
///             running.show();
///             return Ok(());
///         }
///     };
///
///     pgui::run(AppOptions::new("Notes").with_instance(instance), |_app| Notes)
/// }
/// ```
pub struct SingleInstance {
    identity: AppIdentity,

    /// Other copies are kept out for as long as this is alive.
    _lock: system::Lock,
}

impl SingleInstance {
    /// Finds out whether another copy with this identity runs, and keeps others out if not.
    pub fn claim(identity: AppIdentity) -> Claim {
        match system::Lock::take(&identity) {
            Some(lock) => Claim::First(Self {
                identity,
                _lock: lock,
            }),
            None => Claim::Taken(RunningCopy { identity }),
        }
    }

    /// The names that copies find each other by.
    pub fn identity(&self) -> &AppIdentity {
        &self.identity
    }
}

impl fmt::Debug for SingleInstance {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SingleInstance")
            .field("identity", &self.identity)
            .finish_non_exhaustive()
    }
}

/// Another copy of an application that runs on this computer.
#[derive(Debug, Clone)]
pub struct RunningCopy {
    identity: AppIdentity,
}

impl RunningCopy {
    /// The running copy with this identity, unless it is this one or there is none.
    pub fn find(identity: &AppIdentity) -> Option<Self> {
        system::is_running(identity).then(|| Self {
            identity: identity.clone(),
        })
    }

    /// Has the copy bring its window to the front. One that has only just started gets a moment to
    /// open it. Returns whether it was told.
    pub fn show(&self) -> bool {
        wait_until(SHOW_PATIENCE, || system::ask_to_show(&self.identity))
    }

    /// The program the copy was started from, where the system tells.
    pub fn program(&self) -> Option<PathBuf> {
        system::program_of(&self.identity)
    }

    /// Asks the copy to end and waits for it. It saves its work first, so it can take a moment.
    /// Returns whether it is gone.
    pub fn quit(&self, patience: Duration) -> bool {
        system::quit(&self.identity, patience)
    }
}

/// Asks `is_done` again and again for as long as `patience` lasts. Returns the last answer.
fn wait_until(patience: Duration, mut is_done: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + patience;

    loop {
        if is_done() {
            return true;
        }

        if Instant::now() >= deadline {
            return false;
        }

        thread::sleep(POLL_INTERVAL);
    }
}

/// A request from another program or the system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Signal {
    /// The user started the application again.
    Show,

    /// An installer wants to replace or remove the program.
    Quit,

    /// The user signs out or shuts the computer down, which may end the application any moment.
    #[cfg_attr(not(windows), allow(dead_code, reason = "only Windows asks first"))]
    SessionEnds,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_copy_is_kept_out_until_the_first_is_gone() {
        let identity = AppIdentity::new(&format!("pgui.test.{}", std::process::id()));

        let Claim::First(first) = SingleInstance::claim(identity.clone()) else {
            panic!("nothing else uses this name");
        };

        assert!(matches!(
            SingleInstance::claim(identity.clone()),
            Claim::Taken(_)
        ));

        drop(first);
        assert!(matches!(SingleInstance::claim(identity), Claim::First(_)));
    }

    #[test]
    fn waiting_ends_with_the_last_answer() {
        let mut asked = 0;
        let is_done = wait_until(Duration::from_secs(5), || {
            asked += 1;
            asked == 2
        });

        assert!(is_done);
        assert!(!wait_until(Duration::ZERO, || false));
    }
}
