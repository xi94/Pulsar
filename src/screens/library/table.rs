//! The accounts as a table.

use pgui::prelude::*;

use super::card::{EDIT_SIZE, decay_hint, show_edit_button, show_not_found, shown_name};
use super::standing::{self, EMBLEM_BOX, LINE_GAP, RankSize};
use super::{AccountAction, LibraryView, game_icon};
use crate::accounts::decay::Decay;
use crate::accounts::games::RankedGame;
use crate::accounts::view::AccountSort;
use crate::accounts::{Account, Standing};
use crate::text::{longest_relative_times, relative_time};

pub(super) const ROW_HEIGHT: f32 = 66.0;

const PICTURE_COLUMN: f32 = 46.0;
const PICTURE: f32 = 40.0;
const RANK: RankSize = RankSize { emblem: 46.0 };

const LOGIN_GAP: f32 = 4.0;
const LOGIN_HEIGHT: f32 = 32.0;

/// The columns for `view`'s game, in the order [`show_row`] fills them.
pub(super) fn columns(ui: &Ui<'_>, view: &LibraryView<'_>) -> Vec<Column<AccountSort>> {
    const MIN_NAME: f32 = 140.0;
    const ROOMY_NAME: f32 = 240.0;

    let mut columns = vec![
        Column::fixed(PICTURE_COLUMN),
        Column::fill(MIN_NAME, ROOMY_NAME)
            .heading("Account")
            .sorts_by(AccountSort::Name),
    ];

    if view.ranked().is_some() {
        let rank = Column::fixed(RANK.width(ui))
            .heading("Rank")
            .heading_over(EMBLEM_BOX)
            .sorts_by(AccountSort::Rank);

        columns.push(rank.optional());
    }

    if view.shows_win_rate() {
        let heading = if view.ranked() == Some(RankedGame::Tactics) {
            "Top 4"
        } else {
            "Win rate"
        };

        let win_rate = Column::fixed(standing::win_rate_width(ui))
            .heading(heading)
            .sorts_by(AccountSort::WinRate);

        columns.push(win_rate.optional());
    }

    let region = Column::fixed(region_width(ui)).heading("Region");
    columns.push(region.optional());

    let played = Column::fixed(played_width(ui))
        .heading("Last played")
        .sorts_by(AccountSort::LastPlayed);

    columns.push(played.optional());

    columns.push(Column::fixed(EDIT_SIZE));
    columns.push(Column::fixed(login_button().natural_width(ui)).gap(LOGIN_GAP));
    columns
}

fn region_width(ui: &Ui<'_>) -> f32 {
    ["REGION", "EUNE"]
        .into_iter()
        .map(|text| ui.ctx().text_width(TextStyle::Caption, text))
        .fold(0.0, f32::max)
}

fn played_width(ui: &Ui<'_>) -> f32 {
    longest_relative_times()
        .into_iter()
        .chain(Decay::labels())
        .map(|text| ui.ctx().text_width(TextStyle::Secondary, &text))
        .fold(
            ui.ctx().text_width(TextStyle::Caption, "LAST PLAYED"),
            f32::max,
        )
}

fn login_button() -> Button {
    Button::new("Log in")
        .kind(ButtonKind::Soft)
        .leading(Leading::Play)
        .height(LOGIN_HEIGHT)
}

