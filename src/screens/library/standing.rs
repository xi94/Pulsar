//! The profile picture, rank and win rate of an account, on cards and in the table alike.

use pgui::prelude::*;

use super::LibraryView;
use crate::accounts::games::RankedGame;
use crate::accounts::stats::{DEFAULT_PROFILE_ICON, QueueRank, Tier};
use crate::accounts::{Account, Standing};
use crate::art::Picture;
use crate::settings::RankEmblem;

/// The room an emblem takes. The picture itself reaches past it.
pub(super) const EMBLEM_BOX: f32 = 40.0;

/// The space between an emblem and the text beside it.
pub(super) const EMBLEM_GAP: f32 = 10.0;

/// The space between two lines of text about an account.
pub(super) const LINE_GAP: f32 = 4.0;

const UNRANKED_OPACITY: f32 = 0.6;

const WIDEST_POINTS: &str = "1000 LP";
const POINTS_BAR_GAP: f32 = 8.0;
const POINTS_BAR: Vec2 = Vec2::new(48.0, 2.0);
const POINTS_BAR_MIN_WIDTH: f32 = 30.0;

/// The dimensions of a rank block.
#[derive(Debug, Clone, Copy)]
pub(super) struct RankSize {
    pub(super) emblem: f32,
}

impl RankSize {
    /// The start of the text, from the left end of the block.
    pub(super) fn text_start(self) -> f32 {
        EMBLEM_BOX + self.text_gap()
    }

    fn text_gap(self) -> f32 {
        (self.emblem - EMBLEM_BOX) * 0.5 + EMBLEM_GAP
    }

    /// The width that fits every rank.
    pub(super) fn width(self, ui: &Ui<'_>) -> f32 {
        let widest_label = widest_rank_label(ui);
        let points = ui.ctx().text_width(TextStyle::Secondary, WIDEST_POINTS);

        let text = widest_label.max(points + POINTS_BAR_GAP + POINTS_BAR.x);
        (self.text_start() + text).ceil()
    }
}

fn widest_rank_label(ui: &Ui<'_>) -> f32 {
    [RankedGame::League, RankedGame::Valorant]
        .into_iter()
        .flat_map(|game| Tier::ALL.map(|tier| widest_label_of(ui, game, tier)))
        .fold(0.0, f32::max)
}

fn widest_label_of(ui: &Ui<'_>, game: RankedGame, tier: Tier) -> f32 {
    (0..=4)
        .map(|division| {
            let rank = QueueRank {
                tier,
                division,
                ..QueueRank::default()
            };

            ui.ctx().text_width(TextStyle::Body, &rank.label(game))
        })
        .fold(0.0, f32::max)
}

/// The width that fits every win rate and its record.
pub(super) fn win_rate_width(ui: &Ui<'_>) -> f32 {
    ["Win rate", "999W 999L"]
        .into_iter()
        .map(|text| ui.ctx().text_width(TextStyle::Caption, text))
        .fold(0.0, f32::max)
        .ceil()
}

/// Riot's colour for a tier.
fn tier_color(tier: Tier) -> Option<Color> {
    Some(match tier {
        Tier::Unranked => return None,
        Tier::Iron => Color::rgb(122, 106, 100),
        Tier::Bronze => Color::rgb(176, 113, 79),
        Tier::Silver => Color::rgb(152, 166, 179),
        Tier::Gold => Color::rgb(217, 168, 75),
        Tier::Platinum => Color::rgb(79, 184, 173),
        Tier::Emerald => Color::rgb(63, 179, 127),
        Tier::Diamond => Color::rgb(115, 147, 242),
        Tier::Master => Color::rgb(180, 106, 217),
        Tier::Grandmaster => Color::rgb(222, 90, 85),
        Tier::Challenger => Color::rgb(232, 196, 92),
        Tier::Ascendant => Color::rgb(69, 176, 122),
        Tier::Immortal => Color::rgb(201, 71, 91),
        Tier::Radiant => Color::rgb(241, 216, 122),
    })
}

/// The emblem of a tier in `view`'s game.
pub(super) fn emblem(view: &LibraryView<'_>, tier: Tier, division: u8) -> Option<Texture> {
    let is_valorant = view.ranked() == Some(RankedGame::Valorant);

    let picture = if is_valorant && tier != Tier::Unranked {
        Picture::ValorantEmblem(tier, division)
    } else if view.settings.rank_emblem == RankEmblem::Helmet {
        Picture::Helmet(tier)
    } else {
        Picture::Emblem(tier)
    };

    view.art.get(&picture)
}

