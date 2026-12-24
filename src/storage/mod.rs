//! The files Pulsar keeps: the settings, the encrypted accounts and the user's own themes and banners.
//!
//! Every file is replaced in one step and the version before it stays next to it as a `.bak`, so
//! a crash or a full disk never costs more than the last change. When a file does not load, it is
//! not written for the rest of the run, since saving would replace what might still be rescued.

mod error;
mod themes;
mod vault_file;

use std::fs::{self, File};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use vault::{DataKey, Sealed};

use crate::accounts::games::{Game, GameSet};
use crate::accounts::library::Library;
use crate::settings::Settings;

pub(crate) use error::{Error, Result};
use themes::ThemeFolder;
pub(crate) use themes::read_theme;

const FORMAT_VERSION: u32 = 1;
const SETTINGS_FILE: &str = "settings.json";
const VAULT_FILE: &str = "accounts.vault";
const THEMES_FOLDER: &str = "themes";
const BANNERS_FOLDER: &str = "banners";
const PROFILE_PICTURES_FOLDER: &str = "profile_icons";

/// Where a vault goes that cannot be opened when the user starts over.
const OLD_VAULT_FOLDER: &str = "old-vault";

/// The encrypted vault as it is on disk.
#[derive(Serialize, Deserialize)]
struct Envelope {
    #[serde(default)]
    format_version: u32,
    #[serde(flatten)]
    accounts: Sealed,
}

/// Accounts that are encrypted and ready to be written.
#[derive(Debug)]
struct SealedVault {
    text: Vec<u8>,
    fingerprint: [u8; 32],
}

/// Pulsar's data folder.
#[derive(Debug)]
pub(crate) struct Storage {
    folder: PathBuf,
    themes: ThemeFolder,
    settings_are_safe: bool,
    vault_is_safe: bool,

    /// The fingerprint of the accounts as they were last loaded or saved. Every encryption gives
    /// other bytes, so this is how unchanged accounts are noticed.
    saved_accounts: Option<[u8; 32]>,

    /// The accounts that could not be written. They are newer than the ones on disk, and still there
    /// after the vault was locked, since nobody can read them without the key.
    unsaved_accounts: Option<SealedVault>,
}

impl Storage {
    /// Uses `folder`, creating it if it is not there.
    ///
    /// # Errors
    ///
    /// Fails when the folder cannot be created.
    pub(crate) fn open(folder: PathBuf) -> Result<Self> {
        fs::create_dir_all(&folder).map_err(Error::file("create", &folder))?;
        Ok(Self {
            themes: ThemeFolder::new(folder.join(THEMES_FOLDER)),
            folder,
            settings_are_safe: true,
            vault_is_safe: true,
            saved_accounts: None,
            unsaved_accounts: None,
        })
    }

    /// The folder everything is in.
    pub(crate) fn folder(&self) -> &Path {
        &self.folder
    }

    /// Whether the settings can be saved, which they cannot after failing to load.
    pub(crate) fn can_save_settings(&self) -> bool {
        self.settings_are_safe
    }

    /// Whether the accounts can be saved, which they cannot after failing to load.
    pub(crate) fn can_save_accounts(&self) -> bool {
        self.vault_is_safe
    }

    fn settings_path(&self) -> PathBuf {
        self.folder.join(SETTINGS_FILE)
    }

    fn vault_path(&self) -> PathBuf {
        self.folder.join(VAULT_FILE)
    }

    /// Reads the settings and the user's themes, or gives the defaults when there are none yet. A theme
    /// that cannot be read is left out, and its file stays as it is.
    ///
    /// # Errors
    ///
    /// Fails when neither the file nor its backup is readable, or when there is a vault but
    /// nothing to open it with. Neither file is written from then on, because a new master
    /// password would replace accounts that might still be rescued.
    pub(crate) fn load_settings(&mut self) -> Result<Settings> {
        let path = self.settings_path();
        let loaded = load_with_backup(&path, |bytes| {
            Settings::from_json(bytes).map_err(|source| Error::Damaged {
                path: path.clone(),
                source,
            })
        });

        let settings = loaded.and_then(|settings| {
            let mut settings = settings.unwrap_or_default();
            if settings.master_key.is_none() && self.vault_path().exists() {
                return Err(Error::VaultWithoutKey);
            }

            self.themes.load_into(&mut settings.custom_themes);
            Ok(settings)
        });

        self.settings_are_safe = settings.is_ok();
        self.vault_is_safe = settings.is_ok();
        settings
    }

    /// Saves the user's themes and then the settings, which may be the last place that still has a theme
    /// from an older version.
    ///
    /// # Errors
    ///
    /// Fails with [`Error::SavingPaused`] after the settings did not load, and when one of the files
    /// cannot be written.
    pub(crate) fn save_settings(&mut self, settings: &Settings) -> Result<()> {
        let path = self.settings_path();
        if !self.settings_are_safe {
            return Err(Error::SavingPaused { path });
        }

        self.themes.save(settings.custom_themes.list())?;

        let text = serde_json::to_vec_pretty(settings).map_err(Error::Encode)?;
        write_atomically(&path, &text)
    }

