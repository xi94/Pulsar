//! The files on disk: what older versions wrote, damage, and backups.

use std::fs;

use pgui::ThemeKind;
use tempfile::TempDir;
use vault::DataKey;

use crate::accounts::games::{Game, GameSet};
use crate::accounts::stats::Tier;
use crate::accounts::{AccountDetails, Accounts};
use crate::settings::{CustomTheme, Settings, Weather};
use crate::storage::{Error, Storage, vault_file};

const PASSWORD: &str = "correct horse battery staple";
const SETTINGS: &str = include_str!("fixtures/v1/settings.json");
const VAULT: &str = include_str!("fixtures/v1/accounts.vault");

/// The contents of the sample vault in readable form.
const VAULT_CONTENTS: &str = include_str!("fixtures/v1/expected_accounts.json");

/// The temporary file of a new vault.
const VAULT_TEMPORARY: &str = "accounts.vault.tmp";

/// A folder of its own for each test, deleted afterwards.
struct Folder(TempDir);

impl Folder {
    fn empty() -> Self {
        Self(tempfile::tempdir().expect("a temporary folder"))
    }

    fn with_sample() -> Self {
        let folder = Self::empty();
        folder.write("settings.json", SETTINGS);
        folder.write("accounts.vault", VAULT);
        folder
    }

    fn open(&self) -> Storage {
        Storage::open(self.0.path().to_owned()).expect("open")
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.0.path().join(name), text).expect("write");
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.0.path().join(name)).expect("read")
    }

    /// Keeps the vault from being written, like a full disk would.
    fn block_vault(&self) {
        fs::create_dir(self.0.path().join(VAULT_TEMPORARY)).expect("block");
    }

    fn unblock_vault(&self) {
        fs::remove_dir(self.0.path().join(VAULT_TEMPORARY)).expect("unblock");
    }
}

fn unlock(settings: &Settings) -> DataKey {
    let params = settings.master_key.as_ref().expect("a master password");
    DataKey::unlock(PASSWORD, params).expect("unlock")
}

fn load(storage: &mut Storage) -> (Settings, DataKey, Accounts) {
    let settings = storage.load_settings().expect("settings");
    let key = unlock(&settings);
    let accounts = storage.load_accounts(&key).expect("accounts");
    (settings, key, accounts)
}

fn add_account(accounts: &mut Accounts, username: &str) {
    let details = AccountDetails {
        username: username.to_owned(),
        password: "pw".into(),
        ..AccountDetails::default()
    };

    accounts.add(Game::League, details).expect("room");
}

#[test]
fn the_sample_settings_load_with_their_old_values_brought_up_to_date() {
    let settings = Folder::with_sample()
        .open()
        .load_settings()
        .expect("settings");

    assert_eq!(settings.theme, ThemeKind::TokyoNight);
    assert_eq!(settings.accent.0, [122, 162, 247, 255]);
    assert_eq!(settings.weather, Weather::Snow);
    assert!(settings.close_to_tray);
    assert_eq!(settings.glass_tint, 0.3);
    assert_eq!(settings.game(), Game::Valorant);
    assert_eq!(
        settings.ordered_games()[..2],
        [Game::Valorant, Game::League]
    );

    let position = settings.banner_position(Game::Valorant);
    assert_eq!(position.map(|position| position.down), Some(0.4));
    assert_eq!((settings.window_width, settings.window_height), (1200, 800));
}

#[test]
fn the_sample_vault_opens_with_every_account_as_it_was_saved() {
    let folder = Folder::with_sample();
    let (_, _, accounts) = load(&mut folder.open());

    let [one, two] = accounts.belonging_to(Game::League) else {
        panic!("expected two accounts in League");
    };

    assert_eq!(one.username, "sample_one");
    assert_eq!(one.password.expose(), "fake-password-1");
    assert_eq!(one.shown_in, GameSet::only(Game::Tactics));
    assert_eq!(one.last_played_in(Game::Tactics), Some(1_764_800_000));
    assert_eq!(
        (one.stats.solo.tier, one.stats.solo.lp),
        (Tier::Emerald, 43)
    );

    assert_eq!(one.stats.tft.tier, Tier::Master);
    assert_eq!(one.stats.valorant.rank.tier, Tier::Ascendant);

    assert_eq!(two.note, "привет");
    assert_eq!(two.password.expose(), " spaces kept ");
    assert_eq!(two.region, "SEA");
    assert_eq!(two.last_played_in(Game::League), Some(1_700_000_000));

    let three = &accounts.belonging_to(Game::Valorant)[0];
    assert_eq!(
        three.shown_in,
        [Game::League, Game::Valorant].into_iter().collect()
    );
}

