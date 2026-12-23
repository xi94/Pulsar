//! The window where people make a theme of their own.

use pgui::prelude::*;

use super::looks::{new_custom_theme, use_built_in_theme};
use crate::accounts::Account;
use crate::accounts::games::Game;
use crate::command::Commands;
use crate::look;
use crate::screens::library::{LibraryView, SampleAccounts, show_card_sample};
use crate::screens::rail::{self, RailView};
use crate::settings::{CustomTheme, Palette, Settings, ThemePart};

const PADDING: f32 = 20.0;
const COLUMN_GAP: f32 = 24.0;
const COLORS_WIDTH: f32 = 310.0;
const FIELD_HEIGHT: f32 = 34.0;

/// The colours that all others go with.
const MAIN_PARTS: [ThemePart; 3] = [ThemePart::Window, ThemePart::Text, ThemePart::Accent];

/// The other colours that can be chosen, by what they are for.
const GROUPS: [(&str, &[ThemePart]); 3] = [
    (
        "Surfaces",
        &[
            ThemePart::Panel,
            ThemePart::Card,
            ThemePart::Control,
            ThemePart::Field,
            ThemePart::Line,
        ],
    ),
    ("Quieter text", &[ThemePart::DimText, ThemePart::FaintText]),
    ("Messages", &[ThemePart::Success, ThemePart::Error]),
];

/// The window, which keeps what it shows until it has faded out.
#[derive(Debug, Default)]
pub(super) struct ThemeEditor {
    draft: Option<Draft>,
    is_open: bool,
}

/// The theme being made. Nothing else looks like it before it is saved.
#[derive(Debug)]
struct Draft {
    /// Its place in the user's list, or nothing for a new one.
    index: Option<usize>,

    theme: CustomTheme,

    /// What it was when the window opened, to tell whether anything changed.
    original: CustomTheme,

    /// Which of its two modes is being worked on.
    is_light: bool,

    /// Whether the window was about to close with changes in it.
    asks_to_discard: bool,
}

/// What a button in the window does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Choice {
    Save,
    Delete,
    Discard,
    KeepEditing,
}

impl ThemeEditor {
    /// Opens the window with a new theme that looks like the one in use.
    pub(super) fn create(&mut self, settings: &Settings) {
        self.open(None, new_custom_theme(settings), settings);
    }

    /// Opens the window with the theme in use, if it is one of the user's own.
    pub(super) fn edit(&mut self, settings: &Settings) {
        let themes = &settings.custom_themes;

        if let Some(theme) = themes.current() {
            self.open(themes.used, theme.clone(), settings);
        }
    }

    fn open(&mut self, index: Option<usize>, theme: CustomTheme, settings: &Settings) {
        self.is_open = true;
        self.draft = Some(Draft {
            index,
            original: theme.clone(),
            theme,
            is_light: look::is_light(settings),
            asks_to_discard: false,
        });
    }

    pub(super) fn close(&mut self) {
        self.is_open = false;
    }

    /// Shows the window while it is open or fading out. `settings` only change when it is saved.
    pub(super) fn show(
        &mut self,
        ui: &mut Ui<'_>,
        view: &LibraryView<'_>,
        settings: &mut Settings,
        samples: &mut SampleAccounts,
    ) {
        const WIDTH: f32 = 1040.0;

        let Some(draft) = &mut self.draft else {
            return;
        };

        let dialog = Modal::new("theme_editor")
            .width(WIDTH)
            .padding(0.0)
            .spacing(0.0)
            .growing()
            .show(ui, self.is_open, |ui| {
                let account = samples.ranked(view.library);
                draft.show(ui, view, account)
            });

        let Some(dialog) = dialog else {
            self.draft = None;
            return;
        };

        if !self.is_open {
            return;
        }

        match dialog.inner {
            Some(Choice::Save) => {
                draft.save(settings);
                self.is_open = false;
            }
            Some(Choice::Delete) => {
                draft.delete(settings);
                self.is_open = false;
            }
            Some(Choice::Discard) => self.is_open = false,
            Some(Choice::KeepEditing) => draft.asks_to_discard = false,
            None if dialog.close_requested => {
                // A slip of the mouse must not throw work away.
                draft.asks_to_discard = draft.has_changes();
                self.is_open = draft.asks_to_discard;
            }
            None => {}
        }
    }
}

