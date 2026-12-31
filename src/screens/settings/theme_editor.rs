//! The window where people make a theme of their own.

use pgui::prelude::*;

use super::theme_preview::{PreviewScene, ShownTheme, ThemePreview};
use crate::command::{Command, Commands, SharePlace};
use crate::screens::library::{LibraryView, SampleAccounts};
use crate::settings::{CustomTheme, Palette, Settings};

const PADDING: f32 = 20.0;
const COLUMN_GAP: f32 = 24.0;
const FIELD_HEIGHT: f32 = 34.0;

/// The colours that all others go with.
const MAIN_PARTS: [ThemeColor; 3] = [ThemeColor::Window, ThemeColor::Text, ThemeColor::Accent];

/// The other colours that can be chosen, by what they are for.
const GROUPS: [(&str, &[ThemeColor]); 2] = [
    (
        "Surfaces",
        &[
            ThemeColor::Panel,
            ThemeColor::Popup,
            ThemeColor::Control,
            ThemeColor::Field,
            ThemeColor::Line,
        ],
    ),
    (
        "Quieter text and messages",
        &[
            ThemeColor::DimText,
            ThemeColor::FaintText,
            ThemeColor::Success,
            ThemeColor::Error,
        ],
    ),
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

    /// The theme when the window opened, to tell whether anything changed.
    original: CustomTheme,

    /// Which of its two modes is being worked on.
    is_light: bool,

    /// Whether the window was about to close with changes in it.
    asks_to_discard: bool,

    preview: ThemePreview,
}

/// The action of a button in the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EditorAction {
    Save,
    Delete,
    Discard,
    KeepEditing,
}

impl ThemeEditor {
    /// Opens the window with a new theme that looks like the one in use.
    pub(super) fn create(&mut self, settings: &Settings) {
        self.open(None, settings.new_custom_theme(), settings);
    }

    /// Opens the window with the theme in use, if it is one of the user's own.
    pub(super) fn edit(&mut self, settings: &Settings) {
        let themes = &settings.custom_themes;

        if let Some(theme) = themes.current() {
            self.open(themes.used_index(), theme.clone(), settings);
        }
    }

    /// Shows a theme that somebody shared. It takes the place of the colours in an open window,
    /// where it can still be discarded, and is a new theme otherwise.
    pub(super) fn import(&mut self, theme: CustomTheme, settings: &Settings) {
        if self.is_open
            && let Some(draft) = &mut self.draft
        {
            let file = std::mem::take(&mut draft.theme.file);
            draft.theme = CustomTheme { file, ..theme };
            draft.asks_to_discard = false;
        } else {
            let name = settings.custom_themes.free_name(&theme.name);
            self.open(None, CustomTheme { name, ..theme }, settings);
        }
    }

