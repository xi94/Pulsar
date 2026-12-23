//! Asks the real OP.GG, to see whether its answers can still be read. These need a connection, so
//! they only run when asked for: `cargo test live_tests -- --ignored`.

use std::sync::mpsc;
use std::time::Duration;

use crate::accounts::games::RankedGame;
use crate::accounts::stats::AccountStats;
use crate::ranks::RankService;
use crate::ranks::lookup::{Finding, Lookup};
use crate::storage::{ProfilePictures, Storage};

const PATIENCE: Duration = Duration::from_secs(60);

/// A professional player whose account has been the same for many years.
const KNOWN_PLAYER: &str = "Hide on bush#KR1";

fn look_up(riot_id: &str, game: RankedGame) -> (Finding, ProfilePictures) {
    let folder = std::env::temp_dir().join(format!("ranks-live-{}-{game:?}", std::process::id()));
    let pictures = Storage::open(folder)
        .expect("the folder can be made")
        .profile_pictures();

    let (wake, woken) = mpsc::channel();
    let service = RankService::new("Pulsar/0", pictures.clone(), move || {
        let _ = wake.send(());
    });

    service.request(Lookup {
        riot_id: riot_id.to_owned(),
        region: "KR".to_owned(),
        game,
    });

    woken.recv_timeout(PATIENCE).expect("an answer in time");

    let answer = service.take_answers().remove(0);
    (answer.finding.expect("an answer"), pictures)
}

fn known_player(game: RankedGame) -> (AccountStats, ProfilePictures) {
    match look_up(KNOWN_PLAYER, game) {
        (Finding::Player(stats), pictures) => (*stats, pictures),
        (Finding::Nobody, _) => panic!("{KNOWN_PLAYER} is gone"),
    }
}

#[test]
#[ignore = "asks OP.GG"]
fn a_league_player_has_a_level_and_a_picture() {
    let (stats, pictures) = known_player(RankedGame::League);

    assert!(stats.level > 900, "{stats:?}");
    assert!(pictures.has(stats.icon_in(RankedGame::League)));
}

#[test]
#[ignore = "asks OP.GG"]
fn a_tactics_player_has_a_level() {
    let (stats, _) = known_player(RankedGame::Tactics);
    assert!(stats.level > 900, "{stats:?}");
}

#[test]
#[ignore = "asks OP.GG"]
fn somebody_who_does_not_exist_is_nobody() {
    for game in [RankedGame::League, RankedGame::Valorant] {
        let (finding, _) = look_up("zqxjkvwy nobody#zq9x", game);
        assert_eq!(finding, Finding::Nobody, "{game:?}");
    }
}