impl Draft {
    fn has_changes(&self) -> bool {
        self.theme != self.original
    }

    /// Puts the theme into the user's list and in use.
    fn save(&self, settings: &mut Settings) {
        let theme = CustomTheme {
            name: self.theme.name.trim().to_owned(),
            ..self.theme.clone()
        };

        let is_light = look::is_light(settings);
        let list = &mut settings.custom_themes.list;
        let index = self.index.unwrap_or(list.len());

        if let Some(saved) = list.get_mut(index) {
            *saved = theme;
        } else {
            list.push(theme);
        }

        look::use_custom_theme(settings, index, is_light);
    }

    /// Takes the theme off the list. The one it is based on takes its place on screen.
    fn delete(&self, settings: &mut Settings) {
        let Some(index) = self.index else {
            return;
        };

        let is_light = look::is_light(settings);
        let base = self.original.palette(is_light).base;

        use_built_in_theme(settings, look::theme_kind(base).family(), is_light);
        settings.custom_themes.list.remove(index);
    }

    fn show(
        &mut self,
        ui: &mut Ui<'_>,
        view: &LibraryView<'_>,
        account: Option<&Account>,
    ) -> Option<Choice> {
        const FOOTER: f32 = 64.0;
        const GAP: f32 = 14.0;

        let body = Margin {
            left: PADDING,
            right: PADDING,
            top: 8.0,
            bottom: PADDING,
        };

        self.show_head(ui);

        ui.dialog_body(FOOTER, body, |ui| {
            let preview_width = ui.available_width() - COLUMN_GAP - COLORS_WIDTH;
            let columns = Layout::left_to_right()
                .with_cross_align(Align::Start)
                .with_spacing(COLUMN_GAP);

            ui.with_layout(columns, |ui| {
                ui.vertical(|ui| {
                    ui.set_spacing(GAP);
                    self.show_name_and_base(ui, preview_width);

                    let theme = look::palette_theme(self.theme.palette(self.is_light));
                    show_preview(ui, preview_width, theme, view, account);
                });

                ui.vertical(|ui| self.show_colors(ui));
            });
        });

        ui.dialog_footer(FOOTER, PADDING, |ui| self.show_buttons(ui))
    }

    fn show_head(&self, ui: &mut Ui<'_>) {
        const TITLE_GAP: f32 = 2.0;

        let margin = Margin {
            left: PADDING,
            right: PADDING,
            top: 18.0,
            bottom: 6.0,
        };

        let title = if self.index.is_some() {
            "Edit theme"
        } else {
            "New theme"
        };

        Frame::none().margin(margin).show(ui, |ui| {
            ui.set_spacing(TITLE_GAP);
            ui.add(Label::new(title).style(TextStyle::TitleStrong));

            let hint = "Only the preview changes until you save.";
            ui.add(Label::new(hint).style(TextStyle::Secondary).dim());
        });
    }

    fn show_name_and_base(&mut self, ui: &mut Ui<'_>, width: f32) {
        const GAP: f32 = 10.0;
        const NAME_MAX: usize = 32;

        ui.allocate_ui(Vec2::new(width, FIELD_HEIGHT), Layout::top_down(), |ui| {
            ui.columns(2, GAP, |column, ui| {
                if column == 0 {
                    let has_name = self.has_name();

                    TextEdit::new(&mut self.theme.name)
                        .id_salt("name")
                        .hint("Name")
                        .max_length(NAME_MAX)
                        .failed(!has_name)
                        .height(FIELD_HEIGHT)
                        .show(ui);
                } else {
                    self.show_base(ui);
                }
            });
        });
    }