/// An emblem at `size`. A rank's art has light in it that needs something dark behind it, but the
/// faint one that stands for no rank does not.
fn emblem_image(picture: Texture, size: Vec2, opacity: f32) -> Image {
    let image = Image::new(picture, size)
        .contain()
        .tint(Color::WHITE.faded_by(opacity));

    if opacity < 1.0 {
        image
    } else {
        image.glowing()
    }
}

/// The account's profile picture with its level.
pub(crate) fn avatar(view: &LibraryView<'_>, account: Option<&Account>, size: f32) -> Avatar {
    match account {
        Some(account) => with_level(view, account, plain_avatar(view, account, size)),
        None => Avatar::new(view.art.get(&Picture::BlankProfile), size).muted(true),
    }
}

/// Adds the account's level to its profile picture, if it is known and to be shown.
fn with_level(view: &LibraryView<'_>, account: &Account, avatar: Avatar) -> Avatar {
    let level = view
        .ranked()
        .filter(|&game| is_known(account, game))
        .map_or(0, |game| view.level_of(account, game));

    if level > 0 {
        avatar.badge(level.to_string())
    } else {
        avatar
    }
}

/// The width of the wings, as a share of the picture between them.
pub(super) const WINGS_WIDTH: f32 = 2.449;

/// The profile picture in its rank's wings with the level, for a card.
pub(super) fn winged_avatar(view: &LibraryView<'_>, account: &Account, size: f32) -> Avatar {
    /// The position of the picture's centre within the wings.
    const WINGS_CENTER: f32 = 0.6813;

    let wings = framed_tier(view, account)
        .and_then(|tier| Some((view.art.get(&Picture::Wings(tier))?, wings_reach(tier))));

    let Some((picture, (above, below))) = wings else {
        return avatar(view, Some(account), size);
    };

    let winged = plain_avatar(view, account, size).ornament(AvatarOrnament {
        picture,
        width: WINGS_WIDTH,
        center: WINGS_CENTER,
        above,
        below,
    });

    with_level(view, account, winged)
}

/// The profile picture for the head of a window, beside a few lines of text.
pub(crate) fn small_winged_avatar(view: &LibraryView<'_>, account: &Account) -> Avatar {
    const SIZE: f32 = 48.0;

    winged_avatar(view, account, SIZE).with_ornament_room()
}

/// The reach of a tier's wings above and below the centre of the profile picture, as multiples of
/// its size. The pictures are all the same size, but higher tiers fill more of theirs.
pub(super) fn wings_reach(tier: Tier) -> (f32, f32) {
    match tier {
        Tier::Iron => (0.55, 0.55),
        Tier::Bronze => (0.55, 0.60),
        Tier::Silver => (0.55, 0.64),
        Tier::Gold => (0.72, 0.73),
        Tier::Platinum => (0.67, 0.67),
        Tier::Emerald => (0.89, 0.65),
        Tier::Diamond => (0.95, 0.68),
        Tier::Master => (1.12, 0.79),
        Tier::Grandmaster => (1.46, 0.82),
        Tier::Challenger => (1.80, 0.78),
        Tier::Unranked | Tier::Ascendant | Tier::Immortal | Tier::Radiant => (0.0, 0.0),
    }
}

/// The profile picture in a ring of its rank's colour, for a row that has no room for wings.
pub(super) fn ringed_avatar(view: &LibraryView<'_>, account: &Account, size: f32) -> Avatar {
    match framed_tier(view, account).and_then(tier_color) {
        Some(color) => plain_avatar(view, account, size).ring(color),
        None => avatar(view, Some(account), size),
    }
}

/// The profile picture in a ring of its rank's colour, whatever the user frames theirs with.
pub(crate) fn tier_ringed_avatar(view: &LibraryView<'_>, account: &Account, size: f32) -> Avatar {
    let color = view
        .ranked()
        .and_then(|game| tier_color(account.shown_tier(game)));

    let avatar = plain_avatar(view, account, size);

    match color {
        Some(color) => avatar.ring(color),
        None => avatar,
    }
}

