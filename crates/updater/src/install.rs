//! Putting a new build in the place of the running program.

use std::ffi::OsString;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use std::{env, fs, io, thread};

use pelite::PeFile;

use crate::error::{Error, Result};
use crate::release::Version;

/// The new build, while it is being written.
const NEW: &str = "update";

/// The old build, which Windows keeps from being deleted for as long as it runs.
const OLD: &str = "old";

/// The next action of the program after [`finish_interrupted_update`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Startup {
    /// Everything is in place, so the program can go on.
    Continue,

    /// The right copy of the program was started, so this one should end.
    Leave,
}

/// Cleans up after an update. Call it first thing in `main`.
///
/// An update that broke off halfway can leave only the old copy, under another name. When that is
/// the one that runs, it puts itself back and starts from there.
///
/// ```no_run
/// use updater::{Startup, finish_interrupted_update};
///
/// fn main() {
///     match finish_interrupted_update() {
///         Ok(Startup::Leave) => return,
///         Ok(Startup::Continue) => {}
///         Err(error) => eprintln!("could not clean up after an update: {error}"),
///     }
///
///     // Start the program.
/// }
/// ```
///
/// # Errors
///
/// Fails when the program cannot be put back or started, or when the old version is still there.
/// The copy that runs is a good one in each case, so it can go on.
pub fn finish_interrupted_update() -> Result<Startup> {
    let running = env::current_exe().map_err(Error::UnknownProgram)?;

    let Some(program) = original_of(&running) else {
        remove_when_possible(&sibling(&running, OLD))?;
        return Ok(Startup::Continue);
    };

    if !program.exists() {
        // Under its proper name there is only ever a complete program, even if this breaks off too.
        let new = sibling(&program, NEW);
        fs::copy(&running, &new)
            .and_then(|_| fs::rename(&new, &program))
            .map_err(Error::file("restore", &program))?;
    }

    Command::new(&program)
        .spawn()
        .map_err(Error::file("start", &program))?;

    Ok(Startup::Leave)
}

/// Replaces the running program with `build`, which must be newer than `current`. Returns the
/// program's path, since the running copy may have another name now.
pub(crate) fn install(build: &[u8], current: Version) -> Result<PathBuf> {
    let offered = version_of(build).ok_or(Error::NotAProgram)?;
    if offered <= current {
        return Err(Error::NotNewer { offered, current });
    }

    let program = env::current_exe().map_err(Error::UnknownProgram)?;
    replace(&program, build)?;

    Ok(program)
}

/// The version in the resources of a Windows program.
pub(crate) fn version_of(build: &[u8]) -> Option<Version> {
    let resources = PeFile::from_bytes(build).ok()?.resources().ok()?;
    let version = resources.version_info().ok()?.fixed()?.dwFileVersion;

    Some(Version::new(
        version.Major.into(),
        version.Minor.into(),
        version.Patch.into(),
    ))
}

/// Puts `build` in the place of `program`, which may be running.
///
/// The new build is written beside it first, so there is a complete program under one name or the
/// other at every moment.
fn replace(program: &Path, build: &[u8]) -> Result<()> {
    let new = sibling(program, NEW);
    let old = sibling(program, OLD);

    let written = write_durably(&new, build).map_err(Error::file("write", &new));
    if let Err(error) = written.and_then(|()| swap(program, &new, &old)) {
        // It is of no use anymore, and the next update writes over it anyway.
        let _ = fs::remove_file(&new);
        return Err(error);
    }

    Ok(())
}

