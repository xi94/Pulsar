//! How Pulsar is installed: the window that installs and removes it, and whether it starts with the
//! system.
//!
//! Pulsar is a single file on Windows, so it is its own setup program. On macOS people drag the app
//! where they want it, and the system has a list of what starts with it.

#[cfg(windows)]
mod error;
#[cfg(windows)]
mod job;
#[cfg(windows)]
mod screen;
#[cfg(windows)]
mod window;

#[cfg(windows)]
pub(crate) use window::{Ending, Purpose, run};

#[cfg(windows)]
use installer::{Installer, Program};

/// Whether Pulsar can install itself on this system.
pub(crate) const IS_SUPPORTED: bool = cfg!(windows);

/// The installer for this version of Pulsar.
#[cfg(windows)]
pub(crate) fn installer() -> Installer {
    use crate::{VERSION, identity};

    Installer::new(Program {
        name: identity::installed_name(),
        file_name: "Pulsar.exe".to_owned(),
        version: VERSION.to_owned(),
        description: "Riot account manager".to_owned(),
        website: identity::WEBSITE.to_owned(),
        taskbar_id: identity::of_app().taskbar_id,
    })
}

/// Opens the window that installs and removes Pulsar.
///
/// # Errors
///
/// Fails when Pulsar cannot be started a second time.
#[cfg(windows)]
pub(crate) fn open() -> std::io::Result<()> {
    let program = std::env::current_exe()?;
    std::process::Command::new(program)
        .arg(installer::SETUP_ARGUMENT)
        .spawn()?;

    Ok(())
}

#[cfg(not(windows))]
pub(crate) fn open() -> std::io::Result<()> {
    Err(std::io::ErrorKind::Unsupported.into())
}

/// Whether the user still has to decide if Pulsar should be installed.
#[cfg(windows)]
pub(crate) fn is_undecided() -> bool {
    let installer = installer();
    let is_installed_copy = installer
        .find()
        .is_some_and(|installation| installation.is_running());

    !installer.is_setup_complete() && !is_installed_copy
}

/// Corrects the version in Windows' list of installed apps after an update.
pub(crate) fn refresh_registration() {
    #[cfg(windows)]
    if let Err(error) = installer().refresh_registration() {
        tracing::warn!(
            error = &error as &dyn std::error::Error,
            "the list of installed apps shows an old version"
        );
    }
}

/// Whether the system starts Pulsar when the user signs in, if Pulsar can have it do that.
#[cfg_attr(
    windows,
    allow(clippy::unnecessary_wraps, reason = "other systems have no answer")
)]
pub(crate) fn starts_with_system() -> Option<bool> {
    #[cfg(windows)]
    return Some(installer().starts_with_system());

    #[cfg(not(windows))]
    None
}

/// Has the system start Pulsar from where it is now, or no longer start it.
///
/// # Errors
///
/// Fails when the system does not let Pulsar change that.
#[cfg(windows)]
pub(crate) fn set_starts_with_system(is_wanted: bool) -> anyhow::Result<()> {
    let installer = installer();

    if is_wanted {
        installer.start_with_system(&std::env::current_exe()?)?;
    } else {
        installer.stop_starting_with_system()?;
    }

    Ok(())
}

#[cfg(not(windows))]
pub(crate) fn set_starts_with_system(_is_wanted: bool) -> anyhow::Result<()> {
    anyhow::bail!("this system decides itself what starts with it")
}
