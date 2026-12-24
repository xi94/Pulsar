//! Shortcuts on the desktop and in the start menu.

#![expect(unsafe_code, reason = "Windows only makes shortcuts through COM")]

use std::path::Path;

use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize, IPersistFile,
};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, PSCoerceToCanonicalValue};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::core::{HSTRING, Interface as _, Result as WindowsResult};

use crate::{Installation, Program};

/// Writes a shortcut to the installed program, replacing the one that is there.
pub(crate) fn write(
    shortcut: &Path,
    installation: &Installation,
    program: &Program,
) -> WindowsResult<()> {
    let _com = Com::start();
    let target = HSTRING::from(installation.program.as_path());

    // SAFETY: COM runs on this thread until the end of the function, and all texts live as long.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&target)?;
        link.SetWorkingDirectory(&HSTRING::from(installation.folder.as_path()))?;
        link.SetIconLocation(&target, 0)?;
        link.SetDescription(&HSTRING::from(&program.description))?;

        // Without it, a pinned shortcut and the window would be two icons in the taskbar.
        let mut id = PROPVARIANT::from(program.taskbar_id.as_str());
        PSCoerceToCanonicalValue(&PKEY_AppUserModel_ID, &raw mut id)?;

        let properties: IPropertyStore = link.cast()?;
        properties.SetValue(&PKEY_AppUserModel_ID, &raw const id)?;
        properties.Commit()?;

        let file: IPersistFile = link.cast()?;
        file.Save(&HSTRING::from(shortcut), true)
    }
}

/// COM on this thread, for as long as this is alive.
pub(crate) struct Com {
    must_end: bool,
}

impl Com {
    pub(crate) fn start() -> Self {
        // SAFETY: Every successful start is undone once, on the same thread. It only fails when the
        // thread uses COM in another way already, which is as good.
        let started = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };

        Self {
            must_end: started.is_ok(),
        }
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.must_end {
            // SAFETY: This belongs to the successful start of this value.
            unsafe { CoUninitialize() };
        }
    }
}
