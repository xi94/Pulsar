//! Adding and editing an account in the tray menu.

use pgui::prelude::*;

use crate::accounts::Account;
use crate::accounts::games::Game;
use crate::command::{Command, Commands, FormPlace};
use crate::screens::account_form::{AccountForm, Contents, Field, FormEvent, FormLayout};
use crate::screens::library::LibraryView;

/// The form while it is open.
#[derive(Debug)]
pub(super) struct TrayForm(AccountForm);

/// What came of showing the form.
#[derive(Debug, Clone, Copy)]
pub(super) struct FormPage {
    /// How high it would like to be.
    pub(super) height: f32,

    /// Whether it was saved or cancelled.
    pub(super) is_done: bool,
}

impl TrayForm {
    pub(super) fn add(game: Game, asks_for_riot_id: bool) -> Self {
        let form = AccountForm::add(game, asks_for_riot_id);
        Self(form.focusing(Some(Field::Username)))
    }

    pub(super) fn edit(account: &Account, home: Game) -> Self {
        let form = AccountForm::edit(account, home);
        Self(form.focusing(Some(Field::Username)))
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui<'_>,
        view: &LibraryView<'_>,
        commands: &mut Commands,
    ) -> FormPage {
        let (height, event) = self.show_contents(ui, view);

        let is_done = match event {
            Some(FormEvent::Save) => match self.0.try_save() {
                Some(account) => {
                    let account = Box::new(account);
                    commands.push(Command::SaveAccount(account, FormPlace::TrayMenu));
                    true
                }
                None => false,
            },
            Some(FormEvent::Delete) => {
                let account = self.0.account.into_iter().collect();
                commands.push(Command::DeleteAccounts(account));
                true
            }
            Some(FormEvent::Close) => true,
            None => false,
        };

        FormPage { height, is_done }
    }

    /// Shows the form from its head to its footer. Returns how high all of it is.
    fn show_contents(
        &mut self,
        ui: &mut Ui<'_>,
        view: &LibraryView<'_>,
    ) -> (f32, Option<FormEvent>) {
        let account = self.0.account.and_then(|id| view.library.get(id));
        let layout = FormLayout::narrow(ui);

        let mut contents = Contents {
            form: &mut self.0,
            layout,
        };

        let clicked = ui.flyout_footer(layout.footer_height, layout.head.left, |ui| {
            contents.show_buttons(ui)
        });

        let top = ui.cursor().y;
        let closes = contents.show_head(ui, view, account);
        let head_height = ui.cursor().y - top;

        // With large text there can be more of it than the menu has room for.
        let body = ScrollArea::vertical()
            .id_salt("tray form")
            .show(ui, |ui| {
                Frame::none()
                    .margin(layout.body)
                    .show(ui, |ui| contents.show_fields(ui, view))
            })
            .inner;

        // An open list has had its chance to use the keys by now.
        let is_submitted = body.inner || ui.input_mut().consume_key(Key::Enter);
        let is_cancelled = ui.input_mut().consume_key(Key::Escape);

        let event = is_cancelled
            .then_some(FormEvent::Close)
            .or(closes)
            .or(clicked)
            .or(is_submitted.then_some(FormEvent::Save));

        let height = head_height + body.response.rect.h + layout.footer_height;
        (height, event)
    }
}