    /// The theme that the other colours come from. Both modes start from the same one.
    fn show_base(&mut self, ui: &mut Ui<'_>) {
        let base = self.theme.palette(self.is_light).base;
        let before = look::theme_kind(base).family();
        let mut family = before;

        let families = ThemeFamily::ALL.map(|family| (family, look::family_name(family)));
        let choice = Dropdown::new("base", &mut family, families)
            .name("Based on")
            .width(ui.available_width())
            .height(FIELD_HEIGHT);

        ui.add(choice);

        if family != before {
            self.theme.dark.base = look::saved_theme(family.theme(false));
            self.theme.light.base = look::saved_theme(family.theme(true));
        }
    }

    fn show_colors(&mut self, ui: &mut Ui<'_>) {
        const GROUP_GAP: f32 = 12.0;
        const HINT_GAP: f32 = 2.0;

        let modes = [(false, "Dark"), (true, "Light")];

        ui.set_spacing(0.0);
        ui.add(Segmented::new("mode", &mut self.is_light, modes).fill_width());
        ui.add_space(GROUP_GAP);

        let palette = self.theme.palette_mut(self.is_light);
        let title_line = ui.ctx().line_height(TextStyle::SecondaryStrong);

        ui.row(title_line, |ui| {
            ui.add(Label::new("Main colors").style(TextStyle::SecondaryStrong));

            ui.with_layout(Layout::right_to_left(), |ui| {
                let undo = UndoButton::new(palette.is_changed());

                if ui.add(undo.tooltip("Reset all of these colors")).clicked() {
                    palette.reset_colors();
                }
            });
        });

        ui.add_space(HINT_GAP);

        let hint = "The rest goes with these until you pick it yourself.";
        ui.add(Label::new(hint).style(TextStyle::Caption).faint());
        show_parts(ui, palette, &MAIN_PARTS);

        for (title, parts) in GROUPS {
            ui.add_space(GROUP_GAP);
            ui.add(Label::new(title).style(TextStyle::SecondaryStrong));
            show_parts(ui, palette, parts);
        }
    }

    fn has_name(&self) -> bool {
        !self.theme.name.trim().is_empty()
    }

    /// Shows what can be done with the theme, or whether to throw the changes away after all.
    fn show_buttons(&self, ui: &mut Ui<'_>) -> Option<Choice> {
        const HEIGHT: f32 = 36.0;
        const GAP: f32 = 10.0;

        if self.asks_to_discard {
            let discard = Button::new("Discard changes").kind(ButtonKind::Danger);
            let buttons = vec![discard, Button::primary("Keep editing")];

            return match ui.button_row(HEIGHT, buttons) {
                Some(0) => Some(Choice::Discard),
                Some(_) => Some(Choice::KeepEditing),
                None => None,
            };
        }

        let across = Layout::left_to_right().with_spacing(GAP);
        ui.with_layout(across, |ui| {
            if self.index.is_some() {
                let delete = ConfirmButton::subtle("Delete", Icon::Trash).height(HEIGHT);
                if ui.add(delete).clicked() {
                    return Some(Choice::Delete);
                }
            }

            let can_save = self.has_name() && (self.index.is_none() || self.has_changes());
            let save = Button::primary("Save theme").enabled(can_save);

            match ui.button_row(HEIGHT, vec![Button::neutral("Cancel"), save]) {
                Some(0) => Some(Choice::Discard),
                Some(_) => Some(Choice::Save),
                None => None,
            }
        })
        .inner
    }
}

// ---- The colours ------------------------------------------------------------------------------

fn show_parts(ui: &mut Ui<'_>, palette: &mut Palette, parts: &[ThemePart]) {
    const COLUMNS: usize = 2;
    const COLUMN_GAP: f32 = 14.0;

    let theme = look::palette_theme(palette);

    for pair in parts.chunks(COLUMNS) {
        ui.columns(COLUMNS, COLUMN_GAP, |column, ui| {
            if let Some(&part) = pair.get(column) {
                show_color(ui, &theme, palette, part);
            }
        });
    }
}

