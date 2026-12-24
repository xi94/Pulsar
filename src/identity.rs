//! The names Pulsar goes by on the user's computer.
//!
//! A debug build has names of its own, so that it can be tried out beside the released Pulsar
//! without touching the accounts or anything else that belongs to it.

use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::path::Path;

use pgui::AppIdentity;

use crate::folders;

/// Whether this is a build for users.
pub(crate) const IS_RELEASED: bool = !cfg!(debug_assertions);

/// The name of the window, the data folder and the entry in the list of installed programs.
pub(crate) const NAME: &str = if IS_RELEASED { "Pulsar" } else { "Pulsar Dev" };

/// The address of Pulsar's repository.
pub(crate) const WEBSITE: &str = "https://github.com/xi94/Pulsar";

/// The identity of the application. Every version since the first one uses these names, so they all
/// notice each other.
pub(crate) fn of_app() -> AppIdentity {
    let identity = AppIdentity {
        taskbar_id: "Pulsar.DesktopApp.AccountManager".to_owned(),
        lock: "Pulsar.DesktopApp.SingleInstance".to_owned(),
        window_class: "PulsarDesktopAppWindow".to_owned(),
        show_message: "PulsarDesktopAppActivateExistingInstance".to_owned(),
        quit_message: "PulsarDesktopAppQuitForSetup".to_owned(),
    };

    let identity = if IS_RELEASED {
        identity
    } else {
        with_ending(identity, "Dev")
    };

    match folders::chosen_data_folder() {
        Some(folder) => with_ending(identity, &short_name(&folder)),
        None => identity,
    }
}

/// The identity of the window that installs and removes Pulsar. It can be open beside Pulsar
/// itself.
#[cfg(windows)]
pub(crate) fn of_setup() -> AppIdentity {
    let app = of_app();

    AppIdentity {
        lock: format!("{}.Setup", app.lock),
        window_class: app
            .window_class
            .replace("PulsarDesktopAppWindow", "PulsarDesktopAppSetup"),
        ..app
    }
}

/// The name that Pulsar is installed under.
#[cfg(windows)]
pub(crate) fn installed_name() -> String {
    match folders::chosen_data_folder() {
        Some(folder) => format!("{NAME} {}", short_name(&folder)),
        None => NAME.to_owned(),
    }
}

/// Another identity, for a copy that has nothing to do with the usual one.
fn with_ending(identity: AppIdentity, ending: &str) -> AppIdentity {
    let add = |name: String| format!("{name}.{ending}");

    AppIdentity {
        taskbar_id: add(identity.taskbar_id),
        lock: add(identity.lock),
        window_class: add(identity.window_class),
        show_message: add(identity.show_message),
        quit_message: add(identity.quit_message),
    }
}

/// A few letters that stand for a folder. Copies with different accounts can run side by side.
fn short_name(folder: &Path) -> String {
    let mut hasher = DefaultHasher::new();
    folder.hash(&mut hasher);

    format!("{:016x}", hasher.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_with_different_accounts_do_not_notice_each_other() {
        let identity = |folder: &str| with_ending(of_app(), &short_name(Path::new(folder)));

        assert_eq!(identity("one"), identity("one"));
        assert_ne!(identity("one").lock, identity("two").lock);
        assert_ne!(identity("one").window_class, of_app().window_class);
    }
}
