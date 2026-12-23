//! Writing the minidump.

use std::ffi::c_void;
use std::fs::{self, File};
use std::os::windows::io::AsRawHandle as _;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{HANDLE, HMODULE};
use windows::Win32::System::Diagnostics::Debug::{
    MINIDUMP_EXCEPTION_INFORMATION, MINIDUMP_TYPE, MiniDumpWithHandleData, MiniDumpWithThreadInfo,
    MiniDumpWithUnloadedModules, MiniDumpWriteDump,
};
use windows::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    GetModuleFileNameW, GetModuleHandleExW,
};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::{GetCurrentProcess, GetCurrentProcessId};
use windows::core::PCWSTR;

use super::Crash;
use crate::{CrashReports, Error, Result};

/// What goes into a report. It must never be the full memory, which can hold passwords.
const CONTENTS: MINIDUMP_TYPE = MINIDUMP_TYPE(
    MiniDumpWithThreadInfo.0 | MiniDumpWithHandleData.0 | MiniDumpWithUnloadedModules.0,
);

/// Room for the path of a loaded file. A longer one is cut off.
const PATH_CAPACITY: usize = 1024;

pub(super) fn write(reports: &CrashReports, kind: &str, crash: Option<Crash>) -> Result<PathBuf> {
    let folder = &reports.folder;
    let path = folder.join(file_name(reports, kind));
    let failed = |path: &Path| {
        let path = path.to_owned();
        |source| Error::File { path, source }
    };

    fs::create_dir_all(folder).map_err(failed(folder))?;
    let file = File::create_new(&path).map_err(failed(&path))?;

    if let Err(error) = write_into(&file, crash) {
        drop(file);
        let _ = fs::remove_file(&path);
        return Err(error);
    }

    Ok(path)
}

fn write_into(file: &File, crash: Option<Crash>) -> Result<()> {
    let exception = crash.map(|crash| MINIDUMP_EXCEPTION_INFORMATION {
        ThreadId: crash.thread,
        ExceptionPointers: crash.exception.cast_mut(),
        ClientPointers: false.into(),
    });

    // SAFETY: The file is open and writable, and the description of the crash outlives the call.
    // The crashed thread waits, so what it points to stays as it is.
    unsafe {
        MiniDumpWriteDump(
            GetCurrentProcess(),
            GetCurrentProcessId(),
            HANDLE(file.as_raw_handle()),
            CONTENTS,
            exception.as_ref().map(std::ptr::from_ref),
            None,
            None,
        )
    }
    .map_err(|error| Error::Describe(error.into()))
}

/// A name such as `Notes_1.2.0_crash_20261223_140509.dmp`.
fn file_name(reports: &CrashReports, kind: &str) -> String {
    // SAFETY: The call takes nothing and cannot fail.
    let now = unsafe { GetLocalTime() };

    format!(
        "{}_{}_{kind}_{:04}{:02}{:02}_{:02}{:02}{:02}.dmp",
        reports.program,
        reports.version,
        now.wYear,
        now.wMonth,
        now.wDay,
        now.wHour,
        now.wMinute,
        now.wSecond,
    )
}

/// Where in the program an address is, such as `Notes.exe+0x1A2B`. That stays the same in every
/// run, while the address itself does not.
pub(super) fn place_of(address: *mut c_void) -> String {
    let flags =
        GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;

    let mut module = HMODULE::default();
    let mut path = [0; PATH_CAPACITY];

    // SAFETY: With these flags, the address is only looked up and not read. The path has as much
    // room as its slice says.
    let length = unsafe {
        match GetModuleHandleExW(flags, PCWSTR(address.cast()), &raw mut module) {
            Ok(()) => GetModuleFileNameW(Some(module), &mut path) as usize,
            Err(_) => return format!("{address:p} (not in any loaded file)"),
        }
    };

    let path = String::from_utf16_lossy(&path[..length]);
    let name = path.rsplit('\\').next().unwrap_or(&path);
    let offset = address.addr() - module.0.addr();

    format!("{name}+0x{offset:X}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_told_as_a_place_in_its_file() {
        let place = place_of(write as *mut c_void);

        assert!(place.contains(".exe+0x"), "{place}");
        assert!(place_of(std::ptr::without_provenance_mut(16)).contains("not in any"));
    }

    #[test]
    fn a_report_can_be_written_while_the_program_goes_on() {
        let folder = std::env::temp_dir().join(format!("crash-report-{}", std::process::id()));
        let reports = CrashReports {
            program: "Notes",
            version: "1.2.0",
            folder: folder.clone(),
        };

        let written = write(&reports, "hang", None);
        let start = written
            .as_ref()
            .ok()
            .and_then(|path| fs::read(path).ok())
            .map(|report| report[..4].to_owned());

        let _ = fs::remove_dir_all(&folder);

        let name = written.expect("the folder is writable");
        assert!(name.to_string_lossy().contains("Notes_1.2.0_hang_"));
        assert_eq!(start.as_deref(), Some(b"MDMP".as_slice()));
    }
}
