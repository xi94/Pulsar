//! Installs the test program itself, with folders and registry entries that only the test uses.

#![expect(unsafe_code, reason = "a shortcut can only be read through COM")]

use std::thread;
use std::time::{Duration, Instant};

use tempfile::TempDir;
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile, STGM_READ,
};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::core::{HSTRING, Interface as _};
use windows_registry::CURRENT_USER;

use super::*;
use crate::shortcut::Com;

/// An installer whose traces are gone after the test.
struct TestInstaller {
    installer: Installer,
    folder: TempDir,
    registry: String,
}

impl TestInstaller {
    fn new(test: &str) -> Self {
        let name = format!("installer-test-{}-{test}", std::process::id());
        let folder = tempfile::tempdir().expect("a temporary folder");
        let registry = format!(r"Software\{name}");

        let desktop = folder.path().join("desktop");
        let start_menu = folder.path().join("start menu");
        for folder in [&desktop, &start_menu] {
            fs::create_dir_all(folder).expect("the folder for temporary files is writable");
        }

        let program = Program {
            name: "Notes".to_owned(),
            file_name: "Notes.exe".to_owned(),
            version: "1.2.0".to_owned(),
            description: "Quick notes".to_owned(),
            website: "https://example.com".to_owned(),
            taskbar_id: "com.example.Notes".to_owned(),
        };

        let installer = Installer {
            registry: Registry::new(&registry, &program.name),
            places: Places::Test {
                desktop,
                start_menu,
            },
            program,
        };

        Self {
            installer,
            folder,
            registry,
        }
    }

    fn uninstall_value(&self, name: &str) -> String {
        let key = format!(
            r"{}\Microsoft\Windows\CurrentVersion\Uninstall\Notes",
            self.registry
        );

        CURRENT_USER
            .open(key)
            .and_then(|key| key.get_string(name))
            .expect("the program is registered")
    }
}

impl Drop for TestInstaller {
    fn drop(&mut self) {
        let _ = CURRENT_USER.remove_tree(&self.registry);
    }
}

#[test]
fn a_program_is_installed_and_removed_without_a_trace() -> Result<()> {
    let test = TestInstaller::new("round-trip");
    let installer = &test.installer;
    let folder = installer.folder_inside(&test.folder.path().join("R&D 100%"));

    assert_eq!(installer.find(), None);
    assert!(!installer.is_setup_complete());

    let options = Options {
        starts_with_system: true,
        ..Options::default()
    };

    let installation = installer.copy_into(&folder)?;
    installer.apply(&installation, options)?;
    installer.register(&installation)?;
    installer.mark_setup_complete()?;

    assert_eq!(installer.find().as_ref(), Some(&installation));
    assert_eq!(installer.options(), options);
    assert!(installer.is_setup_complete());
    assert!(!installation.is_running());

    let program = installation.program.display();
    assert_eq!(test.uninstall_value("DisplayVersion"), "1.2.0");
    assert_eq!(
        test.uninstall_value("UninstallString"),
        format!("\"{program}\" --uninstall")
    );

    assert_eq!(
        installer.registry.startup_command(),
        Some(format!("\"{program}\" --startup"))
    );

    let leftover = folder.join("Notes.exe.old");
    fs::write(&leftover, "from an update").expect("the folder was just created");

    assert_eq!(installer.remove_files(&installation)?, None);
    installer.unregister()?;

    assert!(!folder.exists());
    assert_eq!(installer.find(), None);
    assert!(!installer.is_setup_complete());
    assert_eq!(
        installer.options(),
        Options {
            desktop_shortcut: false,
            start_menu_shortcut: false,
            starts_with_system: false,
        }
    );

    // Whatever is gone already does not get in the way.
    installer.unregister()
}

#[test]
fn the_shell_removes_a_program_from_any_folder() -> Result<()> {
    const PATIENCE: Duration = Duration::from_secs(12);
    const PAUSE: Duration = Duration::from_millis(100);

    let test = TestInstaller::new("shell");
    let folder = test.folder.path().join("R&D 100% ^(new)");
    let installation = test.installer.copy_into(&folder)?;
    fs::write(folder.join("Notes.exe.old"), "from an update").expect("the folder is writable");

    PendingRemoval::new(installation).finish_after_exit()?;

    let deadline = Instant::now() + PATIENCE;
    while folder.exists() && Instant::now() < deadline {
        thread::sleep(PAUSE);
    }

    assert!(!folder.exists());
    Ok(())
}

#[test]
fn a_folder_with_other_files_stays() -> Result<()> {
    let test = TestInstaller::new("other-files");
    let folder = test.folder.path().join("Notes");
    let installation = test.installer.copy_into(&folder)?;

    let other = folder.join("holiday.jpg");
    fs::write(&other, "a picture").expect("the folder was just created");

    assert_eq!(test.installer.remove_files(&installation)?, None);
    assert!(other.is_file());
    assert!(!installation.program.exists());

    Ok(())
}

#[test]
fn a_shortcut_belongs_to_the_window_in_the_taskbar() -> Result<()> {
    let test = TestInstaller::new("shortcut");
    let installation = test
        .installer
        .copy_into(&test.folder.path().join("Notes"))?;

    test.installer.apply(&installation, Options::default())?;

    let shortcut = test.installer.desktop_shortcut()?;
    let _com = Com::start();

    // SAFETY: COM runs on this thread until the end of the test.
    let id = unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
            .expect("Windows has shortcuts");

        let file: IPersistFile = link.cast().expect("a shortcut is a file");
        file.Load(&HSTRING::from(shortcut.as_path()), STGM_READ)
            .expect("the shortcut was written");

        let properties: IPropertyStore = link.cast().expect("a shortcut has properties");
        properties
            .GetValue(&PKEY_AppUserModel_ID)
            .expect("the shortcut has an id")
            .to_string()
    };

    assert_eq!(id, "com.example.Notes");
    Ok(())
}

#[test]
fn a_chosen_folder_gets_one_for_the_program() {
    let test = TestInstaller::new("folders");
    let inside = |folder: &str| test.installer.folder_inside(Path::new(folder));

    assert_eq!(inside(r"D:\Apps"), Path::new(r"D:\Apps\Notes"));
    assert_eq!(inside(r"D:\"), Path::new(r"D:\Notes"));
    assert_eq!(inside(r"D:\Apps\notes\"), Path::new(r"D:\Apps\notes"));
}
