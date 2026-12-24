//! Lets a program that is a single file install and remove itself on Windows.
//!
//! There is no separate setup program: the program copies itself into the user's own folder, adds
//! shortcuts and appears in the list of installed apps. Nothing needs admin rights. The list starts
//! the program with [`SETUP_ARGUMENT`] or [`UNINSTALL_ARGUMENT`] when the user wants to change or
//! remove it.
//!
//! ```no_run,ignore-apple,ignore-linux
//! use installer::{Installer, Options, Program};
//!
//! fn install() -> installer::Result<()> {
//!     let installer = Installer::new(Program {
//!         name: "Notes".to_owned(),
//!         file_name: "Notes.exe".to_owned(),
//!         version: "1.2.0".to_owned(),
//!         description: "Quick notes".to_owned(),
//!         website: "https://example.com".to_owned(),
//!         taskbar_id: "com.example.Notes".to_owned(),
//!     });
//!
//!     let installation = installer.copy_into(&installer.default_folder()?)?;
//!     installer.apply(&installation, Options::default())?;
//!     installer.register(&installation)?;
//!     installer.mark_setup_complete()
//! }
//! ```
//!
//! The crate is empty on other systems, which install programs in their own ways.

#![cfg(windows)]

mod error;
mod places;
mod registry;
mod removal;
mod shortcut;

use std::path::{Path, PathBuf};
use std::{env, fs, io};

pub use error::{Error, Result};
pub use removal::PendingRemoval;

use places::Places;
use registry::Registry;

/// Starts the program to change how it is installed.
pub const SETUP_ARGUMENT: &str = "--setup";

/// Starts the program to remove it.
pub const UNINSTALL_ARGUMENT: &str = "--uninstall";

/// Tells the program that Windows started it and not the user.
pub const STARTUP_ARGUMENT: &str = "--startup";

/// The program that is installed, as the user and Windows know it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    /// Names the folder, the shortcuts and the entry in the list of installed apps. It has to be
    /// usable as a file name.
    pub name: String,

    /// The file name after installation, such as `Notes.exe`.
    pub file_name: String,

    /// The version, as the list of installed apps shows it.
    pub version: String,

    /// Shown when the mouse rests on a shortcut.
    pub description: String,

    /// Linked from the list of installed apps.
    pub website: String,

    /// The name that the taskbar groups windows and shortcuts by. The program's window needs the
    /// same one.
    pub taskbar_id: String,
}

/// The user's choices for an installed program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// Whether there is a shortcut on the desktop.
    pub desktop_shortcut: bool,

    /// Whether there is a shortcut in the start menu.
    pub start_menu_shortcut: bool,

    /// Whether the program starts when the user signs in to Windows.
    pub starts_with_system: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            desktop_shortcut: true,
            start_menu_shortcut: true,
            starts_with_system: false,
        }
    }
}

/// The location of an installed program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installation {
    /// The folder that belongs to the program.
    pub folder: PathBuf,

    /// The installed file inside the folder.
    pub program: PathBuf,
}

impl Installation {
    /// Whether `program` is the installed one, and not a copy from somewhere else.
    pub fn is_at(&self, program: &Path) -> bool {
        is_same_file(program, &self.program)
    }

    /// Whether this program itself is the installed one.
    pub fn is_running(&self) -> bool {
        env::current_exe().is_ok_and(|running| self.is_at(&running))
    }
}

/// Installs and removes one [`Program`] for the user who is signed in.
///
/// Every step is a function of its own, so that a window can show what is going on. See the
/// [crate's documentation](crate) for installing. Removing goes the other way:
///
/// ```no_run
/// # use installer::{Installer, Result};
/// fn remove(installer: &Installer) -> Result<()> {
///     let Some(installation) = installer.find() else {
///         return Ok(());
///     };
///
///     // The files come first. When they are in use, everything else is still in place.
///     let pending = installer.remove_files(&installation)?;
///     installer.unregister()?;
///
///     // The running program cannot delete itself, so this is the last thing it does.
///     match pending {
///         Some(pending) => pending.finish_after_exit(),
///         None => Ok(()),
///     }
/// }
/// ```
#[derive(Debug, Clone)]
pub struct Installer {
    program: Program,
    places: Places,
    registry: Registry,
}