#[test]
fn the_sample_vault_holds_what_its_readable_copy_says() {
    let (_, _, accounts) = load(&mut Folder::with_sample().open());
    let readable = vault_file::decode(VAULT_CONTENTS.as_bytes()).expect("readable contents");

    let contents = |accounts| -> serde_json::Value {
        let plain = vault_file::encode(accounts).expect("encode");
        serde_json::from_slice(&plain).expect("JSON")
    };

    assert_eq!(contents(&accounts), contents(&readable));
}

#[test]
fn saved_accounts_load_again_with_the_new_one_among_them() {
    let folder = Folder::with_sample();
    let mut storage = folder.open();
    let (_, key, mut accounts) = load(&mut storage);

    add_account(&mut accounts, "new");
    storage.save_accounts(&accounts, &key).expect("save");

    let (_, _, again) = load(&mut folder.open());
    let names = |accounts: &Accounts| -> Vec<String> {
        accounts
            .all()
            .map(|(_, account)| account.username.clone())
            .collect()
    };

    assert_eq!(names(&again), names(&accounts));
    assert_eq!(again.len(), 4);
}

#[test]
fn accounts_are_never_written_as_readable_text() {
    let folder = Folder::with_sample();
    let mut storage = folder.open();
    let (_, key, mut accounts) = load(&mut storage);

    add_account(&mut accounts, "visible_name");
    storage.save_accounts(&accounts, &key).expect("save");

    let saved = folder.read("accounts.vault");
    assert!(!saved.contains("visible_name"));
    assert!(!saved.contains("sample_one"));
}

#[test]
fn saving_unchanged_accounts_leaves_the_file_and_its_backup_alone() {
    let folder = Folder::with_sample();
    let mut storage = folder.open();
    let (_, key, mut accounts) = load(&mut storage);

    add_account(&mut accounts, "new");
    storage.save_accounts(&accounts, &key).expect("save");
    let saved = folder.read("accounts.vault");
    assert_eq!(folder.read("accounts.vault.bak"), VAULT);

    storage.save_accounts(&accounts, &key).expect("save again");
    assert_eq!(folder.read("accounts.vault"), saved);
    assert_eq!(folder.read("accounts.vault.bak"), VAULT);
}

#[test]
fn accounts_that_could_not_be_saved_are_there_after_unlocking() {
    let folder = Folder::with_sample();
    let mut storage = folder.open();
    let (_, key, mut accounts) = load(&mut storage);

    folder.block_vault();
    add_account(&mut accounts, "new");
    assert!(storage.save_accounts(&accounts, &key).is_err());

    let again = storage.load_accounts(&key).expect("accounts");
    assert_eq!(again.len(), 4);
}

#[test]
fn accounts_that_could_not_be_saved_can_be_saved_later_without_the_key() {
    let folder = Folder::with_sample();
    let mut storage = folder.open();
    let (_, key, mut accounts) = load(&mut storage);

    folder.block_vault();
    add_account(&mut accounts, "new");
    assert!(storage.save_accounts(&accounts, &key).is_err());
    assert!(storage.save_unsaved_accounts().is_err());

    folder.unblock_vault();
    storage.save_unsaved_accounts().expect("save");

    let (_, _, again) = load(&mut folder.open());
    assert_eq!(again.len(), 4);
}

#[test]
fn accounts_that_changed_back_are_not_replaced_by_the_ones_that_could_not_be_saved() {
    let folder = Folder::with_sample();
    let mut storage = folder.open();
    let (_, key, unchanged) = load(&mut storage);
    let (_, _, mut changed) = load(&mut folder.open());

    storage.save_accounts(&unchanged, &key).expect("save");
    let saved = folder.read("accounts.vault");

    folder.block_vault();
    add_account(&mut changed, "new");
    assert!(storage.save_accounts(&changed, &key).is_err());

    folder.unblock_vault();
    storage.save_accounts(&unchanged, &key).expect("save");
    storage.save_unsaved_accounts().expect("nothing to save");

    assert_eq!(folder.read("accounts.vault"), saved);
}