/// The profile picture alone.
pub(crate) fn plain_avatar(view: &LibraryView<'_>, account: &Account, size: f32) -> Avatar {
    let known_in = view.ranked().filter(|&game| is_known(account, game));

    let own = known_in
        .map(|game| account.stats.icon_in(game))
        .filter(|&key| key != DEFAULT_PROFILE_ICON)
        .and_then(|key| view.art.get(&Picture::Profile(key)));

    let picture = own.or_else(|| view.art.get(&Picture::BlankProfile));

    Avatar::new(picture, size).muted(known_in.is_none())
}

/// Whether the account was looked up for `game` and found.
fn is_known(account: &Account, game: RankedGame) -> bool {
    !account.riot_id.is_empty() && account.stats.covers(game) && !account.stats.is_unknown(game)
}

/// The tier that frames the profile picture, if there is one and the user wants it to.
fn framed_tier(view: &LibraryView<'_>, account: &Account) -> Option<Tier> {
    view.ranked()
        .filter(|_| view.frames_ranks())
        .map(|game| account.shown_tier(game))
        .filter(|&tier| tier != Tier::Unranked)
}

/// Shows an account's rank: the emblem with two lines beside it. Takes the width left.
pub(super) fn show_rank(
    ui: &mut Ui<'_>,
    view: &LibraryView<'_>,
    account: &Account,
    size: RankSize,
) {
    let Some(game) = view.ranked() else {
        return;
    };

    match account.standing(game) {
        Standing::Ranked => {
            let rank = *account.stats.main_rank(game);

            show_emblem(ui, emblem(view, rank.tier, rank.division), size, 1.0);
            show_rank_text(ui, game, &rank);
        }
        Standing::LookingUp => show_placeholder(ui, size),
        Standing::Unranked | Standing::NoRiotId | Standing::NoRegion | Standing::NotFound => {
            show_emblem(ui, emblem(view, Tier::Unranked, 0), size, UNRANKED_OPACITY);
            show_unranked_text(ui, level_text(view, account, game));
        }
    }
}

const COMPACT_EMBLEM: f32 = 28.0;
const COMPACT_GAP: f32 = 9.0;

/// The width that fits every rank as [`show_compact_rank`] shows it.
pub(crate) fn compact_rank_width(ui: &Ui<'_>) -> f32 {
    (COMPACT_EMBLEM + COMPACT_GAP + widest_rank_label(ui)).ceil()
}

/// Shows an account's rank in plain words beside a small emblem, for lists that are about something
/// else. Shows nothing for an account whose rank cannot be known.
pub(crate) fn show_compact_rank(ui: &mut Ui<'_>, view: &LibraryView<'_>, account: &Account) {
    const LINE_GAP: f32 = 2.0;
    const UNRANKED_OPACITY: f32 = 0.55;

    let Some(game) = view.ranked() else {
        return;
    };

    let rank = account.stats.main_rank(game);

    let (picture, opacity, label, detail) = match account.standing(game) {
        Standing::Ranked => (
            emblem(view, rank.tier, rank.division),
            1.0,
            Label::new(rank.label(game)),
            rank.detail(game),
        ),
        Standing::Unranked => {
            let emblem = emblem(view, Tier::Unranked, 0);
            let label = Label::new(Tier::Unranked.name()).dim();
            (
                emblem,
                UNRANKED_OPACITY,
                label,
                level_text(view, account, game),
            )
        }
        Standing::LookingUp => {
            show_compact_placeholder(ui);
            return;
        }
        Standing::NoRiotId | Standing::NoRegion | Standing::NotFound => return,
    };

    let size = Vec2::new(COMPACT_EMBLEM, COMPACT_EMBLEM);
    ui.set_spacing(COMPACT_GAP);
    match picture {
        Some(picture) => {
            ui.add(emblem_image(picture, size, opacity));
        }
        None => {
            ui.allocate_space(size);
        }
    }

    if detail.is_empty() {
        ui.add(label);
        return;
    }

    let styles = [TextStyle::Body, TextStyle::Secondary];
    ui.text_block(ui.available_width(), &styles, LINE_GAP, |ui| {
        ui.add(label);
        ui.add(Label::new(detail).style(TextStyle::Secondary).dim());
    });
}

const SMALL_EMBLEM: Vec2 = Vec2::new(16.0, 16.0);
const SMALL_GAP: f32 = 5.0;

