//! One account as a wide card, for more accounts at once than tall cards have room for.

use pgui::prelude::*;

use super::card::{EDIT_SIZE, show_details, show_edit_button, show_not_found, shown_name};
use super::standing::{self, WINGS_WIDTH};
use super::{AccountAction, LibraryView, game_icon};
use crate::accounts::games::RankedGame;
use crate::accounts::{Account, Standing};

pub(super) const HEIGHT: f32 = 116.0;

/// How much wider than necessary a card may get to fill the page.
pub(super) const MAX_GROWTH: f32 = 1.15;

const PADDING: f32 = 16.0;
const GAP: f32 = 14.0;
const LINE_GAP: f32 = 4.0;

/// Small enough for the largest wings to fit into the height.
const WINGED_PICTURE: f32 = 42.0;
const PLAIN_PICTURE: f32 = 56.0;

const EDIT_GAP: f32 = 8.0;
const LOGIN: f32 = 40.0;

const REGION_HINT: &str = "Pick a region to see the rank";

/// The smallest width at which every rank and most names fit.
pub(super) fn min_width(ui: &Ui<'_>, view: &LibraryView<'_>) -> f32 {
    let buttons = EDIT_GAP + EDIT_SIZE + EDIT_GAP + LOGIN;
    PADDING * 2.0 + picture_width(view) + GAP + text_width(ui, view) + buttons
}

/// The room for the lines of text, which grows along with them.
fn text_width(ui: &Ui<'_>, view: &LibraryView<'_>) -> f32 {
    const NAME: f32 = 160.0;

    let name = NAME * ui.ctx().text_scale();
    let Some(game) = view.ranked() else {
        return name.ceil();
    };

    let rank = if view.frames_ranks() {
        standing::rank_words_width(ui, game)
    } else {
        standing::small_rank_width(ui, game)
    };

    let hint = ui.ctx().text_width(TextStyle::Secondary, REGION_HINT);
    name.max(rank).max(hint).ceil()
}

/// The room for the picture, which is the same on all cards so that their names line up.
fn picture_width(view: &LibraryView<'_>) -> f32 {
    if view.frames_ranks() {
        (WINGED_PICTURE * WINGS_WIDTH).ceil()
    } else {
        PLAIN_PICTURE
    }
}

/// Fills a card. `hover` is how lit it is, from 0 to 1.
pub(super) fn show(
    ui: &mut Ui<'_>,
    view: &LibraryView<'_>,
    account: &Account,
    hover: f32,
) -> Option<AccountAction> {
    let margin = Margin::symmetric(PADDING, 0.0);

    ui.overlay(margin, Layout::left_to_right(), |ui| {
        ui.set_spacing(0.0);

        let login = ui.cut(Side::Right, LOGIN).centered(LOGIN, LOGIN);
        ui.cut(Side::Right, EDIT_GAP);
        let edit = ui.cut(Side::Right, EDIT_SIZE);
        ui.cut(Side::Right, EDIT_GAP);

        show_picture(ui, view, account, hover);
        ui.add_space(GAP);
        let mut action = show_text(ui, view, account);

        let mut edit = ui.child(edit, Layout::left_to_right());
        action = action.or(show_edit_button(&mut edit, hover));
        drop(edit);

        if ui.put(login, login_button()).clicked() {
            action = Some(AccountAction::LogIn);
        }

        action
    })
}

fn login_button() -> IconButton {
    const ICON: f32 = 16.0;

    IconButton::new(Icon::Play)
        .kind(ButtonKind::Soft)
        .size(LOGIN)
        .icon_size(ICON)
        .radius(LOGIN * 0.5)
        .tooltip("Log in")
}

fn show_picture(ui: &mut Ui<'_>, view: &LibraryView<'_>, account: &Account, hover: f32) {
    let place = ui.cut(Side::Left, picture_width(view));

    if view.frames_ranks() {
        let avatar = standing::winged_avatar(view, account, WINGED_PICTURE)
            .with_ornament_room()
            .opened(hover);

        let size = avatar.size();
        ui.put(place.centered(size.x, size.y), avatar);
        return;
    }

    let place = place.centered(PLAIN_PICTURE, PLAIN_PICTURE);

    if view.ranked().is_some() {
        let avatar = standing::avatar(view, Some(account), PLAIN_PICTURE);
        ui.put(place, avatar);
    } else if let Some(icon) = game_icon(view, PLAIN_PICTURE) {
        ui.put(place, icon);
    }
}

/// The name, the rank and when the account was played last.
fn show_text(ui: &mut Ui<'_>, view: &LibraryView<'_>, account: &Account) -> Option<AccountAction> {
    const RANKED: &[TextStyle] = &[
        TextStyle::BodyStrong,
        TextStyle::Secondary,
        TextStyle::Secondary,
    ];

    const UNRANKED: &[TextStyle] = &[TextStyle::BodyStrong, TextStyle::Secondary];

    let game = view.ranked();
    let styles = if game.is_some() { RANKED } else { UNRANKED };

    ui.text_block(ui.available_width(), styles, LINE_GAP, |ui| {
        ui.add(TextLine::new(shown_name(view, account)));
        let action = game.and_then(|game| show_standing(ui, view, account, game));
        show_details(ui, view, account, Align::Start);

        action
    })
    .inner
}

/// The rank in one line, or what is missing to look it up.
fn show_standing(
    ui: &mut Ui<'_>,
    view: &LibraryView<'_>,
    account: &Account,
    game: RankedGame,
) -> Option<AccountAction> {
    let line = ui.ctx().line_height(TextStyle::Secondary);

    ui.row(line, |ui| match account.standing(game) {
        Standing::NoRiotId => ui
            .link("Add Riot ID")
            .clicked()
            .then_some(AccountAction::AddRiotId),

        Standing::NoRegion => {
            let hint = Label::new(REGION_HINT);
            ui.add(hint.style(TextStyle::Secondary).faint());
            None
        }

        Standing::NotFound => {
            show_not_found(ui);
            None
        }

        // The wings, or that there are none, show the tier already.
        Standing::Ranked | Standing::Unranked if view.frames_ranks() => {
            standing::show_rank_words(ui, view, account);
            None
        }

        Standing::Ranked | Standing::Unranked | Standing::LookingUp => {
            standing::show_small_rank(ui, view, account);
            None
        }
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::stats::Tier;

    #[test]
    fn the_wings_of_every_tier_fit() {
        for tier in Tier::ALL {
            let (above, below) = standing::wings_reach(tier);
            let height = (above + below) * WINGED_PICTURE;

            assert!(height <= HEIGHT, "{tier:?} is {height} high");
        }
    }
}
