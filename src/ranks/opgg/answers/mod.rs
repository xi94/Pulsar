//! Requests to OP.GG and the parsing of its answers.
//!
//! League comes from OP.GG's own API, while Teamfight Tactics and Valorant are only on its web
//! pages, inside the data the page was built from.

mod notation;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::accounts::stats::{AccountStats, QueueRank, RiotId, Tier, ValorantStats};
use crate::ranks::error::{Error, Result};
use crate::text::contains_ignoring_case;

/// The address for League lookups, which are POST requests.
pub(super) const ENDPOINT: &str = "https://mcp-api.op.gg/mcp";

/// The content type of a League lookup.
pub(super) const CONTENT_TYPE: &str = "application/json";

/// The kinds of answers a League lookup accepts. The endpoint insists on both.
pub(super) const ACCEPT: &str = "application/json, text/event-stream";

const PROFILE_TOOL: &str = "lol_get_summoner_profile";
const PROFILE_FIELDS: [&str; 3] = [
    "data.summoner.{game_name,tagline,level,profile_image_url,puuid}",
    "data.summoner.league_stats[].{game_type,win,lose}",
    "data.summoner.league_stats[].tier_info.{tier,division,lp}",
];

/// The start of the profile in the data of a page, which is JSON inside a JavaScript string.
const PAGE_PROFILE: &str = r#"\"profile\":{"#;

/// The body of a League lookup.
pub(super) fn profile_request(riot_id: RiotId<'_>, region: &str) -> String {
    json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": {
            "name": PROFILE_TOOL,
            "arguments": {
                "game_name": riot_id.name,
                "tag_line": riot_id.tag,
                "region": region,
                "desired_output_fields": PROFILE_FIELDS,
            },
        },
    })
    .to_string()
}

/// The answer to a League lookup, in the shape every JSON-RPC answer has.
#[derive(Deserialize)]
struct Reply {
    error: Option<ReplyError>,
    result: Option<ReplyResult>,
}

