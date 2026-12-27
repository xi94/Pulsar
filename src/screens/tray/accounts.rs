//! The accounts of a game in the tray menu, under the game's art.

use pgui::prelude::*;

use crate::accounts::{Account, AccountId, Standing};
use crate::screens::library::{
    AccountAction, LibraryView, show_account_menu, show_small_rank, tier_ringed_avatar,
};

const HERO_HEIGHT: f32 = 92.0;

/// The least height of a row. Large text makes the rows higher.
const ROW_HEIGHT: f32 = 52.0;

const MOST_ROWS: usize = 5;

const LIST_MARGIN: Margin = Margin {
    left: 6.0,
    right: 6.0,
    top: 2.0,
    bottom: 6.0,
};

/// The user's action on the page, and its preferred height.
#[derive(Debug, Default)]
pub(super) struct AccountsPage {
    pub(super) height: f32,
    pub(super) hovered: Option<AccountId>,
    pub(super) action: Option<(AccountId, AccountAction)>,
    pub(super) reordered: Option<Vec<AccountId>>,
    pub(super) wants_to_add: bool,
}

/// Shows the accounts of the view's game with `lit` lit up, and scrolls to that one if it `reveals`
/// it.
pub(super) fn show_accounts(
    ui: &mut Ui<'_>,
    view: &LibraryView<'_>,
    lit: Option<AccountId>,
    reveals: bool,
) -> AccountsPage {
    // The lines between the rows go from the names to the regions.
    const RULE_LEFT: f32 = SLOT_INSET + SLOT + TEXT_GAP;
    const RULE_RIGHT: f32 = 10.0;

    let mut page = AccountsPage {
        wants_to_add: show_hero(ui, view),
        ..AccountsPage::default()
    };

    let accounts = view.accounts.visible_in(view.game);
    if accounts.is_empty() {
        page.height = HERO_HEIGHT + show_empty_note(ui);
        return page;
    }

    let ids: Vec<AccountId> = accounts.iter().map(|account| account.id).collect();
    let rows = ids.len().min(MOST_ROWS) as f32;
    let row_height = row_height(ui);
    page.height = HERO_HEIGHT + rows * row_height + LIST_MARGIN.vertical();

    let mut list = TileList::rows(("tray accounts", view.game), row_height)
        .margin(LIST_MARGIN)
        .ruled(RULE_LEFT, RULE_RIGHT)
        .highlight(lit)
        .without_entrance()
        .reorderable(true);

    if let Some(lit) = lit.filter(|_| reveals) {
        list = list.reveal(lit);
    }

    let mut action = None;
    let shown = list.show(ui, &ids, |ui, tile| {
        let Some(account) = view.accounts.get(tile.key) else {
            return;
        };

        show_row(ui, view, account);
        if let Some(chosen) = show_account_menu(ui, view, account, tile) {
            action = Some((tile.key, chosen));
        }
    });

    let login = shown.clicked.map(|account| (account, AccountAction::LogIn));
    page.action = action.or(login);
    page.hovered = shown.hovered;
    page.reordered = shown.reordered;
    page
}

/// Shows the game's art with its name. Returns whether the button to add an account was clicked.
fn show_hero(ui: &mut Ui<'_>, view: &LibraryView<'_>) -> bool {
    const PANEL_CORNER: CornerRadii = CornerRadii::new(0.0, 6.0, 0.0, 0.0);

    const LEFT: f32 = 14.0;
    const RIGHT: f32 = 12.0;
    const BOTTOM: f32 = 8.0;

    const TITLE_GAP: f32 = 12.0;
    const BUTTON_HEIGHT: f32 = 26.0;
    const BUTTON_RADIUS: f32 = 4.0;

    let banner = Banner::new(view.banner())
        .focus(view.banner_focus())
        .corners(PANEL_CORNER);

    banner.show(ui, HERO_HEIGHT, |ui| {
        ui.cut(Side::Left, LEFT);
        ui.cut(Side::Right, RIGHT);
        ui.cut(Side::Bottom, BOTTOM);

        let line = ui.cut(Side::Bottom, BUTTON_HEIGHT);
        let mut line = ui.child(line, Layout::right_to_left().with_spacing(TITLE_GAP));

        let add = Button::tool(Icon::Add, "Add")
            .text_style(TextStyle::SecondaryStrong)
            .height(BUTTON_HEIGHT)
            .radius(BUTTON_RADIUS);

        let is_clicked = line.add(add).clicked();

        let title = Label::new(view.game.title())
            .style(TextStyle::TitleStrong)
            .or_smaller(TextStyle::BodyStrong)
            .over_picture();

        line.add(title.width(line.available_width()));
        is_clicked
    })
}

