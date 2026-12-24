//! The client as an application that macOS knows, for finding and starting it.

#![expect(
    unsafe_code,
    reason = "macOS answers with pointers when it has started a program"
)]

use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use block2::RcBlock;
use objc2_app_kit::{NSRunningApplication, NSWorkspace, NSWorkspaceOpenConfiguration};
use objc2_foundation::{NSArray, NSError, NSString, NSURL};

use super::EXECUTABLE_IN_BUNDLE;

const BUNDLE_ID: &str = "com.riotgames.RiotGames.RiotClient";

/// How long macOS may take to start a program.
const LAUNCH_PATIENCE: Duration = Duration::from_secs(15);

/// Asks macOS where the client is, which knows every application that it has seen.
pub(super) fn installed() -> Vec<PathBuf> {
    NSWorkspace::sharedWorkspace()
        .URLForApplicationWithBundleIdentifier(&NSString::from_str(BUNDLE_ID))
        .and_then(|bundle| bundle.path())
        .map(|bundle| Path::new(&bundle.to_string()).join(EXECUTABLE_IN_BUNDLE))
        .into_iter()
        .collect()
}

/// The bundle that has this executable in its usual place.
fn bundle_of(executable: &Path) -> Option<&Path> {
    let depth = Path::new(EXECUTABLE_IN_BUNDLE).components().count();

    executable
        .ends_with(EXECUTABLE_IN_BUNDLE)
        .then(|| executable.ancestors().nth(depth))
        .flatten()
}

/// Starts the application that `executable` belongs to, and returns its process.
pub(super) fn open(executable: &Path, arguments: &[&str]) -> io::Result<libc::pid_t> {
    let bundle = bundle_of(executable).ok_or(io::ErrorKind::NotFound)?;
    let bundle = NSURL::fileURLWithPath(&NSString::from_str(&bundle.to_string_lossy()));

    let arguments: Vec<_> = arguments
        .iter()
        .map(|argument| NSString::from_str(argument))
        .collect();

    let configuration = NSWorkspaceOpenConfiguration::configuration();
    configuration.setCreatesNewApplicationInstance(true);
    configuration.setArguments(&NSArray::from_retained_slice(&arguments));

    let (sender, answer) = mpsc::channel();

    let on_opened = RcBlock::new(
        move |application: *mut NSRunningApplication, error: *mut NSError| {
            // SAFETY: macOS gives either null or an object that lives for the length of this call.
            let (application, error) = unsafe { (application.as_ref(), error.as_ref()) };

            let opened = application
                .map(NSRunningApplication::processIdentifier)
                .ok_or_else(|| {
                    let reason = error.map(|error| error.localizedDescription().to_string());
                    io::Error::other(reason.unwrap_or_else(|| "macOS gave no reason".to_owned()))
                });

            let _ = sender.send(opened);
        },
    );

    NSWorkspace::sharedWorkspace().openApplicationAtURL_configuration_completionHandler(
        &bundle,
        &configuration,
        Some(&on_opened),
    );

    answer
        .recv_timeout(LAUNCH_PATIENCE)
        .unwrap_or_else(|_| Err(io::ErrorKind::TimedOut.into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundle_is_found_from_its_executable() {
        let executable = "/Apps/Riot Client.app/Contents/MacOS/RiotClientServices";

        assert_eq!(
            bundle_of(Path::new(executable)),
            Some(Path::new("/Apps/Riot Client.app"))
        );

        assert_eq!(bundle_of(Path::new("/Apps/RiotClientServices")), None);
    }
}