/// Shows an account's rank as one line of small text: the emblem, the tier, and how it stands
/// there. Shows nothing for an account whose rank cannot be known.
pub(crate) fn show_small_rank(ui: &mut Ui<'_>, view: &LibraryView<'_>, account: &Account) {
    const UNRANKED_OPACITY: f32 = 0.5;
    const PLACEHOLDER: Vec2 = Vec2::new(70.0, 8.0);

    let Some(game) = view.ranked() else {
        return;
    };

    let rank = account.stats.main_rank(game);

    let (tier, division, opacity) = match account.standing(game) {
        Standing::Ranked => (rank.tier, rank.division, 1.0),
        Standing::Unranked => (Tier::Unranked, 0, UNRANKED_OPACITY),
        Standing::LookingUp => {
            ui.add(Skeleton::new(PLACEHOLDER));
            return;
        }
        Standing::NoRiotId | Standing::NoRegion | Standing::NotFound => return,
    };

    ui.set_spacing(SMALL_GAP);
    if let Some(picture) = emblem(view, tier, division) {
        ui.add(emblem_image(picture, SMALL_EMBLEM, opacity));
    }

    show_rank_words(ui, view, account);
}

/// The width that fits every rank of `game` as [`show_small_rank`] shows it.
pub(super) fn small_rank_width(ui: &Ui<'_>, game: RankedGame) -> f32 {
    SMALL_EMBLEM.x + SMALL_GAP + rank_words_width(ui, game)
}

/// Shows the tier of an account and how it stands there, in one line of small text.
pub(super) fn show_rank_words(ui: &mut Ui<'_>, view: &LibraryView<'_>, account: &Account) {
    let Some(game) = view.ranked() else {
        return;
    };

    let (label, detail) = if account.standing(game) == Standing::Ranked {
        let rank = account.stats.main_rank(game);
        let color = tier_color(rank.tier).unwrap_or(ui.theme().text);

        (
            tier_label(rank.label(game), readable(ui, color)),
            rank.detail(game),
        )
    } else {
        (
            tier_label(Tier::Unranked.name(), ui.theme().text_faint),
            level_text(view, account, game),
        )
    };

    ui.add(rank_words(label, detail));
}

/// The width that fits every rank of `game` as [`show_rank_words`] shows it.
pub(super) fn rank_words_width(ui: &Ui<'_>, game: RankedGame) -> f32 {
    const MOST_POINTS: u16 = 1000;

    let color = ui.theme().text;

    Tier::ALL
        .into_iter()
        .flat_map(|tier| (0..=4).map(move |division| (tier, division)))
        .map(|(tier, division)| {
            let rank = QueueRank {
                tier,
                division,
                lp: MOST_POINTS,
                ..QueueRank::default()
            };

            let label = tier_label(rank.label(game), color);
            rank_words(label, rank.detail(game)).natural_width(ui)
        })
        .fold(0.0, f32::max)
}

fn rank_words(label: Label, detail: String) -> TextLine {
    let detail = Label::new(detail).style(TextStyle::Secondary).dim();
    TextLine::new([label, detail]).gap(SMALL_GAP)
}

/// The compact rank in the shapes of what is being looked up.
fn show_compact_placeholder(ui: &mut Ui<'_>) {
    const TIER: Vec2 = Vec2::new(76.0, 11.0);
    const POINTS: Vec2 = Vec2::new(40.0, 9.0);
    const LINE_GAP: f32 = 2.0;

    ui.set_spacing(COMPACT_GAP);
    ui.add(Skeleton::new(Vec2::new(COMPACT_EMBLEM, COMPACT_EMBLEM)));

    let styles = [TextStyle::Body, TextStyle::Secondary];
    ui.text_block(ui.available_width(), &styles, LINE_GAP, |ui| {
        for (style, shape) in styles.into_iter().zip([TIER, POINTS]) {
            let line = ui.ctx().line_height(style);
            ui.row(line, |ui| ui.add(Skeleton::new(shape)));
        }
    });
}

fn show_emblem(ui: &mut Ui<'_>, picture: Option<Texture>, size: RankSize, opacity: f32) {
    let room = Vec2::new(EMBLEM_BOX, EMBLEM_BOX);

    if let Some(picture) = picture {
        let size = Vec2::new(size.emblem, size.emblem);
        ui.add(emblem_image(picture, size, opacity).room(room));
    } else {
        ui.allocate_space(room);
    }

    ui.add_space(size.text_gap());
}

