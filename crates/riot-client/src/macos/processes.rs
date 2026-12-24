//! The programs that run on this Mac, and which of them belong to the client.

#![expect(unsafe_code, reason = "macOS lists its processes through C functions")]

use std::ffi::OsString;
use std::io;
use std::os::unix::ffi::OsStringExt as _;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType};
use objc2_core_graphics::{
    CGWindowListCopyWindowInfo, CGWindowListOption, kCGNullWindowID, kCGWindowLayer,
    kCGWindowOwnerPID,
};

use super::EXECUTABLE_IN_BUNDLE;
use crate::client::CancelToken;
use crate::product::Product;

const CLIENT_BUNDLE: &str = "Riot Client.app";

/// The program that has the client's window.
const INTERFACE: &str = "Riot Client.app/Contents/MacOS/Riot Client";

const LEAGUE_CLIENT_START: &str = "LeagueClient";
const LEAGUE_GAME: &str = "LeagueofLegends";
const TACTICS_GAME_START: &str = "TFTClient";

const EXIT_POLL: Duration = Duration::from_millis(100);

/// A program that is running.
struct Process {
    id: libc::pid_t,
    executable: PathBuf,
}

impl Process {
    fn name(&self) -> &str {
        self.executable
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
    }

    fn is_of_client(&self) -> bool {
        let is_in_bundle = self
            .executable
            .components()
            .any(|part| part.as_os_str() == CLIENT_BUNDLE);

        is_in_bundle || self.name().starts_with(LEAGUE_CLIENT_START)
    }
}

/// The game that is being played, which is not the same as its client being open.
pub(super) fn played_game() -> Option<Product> {
    running().iter().find_map(|process| match process.name() {
        LEAGUE_GAME => Some(Product::LeagueOfLegends),
        name if name.starts_with(TACTICS_GAME_START) => Some(Product::TeamfightTactics),
        _ => None,
    })
}

/// The executables of clients that are running.
pub(super) fn client_executables() -> Vec<PathBuf> {
    running()
        .into_iter()
        .map(|process| process.executable)
        .filter(|executable| executable.ends_with(EXECUTABLE_IN_BUNDLE))
        .collect()
}

/// The client's process once its window is on the screen.
pub(super) fn with_client_window() -> Option<libc::pid_t> {
    running()
        .into_iter()
        .rev()
        .find(|process| process.executable.ends_with(INTERFACE))
        .map(|process| process.id)
        .filter(|&process| has_window(process))
}

/// Ends every process of the client, and waits until they are gone.
pub(super) fn end_client(cancel: &CancelToken) {
    let ended: Vec<Process> = running()
        .into_iter()
        .filter(Process::is_of_client)
        .filter(|process| {
            // SAFETY: Takes only numbers. A process that is gone already is an error.
            let is_ended = unsafe { libc::kill(process.id, libc::SIGKILL) } == 0;
            if is_ended {
                tracing::info!(program = process.name(), process = process.id, "ended");
            } else {
                let error = io::Error::last_os_error();
                tracing::warn!(program = process.name(), %error, "could not be ended");
            }

            is_ended
        })
        .collect();

    for process in ended {
        // SAFETY: Signal 0 does nothing but tell whether the process exists.
        while unsafe { libc::kill(process.id, 0) } == 0 && !cancel.is_cancelled() {
            thread::sleep(EXIT_POLL);
        }
    }
}

/// Every process whose executable this user may know.
fn running() -> Vec<Process> {
    /// Room for processes that start between counting them and listing them.
    const SPARE: usize = 64;

    // SAFETY: Without a buffer it only counts.
    let count = unsafe { libc::proc_listallpids(std::ptr::null_mut(), 0) };
    let mut ids: Vec<libc::pid_t> = vec![0; usize::try_from(count).unwrap_or_default() + SPARE];

    // SAFETY: The buffer is as large as it says.
    let count = unsafe {
        libc::proc_listallpids(
            ids.as_mut_ptr().cast(),
            size_of_val(ids.as_slice()) as libc::c_int,
        )
    };

    ids.truncate(usize::try_from(count).unwrap_or_default());

    ids.into_iter()
        .filter_map(|id| {
            let executable = executable_of(id)?;
            Some(Process { id, executable })
        })
        .collect()
}

fn executable_of(process: libc::pid_t) -> Option<PathBuf> {
    let mut path = vec![0_u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];

    // SAFETY: The buffer is as large as it says.
    let length =
        unsafe { libc::proc_pidpath(process, path.as_mut_ptr().cast(), path.len() as u32) };

    let length = usize::try_from(length).ok().filter(|&length| length > 0)?;

    path.truncate(length);
    Some(OsString::from_vec(path).into())
}

/// Whether a process has a normal window on the screen.
fn has_window(process: libc::pid_t) -> bool {
    /// The layer of normal windows. Menus and overlays are above it.
    const NORMAL_LAYER: i32 = 0;

    let options =
        CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;

    let Some(windows) = CGWindowListCopyWindowInfo(options, kCGNullWindowID) else {
        return false;
    };

    // SAFETY: The list is documented to hold a dictionary with text keys for every window.
    let windows: CFRetained<CFArray<CFDictionary<CFString, CFType>>> =
        unsafe { CFRetained::cast_unchecked(windows) };

    // SAFETY: Both are constants of the system.
    let (owner, layer) = unsafe { (kCGWindowOwnerPID, kCGWindowLayer) };

    windows.iter().any(|window| {
        number_in(&window, owner) == Some(process)
            && number_in(&window, layer) == Some(NORMAL_LAYER)
    })
}

fn number_in(window: &CFDictionary<CFString, CFType>, key: &CFString) -> Option<i32> {
    window.get(key)?.downcast_ref::<CFNumber>()?.as_i32()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn process(executable: &str) -> Process {
        Process {
            id: 1,
            executable: executable.into(),
        }
    }

    #[test]
    fn this_program_is_among_the_running_ones() {
        let own = std::process::id();
        assert!(running().iter().any(|process| process.id as u32 == own));
    }

    #[test]
    fn everything_in_the_clients_bundle_belongs_to_it() {
        let helper = "/Users/Shared/Riot Games/Riot Client.app/Contents/Frameworks/Helper";

        assert!(process(helper).is_of_client());
        assert!(process("/Apps/League of Legends.app/LeagueClientUx").is_of_client());
        assert!(!process("/Apps/League of Legends.app/LeagueofLegends").is_of_client());
        assert!(!process("/Apps/Not Riot Client.app/Helper").is_of_client());
    }
}
