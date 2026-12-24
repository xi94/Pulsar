use super::*;
use crate::accounts::games::RankedGame;
use crate::accounts::stats::{DEFAULT_PROFILE_ICON, card_key};

const RANKED_REPLY: &str = r#"{"jsonrpc":"2.0","id":1,"result":{"content":[{"type":"text","text":"class LolGetSummonerProfile: data\nclass Data: summoner\nclass Summoner: puuid,game_name,tagline,profile_image_url,level,league_stats\nclass LeagueStat: game_type,tier_info,win,lose\nclass TierInfo: tier,division,lp\n\nLolGetSummonerProfile(Data(Summoner(\"XbXY-puuid\",\"Hide on bush\",\"KR1\",\"https:\/\/opgg-static.akamaized.net\/meta\/images\/profile_icons\/profileIcon6.jpg\",946,[LeagueStat(\"SOLORANKED\",TierInfo(\"DIAMOND\",1,75),448,371),LeagueStat(\"FLEXRANKED\",TierInfo(null,null,null),null,null),LeagueStat(\"ARENA\",TierInfo(null,null,null),null,null)])))"}]}}"#;

const APEX_REPLY: &str = r#"{"jsonrpc":"2.0","id":1,"result":{"content":[{"type":"text","text":"class LolGetSummonerProfile: data\nclass Data: summoner\nclass Summoner: puuid,game_name,tagline,profile_image_url,level,league_stats\nclass LeagueStat: game_type,tier_info,win,lose\nclass TierInfo: tier,division,lp\n\nLolGetSummonerProfile(Data(Summoner(\"p\",\"Apex\",\"EUW\",\"https:\/\/x\/profileIcon5367.jpg\",612,[LeagueStat(\"FLEXRANKED\",TierInfo(\"GRANDMASTER\",1,812),120,80)])))"}]}}"#;

const TACTICS_PAGE: &str = r#"<script>self.__next_f.push([1,"8c:[\"$\",\"$L91\",null,{\"data\":{\"status\":\"ready\",\"profile\":{\"region\":\"euw\",\"tagLine\":\"T へ T\",\"note\":\"a \\\"quoted\\\" {brace}\",\"ranks\":[{\"queueType\":\"RANKED_TFT\",\"tier\":\"PLATINUM\",\"division\":\"II\",\"points\":35,\"top4Count\":110,\"games\":200},{\"queueType\":\"RANKED_TFT_DOUBLE_UP\",\"tier\":\"MASTER\",\"division\":\"I\",\"points\":120,\"top4Count\":13,\"games\":17}],\"previousSeasons\":[]}}}]\n"])</script>"#;

fn valorant_page(tier: &str) -> String {
    r#"<script>self.__next_f.push([1,"{\"profile\":{\"puuid\":\"abc\",\"gameName\":\"Side Note\",\"level\":196,\"playerCardId\":\"BDC68933-49E4-E183-7AC0-39AE82A29581\",\"competitiveTier\":TIER,\"tierHistories\":[{\"id\":1,\"tierId\":3}]}}"])</script>"#
        .replace("TIER", tier)
}

#[test]
fn an_opgg_profile_gives_level_icon_and_both_ranked_queues() {
    let stats = read_profile(RANKED_REPLY).expect("a profile");

    assert_eq!((stats.level, stats.icon_id), (946, 6));
    assert_eq!(stats.puuid, "XbXY-puuid");
    let solo = QueueRank {
        tier: Tier::Diamond,
        division: 1,
        lp: 75,
        wins: 448,
        losses: 371,
    };

    assert_eq!(stats.solo, solo);
    assert_eq!(stats.solo.win_rate(), Some(55));
    assert_eq!(stats.flex, QueueRank::default());
}

#[test]
fn apex_tiers_have_no_division_and_an_unlisted_queue_stays_unranked() {
    let stats = read_profile(APEX_REPLY).expect("a profile");

    assert_eq!(
        (stats.flex.tier, stats.flex.division, stats.flex.lp),
        (Tier::Grandmaster, 0, 812)
    );

    assert_eq!(stats.solo.tier, Tier::Unranked);
}