/// One colour with its name, and the way back once it was changed.
fn show_color(ui: &mut Ui<'_>, theme: &Theme, palette: &mut Palette, part: ThemePart) {
    const HEIGHT: f32 = 34.0;
    const NAME_GAP: f32 = 12.0;

    let shown = look::theme_color(part).of(theme);
    let mut color = shown;

    ui.row(HEIGHT, |ui| {
        ui.set_spacing(NAME_GAP);

        // It opens away from the preview, which people watch while they pick.
        let picker = ColorPicker::new(part.id(), &mut color);
        ui.add(picker.opaque().from_left());

        ui.add(Label::new(part.label()).style(TextStyle::Secondary));

        ui.with_layout(Layout::right_to_left(), |ui| {
            let undo = UndoButton::new(palette.color(part).is_some());

            if ui.add(undo.tooltip("Back to the original")).clicked() {
                palette.set_color(part, None);
            }
        });
    });

    if color != shown {
        palette.set_color(part, Some(look::rgba(color)));
    }
}

// ---- The preview ------------------------------------------------------------------------------

/// A small Pulsar made of its real parts, which has every colour in it somewhere.
fn show_preview(
    ui: &mut Ui<'_>,
    width: f32,
    theme: Theme,
    view: &LibraryView<'_>,
    account: Option<&Account>,
) {
    const SIZE: Vec2 = Vec2::new(666.0, 470.0);
    const PAGE_MARGIN: f32 = 18.0;
    const TITLE_GAP: f32 = 12.0;
    const TOOLBAR_GAP: f32 = 14.0;

    let view = LibraryView {
        game: Game::League,
        ..*view
    };

    Preview::new(SIZE)
        .fit_width(width)
        .on_window(1.0)
        .theme(theme)
        .show(ui, |ui| {
            let games = view.settings.ordered_games();
            let strip = ui.cut(Side::Left, rail::WIDTH);
            let rail = RailView {
                games: &games,
                selected: view.game,
                art: view.art,
                top_margin: 0.0,
                games_top: strip.y + RAIL_GAMES_TOP,
                library_shown: 1.0,
                settings_shown: 0.0,
                update_summary: "",
            };

            // Nothing in a preview can be clicked, so there will be no commands.
            rail.show(
                &mut ui.child(strip, Layout::top_down()),
                &mut Commands::default(),
            );

            let page = Frame::none().margin(Margin::same(PAGE_MARGIN));
            page.show(ui, |ui| {
                ui.set_spacing(0.0);
                ui.display(view.game.title());
                ui.add_space(TITLE_GAP);
                show_sample_toolbar(ui);
                ui.add_space(TOOLBAR_GAP);
                show_sample_page(ui, &view, account);
            });
        });
}

/// How far down the games of the rail in the preview start.
const RAIL_GAMES_TOP: f32 = 64.0;

fn show_sample_toolbar(ui: &mut Ui<'_>) {
    const HEIGHT: f32 = 32.0;
    const GAP: f32 = 8.0;

    let add = Button::new("Add account").icon(Icon::Add).height(HEIGHT);
    let search_width = ui.available_width() - GAP - add.natural_width(ui);

    ui.row(HEIGHT, |ui| {
        ui.set_spacing(GAP);

        TextEdit::new(&mut String::new())
            .search()
            .look(visuals::FieldLook::Toolbar)
            .hint("Search accounts")
            .width(search_width)
            .height(HEIGHT)
            .show(ui);

        ui.add(add);
    });
}

/// An account next to some settings, a menu and messages.
fn show_sample_page(ui: &mut Ui<'_>, view: &LibraryView<'_>, account: Option<&Account>) {
    const GAP: f32 = 14.0;

    let side_by_side = Layout::left_to_right()
        .with_cross_align(Align::Start)
        .with_spacing(GAP);

    ui.with_layout(side_by_side, |ui| {
        if let Some(account) = account {
            show_card_sample(ui, view, account);
        }

        ui.vertical(|ui| {
            ui.set_spacing(GAP);
            show_sample_options(ui);
            show_sample_menu(ui);
            show_sample_messages(ui);
        });
    });
}

