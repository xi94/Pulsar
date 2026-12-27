//! The texts and buttons of the update window for every stage.

use std::io::ErrorKind;

use pgui::prelude::*;
use updater::{Error, Progress, Stage, Updater};

use super::ReleaseNotes;
use crate::VERSION;
use crate::command::{Command, WebPage};

/// The subject of the status and the window.
#[derive(Debug, Clone, Copy)]
pub(super) enum Subject<'a> {
    ReleaseNotes(&'a ReleaseNotes),
    Checking,
    NeedsRestart,
    Stage(&'a Stage),
}

/// The contents of the window.
#[derive(Debug, Default)]
pub(super) struct Content<'a> {
    pub(super) title: String,
    pub(super) detail: String,
    pub(super) is_busy: bool,
    pub(super) progress: Option<Download>,
    pub(super) message: Option<Message>,
    pub(super) notes: &'a str,

    /// The main button comes last.
    pub(super) buttons: Vec<(Button, Action)>,
}

#[derive(Debug)]
pub(super) enum Message {
    Hint(&'static str),
    Failure(String),
}

/// The progress of the update, with a text for each end of the bar.
#[derive(Debug, Default)]
pub(super) struct Download {
    pub(super) fraction: f32,
    pub(super) caption: String,
    pub(super) speed: String,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Action {
    Close,
    Run(Command),
}

/// The texts for `subject`, and the actions it offers.
pub(super) fn describe<'a>(subject: Subject<'a>, updater: &'a Updater) -> Content<'a> {
    match subject {
        Subject::ReleaseNotes(notes) => release_notes(notes),
        Subject::Checking => checking(),
        Subject::NeedsRestart => needs_restart(),
        Subject::Stage(stage) => describe_stage(stage, updater),
    }
}

fn describe_stage<'a>(stage: &Stage, updater: &Updater) -> Content<'a> {
    let version = updater
        .manifest()
        .map_or("", |manifest| manifest.version.as_str());

    match stage {
        Stage::Idle | Stage::Checking => checking(),
        Stage::UpToDate => up_to_date(),
        Stage::CheckFailed(error) => check_failed(error),
        Stage::Available | Stage::Cancelled => available(version),
        Stage::ManualUpgrade => manual_upgrade(version),
        Stage::Downloading(progress) => under_way(progress, updater.stage(), version),
        Stage::Verifying | Stage::Installing | Stage::Installed { .. } => {
            under_way(&updater.download(), updater.stage(), version)
        }
        Stage::Failed(error) => failed(error, version),
    }
}

// ---- The buttons --------------------------------------------------------------------------------

#[track_caller]
fn close(label: &str) -> (Button, Action) {
    (Button::neutral(label), Action::Close)
}

/// The main button, which has the app do something.
#[track_caller]
fn run(label: &str, command: Command) -> (Button, Action) {
    (Button::primary(label), Action::Run(command))
}

// ---- What each of them says ---------------------------------------------------------------------

fn release_notes(notes: &ReleaseNotes) -> Content<'_> {
    Content {
        title: "What's new in Pulsar".to_owned(),
        detail: format!("Version {}", notes.version),
        notes: &notes.text,
        buttons: vec![(Button::primary("Got it"), Action::Close)],
        ..Content::default()
    }
}

fn checking() -> Content<'static> {
    Content {
        title: "Checking for updates".to_owned(),
        detail: "This only takes a moment".to_owned(),
        is_busy: true,
        buttons: vec![close("Close")],
        ..Content::default()
    }
}

fn needs_restart() -> Content<'static> {
    const HINT: &str =
        "The new version did not start by itself. Quit Pulsar and open it again to use it.";

    Content {
        title: "Restart Pulsar".to_owned(),
        detail: "The update is installed".to_owned(),
        message: Some(Message::Hint(HINT)),
        buttons: vec![close("Later"), run("Quit Pulsar", Command::Quit)],
        ..Content::default()
    }
}

fn up_to_date() -> Content<'static> {
    let check_again = Action::Run(Command::CheckForUpdates);

    Content {
        title: "You're up to date".to_owned(),
        detail: format!("Pulsar {VERSION} is the latest version"),
        buttons: vec![
            close("Close"),
            (Button::neutral("Check again"), check_again),
        ],
        ..Content::default()
    }
}

fn check_failed(error: &Error) -> Content<'static> {
    Content {
        title: "Couldn't check for updates".to_owned(),
        detail: format!("You have version {VERSION}"),
        message: Some(Message::Failure(explain(error))),
        buttons: vec![close("Close"), run("Try again", Command::CheckForUpdates)],
        ..Content::default()
    }
}

fn available(version: &str) -> Content<'static> {
    Content {
        title: "Update available".to_owned(),
        detail: format!("Version {version}"),
        buttons: vec![
            close("Later"),
            run("Install update", Command::InstallUpdate),
        ],
        ..Content::default()
    }
}

