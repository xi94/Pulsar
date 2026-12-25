//! The banners behind the library, and the user's own in place of them.

use std::path::Path;

use anyhow::Context as _;
use pgui::prelude::*;
use pgui::{FilePicker, ImageData, OpenFilePicker, PickedFile};

use super::Pulsar;
use crate::accounts::games::{Game, GameSet};
use crate::art::Picture;
use crate::storage::CustomBanners;

/// The banners the user chose, and the dialog for choosing one.
#[derive(Debug)]
pub(super) struct Banners {
    files: CustomBanners,

    /// The games that have one, so that no frame has to look at the disk.
    games: GameSet,

    /// The game a banner was asked for, until the dialog is open.
    asked_for: Option<Game>,
    picker: Option<(Game, OpenFilePicker)>,
}

impl Banners {
    pub(super) fn new(files: CustomBanners) -> Self {
        Self {
            games: files.games(),
            files,
            asked_for: None,
            picker: None,
        }
    }

    pub(super) fn games(&self) -> GameSet {
        self.games
    }

    /// Asks the user for an image in the next frame, unless they are already being asked.
    pub(super) fn choose(&mut self, game: Game) {
        if self.picker.is_none() {
            self.asked_for = Some(game);
        }
    }

    fn mark(&mut self, game: Game, has_one: bool) {
        if self.games.contains(game) != has_one {
            self.games.toggle(game);
        }
    }
}

impl Pulsar {
    /// Opens the file dialog when one was asked for, and takes the image once it is chosen.
    pub(super) fn take_chosen_banner(&mut self, ctx: &mut Context, app: &mut AppContext<'_>) {
        if let Some(game) = self.banners.asked_for.take() {
            let picker = FilePicker::new("Choose a banner image")
                .filter("Images", &["png", "jpg", "jpeg", "gif"]);

            self.banners.picker = Some((game, picker.open(app)));
        }

        let Some((game, picker)) = &self.banners.picker else {
            return;
        };

        let game = *game;
        let answer = picker.poll();
        if answer != PickedFile::Waiting {
            self.banners.picker = None;
        }

        if let PickedFile::Chosen(file) = answer {
            self.use_banner(ctx, app, game, &file);
        }
    }

    fn use_banner(&mut self, ctx: &mut Context, app: &mut AppContext<'_>, game: Game, file: &Path) {
        let image = match read_image(file) {
            Ok(image) => image,
            Err(error) => {
                tracing::warn!(error = &*error, "could not open the banner image");
                ctx.toast(Toast::error(
                    "That image couldn't be opened. Pick a PNG, JPEG or GIF file.",
                ));

                return;
            }
        };

        if let Err(error) = self.banners.files.save(game, &image) {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                "could not save the banner image"
            );

            ctx.toast(Toast::error("The banner image couldn't be saved"));
            return;
        }

        self.banners.mark(game, true);
        self.art.forget(&Picture::CustomBanner(game), app);
        self.settings.move_banner(game, None);
    }

    pub(super) fn remove_banner(&mut self, ctx: &mut Context, game: Game) {
        if let Err(error) = self.banners.files.remove(game) {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                "could not delete the banner image"
            );

            ctx.toast(Toast::error("The banner image couldn't be removed"));
            return;
        }

        self.banners.mark(game, false);
        self.settings.move_banner(game, None);
    }
}

/// Reads an image file and makes sure it can be shown.
fn read_image(file: &Path) -> anyhow::Result<Vec<u8>> {
    let bytes = std::fs::read(file).context("the file could not be read")?;
    ImageData::decode(&bytes).context("the file is not an image")?;

    Ok(bytes)
}
