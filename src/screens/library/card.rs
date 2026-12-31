//! One account as a card.

use pgui::prelude::*;

use super::standing::{self, EMBLEM_GAP, LINE_GAP, RankSize};
use super::{AccountAction, LibraryView, game_icon};
use crate::accounts::decay::Decay;
use crate::accounts::games::RankedGame;
use crate::accounts::{Account, Standing};
use crate::screens::account_name::name_parts;
use crate::text::relative_time;

const MIN_WIDTH: f32 = 210.0;
const PADDING: f32 = 12.0;

const NAME_GAP: f32 = 3.0;
const RANK_GAP: f32 = 14.0;
const RANK_PADDING: f32 = 10.0;
const RANK_HEIGHT: f32 = 40.0;
const RANK: RankSize = RankSize { emblem: 50.0 };

const LOGIN_GAP: f32 = 12.0;
const LOGIN_HEIGHT: f32 = 32.0;

/// The size of the button with the pencil, whichever way the accounts are shown.
pub(super) const EDIT_SIZE: f32 = 26.0;

/// The upper part of a card, where the profile picture is.
#[derive(Debug, Clone, Copy)]
struct Stage {
    height: f32,
    picture: f32,
    picture_top: f32,
}

/// Tall enough for the largest wings, so the names of all cards line up.
const WINGED_STAGE: Stage = Stage {
    height: 160.0,
    picture: 56.0,
    picture_top: 77.0,
};

const PLAIN_STAGE: Stage = Stage {
    height: 110.0,
    picture: 62.0,
    picture_top: 26.0,
};

fn stage(view: &LibraryView<'_>) -> Stage {
    if view.frames_ranks() {
        WINGED_STAGE
    } else {
        PLAIN_STAGE
    }
}

/// The smallest width at which a rank fits next to its win rate.
pub(super) fn min_width(ui: &Ui<'_>, view: &LibraryView<'_>) -> f32 {
    if view.ranked().is_none() {
        return MIN_WIDTH;
    }

    let win_rate = if view.shows_win_rate() {
        EMBLEM_GAP + standing::win_rate_width(ui)
    } else {
        0.0
    };

    (PADDING * 2.0 + RANK.width(ui) + win_rate).max(MIN_WIDTH)
}

pub(super) fn height(ui: &Ui<'_>, view: &LibraryView<'_>) -> f32 {
    let name = ui.ctx().line_height(TextStyle::Body);
    let details = ui.ctx().line_height(TextStyle::Secondary);

    let rank = if view.ranked().is_some() {
        RANK_GAP + RANK_PADDING + RANK_HEIGHT
    } else {
        0.0
    };

    let text = name + NAME_GAP + details;
    (stage(view).height + text + rank + LOGIN_GAP + LOGIN_HEIGHT + PADDING).ceil()
}

/// Fills a card. `hover` is how lit it is, from 0 to 1.
pub(super) fn show(
    ui: &mut Ui<'_>,
    view: &LibraryView<'_>,
    account: &Account,
    hover: f32,
) -> Option<AccountAction> {
    let mut action = show_corners(ui, account, hover);

    let margin = Margin::symmetric(PADDING, 0.0);
    let layout = Layout::top_down()
        .with_cross_justify(true)
        .with_spacing(0.0);

    ui.overlay(margin, layout, |ui| {
        show_picture(ui, view, account, hover);
        show_name(ui, view, account);
        ui.add_space(NAME_GAP);
        show_details(ui, view, account, Align::Center);

        if let Some(game) = view.ranked() {
            ui.add_space(RANK_GAP);
            ui.add(Separator::default().spacing(1.0));
            ui.add_space(RANK_PADDING - 1.0);

            let row = ui.row(RANK_HEIGHT, |ui| {
                ui.set_spacing(0.0);
                show_standing(ui, view, account, game)
            });

            action = action.or(row.inner);
        }

        ui.add_space(LOGIN_GAP);
        let login = Button::new("Log in")
            .kind(ButtonKind::Soft)
            .leading(Leading::Play)
            .height(LOGIN_HEIGHT);

        if ui.add(login.fill_width()).clicked() {
            action = Some(AccountAction::LogIn);
        }
    });

    action
}

/// The region in one corner and the edit button in the other.
fn show_corners(ui: &mut Ui<'_>, account: &Account, hover: f32) -> Option<AccountAction> {
    const TRACKING: f32 = 0.7;
    const MARGIN: Margin = Margin {
        left: 10.0,
        right: 6.0,
        top: 8.0,
        bottom: 0.0,
    };

    ui.overlay(MARGIN, Layout::top_down(), |ui| {
        ui.row(EDIT_SIZE, |ui| {
            let region = Label::new(account.region.as_str())
                .style(TextStyle::CaptionStrong)
                .small_caps(TRACKING);

            ui.add(region.faint());

            ui.with_layout(Layout::right_to_left(), |ui| show_edit_button(ui, hover))
                .inner
        })
        .inner
    })
}

