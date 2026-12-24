//! The drop shadow of windows without a system frame.

/// Gives `window` the shadow that framed windows have.
#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "the only way to ask Windows for a shadow around a frameless window"
)]
pub(crate) fn add(window: &winit::window::Window) {
    use windows::Win32::Graphics::Dwm::DwmExtendFrameIntoClientArea;
    use windows::Win32::UI::Controls::MARGINS;

    // The shadow comes with any frame at all. One pixel of it stays hidden under the content.
    let hidden_frame = MARGINS {
        cxLeftWidth: 0,
        cxRightWidth: 0,
        cyTopHeight: 1,
        cyBottomHeight: 0,
    };

    let Some(window) = super::win32::handle_of(window) else {
        return;
    };

    // SAFETY: The window outlives the call, and the margins are only read during it.
    let result = unsafe { DwmExtendFrameIntoClientArea(window, &raw const hidden_frame) };

    if let Err(error) = result {
        tracing::debug!(
            error = &error as &dyn std::error::Error,
            "the window has no shadow"
        );
    }
}

/// Every other system adds the shadow by itself, or leaves it to the compositor.
#[cfg(not(windows))]
pub(crate) fn add(_window: &winit::window::Window) {}
