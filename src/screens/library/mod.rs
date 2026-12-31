//! The accounts of the chosen game, on top of the game's art.

mod card;
mod form;
mod sample;
mod standing;
mod table;
mod toolbar;
mod wide_card;

use std::collections::HashSet;

use pgui::containers::TileListResponse;
use pgui::prelude::*;

use self::form::FormDialog;
pub(crate) use self::sample::{SampleAccounts, show_border_sample, show_emblem_sample};
pub(crate) use self::standing::{
    avatar, compact_rank_width, plain_avatar, show_compact_rank, show_small_rank,
    small_winged_avatar, tier_ringed_avatar,
};
use crate::accounts::decay::Decay;
use crate::accounts::games::{Game, GameSet, RankedGame};
use crate::accounts::view::{self, AccountSort, AccountView, regions_in, tiers_in};
use crate::accounts::{Account, AccountId, Accounts};
use crate::art::{Art, Picture};
use crate::command::{Command, Commands, ProfileSite};
use crate::screens::account_form::Field;
use crate::settings::{Arrangement, BannerPosition, RankBorder, Settings};
use crate::style;

const PADDING_X: f32 = 36.0;
const BOTTOM: f32 = 28.0;
const TITLE_TOP: f32 = 22.0;
const TITLE_MIN_HEIGHT: f32 = 32.0;
const TOOLBAR_GAP: f32 = 18.0;
const BODY_GAP: f32 = 18.0;

/// The contents of the page.
#[derive(Clone, Copy)]
pub(crate) struct LibraryView<'a> {
    pub(crate) accounts: &'a Accounts,
    pub(crate) settings: &'a Settings,
    pub(crate) art: &'a Art,
    pub(crate) game: Game,

    /// The games with a banner of the user's own.
    pub(crate) custom_banners: GameSet,

    /// Whether ranks are being looked up right now.
    pub(crate) is_refreshing: bool,

    /// The time in Unix seconds.
    pub(crate) now: i64,
}

impl LibraryView<'_> {
    fn ranked(&self) -> Option<RankedGame> {
        self.game.ranked()
    }

    /// Whether ranks come with a record of games won and lost. Valorant shares none.
    fn shows_win_rate(&self) -> bool {
        self.ranked()
            .is_some_and(|game| game != RankedGame::Valorant)
    }

    /// The account's level in a game, or 0 when it is not known or not to be shown.
    fn level_of(&self, account: &Account, game: RankedGame) -> u32 {
        if self.settings.show_levels {
            account.stats.level_in(game)
        } else {
            0
        }
    }

    /// How the account's rank decays, if that is worth a warning and the user wants to hear it.
    fn decay_of(&self, account: &Account) -> Option<Decay> {
        if !self.settings.look_up_ranks || !self.settings.warn_about_decay {
            return None;
        }

        account.decay(self.ranked()?, self.now)
    }

    /// Whether profile pictures are framed by their rank. There are no frames for Valorant's.
    fn frames_ranks(&self) -> bool {
        self.shows_win_rate() && self.settings.rank_border == RankBorder::Wings
    }

    pub(crate) fn has_custom_banner(&self) -> bool {
        self.custom_banners.contains(self.game)
    }

    pub(crate) fn banner(&self) -> Option<Texture> {
        let picture = if self.has_custom_banner() {
            Picture::CustomBanner(self.game)
        } else {
            Picture::Banner(self.game)
        };

        self.art.get(&picture)
    }

    /// The part of the banner to show, from 0 for its left and top to 1 for its right and bottom.
    pub(crate) fn banner_focus(&self) -> Vec2 {
        const MIDDLE: f32 = 0.5;

        match self.settings.banner_position(self.game) {
            Some(position) => Vec2::new(position.across, position.down),
            None if self.has_custom_banner() => Vec2::new(MIDDLE, MIDDLE),
            None => Vec2::new(MIDDLE, self.game.banner_focus()),
        }
    }

    pub(crate) fn banner_look(&self) -> ArtLook {
        style::banner(self.settings.banner_look(self.game), self.settings)
    }

    /// The part of the window that the banner covers.
    pub(crate) fn banner_area(&self, window: Rect) -> Rect {
        let height = window.h * self.settings.banner_look(self.game).height;
        window.with_size(window.w, height)
    }

    fn is_banner_moved(&self) -> bool {
        self.settings.banner_position(self.game).is_some()
    }
}