fn show_sample_options(ui: &mut Ui<'_>) {
    const EDGE: f32 = 0.06;
    const ROW: f32 = 28.0;
    const SLIDER_WIDTH: f32 = 130.0;
    const STRENGTH: f32 = 0.6;

    let panel = Frame::none()
        .fill(FrameFill::Solid(ui.theme().surface, EDGE))
        .margin(Margin::symmetric(14.0, 8.0));

    panel.show(ui, |ui| {
        ui.set_spacing(0.0);

        ui.row(ROW, |ui| {
            ui.label("Soft light");
            ui.with_layout(Layout::right_to_left(), |ui| ui.toggle(&mut true));
        });

        ui.add(Separator::default());

        ui.row(ROW, |ui| {
            ui.add(Label::new("Strength").style(TextStyle::Secondary).dim());

            ui.with_layout(Layout::right_to_left(), |ui| {
                ui.add(Slider::new(&mut { STRENGTH }, 0.0..=1.0).width(SLIDER_WIDTH));
            });
        });
    });
}

fn show_sample_menu(ui: &mut Ui<'_>) {
    Frame::popup().show(ui, |ui| {
        ui.set_spacing(0.0);

        ui.add(MenuItem::new("Edit").icon(Icon::Edit).shortcut("E"));
        ui.menu_separator();
        ui.add(MenuItem::new("Delete").icon(Icon::Trash).destructive());
    });
}

fn show_sample_messages(ui: &mut Ui<'_>) {
    const HEIGHT: f32 = 32.0;
    const BUTTONS: usize = 2;
    const BUTTON_GAP: f32 = 8.0;
    const LINE: f32 = 20.0;

    ui.columns(BUTTONS, BUTTON_GAP, |index, ui| {
        let button = if index == 0 {
            Button::neutral("Cancel")
        } else {
            Button::primary("Save")
        };

        ui.add(button.height(HEIGHT).fill_width());
    });

    ui.columns(BUTTONS, BUTTON_GAP, |index, ui| {
        ui.row(LINE, |ui| {
            ui.add(if index == 0 {
                Notice::success("Logged in")
            } else {
                Notice::alert("Wrong password")
            });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Rgba;

    const WINE: Rgba = Rgba([48, 12, 20, 255]);

    fn draft(editor: &mut ThemeEditor) -> &mut Draft {
        editor.draft.as_mut().expect("a theme to edit")
    }

    #[test]
    fn a_new_theme_is_only_used_once_it_is_saved() {
        let mut settings = Settings::default();
        let mut editor = ThemeEditor::default();
        editor.create(&settings);

        let draft = draft(&mut editor);
        draft.theme.dark.set_color(ThemePart::Window, Some(WINE));
        assert!(draft.has_changes());
        assert_eq!(settings, Settings::default());

        draft.save(&mut settings);
        assert_eq!(settings.custom_themes.used, Some(0));
        assert_eq!(look::theme(&settings).window, look::color(WINE));
    }

    #[test]
    fn editing_a_theme_changes_that_one_only() {
        let mut settings = Settings::default();
        let mut editor = ThemeEditor::default();

        for _ in 0..2 {
            editor.create(&settings);
            draft(&mut editor).save(&mut settings);
        }

        look::use_custom_theme(&mut settings, 0, false);
        editor.edit(&settings);
        draft(&mut editor).theme.name = " Wine ".to_owned();
        draft(&mut editor).save(&mut settings);

        let names = settings.custom_themes.list.iter().map(|theme| &*theme.name);
        assert_eq!(names.collect::<Vec<_>>(), ["Wine", "My theme 2"]);
    }

    #[test]
    fn a_deleted_theme_makes_way_for_the_one_it_was_based_on() {
        let mut settings = Settings::default();
        use_built_in_theme(&mut settings, ThemeFamily::Nord, true);

        let mut editor = ThemeEditor::default();
        editor.create(&settings);
        draft(&mut editor).save(&mut settings);

        editor.edit(&settings);
        draft(&mut editor).delete(&mut settings);

        assert_eq!(settings.custom_themes.list, []);
        assert_eq!(look::theme(&settings), *ThemeKind::NordLight.theme());
    }
}
