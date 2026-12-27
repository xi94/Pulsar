//! The folders for Pulsar's files on each system.

use std::env;
use std::path::PathBuf;

/// Overrides the data folder, for trying things out next to the real accounts.
const OVERRIDE: &str = "PULSAR_DATA_DIR";

/// The folder for the settings, the vault and the logs, or `None` when the system does not say
/// where the user's files belong. It is called `name`, unless another one was chosen for this run.
pub(crate) fn data_folder(name: &str) -> Option<PathBuf> {
    chosen_data_folder().or_else(|| user_data_folder().map(|folder| folder.join(name)))
}

/// The folder that was set for this run, if it is not to use the user's own.
pub(crate) fn chosen_data_folder() -> Option<PathBuf> {
    env::var_os(OVERRIDE)
        .filter(|folder| !folder.is_empty())
        .map(PathBuf::from)
}

#[cfg(target_os = "windows")]
fn user_data_folder() -> Option<PathBuf> {
    env::var_os("LOCALAPPDATA").map(PathBuf::from)
}

#[cfg(target_os = "macos")]
fn user_data_folder() -> Option<PathBuf> {
    env::home_dir().map(|home| home.join("Library/Application Support"))
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn user_data_folder() -> Option<PathBuf> {
    env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| env::home_dir().map(|home| home.join(".local/share")))
}