/// An action on an account from its card, its row or its menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AccountAction {
    LogIn,
    Edit,
    AddRiotId,
    CopyUsername,
    CopyPassword,
    OpenProfile(ProfileSite),
    Delete,
    DeletePicked,
}

impl AccountAction {
    /// The command that carries it out. Nothing for actions that the page takes care of itself.
    pub(crate) fn command(self, account: AccountId, game: Game) -> Option<Command> {
        match self {
            Self::Edit | Self::AddRiotId | Self::DeletePicked => None,

            Self::LogIn => Some(Command::LogIn { account, game }),
            Self::CopyUsername => Some(Command::CopyUsername(account)),
            Self::CopyPassword => Some(Command::CopyPassword(account)),
            Self::OpenProfile(site) => Some(Command::OpenProfile {
                account,
                game,
                site,
            }),
            Self::Delete => Some(Command::DeleteAccounts(vec![account])),
        }
    }
}

/// The page, with everything about it that is not saved.
#[derive(Debug, Default)]
pub(crate) struct LibraryScreen {
    filters: AccountView,
    picked: HashSet<AccountId>,
    form: FormDialog,

    /// The contents of the list. Another game or arrangement starts it over.
    shown: Option<(Game, Arrangement)>,

    /// Counts how often the list started over.
    visit: u32,

    /// The part of the banner to show while the user is moving it.
    moving_banner: Option<Vec2>,

    /// An account to scroll to and light up, once.
    pointed_out: Option<AccountId>,

    /// Whether the list goes back to its top in the next frame.
    rewinds: bool,
    is_dragging: bool,
}

/// The result of showing the accounts, as cards or in a table.
struct ShownAccounts {
    list: TileListResponse<AccountId>,

    /// The action the user chose, with its account.
    action: Option<(AccountId, AccountAction)>,
}

/// The distance from the top of the page to the toolbar.
pub(crate) fn toolbar_top(ui: &Ui<'_>) -> f32 {
    TITLE_TOP + title_height(ui) + TOOLBAR_GAP
}

fn title_height(ui: &Ui<'_>) -> f32 {
    ui.ctx()
        .line_height(TextStyle::Display)
        .max(TITLE_MIN_HEIGHT)
}

fn page_title(game: Game) -> Label {
    Label::new(game.title())
        .style(TextStyle::Display)
        .or_smaller(TextStyle::TitleStrong)
}

/// The icon of `view`'s game, for games without profile pictures.
fn game_icon(view: &LibraryView<'_>, size: f32) -> Option<Image> {
    const RADIUS: f32 = 6.0;

    let icon = view.art.get(&Picture::GameIcon(view.game))?;
    Some(Image::new(icon, Vec2::new(size, size)).radius(RADIUS))
}

/// The settings for a banner that shows the part at `focus`.
pub(crate) fn banner_position(focus: Vec2) -> BannerPosition {
    BannerPosition {
        across: focus.x,
        down: focus.y,
    }
}

impl LibraryScreen {
    /// Whether the page itself has the keyboard, rather than something open on top of it.
    pub(crate) fn is_free(&self) -> bool {
        !self.form.is_open() && self.moving_banner.is_none() && !self.is_dragging
    }

    /// Opens the form of an account, whichever game it belongs to.
    pub(crate) fn edit_account(&mut self, accounts: &Accounts, id: AccountId) {
        self.edit(accounts, id, None);
    }

    /// Takes an account's form off the screen after it was saved, and shows where the account is.
    pub(crate) fn finish_form(&mut self, account: AccountId, accounts: &Accounts, game: Game) {
        self.form.close();

        // An edited account may no longer fit the filters, and would seem to be gone.
        let is_listed = self
            .filters
            .rows(accounts, game)
            .iter()
            .any(|row| row.id == account);

        if !is_listed {
            self.filters.clear();
        }

        self.pointed_out = Some(account);
    }

