//! The folders with pictures: the banners the user chose, and downloaded profile pictures.

use std::fs;
use std::path::PathBuf;

use super::files::{backup_of, read_if_present, remove_if_present, write_atomically};
use super::{Error, Result};
use crate::accounts::games::{Game, GameSet};

/// The banner images the user chose in place of the ones that come with Pulsar.
///
/// They are kept as the files they were, so an animated one stays animated.
#[derive(Debug, Clone)]
pub(crate) struct CustomBanners {
    folder: PathBuf,
}

impl CustomBanners {
    pub(super) fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// The games that have one.
    pub(crate) fn games(&self) -> GameSet {
        let mut games = GameSet::default();

        for game in Game::ALL {
            if self.path(game).is_file() {
                games.toggle(game);
            }
        }

        games
    }

    /// The image for `game`, if there is one.
    ///
    /// # Errors
    ///
    /// Fails when there is one but it cannot be read.
    pub(crate) fn read(&self, game: Game) -> Result<Option<Vec<u8>>> {
        read_if_present(&self.path(game))
    }

    /// Keeps `image` as the banner of `game`.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be written.
    pub(crate) fn save(&self, game: Game, image: &[u8]) -> Result<()> {
        fs::create_dir_all(&self.folder).map_err(Error::file("create", &self.folder))?;
        write_atomically(&self.path(game), image)
    }

    /// Goes back to the banner that comes with Pulsar.
    ///
    /// # Errors
    ///
    /// Fails when the user's image is there but cannot be deleted.
    pub(crate) fn remove(&self, game: Game) -> Result<()> {
        let path = self.path(game);
        remove_if_present(&path)?;
        remove_if_present(&backup_of(&path))
    }

    fn path(&self, game: Game) -> PathBuf {
        self.folder.join(game.file_name())
    }
}

/// Downloaded profile pictures, by the key from
/// [`AccountStats::icon_in`](crate::accounts::stats::AccountStats::icon_in).
#[derive(Debug, Clone)]
pub(crate) struct ProfilePictures {
    folder: PathBuf,
}

impl ProfilePictures {
    pub(super) fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    pub(crate) fn has(&self, key: u32) -> bool {
        self.path(key).is_file()
    }

    /// The image file kept under `key`, if there is one.
    ///
    /// # Errors
    ///
    /// Fails when there is one but it cannot be read.
    pub(crate) fn read(&self, key: u32) -> Result<Option<Vec<u8>>> {
        read_if_present(&self.path(key))
    }

    /// Keeps `image` under `key`.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be written.
    pub(crate) fn save(&self, key: u32, image: &[u8]) -> Result<()> {
        fs::create_dir_all(&self.folder).map_err(Error::file("create", &self.folder))?;
        write_atomically(&self.path(key), image)
    }

    fn path(&self, key: u32) -> PathBuf {
        self.folder.join(format!("{key}.image"))
    }
}