/// A version that this one cannot install by itself.
fn manual_upgrade(version: &str) -> Content<'static> {
    const HINT: &str = "This version has to be downloaded from GitHub.";

    Content {
        message: Some(Message::Hint(HINT)),
        buttons: vec![
            close("Later"),
            run("Open GitHub", Command::OpenPage(WebPage::NewestRelease)),
        ],
        ..available(version)
    }
}

/// Whether an update can still be stopped. Once files are being replaced, stopping halfway would
/// leave a broken program behind.
fn can_cancel(stage: &Stage) -> bool {
    !matches!(stage, Stage::Installing | Stage::Installed { .. })
}

fn failed(error: &Error, version: &str) -> Content<'static> {
    Content {
        title: "Update failed".to_owned(),
        detail: format!("Version {version}"),
        message: Some(Message::Failure(explain(error))),
        buttons: vec![close("Later"), run("Try again", Command::InstallUpdate)],
        ..Content::default()
    }
}

/// The window from the start of the download until the new version starts. The bar in it takes its
/// time, so the update can be further along than `progress`: that is what `stage` is for.
fn under_way(progress: &Progress, stage: &Stage, version: &str) -> Content<'static> {
    let cancel = Button::neutral("Cancel").enabled(can_cancel(stage));

    Content {
        title: format!("Updating to version {version}"),
        detail: "Pulsar restarts when it's done".to_owned(),
        progress: Some(download(progress)),
        buttons: vec![(cancel, Action::Run(Command::CancelUpdate))],
        ..Content::default()
    }
}

// ---- Texts --------------------------------------------------------------------------------------

/// A description of the error for the user.
fn explain(error: &Error) -> String {
    let reason = match error {
        Error::SignatureRejected(_) => {
            "the update isn't signed by Pulsar, so it was refused".to_owned()
        }
        Error::File { source, .. } => match source.kind() {
            ErrorKind::PermissionDenied => {
                "Pulsar isn't allowed to change the folder it is in".to_owned()
            }
            ErrorKind::StorageFull => "there isn't enough space on the disk".to_owned(),
            _ => format!("the program could not be replaced: {source}"),
        },
        _ => error.to_string(),
    };

    let mut letters = reason.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    let sentence: String = first.chain(letters).collect();

    if sentence.ends_with('.') {
        sentence
    } else {
        sentence + "."
    }
}

fn download(progress: &Progress) -> Download {
    let received = size(progress.received as f64);
    let caption = match progress.total {
        Some(total) => format!("{received} of {}", size(total as f64)),
        None => received,
    };

    let speed = if progress.bytes_per_second > 0.0 {
        format!("{}/s", size(progress.bytes_per_second))
    } else {
        String::new()
    };

    Download {
        fraction: progress.fraction(),
        caption,
        speed,
    }
}

fn size(bytes: f64) -> String {
    const KILOBYTE: f64 = 1024.0;
    const MEGABYTE: f64 = KILOBYTE * KILOBYTE;

    if bytes >= MEGABYTE {
        format!("{:.1} MB", bytes / MEGABYTE)
    } else {
        format!("{:.0} KB", bytes / KILOBYTE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reasons_are_sentences() {
        assert_eq!(
            explain(&Error::NotAProgram),
            "The download isn't a program."
        );
    }

    #[test]
    fn a_file_that_cannot_be_written_is_explained_without_its_path() {
        let explained = |kind: ErrorKind| {
            explain(&Error::File {
                action: "write",
                path: "C:/a/long/path/Pulsar.exe.update".into(),
                source: kind.into(),
            })
        };

        assert_eq!(
            explained(ErrorKind::PermissionDenied),
            "Pulsar isn't allowed to change the folder it is in."
        );

        assert_eq!(
            explained(ErrorKind::StorageFull),
            "There isn't enough space on the disk."
        );

        assert!(!explained(ErrorKind::Other).contains("path"));
    }

    #[test]
    fn a_download_without_a_total_leaves_it_out() {
        let mut progress = Progress {
            received: 3_250_586,
            total: Some(5 * 1024 * 1024),
            bytes_per_second: 512.0 * 1024.0,
        };

        let shown = download(&progress);
        assert_eq!(shown.caption, "3.1 MB of 5.0 MB");
        assert_eq!(shown.speed, "512 KB/s");

        progress.total = None;
        assert_eq!(download(&progress).caption, "3.1 MB");
    }

    #[test]
    fn an_update_cannot_be_cancelled_while_files_are_replaced() {
        let installed = Stage::Installed {
            program: "Pulsar.exe".into(),
        };

        assert!(can_cancel(&Stage::Downloading(Progress::default())));
        assert!(can_cancel(&Stage::Verifying));
        assert!(!can_cancel(&Stage::Installing));
        assert!(!can_cancel(&installed));
    }
}
