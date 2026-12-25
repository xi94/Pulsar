//! Pulsar: every account of every game in one place, one click away from playing.
//!
//! The library sits behind a lock screen, since it holds passwords. Once it is open, a rail of
//! games runs down the left and the accounts of the chosen game fill the rest.
//!
//! `--demo` adds a few made-up accounts after unlocking, and the `PULSAR_DATA_DIR` environment
//! variable moves the data folder, so the app can be tried out without touching real accounts. On
//! Windows, `--startup` says that the system started Pulsar and not the user, so it can stay out of
//! the way. `--setup` and `--uninstall` open the window that installs and removes Pulsar instead.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod accounts;
mod app;
mod art;
mod background;
mod command;
mod demo;
mod folders;
mod identity;
mod logging;
mod ranks;
mod renderer_trial;
mod screens;
mod settings;
mod setup;
mod storage;
mod style;
mod text;

use std::path::PathBuf;
#[cfg(windows)]
use std::process::Command as Process;

use anyhow::Context as _;
use crash_report::CrashReports;
#[cfg(windows)]
use pgui::RunningCopy;
use pgui::{AppOptions, Claim, RendererSettings, ScreenPoint, SingleInstance};
use updater::Startup;

use crate::app::{Launch, Pulsar};
use crate::logging::DiagnosticLog;
use crate::renderer_trial::RendererTrial;
use crate::settings::{MIN_WINDOW_SIZE, Settings};
use crate::storage::Storage;

/// The version of this build. Only the manifest sets it.
pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The folder for crash reports, inside the data folder.
const CRASH_FOLDER: &str = "crashes";

/// Starts Pulsar without asking if it should be installed.
#[cfg(windows)]
const SKIP_SETUP_ARGUMENT: &str = "--skip-setup";

pub(crate) const APP_ICON: &[u8] = include_bytes!("../assets/app-icon-256.png");

fn main() -> anyhow::Result<()> {
    if crash_report::show_message_if_asked(identity::NAME, VERSION) {
        return Ok(());
    }

    let update = updater::finish_interrupted_update();
    if matches!(update, Ok(Startup::Leave)) {
        return Ok(());
    }

    let folder = folders::data_folder().context("could not find a place for Pulsar's data")?;
    let log = logging::start(&folder);
    report_crashes(folder.join(CRASH_FOLDER));

    #[cfg(windows)]
    if let Some(purpose) = setup_purpose() {
        return show_setup(purpose, folder);
    }

    let instance = match SingleInstance::claim(identity::of_app()) {
        Claim::First(instance) => instance,
        Claim::Taken(running) => {
            let is_shown = running.show();
            tracing::info!(is_shown, "pulsar runs already");
            return Ok(());
        }
    };

    setup::refresh_registration();

    run(folder, log, instance, update.err()).inspect_err(|error| {
        let error: &(dyn std::error::Error + 'static) = error.as_ref();
        tracing::error!(error, "pulsar could not run");
    })
}

/// Pulsar works without reports as well, so nothing here stops it.
fn report_crashes(folder: PathBuf) {
    let reports = CrashReports {
        program: identity::NAME,
        version: VERSION,
        folder,
    };

    if let Err(error) = reports.install() {
        tracing::warn!(
            error = &error as &dyn std::error::Error,
            "crashes will not be reported"
        );
    }
}

/// The reason to show the setup window instead of Pulsar, if there is one.
#[cfg(windows)]
fn setup_purpose() -> Option<setup::Purpose> {
    if has_argument(installer::UNINSTALL_ARGUMENT) {
        return Some(setup::Purpose::Uninstall);
    }

    if has_argument(installer::SETUP_ARGUMENT) {
        return Some(setup::Purpose::Manage);
    }

    // Nobody waits for a question when Windows started Pulsar, or when it runs already.
    let is_asked = !is_autostart()
        && !has_argument(SKIP_SETUP_ARGUMENT)
        && setup::is_undecided()
        && RunningCopy::find(&identity::of_app()).is_none();

    is_asked.then_some(setup::Purpose::FirstRun)
}

/// Shows the setup window, and does what is left to do after it.
#[cfg(windows)]
fn show_setup(purpose: setup::Purpose, folder: PathBuf) -> anyhow::Result<()> {
    // Only the looks come from the settings, so the defaults do as well.
    let settings = Storage::open(folder.clone())
        .and_then(|mut storage| storage.load_settings())
        .unwrap_or_default();

    let ending = match setup::run(purpose, &settings, folder) {
        Ok(ending) => ending,
        Err(error) if purpose == setup::Purpose::FirstRun => {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                "the setup could not be offered"
            );

            setup::Ending {
                starts_portable: true,
                ..setup::Ending::default()
            }
        }
        Err(error) => return Err(error).context("the setup window failed"),
    };

    // A program can only open a window like this once, so Pulsar needs one of its own.
    if ending.starts_portable {
        std::env::current_exe()
            .and_then(|program| {
                Process::new(program)
                    .args(std::env::args_os().skip(1))
                    .arg(SKIP_SETUP_ARGUMENT)
                    .spawn()
            })
            .context("could not start Pulsar after the setup")?;
    }

    if let Some(removal) = ending.removal {
        removal
            .finish_after_exit()
            .context("the program could not be deleted")?;
    }

    Ok(())
}