    /// Makes the settings' backup the same as the settings. After a change of the master password it
    /// would still open the vault with the old one.
    ///
    /// # Errors
    ///
    /// Fails with [`Error::SavingPaused`] after the settings did not load, and when the backup
    /// cannot be written.
    pub(crate) fn renew_settings_backup(&self) -> Result<()> {
        let path = self.settings_path();
        if !self.settings_are_safe {
            return Err(Error::SavingPaused { path });
        }

        let backup = with_suffix(&path, ".bak");
        fs::copy(&path, &backup).map_err(Error::file("write", &backup))?;
        Ok(())
    }

    /// Decrypts the accounts, or gives an empty library when there is no vault yet. Accounts that could
    /// not be saved come before the ones on disk.
    ///
    /// # Errors
    ///
    /// Fails when neither the vault nor its backup opens with `key`. The vault is not written
    /// from then on.
    pub(crate) fn load_library(&mut self, key: &DataKey) -> Result<Library> {
        let path = self.vault_path();
        let open = |bytes: &[u8]| {
            let envelope: Envelope =
                serde_json::from_slice(bytes).map_err(|source| Error::Damaged {
                    path: path.clone(),
                    source,
                })?;

            let plain = key.open(&envelope.accounts)?;
            Ok((vault_file::decode(&plain)?, key.fingerprint(&plain)))
        };

        if let Some(unsaved) = &self.unsaved_accounts {
            return open(&unsaved.text).map(|(library, _)| library);
        }

        let loaded = load_with_backup(&path, open);

        self.vault_is_safe = loaded.is_ok();
        let (library, fingerprint) = loaded?.unzip();
        self.saved_accounts = fingerprint;
        Ok(library.unwrap_or_default())
    }

    /// Encrypts and saves the accounts. Does nothing when they are as they were last saved. When they
    /// cannot be written, [`save_unsaved_accounts`](Self::save_unsaved_accounts) tries again.
    ///
    /// # Errors
    ///
    /// Fails with [`Error::SavingPaused`] after the vault or the settings did not load, and when
    /// the file cannot be written.
    pub(crate) fn save_library(&mut self, library: &Library, key: &DataKey) -> Result<()> {
        if !self.vault_is_safe {
            return Err(Error::SavingPaused {
                path: self.vault_path(),
            });
        }

        let plain = vault_file::encode(library)?;
        let fingerprint = key.fingerprint(&plain);
        if self.saved_accounts == Some(fingerprint) {
            self.unsaved_accounts = None;
            return Ok(());
        }

        let envelope = Envelope {
            format_version: FORMAT_VERSION,
            accounts: key.seal(&plain)?,
        };

        self.unsaved_accounts = Some(SealedVault {
            text: serde_json::to_vec(&envelope).map_err(Error::Encode)?,
            fingerprint,
        });

        self.save_unsaved_accounts()
    }

    /// Tries once more to write the accounts that could not be saved, if there are any. It does not need
    /// the key, so it also works while the vault is locked.
    ///
    /// # Errors
    ///
    /// Fails when the file still cannot be written.
    pub(crate) fn save_unsaved_accounts(&mut self) -> Result<()> {
        let path = self.vault_path();

        if let Some(unsaved) = &self.unsaved_accounts {
            write_atomically(&path, &unsaved.text)?;
            self.saved_accounts = Some(unsaved.fingerprint);
            self.unsaved_accounts = None;
        }

        Ok(())
    }

    /// Deletes the vault and allows saving again, for starting over with a new master password.
    /// The backup stays where it is, as a last way back.
    ///
    /// # Errors
    ///
    /// Fails when the file is there but cannot be deleted.
    pub(crate) fn delete_vault(&mut self) -> Result<()> {
        remove_if_present(&self.vault_path())?;

        self.saved_accounts = None;
        self.unsaved_accounts = None;
        self.settings_are_safe = true;
        self.vault_is_safe = true;
        Ok(())
    }

    /// Moves the vault, the settings and their backups into a folder of their own, for starting over
    /// when the vault cannot be opened. Moving them back undoes it. Load the settings again afterwards.
    ///
    /// # Errors
    ///
    /// Fails when one of the files cannot be moved. All of them stay where they are then.
    pub(crate) fn set_vault_aside(&mut self) -> Result<()> {
        let folder = self.unused_folder(OLD_VAULT_FOLDER);
        fs::create_dir_all(&folder).map_err(Error::file("create", &folder))?;

        let mut moved = Vec::new();
        for file in [self.vault_path(), self.settings_path()] {
            for path in [with_suffix(&file, ".bak"), file] {
                let Some(name) = path.file_name() else {
                    continue;
                };

                let place = folder.join(name);
                match fs::rename(&path, &place).map_err(Error::file("move", &path)) {
                    Ok(()) => moved.push((path, place)),
                    Err(error) if error.is_missing_file() => {}
                    Err(error) => {
                        put_back(&moved, &folder);
                        return Err(error);
                    }
                }
            }
        }

        self.saved_accounts = None;
        self.unsaved_accounts = None;
        Ok(())
    }

