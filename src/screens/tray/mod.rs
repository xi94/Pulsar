//! The windows of the tray icon: a menu to log in from, and a notice about the login that is going
//! on.

mod accounts;
mod form;
mod locked;
mod notice;
#[cfg(test)]
mod tests;

use pgui::prelude::*;
use zeroize::Zeroizing;

use self::accounts::show_accounts;
use self::form::TrayForm;
use self::locked::LockedPage;
pub(crate) use self::notice::{LoginNotice, NOTICE_SIZE};
use super::library::{AccountAction, LibraryView};
use crate::accounts::AccountId;
use crate::accounts::games::Game;
use crate::art::Picture;
use crate::command::{Command, Commands};

/// The most room that the menu takes.
pub(crate) const MENU_SIZE: Vec2 = Vec2::new(448.0, 560.0);

const MIN_HEIGHT: f32 = 168.0;
const RAIL_WIDTH: f32 = 56.0;

/// The contents of the menu.
#[derive(Clone, Copy)]
pub(crate) struct TrayView<'a> {
    pub(crate) library: LibraryView<'a>,
    pub(crate) vault: VaultState,
    pub(crate) update: UpdateState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VaultState {
    Open,
    Locked {
        /// Whether a password is being checked.
        is_checking: bool,
    },

    /// There is no vault yet, and setting one up takes the window.
    Missing,
}

/// The state of an update, as the menu shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UpdateState {
    None,
    Available,
    Installing,
}

/// A request from the menu besides its commands.
#[derive(Debug)]
pub(crate) enum TrayRequest {
    Unlock(Zeroizing<String>),
    Close,
}

/// A button at the bottom of the rail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Tool {
    Update,
    OpenPulsar,
    Lock,
    Quit,
}

impl Tool {
    fn command(self) -> Command {
        match self {
            Self::Update => Command::ShowUpdate,
            Self::OpenPulsar => Command::OpenPulsar,
            Self::Lock => Command::Lock,
            Self::Quit => Command::Quit,
        }
    }

    fn button(self, update: UpdateState) -> RailButton {
        let is_installing = update == UpdateState::Installing;

        let button = match self {
            Self::Update if is_installing => RailButton::new(Icon::Update, "Updating")
                .accented()
                .busy(true),
            Self::Update => RailButton::new(Icon::Download, "Update available").accented(),
            Self::OpenPulsar => RailButton::new(Icon::Open, "Open Pulsar"),
            Self::Lock => RailButton::new(Icon::Lock, "Lock vault"),
            Self::Quit => RailButton::new(Icon::Power, "Quit").destructive(),
        };

        button.small()
    }
}

/// An item in the menu that the pointer or the arrow keys can highlight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Spot {
    Game(Game),
    Tool(Tool),
    Account(AccountId),
}

impl Spot {
    fn is_in_rail(self) -> bool {
        !matches!(self, Self::Account(_))
    }
}

/// The menu, with everything about it that is not saved.
#[derive(Debug, Default)]
pub(crate) struct TrayMenu {
    /// The game that was chosen last. It stays for as long as Pulsar runs.
    game: Option<Game>,

    lit: Option<Spot>,

    /// Whether the keys lit an account up that may be out of view.
    reveals_lit: bool,

    form: Option<TrayForm>,
    locked: LockedPage,
}

impl TrayMenu {
    /// Forgets everything that was typed. Only the chosen game stays.
    pub(crate) fn close(&mut self) {
        *self = Self {
            game: self.game,
            ..Self::default()
        };
    }

    /// Says that the password did not open the vault.
    pub(crate) fn refuse_password(&mut self) {
        self.locked.refuse();
    }

    pub(crate) fn show(
        &mut self,
        ui: &mut Ui<'_>,
        view: &TrayView<'_>,
        commands: &mut Commands,
    ) -> Option<TrayRequest> {
        let games = if view.vault == VaultState::Open {
            view.library.settings.ordered_games()
        } else {
            self.form = None;
            Vec::new()
        };

        let game = self
            .game
            .filter(|game| games.contains(game))
            .or(games.first().copied());

        // The page is about the game chosen here, which need not be the one in the window.
        let view = TrayView {
            library: LibraryView {
                game: game.unwrap_or(view.library.game),
                ..view.library
            },
            ..*view
        };

        let mut request = self.take_keys(ui, &view, &games, commands);

        FlyoutPanel::new().min_height(MIN_HEIGHT).show(ui, |ui| {
            let strip = ui.cut(Side::Left, RAIL_WIDTH);
            let mut rail = ui.child(strip, Layout::top_down().with_spacing(0.0));
            let (rail_height, chosen) = self.show_rail(&mut rail, &view, &games);
            drop(rail);

            let (page_height, wanted) = match view.vault {
                VaultState::Open => self.show_page(ui, &view, commands),
                VaultState::Locked { is_checking } => self.locked.show(ui, Some(is_checking)),
                VaultState::Missing => self.locked.show(ui, None),
            };

            if let Some(spot) = chosen {
                request = self.choose(spot, view.library.game, commands);
            }

            if wanted.is_some() {
                request = wanted;
            }

            rail_height.max(page_height)
        });

        request
    }