#[test]
fn answers_that_are_not_a_profile_become_errors() {
    let not_found = r#"{"error":{"code":-32600,"message":"Summoner not found"}}"#;
    let busy = r#"{"error":{"code":-32000,"message":"Too many requests"}}"#;
    let tool_error =
        r#"{"result":{"isError":true,"content":[{"type":"text","text":"Not Found"}]}}"#;

    let unclosed = r#"{"result":{"content":[{"type":"text","text":"Summoner(\"unclosed"}]}}"#;

    assert!(matches!(
        read_profile(not_found),
        Err(Error::PlayerNotFound)
    ));

    assert!(matches!(
        read_profile(tool_error),
        Err(Error::PlayerNotFound)
    ));

    assert!(matches!(read_profile(busy), Err(Error::Busy)));
    assert!(matches!(
        read_profile("<html>busy</html>"),
        Err(Error::NotJson(_))
    ));

    assert!(matches!(read_profile(unclosed), Err(Error::Unreadable)));
}

#[test]
fn a_fetched_account_without_an_icon_shows_the_default_one() {
    let stats = AccountStats {
        fetched_at: 1,
        ..AccountStats::default()
    };

    assert!(stats.was_fetched());
    assert_eq!(stats.icon_in(RankedGame::League), DEFAULT_PROFILE_ICON);
    assert_eq!(
        icon_id_from_url("https://x/profile_icons/profileIcon7094.jpg?image=q_auto"),
        7094
    );

    assert_eq!(icon_id_from_url("https://x/nothing.jpg"), 0);
}

#[test]
fn the_profile_request_names_the_tool_riot_id_and_region() {
    let request = profile_request(
        RiotId {
            name: "Side Note",
            tag: "Pijon",
        },
        "EUW",
    );

    let request: Value = serde_json::from_str(&request).expect("json");
    let params = &request["params"];

    assert_eq!(params["name"], "lol_get_summoner_profile");
    assert_eq!(params["arguments"]["game_name"], "Side Note");
    assert_eq!(params["arguments"]["tag_line"], "Pijon");
    assert_eq!(params["arguments"]["region"], "EUW");
}

#[test]
fn a_tactics_page_gives_the_ranked_and_double_up_ranks() {
    let mut stats = AccountStats::default();
    read_tactics_page(TACTICS_PAGE, &mut stats).expect("ranks");

    assert_eq!(
        (stats.tft.tier, stats.tft.division, stats.tft.lp),
        (Tier::Platinum, 2, 35)
    );

    assert_eq!(stats.tft.win_rate(), Some(55));
    assert_eq!(
        (stats.double_up.tier, stats.double_up.division),
        (Tier::Master, 0)
    );

    assert!(read_tactics_page("<html>nothing</html>", &mut stats).is_err());
}

#[test]
fn a_valorant_page_gives_the_competitive_tier_and_division() {
    let rank = |tier: &str| {
        let rank = read_valorant_page(&valorant_page(tier))
            .expect("a player")
            .rank;

        (rank.tier, rank.division)
    };

    assert_eq!(rank("14"), (Tier::Gold, 3));
    assert_eq!(rank("3"), (Tier::Iron, 1));
    assert_eq!(rank("26"), (Tier::Immortal, 3));
    assert_eq!(rank("27"), (Tier::Radiant, 0));
    assert_eq!(rank("0"), (Tier::Unranked, 0));
    assert_eq!(rank("999"), (Tier::Unranked, 0));

    let stats = read_valorant_page(&valorant_page("14")).expect("a player");
    assert_eq!(stats.level, 196);
    assert_eq!(stats.card_id, "BDC68933-49E4-E183-7AC0-39AE82A29581");
    assert_ne!(card_key(&stats.card_id), DEFAULT_PROFILE_ICON);

    let nobody = read_valorant_page(r#"<script>{\"rankTiers\":[]}</script>"#);
    assert!(matches!(nobody, Err(Error::PlayerNotFound)));
}
