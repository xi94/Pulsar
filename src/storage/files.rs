//! Reading and writing files so that nothing is lost: in one step, and with a backup.

use std::fs::{self, File};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use super::{Error, Result};

/// Reads `path` with `parse`, and its backup when that fails. Gives nothing when there is no file.
pub(super) fn load_with_backup<T>(
    path: &Path,
    parse: impl Fn(&[u8]) -> Result<T>,
) -> Result<Option<T>> {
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

    match (load(&backup_of(path)), error) {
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

pub(super) fn read_if_present(path: &Path) -> Result<Option<Vec<u8>>> {
    match fs::read(path).map_err(Error::file("read", path)) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.is_missing_file() => Ok(None),
        Err(error) => Err(error),
    }
}

pub(super) fn remove_if_present(path: &Path) -> Result<()> {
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
pub(super) fn write_atomically(path: &Path, bytes: &[u8]) -> Result<()> {
    // Saves happen on nearly every click. Rewriting the same bytes would push the last version
    // that differed out of the backup.
    if fs::read(path).is_ok_and(|current| current == bytes) {
        return Ok(());
    }

    let temporary = with_suffix(path, ".tmp");
    let backup = backup_of(path);

    let written = write_durably(&temporary, bytes)
        .map_err(Error::file("write", &temporary))
        .and_then(|()| {
            let had_file = path.exists();
            if had_file {
                fs::rename(path, &backup).map_err(Error::file("back up", path))?;
            }

            let replaced = fs::rename(&temporary, path).map_err(Error::file("replace", path));

            if replaced.is_err()
                && had_file
                && let Err(error) = fs::rename(&backup, path)
            {
                let path = path.display();
                tracing::error!(%path, %error, "could not put the old file back");
            }

            replaced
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
pub(super) fn put_back(moved: &[(PathBuf, PathBuf)], folder: &Path) {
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

/// The path of a file's backup.
pub(super) fn backup_of(path: &Path) -> PathBuf {
    with_suffix(path, ".bak")
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}