/// Writes a file and waits until it has reached the disk. Otherwise a power cut right after the
/// update could leave a program that is empty.
fn write_durably(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = fs::File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

fn swap(program: &Path, new: &Path, old: &Path) -> Result<()> {
    if fs::rename(new, program).is_ok() {
        return Ok(());
    }

    // A running program cannot be replaced on Windows, but it can be moved out of the way.
    fs::rename(program, old).map_err(Error::file("move", program))?;

    fs::rename(new, program).map_err(|source| {
        if let Err(error) = fs::rename(old, program) {
            tracing::error!(%error, "could not put the old version back");
        }

        Error::file("replace", program)(source)
    })
}

/// The path of `program` with something added to its end, such as `Program.exe.old`.
fn sibling(program: &Path, ending: &str) -> PathBuf {
    let mut name = OsString::from(program);
    name.push(".");
    name.push(ending);

    PathBuf::from(name)
}

/// The proper path of a program that was moved out of the way, or nothing for any other.
fn original_of(program: &Path) -> Option<PathBuf> {
    (program.extension()? == OLD).then(|| program.with_extension(""))
}

/// Deletes the old version. It may still be on its way out, so this tries for a second.
fn remove_when_possible(old: &Path) -> Result<()> {
    const RETRIES: u32 = 20;
    const PAUSE: Duration = Duration::from_millis(50);

    let remove = || match fs::remove_file(old) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        removed => removed,
    };

    for _ in 0..RETRIES {
        if remove().is_ok() {
            return Ok(());
        }

        thread::sleep(PAUSE);
    }

    remove().map_err(Error::file("delete", old))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_build_takes_the_place_of_the_program() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let program = folder.path().join("Program.exe");
        fs::write(&program, "old").expect("it is writable");

        replace(&program, b"new").expect("nothing is in the way");

        assert_eq!(fs::read(&program).expect("it is there"), b"new");
        assert!(!sibling(&program, NEW).exists());
    }

    #[test]
    fn an_old_version_that_stays_is_reported() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let old = folder.path().join("Program.old.exe");

        remove_when_possible(&old).expect("there is nothing to delete");

        // A folder cannot be deleted like a file, much like a program that still runs.
        fs::create_dir(&old).expect("it is writable");
        assert!(matches!(
            remove_when_possible(&old),
            Err(Error::File { .. })
        ));
    }

    #[test]
    fn a_program_that_cannot_be_replaced_stays() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let program = folder.path().join("missing").join("Program.exe");

        assert!(matches!(
            replace(&program, b"new"),
            Err(Error::File {
                action: "write",
                ..
            })
        ));
    }

    #[test]
    fn a_program_that_was_moved_away_knows_its_proper_name() {
        let program = Path::new("folder").join("Program.exe");

        assert_eq!(original_of(&sibling(&program, OLD)), Some(program.clone()));
        assert_eq!(original_of(&program), None);
    }

    #[test]
    fn something_that_is_not_a_program_has_no_version() {
        let refused = install(b"not a program", Version::default());
        assert!(matches!(refused, Err(Error::NotAProgram)));
    }

    #[cfg(windows)]
    #[test]
    fn a_program_can_be_replaced_while_it_runs() {
        use std::process::Stdio;

        let folder = tempfile::tempdir().expect("a temporary folder");
        let program = folder.path().join("Program.exe");
        let windows = env::var_os("SystemRoot").expect("this is Windows");
        let ping = Path::new(&windows).join("System32").join("PING.EXE");
        fs::copy(ping, &program).expect("every system has it");

        let mut running = Command::new(&program)
            .args(["-n", "30", "127.0.0.1"])
            .stdout(Stdio::null())
            .spawn()
            .expect("it runs");

        let replaced = replace(&program, b"new");
        let still_runs = running.try_wait().is_ok_and(|status| status.is_none());

        running.kill().expect("it was started here");
        running.wait().expect("it ends");

        replaced.expect("a running program can be moved");
        assert!(still_runs);
        assert_eq!(fs::read(&program).expect("it is there"), b"new");

        remove_when_possible(&sibling(&program, OLD)).expect("nothing keeps it");
        assert!(!sibling(&program, OLD).exists());
    }

    #[cfg(windows)]
    #[test]
    fn the_version_of_a_program_is_read_from_its_resources() {
        let windows = env::var_os("SystemRoot").expect("this is Windows");
        let library = Path::new(&windows).join("System32").join("kernel32.dll");
        let build = fs::read(library).expect("every system has it");

        let version = version_of(&build).expect("it has a version");
        assert!(version >= Version::new(10, 0, 0));

        let refused = install(&build, Version::new(u32::MAX, 0, 0));
        assert!(matches!(refused, Err(Error::NotNewer { .. })));
    }
}
