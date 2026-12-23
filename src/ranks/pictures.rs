//! Downloading profile pictures.

use http_client::Client;

use crate::accounts::games::RankedGame;
use crate::accounts::stats::AccountStats;
use crate::ranks::pages;
use crate::storage::ProfilePictures;

const PICTURE_LIMIT: usize = 1024 * 1024;

/// Downloads the pictures `stats` is about, unless they are in `pictures` already.
pub(crate) fn download_those_of(client: &Client, pictures: &ProfilePictures, stats: &AccountStats) {
    if stats.icon_id != 0 {
        let key = stats.icon_in(RankedGame::League);
        download(client, pictures, key, &league_icon_urls(stats.icon_id));
    }

    let card = &stats.valorant.card_id;
    if !card.is_empty() {
        let key = stats.icon_in(RankedGame::Valorant);
        download(client, pictures, key, &[pages::valorant_card(card)]);
    }
}

/// Takes the picture from the first of `urls` that has it. A missing one is no reason to give up
/// on the ranks.
fn download(client: &Client, pictures: &ProfilePictures, key: u32, urls: &[String]) {
    if pictures.has(key) {
        return;
    }

    for url in urls {
        let picture = match client.get(url).limit(PICTURE_LIMIT).send() {
            Ok(picture) => picture,
            Err(error) => {
                tracing::debug!(url, %error, "a profile picture was not at this address");
                continue;
            }
        };

        if let Err(error) = pictures.save(key, &picture) {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "could not keep a profile picture"
            );
        }

        return;
    }
}

fn league_icon_urls(icon: u32) -> [String; 2] {
    [
        format!(
            "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/v1/profile-icons/{icon}.jpg"
        ),
        format!(
            "https://opgg-static.akamaized.net/meta/images/profile_icons/profileIcon{icon}.jpg"
        ),
    ]
}
