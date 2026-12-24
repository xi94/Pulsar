//! The form of an account, for the dialog in the window and the page in the tray menu.

mod contents;

use std::iter;

use pgui::prelude::*;

pub(super) use self::contents::{Contents, FormEvent, FormLayout};
use crate::accounts::draft::{AccountDraft, Problem};
use crate::accounts::games::Game;
use crate::accounts::region::REGIONS;
use crate::accounts::{Account, AccountId, NOTE_MAX, PASSWORD_MAX, RIOT_ID_MAX, USERNAME_MAX};
use crate::art::{Art, Picture};
use crate::command::SavedAccount;
use crate::settings::Settings;

const FIELD_PADDING: f32 = 10.0;

/// A text field of the form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Field {
    Username,
    Password,
    RiotName,
    RiotTag,
    Note,
}

#[derive(Debug, Clone, Copy)]
struct FieldStyle {
    height: f32,

    /// Whether the tiles of the games are made to fit into little space.
    has_low_tiles: bool,
}

/// The account being written.
#[derive(Debug)]
pub(super) struct AccountForm {
    /// The account being edited, or nothing for a new one.
    pub(super) account: Option<AccountId>,

    draft: AccountDraft,
    asks_for_riot_id: bool,
    game: Game,

    /// The contents at the start, to tell whether anything changed.
    original: AccountDraft,

    is_password_masked: bool,
    is_typing_password: bool,

    /// Missing fields are only pointed out after the first try to save.
    shows_problems: bool,

    /// The field that gets the keyboard next.
    wants_focus: Option<Field>,
}

impl AccountForm {
    /// An empty form for an account of `game`.
    pub(super) fn add(game: Game, asks_for_riot_id: bool) -> Self {
        Self::new(None, game, AccountDraft::new(game), asks_for_riot_id)
    }

    /// The form of an account that belongs to `home`.
    pub(super) fn edit(account: &Account, home: Game) -> Self {
        let draft = AccountDraft::from_account(account, home);
        Self::new(Some(account.id), home, draft, true)
    }

    fn new(
        account: Option<AccountId>,
        game: Game,
        draft: AccountDraft,
        asks_for_riot_id: bool,
    ) -> Self {
        Self {
            account,
            game,
            original: draft.clone(),
            draft,
            asks_for_riot_id,
            is_password_masked: true,
            is_typing_password: false,
            shows_problems: false,
            wants_focus: None,
        }
    }

    /// Puts the keyboard into `field`, if there is one.
    pub(super) fn focusing(mut self, field: Option<Field>) -> Self {
        self.wants_focus = field;
        self
    }

    fn has_changes(&self) -> bool {
        self.draft != self.original
    }

    /// Returns the account to save. If something is missing, that is marked instead, and the
    /// keyboard goes into the first such field.
    pub(super) fn try_save(&mut self) -> Option<SavedAccount> {
        let has_changes = self.has_changes();

        if has_changes && self.draft.problems().is_empty() {
            return Some(SavedAccount {
                id: self.account,
                game: self.game,
                details: self.draft.details(),
            });
        }

        // An untouched form is not full of mistakes yet.
        self.shows_problems |= has_changes;
        self.focus_first_problem();
        None
    }

    /// Puts the keyboard into the first field that needs something else to be saved.
    fn focus_first_problem(&mut self) {
        self.wants_focus = self
            .draft
            .problems()
            .first()
            .and_then(|problem| match problem {
                Problem::NoUsername => Some(Field::Username),
                Problem::NoPassword => Some(Field::Password),
                Problem::BadRiotId if self.draft.riot_name.is_empty() => Some(Field::RiotName),
                Problem::BadRiotId => Some(Field::RiotTag),
                Problem::NoRegion => None,
            });
    }

    /// Whether to point `problem` out. A missing region shows right away, since the lookup it holds
    /// up is the reason to fill in a Riot ID.
    fn shows(&self, problem: Problem) -> bool {
        let is_due = self.shows_problems || problem == Problem::NoRegion;
        is_due && self.draft.problems().contains(&problem)
    }

