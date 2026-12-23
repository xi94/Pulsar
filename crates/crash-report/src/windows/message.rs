//! Telling the user about a crash, from a fresh copy of the program.

use std::path::Path;
use std::process::Command;
use std::{env, iter};

use windows::Win32::Foundation::{FreeLibrary, HWND, LPARAM, S_FALSE, S_OK, WPARAM};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::UI::Controls::{
    TASKDIALOG_BUTTON, TASKDIALOG_NOTIFICATIONS, TASKDIALOGCONFIG, TASKDIALOGCONFIG_0,
    TD_ERROR_ICON, TDF_SIZE_TO_CONTENT, TDN_BUTTON_CLICKED,
};
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
use windows::core::{BOOL, HRESULT, HSTRING, PCWSTR, s, w};

/// Says that the program was only started to show the message. What to show comes after it.
const ARGUMENT: &str = "--show-crash-report";

const OPEN_FOLDER: i32 = 1001;
const CLOSE: i32 = 1002;

/// The function that shows a dialog with buttons of our own. A program only gets it when its
/// manifest asks for it, so it has to be looked up.
type ShowTaskDialog =
    unsafe extern "system" fn(*const TASKDIALOGCONFIG, *mut i32, *mut i32, *mut BOOL) -> HRESULT;

/// Starts a copy of the program that shows the message, since this one is about to end.
pub(super) fn ask_for(error: &str, place: &str, report: Option<&Path>) {
    let started = env::current_exe().and_then(|program| {
        Command::new(program)
            .arg(ARGUMENT)
            .args([error, place])
            .args(report)
            .spawn()
    });

    if let Err(error) = started {
        tracing::error!(%error, "nobody can tell the user about the crash");
    }
}

pub(crate) fn show_if_asked(program: &str, version: &str) -> bool {
    let mut arguments = env::args_os().skip(1);
    if arguments.next().is_none_or(|first| first != ARGUMENT) {
        return false;
    }

    let mut text = || {
        let argument = arguments.next().unwrap_or_default();
        argument.to_string_lossy().into_owned()
    };

    let (error, place, report) = (text(), text(), text());

    let title = format!("{program} has stopped working");
    let saved = if report.is_empty() {
        "The crash report could not be saved.".to_owned()
    } else {
        format!("A crash report was saved on this computer:\n{report}")
    };

    let content = format!(
        "An unexpected error occurred and the app needs to close.\n\nError: {error}\nLocation: \
         {place}\nVersion: {version}\n\n{saved}"
    );

    let folder = Path::new(&report).parent().unwrap_or(Path::new(""));
    if !show_dialog(program, &title, &content, folder) {
        show_plain_message(program, &format!("{title}\n\n{content}"));
    }

    true
}

/// Returns whether the system has such dialogs.
fn show_dialog(program: &str, title: &str, content: &str, folder: &Path) -> bool {
    let [program, title, content, folder] = [
        HSTRING::from(program),
        HSTRING::from(title),
        HSTRING::from(content),
        HSTRING::from(folder),
    ];

    let buttons = [
        TASKDIALOG_BUTTON {
            nButtonID: OPEN_FOLDER,
            pszButtonText: w!("Open crash folder"),
        },
        TASKDIALOG_BUTTON {
            nButtonID: CLOSE,
            pszButtonText: w!("Close"),
        },
    ];

    let dialog = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags: TDF_SIZE_TO_CONTENT,
        pszWindowTitle: PCWSTR(program.as_ptr()),
        Anonymous1: TASKDIALOGCONFIG_0 {
            pszMainIcon: TD_ERROR_ICON,
        },
        pszMainInstruction: PCWSTR(title.as_ptr()),
        pszContent: PCWSTR(content.as_ptr()),
        cButtons: buttons.len() as u32,
        pButtons: buttons.as_ptr(),
        nDefaultButton: CLOSE,
        pfCallback: Some(on_dialog),
        lpCallbackData: folder.as_ptr() as isize,
        ..TASKDIALOGCONFIG::default()
    };

    // SAFETY: The function has the signature that Windows documents for this name. All texts and
    // buttons live until the dialog is closed, and the library stays loaded until then.
    unsafe {
        let Ok(library) = LoadLibraryW(w!("comctl32.dll")) else {
            return false;
        };

        let is_shown = GetProcAddress(library, s!("TaskDialogIndirect")).is_some_and(|show| {
            let show: ShowTaskDialog = std::mem::transmute(show);
            show(
                &raw const dialog,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
            .is_ok()
        });

        let _ = FreeLibrary(library);
        is_shown
    }
}

/// Opens the folder without closing the dialog. `folder` is the text that the dialog was given.
unsafe extern "system" fn on_dialog(
    _window: HWND,
    notification: TASKDIALOG_NOTIFICATIONS,
    button: WPARAM,
    _details: LPARAM,
    folder: isize,
) -> HRESULT {
    if notification != TDN_BUTTON_CLICKED || button.0 != OPEN_FOLDER as usize {
        return S_OK;
    }

    // SAFETY: The text ends with a zero and lives for as long as the dialog.
    let folder = unsafe { PCWSTR(folder as *const u16).to_string() };
    if let Ok(folder) = folder
        && !folder.is_empty()
        && let Err(error) = Command::new("explorer").arg(folder).spawn()
    {
        tracing::warn!(%error, "the crash folder could not be opened");
    }

    S_FALSE
}

fn show_plain_message(title: &str, text: &str) {
    let [title, text] = [title, text].map(|text| -> Vec<u16> {
        // A text for Windows ends with a zero.
        text.encode_utf16().chain(iter::once(0)).collect()
    });

    // SAFETY: Both texts end with a zero and live until the message is closed.
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(text.as_ptr()),
            PCWSTR(title.as_ptr()),
            MB_OK | MB_ICONERROR,
        );
    }
}
