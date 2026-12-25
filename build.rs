//! Puts the release notes into the program, and gives the Windows one its icon, its version and its
//! manifest. The updater of an installed copy compares that version before it accepts a new build.

use std::path::{Path, PathBuf};
use std::{env, fs, io};

const ICON: &str = "assets/pulsar.ico";
const MANIFEST: &str = "packaging/windows/pulsar.manifest";

/// `LOAD_LIBRARY_SEARCH_SYSTEM32`
const SYSTEM_FOLDER_ONLY: &str = "0x800";

/// The folder in which releases are prepared. A fresh checkout has none.
const RELEASE_FOLDER: &str = "release";

fn main() -> io::Result<()> {
    include_release_notes()?;

    println!("cargo::rerun-if-changed={ICON}");
    println!("cargo::rerun-if-changed={MANIFEST}");

    let target = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target != "windows" {
        return Ok(());
    }

    // Windows would look beside the program for its libraries first. In a folder with downloads,
    // anything can lie there under the name of one.
    if env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|environment| environment == "msvc") {
        println!("cargo::rustc-link-arg-bins=/DEPENDENTLOADFLAG:{SYSTEM_FOLDER_ONLY}");
    }

    winresource::WindowsResource::new()
        .set_icon_with_id(ICON, "101")
        .set_manifest_file(MANIFEST)
        .set("ProductName", "Pulsar")
        .set("FileDescription", "Pulsar")
        .set("OriginalFilename", "Pulsar.exe")
        .compile()
}

/// Writes the notes of this version to where the program includes them from. The text is empty when
/// nobody has written any yet.
fn include_release_notes() -> io::Result<()> {
    let folder = Path::new(RELEASE_FOLDER);
    let version = env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let notes = folder.join(format!("notes-{version}.txt"));

    // Cargo would build everything again each time if it watched something that is not there.
    let watched = [notes.as_path(), folder];
    if let Some(path) = watched.into_iter().find(|path| path.exists()) {
        println!("cargo::rerun-if-changed={}", path.display());
    }

    let text = if notes.exists() {
        fs::read_to_string(&notes)?
    } else {
        String::new()
    };

    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap_or_default());
    fs::write(output.join("release-notes.txt"), text)
}