fn show_rank_text(ui: &mut Ui<'_>, game: RankedGame, rank: &QueueRank) {
    let color = tier_color(rank.tier).unwrap_or(ui.theme().text);
    let points = rank.detail(game);

    show_two_lines(ui, |ui| {
        ui.add(tier_label(rank.label(game), readable(ui, color)));

        if game == RankedGame::Valorant {
            ui.add(Label::new(points).style(TextStyle::Secondary).dim());
            return;
        }

        let line = ui.ctx().line_height(TextStyle::Secondary);
        ui.row(line, |ui| {
            ui.set_spacing(0.0);

            let width = ui.ctx().text_width(TextStyle::Secondary, WIDEST_POINTS);
            let label = Label::new(points).style(TextStyle::Secondary).dim();
            ui.add(label.width(width));

            ui.add_space(POINTS_BAR_GAP);
            let bar = Vec2::new(ui.available_width().min(POINTS_BAR.x), POINTS_BAR.y);
            if bar.x >= POINTS_BAR_MIN_WIDTH {
                ui.add(Meter::new(rank.progress(), bar, color));
            }
        });
    });
}

/// The level of an account, which stands in for a rank. Empty when it is not known or not to be
/// shown.
fn level_text(view: &LibraryView<'_>, account: &Account, game: RankedGame) -> String {
    match view.level_of(account, game) {
        0 => String::new(),
        level => format!("Level {level}"),
    }
}

fn show_unranked_text(ui: &mut Ui<'_>, level: String) {
    let faint = ui.theme().text_faint;

    show_two_lines(ui, |ui| {
        ui.add(tier_label(Tier::Unranked.name(), faint));

        if !level.is_empty() {
            ui.add(Label::new(level).style(TextStyle::Secondary).dim());
        }
    });
}

fn tier_label(text: impl Into<String>, color: Color) -> Label {
    const TRACKING: f32 = 0.8;

    Label::new(text)
        .style(TextStyle::CaptionStrong)
        .small_caps(TRACKING)
        .color(color)
}

/// Two lines in the shapes of what is being looked up.
fn show_placeholder(ui: &mut Ui<'_>, size: RankSize) {
    const TIER: Vec2 = Vec2::new(76.0, 10.0);
    const POINTS: Vec2 = Vec2::new(40.0, 9.0);

    ui.add(Skeleton::new(Vec2::new(EMBLEM_BOX, EMBLEM_BOX)));
    ui.add_space(size.text_gap());

    show_two_lines(ui, |ui| {
        for (style, shape) in [(TextStyle::Caption, TIER), (TextStyle::Secondary, POINTS)] {
            let line = ui.ctx().line_height(style);
            ui.row(line, |ui| ui.add(Skeleton::new(shape)));
        }
    });
}

fn show_two_lines(ui: &mut Ui<'_>, add: impl FnOnce(&mut Ui<'_>)) {
    let styles = [TextStyle::Caption, TextStyle::Secondary];
    ui.text_block(ui.available_width(), &styles, LINE_GAP, add);
}

/// Tier colours are made for dark backgrounds. On a light one they need some of the text's.
fn readable(ui: &Ui<'_>, color: Color) -> Color {
    const DARKENING: f32 = 0.28;

    let theme = ui.theme();
    if theme.is_light() {
        color.mix(theme.text, DARKENING)
    } else {
        color
    }
}

/// Shows the share of games won over the record it comes from. Returns whether there is one.
pub(super) fn show_win_rate(
    ui: &mut Ui<'_>,
    game: RankedGame,
    account: &Account,
    align: Align,
) -> bool {
    /// From here on a win rate is something to be proud of.
    const GOOD: u32 = 55;

    let is_ranked = account.standing(game) == Standing::Ranked;
    let rank = account.stats.main_rank(game);
    let Some(percent) = rank.win_rate().filter(|_| is_ranked) else {
        return false;
    };

    let tone = if percent >= GOOD {
        TextTone::Success
    } else {
        TextTone::Normal
    };

    let width = ui.available_width();
    let styles = [TextStyle::BodyStrong, TextStyle::Caption];

    ui.text_block(width, &styles, LINE_GAP, |ui| {
        let share = Label::new(format!("{percent}%")).style(TextStyle::BodyStrong);
        ui.add(share.tone(tone).width(width).align(align));

        let record = Label::new(rank.record(game)).style(TextStyle::Caption);
        ui.add(record.faint().width(width).align(align));
    });

    true
}
