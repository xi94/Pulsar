//! Every picture Pulsar shows, loaded in the background the first time it is needed.

use pgui::{ImageData, ImageResult, ImageStore, MovingImage, Waker};

use crate::accounts::games::Game;
use crate::accounts::stats::Tier;
use crate::storage::{CustomBanners, ProfilePictures, Storage};

/// Wider banners are scaled down. No window shows more of them.
const MAX_BANNER_WIDTH: u32 = 2560;

/// Pulsar's logo.
pub(crate) const LOGO: &[u8] = include_bytes!("../assets/art/icons/logo_icon.png");

pub(crate) type Art = ImageStore<Picture>;

/// A picture on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Picture {
    /// Pulsar's own mark, in white so that it can take the accent colour.
    AppMark,

    /// Pulsar's logo in its own colours, for places where it is big.
    Logo,

    /// The mark of GitHub, in white so that it can take the colour of a label.
    GitHubMark,

    GameIcon(Game),

    /// The game's icon without its colours, for a game that is switched off.
    GreyGameIcon(Game),

    Banner(Game),
    CustomBanner(Game),

    /// The picture of an account whose own is not known.
    BlankProfile,

    /// A downloaded profile picture, by the key it is kept under.
    Profile(u32),

    Emblem(Tier),
    Helmet(Tier),
    Wings(Tier),

    /// Valorant's emblem for a tier and its division.
    ValorantEmblem(Tier, u8),
}

/// The pictures that come with Pulsar, and the ones in the user's data folder.
pub(crate) fn load(waker: Waker, storage: &Storage) -> Art {
    let banners = storage.banners();
    let profiles = storage.profile_pictures();

    ImageStore::new(waker, move |picture| read(*picture, &banners, &profiles))
}

fn read(picture: Picture, banners: &CustomBanners, profiles: &ProfilePictures) -> ImageResult {
    let bytes: &'static [u8] = match picture {
        Picture::AppMark => include_bytes!("../assets/art/icons/app_mark.png"),
        Picture::Logo => LOGO,
        Picture::GitHubMark => include_bytes!("../assets/art/icons/github_mark.png"),
        Picture::BlankProfile => include_bytes!("../assets/art/icons/default_profile_icon.jpg"),

        Picture::Profile(key) => {
            let image = profiles.read(key)?.ok_or("it was not downloaded yet")?;
            return Ok(image.into());
        }

        Picture::GameIcon(game) => game_icon(game),
        Picture::GreyGameIcon(game) => {
            return Ok(ImageData::decode(game_icon(game))?.greyscale().into());
        }

        Picture::Banner(game) => banner(game),
        Picture::CustomBanner(game) => {
            let image = banners.read(game)?.ok_or("the custom banner is gone")?;
            if let Some(moving) = MovingImage::decode(&image, MAX_BANNER_WIDTH)? {
                return Ok(moving.into());
            }

            let still = ImageData::decode(&image)?.limited_to_width(MAX_BANNER_WIDTH);
            return Ok(still.into());
        }

        Picture::Emblem(tier) => emblem(tier),
        Picture::Helmet(tier) => helmet(tier),
        Picture::Wings(tier) => wings(tier).ok_or("this tier has no wings")?,
        Picture::ValorantEmblem(tier, division) => valorant_emblem(tier, division),
    };

    Ok(bytes.into())
}

pub(crate) fn game_icon(game: Game) -> &'static [u8] {
    match game {
        Game::League => include_bytes!("../assets/art/icons/league_of_legends_icon.png"),
        Game::Tactics => include_bytes!("../assets/art/icons/teamfight_tactics_icon.png"),
        Game::Valorant => include_bytes!("../assets/art/icons/valorant_icon.png"),
        Game::TwoXko => include_bytes!("../assets/art/icons/two_xko_icon.png"),
        Game::Runeterra => include_bytes!("../assets/art/icons/runeterra_icon.png"),
    }
}

fn banner(game: Game) -> &'static [u8] {
    match game {
        Game::League => include_bytes!("../assets/art/banners/league_of_legends.webp"),
        Game::Tactics => include_bytes!("../assets/art/banners/teamfight_tactics.webp"),
        Game::Valorant => include_bytes!("../assets/art/banners/valorant.webp"),
        Game::TwoXko => include_bytes!("../assets/art/banners/two_xko.webp"),
        Game::Runeterra => include_bytes!("../assets/art/banners/runeterra.webp"),
    }
}

