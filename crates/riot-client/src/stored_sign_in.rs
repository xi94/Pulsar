//! Making the Riot Client forget who was signed in.
//!
//! With "Stay signed in" the client keeps its tokens under `psl.authorization` in a settings file,
//! and signs itself back in with them when it starts. Without them it opens at the sign-in form.

use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

/// Where the client keeps the settings file, seen from the folder for the data of programs.
const PLACE: &str = "Riot Games/Riot Client/Data/RiotGamesPrivateSettings.yaml";

const PARENT: &str = "psl";
const KEY: &str = "authorization";

/// Removes the sign-in that the client of this user has stored. The client has to be closed.
pub(crate) fn forget_of_this_user() {
    let Some(settings) = programs_data().map(|folder| folder.join(PLACE)) else {
        tracing::warn!("this user has no folder for the data of programs");
        return;
    };

    match forget(&settings) {
        Ok(true) => tracing::info!("the client forgot who was signed in"),
        Ok(false) => tracing::debug!("the client had no stored sign-in"),
        Err(error) => tracing::warn!(%error, "could not remove the client's stored sign-in"),
    }
}

fn programs_data() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        let home = PathBuf::from(std::env::var_os("HOME")?);
        Some(home.join("Library/Application Support"))
    } else {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    }
}

/// Removes the stored sign-in from the settings file at `path`, and returns whether there was one.
///
/// This is only safe while the client is closed. A running one writes its tokens straight back.
fn forget(path: &Path) -> io::Result<bool> {
    let stored = match fs::read_to_string(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        stored => stored?,
    };

    let forgotten = without_sign_in(&stored);
    if forgotten.len() == stored.len() {
        return Ok(false);
    }

    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".new");
    let temporary = Path::new(&temporary);

    let replaced = write_durably(temporary, &forgotten).and_then(|()| fs::rename(temporary, path));
    if replaced.is_err() {
        let _ = fs::remove_file(temporary);
    }

    replaced.map(|()| true)
}

fn write_durably(path: &Path, text: &str) -> io::Result<()> {
    let mut file = fs::File::create(path)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()
}

/// The settings without the stored sign-in. Everything else stays exactly as it was, above all the
/// cookie that makes this a trusted device, since Riot asks for a code without it.
fn without_sign_in(settings: &str) -> String {
    let lines: Vec<&str> = settings.split_inclusive('\n').collect();

    let is_parent = |line: &&str| indentation(line) == 0 && starts_key(line, PARENT);
    let Some(parent) = lines.iter().position(is_parent) else {
        return settings.to_owned();
    };

    let (before, rest) = lines.split_at(parent);
    let children = &rest[1..];
    let end = children
        .iter()
        .position(|line| !is_blank(line) && indentation(line) == 0)
        .unwrap_or(children.len());

    let (children, after) = children.split_at(end);

    let kept = without_key(children);
    let has_children = kept.iter().any(|line| !is_blank(line));
    let parent = if has_children { &rest[..1] } else { &[] };
    let kept = if has_children { kept.as_slice() } else { &[] };

    [before, parent, kept, after].concat().concat()
}

/// The lines of a block without the ones that belong to [`KEY`].
fn without_key<'a>(block: &[&'a str]) -> Vec<&'a str> {
    let first = block.iter().find(|line| !is_blank(line));
    let child_indentation = first.map_or(0, |line| indentation(line));
    let mut is_in_key = false;

    let mut kept = Vec::with_capacity(block.len());
    for line in block {
        if !is_blank(line) && indentation(line) <= child_indentation {
            is_in_key = starts_key(line, KEY);
        }

        if !is_in_key {
            kept.push(*line);
        }
    }

    kept
}

fn indentation(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

fn is_blank(line: &str) -> bool {
    line.trim().is_empty()
}

fn starts_key(line: &str, key: &str) -> bool {
    line.trim_start_matches(' ')
        .strip_prefix(key)
        .is_some_and(|rest| rest.starts_with(':'))
}

#[cfg(test)]
mod tests {
    use super::*;

    const REMEMBERED: &str = r#"psl:
    authorization:
        riot-client:
            claims: []
            id_token: "fake-id-token"
            max_duration_between_restores: 5459788
            refresh_token: "fake-refresh-token"
            scopes:
            - "openid"
            - "offline_access"
rso-authenticator:
    tdid:
        name: "tdid"
        value: "fake-device-id"
"#;

    const DEVICE_ONLY: &str = r#"rso-authenticator:
    tdid:
        name: "tdid"
        value: "fake-device-id"
"#;

    #[test]
    fn the_sign_in_goes_and_the_trusted_device_stays() {
        let with_crlf = |text: &str| text.replace('\n', "\r\n");

        assert_eq!(without_sign_in(REMEMBERED), DEVICE_ONLY);
        assert_eq!(
            without_sign_in(&with_crlf(REMEMBERED)),
            with_crlf(DEVICE_ONLY)
        );
    }

    #[test]
    fn what_is_beside_the_sign_in_stays() {
        let settings = "psl:\n    authorization:\n        riot-client:\n            \
                        refresh_token: \"x\"\n    other:\n        kept: true\nrso-authenticator:\n    \
                        tdid: {}\n";

        let kept = "psl:\n    other:\n        kept: true\nrso-authenticator:\n    tdid: {}\n";

        assert_eq!(without_sign_in(settings), kept);
    }

    #[test]
    fn settings_without_a_sign_in_stay_as_they_are() {
        let lookalike = "pslx:\n    authorization:\n        riot-client: {}\n";

        for settings in [DEVICE_ONLY, lookalike, ""] {
            assert_eq!(without_sign_in(settings), settings);
        }
    }

    #[test]
    fn the_file_is_replaced_only_when_there_is_something_to_forget() {
        let name = format!("riot-client-sign-in-{}.yaml", std::process::id());
        let file = std::env::temp_dir().join(name);
        fs::write(&file, REMEMBERED).expect("the file can be written");

        assert!(forget(&file).expect("the file can be changed"));
        assert_eq!(
            fs::read_to_string(&file).expect("it is still there"),
            DEVICE_ONLY
        );

        assert!(!forget(&file).expect("the file can be read"));

        fs::remove_file(&file).expect("the file can be deleted");
        assert!(!forget(&file).expect("a missing file is fine"));
    }
}