    // ---- The rail -------------------------------------------------------------------------------

    /// Shows the games over the tools. Returns how high it would like to be, and what was clicked.
    fn show_rail(
        &mut self,
        ui: &mut Ui<'_>,
        view: &TrayView<'_>,
        games: &[Game],
    ) -> (f32, Option<Spot>) {
        const TOOL_HEIGHT: f32 = 30.0;
        const TOOL_GAP: f32 = 4.0;
        const BOTTOM: f32 = 8.0;
        const SEAM: f32 = 1.0;

        /// The least that keeps the tools apart from the games.
        const MIDDLE_GAP: f32 = 32.0;

        let seam = ui.cut(Side::Right, SEAM);
        ui.child(seam, Layout::left_to_right())
            .add(Separator::default().spacing(SEAM));

        let tools = tools_for(view);
        let mut hovered = None;
        let mut clicked = None;

        ui.cut(Side::Bottom, BOTTOM);
        for &tool in tools.iter().rev() {
            let place = ui.cut(Side::Bottom, TOOL_HEIGHT);
            ui.cut(Side::Bottom, TOOL_GAP);

            let spot = Spot::Tool(tool);
            let button = tool.button(view.update).highlighted(self.lit == Some(spot));
            let response = ui.child(place, Layout::top_down()).add(button);

            if response.hovered {
                hovered = Some(spot);
            }

            if response.clicked() {
                clicked = Some(spot);
            }
        }

        let games_height = if view.vault == VaultState::Open {
            let shown = self.show_games(ui, view, games);

            hovered = hovered.or(shown.hovered.map(Spot::Game));
            clicked = clicked.or(shown.clicked.map(Spot::Game));
            shown.height
        } else {
            show_lock_tile(ui)
        };

        self.point_at(ui, hovered, Spot::is_in_rail);

        let tools_height = tools.len() as f32 * (TOOL_HEIGHT + TOOL_GAP) + BOTTOM;
        (games_height + MIDDLE_GAP + tools_height, clicked)
    }

    fn show_games(&self, ui: &mut Ui<'_>, view: &TrayView<'_>, games: &[Game]) -> ShownGames {
        let lit = match self.lit {
            Some(Spot::Game(game)) => Some(game),
            _ => None,
        };

        let items = games.iter().map(|&game| RailItem {
            value: game,
            name: game.title(),
            picture: view.library.art.get(&Picture::GameIcon(game)),
        });

        let rail = Rail::new("tray games", items, view.library.game)
            .small()
            .reorderable(false)
            .highlight(lit);

        let height = rail.height();
        let shown = rail.show(ui);

        ShownGames {
            height,
            hovered: shown.hovered,
            clicked: shown.clicked,
        }
    }

    // ---- The page beside it ---------------------------------------------------------------------

    /// Shows the accounts or the form. Returns how high the page would like to be.
    fn show_page(
        &mut self,
        ui: &mut Ui<'_>,
        view: &TrayView<'_>,
        commands: &mut Commands,
    ) -> (f32, Option<TrayRequest>) {
        let library = &view.library;

        if let Some(form) = &mut self.form {
            let page = form.show(ui, library, commands);
            if page.is_done {
                self.form = None;
                self.lit = None;
            }

            return (page.height, None);
        }

        let lit = match self.lit {
            Some(Spot::Account(account)) => Some(account),
            _ => None,
        };

        let reveals = std::mem::take(&mut self.reveals_lit);
        let page = show_accounts(ui, library, lit, reveals);

        self.point_at(ui, page.hovered.map(Spot::Account), |spot| {
            !spot.is_in_rail()
        });

        if page.wants_to_add {
            let asks_for_riot_id = library.settings.ask_for_riot_id;
            self.form = Some(TrayForm::add(library.game, asks_for_riot_id));
        }

        if let Some(order) = page.reordered {
            commands.push(Command::ReorderAccounts(order));
        }

        let request = page
            .action
            .and_then(|(account, action)| self.act(library, account, action, commands));

        (page.height, request)
    }

    fn act(
        &mut self,
        view: &LibraryView<'_>,
        account: AccountId,
        action: AccountAction,
        commands: &mut Commands,
    ) -> Option<TrayRequest> {
        if action == AccountAction::Edit {
            let found = view
                .accounts
                .get(account)
                .zip(view.accounts.home_of(account));
            self.form = found.map(|(account, home)| TrayForm::edit(account, home));
        }

        commands.extend(action.command(account, view.game));
        (action == AccountAction::LogIn).then_some(TrayRequest::Close)
    }

    /// Does what a click on `spot` does.
    fn choose(&mut self, spot: Spot, game: Game, commands: &mut Commands) -> Option<TrayRequest> {
        let command = match spot {
            Spot::Game(game) => {
                self.game = Some(game);
                self.form = None;
                return None;
            }
            Spot::Account(account) => Command::LogIn { account, game },
            Spot::Tool(tool) => tool.command(),
        };

        commands.push(command);
        Some(TrayRequest::Close)
    }

