//! The search, the filters and the buttons above the accounts.

use std::iter;

use pgui::prelude::*;

use super::{LibraryView, standing};
use crate::accounts::stats::Tier;
use crate::accounts::view::{AccountView, regions_in, tiers_in};
use crate::command::{Command, Commands};
use crate::settings::{AccountSort, Arrangement};
use crate::text::short_relative_time;

pub(super) const HEIGHT: f32 = 32.0;

const CONTROL_GAP: f32 = 6.0;
const BUTTON_GAP: f32 = 8.0;

/// The search takes this share of the toolbar, within limits.
const SEARCH_SHARE: f32 = 0.32;
const SEARCH_MIN: f32 = 160.0;
const SEARCH_MAX: f32 = 300.0;
const SEARCH_LENGTH: usize = 64;

/// The room the buttons that change the arrangement need.
const SWITCH_WIDTH: f32 = 96.0;

/// The user's action in the toolbar this frame.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct ToolbarResponse {
    /// The search, a filter or the order changed.
    pub(super) changed: bool,

    pub(super) add_clicked: bool,
}

/// Shows the toolbar. `catches_typing` sends what is typed anywhere to the search.
pub(super) fn show(
    ui: &mut Ui<'_>,
    accounts: &mut AccountView,
    view: &LibraryView<'_>,
    catches_typing: bool,
    commands: &mut Commands,
) -> ToolbarResponse {
    let id = ui.make_id("ranked");
    let ranked = ui.ctx_mut().animate_bool(id, view.ranked().is_some());
    let ideal_search_width = ui.available_width() * SEARCH_SHARE;

    let layout = Layout::right_to_left().with_spacing(BUTTON_GAP);
    let line = ui.available_rect().with_size(ui.available_width(), HEIGHT);

    let least_search_width = search_field(&mut accounts.query)
        .natural_width(ui)
        .max(SEARCH_MIN);

    let refresh_width = (HEIGHT + BUTTON_GAP) * ranked;
    let beside_add = least_search_width + CONTROL_GAP + SWITCH_WIDTH + BUTTON_GAP + refresh_width;

    let mut right = ui.child(line, layout);
    let add_clicked = show_add(&mut right, line.w - beside_add);
    right.partly_shown(ranked, |ui| show_refresh(ui, view, commands));
    let left = right.available_rect();
    drop(right);

    let layout = Layout::left_to_right().with_spacing(CONTROL_GAP);
    let mut controls = ui.child(left, layout);
    let changed = Controls {
        accounts,
        view,
        ranked,
        ideal_search_width,
        least_search_width,
    }
    .show(&mut controls, catches_typing, commands);

    ToolbarResponse {
        changed,
        add_clicked,
    }
}

/// Shows the button that adds an account, as just its icon when `room` is too narrow for the text.
/// Returns whether it was clicked.
fn show_add(ui: &mut Ui<'_>, room: f32) -> bool {
    const TEXT: &str = "Add account";
    const ICON: f32 = 14.0;

    let radius = ui.style().radii.control;
    let button = Button::new(TEXT)
        .icon(Icon::Add)
        .text_style(TextStyle::BodyStrong)
        .radius(radius)
        .height(HEIGHT);

    if button.natural_width(ui) <= room {
        return ui.add(button).clicked();
    }

    let icon = IconButton::new(Icon::Add)
        .kind(ButtonKind::Quiet)
        .size(HEIGHT)
        .icon_size(ICON)
        .radius(radius)
        .tooltip(TEXT);

    ui.add(icon).clicked()
}

/// The search for accounts.
fn search_field(query: &mut String) -> TextEdit<'_> {
    TextEdit::new(query)
        .search()
        .look(visuals::FieldLook::Toolbar)
        .hint("Search accounts")
        .max_length(SEARCH_LENGTH)
        .height(HEIGHT)
}

/// The button that looks all ranks up again.
fn show_refresh(ui: &mut Ui<'_>, view: &LibraryView<'_>, commands: &mut Commands) {
    const ICON: f32 = 14.0;

    let newest = view.ranked().and_then(|game| {
        view.library
            .visible_in(view.game)
            .iter()
            .map(|account| account.stats.fetched_time(game))
            .max()
            .filter(|&when| when != 0)
    });

    let tooltip = match newest {
        _ if view.is_refreshing => "Updating ranks…".to_owned(),
        Some(when) => format!("Updated {}", short_relative_time(when, view.now)),
        None => "Update ranks".to_owned(),
    };

    let mut button = IconButton::new(Icon::Sync)
        .kind(ButtonKind::Quiet)
        .size(HEIGHT)
        .icon_size(ICON)
        .radius(ui.style().radii.control)
        .busy(view.is_refreshing)
        .tooltip(tooltip);

    if view.is_refreshing {
        button = button.tint(ui.style().accent);
    }

    if ui.add(button).clicked() && !view.is_refreshing {
        commands.push(Command::RefreshRanks(view.game));
    }
}

/// The controls on the left side of the toolbar.
struct Controls<'a, 'v> {
    accounts: &'a mut AccountView,
    view: &'a LibraryView<'v>,