    /// Shows which accounts came back.
    pub(crate) fn point_out(&mut self, accounts: &[AccountId]) {
        self.filters.clear();
        self.pointed_out = accounts.first().copied();
        self.picked.clear();

        if accounts.len() > 1 {
            self.picked.extend(accounts);
        }
    }

    /// Forgets everything about the accounts, for a vault that is locked.
    pub(crate) fn reset(&mut self) {
        *self = Self {
            visit: self.visit + 1,
            ..Self::default()
        };
    }

    /// Shows the game's art behind the page.
    pub(crate) fn show_banner(&self, ui: &mut Ui<'_>, view: &LibraryView<'_>, window: Rect) {
        let id = ui.make_id("banner_shown");
        let is_shown = view.settings.shows_banner(view.game);
        let shown = ui.ctx_mut().animate_bool(id, is_shown);
        if shown <= 0.0 {
            return;
        }

        ui.multiply_opacity(shown);
        let key = (view.game, view.has_custom_banner());
        let focus = self.moving_banner.unwrap_or_else(|| view.banner_focus());

        HeroArt::new(key, view.banner())
            .focus(focus)
            .look(view.banner_look())
            .show(ui, view.banner_area(window));
    }

    /// Shows the page in the space of `ui`. `window` is the area its art covers.
    pub(crate) fn show(
        &mut self,
        ui: &mut Ui<'_>,
        view: &LibraryView<'_>,
        window: Rect,
        commands: &mut Commands,
    ) {
        self.follow(view);

        let page = ui.max_rect();
        let mut below = page;
        let head = below.split_top(toolbar_top(ui) + toolbar::HEIGHT);
        below.split_top(BODY_GAP);

        if self.moving_banner.is_some() {
            let mut list = ui.child(below, Layout::top_down());
            list.set_inert(true);
            self.show_accounts(&mut list, view, commands);
            drop(list);

            let mut top = ui.child(head, Layout::top_down());
            self.show_banner_mover(&mut top, view, window, commands);
        } else {
            let mut top = ui.child(head, Layout::top_down());
            self.show_head(&mut top, view, commands);
            drop(top);

            let mut list = ui.child(below, Layout::top_down());
            self.show_accounts(&mut list, view, commands);
        }

        self.form.show(ui, view, page, window, commands);
    }

    /// Starts over what belonged to another game or arrangement, and drops filters that no longer
    /// lead anywhere.
    fn follow(&mut self, view: &LibraryView<'_>) {
        let shown = (view.game, view.settings.arrangement);

        if self.shown != Some(shown) {
            let last = self.shown.replace(shown);

            if last.is_none_or(|(game, _)| game != view.game) {
                self.filters.clear();
                self.moving_banner = None;
                self.picked.clear();
            }

            if last.is_none_or(|(_, arrangement)| arrangement != view.settings.arrangement) {
                self.visit += 1;
            }

            self.form.close();
        }

        self.filters.sort = view.settings.account_sort;

        let has_tier = |tier| tiers_in(view.accounts, view.game).contains(&tier);
        if self.filters.tier.is_some_and(|tier| !has_tier(tier)) {
            self.filters.tier = None;
        }

        let has_region = |region| regions_in(view.accounts, view.game).contains(region);
        if self
            .filters
            .region
            .as_ref()
            .is_some_and(|region| !has_region(region))
        {
            self.filters.region = None;
        }
    }

    // ---- The top of the page --------------------------------------------------------------------

    fn show_head(&mut self, ui: &mut Ui<'_>, view: &LibraryView<'_>, commands: &mut Commands) {
        let mut above_toolbar = ui.max_rect();
        above_toolbar.h -= toolbar::HEIGHT;

        let id = ui.make_id("banner");
        let sense = Sense::CLICK.with_cursor(CursorKind::Arrow);
        let banner = ui.interact(above_toolbar, id, sense);
        ui.context_menu(&banner, |ui| self.show_banner_menu(ui, view, commands));

        let frame = Frame::none().margin(Margin {
            left: PADDING_X,
            right: PADDING_X,
            top: TITLE_TOP,
            bottom: 0.0,
        });

        let toolbar = frame.show(ui, |ui| {
            ui.set_spacing(0.0);

            let height = title_height(ui);
            ui.row(height, |ui| {
                ui.fading_in(view.game, |ui| ui.add(page_title(view.game)));
            });

            ui.add_space(TOOLBAR_GAP);

            let ctx = ui.ctx();
            let is_idle = self.is_free() && !ctx.any_popup_open() && !ctx.is_dialog_open();
            toolbar::show(ui, &mut self.filters, view, is_idle, commands)
        });

        if toolbar.inner.changed {
            self.picked.clear();
            self.rewinds = true;
            ui.ctx().request_repaint();
        }

        if toolbar.inner.add_clicked {
            self.form.add(view.game, view.settings.ask_for_riot_id);
        }
    }

