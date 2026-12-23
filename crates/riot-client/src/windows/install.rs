//! Finding out where the Riot Client is installed.

use std::env;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{ERROR_MORE_DATA, ERROR_SUCCESS};
use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_SZ, RegCloseKey,
    RegEnumKeyExW, RegGetValueW, RegOpenKeyExW,
};
use windows::core::{HSTRING, PCWSTR, PWSTR};

use super::processes;
use crate::location::{self, EXECUTABLE_NAME, Place};

const INSTALLS_FILE: &str = r"Riot Games\RiotClientInstalls.json";
const DEFAULT_PLACE: &str = r"Riot Games\Riot Client";

/// What Windows starts for links that begin with `riotclient:`.
const LINK_COMMAND: &str = r"Software\Classes\riotclient\shell\open\command";

const UNINSTALL_ENTRIES: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
const RIOT_ENTRY_START: &str = "Riot Game ";

/// The longest name that a registry key can have, with the zero at its end.
const MAX_KEY_NAME: usize = 256;

/// What `GetDriveTypeW` says about a disk that is built in.
const FIXED_DRIVE: u32 = 3;

/// Finds the client's executable, starting with the place where it was the last time.
pub(super) fn find(remembered: Option<&Path>) -> Option<PathBuf> {
    const PLACES: [Place; 5] = [
        ("installs file", in_installs_file),
        ("riotclient links", behind_links),
        ("uninstall entries", in_uninstall_entries),
        ("running programs", among_running_programs),
        ("default folders", in_default_folders),
    ];

    location::find(remembered, &PLACES)
}

fn in_installs_file() -> Vec<PathBuf> {
    let program_data = env::var_os("ProgramData").unwrap_or_else(|| r"C:\ProgramData".into());
    location::in_installs_file(&Path::new(&program_data).join(INSTALLS_FILE))
}

fn behind_links() -> Vec<PathBuf> {
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE]
        .into_iter()
        .filter_map(|root| registry_text(root, LINK_COMMAND, ""))
        .map(|command| program_of(&command))
        .collect()
}

fn in_uninstall_entries() -> Vec<PathBuf> {
    let mut clients = Vec::new();

    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        for entry in registry_keys(root, UNINSTALL_ENTRIES) {
            if !entry.starts_with(RIOT_ENTRY_START) {
                continue;
            }

            let entry = format!(r"{UNINSTALL_ENTRIES}\{entry}");
            let command = registry_text(root, &entry, "UninstallString");
            clients.extend(command.map(|command| program_of(&command)));
        }
    }

    clients
}

fn among_running_programs() -> Vec<PathBuf> {
    processes::ids_of(&[EXECUTABLE_NAME])
        .into_iter()
        .filter_map(processes::executable_of)
        .collect()
}

fn in_default_folders() -> Vec<PathBuf> {
    // SAFETY: Takes nothing and only returns a number.
    let drives = unsafe { GetLogicalDrives() };

    ('A'..='Z')
        .enumerate()
        .filter(|(index, _)| drives & (1 << index) != 0)
        .map(|(_, letter)| format!(r"{letter}:\"))
        .filter(|root| {
            // SAFETY: The text is alive during the call and ends with a zero.
            (unsafe { GetDriveTypeW(&HSTRING::from(root)) }) == FIXED_DRIVE
        })
        .map(|root| Path::new(&root).join(DEFAULT_PLACE).join(EXECUTABLE_NAME))
        .collect()
}

/// The program that a command line starts, which is in quotes when its path has spaces.
fn program_of(command: &str) -> PathBuf {
    let program = match command.strip_prefix('"') {
        Some(quoted) => quoted.split('"').next(),
        None => command.split(' ').next(),
    };

    PathBuf::from(program.unwrap_or_default())
}

// ---- The registry -----------------------------------------------------------------------------

/// A text from the registry. An empty `name` stands for the value of the key itself.
fn registry_text(root: HKEY, key: &str, name: &str) -> Option<String> {
    let key = HSTRING::from(key);
    let name = HSTRING::from(name);

    let mut size = 0;
    // SAFETY: Both texts outlive the call. Without a buffer it only returns the size.
    let status = unsafe {
        RegGetValueW(
            root,
            &key,
            &name,
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&raw mut size),
        )
    };

    if status != ERROR_SUCCESS {
        return None;
    }

    let mut text = vec![0_u16; (size as usize).div_ceil(size_of::<u16>())];
    // SAFETY: The buffer has at least the `size` bytes that the call may write.
    let status = unsafe {
        RegGetValueW(
            root,
            &key,
            &name,
            RRF_RT_REG_SZ,
            None,
            Some(text.as_mut_ptr().cast()),
            Some(&raw mut size),
        )
    };

    (status == ERROR_SUCCESS).then(|| processes::text_until_zero(&text))
}

/// The names of the keys inside a key of the registry.
fn registry_keys(root: HKEY, key: &str) -> Vec<String> {
    let mut opened = HKEY::default();

    // SAFETY: The text outlives the call, and `opened` is closed below.
    let status = unsafe {
        RegOpenKeyExW(
            root,
            PCWSTR(HSTRING::from(key).as_ptr()),
            None,
            KEY_READ,
            &raw mut opened,
        )
    };

    if status != ERROR_SUCCESS {
        return Vec::new();
    }

    let mut keys = Vec::new();
    for index in 0.. {
        let mut name = [0; MAX_KEY_NAME];
        let mut length = name.len() as u32;

        // SAFETY: The key is open, and the buffer is as long as `length` says.
        let status = unsafe {
            RegEnumKeyExW(
                opened,
                index,
                Some(PWSTR(name.as_mut_ptr())),
                &raw mut length,
                None,
                None,
                None,
                None,
            )
        };

        match status {
            ERROR_SUCCESS => keys.push(String::from_utf16_lossy(&name[..length as usize])),
            ERROR_MORE_DATA => {}
            _ => break,
        }
    }

    // SAFETY: The key was opened above and isn't used afterwards.
    let _ = unsafe { RegCloseKey(opened) };
    keys
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_line_starts_with_its_program() {
        let client = Path::new(r"C:\Riot Games\Riot Client\RiotClientServices.exe");
        let quoted = r#""C:\Riot Games\Riot Client\RiotClientServices.exe" --uninstall-product=x"#;

        assert_eq!(program_of(quoted), client);
        assert_eq!(
            program_of(r"C:\Riot\Client.exe %1"),
            Path::new(r"C:\Riot\Client.exe")
        );

        assert_eq!(program_of(""), Path::new(""));
    }

    #[test]
    fn the_registry_can_be_read() {
        const WINDOWS: &str = r"Software\Microsoft\Windows NT\CurrentVersion";

        assert!(registry_text(HKEY_LOCAL_MACHINE, WINDOWS, "ProductName").is_some());
        assert_eq!(registry_text(HKEY_LOCAL_MACHINE, WINDOWS, "Nothing"), None);

        assert_ne!(
            registry_keys(HKEY_LOCAL_MACHINE, UNINSTALL_ENTRIES),
            Vec::<String>::new()
        );

        assert_eq!(
            registry_keys(HKEY_LOCAL_MACHINE, r"Software\Nothing"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn default_folders_are_on_disks_that_are_built_in() {
        let on_system_drive = Path::new(r"C:\Riot Games\Riot Client").join(EXECUTABLE_NAME);
        assert!(in_default_folders().contains(&on_system_drive));
    }
}
