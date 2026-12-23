//! The tray menu while the vault is locked, which can open it without the window.

use pgui::prelude::*;
use zeroize::Zeroizing;

use super::TrayRequest;

/// Longer passwords than this are cut off, so a pasted document cannot stall the key derivation.
const PASSWORD_MAX: usize = 256;

/// The page, with what was typed on it.
#[derive(Debug, Default)]
pub(super) struct LockedPage {
    password: Zeroizing<String>,
    is_wrong: bool,
    shakes: bool,
}

impl LockedPage {
    pub(super) fn refuse(&mut self) {
        *self = Self {
            password: Zeroizing::default(),
            is_wrong: true,
            shakes: true,
        };
    }

    /// Shows the page in the space left. `is_checking` says whether a password is being checked, or
    /// is nothing if there is none to ask for. Returns how high the page would like to be.
    pub(super) fn show(
        &mut self,
        ui: &mut Ui<'_>,
        is_checking: Option<bool>,
    ) -> (f32, Option<TrayRequest>) {
        const INSET: f32 = 24.0;
        const HEADING_GAP: f32 = 12.0;

        let layout = Layout::top_down().with_spacing(0.0);
        let mut height = 0.0;
        let mut password = None;

        ui.centered_block("locked", INSET, layout, |ui| {
            ui.add(Label::new("Vault locked").style(TextStyle::TitleStrong));

            let caption = if is_checking.is_some() {
                "Enter your master password to see your accounts."
            } else {
                "Open Pulsar to choose a master password."
            };

            ui.add(Label::new(caption).style(TextStyle::Secondary).dim());

            if let Some(is_checking) = is_checking {
                ui.add_space(HEADING_GAP);
                password = self.show_password(ui, is_checking);
            }

            height = ui.min_rect().h + INSET * 2.0;
        });

        (height, password.map(TrayRequest::Unlock))
    }

    /// Returns the password once it was submitted.
    fn show_password(&mut self, ui: &mut Ui<'_>, is_checking: bool) -> Option<Zeroizing<String>> {
        const HEIGHT: f32 = 34.0;
        const PADDING: f32 = 11.0;
        const SUBMIT: f32 = 26.0;
        const SUBMIT_ICON: f32 = 15.0;
        const SUBMIT_RADIUS: f32 = 3.0;
        const HINT_GAP: f32 = 8.0;
        const HALF_TURN: f32 = 0.5;

        let shakes = std::mem::take(&mut self.shakes);
        let has_text = !self.password.is_empty();

        let field = ui.shaking("tray password", shakes, |ui| {
            let field = TextEdit::new(&mut self.password)
                .hint("Master password")
                .password(true)
                .holds_focus()
                .height(HEIGHT)
                .padding(PADDING)
                .max_length(PASSWORD_MAX)
                .failed(self.is_wrong)
                .trailing_margin((HEIGHT - SUBMIT) * 0.5);

            field.show_with(ui, SUBMIT, |ui| {
                // The arrow points back, so half a turn makes it point ahead.
                let submit = if is_checking {
                    IconButton::new(Icon::Update).busy(true)
                } else {
                    IconButton::new(Icon::ArrowBack).turned(HALF_TURN)
                };

                let submit = submit
                    .size(SUBMIT)
                    .icon_size(SUBMIT_ICON)
                    .radius(SUBMIT_RADIUS)
                    .keeps_focus();

                let submit = if has_text && !is_checking {
                    submit.fill(ui.style().accent)
                } else {
                    submit.kind(ButtonKind::Soft)
                };

                ui.add(submit).clicked()
            })
        });

        if field.response.changed() {
            self.is_wrong = false;
        }

        ui.add_space(HINT_GAP);
        let hint = if self.is_wrong {
            let color = ui.theme().error;
            Label::new("That password didn't unlock the vault").color(color)
        } else {
            Label::new("Enter to unlock").faint()
        };

        ui.add(hint.style(TextStyle::Secondary));

        let is_submitted = (field.submitted || field.inner) && has_text && !is_checking;
        is_submitted.then(|| std::mem::take(&mut self.password))
    }
}