/// Whether the system started Pulsar and not the user. Only the installer sets that up.
fn is_autostart() -> bool {
    #[cfg(windows)]
    return has_argument(installer::STARTUP_ARGUMENT);

    #[cfg(not(windows))]
    false
}

fn has_argument(name: &str) -> bool {
    std::env::args().any(|argument| argument == name)
}

/// Runs Pulsar until its window closes. `update_problem` is what went wrong while cleaning up after
/// an update, before there was a log to write it to.
fn run(
    folder: PathBuf,
    log: DiagnosticLog,
    instance: SingleInstance,
    update_problem: Option<updater::Error>,
) -> anyhow::Result<()> {
    let mut storage = Storage::open(folder).context("could not open the data folder")?;

    // The defaults are enough to show the window, which then says what is wrong.
    let (settings, settings_error) = match storage.load_settings() {
        Ok(settings) => (settings, None),
        Err(error) => (Settings::default(), Some(error)),
    };

    if let Some(error) = &settings_error {
        tracing::error!(
            error = error as &dyn std::error::Error,
            "could not load the settings"
        );
    }

    log.set_enabled(settings.diagnostic_log);

    // The copy that runs is a good one all the same.
    if let Some(error) = update_problem {
        tracing::warn!(
            error = &error as &dyn std::error::Error,
            "could not clean up after an update"
        );
    }

    let renderer_trial = RendererTrial::begin(storage.folder(), settings.renderer);

    let (min_width, min_height) = MIN_WINDOW_SIZE;
    let position = settings.window_position.map(|(x, y)| ScreenPoint { x, y });
    let options = AppOptions::new(identity::NAME)
        .with_size(settings.window_width as f32, settings.window_height as f32)
        .with_min_size(min_width as f32, min_height as f32)
        .with_position(position)
        .with_icon(APP_ICON)
        .with_theme(settings.current_theme())
        .with_style(style::of(&settings))
        .with_renderer(RendererSettings {
            preferred_api: renderer_trial.renderer(),
            ..RendererSettings::default()
        })
        .with_instance(instance)
        .with_injection_blocked(settings.block_overlay_injection);

    let launch = Launch {
        adds_demo_accounts: has_argument("--demo"),
        is_autostart: is_autostart(),
        storage,
        settings,
        settings_error,
        renderer_trial,
        log,
    };

    pgui::run(options, |app| Pulsar::new(app, launch)).context("the window failed")
}
