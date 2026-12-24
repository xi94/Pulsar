//! Themes that come from somebody else, or go to them, as a file or as text.

use std::path::Path;

use anyhow::Context as _;
use pgui::prelude::*;
use pgui::{FilePicker, OpenFilePicker, PickedFile};

use super::Pulsar;
use crate::command::SharePlace;
use crate::settings::CustomTheme;
use crate::storage::read_theme;

/// What a file dialog was opened for.
#[derive(Debug)]
enum Errand {
    Import,
    Export(Box<CustomTheme>),
}

/// The file dialog for themes.
#[derive(Debug, Default)]
pub(super) struct ThemeFiles {
    /// What a dialog was asked for, until it is open.
    asked_for: Option<Errand>,
    picker: Option<(Errand, OpenFilePicker)>,
}

impl ThemeFiles {
    /// Opens a dialog in the next frame, unless there is one already.
    fn ask(&mut self, errand: Errand) {
        if self.picker.is_none() {
            self.asked_for = Some(errand);
        }
    }
}

impl Pulsar {
    pub(super) fn import_theme(&mut self, ctx: &mut Context, place: SharePlace) {
        match place {
            SharePlace::File => self.theme_files.ask(Errand::Import),
            SharePlace::Clipboard => {
                let text = ctx.clipboard().text().unwrap_or_default();
                self.edit_shared_theme(ctx, CustomTheme::from_shared_text(&text));
            }
        }
    }

    pub(super) fn export_theme(
        &mut self,
        ctx: &mut Context,
        theme: Box<CustomTheme>,
        place: SharePlace,
    ) {
        if place == SharePlace::File {
            self.theme_files.ask(Errand::Export(theme));
            return;
        }

        match theme.to_shared_text() {
            Ok(text) => {
                ctx.clipboard().set_text(&text);
                ctx.toast(
                    Toast::new("Theme copied. Paste it anywhere to share it.").icon(Icon::Check),
                );
            }
            Err(error) => {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    "could not copy the theme"
                );

                ctx.toast(Toast::new("The theme couldn't be copied."));
            }
        }
    }

    /// Opens the file dialog when one was asked for, and goes on once a file is chosen.
    pub(super) fn follow_theme_files(&mut self, ctx: &mut Context, app: &AppContext<'_>) {
        if let Some(errand) = self.theme_files.asked_for.take() {
            let picker = picker_for(&errand).open(app);
            self.theme_files.picker = Some((errand, picker));
        }

        let answer = match &self.theme_files.picker {
            Some((_, picker)) => picker.poll(),
            None => return,
        };

        if answer == PickedFile::Waiting {
            return;
        }

        let Some((errand, _)) = self.theme_files.picker.take() else {
            return;
        };

        let PickedFile::Chosen(file) = answer else {
            return;
        };

        match errand {
            Errand::Import => self.edit_shared_theme(ctx, read_theme(&file)),
            Errand::Export(theme) => save_theme(ctx, &theme, &file),
        }
    }

    /// Shows a theme in the editor, where the user sees it before it is saved.
    fn edit_shared_theme(&mut self, ctx: &mut Context, theme: anyhow::Result<CustomTheme>) {
        match theme {
            Ok(theme) => self.screens.settings.import_theme(theme, &self.settings),
            Err(error) => {
                tracing::warn!(error = &*error, "could not import a theme");
                ctx.toast(Toast::new("That isn't a Pulsar theme."));
            }
        }
    }
}

fn picker_for(errand: &Errand) -> FilePicker {
    let picker = match errand {
        Errand::Import => FilePicker::new("Import a theme"),
        Errand::Export(theme) => FilePicker::new("Export the theme").save_as(file_name(theme)),
    };

    picker.filter("Pulsar theme", &[CustomTheme::FILE_EXTENSION])
}

/// The name that is suggested for the file of an exported theme.
fn file_name(theme: &CustomTheme) -> String {
    format!("{}.{}", theme.file_stem(), CustomTheme::FILE_EXTENSION)
}

fn save_theme(ctx: &mut Context, theme: &CustomTheme, file: &Path) {
    let saved = theme
        .to_shared_text()
        .context("the theme could not be written as text")
        .and_then(|text| std::fs::write(file, text).context("the file could not be written"));

    let message = match saved {
        Ok(()) => Toast::new("Theme saved.").icon(Icon::Check),
        Err(error) => {
            tracing::error!(error = &*error, "could not export the theme");
            Toast::new("The theme couldn't be saved there.")
        }
    };

    ctx.toast(message);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_theme_can_be_read_from_the_file_it_was_saved_in() {
        let folder = std::env::temp_dir().join(format!("pulsar-theme-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder for the test");

        let theme = CustomTheme::default();
        let file = folder.join(file_name(&theme));
        save_theme(&mut Context::new(), &theme, &file);

        assert_eq!(read_theme(&file).ok(), Some(theme));
        assert!(read_theme(&folder.join("missing.json")).is_err());

        std::fs::remove_dir_all(&folder).expect("the test's own folder");
    }
}