/// League's emblem. The tiers that only Valorant has are drawn by [`valorant_emblem`].
fn emblem(tier: Tier) -> &'static [u8] {
    match tier {
        Tier::Iron => include_bytes!("../assets/art/ranks/iron_emblem.webp"),
        Tier::Bronze => include_bytes!("../assets/art/ranks/bronze_emblem.webp"),
        Tier::Silver => include_bytes!("../assets/art/ranks/silver_emblem.webp"),
        Tier::Gold => include_bytes!("../assets/art/ranks/gold_emblem.webp"),
        Tier::Platinum => include_bytes!("../assets/art/ranks/platinum_emblem.webp"),
        Tier::Emerald => include_bytes!("../assets/art/ranks/emerald_emblem.webp"),
        Tier::Diamond => include_bytes!("../assets/art/ranks/diamond_emblem.webp"),
        Tier::Master => include_bytes!("../assets/art/ranks/master_emblem.webp"),
        Tier::Grandmaster => include_bytes!("../assets/art/ranks/grandmaster_emblem.webp"),
        Tier::Challenger => include_bytes!("../assets/art/ranks/challenger_emblem.webp"),
        Tier::Unranked | Tier::Ascendant | Tier::Immortal | Tier::Radiant => {
            include_bytes!("../assets/art/ranks/unranked_emblem.webp")
        }
    }
}

/// The helmet from the older ranked art, or the emblem where there never was one.
fn helmet(tier: Tier) -> &'static [u8] {
    match tier {
        Tier::Iron => include_bytes!("../assets/art/ranks/iron_helmet.webp"),
        Tier::Bronze => include_bytes!("../assets/art/ranks/bronze_helmet.webp"),
        Tier::Gold => include_bytes!("../assets/art/ranks/gold_helmet.webp"),
        Tier::Platinum => include_bytes!("../assets/art/ranks/platinum_helmet.webp"),
        Tier::Emerald => include_bytes!("../assets/art/ranks/emerald_helmet.webp"),
        Tier::Diamond => include_bytes!("../assets/art/ranks/diamond_helmet.webp"),
        Tier::Master => include_bytes!("../assets/art/ranks/master_helmet.webp"),
        Tier::Grandmaster => include_bytes!("../assets/art/ranks/grandmaster_helmet.webp"),
        Tier::Challenger => include_bytes!("../assets/art/ranks/challenger_helmet.webp"),
        Tier::Silver | Tier::Unranked | Tier::Ascendant | Tier::Immortal | Tier::Radiant => {
            emblem(tier)
        }
    }
}

fn wings(tier: Tier) -> Option<&'static [u8]> {
    Some(match tier {
        Tier::Iron => include_bytes!("../assets/art/ranks/iron_wings.webp"),
        Tier::Bronze => include_bytes!("../assets/art/ranks/bronze_wings.webp"),
        Tier::Silver => include_bytes!("../assets/art/ranks/silver_wings.webp"),
        Tier::Gold => include_bytes!("../assets/art/ranks/gold_wings.webp"),
        Tier::Platinum => include_bytes!("../assets/art/ranks/platinum_wings.webp"),
        Tier::Emerald => include_bytes!("../assets/art/ranks/emerald_wings.webp"),
        Tier::Diamond => include_bytes!("../assets/art/ranks/diamond_wings.webp"),
        Tier::Master => include_bytes!("../assets/art/ranks/master_wings.webp"),
        Tier::Grandmaster => include_bytes!("../assets/art/ranks/grandmaster_wings.webp"),
        Tier::Challenger => include_bytes!("../assets/art/ranks/challenger_wings.webp"),
        Tier::Unranked | Tier::Ascendant | Tier::Immortal | Tier::Radiant => return None,
    })
}

fn valorant_emblem(tier: Tier, division: u8) -> &'static [u8] {
    /// The three pictures of a tier, lowest division first.
    macro_rules! divisions {
        ($name:literal) => {
            [
                include_bytes!(concat!("../assets/art/ranks/valorant_", $name, "_1.webp"))
                    .as_slice(),
                include_bytes!(concat!("../assets/art/ranks/valorant_", $name, "_2.webp")),
                include_bytes!(concat!("../assets/art/ranks/valorant_", $name, "_3.webp")),
            ]
        };
    }

    let pictures = match tier {
        Tier::Iron => divisions!("iron"),
        Tier::Bronze => divisions!("bronze"),
        Tier::Silver => divisions!("silver"),
        Tier::Gold => divisions!("gold"),
        Tier::Platinum => divisions!("platinum"),
        Tier::Diamond => divisions!("diamond"),
        Tier::Ascendant => divisions!("ascendant"),
        Tier::Immortal => divisions!("immortal"),
        Tier::Radiant => return include_bytes!("../assets/art/ranks/valorant_radiant.webp"),
        _ => return emblem(Tier::Unranked),
    };

    let index = usize::from(division.saturating_sub(1)).min(pictures.len() - 1);
    pictures[index]
}