    /// The visibility of the rank filter, from 0 to 1.
    ranked: f32,

    ideal_search_width: f32,
    least_search_width: f32,
}

impl Controls<'_, '_> {
    /// Shows them all. Returns whether the search, a filter or the order changed.
    fn show(mut self, ui: &mut Ui<'_>, catches_typing: bool, commands: &mut Commands) -> bool {
        let regions = regions_in(self.view.library, self.view.game);

        let mut tier = self.accounts.tier;
        let mut region = regions
            .iter()
            .find(|&region| self.accounts.region.as_ref() == Some(region))
            .map(String::as_str);

        let mut sort = self.accounts.sort;

        let mut changed = self.show_search_and_filters(
            ui,
            catches_typing,
            &mut tier,
            (&mut region, &regions),
            &mut sort,
        );

        let mut arrangement = self.view.settings.arrangement;
        let switch = IconSwitch::new("arrangement", &mut arrangement)
            .option(Arrangement::Cards, Icon::Grid, Arrangement::Cards.label())
            .option(
                Arrangement::WideCards,
                Icon::Rows,
                Arrangement::WideCards.label(),
            )
            .option(Arrangement::List, Icon::List, Arrangement::List.label());

        if ui.add(switch).changed() {
            commands.push(Command::SetArrangement(arrangement));
        }

        if sort != self.accounts.sort {
            commands.push(Command::SetSort(sort));
            changed = true;
        }

        if tier != self.accounts.tier || region != self.accounts.region.as_deref() {
            self.accounts.tier = tier;
            self.accounts.region = region.map(str::to_owned);
            changed = true;
        }

        changed
    }

    /// Shows the search and as many filters as fit. Returns whether the search changed.
    fn show_search_and_filters<'r>(
        &mut self,
        ui: &mut Ui<'_>,
        catches_typing: bool,
        tier: &mut Option<Tier>,
        (region, regions): (&mut Option<&'r str>, &'r [String]),
        sort: &mut AccountSort,
    ) -> bool {
        let tiers = tiers_in(self.view.library, self.view.game);
        let rank_filter = rank_filter(self.view, tier, &tiers);
        let region_filter = region_filter(region, regions);
        let sort_menu = sort_menu(sort);

        let rank_width = (rank_filter.natural_width(ui) + CONTROL_GAP) * self.ranked;
        let region_width = region_filter.natural_width(ui) + CONTROL_GAP;
        let sort_width = sort_menu.natural_width(ui) + CONTROL_GAP;

        let least = self.least_search_width;
        let width = ui.width_beside(
            self.ideal_search_width.min(SEARCH_MAX).max(least),
            least,
            rank_width + region_width + sort_width + SWITCH_WIDTH,
        );

        let search = search_field(&mut self.accounts.query)
            .catches_typing(catches_typing)
            .width(width)
            .show(ui);

        // The switch stays whatever happens, and a filter that does not fit next to it goes.
        let fits = |ui: &Ui<'_>, width: f32| ui.available_width() >= width + SWITCH_WIDTH;

        if fits(ui, rank_width) {
            ui.partly_shown(self.ranked, |ui| ui.add(rank_filter));
        }

        if fits(ui, region_width) {
            ui.add(region_filter);
        }

        if fits(ui, sort_width) {
            ui.add(sort_menu);
        }

        search.response.changed()
    }
}

fn rank_filter<'a>(
    view: &'a LibraryView<'_>,
    tier: &'a mut Option<Tier>,
    tiers: &[Tier],
) -> Dropdown<'a, Option<Tier>> {
    const LIST_WIDTH: f32 = 180.0;
    const EMBLEM: f32 = 22.0;

    /// The division whose emblem stands for the whole tier.
    const SHOWN_DIVISION: u8 = 1;

    let options = tiers.iter().map(|&tier| (Some(tier), tier.name()));
    let value = tier.map_or("All", Tier::name);

    Dropdown::new("rank", tier, iter::once((None, "All ranks")).chain(options))
        .name("Rank")
        .value_text(value)
        .highlight_unless(None)
        .list_width(LIST_WIDTH)
        .height(HEIGHT)
        .pictures(Vec2::new(EMBLEM, EMBLEM), |tier| {
            tier.and_then(|tier| standing::emblem(view, tier, SHOWN_DIVISION))
        })
}

fn region_filter<'a, 'r>(
    region: &'a mut Option<&'r str>,
    regions: &'r [String],
) -> Dropdown<'a, Option<&'r str>> {
    let options = regions
        .iter()
        .map(|code| (Some(code.as_str()), code.as_str()));

    let value = region.unwrap_or("All");

    Dropdown::new(
        "region",
        region,
        iter::once((None, "All regions")).chain(options),
    )
    .name("Region")
    .value_text(value)
    .highlight_unless(None)
    .height(HEIGHT)
}

fn sort_menu(sort: &mut AccountSort) -> Dropdown<'_, AccountSort> {
    let options = AccountSort::ALL.iter().map(|&sort| (sort, sort.label()));

    Dropdown::new("sort", sort, options)
        .name("Sort")
        .height(HEIGHT)
}