    fn open(&mut self, index: Option<usize>, theme: CustomTheme, settings: &Settings) {
        self.is_open = true;
        self.draft = Some(Draft {
            index,
            original: theme.clone(),
            theme,
            is_light: settings.is_light(),
            asks_to_discard: false,
            preview: ThemePreview::default(),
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
        commands: &mut Commands,
    ) {
        const WIDTH: f32 = 1040.0;

        let Some(draft) = &mut self.draft else {
            return;
        };

        let dialog = Modal::new()
            .width(WIDTH)
            .padding(0.0)
            .spacing(0.0)
            .growing()
            .show(ui, self.is_open, |ui| {
                draft.show(ui, view, samples, commands)
            });

        let Some(dialog) = dialog else {
            self.draft = None;
            return;
        };

        if !self.is_open {
            return;
        }

        match dialog.inner {
            Some(EditorAction::Save) => {
                draft.save(settings);
                self.is_open = false;
            }
            Some(EditorAction::Delete) => {
                draft.delete(settings);
                self.is_open = false;
            }
            Some(EditorAction::Discard) => self.is_open = false,
            Some(EditorAction::KeepEditing) => draft.asks_to_discard = false,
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

        let is_light = settings.is_light();
        let themes = &mut settings.custom_themes;

        let index = if let Some(index) = self.index {
            themes.replace(index, theme);
            index
        } else {
            themes.add(theme)
        };

        settings.use_custom_theme(index, is_light);
    }

    /// Takes the theme off the list. The one it is based on takes its place on screen.
    fn delete(&self, settings: &mut Settings) {
        let Some(index) = self.index else {
            return;
        };

        let is_light = settings.is_light();
        let base = self.original.palette(is_light).base;

        settings.use_built_in_theme(base.family(), is_light);
        settings.custom_themes.remove(index);
    }

    fn show(
        &mut self,
        ui: &mut Ui<'_>,
        view: &LibraryView<'_>,
        samples: &mut SampleAccounts,
        commands: &mut Commands,
    ) -> Option<EditorAction> {
        const FOOTER: f32 = 64.0;
        const MIN_PREVIEW: f32 = 200.0;
        const GAP: f32 = 14.0;

        let body = Margin {
            left: PADDING,
            right: PADDING,
            top: 8.0,
            bottom: PADDING,
        };

        self.show_head(ui, commands);

        ui.dialog_body(FOOTER, body, |ui| {
            let colors = self.colors_width(ui);

            ui.beside_column(MIN_PREVIEW, colors, COLUMN_GAP, |ui, preview_width| {
                ui.vertical(|ui| {
                    ui.set_spacing(GAP);
                    self.show_scene_and_mode(ui, preview_width);

                    let shown = ShownTheme {
                        name: &self.theme.name,
                        is_light: self.is_light,
                        colors: self.theme.palette(self.is_light).theme(),
                    };

                    self.preview.show(ui, preview_width, &shown, view, samples);
                });

                ui.vertical(|ui| self.show_colors(ui));
            });
        });

        ui.dialog_footer(FOOTER, PADDING, |ui| self.show_buttons(ui))
    }

    fn show_head(&self, ui: &mut Ui<'_>, commands: &mut Commands) {
        const MIN_HEIGHT: f32 = 40.0;
        const TEXT_SHARE: f32 = 0.5;
        const GAP: f32 = 8.0;

        let margin = Margin {
            left: PADDING,
            right: PADDING,
            top: 18.0,
            bottom: 8.0,
        };

        let title = if self.index.is_some() {
            "Edit theme"
        } else {
            "New theme"
        };

        let text = TitleBlock::new(title, self.hint());

        Frame::none().margin(margin).show(ui, |ui| {
            let width = ui.available_width() * TEXT_SHARE;
            let height = text.height(ui, width).max(MIN_HEIGHT);

            ui.row(height, |ui| {
                text.show(ui, width);

                let buttons = Layout::right_to_left().with_spacing(GAP);
                ui.with_layout(buttons, |ui| self.show_sharing(ui, commands));
            });
        });
    }

    /// The line below the title. A warning takes the place of the hint, so that nothing moves while
    /// a colour is being picked.
    fn hint(&self) -> Remark {
        if is_readable(&self.theme.palette(self.is_light).theme()) {
            let hint = "Only the preview changes until you save.";
            Label::new(hint).style(TextStyle::Secondary).dim().into()
        } else {
            let warning = "The text is hard to read on this background.";
            Notice::alert(warning).style(TextStyle::Secondary).into()
        }
    }

    /// The buttons for giving the theme to others and for taking one from them.
    fn show_sharing(&self, ui: &mut Ui<'_>, commands: &mut Commands) {
        let export = [
            (Icon::File, "Save as a file", SharePlace::File),
            (Icon::Copy, "Copy as text", SharePlace::Clipboard),
        ];

        if let Some(place) = show_share_menu(ui, "Export", Icon::Open, export) {
            commands.push(Command::ExportTheme(Box::new(self.theme.clone()), place));
        }

        let import = [
            (Icon::FolderOpen, "Open a file", SharePlace::File),
            (Icon::Copy, "Paste copied text", SharePlace::Clipboard),
        ];

        if let Some(place) = show_share_menu(ui, "Import", Icon::Download, import) {
            commands.push(Command::ImportTheme(place));
        }
    }

    /// Shows the lists for the previewed page and the theme's mode.
    fn show_scene_and_mode(&mut self, ui: &mut Ui<'_>, width: f32) {
        let modes = [(false, "Dark"), (true, "Light")];
        let across = Layout::left_to_right();

        ui.allocate_ui(Vec2::new(width, FIELD_HEIGHT), across, |ui| {
            let scenes = PreviewScene::ALL;
            ui.add(Dropdown::new(&mut self.preview.scene, scenes).name("Preview"));

            ui.with_layout(Layout::right_to_left(), |ui| {
                ui.add(Dropdown::new(&mut self.is_light, modes).name("Mode"));
            });
        });
    }

    fn show_name(&mut self, ui: &mut Ui<'_>) {
        let has_name = self.has_name();

        TextEdit::new(&mut self.theme.name)
            .id_salt("name")
            .hint("Name")
            .max_length(CustomTheme::MAX_NAME)
            .failed(!has_name)
            .height(FIELD_HEIGHT)
            .show(ui);
    }

    /// The theme that the other colours come from. Both modes start from the same one.
    fn show_base(&mut self, ui: &mut Ui<'_>) {
        let before = self.theme.palette(self.is_light).base.family();
        let mut family = before;

        ui.add(base_choice(&mut family).width(ui.available_width()));

        if family != before {
            self.theme.dark.base = family.theme(false);
            self.theme.light.base = family.theme(true);
        }
    }

    /// The width that the colours need for their longest names.
    fn colors_width(&self, ui: &Ui<'_>) -> f32 {
        const MIN_WIDTH: f32 = 310.0;

        let mut family = self.theme.palette(self.is_light).base.family();
        let base = base_choice(&mut family).widest_width(ui);

        MAIN_PARTS
            .iter()
            .chain(GROUPS.iter().flat_map(|(_, parts)| *parts))
            .map(|part| color_row_width(ui, part.label()))
            .fold(base.max(MIN_WIDTH), f32::max)
    }

    fn show_colors(&mut self, ui: &mut Ui<'_>) {
        const FIELD_GAP: f32 = 8.0;
        const GROUP_GAP: f32 = 10.0;
        const TITLE_GAP: f32 = 2.0;

        ui.set_spacing(0.0);
        self.show_name(ui);
        ui.add_space(FIELD_GAP);
        self.show_base(ui);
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

        ui.add_space(TITLE_GAP);
        show_parts(ui, palette, &MAIN_PARTS);

        for (title, parts) in GROUPS {
            ui.add_space(GROUP_GAP);
            ui.add(Label::new(title).style(TextStyle::SecondaryStrong).wrap());
            ui.add_space(TITLE_GAP);
            show_parts(ui, palette, parts);
        }
    }

    fn has_name(&self) -> bool {
        !self.theme.name.trim().is_empty()
    }

    /// Shows what can be done with the theme, or whether to throw the changes away after all.
    fn show_buttons(&self, ui: &mut Ui<'_>) -> Option<EditorAction> {
        const HEIGHT: f32 = 36.0;
        const GAP: f32 = 10.0;

        if self.asks_to_discard {
            let discard = Button::new("Discard changes").kind(ButtonKind::Danger);
            let buttons = vec![discard, Button::primary("Keep editing")];

            return match ui.button_row(HEIGHT, buttons) {
                Some(0) => Some(EditorAction::Discard),
                Some(_) => Some(EditorAction::KeepEditing),
                None => None,
            };
        }

        let across = Layout::left_to_right().with_spacing(GAP);
        ui.with_layout(across, |ui| {
            if self.index.is_some() {
                let delete = ConfirmButton::subtle("Delete", Icon::Trash).height(HEIGHT);
                if ui.add(delete).clicked() {
                    return Some(EditorAction::Delete);
                }
            }

            let can_save = self.has_name() && (self.index.is_none() || self.has_changes());
            let save = Button::primary("Save theme").enabled(can_save);

            match ui.button_row(HEIGHT, vec![Button::neutral("Cancel"), save]) {
                Some(0) => Some(EditorAction::Discard),
                Some(_) => Some(EditorAction::Save),
                None => None,
            }
        })
        .inner
    }
}

// ---- The colours --------------------------------------------------------------------------------

/// The space between the parts of a colour's row.
const COLOR_GAP: f32 = 10.0;

fn base_choice(family: &mut ThemeFamily) -> Dropdown<'_, ThemeFamily> {
    Dropdown::new(family, ThemeFamily::ALL)
        .name("Based on")
        .height(FIELD_HEIGHT)
}

/// The width that a colour called `label` needs for everything in its row.
fn color_row_width(ui: &Ui<'_>, label: &str) -> f32 {
    const WIDEST_CODE: &str = "#DDDDDD";

    let label = ui.ctx().text_width(TextStyle::Secondary, label);
    let code = ui.ctx().text_width(TextStyle::Caption, WIDEST_CODE);

    (ColorPicker::SIZE + label + UndoButton::SIZE + code + COLOR_GAP * 3.0).ceil()
}

fn show_parts(ui: &mut Ui<'_>, palette: &mut Palette, parts: &[ThemeColor]) {
    let theme = palette.theme();

    for &part in parts {
        show_color(ui, &theme, palette, part);
    }
}

/// One colour with its name and its code, and the way back once it was changed.
fn show_color(ui: &mut Ui<'_>, theme: &Theme, palette: &mut Palette, part: ThemeColor) {
    const HEIGHT: f32 = 30.0;

    let shown = part.of(theme);
    let mut color = shown;

    ui.row(HEIGHT, |ui| {
        ui.set_spacing(COLOR_GAP);

        // It opens away from the preview, which people watch while they pick.
        let picker = ColorPicker::new(&mut color).opaque().from_left();
        ui.push_id(part.id(), |ui| ui.add(picker));
        ui.add(Label::new(part.label()).style(TextStyle::Secondary));

        ui.with_layout(Layout::right_to_left(), |ui| {
            let Color { r, g, b, .. } = shown;
            let code = Label::new(format!("#{r:02X}{g:02X}{b:02X}")).style(TextStyle::Caption);
            ui.add(code.faint());

            let undo = UndoButton::new(palette.color(part).is_some());
            if ui.add(undo.tooltip("Back to the original")).clicked() {
                palette.set_color(part, None);
            }
        });
    });

    if color != shown {
        palette.set_color(part, Some(color.into()));
    }
}

/// Whether the main text can be told from what is behind it.
fn is_readable(theme: &Theme) -> bool {
    const LEAST_CONTRAST: f32 = 3.0;

    [theme.window, theme.popup]
        .into_iter()
        .all(|background| theme.text.contrast_with(background) >= LEAST_CONTRAST)
}

// ---- Sharing ------------------------------------------------------------------------------------

/// A button with a menu of places. Returns the one that was chosen.
#[track_caller]
fn show_share_menu(
    ui: &mut Ui<'_>,
    label: &str,
    icon: Icon,
    places: [(Icon, &str, SharePlace); 2],
) -> Option<SharePlace> {
    const HEIGHT: f32 = 32.0;

    let button = ui.add(Button::new(label).icon(icon).height(HEIGHT));
    let menu = button.id.with("menu");
    if button.clicked() {
        ui.ctx_mut().toggle_popup(menu);
    }

    let mut chosen = None;
    Popup::below(menu, button.rect).show(ui, |ui| {
        ui.set_spacing(0.0);

        for (icon, name, place) in places {
            if ui.menu_item_with_icon(icon, name).clicked() {
                chosen = Some(place);
            }
        }
    });

    chosen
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
        draft.theme.dark.set_color(ThemeColor::Window, Some(WINE));
        assert!(draft.has_changes());
        assert_eq!(settings, Settings::default());

        draft.save(&mut settings);
        assert_eq!(settings.custom_themes.used_index(), Some(0));
        assert_eq!(settings.current_theme().window, Color::from(WINE));
    }

    #[test]
    fn an_imported_theme_changes_nothing_before_it_is_saved() {
        let mut settings = Settings::default();
        let mut editor = ThemeEditor::default();
        let shared = CustomTheme {
            name: "Shared".to_owned(),
            ..CustomTheme::default()
        };

        editor.import(shared.clone(), &settings);
        assert_eq!(settings, Settings::default());
        draft(&mut editor).save(&mut settings);

        // In an open window it takes the place of what is being edited.
        editor.edit(&settings);
        draft(&mut editor).theme.name = "Mine".to_owned();
        editor.import(shared, &settings);
        draft(&mut editor).save(&mut settings);

        assert_eq!(settings.custom_themes.list().len(), 1);
        assert_eq!(settings.custom_themes.list()[0].name, "Shared");
    }

    #[test]
    fn text_that_looks_like_its_background_is_noticed() {
        for &kind in ThemeKind::ALL {
            assert!(is_readable(kind.theme()), "{kind:?}");
        }

        let mut palette = Palette::new(ThemeKind::Dark);
        palette.set_color(ThemeColor::Text, Some(WINE));
        assert!(!is_readable(&palette.theme()));
    }

    #[test]
    fn editing_a_theme_changes_that_one_only() {
        let mut settings = Settings::default();
        let mut editor = ThemeEditor::default();

        for _ in 0..2 {
            editor.create(&settings);
            draft(&mut editor).save(&mut settings);
        }

        settings.use_custom_theme(0, false);
        editor.edit(&settings);
        draft(&mut editor).theme.name = " Wine ".to_owned();
        draft(&mut editor).save(&mut settings);

        let names = settings
            .custom_themes
            .list()
            .iter()
            .map(|theme| &*theme.name);

        assert_eq!(names.collect::<Vec<_>>(), ["Wine", "My theme 2"]);
    }

    #[test]
    fn a_deleted_theme_makes_way_for_the_one_it_was_based_on() {
        let mut settings = Settings::default();
        settings.use_built_in_theme(ThemeFamily::Nord, true);

        let mut editor = ThemeEditor::default();
        editor.create(&settings);
        draft(&mut editor).save(&mut settings);

        editor.edit(&settings);
        draft(&mut editor).delete(&mut settings);

        assert_eq!(settings.custom_themes.list(), []);
        assert_eq!(settings.current_theme(), *ThemeKind::NordLight.theme());
    }
}