/// The pencil that shows while the pointer is over the account.
pub(super) fn show_edit_button(ui: &mut Ui<'_>, shown: f32) -> Option<AccountAction> {
    const ICON: f32 = 14.0;

    let button = IconButton::new(Icon::Edit)
        .size(EDIT_SIZE)
        .icon_size(ICON)
        .radius(ui.style().radii.control)
        .tint(ui.theme().text_faint)
        .tooltip("Edit");

    ui.scope(|ui| {
        ui.multiply_opacity(shown);
        ui.add(button).clicked().then_some(AccountAction::Edit)
    })
    .inner
}

fn show_picture(ui: &mut Ui<'_>, view: &LibraryView<'_>, account: &Account, hover: f32) {
    let stage = stage(view);
    let size = Vec2::new(ui.available_width(), stage.height);
    let layout = Layout::top_down().with_cross_align(Align::Center);

    ui.allocate_ui(size, layout, |ui| {
        ui.add_space(stage.picture_top);

        if view.ranked().is_some() {
            ui.add(standing::winged_avatar(view, account, stage.picture).opened(hover));
        } else if let Some(icon) = game_icon(view, stage.picture) {
            ui.add(icon);
        }
    });
}

fn show_name(ui: &mut Ui<'_>, view: &LibraryView<'_>, account: &Account) {
    ui.add(TextLine::new(shown_name(view, account)).align(Align::Center));
}

/// The name that the account goes by in the game, or else its username.
pub(super) fn shown_name(view: &LibraryView<'_>, account: &Account) -> Vec<Label> {
    let (name, tag) = if view.ranked().is_some() {
        account.display_name()
    } else {
        (account.username.as_str(), None)
    };

    let name = Label::new(name).style(TextStyle::BodyStrong);
    name_parts(name, tag, TextStyle::Body)
}

/// Shows the note of an account and when it was played last, or that its rank is about to decay.
pub(super) fn show_details(
    ui: &mut Ui<'_>,
    view: &LibraryView<'_>,
    account: &Account,
    align: Align,
) {
    let secondary = |text: String| Label::new(text).style(TextStyle::Secondary);

    let note = if account.note.is_empty() {
        String::new()
    } else {
        format!("{} · ", account.note)
    };

    let note = secondary(note).dim();
    let played = account
        .last_played_in(view.game)
        .map(|when| relative_time(when, view.now));

    let Some(decay) = view.decay_of(account) else {
        let played = played.unwrap_or_else(|| "Never played here".to_owned());
        ui.add(TextLine::new([note, secondary(played).dim()]).align(align));
        return;
    };

    let warning = secondary(decay.label()).color(ui.theme().caution());
    let line = ui.add(TextLine::new([note, warning]).align(align));

    let mut hint = decay_hint(view, account, decay);
    if let Some(played) = played {
        hint = format!("Last played {played}. {hint}");
    }

    line.on_hover_text(ui, &hint);
}

/// What puts the decay of an account's rank off, or what it costs.
pub(super) fn decay_hint(view: &LibraryView<'_>, account: &Account, decay: Decay) -> String {
    view.ranked()
        .map_or_default(|game| decay.hint(game, account.stats.main_rank(game).tier))
}

/// The rank, or what is missing to look it up.
fn show_standing(
    ui: &mut Ui<'_>,
    view: &LibraryView<'_>,
    account: &Account,
    game: RankedGame,
) -> Option<AccountAction> {
    match account.standing(game) {
        Standing::NoRiotId => {
            return show_missing(ui, |ui| {
                ui.add(Label::new("No Riot ID").dim());
                ui.link("Add Riot ID")
                    .clicked()
                    .then_some(AccountAction::AddRiotId)
            });
        }

        Standing::NoRegion => show_missing(ui, |ui| {
            let hint = Label::new("Pick a region to look it up");

            ui.add(Label::new("Rank unknown").dim());
            ui.add(hint.style(TextStyle::Secondary).faint());
        }),

        Standing::NotFound => show_missing(ui, show_not_found),

        Standing::Ranked if view.shows_win_rate() => {
            let win_rate = ui.cut(Side::Right, standing::win_rate_width(ui));
            ui.cut(Side::Right, EMBLEM_GAP);

            let mut side = ui.child(win_rate, Layout::left_to_right());
            standing::show_win_rate(&mut side, game, account, Align::End);
            drop(side);

            standing::show_rank(ui, view, account, RANK);
        }

        Standing::Ranked | Standing::Unranked | Standing::LookingUp => {
            standing::show_rank(ui, view, account, RANK);
        }
    }

    None
}

/// Shows what is missing in the middle of the space for the rank.
fn show_missing<R>(ui: &mut Ui<'_>, add: impl FnOnce(&mut Ui<'_>) -> R) -> R {
    let layout = Layout::top_down()
        .with_cross_align(Align::Center)
        .with_spacing(LINE_GAP);

    ui.centered_block("missing", 0.0, layout, add)
}

/// Says that the Riot ID of an account does not exist.
pub(super) fn show_not_found(ui: &mut Ui<'_>) {
    let caution = ui.theme().caution();
    let notice = Notice::alert("Riot ID not found").style(TextStyle::Secondary);

    ui.add(notice.color(caution));
}
