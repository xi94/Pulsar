//! What the taskbar knows about the program.

/// Has Windows treat all windows and shortcuts with this `id` as one program. Without it, a pinned
/// icon and the running window can show up as two.
#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "Windows only takes this from the program itself"
)]
pub(crate) fn name_program(id: &str) {
    use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
    use windows::core::HSTRING;

    // SAFETY: The text ends with a zero and is only read during the call.
    if let Err(error) = unsafe { SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(id)) } {
        tracing::debug!(%error, "the taskbar does not know the program by its name");
    }
}

/// Other systems know a program by its bundle or its desktop file.
#[cfg(not(windows))]
pub(crate) fn name_program(_id: &str) {}
