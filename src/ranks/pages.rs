//! Where players and their pictures are on the web.

use crate::accounts::stats::RiotId;

/// A player's League page.
pub(crate) fn league(riot_id: RiotId<'_>, region: &str) -> String {
    format!(
        "https://op.gg/lol/summoners/{}/{}",
        region.to_lowercase(),
        url_name(riot_id)
    )
}

/// A player's Teamfight Tactics page.
pub(crate) fn tactics(riot_id: RiotId<'_>, region: &str) -> String {
    format!(
        "https://op.gg/tft/summoners/{}/{}",
        region.to_lowercase(),
        url_name(riot_id)
    )
}

/// A player's Valorant page.
pub(crate) fn valorant(riot_id: RiotId<'_>) -> String {
    format!("https://op.gg/valorant/profile/{}", url_name(riot_id))
}

/// A player's page on DPM.LOL.
pub(crate) fn dpm(riot_id: RiotId<'_>) -> String {
    format!("https://dpm.lol/{}", url_name(riot_id))
}

/// The picture of a Valorant player card.
pub(crate) fn valorant_card(card_id: &str) -> String {
    format!(
        "https://c-valorant-api.op.gg/Assets/PlayerCards/{}_small.png",
        url_encoded(card_id)
    )
}

fn url_name(riot_id: RiotId<'_>) -> String {
    format!("{}-{}", url_encoded(riot_id.name), url_encoded(riot_id.tag))
}

fn url_encoded(text: &str) -> String {
    use std::fmt::Write as _;

    text.bytes()
        .fold(String::with_capacity(text.len()), |mut encoded, byte| {
            if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
                encoded.push(char::from(byte));
            } else {
                // Writing to a string cannot fail.
                write!(encoded, "%{byte:02X}").ok();
            }

            encoded
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_riot_id_is_encoded_in_every_address() {
        let id = RiotId {
            name: "Side Note",
            tag: "T へ T",
        };

        let name = "Side%20Note-T%20%E3%81%B8%20T";

        assert_eq!(
            league(id, "EUW"),
            format!("https://op.gg/lol/summoners/euw/{name}")
        );

        assert_eq!(
            tactics(id, "EUW"),
            format!("https://op.gg/tft/summoners/euw/{name}")
        );

        assert_eq!(
            valorant(id),
            format!("https://op.gg/valorant/profile/{name}")
        );

        assert_eq!(dpm(id), format!("https://dpm.lol/{name}"));
    }

    #[test]
    fn a_player_card_is_named_by_its_id() {
        assert_eq!(
            valorant_card("BDC68933"),
            "https://c-valorant-api.op.gg/Assets/PlayerCards/BDC68933_small.png"
        );
    }
}
