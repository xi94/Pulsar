//! The folders that Windows has for programs and shortcuts.

use std::path::PathBuf;

use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_LocalAppData, FOLDERID_Programs, FOLDERID_System,
    FOLDERID_UserProgramFiles, KF_FLAG_DEFAULT, SHGetKnownFolderPath,
};
use windows::core::GUID;

use crate::{Error, Result};

/// The folders for shortcuts.
#[derive(Debug, Clone)]
pub(crate) enum Places {
    /// The desktop and start menu of the user.
    User,

    /// Folders that nobody looks at.
    #[cfg(test)]
    Test {
        desktop: PathBuf,
        start_menu: PathBuf,
    },
}

impl Places {
    pub(crate) fn of_user() -> Self {
        Self::User
    }

    pub(crate) fn desktop(&self) -> Result<PathBuf> {
        match self {
            Self::User => known_folder(&FOLDERID_Desktop),
            #[cfg(test)]
            Self::Test { desktop, .. } => Ok(desktop.clone()),
        }
    }

    pub(crate) fn start_menu(&self) -> Result<PathBuf> {
        match self {
            Self::User => known_folder(&FOLDERID_Programs),
            #[cfg(test)]
            Self::Test { start_menu, .. } => Ok(start_menu.clone()),
        }
    }
}

/// The folder for programs that only one user has.
pub(crate) fn user_programs() -> Result<PathBuf> {
    // Windows only knows it once something was installed there.
    known_folder(&FOLDERID_UserProgramFiles)
        .or_else(|_| Ok(known_folder(&FOLDERID_LocalAppData)?.join("Programs")))
}

/// The folder with Windows' own programs.
pub(crate) fn system() -> Result<PathBuf> {
    known_folder(&FOLDERID_System)
}

#[expect(unsafe_code, reason = "only the system knows where its folders are")]
fn known_folder(id: &GUID) -> Result<PathBuf> {
    // SAFETY: The returned text ends with a zero, and it is freed once after it was copied.
    unsafe {
        let path = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).map_err(Error::FindFolder)?;
        let folder = PathBuf::from(path.to_hstring().to_os_string());
        CoTaskMemFree(Some(path.as_ptr().cast()));

        Ok(folder)
    }
}
