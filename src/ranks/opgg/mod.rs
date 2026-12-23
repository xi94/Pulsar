//! Asking OP.GG about one player.

mod answers;

use answers::{ACCEPT, CONTENT_TYPE, ENDPOINT};
use http_client::Client;

use crate::accounts::games::RankedGame;
use crate::accounts::region;
use crate::accounts::stats::{AccountStats, RiotId};
use crate::ranks::error::{Error, Result};
use crate::ranks::lookup::{Finding, Lookup};
use crate::ranks::{pages, pictures};
use crate::storage::ProfilePictures;

const REPLY_LIMIT: usize = 64 * 1024;
const PAGE_LIMIT: usize = 4 * 1024 * 1024;

/// Asks about a player, and keeps their picture in `pictures`.
pub(crate) fn look_up(
    client: &Client,
    pictures: &ProfilePictures,
    lookup: &Lookup,
) -> Result<Finding> {
    let riot_id = RiotId::parse(&lookup.riot_id).ok_or(Error::Unanswerable)?;

    let found = match lookup.game {
        RankedGame::Valorant => valorant(client, riot_id),
        RankedGame::League => league(client, riot_id, &lookup.region),
        RankedGame::Tactics => tactics(client, riot_id, &lookup.region),
    };

    match found {
        Ok(stats) => {
            pictures::download_those_of(client, pictures, &stats);
            Ok(Finding::Player(Box::new(stats)))
        }
        Err(Error::PlayerNotFound) => Ok(Finding::Nobody),
        Err(error) => Err(error),
    }
}

fn league(client: &Client, riot_id: RiotId<'_>, region: &str) -> Result<AccountStats> {
    if !region::is_known(region) {
        return Err(Error::Unanswerable);
    }

    let question = answers::profile_request(riot_id, region);
    let reply = client
        .post(ENDPOINT, CONTENT_TYPE, question.as_bytes())
        .accept(ACCEPT)
        .limit(REPLY_LIMIT)
        .send()?;

    answers::read_profile(&String::from_utf8_lossy(&reply))
}

/// The League profile has the picture and the level. The ranks are only on the player's page.
fn tactics(client: &Client, riot_id: RiotId<'_>, region: &str) -> Result<AccountStats> {
    let mut stats = league(client, riot_id, region)?;
    let page = page(client, &pages::tactics(riot_id, region))?;

    if let Err(error) = answers::read_tactics_page(&page, &mut stats) {
        // The page of someone who never played has no ranks on it either.
        tracing::debug!(%error, "a Teamfight Tactics page had no ranks");
    }

    Ok(stats)
}

/// OP.GG has no page for a player it does not know, so a missing one is an answer too.
fn valorant(client: &Client, riot_id: RiotId<'_>) -> Result<AccountStats> {
    const NOT_FOUND: u16 = 404;

    let page = page(client, &pages::valorant(riot_id)).map_err(|error| match error {
        Error::Request(http_client::Error::Status(NOT_FOUND)) => Error::PlayerNotFound,
        error => error,
    })?;

    Ok(AccountStats {
        valorant: answers::read_valorant_page(&page)?,
        ..AccountStats::default()
    })
}

fn page(client: &Client, url: &str) -> Result<String> {
    let page = client.get(url).limit(PAGE_LIMIT).send()?;
    Ok(String::from_utf8_lossy(&page).into_owned())
}
