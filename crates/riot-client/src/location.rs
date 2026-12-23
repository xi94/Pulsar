//! Where the Riot Client is installed.

use std::fs;
use std::path::{Path, PathBuf};

/// Where the Riot Client is on most computers.
pub const DEFAULT_FOLDER: &str = if cfg!(target_os = "macos") {
    "/Users/Shared/Riot Games"
} else {
    r"C:\Riot Games\Riot Client"
};

/// What people look for when they are asked for the Riot Client.
pub const EXECUTABLE_NAME: &str = if cfg!(target_os = "macos") {
    "Riot Client.app"
} else {
    "RiotClientServices.exe"
};

/// The ending of [`EXECUTABLE_NAME`], without its dot.
pub const EXECUTABLE_EXTENSION: &str = if cfg!(target_os = "macos") {
    "app"
} else {
    "exe"
};

/// Where the executable can be, seen from a folder at or above the installation.
const PLACES: &[&str] = if cfg!(target_os = "macos") {
    &[
        "Contents/MacOS/RiotClientServices",
        "Riot Client.app/Contents/MacOS/RiotClientServices",
    ]
} else {
    &[
        "RiotClientServices.exe",
        "Riot Client/RiotClientServices.exe",
    ]
};

/// Finds the Riot Client's executable from a file that someone picked. It may be the executable
/// itself, another file of the client or a file of one of Riot's games next to it.
pub fn executable_near(picked: &Path) -> Option<PathBuf> {
    /// The picked file itself, and the folders above it.
    const LEVELS: usize = 4;

    picked
        .ancestors()
        .take(LEVELS)
        .flat_map(|folder| PLACES.iter().map(|place| folder.join(place)))
        .find(|candidate| candidate.is_file())
}

/// One kind of place where the client can be, with a function that looks there and gives every path
/// that might be the client.
pub(crate) type Place = (&'static str, fn() -> Vec<PathBuf>);

/// Finds the client's executable, starting with the place where it was the last time. The other
/// places are tried in order, and each one is only looked at when it is needed.
#[cfg_attr(
    not(any(windows, target_os = "macos")),
    expect(dead_code, reason = "the client only runs on Windows and macOS")
)]
pub(crate) fn find(remembered: Option<&Path>, places: &[Place]) -> Option<PathBuf> {
    if let Some(remembered) = remembered {
        if remembered.is_file() {
            return Some(remembered.to_owned());
        }

        tracing::info!("the client is not where it was, so it is searched for");
    }

    for (place, candidates) in places {
        if let Some(client) = candidates().into_iter().find(|path| path.is_file()) {
            tracing::info!(place, client = without_user(&client), "found the client");
            return Some(client);
        }
    }

    None
}

/// A path for the log, without the name of the user.
fn without_user(path: &Path) -> String {
    let (variable, shown) = if cfg!(windows) {
        ("USERPROFILE", "%USERPROFILE%")
    } else {
        ("HOME", "~")
    };

    let home = std::env::var_os(variable).map(PathBuf::from);

    match home.as_deref().map(|home| path.strip_prefix(home)) {
        Some(Ok(rest)) => Path::new(shown).join(rest).display().to_string(),
        _ => path.display().to_string(),
    }
}

/// The places that Riot's own list of installations names, the one in use first.
#[cfg_attr(
    not(any(windows, target_os = "macos")),
    expect(dead_code, reason = "the client only runs on Windows and macOS")
)]
pub(crate) fn in_installs_file(path: &Path) -> Vec<PathBuf> {
    let Ok(list) = fs::read(path) else {
        return Vec::new();
    };

    let places = places_in_list(&list);
    if places.is_empty() {
        tracing::warn!("Riot's list of installations names no client");
    }

    places
}

