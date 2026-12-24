//! The parts that every account form is made of, from its head to its buttons.

use pgui::prelude::*;

use super::{AccountForm, Field, FieldStyle};
use crate::accounts::Account;
use crate::accounts::draft::Problem;
use crate::screens::library::{LibraryView, avatar};

/// The dimensions of a form's parts. The order they come in is the same everywhere.
#[derive(Debug, Clone, Copy)]
pub(in crate::screens) struct FormLayout {
    pub(in crate::screens) head: Margin,
    pub(in crate::screens) body: Margin,
    pub(in crate::screens) footer_height: f32,

    avatar: f32,
    avatar_gap: f32,

    fields: FieldStyle,
    field_gap: f32,
    tag_width: f32,
    region_width: f32,

    /// Whether the password comes under the username instead of beside it.
    is_stacked: bool,

    /// The space between two parts.
    section_gap: f32,

    button_height: f32,
}

impl FormLayout {
    /// For the dialog in the window.
    pub(in crate::screens) fn roomy(ui: &Ui<'_>) -> Self {
        const PADDING: f32 = 20.0;

        const FIELD_MIN: f32 = 36.0;
        const FIELD_ROOM: f32 = 16.0;
        const BUTTON_MIN: f32 = 32.0;
        const BUTTON_ROOM: f32 = 10.0;
        const FOOTER_MIN: f32 = 56.0;
        const FOOTER_ROOM: f32 = 34.0;

        let line = ui.ctx().line_height(TextStyle::Body);

        Self {
            head: Margin {
                left: PADDING,
                right: PADDING,
                top: 18.0,
                bottom: 16.0,
            },
            body: Margin {
                left: PADDING,
                right: PADDING,
                top: 18.0,
                bottom: 20.0,
            },
            footer_height: (line + FOOTER_ROOM).max(FOOTER_MIN),

            avatar: 40.0,
            avatar_gap: 16.0,

            fields: FieldStyle {
                height: (line + FIELD_ROOM).max(FIELD_MIN),
                has_low_tiles: false,
            },
            field_gap: 10.0,
            tag_width: 96.0,
            region_width: 108.0,
            is_stacked: false,

            section_gap: 18.0,
            button_height: (line + BUTTON_ROOM).max(BUTTON_MIN),
        }
    }

    /// For the narrow page in the tray menu.
    pub(in crate::screens) fn narrow(ui: &Ui<'_>) -> Self {
        const PADDING: f32 = 14.0;

        const FIELD_MIN: f32 = 32.0;
        const FIELD_ROOM: f32 = 12.0;
        const BUTTON_MIN: f32 = 28.0;
        const BUTTON_ROOM: f32 = 8.0;
        const FOOTER_MIN: f32 = 46.0;
        const FOOTER_ROOM: f32 = 26.0;

        let line = ui.ctx().line_height(TextStyle::Body);

        Self {
            head: Margin {
                left: PADDING,
                right: PADDING,
                top: 12.0,
                bottom: 11.0,
            },
            body: Margin {
                left: PADDING,
                right: PADDING,
                top: 12.0,
                bottom: 14.0,
            },
            footer_height: (line + FOOTER_ROOM).max(FOOTER_MIN),

            avatar: 36.0,
            avatar_gap: 12.0,

            fields: FieldStyle {
                height: (line + FIELD_ROOM).max(FIELD_MIN),
                has_low_tiles: true,
            },
            field_gap: 6.0,
            tag_width: 82.0,
            region_width: 92.0,
            is_stacked: true,

            section_gap: 13.0,
            button_height: (line + BUTTON_ROOM).max(BUTTON_MIN),
        }
    }
}

/// The user's action in a form this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::screens) enum FormEvent {
    Save,
    Delete,
    Close,
}

/// A form in the layout of the place that shows it.
pub(in crate::screens) struct Contents<'a> {
    pub(in crate::screens) form: &'a mut AccountForm,
    pub(in crate::screens) layout: FormLayout,
}