#[test]
fn deleting_the_vault_also_drops_the_accounts_that_could_not_be_saved() {
    let folder = Folder::with_sample();
    let mut storage = folder.open();
    let (_, key, mut accounts) = load(&mut storage);

    folder.block_vault();
    add_account(&mut accounts, "new");
    assert!(storage.save_accounts(&accounts, &key).is_err());
    folder.unblock_vault();

    storage.delete_vault().expect("delete");
    storage.save_unsaved_accounts().expect("nothing to save");

    assert!(!folder.0.path().join("accounts.vault").exists());
}

#[test]
fn damaged_files_fall_back_to_their_backups() {
    let folder = Folder::with_sample();
    folder.write("settings.json.bak", SETTINGS);
    folder.write("settings.json", "{ cut off");
    folder.write("accounts.vault.bak", VAULT);
    folder.write(
        "accounts.vault",
        &VAULT.replace("\"tag_hex\":\"58", "\"tag_hex\":\"59"),
    );

    let (_, _, accounts) = load(&mut folder.open());
    assert_eq!(accounts.len(), 3);
}

#[test]
fn settings_that_do_not_load_stop_both_files_from_being_written() {
    let folder = Folder::with_sample();
    let key = unlock(&folder.open().load_settings().expect("settings"));
    folder.write("settings.json", "{ cut off");

    let mut storage = folder.open();
    assert!(matches!(
        storage.load_settings(),
        Err(Error::Damaged { .. })
    ));

    assert!(!storage.can_save_settings() && !storage.can_save_accounts());

    let refused = storage.save_settings(&Settings::default());
    assert!(matches!(refused, Err(Error::SavingPaused { .. })));
    let refused = storage.save_accounts(&Accounts::default(), &key);
    assert!(matches!(refused, Err(Error::SavingPaused { .. })));
    assert_eq!(folder.read("accounts.vault"), VAULT);
}

#[test]
fn a_vault_that_does_not_open_is_not_overwritten() {
    let folder = Folder::with_sample();
    let mut storage = folder.open();
    let settings = storage.load_settings().expect("settings");
    let key = unlock(&settings);
    folder.write("accounts.vault", "{}");

    assert!(storage.load_accounts(&key).is_err());
    assert!(storage.can_save_settings());
    assert!(storage.save_accounts(&Accounts::default(), &key).is_err());
    assert_eq!(folder.read("accounts.vault"), "{}");
}

#[test]
fn a_vault_whose_settings_are_gone_is_not_taken_for_a_first_start() {
    let folder = Folder::with_sample();
    fs::remove_file(folder.0.path().join("settings.json")).expect("delete");

    let mut storage = folder.open();
    assert!(matches!(
        storage.load_settings(),
        Err(Error::VaultWithoutKey)
    ));

    assert!(!storage.can_save_accounts());

    storage.delete_vault().expect("delete the vault");
    assert!(storage.load_settings().is_ok());
    assert!(storage.can_save_accounts());
}

#[test]
fn a_vault_opens_again_once_its_settings_are_back() {
    let folder = Folder::with_sample();
    fs::remove_file(folder.0.path().join("settings.json")).expect("delete");

    let mut storage = folder.open();
    assert!(storage.load_settings().is_err());

    folder.write("settings.json", SETTINGS);
    let (_, _, accounts) = load(&mut storage);

    assert!(!accounts.is_empty());
    assert!(storage.can_save_settings() && storage.can_save_accounts());
}

#[test]
fn a_vault_that_is_set_aside_makes_room_and_can_be_brought_back() {
    let folder = Folder::empty();
    folder.write("settings.json", "damaged");
    folder.write("accounts.vault", VAULT);
    folder.write("accounts.vault.bak", VAULT);

    let mut storage = folder.open();
    assert!(storage.load_settings().is_err());
    storage.set_vault_aside().expect("set aside");

    assert_eq!(folder.read("old-vault/settings.json"), "damaged");
    assert_eq!(folder.read("old-vault/accounts.vault"), VAULT);
    assert_eq!(folder.read("old-vault/accounts.vault.bak"), VAULT);

    let settings = storage.load_settings().expect("a fresh start");
    assert_eq!(settings, Settings::default());
    assert!(storage.can_save_settings() && storage.can_save_accounts());
}