/// Fills a row. `hover` is how lit it is, from 0 to 1.
pub(super) fn show_row(
    row: &mut TableRow<'_, '_>,
    view: &LibraryView<'_>,
    account: &Account,
    hover: f32,
) -> Option<AccountAction> {
    row.cell(|ui| show_picture(ui, view, account));
    let mut action = row.cell(|ui| show_name(ui, view, account)).flatten();

    if let Some(game) = view.ranked() {
        let has_rank = matches!(
            account.standing(game),
            Standing::Ranked | Standing::Unranked | Standing::LookingUp
        );

        row.cell(|ui| {
            if has_rank {
                standing::show_rank(ui, view, account, RANK);
            }
        });

        if view.shows_win_rate() {
            row.cell(|ui| {
                if !standing::show_win_rate(ui, game, account, Align::Start) {
                    ui.add(Label::new("-").style(TextStyle::Secondary).faint());
                }
            });
        }
    }

    row.cell(|ui| show_region(ui, account));
    row.cell(|ui| show_last_played(ui, view, account));

    let edit = row.cell(|ui| show_edit_button(ui, hover)).flatten();
    action = action.or(edit);

    let login = row.cell(|ui| ui.add(login_button()).clicked());
    if login == Some(true) {
        action = Some(AccountAction::LogIn);
    }

    action
}

fn show_picture(ui: &mut Ui<'_>, view: &LibraryView<'_>, account: &Account) {
    ui.add_space((PICTURE_COLUMN - PICTURE) * 0.5);

    if view.ranked().is_some() {
        ui.add(standing::ringed_avatar(view, account, PICTURE));
    } else if let Some(icon) = game_icon(view, PICTURE) {
        ui.add(icon);
    }
}

/// The name over what tells the account apart: its username and note.
fn show_name(ui: &mut Ui<'_>, view: &LibraryView<'_>, account: &Account) -> Option<AccountAction> {
    let name = TextLine::new(shown_name(view, account));
    let has_second_line = view.ranked().is_some() || !account.note.is_empty();
    if !has_second_line {
        ui.add(name);
        return None;
    }

    let width = ui.available_width();
    let styles = [TextStyle::Body, TextStyle::Secondary];

    ui.text_block(width, &styles, LINE_GAP, |ui| {
        ui.add(name);
        show_second_line(ui, view, account)
    })
    .inner
}

fn show_second_line(
    ui: &mut Ui<'_>,
    view: &LibraryView<'_>,
    account: &Account,
) -> Option<AccountAction> {
    let secondary = |text: String| Label::new(text).style(TextStyle::Secondary);

    let Some(game) = view.ranked() else {
        ui.add(secondary(account.note.clone()).dim());
        return None;
    };

    if account.standing(game) == Standing::NotFound {
        show_not_found(ui);
        return None;
    }

    let note = if account.note.is_empty() {
        String::new()
    } else {
        format!(" · {}", account.note)
    };

    if !account.riot_id.is_empty() {
        ui.add(TextLine::new([
            secondary(account.username.clone()).dim(),
            secondary(note).faint(),
        ]));

        return None;
    }

    let line = ui.ctx().line_height(TextStyle::Secondary);
    ui.row(line, |ui| {
        ui.set_spacing(0.0);
        let link = ui.link("Add Riot ID");
        ui.add(secondary(note).faint());

        link.clicked().then_some(AccountAction::AddRiotId)
    })
    .inner
}

fn show_region(ui: &mut Ui<'_>, account: &Account) {
    const TRACKING: f32 = 0.7;

    let region = Label::new(account.region.as_str())
        .style(TextStyle::CaptionStrong)
        .small_caps(TRACKING);

    ui.add(region.faint());
}

fn show_last_played(ui: &mut Ui<'_>, view: &LibraryView<'_>, account: &Account) {
    let label = match account.last_played_in(view.game) {
        Some(when) => Label::new(relative_time(when, view.now)).dim(),
        None => Label::new("Never").faint(),
    };

    let label = label.style(TextStyle::Secondary);
    let Some(decay) = view.decay_of(account) else {
        ui.add(label);
        return;
    };

    let styles = [TextStyle::Secondary, TextStyle::Secondary];
    ui.text_block(ui.available_width(), &styles, LINE_GAP, |ui| {
        ui.add(label);

        let warning = Label::new(decay.label())
            .style(TextStyle::Secondary)
            .color(ui.theme().caution());

        let hint = decay_hint(view, account, decay);
        ui.add(warning).on_hover_text(ui, &hint);
    });
}
