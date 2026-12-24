//! The settings page: a list of sections with a search on the left, and the options on the right.
//!
//! Every [`Section`] has a module of its own.

mod accounts;
mod app;
mod appearance;
mod background;
mod banner_editor;
mod security;
mod theme_editor;
mod theme_preview;

use pgui::GraphicsApi;
use pgui::prelude::*;

use self::banner_editor::BannerEditor;
use self::theme_editor::ThemeEditor;
use super::library::{LibraryView, SampleAccounts};
use crate::command::{Command, Commands};
use crate::settings::{CustomTheme, Settings};

const NAV_MIN_WIDTH: f32 = 236.0;
const NAV_MAX_SHARE: f32 = 0.5;
const NAV_MARGIN: Margin = Margin {
    left: 16.0,
    right: 12.0,
    top: 18.0,
    bottom: 16.0,
};

const NAV_GAP: f32 = 12.0;

/// The height of rows with buttons in them.
const TOOL_HEIGHT: f32 = 30.0;

/// The contents of the page besides the settings themselves.
pub(crate) struct SettingsView<'a> {
    pub(crate) library: LibraryView<'a>,

    /// The graphics API that draws the window.
    pub(crate) graphics: GraphicsApi,

    /// The graphics API that the settings asked for when Pulsar started.
    pub(crate) wanted_graphics: GraphicsApi,

    /// Whether Pulsar starts with the system, where it can.
    pub(crate) starts_with_system: Option<bool>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
enum Section {
    #[default]
    Appearance,
    Background,
    Accounts,
    Security,
    App,
}

impl Section {
    const ALL: [Self; 5] = [
        Self::Appearance,
        Self::Background,
        Self::Accounts,
        Self::Security,
        Self::App,
    ];

    const fn name(self) -> &'static str {
        match self {
            Self::Appearance => "Appearance",
            Self::Background => "Background",
            Self::Accounts => "Accounts and login",
            Self::Security => "Privacy and security",
            Self::App => "App",
        }
    }

    const fn blurb(self) -> &'static str {
        match self {
            Self::Appearance => "Theme, text, cursor, glass and motion for all of Pulsar.",
            Self::Background => {
                "What sits behind your games: pattern, light, grain, weather and banners."
            }
            Self::Accounts => "Ranks, new accounts, and how Pulsar signs you in.",
            Self::Security => "The vault, auto-lock and what others can see.",
            Self::App => "Startup, closing, the renderer, troubleshooting and updates.",
        }
    }

    const fn icon(self) -> Icon {
        match self {
            Self::Appearance => Icon::Eye,
            Self::Background => Icon::Image,
            Self::Accounts => Icon::Account,
            Self::Security => Icon::Lock,
            Self::App => Icon::Settings,
        }
    }

    /// The section `offset` places further down, starting over at the ends.
    fn stepped(self, offset: isize) -> Self {
        let count = Self::ALL.len() as isize;
        let position = Self::ALL.iter().position(|&section| section == self);
        let next = (position.unwrap_or(0) as isize + offset).rem_euclid(count);

        Self::ALL[next as usize]
    }
}

/// The page, with everything about it that is not saved.
#[derive(Debug, Default)]
pub(crate) struct SettingsScreen {
    section: Section,
    query: String,

    /// Whether the search takes the keyboard in the next frame.
    wants_search: bool,
    samples: SampleAccounts,
    banner_editor: BannerEditor,
    theme_editor: ThemeEditor,
}

/// The data a section needs to show its options.
struct Options<'a, 'v> {
    view: &'a SettingsView<'v>,
    settings: &'a mut Settings,
    defaults: Settings,
    samples: &'a mut SampleAccounts,
    banner_editor: &'a mut BannerEditor,
    theme_editor: &'a mut ThemeEditor,
    commands: &'a mut Commands,
}

impl SettingsScreen {
    /// Starts without a search, for a page that is opened again.
    pub(crate) fn open(&mut self) {
        self.query.clear();
        self.banner_editor.close();
        self.theme_editor.close();
    }

    /// Opens the theme editor with a theme that somebody shared.
    pub(crate) fn import_theme(&mut self, theme: CustomTheme, settings: &Settings) {
        self.theme_editor.import(theme, settings);
    }

    /// Shows the page in the space of `ui`. Changes go into `settings` right away.
    pub(crate) fn show(
        &mut self,
        ui: &mut Ui<'_>,
        view: &SettingsView<'_>,
        settings: &mut Settings,
        commands: &mut Commands,
    ) {
        // These lie over the page, but come first so they get the keys before the page does.
        self.banner_editor
            .show(ui, &view.library, settings, commands);

        self.theme_editor
            .show(ui, &view.library, settings, &mut self.samples, commands);

        self.take_shortcuts(ui);
        self.show_nav(ui, commands);
        self.show_options(ui, view, settings, commands);

        // Popups and fields have had their chance to use the key by now.
        if ui.is_interactive() && ui.input_mut().consume_key(Key::Escape) {
            self.step_back(ui.ctx_mut(), commands);
        }
    }

    fn take_shortcuts(&mut self, ui: &mut Ui<'_>) {
        if !ui.is_interactive() {
            return;
        }

        if ui.input_mut().consume_shortcut(Key::Letter('f')) {
            self.wants_search = true;
        }

        let mut offset = 0;
        ui.input_mut().consume_where(|event| match event {
            InputEvent::KeyDown {
                key: Key::Tab,
                modifiers,
            } if modifiers.control => {
                offset += if modifiers.shift { -1 } else { 1 };
                true
            }
            _ => false,
        });

        if offset != 0 {
            self.go_to(self.section.stepped(offset));
        }
    }

