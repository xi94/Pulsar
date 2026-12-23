//! Installing and removing Pulsar in the background, while the window shows how far it is.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};
use std::{fs, thread};

use installer::{Error, Installation, Installer, Options, PendingRemoval};
use pgui::{RunningCopy, Waker};

use crate::identity;

/// How long Pulsar gets to save its work and close.
pub(super) const CLOSE_PATIENCE: Duration = Duration::from_secs(10);

/// Every step stays on screen for this long. Most take no time, and would only flicker.
const MIN_STEP_TIME: Duration = Duration::from_millis(280);

/// What there is to do.
#[derive(Debug, Clone)]
pub(super) enum Task {
    Install {
        folder: PathBuf,
        options: Options,
    },

    /// Changes the shortcuts of an installed Pulsar.
    Change {
        installation: Installation,
        options: Options,
    },

    Uninstall {
        installation: Installation,

        /// The data folder, if the accounts and settings are to be deleted as well.
        data: Option<PathBuf>,
    },
}

impl Task {
    pub(super) fn steps(&self) -> &'static [&'static str] {
        match self {
            Self::Install { .. } => &["Copying Pulsar", "Creating shortcuts", "Registering Pulsar"],
            Self::Change { .. } => &["Updating shortcuts"],
            Self::Uninstall { .. } => &["Closing Pulsar", "Removing Pulsar", "Cleaning up"],
        }
    }
}

/// What a finished task leaves for later.
#[derive(Debug, Clone, Default)]
pub(super) struct Done {
    /// The program that was installed.
    pub(super) installed: Option<PathBuf>,

    /// What only works once this program has ended.
    pub(super) removal: Option<PendingRemoval>,
}

#[derive(Debug)]
enum Progress {
    NextStep,
    Finished(Result<Done, String>),
}

/// A task that is running or has finished.
#[derive(Debug)]
pub(super) struct Job {
    pub(super) task: Task,
    progress: Receiver<Progress>,

    /// How many steps are done.
    step: usize,
    result: Option<Result<Done, String>>,
}

impl Job {
    pub(super) fn start(installer: &Installer, task: Task, waker: Waker) -> Self {
        let (sender, progress) = mpsc::channel();
        let mut worker = Worker {
            installer: installer.clone(),
            sender,
            waker,
            step_started: Instant::now(),
        };

        let work = task.clone();
        let started = thread::Builder::new()
            .name("setup".to_owned())
            .spawn(move || worker.run(work));

        let result = started.err().map(|error| {
            tracing::error!(%error, "the setup thread could not start");
            Err("Something went wrong. Try again.".to_owned())
        });

        Self {
            task,
            progress,
            step: 0,
            result,
        }
    }

    /// Takes in what has happened. Returns the result once there is one.
    pub(super) fn poll(&mut self) -> Option<&Result<Done, String>> {
        for progress in self.progress.try_iter() {
            match progress {
                Progress::NextStep => self.step += 1,
                Progress::Finished(result) => self.result = Some(result),
            }
        }

        self.result.as_ref()
    }

    pub(super) fn result(&self) -> Option<&Result<Done, String>> {
        self.result.as_ref()
    }

    /// What is being done at the moment.
    pub(super) fn step_label(&self) -> &'static str {
        let steps = self.task.steps();
        steps[self.step.min(steps.len() - 1)]
    }

    /// How far the task is, from 0 to 1. It only gets to 1 when everything worked.
    pub(super) fn fraction(&self) -> f32 {
        /// A step counts as half done while it runs.
        const RUNNING_STEP: f32 = 0.5;
        const MAX_WHILE_RUNNING: f32 = 0.96;

        if matches!(self.result, Some(Ok(_))) {
            return 1.0;
        }

        let steps = self.task.steps().len() as f32;
        ((self.step as f32 + RUNNING_STEP) / steps).min(MAX_WHILE_RUNNING)
    }
}

/// The part of a job that runs on its own thread.
struct Worker {
    installer: Installer,
    sender: Sender<Progress>,
    waker: Waker,
    step_started: Instant,
}

impl Worker {
    fn run(&mut self, task: Task) {
        let result = match task {
            Task::Install { folder, options } => self.install(&folder, options),
            Task::Change {
                installation,
                options,
            } => {
                self.set_options(&installation, options);
                Ok(Done::default())
            }
            Task::Uninstall { installation, data } => self.uninstall(&installation, data),
        };

        self.finish_step();
        self.report(Progress::Finished(result));
    }

    fn install(&mut self, folder: &Path, options: Options) -> Result<Done, String> {
        let installation = self.installer.copy_into(folder).map_err(explain)?;

        self.next_step();
        self.set_options(&installation, options);

        self.next_step();
        self.installer.register(&installation).map_err(explain)?;
        if let Err(error) = self.installer.mark_setup_complete() {
            warn(&error, "the setup will be offered again");
        }

        Ok(Done {
            installed: Some(installation.program),
            removal: None,
        })
    }

