//! Signs a Windows build and writes the file that tells the users' programs about it.
//!
//! ```text
//! sign-release <program> <url> <notes> <manifest>
//! sign-release --check <notes>
//! ```
//!
//! The second form only says whether the key and the notes can be used, before a long build.
//!
//! `{version}` in the address stands for the version of the program. The key comes from the
//! environment variable `PULSAR_SIGNING_KEY_HEX`, so that it never shows up in a command history.

use std::error::Error;
use std::path::PathBuf;
use std::{env, fs};

use updater::{Manifest, SigningKey};

const KEY_VARIABLE: &str = "PULSAR_SIGNING_KEY_HEX";

const CHECK: &str = "--check";

const USAGE: &str = "usage: sign-release <program> <url> <notes> <manifest>
       sign-release --check <notes>";

/// Older versions of Pulsar cut longer notes off.
const MAX_NOTES: usize = 1023;

/// Files from a Windows editor can start with this invisible character.
const BYTE_ORDER_MARK: char = '\u{feff}';

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = env::args().skip(1).collect();

    match arguments.as_slice() {
        [option, notes] if option == CHECK => {
            read_key()?;
            read_notes(notes)?;
            Ok(())
        }

        [program, url, notes, manifest] => sign(program, url, notes, manifest),
        _ => Err(USAGE.into()),
    }
}

#[expect(clippy::print_stdout, reason = "it is a command-line tool")]
fn sign(program: &str, url: &str, notes: &str, manifest: &str) -> Result<(), Box<dyn Error>> {
    let key = read_key()?;
    let notes = read_notes(notes)?;
    let build = fs::read(program).map_err(|error| format!("could not read {program}: {error}"))?;
    let signed = Manifest::sign(&build, url, &notes, &key)?;

    // What the users' programs will do with it.
    signed.verify(&build, &key.public())?;

    let manifest = PathBuf::from(manifest);
    fs::write(&manifest, signed.to_json())
        .map_err(|error| format!("could not write {}: {error}", manifest.display()))?;

    println!("version  {}", signed.version);
    println!("address  {}", signed.url);
    println!("sha256   {}", signed.sha256);
    Ok(())
}

fn read_key() -> Result<SigningKey, Box<dyn Error>> {
    let key = env::var(KEY_VARIABLE).map_err(|_| format!("{KEY_VARIABLE} is not set"))?;
    Ok(SigningKey::from_hex(&key)?)
}

fn read_notes(path: &str) -> Result<String, Box<dyn Error>> {
    let text =
        fs::read_to_string(path).map_err(|error| format!("could not read {path}: {error}"))?;

    let notes = text
        .trim_start_matches(BYTE_ORDER_MARK)
        .trim()
        .replace('\r', "");

    if notes.is_empty() {
        return Err(format!("{path} is empty").into());
    }

    if notes.len() > MAX_NOTES {
        let length = notes.len();
        return Err(format!("the notes have {length} bytes, but at most {MAX_NOTES} fit").into());
    }

    Ok(notes)
}