#[test]
fn a_vault_that_was_set_aside_before_is_kept() {
    let folder = Folder::empty();
    let mut storage = folder.open();

    for vault in ["first", "second"] {
        folder.write("accounts.vault", vault);
        storage.set_vault_aside().expect("set aside");
    }

    assert_eq!(folder.read("old-vault/accounts.vault"), "first");
    assert_eq!(folder.read("old-vault-2/accounts.vault"), "second");
}

#[cfg(windows)]
#[test]
fn a_vault_that_cannot_be_set_aside_as_a_whole_stays_where_it_is() {
    use std::os::windows::fs::OpenOptionsExt as _;

    let folder = Folder::with_sample();
    let mut storage = folder.open();

    let in_use = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(folder.0.path().join("settings.json"))
        .expect("open");

    assert!(storage.set_vault_aside().is_err());
    drop(in_use);

    assert_eq!(folder.read("accounts.vault"), VAULT);
    assert_eq!(folder.read("settings.json"), SETTINGS);
    assert!(!folder.0.path().join("old-vault").exists());
}

#[test]
fn a_new_folder_starts_with_the_defaults_and_no_accounts() {
    let folder = Folder::empty();
    assert_eq!(
        folder.open().load_settings().expect("defaults"),
        Settings::default()
    );
}

#[test]
fn a_custom_banner_is_kept_until_it_is_removed() {
    let folder = Folder::empty();
    let banners = folder.open().banners();
    assert_eq!(banners.read(Game::League).expect("read"), None);
    assert!(banners.games().is_empty());

    banners.save(Game::League, b"image").expect("save");
    banners.save(Game::League, b"another").expect("save");
    assert_eq!(
        banners.read(Game::League).expect("read").as_deref(),
        Some(b"another".as_slice())
    );

    assert_eq!(banners.games(), GameSet::only(Game::League));

    banners.remove(Game::League).expect("remove");
    assert_eq!(banners.read(Game::League).expect("read"), None);
}

#[test]
fn an_old_password_does_not_stay_in_the_backup() {
    const NEW_PASSWORD: &str = "tr0ub4dor";

    let folder = Folder::with_sample();
    let mut storage = folder.open();
    let (mut settings, key, _) = load(&mut storage);

    settings.master_key = Some(key.rewrap(NEW_PASSWORD).expect("rewrap"));
    storage.save_settings(&settings).expect("save");
    storage.renew_settings_backup().expect("renew");

    let backup = Settings::from_json(folder.read("settings.json.bak").as_bytes()).expect("parse");
    let params = backup.master_key.expect("a master password");

    assert!(DataKey::unlock(NEW_PASSWORD, &params).is_ok());
    assert!(DataKey::unlock(PASSWORD, &params).is_err());
}

#[test]
fn a_backup_that_may_be_needed_is_not_renewed() {
    let folder = Folder::empty();
    folder.write("settings.json", "damaged");
    folder.write("settings.json.bak", "damaged as well");

    let mut storage = folder.open();
    assert!(storage.load_settings().is_err());
    assert!(matches!(
        storage.renew_settings_backup(),
        Err(Error::SavingPaused { .. })
    ));

    assert_eq!(folder.read("settings.json.bak"), "damaged as well");
}

const OLDER_THEMES: &str = r#"{"custom_themes": {"used": 0, "list": [
    {"name": "Wine", "dark": {"base": "nord", "colors": {"background": [48, 12, 20, 255]}}}
]}}"#;

#[test]
fn themes_move_out_of_the_settings_into_files_of_their_own() {
    let folder = Folder::empty();
    folder.write("settings.json", OLDER_THEMES);

    let mut storage = folder.open();
    let settings = storage.load_settings().expect("settings");
    storage.save_settings(&settings).expect("save");

    assert!(folder.read("themes/Wine.json").contains("background"));
    assert!(!folder.read("settings.json").contains("\"list\""));

    let again = folder.open().load_settings().expect("settings");
    assert_eq!(again.custom_themes, settings.custom_themes);
    assert_eq!(again.custom_themes.used_index(), Some(0));
}

