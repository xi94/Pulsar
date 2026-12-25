//! Keeping Pulsar up to date.

use std::process::Command as Process;

use pgui::Waker;
use pgui::prelude::*;
use updater::{Source, Stage, Updater, Version};

use super::Pulsar;
use crate::VERSION;
use crate::command::WebPage;
use crate::identity::{IS_RELEASED, WEBSITE};
use crate::screens::update_status::{ReleaseNotes, UpdateStatus};
use crate::settings::Settings;

/// The public half of the key releases are signed with.
const RELEASE_KEY: [u8; 32] = [
    0xD0, 0x82, 0xF5, 0xE2, 0x12, 0xC9, 0x37, 0x3F, 0x4E, 0xEE, 0x56, 0x8D, 0xA3, 0x32, 0x8A, 0x64,
    0x3E, 0x73, 0x86, 0xBA, 0x0F, 0xE6, 0x13, 0xC3, 0x7F, 0x70, 0x23, 0x76, 0x63, 0x73, 0xF5, 0xE3,
];

/// The variable that points a debug build to another manifest, to try out updates without a real
/// release.
const TEST_MANIFEST_VARIABLE: &str = "PULSAR_UPDATE_MANIFEST";

/// What is new in this version, or nothing in a build without release notes.
const RELEASE_NOTES: &str = include_str!(concat!(env!("OUT_DIR"), "/release-notes.txt"));

/// The page of the newest release.
fn newest_release() -> String {
    format!("{WEBSITE}/releases/latest")
}

/// The address of the newest release's manifest.
fn manifest_url() -> String {
    format!("{}/download/update.json", newest_release())
}

/// The state of the updates between frames.
#[derive(Debug)]
pub(super) struct Updates {
    pub(super) updater: Updater,
    pub(super) status: UpdateStatus,

    /// Whether this build ever gets updates. One that is made for trying things out does not.
    follows_releases: bool,

    /// Whether this is the first start of a new version, and nobody was told yet.
    was_just_updated: bool,

    /// Whether the new version was told to start.
    was_restarted: bool,

    /// The message about an update. A click on it opens the window.
    message: Option<ToastId>,
}

impl Updates {
    /// Starts looking for an update, and remembers which version runs in `settings`.
    pub(super) fn start(settings: &mut Settings, waker: Waker) -> Self {
        let current = Version::parse(VERSION).unwrap_or_default();
        let test_manifest = std::env::var(TEST_MANIFEST_VARIABLE)
            .ok()
            .filter(|_| !IS_RELEASED);

        let is_test = test_manifest.is_some();
        let follows_releases = is_test || IS_RELEASED;
        let source = Source {
            manifest_url: test_manifest.unwrap_or_else(manifest_url),
            user_agent: format!("Pulsar/{VERSION}"),
            key: RELEASE_KEY,
            current,
            can_install: cfg!(windows) && follows_releases,
        };

        let wake = move || {
            waker.wake();
        };

        let mut updater = if is_test {
            Updater::for_local_tests(source, wake)
        } else {
            Updater::new(source, wake)
        };

        if follows_releases {
            updater.check();
        }

        let mut updates = Self {
            updater,
            status: UpdateStatus::default(),
            follows_releases,
            was_just_updated: false,
            was_restarted: false,
            message: None,
        };

        updates.remember_version(settings);
        updates
    }

    /// Notices from freshly loaded `settings` whether this version is new, and writes it into them.
    pub(super) fn remember_version(&mut self, settings: &mut Settings) {
        let last_version = std::mem::replace(&mut settings.last_run_version, VERSION.to_owned());
        self.was_just_updated = !last_version.is_empty() && last_version != VERSION;
    }

    /// What is new in this version. A build without notes of its own only knows it from the server,
    /// once that was asked about updates.
    pub(super) fn release_notes(&self) -> Option<&str> {
        let published = self
            .updater
            .manifest()
            .filter(|manifest| manifest.version == VERSION)
            .map(|manifest| &*manifest.notes);

        std::iter::once(RELEASE_NOTES)
            .chain(published)
            .map(str::trim)
            .find(|notes| !notes.is_empty())
    }

    /// Looks for an update without telling the user about it.
    pub(super) fn check_quietly(&mut self) {
        if self.follows_releases {
            self.updater.check();
        }
    }
}

impl Pulsar {
    pub(super) fn check_for_updates(&mut self, ctx: &mut Context) {
        ctx.close_popup();

        self.updates.updater.check();
        self.updates.status.begin_check();
    }

