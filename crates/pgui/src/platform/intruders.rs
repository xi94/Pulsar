//! Code that other programs run inside this one, such as overlays and some keyloggers.

/// Keeps such code out from now on, and says in the log what came in before.
#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "Windows only takes this from the program itself"
)]
pub(crate) fn keep_out() {
    use windows::Win32::System::SystemServices::PROCESS_MITIGATION_EXTENSION_POINT_DISABLE_POLICY;
    use windows::Win32::System::Threading::{
        ProcessExtensionPointDisablePolicy, SetProcessMitigationPolicy,
    };

    const DISABLE_EXTENSION_POINTS: u32 = 1;

    let mut policy = PROCESS_MITIGATION_EXTENSION_POINT_DISABLE_POLICY::default();
    policy.Anonymous.Flags = DISABLE_EXTENSION_POINTS;

    // SAFETY: The policy has the type and the size that go with its name.
    let blocked = unsafe {
        SetProcessMitigationPolicy(
            ProcessExtensionPointDisablePolicy,
            (&raw const policy).cast(),
            size_of_val(&policy),
        )
    };

    match blocked {
        Ok(()) => tracing::info!("other programs can no longer run code in this one"),
        Err(error) => tracing::warn!(%error, "other programs could not be kept out"),
    }

    if let Some(overlay) = loaded_overlay() {
        tracing::warn!(overlay, "an overlay was there before it could be kept out");
    }
}

/// The systems without such a switch.
#[cfg(not(windows))]
pub(crate) fn keep_out() {}

/// The file of a well-known overlay that is loaded into this program.
#[cfg(windows)]
#[expect(unsafe_code, reason = "Windows knows what is loaded")]
fn loaded_overlay() -> Option<&'static str> {
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::core::HSTRING;

    /// Of Discord, Steam and `RivaTuner`.
    const OVERLAYS: [&str; 3] = [
        "DiscordHook64.dll",
        "GameOverlayRenderer64.dll",
        "RTSSHooks64.dll",
    ];

    OVERLAYS.into_iter().find(|name| {
        // SAFETY: The name ends with a zero and is only read during the call.
        unsafe { GetModuleHandleW(&HSTRING::from(*name)) }.is_ok()
    })
}