impl Contents<'_> {
    /// Shows whose account it is, with a button that closes the form.
    pub(in crate::screens) fn show_head(
        &self,
        ui: &mut Ui<'_>,
        view: &LibraryView<'_>,
        account: Option<&Account>,
    ) -> Option<FormEvent> {
        const CLOSE: f32 = 32.0;
        const CLOSE_ICON: f32 = 18.0;

        let FormLayout {
            head,
            avatar: size,
            avatar_gap,
            ..
        } = self.layout;

        let title = if account.is_some() {
            "Edit account"
        } else {
            "New account"
        };

        let text = TitleBlock::new(title, identity(account).style(TextStyle::Secondary));
        let shown_avatar = account.map(|_| avatar(view, account, size));
        let columns = if shown_avatar.is_some() {
            size + avatar_gap
        } else {
            0.0
        };

        let shown = Frame::none().margin(head).show(ui, |ui| {
            let width = ui.available_width() - columns - avatar_gap - CLOSE;
            let height = text.height(ui, width).max(size);

            ui.row(height, |ui| {
                ui.set_spacing(avatar_gap);
                let mut close_place = ui.cut(Side::Right, CLOSE);
                close_place.h = CLOSE;

                if let Some(avatar) = shown_avatar {
                    ui.add(avatar);
                }

                text.show(ui, width);

                let close = IconButton::new(Icon::Close)
                    .size(CLOSE)
                    .icon_size(CLOSE_ICON)
                    .radius(ui.style().radii.control)
                    .tint(ui.theme().text_dim);

                ui.put(close_place, close).clicked()
            })
            .inner
        });

        ui.add(Separator::default().spacing(1.0));
        shown.inner.then_some(FormEvent::Close)
    }

    /// Shows the fields. Returns whether Enter was pressed in one of them.
    pub(in crate::screens) fn show_fields(
        &mut self,
        ui: &mut Ui<'_>,
        view: &LibraryView<'_>,
    ) -> bool {
        let section_gap = self.layout.section_gap;

        ui.set_spacing(0.0);
        let mut is_submitted = self.show_sign_in(ui);

        if self.form.asks_for_riot_id {
            ui.add_space(section_gap);
            is_submitted |= self.show_riot_id(ui);
        }

        ui.add_space(section_gap);
        show_label(ui, "Note", Aside::Nothing);
        is_submitted |= self.show_field(ui, Field::Note);

        ui.add_space(section_gap);
        self.show_games(ui, view);

        is_submitted
    }

    fn show_sign_in(&mut self, ui: &mut Ui<'_>) -> bool {
        if self.layout.is_stacked {
            let username = self.show_username(ui);
            ui.add_space(self.layout.section_gap);

            return self.show_password(ui) || username;
        }

        let mut is_submitted = false;
        ui.columns(2, self.layout.field_gap, |column, ui| {
            ui.set_spacing(0.0);
            is_submitted |= if column == 0 {
                self.show_username(ui)
            } else {
                self.show_password(ui)
            };
        });

        is_submitted
    }

    fn show_username(&mut self, ui: &mut Ui<'_>) -> bool {
        let aside = match self.form.message(&[Problem::NoUsername]) {
            Some(message) => Aside::Problem(message),
            None => Aside::Nothing,
        };

        show_label(ui, "Username", aside);
        self.show_field(ui, Field::Username)
    }

    fn show_password(&mut self, ui: &mut Ui<'_>) -> bool {
        let aside = match self.form.message(&[Problem::NoPassword]) {
            Some(message) => Aside::Problem(message),
            None if self.form.has_caps_lock(ui) => Aside::CapsLock,
            None => Aside::Nothing,
        };

        show_label(ui, "Password", aside);
        self.show_field(ui, Field::Password)
    }

    fn show_riot_id(&mut self, ui: &mut Ui<'_>) -> bool {
        let FormLayout {
            fields, field_gap, ..
        } = self.layout;

        // A tag is always short, so its field has room for all of it.
        let tag = self.form.text_edit(Field::RiotTag, fields);
        let tag_width = (self.layout.tag_width * ui.ctx().text_scale())
            .round()
            .max(tag.natural_width(ui));

        let mut region = self.form.region();
        let region = self.form.region_field(&mut region, fields);
        let region_width = region.natural_width(ui).max(self.layout.region_width);

        let aside = match self.form.message(&[Problem::BadRiotId, Problem::NoRegion]) {
            Some(message) => Aside::Problem(message),
            None => Aside::Hint("Optional, for the rank and profile icon"),
        };

        show_label(ui, "Riot ID", aside);

        let row = ui
            .available_rect()
            .with_size(ui.available_width(), fields.height);

        ui.row(fields.height, |ui| {
            ui.set_spacing(field_gap);

            let beside = tag_width + field_gap + region_width;
            let name_width = ui.width_beside(f32::INFINITY, 0.0, beside);

            let mut show_part = |ui: &mut Ui<'_>, field, width| {
                let size = Vec2::new(width, fields.height);
                ui.allocate_ui(size, Layout::top_down(), |ui| self.show_field(ui, field))
                    .inner
            };

            let name = show_part(ui, Field::RiotName, name_width);
            let tag = show_part(ui, Field::RiotTag, tag_width);

            self.form.show_region(ui, region_width, row, fields);

            name || tag
        })
        .inner
    }

    fn show_games(&mut self, ui: &mut Ui<'_>, view: &LibraryView<'_>) {
        show_label(ui, "Show in", Aside::Nothing);
        self.form
            .show_games(ui, view.settings, view.art, self.layout.fields);
    }

    fn show_field(&mut self, ui: &mut Ui<'_>, field: Field) -> bool {
        self.form.show_field(ui, field, self.layout.fields)
    }

    /// Shows the buttons across the whole footer. Deleting has to be confirmed, and keeps away from
    /// the two that close the form.
    pub(in crate::screens) fn show_buttons(&self, ui: &mut Ui<'_>) -> Option<FormEvent> {
        const GAP: f32 = 10.0;

        let is_new = self.form.account.is_none();
        let can_try = self.form.has_changes() && !self.form.shows(Problem::NoRegion);
        let height = self.layout.button_height;

        let across = Layout::left_to_right().with_spacing(GAP);
        ui.with_layout(across, |ui| {
            if !is_new {
                let delete = ConfirmButton::subtle("Delete", Icon::Trash).height(height);
                if ui.add(delete).clicked() {
                    return Some(FormEvent::Delete);
                }
            }

            let save = Button::primary(if is_new { "Add account" } else { "Save" });
            let buttons = vec![Button::neutral("Cancel"), save.enabled(can_try)];

            match ui.button_row(height, buttons) {
                Some(0) => Some(FormEvent::Close),
                Some(_) => Some(FormEvent::Save),
                None => None,
            }
        })
        .inner
    }
}

