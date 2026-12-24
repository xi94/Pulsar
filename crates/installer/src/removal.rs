//! Deleting an installed program.

use std::os::windows::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use std::{fs, io, thread};

use windows::Win32::System::Threading::CREATE_NO_WINDOW;

use crate::{Error, Installation, Result, places};

/// The files that an interrupted update leaves beside the program.
const LEFTOVER_ENDINGS: [&str; 2] = [".old", ".update"];

/// A program that has just ended keeps its file for a moment, and so do virus scanners.
const DELETE_ATTEMPTS: u32 = 20;
const DELETE_PAUSE: Duration = Duration::from_millis(100);

/// The paths reach the shell through its environment. In the command itself, characters like `&`
/// would mean something to it.
const PROGRAM_VARIABLE: &str = "REMOVE_PROGRAM";
const FOLDER_VARIABLE: &str = "REMOVE_FOLDER";

/// Tries once a second until the program is gone, for up to 15 seconds.
const CLEANUP_COMMAND: &str = concat!(
    "/d /c (for /l %n in (1,1,15) do @if exist \"%REMOVE_PROGRAM%\" ",
    "(ping 127.0.0.1 -n 2 >nul & del /f /q \"%REMOVE_PROGRAM%\")) ",
    "& del /f /q \"%REMOVE_PROGRAM%.old\" \"%REMOVE_PROGRAM%.update\" ",
    "& rmdir \"%REMOVE_FOLDER%\"",
);

/// An installed program that is still running, and can only be deleted once it has ended.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use = "the program stays until `finish_after_exit` is called"]
pub struct PendingRemoval {
    installation: Installation,
}

impl PendingRemoval {
    pub(crate) fn new(installation: Installation) -> Self {
        Self { installation }
    }

    /// Starts a hidden shell that deletes the program as soon as it has ended. Call it right before
    /// the program ends, since the shell gives up after 15 seconds.
    ///
    /// # Errors
    ///
    /// Fails when the shell cannot be started.
    pub fn finish_after_exit(self) -> Result<()> {
        let system = places::system()?;

        // The shell must not run in the folder that it deletes.
        Command::new(system.join("cmd.exe"))
            .raw_arg(CLEANUP_COMMAND)
            .env(PROGRAM_VARIABLE, &self.installation.program)
            .env(FOLDER_VARIABLE, &self.installation.folder)
            .current_dir(&system)
            .creation_flags(CREATE_NO_WINDOW.0)
            .spawn()
            .map_err(Error::StartCleanup)?;

        Ok(())
    }
}

pub(crate) fn remove_files(installation: &Installation) -> Result<()> {
    delete_patiently(&installation.program)?;

    for ending in LEFTOVER_ENDINGS {
        let mut path = installation.program.clone().into_os_string();
        path.push(ending);
        delete(&PathBuf::from(path))?;
    }

    // This only works for an empty folder, so nothing of the user's is ever lost.
    if let Err(error) = fs::remove_dir(&installation.folder) {
        tracing::info!(%error, "the program's folder stays");
    }

    Ok(())
}

/// Deletes a file that may be gone already.
pub(crate) fn delete(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(Error::Delete {
            path: path.to_owned(),
            source: error,
        }),
        _ => Ok(()),
    }
}

fn delete_patiently(path: &Path) -> Result<()> {
    for _ in 1..DELETE_ATTEMPTS {
        if delete(path).is_ok() {
            return Ok(());
        }

        thread::sleep(DELETE_PAUSE);
    }

    delete(path)
}