fn row_height(ui: &Ui<'_>) -> f32 {
    const PADDING_Y: f32 = 5.0;

    let ctx = ui.ctx();
    let lines =
        ctx.line_height(TextStyle::BodyStrong) + LINE_GAP + ctx.line_height(TextStyle::Secondary);

    ctx.snap((lines + PADDING_Y * 2.0).max(ROW_HEIGHT))
}

/// Says that the game has no accounts. Returns the room it takes.
fn show_empty_note(ui: &mut Ui<'_>) -> f32 {
    const LINE: f32 = 28.0;

    let line = ui.ctx().line_height(TextStyle::Body).max(LINE);
    let height = line + LIST_MARGIN.vertical();
    let size = Vec2::new(ui.available_width(), height);

    ui.allocate_ui(size, Layout::left_to_right(), |ui| {
        let note = Label::new("No accounts yet").faint();
        ui.add(note.width(size.x).align(Align::Center));
    });

    height
}

/// The room that the profile pictures share, so that names line up.
const SLOT: f32 = 36.0;
const SLOT_INSET: f32 = 8.0;
const TEXT_GAP: f32 = 10.0;

/// The space between the name of an account and its rank.
const LINE_GAP: f32 = 1.0;

fn show_row(ui: &mut Ui<'_>, view: &LibraryView<'_>, account: &Account) {
    const PICTURE: f32 = 30.0;
    const REGION_INSET: f32 = 12.0;
    const REGION_ROOM: f32 = 34.0;
    const REGION_GAP: f32 = 8.0;
    const REGION_TRACKING: f32 = 1.05;

    /// The start of the names in games without profile pictures.
    const TEXT_INSET: f32 = 14.0;

    let margin = Margin {
        left: if view.game.ranked().is_some() {
            SLOT_INSET
        } else {
            TEXT_INSET
        },
        right: REGION_INSET,
        top: 0.0,
        bottom: 0.0,
    };

    Frame::none().margin(margin).show(ui, |ui| {
        ui.row(row_height(ui), |ui| {
            ui.set_spacing(0.0);

            if view.game.ranked().is_some() {
                ui.add_space((SLOT - PICTURE) * 0.5);
                ui.add(tier_ringed_avatar(view, account, PICTURE));
                ui.add_space((SLOT - PICTURE) * 0.5 + TEXT_GAP);
            }

            if !account.region.is_empty() {
                let region = Label::new(account.region.as_str())
                    .style(TextStyle::CaptionStrong)
                    .small_caps(REGION_TRACKING)
                    .faint()
                    .align(Align::End);

                let room = region.natural_width(ui.ctx()).ceil().max(REGION_ROOM);
                let place = ui.cut(Side::Right, room);

                ui.cut(Side::Right, REGION_GAP);
                ui.child(place, Layout::left_to_right())
                    .add(region.width(room));
            }

            show_name_and_rank(ui, view, account);
        });
    });
}

fn show_name_and_rank(ui: &mut Ui<'_>, view: &LibraryView<'_>, account: &Account) {
    const NOTE_GAP: f32 = 6.0;

    let (name, _) = account.display_name();
    let name = Label::new(name).style(TextStyle::BodyStrong);
    let note = Label::new(account.note.as_str())
        .style(TextStyle::Secondary)
        .faint();

    let name = TextLine::new([name, note]).gap(NOTE_GAP);

    let has_rank = view.game.ranked().is_some_and(|game| {
        matches!(
            account.standing(game),
            Standing::Ranked | Standing::Unranked | Standing::LookingUp
        )
    });

    if !has_rank {
        ui.add(name);
        return;
    }

    let styles = [TextStyle::BodyStrong, TextStyle::Secondary];
    ui.text_block(ui.available_width(), &styles, LINE_GAP, |ui| {
        ui.add(name);

        let line = ui.ctx().line_height(TextStyle::Secondary);
        ui.row(line, |ui| show_small_rank(ui, view, account));
    });
}