    fn show_banner_menu(
        &mut self,
        ui: &mut Ui<'_>,
        view: &LibraryView<'_>,
        commands: &mut Commands,
    ) {
        let reposition = MenuItem::new("Reposition banner")
            .icon(Icon::Image)
            .enabled(view.settings.shows_banner(view.game));

        if ui.add(reposition).clicked() {
            self.moving_banner = Some(view.banner_focus());
        }

        let reset = MenuItem::new("Reset position")
            .icon(Icon::Reset)
            .enabled(view.is_banner_moved());

        if ui.add(reset).clicked() {
            commands.push(Command::MoveBanner(view.game, None));
        }
    }

    /// Shows the title with what it takes to move the banner instead of the toolbar.
    fn show_banner_mover(
        &mut self,
        ui: &mut Ui<'_>,
        view: &LibraryView<'_>,
        window: Rect,
        commands: &mut Commands,
    ) {
        const BUTTON_HEIGHT: f32 = 32.0;
        const BUTTON_GAP: f32 = 8.0;

        let Some(focus) = &mut self.moving_banner else {
            return;
        };

        let art = view.banner_area(window);
        let page = ui.max_rect();
        let handle = Rect::new(page.x, art.y, page.w, art.h);
        if let Some(banner) = view.banner() {
            HeroArt::reposition(ui, banner, art, handle, focus);
            HeroArt::outline_handle(ui, handle);
        }

        let frame = Frame::none().margin(Margin {
            left: PADDING_X,
            right: PADDING_X,
            top: TITLE_TOP,
            bottom: 0.0,
        });

        let height = title_height(ui);
        let (mut is_done, mut is_cancelled) = (false, false);

        frame.show(ui, |ui| {
            ui.row(height, |ui| {
                ui.add(page_title(view.game));

                let layout = Layout::right_to_left().with_spacing(BUTTON_GAP);
                ui.with_layout(layout, |ui| {
                    let done = Button::primary("Done").text_style(TextStyle::SecondaryStrong);
                    is_done = ui.add(done.height(BUTTON_HEIGHT)).clicked();

                    let cancel = Button::new("Cancel").height(BUTTON_HEIGHT);
                    is_cancelled = ui.add(cancel).clicked();

                    ui.add_space(BUTTON_GAP);
                    ui.add(Label::new("Drag to reposition").style(TextStyle::Secondary));
                });
            });
        });

        is_done |= ui.input_mut().consume_key(Key::Enter);
        is_cancelled |= ui.input_mut().consume_key(Key::Escape);

        if is_done {
            commands.push(Command::MoveBanner(
                view.game,
                Some(banner_position(*focus)),
            ));
        }

        if is_done || is_cancelled {
            self.moving_banner = None;
        }
    }

    // ---- The accounts ---------------------------------------------------------------------------

    fn show_accounts(&mut self, ui: &mut Ui<'_>, view: &LibraryView<'_>, commands: &mut Commands) {
        let rows = self.filters.rows(view.accounts, view.game);
        let ids = view::ids(&rows);

        if rows.is_empty() {
            // The next accounts come into an empty page, so none of them was there before.
            self.visit += 1;
            self.show_nothing(ui, view);
            return;
        }

        if self.filters.shows_everything() && self.is_free() {
            self.pick_all_on_shortcut(ui, &ids);
        }

        let picked: Vec<AccountId> = ids
            .iter()
            .copied()
            .filter(|id| self.picked.contains(id))
            .collect();

        let shown = match view.settings.arrangement {
            Arrangement::Cards => self.show_cards(ui, view, &rows, &ids),
            Arrangement::WideCards => self.show_wide_cards(ui, view, &rows, &ids),
            Arrangement::List => self.show_table(ui, view, &rows, &ids, commands),
        };

        self.is_dragging = shown.list.is_dragging;
        if let Some(order) = shown.list.reordered {
            commands.push(Command::ReorderAccounts(order));
        }

        if let Some((account, action)) = shown.action {
            self.act(view, account, action, picked, commands);
        }
    }

