//! The folder with the user's own themes, one file for each.

use std::fs::{self, File};
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};

use anyhow::Context as _;

use super::files::{backup_of, remove_if_present, write_atomically};
use super::{Error, Result};
use crate::settings::{CustomTheme, CustomThemes, MAX_SHARED_THEME_BYTES};

/// The folder of the themes, with their state when they were last read or written.
///
/// The files are the same as the ones people share, so one that is put into the folder shows up the
/// next time Pulsar starts.
#[derive(Debug)]
pub(super) struct ThemeFolder {
    folder: PathBuf,
    saved: Vec<CustomTheme>,
}

impl ThemeFolder {
    pub(super) fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            saved: Vec::new(),
        }
    }

    /// Adds the themes in the folder to `themes`. Files that hold none are left alone.
    pub(super) fn load_into(&mut self, themes: &mut CustomThemes) {
        let files = self.files().unwrap_or_else(|error| {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "could not look for themes"
            );

            Vec::new()
        });

        let mut found = Vec::new();
        let mut unreadable = Vec::new();

        for file in files {
            match read_theme(&self.folder.join(&file)) {
                Ok(theme) => found.push(CustomTheme { file, ..theme }),
                Err(error) => {
                    tracing::warn!(file, error = &*error, "could not read a theme");
                    unreadable.push(file);
                }
            }
        }

        self.saved.clone_from(&found);
        themes.take_in(found, unreadable);
    }

    /// The names of the files that could be themes, in alphabetical order.
    fn files(&self) -> Result<Vec<String>> {
        let entries = match fs::read_dir(&self.folder) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            entries => entries.map_err(Error::file("read", &self.folder))?,
        };

        let mut files = Vec::new();
        for entry in entries {
            let entry = entry.map_err(Error::file("read", &self.folder))?;
            let path = entry.path();

            let is_theme = path.extension().is_some_and(|extension| {
                extension.eq_ignore_ascii_case(CustomTheme::FILE_EXTENSION)
            });

            if is_theme
                && path.is_file()
                && let Ok(name) = entry.file_name().into_string()
            {
                files.push(name);
            }
        }

        files.sort_by_key(|name| name.to_lowercase());
        Ok(files)
    }

    /// Writes the themes that changed, and deletes the files of those that are gone. A file that
    /// was put into the folder in the meantime is kept under another name.
    ///
    /// # Errors
    ///
    /// Fails when a file cannot be written or deleted. The next call tries again.
    pub(super) fn save(&mut self, themes: &[CustomTheme]) -> Result<()> {
        if self.saved == themes {
            return Ok(());
        }

        fs::create_dir_all(&self.folder).map_err(Error::file("create", &self.folder))?;

        for theme in themes {
            if self.saved.contains(theme) {
                continue;
            }

            let text = theme.to_shared_text().map_err(Error::Encode)?;
            let known = self
                .saved
                .iter()
                .position(|saved| saved.shares_file_with(theme));

            if known.is_none() {
                self.make_room(theme, &text, themes)?;
            }

            write_atomically(&self.folder.join(&theme.file), text.as_bytes())?;

            // From here on the file is known, even if a later one cannot be written.
            match known {
                Some(index) => self.saved[index] = theme.clone(),
                None => self.saved.push(theme.clone()),
            }
        }

        let is_gone =
            |saved: &&CustomTheme| !themes.iter().any(|theme| theme.shares_file_with(saved));

        for theme in self.saved.iter().filter(is_gone) {
            let path = self.folder.join(&theme.file);
            remove_if_present(&path)?;
            remove_if_present(&backup_of(&path))?;
        }

        self.saved = themes.to_vec();
        Ok(())
    }

    /// Moves a file from elsewhere out of the way of a new `theme`. It gets a name that none of the
    /// `themes` has, and shows up under that the next time Pulsar starts.
    fn make_room(&self, theme: &CustomTheme, text: &str, themes: &[CustomTheme]) -> Result<()> {
        let path = self.folder.join(&theme.file);
        let is_same = || fs::read(&path).is_ok_and(|current| current == text.as_bytes());
        if !path.exists() || is_same() {
            return Ok(());
        }

        let free = theme.first_file_name(|file| {
            let is_taken = |theme: &CustomTheme| theme.file.to_lowercase() == file.to_lowercase();
            !self.folder.join(file).exists() && !themes.iter().any(is_taken)
        });

        fs::rename(&path, self.folder.join(&free)).map_err(Error::file("move", &path))?;
        tracing::info!("kept a theme file under another name");

        Ok(())
    }
}

/// Reads a theme from a file, which anyone may have written.
///
/// # Errors
///
/// Fails when the file cannot be read or is no theme.
pub(crate) fn read_theme(file: &Path) -> anyhow::Result<CustomTheme> {
    // One byte more than allowed is enough to see that a file is too long.
    let limit = MAX_SHARED_THEME_BYTES as u64 + 1;
    let mut text = String::new();

    File::open(file)
        .context("the file could not be opened")?
        .take(limit)
        .read_to_string(&mut text)
        .context("the file could not be read")?;

    CustomTheme::from_shared_text(&text)
}