/// The text at the right end of a label.
#[derive(Debug, Clone, Copy)]
enum Aside {
    Nothing,
    Hint(&'static str),
    Problem(&'static str),
    CapsLock,
}

/// Says whose account it is.
fn identity(account: Option<&Account>) -> Label {
    match account {
        Some(account) if !account.riot_id.is_empty() && !account.region.is_empty() => {
            Label::new(format!("{} · {}", account.riot_id, account.region)).dim()
        }
        Some(account) if !account.riot_id.is_empty() => Label::new(account.riot_id.as_str()).dim(),
        Some(_) => Label::new("No Riot ID").faint(),
        None => Label::new("Your Riot sign-in, and where it shows up").faint(),
    }
}

/// The name of a field or a group of them, with something to say about it at the other end.
fn show_label(ui: &mut Ui<'_>, title: &str, aside: Aside) {
    const STYLE: TextStyle = TextStyle::Caption;
    const GAP: f32 = 6.0;

    let label = FieldLabel::new(title);
    let label = match aside {
        Aside::Nothing => label,
        Aside::Hint(text) => label.remark(Label::new(text).style(STYLE).faint()),
        Aside::Problem(text) => label.remark(Notice::alert(text).style(STYLE)),
        Aside::CapsLock => label.remark(Notice::caps_lock("Caps Lock is on").style(STYLE)),
    };

    ui.add(label);
    ui.add_space(GAP);
}