    fn show_cards(
        &mut self,
        ui: &mut Ui<'_>,
        view: &LibraryView<'_>,
        rows: &[&Account],
        ids: &[AccountId],
    ) -> ShownAccounts {
        let (width, height) = (card::min_width(ui, view), card::height(ui, view));
        let cards = TileList::cards(width, height)
            .id_salt(self.visit)
            .contents(view.game);
        let mut action = None;

        let list = self.arranged(ui, cards).show(ui, ids, |ui, tile| {
            let account = rows[tile.index];
            let clicked = card::show(ui, view, account, tile.hover);
            let chosen = show_account_menu(ui, view, account, tile);

            if let Some(chosen) = clicked.or(chosen) {
                action = Some((account.id, chosen));
            }
        });

        ShownAccounts { list, action }
    }

    fn show_wide_cards(
        &mut self,
        ui: &mut Ui<'_>,
        view: &LibraryView<'_>,
        rows: &[&Account],
        ids: &[AccountId],
    ) -> ShownAccounts {
        let width = wide_card::min_width(ui, view);
        let cards = TileList::cards(width, wide_card::HEIGHT)
            .id_salt(self.visit)
            .max_width(width * wide_card::MAX_GROWTH)
            .contents(view.game);

        let mut action = None;

        let list = self.arranged(ui, cards).show(ui, ids, |ui, tile| {
            let account = rows[tile.index];
            let clicked = wide_card::show(ui, view, account, tile.hover);
            let chosen = show_account_menu(ui, view, account, tile);

            if let Some(chosen) = clicked.or(chosen) {
                action = Some((account.id, chosen));
            }
        });

        ShownAccounts { list, action }
    }

    fn show_table(
        &mut self,
        ui: &mut Ui<'_>,
        view: &LibraryView<'_>,
        rows: &[&Account],
        ids: &[AccountId],
        commands: &mut Commands,
    ) -> ShownAccounts {
        let sort = self.filters.sort;
        let columns = table::columns(ui, view);
        let list = TileList::rows(table::ROW_HEIGHT)
            .id_salt(self.visit)
            .contents(view.game);
        let table = Table::new(self.arranged(ui, list), columns).sorted_by(sort);
        let mut action = None;

        let table = table.show(ui, ids, |row, tile| {
            let account = rows[tile.index];
            let clicked = table::show_row(row, view, account, tile.hover);
            let chosen = show_account_menu(row.ui(), view, account, tile);

            if let Some(chosen) = clicked.or(chosen) {
                action = Some((account.id, chosen));
            }
        });

        if let Some(clicked) = table.sort_clicked {
            // A second click on the same heading goes back to the user's own order.
            let sort = if clicked == sort {
                AccountSort::YourOrder
            } else {
                clicked
            };

            commands.push(Command::SetSort(sort));
        }

        ShownAccounts {
            list: table.rows,
            action,
        }
    }