    /// The first of `problems` to point out, in words.
    fn message(&self, problems: &[Problem]) -> Option<&'static str> {
        problems
            .iter()
            .find(|&&problem| self.shows(problem))
            .map(|problem| problem.message())
    }

    /// Whether the keyboard is in the password field with Caps Lock on.
    fn has_caps_lock(&self, ui: &Ui<'_>) -> bool {
        self.is_typing_password && ui.input().is_caps_lock_on
    }

    /// The code of the chosen region, or nothing if there is none.
    fn region(&self) -> &'static str {
        REGIONS
            .iter()
            .map(|region| region.code)
            .find(|&code| code == self.draft.region)
            .unwrap_or("")
    }

    /// The list of regions as a field. The picked one goes into `region`.
    fn region_field<'a>(
        &self,
        region: &'a mut &'static str,
        style: FieldStyle,
    ) -> Dropdown<'a, &'static str> {
        let options = REGIONS.iter().map(|region| (region.code, region.label));

        Dropdown::new("region", region, iter::once(("", "None")).chain(options))
            .as_field("Region")
            .value_text(self.draft.region.as_str())
            .failed(self.shows(Problem::NoRegion))
            .height(style.height)
    }

    /// Shows the list of regions, which opens under the whole `row` of fields.
    fn show_region(&mut self, ui: &mut Ui<'_>, width: f32, row: Rect, style: FieldStyle) {
        let mut region = self.region();
        let field = self
            .region_field(&mut region, style)
            .width(width)
            .list_under(row);

        if ui.add(field).changed() {
            region.clone_into(&mut self.draft.region);
        }
    }

    /// Shows a tile for each game, to choose where the account is listed. At least one stays
    /// chosen.
    fn show_games(&mut self, ui: &mut Ui<'_>, settings: &Settings, art: &Art, style: FieldStyle) {
        const TILE_GAP: f32 = 6.0;

        let games = settings.ordered_games();
        let tile_of = |draft: &AccountDraft, game: Game| {
            let icon = art.get(&Picture::GameIcon(game));
            let is_shown = draft.shown_in.contains(game);

            let tile = ToggleTile::new(game.short_title(), icon, is_shown)
                .off_picture(art.get(&Picture::GreyGameIcon(game)))
                .enabled(!draft.is_only_game(game));

            if style.has_low_tiles {
                tile.low()
            } else {
                tile
            }
        };

        let widest = games
            .iter()
            .map(|&game| tile_of(&self.draft, game).natural_width(ui))
            .fold(0.0, f32::max);

        let grid = Grid::new("games", widest, 0.0)
            .gap(TILE_GAP)
            .balanced(games.len());

        let columns = grid.layout_for(ui.available_width()).columns;

        for (index, row) in games.chunks(columns).enumerate() {
            if index > 0 {
                ui.add_space(TILE_GAP);
            }

            ui.columns(columns, TILE_GAP, |column, ui| {
                let Some(&game) = row.get(column) else {
                    return;
                };

                if ui.add(tile_of(&self.draft, game)).clicked() {
                    self.draft.toggle_game(game);
                }
            });
        }
    }

    /// The field without anything that depends on the window.
    fn text_edit(&mut self, field: Field, style: FieldStyle) -> TextEdit<'_> {
        let failed = match field {
            Field::Username => self.shows(Problem::NoUsername),
            Field::Password => self.shows(Problem::NoPassword),
            Field::RiotName | Field::RiotTag => self.shows(Problem::BadRiotId),
            Field::Note => false,
        };

        let draft = &mut self.draft;
        let edit = match field {
            Field::Username => TextEdit::new(&mut draft.username).max_length(USERNAME_MAX),
            Field::Password => TextEdit::new(&mut draft.password.0).max_length(PASSWORD_MAX),
            Field::RiotName => TextEdit::new(&mut draft.riot_name)
                .max_length(RIOT_ID_MAX)
                .hint("Name"),
            Field::RiotTag => TextEdit::new(&mut draft.riot_tag)
                .max_length(RIOT_ID_MAX)
                .symbol("#")
                .hint("Tag"),
            Field::Note => TextEdit::new(&mut draft.note).max_length(NOTE_MAX),
        };

        edit.id_salt(field)
            .failed(failed)
            .height(style.height)
            .padding(FIELD_PADDING)
    }

    /// Shows a field across the width left. Returns whether Enter was pressed in it.
    fn show_field(&mut self, ui: &mut Ui<'_>, field: Field, style: FieldStyle) -> bool {
        const EYE: f32 = 24.0;

        let wants_focus = self.wants_focus == Some(field);
        let mut is_masked = self.is_password_masked;

        let edit = self.text_edit(field, style);
        if wants_focus {
            let id = edit.id_in(ui);
            ui.ctx_mut().request_focus(id);
        }

        let shown = if field == Field::Password {
            let eye_margin = ((style.height - EYE) * 0.5).ceil();
            let eye = RevealButton::new(&mut is_masked, EYE);

            edit.trailing_margin(eye_margin).show_password(ui, eye)
        } else {
            edit.show(ui)
        };

        if field == Field::Password {
            self.is_password_masked = is_masked;
            self.is_typing_password = shown.response.has_focus;
        }

        if wants_focus {
            self.wants_focus = None;
        }

        // A whole Riot ID that was pasted into one of its fields is spread over both.
        let is_riot_id = matches!(field, Field::RiotName | Field::RiotTag);
        if is_riot_id && shown.response.changed() && self.draft.split_riot_id() {
            self.wants_focus = Some(Field::RiotTag);
            ui.ctx().request_repaint();
        }

        shown.submitted
    }
}