    /// Leaves the search, then the field that is being typed into, then the page.
    fn step_back(&mut self, ctx: &mut Context, commands: &mut Commands) {
        if !self.query.is_empty() {
            self.query.clear();
        } else if ctx.focused().is_some() {
            ctx.clear_focus();
        } else {
            commands.push(Command::CloseSettings);
        }

        ctx.request_repaint();
    }

    fn go_to(&mut self, section: Section) {
        self.section = section;
        self.query.clear();
    }

    // ---- The sections ---------------------------------------------------------------------------

    fn show_nav(&mut self, ui: &mut Ui<'_>, commands: &mut Commands) {
        const TITLE_TOP: f32 = 10.0;
        const TITLE_BOTTOM: f32 = 14.0;

        let frame = Frame::none().margin(NAV_MARGIN);

        SidePanel::left(nav_width(ui)).frame(frame).show(ui, |ui| {
            ui.set_spacing(0.0);

            if ui.add(Button::back("Library").hanging()).clicked() {
                commands.push(Command::CloseSettings);
            }

            ui.add_space(TITLE_TOP);
            ui.display("Settings");
            ui.add_space(TITLE_BOTTOM);

            self.show_search(ui);
            ui.add_space(NAV_GAP);

            self.show_sections(ui);
        });
    }

    fn show_search(&mut self, ui: &mut Ui<'_>) {
        const HEIGHT: f32 = 34.0;
        const MAX_LENGTH: usize = 48;

        let is_free = !ui.ctx().any_popup_open();
        let is_wanted = std::mem::take(&mut self.wants_search);

        TextEdit::new(&mut self.query)
            .hint("Search settings")
            .search()
            .text_style(TextStyle::Secondary)
            .height(HEIGHT)
            .max_length(MAX_LENGTH)
            .catches_typing(is_free && ui.is_interactive())
            .focus_when(is_wanted)
            .show(ui);
    }

    fn show_sections(&mut self, ui: &mut Ui<'_>) {
        // Results come from every section, so none of them is the chosen one.
        let mut chosen = self.query.is_empty().then_some(self.section);

        if ui.add(section_list(&mut chosen)).changed()
            && let Some(section) = chosen
        {
            self.go_to(section);
        }
    }

    // ---- The options ----------------------------------------------------------------------------

    fn show_options(
        &mut self,
        ui: &mut Ui<'_>,
        view: &SettingsView<'_>,
        settings: &mut Settings,
        commands: &mut Commands,
    ) {
        let query = self.query.clone();
        let section = self.section;

        let mut options = Options {
            view,
            settings,
            defaults: Settings::default(),
            samples: &mut self.samples,
            banner_editor: &mut self.banner_editor,
            theme_editor: &mut self.theme_editor,
            commands,
        };

        let page = OptionsPage::new("settings", section).search(query.as_str());
        let followed = page.show(ui, |page| {
            if page.is_searching() {
                return options.show_results(page, &query);
            }

            page.title(section.name(), section.blurb());
            page.section(section.name());
            options.show_section(page, section);

            None
        });

        if let Some(section) = followed {
            self.go_to(section);
            ui.ctx().request_repaint();
        }
    }
}

impl Options<'_, '_> {
    fn show_section(&mut self, page: &mut OptionsUi<'_>, section: Section) {
        match section {
            Section::Appearance => self.show_appearance(page),
            Section::Background => self.show_background(page),
            Section::Accounts => self.show_accounts(page),
            Section::Security => self.show_security(page),
            Section::App => self.show_app(page),
        }
    }

    /// Shows what the search found in all sections. Returns the section of a result that was
    /// followed to its place.
    fn show_results(&mut self, page: &mut OptionsUi<'_>, query: &str) -> Option<Section> {
        let title = match page.found() {
            0 => "No results".to_owned(),
            1 => "1 result".to_owned(),
            count => format!("{count} results"),
        };

        let blurb = if page.found() == 0 {
            format!(
                "Nothing matches \u{201c}{query}\u{201d}. Try a word like glass, startup or rank."
            )
        } else {
            format!("For \u{201c}{query}\u{201d}, across every section.")
        };

        page.title(title, blurb);

        let mut followed = None;
        for section in Section::ALL {
            page.section(section.name());
            self.show_section(page, section);

            if page.was_followed() {
                followed = Some(section);
            }
        }

        followed
    }
}

/// The sections as a menu, with `chosen` marked in it.
fn section_list(chosen: &mut Option<Section>) -> NavList<'_, Option<Section>> {
    let list = NavList::new("sections", chosen);

    Section::ALL.into_iter().fold(list, |list, section| {
        list.item(Some(section), section.icon(), section.name())
    })
}

/// The width of the menu. It grows with the names in it, but leaves enough room for the options.
fn nav_width(ui: &Ui<'_>) -> f32 {
    let names = section_list(&mut None).natural_width(ui);
    let natural = NAV_MARGIN.left + names + NAV_MARGIN.right;
    let widest = ui.available_width() * NAV_MAX_SHARE;

    natural.min(widest).max(NAV_MIN_WIDTH).floor()
}

/// Words that the search finds a row by, together with the names of everything it offers.
fn searchable<T: Choice>(words: &str) -> String {
    let mut words = words.to_owned();
    for choice in T::ALL {
        words.push(' ');
        words.push_str(&choice.id().replace('_', " "));
    }

    words
}
