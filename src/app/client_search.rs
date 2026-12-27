//! Asking the user where the Riot Client is.

use std::path::{Path, PathBuf};

use pgui::prelude::*;
use pgui::{FilePicker, OpenFilePicker, PickedFile};

use super::Pulsar;
use super::logins::Target;

/// The dialog for finding the Riot Client.
#[derive(Debug, Default)]
pub(super) struct ClientSearch {
    /// Whether the dialog opens in the next frame.
    is_asked_for: bool,
    picker: Option<OpenFilePicker>,

    /// The login that needs the client, to go on with once it is found.
    login: Option<Target>,
}

impl ClientSearch {
    pub(super) fn ask(&mut self) {
        self.is_asked_for = true;
        self.login = None;
    }

    pub(super) fn ask_and_log_in(&mut self, target: Target) {
        self.is_asked_for = true;
        self.login = Some(target);
    }
}

impl Pulsar {
    /// Opens the file dialog when it was asked for, and takes the client once it is chosen.
    pub(super) fn take_chosen_client(&mut self, ctx: &mut Context, app: &AppContext<'_>) {
        let is_asked_for = std::mem::take(&mut self.client_search.is_asked_for);
        if is_asked_for && self.client_search.picker.is_none() {
            let picker = FilePicker::new("Locate the Riot Client")
                .start_in(self.client_folder())
                .filter("Riot Client", &[riot_client::EXECUTABLE_EXTENSION]);

            self.client_search.picker = Some(picker.open(app));
        }

        let Some(picker) = &self.client_search.picker else {
            return;
        };

        let answer = picker.poll();
        if answer != PickedFile::Waiting {
            self.client_search.picker = None;
        }

        let PickedFile::Chosen(file) = answer else {
            return;
        };

        let Some(client) = riot_client::executable_near(&file) else {
            let name = riot_client::EXECUTABLE_NAME;
            ctx.toast(Toast::error(format!(
                "That isn't the Riot Client. Pick {name}."
            )));

            return;
        };

        self.settings.riot_client_path = client.to_string_lossy().into_owned();

        let login = self.client_search.login.take();
        match login.filter(|login| self.vault.accounts.get(login.account).is_some()) {
            Some(target) => self.log_in(ctx, target),
            None => self.notify(ctx, Toast::success("Riot Client location saved")),
        }
    }

    /// The folder to start looking in: beside the client that is known, or where it usually is.
    fn client_folder(&self) -> PathBuf {
        let known = Path::new(&self.settings.riot_client_path);

        known
            .parent()
            .filter(|folder| folder.is_dir())
            .map_or_else(|| riot_client::DEFAULT_FOLDER.into(), Into::into)
    }
}