    // ---- What is lit ----------------------------------------------------------------------------

    /// Lights up what the pointer moved to. `is_here` tells which spots belong to the part of the
    /// menu that `hovered` comes from, and those go dark once the pointer has left them.
    fn point_at(&mut self, ui: &Ui<'_>, hovered: Option<Spot>, is_here: impl Fn(Spot) -> bool) {
        if ui.input().pointer.delta == Vec2::ZERO {
            return;
        }

        let lit = match self.lit {
            Some(spot) if is_here(spot) => hovered,
            other => hovered.or(other),
        };

        if lit != self.lit {
            self.lit = lit;
            ui.ctx().request_repaint();
        }
    }

    /// Moves through the menu with the arrow keys. Enter and the space bar choose what is lit.
    fn take_keys(
        &mut self,
        ui: &mut Ui<'_>,
        view: &TrayView<'_>,
        games: &[Game],
        commands: &mut Commands,
    ) -> Option<TrayRequest> {
        let has_keys = self.form.is_none()
            && !matches!(view.vault, VaultState::Locked { .. })
            && !ui.ctx().any_popup_open();

        if !has_keys {
            return None;
        }

        let game = view.library.game;
        let rail = || {
            let tools = tools_for(view).into_iter().map(Spot::Tool);
            games
                .iter()
                .copied()
                .map(Spot::Game)
                .chain(tools)
                .collect::<Vec<Spot>>()
        };

        let accounts = |game| {
            let accounts = view.library.accounts.visible_in(game);
            accounts
                .into_iter()
                .map(|account| Spot::Account(account.id))
                .collect::<Vec<Spot>>()
        };

        if ui.input_mut().consume_key(Key::Left) {
            let chosen = Spot::Game(game);
            let rail = rail();
            self.lit = if rail.contains(&chosen) {
                Some(chosen)
            } else {
                rail.first().copied()
            };
        }

        if ui.input_mut().consume_key(Key::Right) {
            self.light_up_first(&accounts(game));
        }

        let is_in_rail = self.lit.is_some_and(Spot::is_in_rail);
        for (key, step) in [(Key::Up, -1), (Key::Down, 1)] {
            if ui.input_mut().consume_key(key) {
                let column = if is_in_rail { rail() } else { accounts(game) };
                self.lit = neighbour(&column, self.lit, step);
                self.reveals_lit = true;
            }
        }

        let is_chosen =
            ui.input_mut().consume_key(Key::Enter) || ui.input_mut().consume_key(Key::Space);

        let spot = self.lit.filter(|_| is_chosen)?;

        // From a game the keys go on to its accounts.
        if let Spot::Game(game) = spot {
            self.light_up_first(&accounts(game));
        }

        self.choose(spot, game, commands)
    }

    fn light_up_first(&mut self, accounts: &[Spot]) {
        if let Some(&first) = accounts.first() {
            self.lit = Some(first);
            self.reveals_lit = true;
        }
    }
}

/// The result of showing the games.
struct ShownGames {
    height: f32,
    hovered: Option<Game>,
    clicked: Option<Game>,
}

/// The tools that there is a use for, from top to bottom.
fn tools_for(view: &TrayView<'_>) -> Vec<Tool> {
    let mut tools = Vec::new();

    if view.update != UpdateState::None {
        tools.push(Tool::Update);
    }

    tools.push(Tool::OpenPulsar);
    if view.vault == VaultState::Open {
        tools.push(Tool::Lock);
    }

    tools.push(Tool::Quit);

    tools
}

/// Shows a lock where the games would be. Returns the room it takes.
fn show_lock_tile(ui: &mut Ui<'_>) -> f32 {
    const TILE: f32 = 38.0;
    const LOCK: f32 = 18.0;
    const MARGIN: Margin = Margin {
        left: 0.0,
        right: 0.0,
        top: 12.0,
        bottom: 12.0,
    };

    let layout = Layout::top_down().with_cross_align(Align::Center);
    let shown = Frame::none().margin(MARGIN).show(ui, |ui| {
        ui.with_layout(layout, |ui| {
            let lock = IconButton::new(Icon::Lock)
                .kind(ButtonKind::Soft)
                .size(TILE)
                .icon_size(LOCK)
                .enabled(false);

            ui.add(lock);
        });
    });

    shown.response.rect.h
}

/// The spot `step` after `current` in a column that goes around. Without a current one, it starts
/// at the end that the step comes from.
fn neighbour(column: &[Spot], current: Option<Spot>, step: isize) -> Option<Spot> {
    let position = current.and_then(|current| column.iter().position(|&spot| spot == current));

    let next = match position {
        Some(position) => (position.cast_signed() + step).rem_euclid(column.len().cast_signed()),
        None if step > 0 => 0,
        None => column.len().cast_signed() - 1,
    };

    column.get(usize::try_from(next).ok()?).copied()
}