#[test]
fn themes_stay_in_the_settings_when_their_files_cannot_be_written() {
    let folder = Folder::empty();
    folder.write("settings.json", OLDER_THEMES);
    folder.write("themes", "a file where the folder should be");

    let mut storage = folder.open();
    let settings = storage.load_settings().expect("settings");

    assert!(storage.save_settings(&settings).is_err());
    assert_eq!(folder.read("settings.json"), OLDER_THEMES);
}

#[test]
fn theme_files_follow_the_themes_and_other_files_stay() {
    let folder = Folder::empty();
    folder.write("settings.json", OLDER_THEMES);

    let mut storage = folder.open();
    let mut settings = storage.load_settings().expect("settings");
    storage.save_settings(&settings).expect("save");
    folder.write("themes/Broken.json", "not a theme");
    folder.write(
        "themes/From a friend.json",
        &folder.read("themes/Wine.json"),
    );

    let mut storage = folder.open();
    settings.custom_themes = storage.load_settings().expect("settings").custom_themes;
    assert_eq!(settings.custom_themes.list().len(), 2);

    let wine = settings.custom_themes.used_index().expect("a theme in use");
    let renamed = CustomTheme {
        name: "Broken".to_owned(),
        ..settings.custom_themes.list()[wine].clone()
    };

    settings.custom_themes.replace(wine, renamed);
    storage.save_settings(&settings).expect("save");

    let mut files: Vec<String> = fs::read_dir(folder.0.path().join("themes"))
        .expect("the folder")
        .map(|entry| {
            entry
                .expect("a file")
                .file_name()
                .into_string()
                .expect("a name")
        })
        .collect();

    files.sort();
    assert_eq!(
        files,
        ["Broken 2.json", "Broken.json", "From a friend.json"]
    );

    assert_eq!(folder.read("themes/Broken.json"), "not a theme");

    let again = folder.open().load_settings().expect("settings");
    let used = again.custom_themes.current().map(|theme| &*theme.name);
    assert_eq!(used, Some("Broken"));
}

#[test]
fn a_new_theme_does_not_replace_a_file_that_was_put_into_the_folder() {
    const FROM_A_FRIEND: &str = r#"{"pulsar_theme": 1, "name": "From a friend"}"#;

    let folder = Folder::empty();
    let mut storage = folder.open();
    let mut settings = storage.load_settings().expect("settings");

    fs::create_dir_all(folder.0.path().join("themes")).expect("the folder");
    folder.write("themes/My theme.json", FROM_A_FRIEND);

    let own = settings.custom_themes.add(CustomTheme::default());
    storage.save_settings(&settings).expect("save");
    assert_eq!(folder.read("themes/My theme 2.json"), FROM_A_FRIEND);

    // Its own file is written again without moving anything.
    let mut changed = settings.custom_themes.list()[own].clone();
    changed.dark = changed.light.clone();
    settings.custom_themes.replace(own, changed);
    storage.save_settings(&settings).expect("save");

    let again = folder.open().load_settings().expect("settings");
    let names = again.custom_themes.list().iter().map(|theme| &*theme.name);
    assert!(names.eq(["From a friend", "My theme"]));
}

#[test]
fn a_new_theme_can_take_the_name_of_one_that_was_just_deleted() {
    let named = |name: &str| CustomTheme {
        name: name.to_owned(),
        ..CustomTheme::default()
    };

    let folder = Folder::empty();
    let mut storage = folder.open();
    let mut settings = storage.load_settings().expect("settings");

    let old = settings.custom_themes.add(named("Wine"));
    storage.save_settings(&settings).expect("save");

    settings.custom_themes.remove(old);
    settings.custom_themes.add(named("wine"));
    storage.save_settings(&settings).expect("save");

    let again = folder.open().load_settings().expect("settings");
    let names = again.custom_themes.list().iter().map(|theme| &*theme.name);
    assert!(names.eq(["wine"]));
}