    /// Sets up what cards and rows have in common.
    fn arranged<'a>(
        &'a mut self,
        ui: &mut Ui<'_>,
        list: TileList<'a, AccountId>,
    ) -> TileList<'a, AccountId> {
        let margin = Margin {
            left: PADDING_X,
            right: PADDING_X,
            top: 0.0,
            bottom: BOTTOM,
        };

        let mut list = list
            .margin(margin)
            .rewind(std::mem::take(&mut self.rewinds));

        let id = ui.make_id("edited");
        let edited = ui.ctx_mut().animate_bool(id, self.form.is_open());
        if let Some(account) = self.form.account() {
            list = list.outline(account, edited);
        }

        if let Some(account) = self.pointed_out.take() {
            list = list.reveal(account).flash(account);
        }

        // Moving or picking accounts would be a guess while others are hidden.
        if self.filters.shows_everything() {
            list = list.reorderable(true).selection(&mut self.picked);
        }

        list
    }

    fn pick_all_on_shortcut(&mut self, ui: &mut Ui<'_>, ids: &[AccountId]) {
        let ctx = ui.ctx();
        let is_idle = ctx.focused().is_none() && !ctx.any_popup_open() && !ctx.is_dialog_open();

        if is_idle && ui.input_mut().consume_shortcut(Key::Letter('a')) {
            self.picked.extend(ids);
        }
    }

    fn show_nothing(&mut self, ui: &mut Ui<'_>, view: &LibraryView<'_>) {
        const BUTTON_GAP: f32 = 14.0;

        if view.accounts.visible_in(view.game).is_empty() {
            let title = format!("No {} accounts yet", view.game.title());
            ui.empty_message(
                &title,
                "Add one, or show an account you already have here from its edit dialog.",
            );

            return;
        }

        let hint = "Nothing here fits the search and filters.";
        let clears = ui.empty_message_with("No accounts match", hint, |ui| {
            ui.add_space(BUTTON_GAP);
            ui.button("Clear filters").clicked()
        });

        if clears {
            self.filters.clear();
        }
    }

    fn act(
        &mut self,
        view: &LibraryView<'_>,
        account: AccountId,
        action: AccountAction,
        picked: Vec<AccountId>,
        commands: &mut Commands,
    ) {
        match action {
            AccountAction::Edit => self.edit(view.accounts, account, None),
            AccountAction::AddRiotId => self.edit(view.accounts, account, Some(Field::RiotName)),
            AccountAction::DeletePicked => commands.push(Command::DeleteAccounts(picked)),
            _ => commands.extend(action.command(account, view.game)),
        }
    }

    fn edit(&mut self, accounts: &Accounts, id: AccountId, field: Option<Field>) {
        let account = accounts.get(id);
        let home = accounts.home_of(id);

        if let Some((account, home)) = account.zip(home) {
            self.form.edit(account, home, field);
        }
    }
}

/// The menu of an account, or of all that are picked when it is one of them.
pub(crate) fn show_account_menu(
    ui: &mut Ui<'_>,
    view: &LibraryView<'_>,
    account: &Account,
    tile: &Tile<AccountId>,
) -> Option<AccountAction> {
    let mut chosen = None;
    let mut item = |ui: &mut Ui<'_>, item: MenuItem, action: AccountAction| {
        if ui.add(item).clicked() {
            chosen = Some(action);
        }
    };

    ui.context_menu(&tile.response, |ui| {
        if tile.picked > 1 {
            let delete = MenuItem::new(format!("Delete {} accounts", tile.picked))
                .icon(Icon::Trash)
                .destructive();

            item(ui, delete, AccountAction::DeletePicked);
            return;
        }

        let edit = MenuItem::new("Edit").icon(Icon::EditBox);
        item(ui, edit, AccountAction::Edit);

        let delete = MenuItem::new("Delete").icon(Icon::Trash).destructive();
        item(ui, delete, AccountAction::Delete);

        ui.menu_separator();
        let copy_username = MenuItem::new("Copy username").icon(Icon::Copy);
        item(ui, copy_username, AccountAction::CopyUsername);

        let copy_password = MenuItem::new("Copy password").icon(Icon::Key);
        item(ui, copy_password, AccountAction::CopyPassword);

        if has_profile_page(view, account) {
            ui.menu_separator();
            for (label, site) in [
                ("Open on OP.GG", ProfileSite::OpGg),
                ("Open on DPM.LOL", ProfileSite::Dpm),
            ] {
                let open = MenuItem::new(label).icon(Icon::Account);
                item(ui, open, AccountAction::OpenProfile(site));
            }
        }
    });

    chosen
}

/// Whether the profile websites have a page for the account. They need its region to find it.
fn has_profile_page(view: &LibraryView<'_>, account: &Account) -> bool {
    view.shows_win_rate() && account.parsed_riot_id().is_some() && !account.region.is_empty()
}
