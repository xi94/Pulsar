//! The search over the accounts of every game, opened with a shortcut from anywhere.

use pgui::prelude::*;

use super::library::{LibraryView, compact_rank_width, plain_avatar, show_compact_rank};
use crate::accounts::games::Game;
use crate::accounts::{Account, AccountId};
use crate::art::Picture;
use crate::command::{Command, Commands};

/// The space between the name of an account and the details under it.
const LINE_GAP: f32 = 2.0;
const COLUMN_GAP: f32 = 12.0;
const ICON_GAP: f32 = 10.0;

#[derive(Debug, Default)]
pub(crate) struct AccountSearch {
    is_open: bool,
    query: String,

    /// The account whose actions are listed, instead of the results.
    account: Option<AccountId>,
}

/// What can be done with an account that was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Edit,
    CopyUsername,
    CopyPassword,
    LogIn(Game),
}

impl Action {
    /// Those that are always there. The games to log in to follow them.
    const GENERAL: [Self; 3] = [Self::Edit, Self::CopyUsername, Self::CopyPassword];

    fn command(self, account: AccountId) -> Command {
        match self {
            Self::Edit => Command::EditAccount(account),
            Self::CopyUsername => Command::CopyUsername(account),
            Self::CopyPassword => Command::CopyPassword(account),
            Self::LogIn(game) => Command::LogIn { account, game },
        }
    }
}

/// The widths of the columns at the right end of the results. A column nobody needs is 0 wide.
#[derive(Debug, Clone, Copy)]
struct Columns {
    rank: f32,
    region: f32,
}

impl Columns {
    fn new(ui: &Ui<'_>, view: &LibraryView<'_>, results: &[(Game, &Account)]) -> Self {
        let has_ranks = results.iter().any(|(game, _)| game.ranked().is_some());

        // As wide as every account needs, so it stays in place while the results change.
        let region = view
            .library
            .all()
            .filter(|(_, account)| !account.region.is_empty())
            .map(|(_, account)| Chip::new(&account.region).size(ui.ctx()).x)
            .fold(0.0, f32::max);

        Self {
            rank: if has_ranks {
                compact_rank_width(ui)
            } else {
                0.0
            },
            region: region.ceil(),
        }
    }

    /// Their widths with the space in front of each.
    fn total(self) -> f32 {
        [self.rank, self.region]
            .into_iter()
            .filter(|&width| width > 0.0)
            .map(|width| width + COLUMN_GAP)
            .sum()
    }
}

impl AccountSearch {
    pub(crate) fn is_open(&self) -> bool {
        self.is_open
    }

    /// Opens the search with nothing in it.
    pub(crate) fn open(&mut self) {
        *self = Self {
            is_open: true,
            ..Self::default()
        };
    }

    pub(crate) fn close(&mut self) {
        self.is_open = false;
    }

    /// Shows the search in `area` and over everything in `window`, for as long as it is open or
    /// fading out.
    pub(crate) fn show(
        &mut self,
        ui: &mut Ui<'_>,
        view: &LibraryView<'_>,
        area: Rect,
        window: Rect,
        commands: &mut Commands,
    ) {
        let palette = Palette::new("account_search")
            .within(area)
            .dim(window)
            .show(ui, self.is_open, |palette| {
                let found = self
                    .account
                    .and_then(|id| view.library.get(id).zip(view.library.home_of(id)));

                match found {
                    Some((account, home)) => {
                        let view = LibraryView {
                            game: home,
                            ..*view
                        };

                        self.show_actions(palette, &view, account, commands);
                    }
                    None => self.show_results(palette, view),
                }
            });

        if palette.is_some_and(|palette| palette.close_requested) {
            self.close();
        }
    }

    fn show_results(&mut self, palette: &mut PaletteUi<'_, '_>, view: &LibraryView<'_>) {
        palette.search(&mut self.query, "Search all accounts");

        let ui = palette.ui();
        let results = view.library.search(&self.query);
        let columns = Columns::new(ui, view, &results);
        let height = result_height(ui);

        let empty_text = if self.query.is_empty() {
            "No accounts yet"
        } else {
            "No accounts match"
        };

        let rows = PaletteRows::new("results", results.len(), height)
            .empty_text(empty_text)
            .opens_with_tab();

        let picked = palette.rows(&rows, |ui, row, color| {
            let (game, account) = results[row];
            let view = LibraryView { game, ..*view };

            show_result(ui, &view, columns, account, color);
        });

        palette.footer(|ui| {
            ui.add(KeyHint::arrows("navigate"));
            ui.add(KeyHint::new("Enter", "open"));
        });

        if let Some(row) = picked {
            self.account = Some(results[row].1.id);
        }
    }

    /// Shows what can be done with `account`, which belongs to `view`'s game.
    fn show_actions(
        &mut self,
        palette: &mut PaletteUi<'_, '_>,
        view: &LibraryView<'_>,
        account: &Account,
        commands: &mut Commands,
    ) {
        const MIN_HEIGHT: f32 = 36.0;
        const TEXT_ROOM: f32 = 14.0;

        let goes_back = palette.page_header(&mut self.query, |ui| {
            show_account_title(ui, view, account);
        });

        let games = account.visible_games(view.game).iter();
        let actions: Vec<Action> = Action::GENERAL
            .into_iter()
            .chain(games.map(Action::LogIn))
            .collect();

        let line = palette.ui().ctx().line_height(TextStyle::Body);
        let first_game = Action::GENERAL.len();
        let rows = PaletteRows::new("actions", actions.len(), MIN_HEIGHT.max(line + TEXT_ROOM))
            .start_at(first_game)
            .split_before(first_game);

        let picked = palette.rows(&rows, |ui, row, color| {
            show_action(ui, view, actions[row], color);
        });

        palette.footer(|ui| {
            ui.add(KeyHint::arrows("navigate"));
            ui.add(KeyHint::new("Enter", "run"));
            ui.add(KeyHint::new("Esc", "back"));
        });

        if let Some(row) = picked {
            commands.push(actions[row].command(account.id));
            self.close();
        } else if goes_back {
            self.account = None;
        }
    }
}

