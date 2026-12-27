//! The dialog for adding an account and for editing one.

use pgui::prelude::*;

use super::LibraryView;
use crate::accounts::games::Game;
use crate::accounts::{Account, AccountId};
use crate::command::{Command, Commands, FormPlace};
use crate::screens::account_form::{AccountForm, Contents, Field, FormEvent, FormLayout};

const WIDTH: f32 = 500.0;

/// The dialog, which keeps what was typed until it has faded out.
#[derive(Debug, Default)]
pub(super) struct FormDialog {
    form: Option<AccountForm>,
    is_open: bool,
}

impl FormDialog {
    pub(super) fn is_open(&self) -> bool {
        self.is_open
    }

    /// The account being edited.
    pub(super) fn account(&self) -> Option<AccountId> {
        self.form.as_ref().and_then(|form| form.account)
    }

    /// Opens an empty form.
    pub(super) fn add(&mut self, game: Game, asks_for_riot_id: bool) {
        let form = AccountForm::add(game, asks_for_riot_id);
        self.open(form.focusing(Some(Field::Username)));
    }

    /// Opens the form for an account that belongs to `home`, with the keyboard in `field`.
    pub(super) fn edit(&mut self, account: &Account, home: Game, field: Option<Field>) {
        self.open(AccountForm::edit(account, home).focusing(field));
    }

    fn open(&mut self, form: AccountForm) {
        self.form = Some(form);
        self.is_open = true;
    }

    pub(super) fn close(&mut self) {
        self.is_open = false;
    }

    /// Shows the dialog in the middle of `area`, over everything in `window`.
    pub(super) fn show(
        &mut self,
        ui: &mut Ui<'_>,
        view: &LibraryView<'_>,
        area: Rect,
        window: Rect,
        commands: &mut Commands,
    ) {
        let Some(form) = &mut self.form else {
            return;
        };

        // The account may be gone, for example deleted from its own menu.
        let account = form.account.and_then(|id| view.accounts.get(id));
        if form.account.is_some() && account.is_none() {
            self.is_open = false;
        }

        let dialog = Modal::new("account_form")
            .width(WIDTH)
            .padding(0.0)
            .spacing(0.0)
            .within(area)
            .dim(window)
            .show(ui, self.is_open, |ui| {
                show_contents(ui, view, form, account)
            });

        let Some(dialog) = dialog else {
            self.form = None;
            return;
        };

        if !self.is_open {
            return;
        }

        let event = dialog
            .inner
            .or(dialog.close_requested.then_some(FormEvent::Close));

        match event {
            Some(FormEvent::Save) => {
                if let Some(account) = form.try_save() {
                    commands.push(Command::SaveAccount(Box::new(account), FormPlace::Window));
                }
            }
            Some(FormEvent::Delete) => {
                commands.push(Command::DeleteAccounts(form.account.into_iter().collect()));
                self.is_open = false;
            }
            Some(FormEvent::Close) => self.is_open = false,
            None => {}
        }
    }
}

/// Shows the form from its head to its footer.
fn show_contents(
    ui: &mut Ui<'_>,
    view: &LibraryView<'_>,
    form: &mut AccountForm,
    account: Option<&Account>,
) -> Option<FormEvent> {
    let layout = FormLayout::roomy(ui);
    let mut contents = Contents { form, layout };

    let closes = contents.show_head(ui, view, account);

    let is_submitted = ui.dialog_body(layout.footer_height, layout.body, |ui| {
        contents.show_fields(ui, view)
    });

    let clicked = ui.dialog_footer(layout.footer_height, layout.head.left, |ui| {
        contents.show_buttons(ui)
    });

    let submits = is_submitted || ui.input_mut().consume_key(Key::Enter);
    closes.or(clicked).or(submits.then_some(FormEvent::Save))
}
