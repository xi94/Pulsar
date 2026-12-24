//! What Windows and the program itself remember about an installation.

use std::path::{Path, PathBuf};

use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::core::Result as WindowsResult;
use windows_registry::{CURRENT_USER, Key};

use crate::{Installation, Program, SETUP_ARGUMENT, STARTUP_ARGUMENT, UNINSTALL_ARGUMENT};

const UNINSTALL_KEY: &str = r"Microsoft\Windows\CurrentVersion\Uninstall";
const RUN_KEY: &str = r"Microsoft\Windows\CurrentVersion\Run";

const INSTALL_LOCATION: &str = "InstallLocation";
const SETUP_COMPLETE: &str = "SetupComplete";

/// The registry entries of one program.
#[derive(Debug, Clone)]
pub(crate) struct Registry {
    /// The program's own key.
    own: String,

    /// Its entry in the list of installed apps.
    uninstall: String,

    /// The key with what starts when the user signs in. Every program has a value in it.
    run: String,

    name: String,
}

impl Registry {
    /// The entries of the program called `name`. They are all somewhere below `root`.
    pub(crate) fn new(root: &str, name: &str) -> Self {
        Self {
            own: format!(r"{root}\{name}"),
            uninstall: format!(r"{root}\{UNINSTALL_KEY}\{name}"),
            run: format!(r"{root}\{RUN_KEY}"),
            name: name.to_owned(),
        }
    }

    pub(crate) fn installed_folder(&self) -> Option<PathBuf> {
        let folder = CURRENT_USER
            .open(&self.uninstall)
            .and_then(|key| key.get_string(INSTALL_LOCATION))
            .ok()?;

        (!folder.is_empty()).then(|| folder.into())
    }

    pub(crate) fn register(
        &self,
        program: &Program,
        installation: &Installation,
    ) -> WindowsResult<()> {
        let path = installation.program.display();
        let key = CURRENT_USER.create(&self.uninstall)?;

        key.set_string("DisplayName", &program.name)?;
        key.set_string("DisplayIcon", format!("{path},0"))?;
        key.set_string("Publisher", &program.name)?;
        key.set_string(INSTALL_LOCATION, installation.folder.display().to_string())?;
        key.set_string("InstallDate", today())?;
        key.set_string(
            "UninstallString",
            format!("\"{path}\" {UNINSTALL_ARGUMENT}"),
        )?;

        key.set_string("ModifyPath", format!("\"{path}\" {SETUP_ARGUMENT}"))?;
        key.set_string("URLInfoAbout", &program.website)?;
        key.set_u32("NoRepair", 1)?;

        write_version(&key, program, installation)
    }

    pub(crate) fn set_version(
        &self,
        program: &Program,
        installation: &Installation,
    ) -> WindowsResult<()> {
        let key = CURRENT_USER.create(&self.uninstall)?;
        write_version(&key, program, installation)
    }

    pub(crate) fn startup_command(&self) -> Option<String> {
        CURRENT_USER
            .open(&self.run)
            .and_then(|key| key.get_string(&self.name))
            .ok()
    }

    pub(crate) fn set_startup_command(&self, program: &Path) -> WindowsResult<()> {
        let command = format!("\"{}\" {STARTUP_ARGUMENT}", program.display());

        CURRENT_USER
            .create(&self.run)?
            .set_string(&self.name, command)
    }

    pub(crate) fn remove_startup_command(&self) -> WindowsResult<()> {
        let removed = CURRENT_USER
            .create(&self.run)
            .and_then(|key| key.remove_value(&self.name));

        accept_missing(removed)
    }

    pub(crate) fn is_setup_complete(&self) -> bool {
        CURRENT_USER
            .open(&self.own)
            .and_then(|key| key.get_u32(SETUP_COMPLETE))
            .is_ok_and(|value| value != 0)
    }

    pub(crate) fn mark_setup_complete(&self) -> WindowsResult<()> {
        CURRENT_USER.create(&self.own)?.set_u32(SETUP_COMPLETE, 1)
    }

    /// Removes the program's own key and its entry in the list of installed apps.
    pub(crate) fn forget(&self) -> WindowsResult<()> {
        let uninstall = accept_missing(CURRENT_USER.remove_tree(&self.uninstall));
        let own = accept_missing(CURRENT_USER.remove_tree(&self.own));

        uninstall.and(own)
    }
}

/// Writes what changes with every version.
fn write_version(key: &Key, program: &Program, installation: &Installation) -> WindowsResult<()> {
    const KILOBYTE: u64 = 1024;

    let size = installation
        .program
        .metadata()
        .map_or(0, |file| file.len().div_ceil(KILOBYTE));

    key.set_string("DisplayVersion", &program.version)?;
    key.set_u32("EstimatedSize", u32::try_from(size).unwrap_or(u32::MAX))
}

/// Something that is to be removed may be gone already.
fn accept_missing(removed: WindowsResult<()>) -> WindowsResult<()> {
    match removed {
        Err(error) if error.code() == ERROR_FILE_NOT_FOUND.to_hresult() => Ok(()),
        removed => removed,
    }
}

/// Today's date the way the list of installed apps wants it, such as `20261223`.
#[expect(unsafe_code, reason = "only the system knows the user's date")]
fn today() -> String {
    // SAFETY: The call takes nothing and cannot fail.
    let now = unsafe { GetLocalTime() };
    format!("{:04}{:02}{:02}", now.wYear, now.wMonth, now.wDay)
}