    /// A folder that is not there yet, called `name` or `name` with a number.
    fn unused_folder(&self, name: &str) -> PathBuf {
        let mut folder = self.folder.join(name);
        let mut number = 1;

        while folder.exists() {
            number += 1;
            folder = self.folder.join(format!("{name}-{number}"));
        }

        folder
    }

    /// The banners the user chose.
    pub(crate) fn banners(&self) -> CustomBanners {
        CustomBanners {
            folder: self.folder.join(BANNERS_FOLDER),
        }
    }

    /// The profile pictures that were downloaded.
    pub(crate) fn profile_pictures(&self) -> ProfilePictures {
        ProfilePictures {
            folder: self.folder.join(PROFILE_PICTURES_FOLDER),
        }
    }
}

/// The banner images the user chose in place of the ones that come with Pulsar.
///
/// They are kept as the files they were, so an animated one stays animated.
#[derive(Debug, Clone)]
pub(crate) struct CustomBanners {
    folder: PathBuf,
}

impl CustomBanners {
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
        remove_if_present(&with_suffix(&path, ".bak"))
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

/// Reads `path` with `parse`, and its backup when that fails. Gives nothing when there is no file.
fn load_with_backup<T>(path: &Path, parse: impl Fn(&[u8]) -> Result<T>) -> Result<Option<T>> {
    let load = |path: &Path| {
        read_if_present(path)?
            .map(|bytes| parse(&bytes))
            .transpose()
    };

    let error = match load(path) {
        Ok(Some(loaded)) => return Ok(Some(loaded)),
        Ok(None) => None,
        Err(error) => Some(error),
    };

    match (load(&with_suffix(path, ".bak")), error) {
        (Ok(Some(loaded)), error) => {
            let cause = error.as_ref().map(|error| error as &dyn std::error::Error);
            tracing::warn!(path = %path.display(), error = cause, "loaded the backup instead");
            Ok(Some(loaded))
        }
        (_, Some(error)) => Err(error),
        // The backup alone is no reason to fail. It is what a deleted vault leaves behind.
        (_, None) => Ok(None),
    }
}

fn read_if_present(path: &Path) -> Result<Option<Vec<u8>>> {
    match fs::read(path).map_err(Error::file("read", path)) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.is_missing_file() => Ok(None),
        Err(error) => Err(error),
    }
}

fn remove_if_present(path: &Path) -> Result<()> {
    match fs::remove_file(path).map_err(Error::file("delete", path)) {
        Err(error) if !error.is_missing_file() => Err(error),
        _ => Ok(()),
    }
}

/// Replaces `path` with `bytes` in one step, keeping the version before as its backup.
///
/// # Errors
///
/// Fails when the new file cannot be written or moved into place. The old one is kept then.
pub(crate) fn write_atomically(path: &Path, bytes: &[u8]) -> Result<()> {
    // Saves happen on nearly every click. Rewriting the same bytes would push the last version
    // that differed out of the backup.
    if fs::read(path).is_ok_and(|current| current == bytes) {
        return Ok(());
    }

    let temporary = with_suffix(path, ".tmp");
    let backup = with_suffix(path, ".bak");

    let written = write_durably(&temporary, bytes)
        .map_err(Error::file("write", &temporary))
        .and_then(|()| {
            let had_file = path.exists();
            if had_file {
                fs::rename(path, &backup).map_err(Error::file("back up", path))?;
            }

            fs::rename(&temporary, path).map_err(Error::file("replace", path)).inspect_err(|_| {
                if had_file && let Err(error) = fs::rename(&backup, path) {
                    tracing::error!(path = %path.display(), %error, "could not put the old file back");
                }
            })
        });

    if written.is_err()
        && let Err(error) = remove_if_present(&temporary)
    {
        tracing::debug!(
            error = &error as &dyn std::error::Error,
            "left a temporary file behind"
        );
    }

    written
}

/// Writes a file and waits until it has reached the disk.
fn write_durably(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// Undoes moving files into `folder`, each given with where it was and where it is.
fn put_back(moved: &[(PathBuf, PathBuf)], folder: &Path) {
    for (path, place) in moved {
        if let Err(error) = fs::rename(place, path) {
            tracing::error!(path = %path.display(), %error, "could not put a file back");
        }
    }

    // A folder that still has a file in it stays.
    if let Err(error) = fs::remove_dir(folder) {
        tracing::debug!(%error, "left a folder behind");
    }
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

#[cfg(test)]
mod tests;
