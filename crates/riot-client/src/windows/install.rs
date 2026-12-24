//! Finding out where the Riot Client is installed.

use std::env;
use std::path::{Path, PathBuf};

use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
use windows::core::HSTRING;
use windows_registry::{CURRENT_USER, Key, LOCAL_MACHINE};

use super::processes;
use crate::location::{self, EXECUTABLE_NAME, Place};

const INSTALLS_FILE: &str = r"Riot Games\RiotClientInstalls.json";
const DEFAULT_PLACE: &str = r"Riot Games\Riot Client";

/// The registry key with the command for links that begin with `riotclient:`.
const LINK_COMMAND: &str = r"Software\Classes\riotclient\shell\open\command";

const UNINSTALL_ENTRIES: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
const RIOT_ENTRY_START: &str = "Riot Game ";

/// The value `GetDriveTypeW` returns for a built-in disk.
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
    [CURRENT_USER, LOCAL_MACHINE]
        .into_iter()
        .filter_map(|root| registry_text(root, LINK_COMMAND, ""))
        .map(|command| program_of(&command))
        .collect()
}

fn in_uninstall_entries() -> Vec<PathBuf> {
    let mut clients = Vec::new();

    for root in [CURRENT_USER, LOCAL_MACHINE] {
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

/// A text from the registry. An empty `name` stands for the value of the key itself.
fn registry_text(root: &Key, key: &str, name: &str) -> Option<String> {
    root.open(key).and_then(|key| key.get_string(name)).ok()
}

/// The names of the keys inside a key of the registry.
fn registry_keys(root: &Key, key: &str) -> Vec<String> {
    root.open(key)
        .and_then(|key| Ok(key.keys()?.collect()))
        .unwrap_or_default()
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

        assert!(registry_text(LOCAL_MACHINE, WINDOWS, "ProductName").is_some());
        assert_eq!(registry_text(LOCAL_MACHINE, WINDOWS, "Nothing"), None);

        assert_ne!(
            registry_keys(LOCAL_MACHINE, UNINSTALL_ENTRIES),
            Vec::<String>::new()
        );

        assert_eq!(
            registry_keys(LOCAL_MACHINE, r"Software\Nothing"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn default_folders_are_on_disks_that_are_built_in() {
        let on_system_drive = Path::new(r"C:\Riot Games\Riot Client").join(EXECUTABLE_NAME);
        assert!(in_default_folders().contains(&on_system_drive));
    }
}