#[derive(Deserialize)]
struct ReplyError {
    #[serde(default)]
    message: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReplyResult {
    content: Vec<ReplyPart>,
    #[serde(default)]
    is_error: bool,
}

#[derive(Deserialize)]
struct ReplyPart {
    text: Option<String>,
}

/// Reads the answer to a League lookup.
///
/// # Errors
///
/// Fails with [`Error::PlayerNotFound`] when there is no such player, with [`Error::Busy`] when
/// OP.GG would not answer, and with [`Error::NotJson`] or [`Error::Unreadable`] when the answer
/// makes no sense.
pub(super) fn read_profile(reply: &str) -> Result<AccountStats> {
    let refusal = |message: &str| {
        if contains_ignoring_case(message, "not found") {
            Error::PlayerNotFound
        } else {
            Error::Busy
        }
    };

    let reply: Reply = serde_json::from_str(reply).map_err(Error::NotJson)?;
    if let Some(error) = reply.error {
        return Err(refusal(&error.message));
    }

    let result = reply.result.ok_or(Error::Unreadable)?;
    let text = result
        .content
        .into_iter()
        .find_map(|part| part.text)
        .ok_or(Error::Unreadable)?;

    if result.is_error {
        return Err(refusal(&text));
    }

    let answer = notation::read(&text).ok_or(Error::Unreadable)?;
    let summoner = &answer["data"]["summoner"];
    if !summoner.is_object() {
        return Err(Error::PlayerNotFound);
    }

    let mut stats = AccountStats {
        level: number(&summoner["level"]),
        icon_id: summoner["profile_image_url"]
            .as_str()
            .map_or(0, icon_id_from_url),
        puuid: summoner["puuid"].as_str().unwrap_or_default().to_owned(),
        ..AccountStats::default()
    };

    for queue in summoner["league_stats"].as_array().into_iter().flatten() {
        match queue["game_type"].as_str() {
            Some("SOLORANKED") => stats.solo = league_rank(queue),
            Some("FLEXRANKED") => stats.flex = league_rank(queue),
            _ => {}
        }
    }

    Ok(stats)
}

/// Reads both Teamfight Tactics ranks from a player's page into `stats`.
///
/// # Errors
///
/// Fails with [`Error::Unreadable`] when the page has no ranks on it.
pub(super) fn read_tactics_page(page: &str, stats: &mut AccountStats) -> Result<()> {
    let profile = page_profile(page).ok_or(Error::Unreadable)?;
    let ranks = profile["ranks"].as_array().ok_or(Error::Unreadable)?;

    for rank in ranks {
        match rank["queueType"].as_str() {
            Some("RANKED_TFT") => stats.tft = tactics_rank(rank),
            Some("RANKED_TFT_DOUBLE_UP") => stats.double_up = tactics_rank(rank),
            _ => {}
        }
    }

    Ok(())
}

/// Reads a player's Valorant page.
///
/// # Errors
///
/// Fails with [`Error::PlayerNotFound`] when the page has no player on it, which is how OP.GG
/// answers for a Riot ID it does not know.
pub(super) fn read_valorant_page(page: &str) -> Result<ValorantStats> {
    let profile = page_profile(page)
        .filter(|profile| profile["puuid"].is_string())
        .ok_or(Error::PlayerNotFound)?;

    Ok(ValorantStats {
        rank: valorant_rank(number(&profile["competitiveTier"])),
        level: number(&profile["level"]),
        card_id: profile["playerCardId"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
        ..ValorantStats::default()
    })
}

/// The number of the League profile icon in an image address, or 0.
pub(super) fn icon_id_from_url(url: &str) -> u32 {
    let Some((_, rest)) = url.rsplit_once("profileIcon") else {
        return 0;
    };

    let digits = rest
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(rest.len());

    rest[..digits].parse().unwrap_or(0)
}

/// A count, where anything that is not one reads as 0.
fn number<T: TryFrom<u64> + Default>(value: &Value) -> T {
    value
        .as_u64()
        .and_then(|number| T::try_from(number).ok())
        .unwrap_or_default()
}

fn tier_of(value: &Value) -> Tier {
    value.as_str().map_or(Tier::Unranked, Tier::from_name)
}

fn league_rank(queue: &Value) -> QueueRank {
    const LOWEST_DIVISION: u8 = 4;

    let standing = &queue["tier_info"];
    let tier = tier_of(&standing["tier"]);
    if tier == Tier::Unranked {
        return QueueRank::default();
    }

    let division: u8 = number(&standing["division"]);
    QueueRank {
        tier,
        division: if tier.has_divisions() && division <= LOWEST_DIVISION {
            division
        } else {
            0
        },
        lp: number(&standing["lp"]),
        wins: number(&queue["win"]),
        losses: number(&queue["lose"]),
    }
}

fn tactics_rank(rank: &Value) -> QueueRank {
    let tier = tier_of(&rank["tier"]);
    if tier == Tier::Unranked {
        return QueueRank::default();
    }

    let division = match rank["division"].as_str() {
        Some("I") => 1,
        Some("II") => 2,
        Some("III") => 3,
        Some("IV") => 4,
        _ => 0,
    };

    let games: u32 = number(&rank["games"]);
    let top_four = number::<u32>(&rank["top4Count"]).min(games);

    QueueRank {
        tier,
        division: if tier.has_divisions() { division } else { 0 },
        lp: number(&rank["points"]),
        wins: top_four,
        losses: games - top_four,
    }
}

/// Valorant numbers its ranks from Iron 1 at 3 to Radiant at 27, three to a tier.
fn valorant_rank(tier_id: u8) -> QueueRank {
    const FIRST_ID: u8 = 3;
    const RADIANT_ID: u8 = 27;
    const DIVISIONS: u8 = 3;
    const TIERS: [Tier; 8] = [
        Tier::Iron,
        Tier::Bronze,
        Tier::Silver,
        Tier::Gold,
        Tier::Platinum,
        Tier::Diamond,
        Tier::Ascendant,
        Tier::Immortal,
    ];

    let (tier, division) = match tier_id {
        RADIANT_ID => (Tier::Radiant, 0),
        FIRST_ID..RADIANT_ID => {
            let step = tier_id - FIRST_ID;
            (TIERS[usize::from(step / DIVISIONS)], step % DIVISIONS + 1)
        }
        _ => (Tier::Unranked, 0),
    };

    QueueRank {
        tier,
        division,
        ..QueueRank::default()
    }
}

/// The player's profile out of a page's data. It is an object inside a JavaScript string, so
/// one layer of escaping comes off before it is JSON.
fn page_profile(page: &str) -> Option<Value> {
    let start = page.find(PAGE_PROFILE)? + PAGE_PROFILE.len() - 1;
    let escaped = &page[start..];

    // The string ends at the first quote that is not escaped.
    let mut previous_escapes = false;
    let end = escaped.bytes().position(|byte| {
        let ends = byte == b'"' && !previous_escapes;
        previous_escapes = byte == b'\\' && !previous_escapes;
        ends
    })?;

    let text: String = serde_json::from_str(&format!("\"{}\"", &escaped[..end])).ok()?;

    // The profile is followed by the rest of the page's data, which is left alone.
    serde_json::Deserializer::from_str(&text)
        .into_iter::<Value>()
        .next()?
        .ok()
}

#[cfg(test)]
mod tests;