fn places_in_list(list: &[u8]) -> Vec<PathBuf> {
    const KEYS: [&str; 3] = ["rc_default", "rc_live", "rc_beta"];

    let Ok(list) = serde_json::from_slice::<serde_json::Value>(list) else {
        return Vec::new();
    };

    KEYS.iter()
        .filter_map(|key| list.get(key)?.as_str())
        .filter(|place| !place.is_empty())
        // Riot writes forward slashes, which this turns into those of the system.
        .map(|place| Path::new(place).components().collect())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_of_the_user_stays_out_of_the_log() {
        let (variable, shown) = if cfg!(windows) {
            ("USERPROFILE", "%USERPROFILE%")
        } else {
            ("HOME", "~")
        };

        let home = PathBuf::from(std::env::var_os(variable).expect("the system sets it"));

        assert_eq!(
            without_user(&home.join("Games")),
            Path::new(shown).join("Games").display().to_string()
        );

        assert_eq!(without_user(Path::new("elsewhere")), "elsewhere");
    }

    #[test]
    fn places_are_tried_in_order_after_the_one_from_last_time() {
        fn nowhere() -> Vec<PathBuf> {
            vec!["does not exist".into()]
        }

        fn here() -> Vec<PathBuf> {
            vec!["neither does this".into(), "Cargo.toml".into()]
        }

        fn never() -> Vec<PathBuf> {
            panic!("the client was found already")
        }

        let places = [
            ("nowhere", nowhere as fn() -> _),
            ("here", here),
            ("never", never),
        ];

        assert_eq!(find(None, &places), Some("Cargo.toml".into()));

        let gone = Path::new("was moved");
        assert_eq!(find(Some(gone), &places), Some("Cargo.toml".into()));

        let remembered = Path::new("src/lib.rs");
        assert_eq!(find(Some(remembered), &places), Some(remembered.into()));
    }

    #[test]
    fn riots_list_names_the_client_in_use_first() {
        let list = br#"{
            "associated_client": { "C:/Riot Games/League of Legends/": "C:/x.exe" },
            "rc_live": "C:/live.exe",
            "rc_beta": "",
            "rc_default": "C:/default.exe"
        }"#;

        assert_eq!(
            places_in_list(list),
            [Path::new("C:/default.exe"), Path::new("C:/live.exe")]
        );
    }

    #[test]
    fn a_damaged_list_names_nothing() {
        for list in ["", "nonsense", "[]", r#"{"rc_default": 5}"#] {
            assert_eq!(places_in_list(list.as_bytes()), Vec::<PathBuf>::new());
        }
    }

    /// A folder with a made-up installation that is deleted afterwards.
    struct Installation(PathBuf);

    impl Installation {
        fn new(name: &str) -> Self {
            let folder =
                std::env::temp_dir().join(format!("riot-client-{name}-{}", std::process::id()));

            let installation = Self(folder);

            for file in [installation.executable(), installation.game()] {
                let parent = file.parent().expect("every file is in a folder");
                fs::create_dir_all(parent).expect("the folder can be created");
                fs::write(file, []).expect("the file can be written");
            }

            installation
        }

        fn executable(&self) -> PathBuf {
            let last = PLACES.last().expect("there is at least one place");
            self.0.join(last)
        }

        fn game(&self) -> PathBuf {
            self.0.join("League of Legends").join("LeagueClient.exe")
        }
    }

    impl Drop for Installation {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_executable_leads_to_itself() {
        let installation = Installation::new("itself");
        let executable = installation.executable();

        assert_eq!(executable_near(&executable), Some(executable));
    }

    #[test]
    fn a_game_leads_to_the_client_beside_it() {
        let installation = Installation::new("game");

        assert_eq!(
            executable_near(&installation.game()),
            Some(installation.executable())
        );
    }

    #[test]
    fn other_files_lead_nowhere() {
        let elsewhere = std::env::temp_dir()
            .join("riot-client-nowhere")
            .join("notes.txt");

        assert_eq!(executable_near(&elsewhere), None);
    }
}