    fn uninstall(
        &mut self,
        installation: &Installation,
        data: Option<PathBuf>,
    ) -> Result<Done, String> {
        if !close_pulsar(Some(installation)) {
            return Err("Pulsar is still open. Close it and try again.".to_owned());
        }

        // The files go first. When they are in use, nothing else has been removed yet.
        self.next_step();
        let removal = self.installer.remove_files(installation).map_err(explain)?;

        self.next_step();
        if let Err(error) = self.installer.unregister() {
            warn(&error, "something of the installation is left");
        }

        if let Some(data) = data {
            delete_data(&data);
        }

        Ok(Done {
            installed: None,
            removal,
        })
    }

    /// A shortcut that cannot be made is no reason to stop. The user can still start Pulsar.
    fn set_options(&self, installation: &Installation, options: Options) {
        if let Err(error) = self.installer.apply(installation, options) {
            warn(&error, "not every shortcut could be changed");
        }
    }

    fn next_step(&mut self) {
        self.finish_step();
        self.report(Progress::NextStep);
    }

    fn finish_step(&mut self) {
        let shown_until = self.step_started + MIN_STEP_TIME;
        thread::sleep(shown_until.saturating_duration_since(Instant::now()));

        self.step_started = Instant::now();
    }

    fn report(&self, progress: Progress) {
        // The window may be closed already. The work is finished all the same.
        let _ = self.sender.send(progress);
        self.waker.wake();
    }
}

/// Closes Pulsar if it runs, or only the installed copy if there is one given. Returns whether it is
/// gone.
pub(super) fn close_pulsar(only: Option<&Installation>) -> bool {
    let Some(running) = RunningCopy::find(&identity::of_app()) else {
        return true;
    };

    let is_other_copy = only.is_some_and(|installation| {
        running
            .program()
            .is_some_and(|program| !installation.is_at(&program))
    });

    is_other_copy || running.quit(CLOSE_PATIENCE)
}

/// Deletes the accounts and settings. Whatever path this gets, it only ever deletes a folder that is
/// named like Pulsar's own.
fn delete_data(folder: &Path) {
    let is_pulsars = folder
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case(identity::NAME));

    if !is_pulsars {
        tracing::warn!("the data folder has another name, so it stays");
        return;
    }

    if let Err(error) = fs::remove_dir_all(folder) {
        tracing::warn!(%error, "not all of the data folder could be deleted");
    }
}

fn warn(error: &Error, message: &str) {
    let error: &dyn std::error::Error = error;
    tracing::warn!(error, "{message}");
}

/// Says in the user's words why it did not work.
#[allow(
    clippy::needless_pass_by_value,
    reason = "it takes the place of the error"
)]
fn explain(error: Error) -> String {
    use std::io::ErrorKind;

    /// Another program has the file open, or a part of it.
    const IN_USE: [i32; 2] = [32, 33];

    tracing::error!(
        error = &error as &dyn std::error::Error,
        "the setup did not work"
    );

    let message = match &error {
        Error::CreateFolder { .. } => "Pulsar can't create that folder. Pick another one.",
        Error::Copy { source, .. } => match source.kind() {
            ErrorKind::PermissionDenied => "Pulsar can't write to that folder. Pick another one.",
            ErrorKind::StorageFull => "There isn't enough space on that drive.",
            _ if source
                .raw_os_error()
                .is_some_and(|code| IN_USE.contains(&code)) =>
            {
                "Pulsar is open from that folder. Close it and try again."
            }
            _ => "Pulsar couldn't be copied there. Pick another folder.",
        },
        Error::Delete { .. } => "Pulsar's files are in use. Close it and try again.",
        Error::Registry(_) => "Pulsar couldn't be added to your apps list.",
        _ => "Something went wrong. Try again.",
    };

    message.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_folder_named_like_pulsars_is_deleted() {
        let parent = std::env::temp_dir().join(format!("setup-job-{}", std::process::id()));
        let own = parent.join(identity::NAME);
        let other = parent.join("Holiday pictures");

        for folder in [&own, &other] {
            fs::create_dir_all(folder).expect("the folder for temporary files is writable");
            delete_data(folder);
        }

        let (own_is_left, other_is_left) = (own.exists(), other.exists());
        let _ = fs::remove_dir_all(&parent);

        assert!(!own_is_left);
        assert!(other_is_left);
    }

    #[test]
    fn a_program_in_use_is_told_apart_from_a_folder_without_access() {
        let copy_error = |code: i32| {
            explain(Error::Copy {
                path: PathBuf::from("Pulsar.exe"),
                source: std::io::Error::from_raw_os_error(code),
            })
        };

        assert!(copy_error(32).contains("open from that folder"));
        assert!(copy_error(5).contains("can't write"));
        assert!(copy_error(112).contains("enough space"));
    }
}
