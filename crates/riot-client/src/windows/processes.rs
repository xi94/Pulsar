//! The programs that are running: finding them by name, and ending them.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::PathBuf;

use windows::Win32::Foundation::{HANDLE, WAIT_TIMEOUT};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_ACCESS_RIGHTS, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, QueryFullProcessImageNameW, TerminateProcess,
    WaitForSingleObject,
};
use windows::core::PWSTR;

use crate::client::CancelToken;

/// How often to check for a cancel while waiting for a process to be gone.
const EXIT_POLL_MS: u32 = 100;

/// The longest path that Windows has.
const MAX_LONG_PATH: usize = 32_767;

/// A program that was running a moment ago.
#[derive(Debug)]
pub(super) struct Process {
    pub(super) id: u32,
    pub(super) parent: u32,

    /// The file name of its executable.
    pub(super) name: String,
}

impl Process {
    pub(super) fn is_any_of(&self, names: &[&str]) -> bool {
        is_any_of(&self.name, names)
    }
}

/// Whether `name` is one of `names`, in upper or lower case.
pub(super) fn is_any_of(name: &str, names: &[&str]) -> bool {
    names.iter().any(|other| other.eq_ignore_ascii_case(name))
}

/// Every program that is running.
pub(super) fn running() -> Vec<Process> {
    let mut processes = Vec::new();

    // SAFETY: The snapshot is a new handle that nothing else owns.
    let snapshot = unsafe {
        CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)
            .map(|snapshot| OwnedHandle::from_raw_handle(snapshot.0))
    };

    let snapshot = match snapshot {
        Ok(snapshot) => snapshot,
        Err(error) => {
            tracing::warn!(%error, "could not list the running programs");
            return processes;
        }
    };

    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };

    // SAFETY: The snapshot is open, and the entry has its size filled in as both calls need it.
    let mut has_entry = unsafe { Process32FirstW(handle(&snapshot), &raw mut entry) }.is_ok();
    while has_entry {
        processes.push(Process {
            id: entry.th32ProcessID,
            parent: entry.th32ParentProcessID,
            name: text_until_zero(&entry.szExeFile),
        });

        // SAFETY: As above.
        has_entry = unsafe { Process32NextW(handle(&snapshot), &raw mut entry) }.is_ok();
    }

    processes
}

/// The ids of all running programs with one of `names`.
pub(super) fn ids_of(names: &[&str]) -> Vec<u32> {
    running()
        .into_iter()
        .filter(|process| process.is_any_of(names))
        .map(|process| process.id)
        .collect()
}

/// A process together with everything it started, directly or not.
pub(super) fn family_of(root: u32) -> Vec<u32> {
    let processes = running();
    let mut family = vec![root];

    // Everything that is added gets its own turn, until nobody has children left.
    let mut next = 0;
    while let Some(&parent) = family.get(next) {
        for process in &processes {
            if process.parent == parent && !family.contains(&process.id) {
                family.push(process.id);
            }
        }

        next += 1;
    }

    family
}

/// Where the executable of a running program is.
pub(super) fn executable_of(id: u32) -> Option<PathBuf> {
    let process = open(id, PROCESS_QUERY_LIMITED_INFORMATION)?;
    let mut path = vec![0; MAX_LONG_PATH];
    let mut length = path.len() as u32;

    // SAFETY: The buffer is as long as `length` says, and the handle is open.
    unsafe {
        QueryFullProcessImageNameW(
            handle(&process),
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &raw mut length,
        )
    }
    .ok()?;

    Some(PathBuf::from(String::from_utf16_lossy(
        &path[..length as usize],
    )))
}

/// Ends every program with one of `names`, and waits until they are gone or the login is cancelled.
pub(super) fn end_all(names: &[&str], cancel: &CancelToken) {
    let mut ended = Vec::new();

    for Process { id, name, .. } in running() {
        if !is_any_of(&name, names) {
            continue;
        }

        let Some(process) = open(id, PROCESS_TERMINATE | PROCESS_SYNCHRONIZE) else {
            tracing::warn!(name, id, "could not open a process to end it");
            continue;
        };

        // SAFETY: The handle is open and allows ending the process.
        match unsafe { TerminateProcess(handle(&process), 0) } {
            Ok(()) => {
                tracing::info!(name, id, "ended a process");
                ended.push(process);
            }
            Err(error) => tracing::warn!(name, id, %error, "could not end a process"),
        }
    }

    let _span = tracing::info_span!("wait for processes to end").entered();
    for process in ended {
        // SAFETY: The handle is open and allows waiting for the process.
        while unsafe { WaitForSingleObject(handle(&process), EXIT_POLL_MS) } == WAIT_TIMEOUT {
            if cancel.is_cancelled() {
                return;
            }
        }
    }
}

/// The part of a fixed-size buffer that Windows filled in.
pub(super) fn text_until_zero(buffer: &[u16]) -> String {
    let length = buffer
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(buffer.len());

    String::from_utf16_lossy(&buffer[..length])
}

fn open(id: u32, access: PROCESS_ACCESS_RIGHTS) -> Option<OwnedHandle> {
    // SAFETY: The handle is new, and nothing else owns it.
    unsafe {
        OpenProcess(access, false, id)
            .ok()
            .map(|process| OwnedHandle::from_raw_handle(process.0))
    }
}

fn handle(owned: &OwnedHandle) -> HANDLE {
    HANDLE(owned.as_raw_handle())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_test_is_among_the_running_programs() {
        let own_id = std::process::id();
        let own_path = std::env::current_exe().expect("a test has an executable");
        let own_name = own_path
            .file_name()
            .and_then(|name| name.to_str())
            .expect("the executable has a name");

        assert!(ids_of(&[&own_name.to_uppercase()]).contains(&own_id));
        assert_eq!(executable_of(own_id), Some(own_path));
        assert_eq!(family_of(own_id).first(), Some(&own_id));
    }

    #[test]
    fn a_child_belongs_to_the_family_and_can_be_ended() {
        const CHILD: &str = "riot-client-test-child.exe";

        // A program under a name of its own, so that nothing else can be hit.
        let folder = std::env::temp_dir().join(format!("riot-client-child-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("the folder can be created");
        let program = folder.join(CHILD);
        std::fs::copy(r"C:\Windows\System32\PING.EXE", &program)
            .expect("the program can be copied");

        let mut child = std::process::Command::new(&program)
            .args(["-n", "30", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .expect("the program starts");

        assert!(family_of(std::process::id()).contains(&child.id()));

        end_all(&[CHILD], &CancelToken::default());
        let has_ended = child.try_wait().expect("the child can be asked").is_some();
        assert!(has_ended);

        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn text_ends_at_the_first_zero() {
        assert_eq!(text_until_zero(&[65, 66, 0, 67]), "AB");
        assert_eq!(text_until_zero(&[65, 66]), "AB");
    }
}