const FACE: f32 = 30.0;

fn result_height(ui: &Ui<'_>) -> f32 {
    const PADDING_Y: f32 = 9.0;

    let ctx = ui.ctx();
    let lines = ctx.line_height(TextStyle::Body) + LINE_GAP + ctx.line_height(TextStyle::Secondary);

    ctx.snap(lines.max(FACE) + PADDING_Y * 2.0)
}

/// Shows an account that was found, in a row of its own. It belongs to `view`'s game.
fn show_result(
    ui: &mut Ui<'_>,
    view: &LibraryView<'_>,
    columns: Columns,
    account: &Account,
    color: Color,
) {
    const FACE_GAP: f32 = 11.0;

    ui.set_spacing(0.0);
    ui.add(plain_avatar(view, account, FACE));
    ui.add_space(FACE_GAP);

    let width = ui.available_width() - columns.total();
    let styles = [TextStyle::Body, TextStyle::Secondary];
    ui.text_block(width, &styles, LINE_GAP, |ui| {
        let (name, tag) = account.display_name();
        let tag = tag.map(|tag| Label::new(format!("#{tag}")).faint());
        let name = Label::new(name).color(color);
        ui.add(TextLine::new([name].into_iter().chain(tag)));

        let details = Label::new(details(account, view.game)).style(TextStyle::Secondary);
        ui.add(details.dim());
    });

    let height = ui.available_height();
    if columns.rank > 0.0 {
        ui.add_space(COLUMN_GAP);
        ui.allocate_ui(
            Vec2::new(columns.rank, height),
            Layout::left_to_right(),
            |ui| show_compact_rank(ui, view, account),
        );
    }

    if !account.region.is_empty() {
        ui.add_space(COLUMN_GAP);
        ui.allocate_ui(
            Vec2::new(columns.region, height),
            Layout::right_to_left(),
            |ui| ui.add(Chip::new(&account.region)),
        );
    }
}

/// The line under an account's name. The username is only in it when the name is a Riot ID.
fn details(account: &Account, game: Game) -> String {
    let username = if account.riot_id.is_empty() {
        ""
    } else {
        &account.username
    };

    [username, &account.note, game.short_title()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

fn show_account_title(ui: &mut Ui<'_>, view: &LibraryView<'_>, account: &Account) {
    const FACE: f32 = 22.0;
    const FACE_GAP: f32 = 6.0;

    /// How much of the room the name may take when a username comes after it.
    const NAME_SHARE: f32 = 0.6;

    ui.set_spacing(FACE_GAP);
    ui.add(plain_avatar(view, account, FACE));
    ui.set_spacing(ICON_GAP);

    let (name, _) = account.display_name();
    if account.note.is_empty() {
        ui.add(Label::new(name));
        return;
    }

    let name_width = ui.ctx().text_width(TextStyle::Body, name).ceil();
    let most = ui.available_width() * NAME_SHARE;
    ui.add(Label::new(name).width(name_width.min(most)));

    let username = Label::new(&account.username).style(TextStyle::Secondary);
    ui.add(username.faint());
}

fn show_action(ui: &mut Ui<'_>, view: &LibraryView<'_>, action: Action, color: Color) {
    const ICON: f32 = 16.0;
    const GAME_RADIUS: f32 = 4.0;

    let (icon, text) = match action {
        Action::Edit => (Icon::EditBox, "Edit account"),
        Action::CopyUsername => (Icon::Copy, "Copy username"),
        Action::CopyPassword => (Icon::Key, "Copy password"),
        Action::LogIn(game) => {
            let size = Vec2::new(ICON, ICON);
            match view.art.get(&Picture::GameIcon(game)) {
                Some(icon) => ui.add(Image::new(icon, size).radius(GAME_RADIUS)),
                None => ui.allocate(size, Sense::DISPLAY),
            };

            ui.add(Label::new(format!("Log in to {}", game.title())).color(color));
            return;
        }
    };

    let dim = ui.theme().text_dim;
    ui.add(IconImage::new(icon, ICON).color(dim));
    ui.add(Label::new(text).color(color));
}

#[cfg(test)]
mod tests {
    use crate::accounts::library::{AccountDetails, Library};

    use super::*;

    fn account(details: AccountDetails) -> Account {
        let mut library = Library::default();
        let id = library.add(Game::League, details).expect("there is room");

        library.get(id).cloned().expect("it was just added")
    }

    #[test]
    fn the_username_is_not_said_twice() {
        let plain = account(AccountDetails {
            username: "smurf".to_owned(),
            note: "main".to_owned(),
            ..AccountDetails::default()
        });

        assert_eq!(details(&plain, Game::League), "main · LoL");

        let with_riot_id = Account {
            riot_id: "Faker#KR1".to_owned(),
            ..plain
        };

        assert_eq!(details(&with_riot_id, Game::Tactics), "smurf · main · TFT");
    }

    #[test]
    fn opening_starts_an_empty_search() {
        let mut search = AccountSearch {
            query: "old".to_owned(),
            account: Some(account(AccountDetails::default()).id),
            ..AccountSearch::default()
        };

        search.open();

        assert!(search.is_open());
        assert_eq!(search.query, "");
        assert_eq!(search.account, None);
    }
}