    /// Shows what is new in this version, in the window that says it after an update.
    pub(super) fn show_release_notes(&mut self, ctx: &Context) {
        let Some(text) = self.updates.release_notes().map(str::to_owned) else {
            return;
        };

        let notes = ReleaseNotes {
            version: VERSION.to_owned(),
            text,
        };

        self.screens.about.close();
        self.updates.status.show_release_notes(ctx, notes);
    }

    pub(super) fn open_page(&mut self, ctx: &mut Context, page: WebPage) {
        self.updates.status.close();
        self.screens.about.close();

        let address = match page {
            WebPage::Repository => WEBSITE.to_owned(),
            WebPage::NewestRelease => newest_release(),
        };

        if let Err(error) = open::that_detached(address) {
            tracing::warn!(%error, ?page, "could not open the browser");
            ctx.toast(Toast::error("The page could not be opened"));
        }
    }

    /// Takes in what happened to the update, and restarts once it is installed.
    pub(super) fn follow_updates(&mut self, ctx: &mut Context, app: &mut AppContext<'_>) {
        if let Some(message) = self.updates.message
            && ctx.take_toast_click(message)
        {
            self.updates.status.open(ctx);
        }

        if self.updates.updater.poll() {
            self.announce_update(ctx);
        }

        let Updates {
            updater, status, ..
        } = &mut self.updates;

        let stage = updater.stage();
        status.follow(ctx, stage);

        // A login in progress has the Riot Client hidden, so it gets to finish first.
        let is_ready = status.is_ready_to_restart(stage);
        if is_ready && !self.updates.was_restarted && !self.logins.is_running() {
            self.updates.was_restarted = true;
            self.restart_updated(ctx, app);
        }
    }

    /// Whether an update is under way, during which nothing else can be done.
    pub(super) fn is_updating(&self) -> bool {
        let Updates {
            updater, status, ..
        } = &self.updates;
        status.blocks_app(updater.stage())
    }

    /// Says that there is an update, or that it failed, unless the user is looking at it anyway.
    fn announce_update(&mut self, ctx: &mut Context) {
        if self.updates.status.is_watched() {
            return;
        }

        let updater = &self.updates.updater;
        let message = match (updater.stage(), updater.manifest()) {
            (Stage::Available | Stage::ManualUpgrade, Some(manifest)) => {
                Toast::new(format!("Version {} is out", manifest.version))
                    .icon(Icon::Download)
                    .action("View")
            }
            (Stage::Failed(_), _) => {
                Toast::error("The update could not be installed").action("View")
            }
            _ => return,
        };

        if self.settings.notifications {
            self.updates.message = Some(ctx.toast(message));
        }
    }

    /// Says what is new at the first start of a new version, once the vault is open.
    pub(super) fn announce_new_version(&mut self, ctx: &mut Context) {
        if self.lock.is_active() || !std::mem::take(&mut self.updates.was_just_updated) {
            return;
        }

        let version = std::mem::take(&mut self.settings.release_notes_version);
        let text = std::mem::take(&mut self.settings.release_notes);

        if version == VERSION && !text.is_empty() {
            let notes = ReleaseNotes { version, text };
            self.updates.status.show_release_notes(ctx, notes);
        } else {
            let message = Toast::success(format!("Updated to {VERSION}"));
            self.notify(ctx, message);
        }
    }

    /// Starts the new version and closes this one, or asks the user to when that does not work.
    fn restart_updated(&mut self, ctx: &mut Context, app: &mut AppContext<'_>) {
        let Stage::Installed { program } = self.updates.updater.stage() else {
            return;
        };

        let program = program.clone();

        if let Some(manifest) = self.updates.updater.manifest() {
            self.settings
                .release_notes_version
                .clone_from(&manifest.version);

            self.settings.release_notes.clone_from(&manifest.notes);
        }

        // What could not be saved would be gone with this version, so the user gets to decide.
        if !self.save_everything(ctx) {
            self.updates.status.ask_for_restart();
            ctx.request_repaint();
            return;
        }

        // The new version would otherwise take this one for a copy that is already open.
        app.release_instance();

        match Process::new(&program).spawn() {
            Ok(_) => app.exit(),
            Err(error) => {
                tracing::error!(%error, "could not start the new version");
                self.updates.status.ask_for_restart();
                ctx.request_repaint();
            }
        }
    }
}