impl Installer {
    /// Gets ready to install `program`. Nothing changes until one of the steps is called.
    pub fn new(program: Program) -> Self {
        let registry = Registry::new("Software", &program.name);

        Self {
            program,
            places: Places::of_user(),
            registry,
        }
    }

    // ---- Where it goes --------------------------------------------------------------------------

    /// The folder that Windows has for the programs of a single user, with one for this program in
    /// it.
    ///
    /// # Errors
    ///
    /// Fails when Windows does not say where that is.
    pub fn default_folder(&self) -> Result<PathBuf> {
        Ok(places::user_programs()?.join(&self.program.name))
    }

    /// The folder for the program when the user picked `chosen`. The program gets a folder of its
    /// own in there, unless `chosen` is that already.
    pub fn folder_inside(&self, chosen: &Path) -> PathBuf {
        let is_own = chosen
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case(&self.program.name));

        if is_own {
            chosen.to_owned()
        } else {
            chosen.join(&self.program.name)
        }
    }

    /// The current installation, if there is one.
    pub fn find(&self) -> Option<Installation> {
        let folder = self.registry.installed_folder()?;
        let program = folder.join(&self.program.file_name);

        program
            .is_file()
            .then_some(Installation { folder, program })
    }

    // ---- Installing -----------------------------------------------------------------------------

    /// Copies the running program into `folder`, replacing the version that is there.
    ///
    /// # Errors
    ///
    /// Fails when the folder cannot be created or written to, and when the version in it runs.
    pub fn copy_into(&self, folder: &Path) -> Result<Installation> {
        fs::create_dir_all(folder).map_err(|source| Error::CreateFolder {
            path: folder.to_owned(),
            source,
        })?;

        let running = env::current_exe().map_err(Error::FindProgram)?;
        let program = folder.join(&self.program.file_name);

        if !is_same_file(&running, &program) {
            fs::copy(&running, &program).map_err(|source| Error::Copy {
                path: program.clone(),
                source,
            })?;
        }

        Ok(Installation {
            folder: folder.to_owned(),
            program,
        })
    }

    /// The user's choices, read from the installation itself. Shortcuts that were deleted by hand
    /// count as switched off.
    pub fn options(&self) -> Options {
        let exists = |shortcut: Result<PathBuf>| shortcut.is_ok_and(|path| path.is_file());

        Options {
            desktop_shortcut: exists(self.desktop_shortcut()),
            start_menu_shortcut: exists(self.start_menu_shortcut()),
            starts_with_system: self.starts_with_system(),
        }
    }

    /// Adds the shortcuts that are wanted, removes the others, and sets whether the program starts
    /// with Windows.
    ///
    /// # Errors
    ///
    /// Tries everything, and then fails with the first thing that went wrong.
    pub fn apply(&self, installation: &Installation, options: Options) -> Result<()> {
        let set_shortcut = |shortcut: Result<PathBuf>, is_wanted: bool| {
            let path = shortcut?;
            if !is_wanted {
                return removal::delete(&path);
            }

            shortcut::write(&path, installation, &self.program)
                .map_err(|source| Error::Shortcut { path, source })
        };

        let desktop = set_shortcut(self.desktop_shortcut(), options.desktop_shortcut);
        let start_menu = set_shortcut(self.start_menu_shortcut(), options.start_menu_shortcut);
        let startup = if options.starts_with_system {
            self.start_with_system(&installation.program)
        } else {
            self.stop_starting_with_system()
        };

        desktop.and(start_menu).and(startup)
    }

    /// Adds the program to the list of installed apps.
    ///
    /// # Errors
    ///
    /// Fails when the registry cannot be written.
    pub fn register(&self, installation: &Installation) -> Result<()> {
        self.registry
            .register(&self.program, installation)
            .map_err(Error::Registry)
    }

    /// Corrects the version in the list of installed apps after an update. Does nothing unless the
    /// installed program is the one that runs.
    ///
    /// # Errors
    ///
    /// Fails when the registry cannot be written.
    pub fn refresh_registration(&self) -> Result<()> {
        match self.find() {
            Some(installation) if installation.is_running() => self
                .registry
                .set_version(&self.program, &installation)
                .map_err(Error::Registry),
            _ => Ok(()),
        }
    }

    // ---- Removing -------------------------------------------------------------------------------

    /// Deletes the program and what updates left beside it. The folder goes too if nothing else is
    /// in it.
    ///
    /// Returns what is left to do when the program that runs is the installed one, since that
    /// cannot delete itself.
    ///
    /// # Errors
    ///
    /// Fails when the program is still in use after a few seconds.
    pub fn remove_files(&self, installation: &Installation) -> Result<Option<PendingRemoval>> {
        if installation.is_running() {
            return Ok(Some(PendingRemoval::new(installation.clone())));
        }

        removal::remove_files(installation)?;
        Ok(None)
    }

    /// Removes the shortcuts and everything about the program from the registry.
    ///
    /// # Errors
    ///
    /// Tries everything, and then fails with the first thing that went wrong.
    pub fn unregister(&self) -> Result<()> {
        let delete = |shortcut: Result<PathBuf>| removal::delete(&shortcut?);

        let desktop = delete(self.desktop_shortcut());
        let start_menu = delete(self.start_menu_shortcut());
        let startup = self.stop_starting_with_system();
        let registry = self.registry.forget().map_err(Error::Registry);

        desktop.and(start_menu).and(startup).and(registry)
    }

    // ---- Starting with Windows ------------------------------------------------------------------

    /// Whether Windows starts the program when the user signs in.
    pub fn starts_with_system(&self) -> bool {
        self.registry.startup_command().is_some()
    }

    /// Has Windows start `program` when the user signs in. It does not have to be installed.
    ///
    /// # Errors
    ///
    /// Fails when the registry cannot be written.
    pub fn start_with_system(&self, program: &Path) -> Result<()> {
        self.registry
            .set_startup_command(program)
            .map_err(Error::Registry)
    }

    /// Undoes [`Installer::start_with_system`].
    ///
    /// # Errors
    ///
    /// Fails when the registry cannot be written.
    pub fn stop_starting_with_system(&self) -> Result<()> {
        self.registry
            .remove_startup_command()
            .map_err(Error::Registry)
    }

    // ---- The first start ------------------------------------------------------------------------

    /// Whether the user has decided already if the program should be installed.
    pub fn is_setup_complete(&self) -> bool {
        self.registry.is_setup_complete()
    }

    /// Remembers that the user has decided, so that they are not asked again.
    ///
    /// # Errors
    ///
    /// Fails when the registry cannot be written.
    pub fn mark_setup_complete(&self) -> Result<()> {
        self.registry.mark_setup_complete().map_err(Error::Registry)
    }

    fn desktop_shortcut(&self) -> Result<PathBuf> {
        Ok(self.places.desktop()?.join(self.shortcut_name()))
    }

    fn start_menu_shortcut(&self) -> Result<PathBuf> {
        Ok(self.places.start_menu()?.join(self.shortcut_name()))
    }

    fn shortcut_name(&self) -> String {
        format!("{}.lnk", self.program.name)
    }
}

/// Whether both paths lead to the same file, however they are written.
fn is_same_file(left: &Path, right: &Path) -> bool {
    let paths: io::Result<(PathBuf, PathBuf)> =
        (|| Ok((left.canonicalize()?, right.canonicalize()?)))();

    paths.is_ok_and(|(left, right)| left == right)
}

#[cfg(test)]
mod tests;
