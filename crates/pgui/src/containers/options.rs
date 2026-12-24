//! A page of options that people can search, reset and jump to.

use std::hash::Hash;
use std::ops::RangeInclusive;

use crate::containers::ScrollArea;
use crate::graphics::{DrawSlot, Texture, UvRect};
use crate::style::{Icon, TextStyle, visuals};
use crate::text::search::WordSearch;
use crate::ui::{Align, Align2, Id, Layout, Painter, Ui};
use crate::widgets::{
    Button, ColorPicker, Dropdown, FontPicker, Gallery, Label, Link, Segmented, Slider, Stepper,
    Toggle, UndoButton, ValueFormat,
};
use crate::{Color, Rect, Vec2};

const MAX_WIDTH: f32 = 612.0;
const SIDE_MARGIN: f32 = 44.0;
const SIDE_SHARE: f32 = 0.06;
const TOP: f32 = 56.0;
const BOTTOM: f32 = 90.0;
const BAR_MARGIN: f32 = 4.0;

const TITLE_GAP: f32 = 6.0;

const GROUP_TOP: f32 = 28.0;
const HEADING_BOTTOM: f32 = 8.0;

const CARD_PADDING: f32 = 16.0;

const MIN_ROW_HEIGHT: f32 = 60.0;
const MIN_DETAIL_HEIGHT: f32 = 46.0;
const ROW_PADDING: f32 = 12.0;
const ROW_GAP: f32 = 18.0;
const BLOCK_GAP: f32 = 14.0;
const CONTROL_GAP: f32 = 8.0;

/// A control moves below a description that would have less width than this beside it.
const MIN_DESCRIPTION: f32 = 140.0;
const STACK_GAP: f32 = 10.0;

const DESCRIPTION_GAP: f32 = 3.0;
const RESET_SIZE: f32 = 26.0;
const LOGO_SIZE: f32 = 34.0;
const LOGO_GAP: f32 = 14.0;

const DETAIL_INDENT: f32 = 16.0;

const JUMP_MARGIN: f32 = 24.0;
const FLASH_SECONDS: f32 = 1.2;

const TOGGLE: Vec2 = Vec2::new(36.0, 20.0);
const SWATCH: Vec2 = Vec2::new(24.0, 24.0);
const BUTTON_HEIGHT: f32 = 30.0;
const CHOICE_HEIGHT: f32 = 32.0;
const SLIDER_WIDTH: f32 = 250.0;
const SLIDER_SHARE: f32 = 0.48;
const PICKER_WIDTH: f32 = 184.0;
const PICKER_SHARE: f32 = 0.5;

/// A scrolling page of options, such as one section of an application's settings.
///
/// Options are rows of text with a control. Each group of them is a card under a small heading, and
/// rows that refine the one above are set into the card. Given a [search](Self::search), the
/// page only shows the rows that match it, whichever section they belong to, with a link to each
/// row's own place.
///
/// ```
/// use pgui::prelude::*;
///
/// struct Sound {
///     muted: bool,
///     volume: f32,
/// }
///
/// fn sound_options(ui: &mut Ui<'_>, sound: &mut Sound, query: &str) {
///     OptionsPage::new("options", "sound").search(query).show(ui, |page| {
///         page.title("Sound", "What you hear, and how loud.");
///         page.section("Sound");
///         page.group("Output");
///
///         let mute = OptionRow::new("Mute").keywords("silent quiet off");
///         page.toggle(mute, &mut sound.muted, false);
///
///         let volume = OptionRow::new("Volume").detail().shown(!sound.muted);
///         page.slider(volume, &mut sound.volume, 0.8, 0.0..=1.0, ValueFormat::Percent);
///     });
/// }
/// ```
#[derive(Debug, Clone)]
#[must_use = "show it with `.show(ui, ...)`"]
pub struct OptionsPage {
    id_salt: Id,
    contents: Id,
    query: String,
}

/// The state of a page between frames.
#[derive(Debug, Clone, Default)]
struct PageState {
    /// The contents of the last frame. New contents start at the top again.
    contents: Option<Id>,

    /// The number of rows on the page.
    rows: usize,

    /// A row to scroll to once it is on the page.
    wanted: Option<Id>,

    /// The position to scroll to, now that the height of the page is known.
    jump: Option<f32>,

    /// A row that is lit up, with how much of that is left.
    flash: Option<(Id, f32)>,
}

impl OptionsPage {
    /// A page that shows `contents`, such as a section. It starts at the top again when that or the
    /// search changes.
    pub fn new(id_salt: impl Hash, contents: impl Hash) -> Self {
        Self {
            id_salt: Id::new(id_salt),
            contents: Id::new(contents),
            query: String::new(),
        }
    }

    /// Only shows rows with every word of `query` in their texts. An empty one shows them all.
    pub fn search(mut self, query: impl Into<String>) -> Self {
        self.query = query.into();
        self
    }

    /// Shows the page in the space left. `add` adds the title, the groups and the rows.
    pub fn show<R>(self, ui: &mut Ui<'_>, add: impl FnOnce(&mut OptionsUi<'_>) -> R) -> R {
        let id = ui.make_id(("options", self.id_salt));
        let mut state = ui
            .ctx_mut()
            .memory_mut()
            .take::<PageState>(id)
            .unwrap_or_default();

        let area = ui.available_rect();
        let bar_width = ui.style().spacing.scrollbar_width;
        let bar = Rect::new(
            area.right() - bar_width - BAR_MARGIN,
            area.y + BAR_MARGIN,
            bar_width,
            (area.h - BAR_MARGIN * 2.0).max(0.0),
        );

        let mut scroll = ScrollArea::vertical().id_salt(self.id_salt).bar(bar);

        let contents = self.contents.with(&self.query);
        if state.contents.replace(contents) != Some(contents) {
            state.jump = None;
            scroll = scroll.jump_to(0.0);
        } else if let Some(top) = state.jump.take() {
            scroll = scroll.jump_to(top);
        }

        if let Some((row, left)) = state.flash.take() {
            let step = ui.input().delta_seconds;
            let left = ui
                .ctx()
                .animator()
                .step_toward(left, 0.0, FLASH_SECONDS, step);

            state.flash = (left > 0.0).then_some((row, left));
        }

        let (inner, state) = scroll
            .show(ui, |ui| {
                let margin = SIDE_MARGIN.min(area.w * SIDE_SHARE);
                let width = (area.w - margin * 2.0).clamp(0.0, MAX_WIDTH);
                let top = ui.max_rect().y;
                let left = ui.ctx().snap(area.center().x - width * 0.5);
                let column = Rect::new(left, top, width, area.h);

                let layout = Layout::top_down()
                    .with_cross_justify(true)
                    .with_spacing(0.0);

                let mut page = OptionsUi {
                    wanted: state.wanted.take(),
                    search: WordSearch::new(&self.query),
                    column,
                    section: String::new(),
                    group: String::new(),
                    parent: String::new(),
                    needs_heading: false,
                    card: None,
                    rows: 0,
                    was_followed: false,
                    state,
                    ui: ui.child(column, layout),
                    id,
                };

                page.ui.add_space(TOP);
                let inner = add(&mut page);
                page.finish_card();
                page.ui.allocate_space(Vec2::new(width, BOTTOM));

                if page.state.rows != page.rows {
                    page.state.rows = page.rows;
                    page.ui.ctx().request_repaint();
                }

                let state = page.state.clone();
                let used = page.ui.min_rect();
                drop(page);

                ui.advance_past(used);
                (inner, state)
            })
            .inner;

        ui.ctx_mut().memory_mut().insert(id, state);
        inner
    }
}

/// The texts and the shape of one option. The page shows it with a control.
///
/// ```
/// use pgui::prelude::*;
///
/// let row = OptionRow::new("Auto-lock")
///     .description("Lock the vault after being idle.")
///     .keywords("timeout inactive away minutes");
/// ```
#[derive(Debug, Clone)]
#[must_use = "add it to an `OptionsPage`"]
pub struct OptionRow {
    title: String,
    description: String,
    keywords: String,
    logo: Option<Texture>,
    is_shown: bool,
    is_detail: bool,
    can_reset: Option<bool>,
    control: Vec2,
    block: f32,
}

impl OptionRow {
    /// A row called `title`.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            description: String::new(),
            keywords: String::new(),
            logo: None,
            is_shown: true,
            is_detail: false,
            can_reset: None,
            control: Vec2::ZERO,
            block: 0.0,
        }
    }

    /// Says what the option does, under its title.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = description.into();
        self
    }

    /// Words that people may search for, besides those in the texts.
    pub fn keywords(mut self, keywords: impl Into<String>) -> Self {
        self.keywords = keywords.into();
        self
    }

    /// Lets the row slide in and out, for options that only matter while another one is on.
    pub fn shown(mut self, is_shown: bool) -> Self {
        self.is_shown = is_shown;
        self
    }

    /// Sets the row into the card, for an option that refines the one above it.
    pub fn detail(mut self) -> Self {
        self.is_detail = true;
        self
    }

    /// Puts a picture before the texts, in the accent colour.
    pub fn logo(mut self, logo: Option<Texture>) -> Self {
        self.logo = logo;
        self
    }

    /// Offers to reset the option while the pointer is over the row, if there is something to
    /// reset.
    pub fn resettable(mut self, can_reset: bool) -> Self {
        self.can_reset = Some(can_reset);
        self
    }

    /// Makes room for a control of `size` at the end of the row.
    pub fn control(mut self, size: Vec2) -> Self {
        self.control = size;
        self
    }

    /// Makes room for something `height` tall below the texts, across the whole row.
    pub fn block(mut self, height: f32) -> Self {
        self.block = height;
        self
    }

    fn logo_size(&self) -> f32 {
        if self.logo.is_some() { LOGO_SIZE } else { 0.0 }
    }

    fn indent(&self) -> f32 {
        if self.is_detail {
            DETAIL_INDENT
        } else if self.logo.is_some() {
            LOGO_SIZE + LOGO_GAP
        } else {
            0.0
        }
    }

    fn title_style(&self) -> TextStyle {
        if self.logo.is_some() {
            TextStyle::BodyStrong
        } else {
            TextStyle::Body
        }
    }
}

/// The room a row has for its controls.
#[derive(Debug)]
pub struct OptionSpace<'r, 'u> {
    ui: &'r mut Ui<'u>,
    control: Rect,
    block: Rect,
}

impl OptionSpace<'_, '_> {
    /// Adds widgets at the end of the row, from right to left.
    pub fn control<R>(&mut self, add: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        let layout = Layout::right_to_left().with_spacing(CONTROL_GAP);
        add(&mut self.ui.child(self.control, layout))
    }

    /// Adds widgets below the row's texts, from top to bottom.
    pub fn block<R>(&mut self, add: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        add(&mut self.ui.child(self.block, Layout::top_down()))
    }
}

/// The texts of a row, broken into lines that fit beside or above its control.
#[derive(Debug)]
struct RowTexts {
    title: Vec<String>,
    description: Vec<String>,

    /// Whether the control is below the texts, for lack of width.
    is_stacked: bool,
    size: Vec2,
}

impl RowTexts {
    /// The height of a row's texts and everything next to them.
    fn line_height(&self, row: &OptionRow) -> f32 {
        let reset = if row.can_reset.is_some() {
            RESET_SIZE
        } else {
            0.0
        };

        let height = self.size.y.max(row.logo_size()).max(reset);

        if self.is_stacked {
            height
        } else {
            height.max(row.control.y)
        }
    }

    /// The height of a row's texts and its control.
    fn head_height(&self, row: &OptionRow) -> f32 {
        let line = self.line_height(row);

        if self.is_stacked {
            line + STACK_GAP + row.control.y
        } else {
            line
        }
    }

    /// The height of the whole row.
    fn row_height(&self, row: &OptionRow) -> f32 {
        let least = if row.is_detail {
            MIN_DETAIL_HEIGHT
        } else {
            MIN_ROW_HEIGHT
        };

        let block = if row.block > 0.0 {
            BLOCK_GAP + row.block
        } else {
            0.0
        };

        (self.head_height(row) + block + ROW_PADDING * 2.0).max(least)
    }
}

/// The areas of a row's parts, all of them at the height the row has when it is fully shown.
#[derive(Debug, Clone, Copy)]
struct RowAreas {
    head: Rect,
    texts: Rect,
    control: Rect,
    reset: Rect,
    block: Rect,
}

/// The card around the rows of a group. It is painted behind them once all of them are known.
#[derive(Debug)]
struct GroupCard {
    background: DrawSlot,
    area: Rect,

    /// The tops of the rows that are not set in, except for the first.
    lines: Vec<f32>,

    /// The rows that are set in.
    details: Vec<Rect>,
}

/// An [`OptionsPage`] being filled.
#[derive(Debug)]
pub struct OptionsUi<'u> {
    ui: Ui<'u>,
    id: Id,
    column: Rect,
    search: WordSearch,
    state: PageState,

    section: String,
    group: String,

    /// The title of the last row that is not set in, which the rows after it refine.
    parent: String,

    /// Whether the next row starts a group.
    needs_heading: bool,
    card: Option<GroupCard>,

    rows: usize,
    wanted: Option<Id>,
    was_followed: bool,
}

impl<'u> OptionsUi<'u> {
    /// Whether the page shows what was found rather than one section.
    pub fn is_searching(&self) -> bool {
        !self.search.is_empty()
    }

    /// The number of rows that the search found.
    pub fn found(&self) -> usize {
        self.state.rows
    }

    /// The width available to the contents of a row.
    pub fn width(&self) -> f32 {
        (self.column.w - CARD_PADDING * 2.0).max(0.0)
    }

    /// The page itself, for measuring what goes into a row.
    pub fn ui(&mut self) -> &mut Ui<'u> {
        &mut self.ui
    }

    /// The page's heading, with a few words about it.
    pub fn title(&mut self, title: impl Into<String>, blurb: impl Into<String>) {
        self.ui
            .add(Label::new(title).style(TextStyle::Display).wrap());
        self.ui.add_space(TITLE_GAP);
        self.ui.add(Label::new(blurb).dim().wrap());
    }

    /// Starts a section. Its name heads the rows that a search finds in it.
    pub fn section(&mut self, name: impl Into<String>) {
        self.section = name.into();
        self.group.clear();

        if self.is_searching() {
            self.finish_card();
            self.needs_heading = true;
        }
    }

    /// Starts a group with a small heading.
    pub fn group(&mut self, name: impl Into<String>) {
        self.group = name.into();

        if !self.is_searching() {
            self.finish_card();
            self.needs_heading = true;
        }
    }

    /// Whether someone followed a search result of the current section to its own place.
    ///
    /// The page scrolls to the row and lights it up as soon as the application shows that section
    /// without the search.
    pub fn was_followed(&mut self) -> bool {
        std::mem::take(&mut self.was_followed)
    }

    // ---- Kinds of options -----------------------------------------------------------------------

    /// An option that is on or off.
    pub fn toggle(&mut self, row: OptionRow, value: &mut bool, default: bool) {
        self.setting(row.control(TOGGLE), value, &default, |space, value| {
            space.control(|ui| ui.add(Toggle::new(value)));
        });
    }

    /// A number in a range, which can be typed as well.
    pub fn slider(
        &mut self,
        row: OptionRow,
        value: &mut f32,
        default: f32,
        range: RangeInclusive<f32>,
        format: ValueFormat,
    ) {
        /// Values that were saved and read back can be off by this much.
        const TOLERANCE: f32 = 0.001;

        /// Room for the longest values at any text size, so all sliders line up.
        const WIDEST_VALUE: &str = "0.00×";
        const FIELD_PADDING: f32 = 24.0;

        let widest = self.ui.ctx().text_width(TextStyle::Secondary, WIDEST_VALUE);

        let field_width = widest.ceil() + FIELD_PADDING;
        let width = (self.width() * SLIDER_SHARE).min(SLIDER_WIDTH).floor();
        let size = Vec2::new(width, Slider::height_with_value());

        let row = row
            .control(size)
            .resettable((*value - default).abs() > TOLERANCE);

        let is_reset = self.row(row, |space| {
            let slider = Slider::new(value, range)
                .width(size.x)
                .show_value(format)
                .field_width(field_width)
                .id_salt("value");

            space.control(|ui| ui.add(slider));
        });

        if is_reset {
            *value = default;
        }
    }

    /// One of a few, all of them in view.
    pub fn choice<T: PartialEq + Copy + Hash>(
        &mut self,
        row: OptionRow,
        value: &mut T,
        default: T,
        options: impl IntoIterator<Item = (T, impl Into<String>)>,
    ) {
        let options: Vec<_> = options
            .into_iter()
            .map(|(value, label)| (value, label.into()))
            .collect();

        let mut picked = *value;
        let natural =
            Segmented::new("choice", &mut picked, options.clone()).natural_width(&self.ui);

        let width = natural.min(self.width() - row.indent());
        let row = row.control(Vec2::new(width, CHOICE_HEIGHT));

        self.setting(row, value, &default, |space, value| {
            space.control(|ui| ui.add(Segmented::new("choice", value, options)));
        });
    }

    /// A whole number that is changed one step at a time, or typed. `unit` comes after it.
    pub fn stepper(
        &mut self,
        row: OptionRow,
        value: &mut i32,
        default: i32,
        range: RangeInclusive<i32>,
        unit: &str,
    ) {
        let stepper = Stepper::new("value", value, range.clone()).unit(unit);
        let size = Vec2::new(stepper.natural_width(&self.ui), Stepper::HEIGHT);

        self.setting(row.control(size), value, &default, |space, value| {
            space.control(|ui| ui.add(Stepper::new("value", value, range).unit(unit)));
        });
    }

    /// One of several, picked from a list in a popup.
    pub fn pick<T: PartialEq + Copy + Hash>(
        &mut self,
        row: OptionRow,
        value: &mut T,
        default: T,
        options: impl IntoIterator<Item = (T, impl Into<String>)>,
    ) {
        let options: Vec<_> = options
            .into_iter()
            .map(|(value, label)| (value, label.into()))
            .collect();

        let mut picked = *value;
        let natural = Dropdown::new("pick", &mut picked, options.clone()).widest_width(&self.ui);
        let size = self.picker_size(natural);

        self.setting(row.control(size), value, &default, |space, value| {
            let dropdown = Dropdown::new("pick", value, options)
                .width(size.x)
                .height(size.y);

            space.control(|ui| ui.add(dropdown));
        });
    }

    /// One of several that are told apart by how they look. `gallery` is given the value to pick,
    /// and says what the choices look like.
    ///
    /// ```
    /// use pgui::prelude::*;
    ///
    /// fn pattern_option(page: &mut OptionsUi<'_>, pattern: &mut BackgroundStyle) {
    ///     let row = OptionRow::new("Pattern");
    ///
    ///     page.gallery(row, pattern, BackgroundStyle::None, |pattern| {
    ///         Gallery::new("pattern", pattern, BackgroundStyle::ALL, |pattern, size| {
    ///             SelectableTile::pattern(pattern.label(), pattern, size)
    ///         })
    ///     });
    /// }
    /// ```
    pub fn gallery<'a, T: PartialEq + Copy + 'a>(
        &mut self,
        row: OptionRow,
        value: &mut T,
        default: T,
        gallery: impl for<'v> Fn(&'v mut T) -> Gallery<'v, 'a, T>,
    ) {
        let mut picked = *value;
        let natural = gallery(&mut picked).natural_width(&self.ui);
        let size = self.picker_size(natural);

        self.setting(row.control(size), value, &default, |space, value| {
            space.control(|ui| ui.add(gallery(value).button_size(size)));
        });
    }

    /// One of the fonts on this computer.
    pub fn font(&mut self, row: OptionRow, font: &mut String, default: &String) {
        let natural = FontPicker::new("font", font).natural_width(&mut self.ui);
        let size = self.picker_size(natural);

        self.setting(row.control(size), font, default, |space, font| {
            space.control(|ui| ui.add(FontPicker::new("font", font).button_size(size)));
        });
    }

    /// The size of a button with a popup. They all line up, except for one that needs `natural`
    /// pixels to show its value and has to be wider for it.
    fn picker_size(&self, natural: f32) -> Vec2 {
        let usual = (self.width() * PICKER_SHARE).min(PICKER_WIDTH);
        let width = usual.max(natural).min(self.width()).floor();

        Vec2::new(width, CHOICE_HEIGHT)
    }

    /// Any colour. Returns whether it is to go back to its default, which may follow something
    /// else.
    pub fn color(&mut self, row: OptionRow, color: &mut Color, is_default: bool) -> bool {
        self.row(row.control(SWATCH).resettable(!is_default), |space| {
            space.control(|ui| ui.add(ColorPicker::new("color", color)));
        })
    }

    /// An action rather than a setting. Returns whether the button was clicked.
    pub fn button(&mut self, row: OptionRow, label: &str, icon: Icon) -> bool {
        let button = Button::tool(icon, label).height(BUTTON_HEIGHT);
        let size = Vec2::new(button.natural_width(&self.ui), BUTTON_HEIGHT);
        let mut is_clicked = false;

        self.row(row.control(size), |space| {
            is_clicked = space.control(|ui| ui.add(button)).clicked();
        });

        is_clicked
    }

    /// An option with controls of its own. It can be reset to `default`.
    ///
    /// ```
    /// use pgui::prelude::*;
    ///
    /// fn note_option(page: &mut OptionsUi<'_>, note: &mut String) {
    ///     let row = OptionRow::new("Note").block(32.0);
    ///
    ///     page.setting(row, note, &String::new(), |space, note| {
    ///         space.block(|ui| ui.text_edit(note));
    ///     });
    /// }
    /// ```
    pub fn setting<T: PartialEq + Clone>(
        &mut self,
        row: OptionRow,
        value: &mut T,
        default: &T,
        add: impl FnOnce(&mut OptionSpace<'_, '_>, &mut T),
    ) {
        let row = row.resettable(value != default);
        let is_reset = self.row(row, |space| add(space, value));

        if is_reset {
            value.clone_from(default);
        }
    }

    // ---- Rows -----------------------------------------------------------------------------------

    /// Shows a row and calls `add` for its controls while it is in view. Returns whether it is to
    /// be reset.
    pub fn row(&mut self, mut row: OptionRow, add: impl FnOnce(&mut OptionSpace<'_, '_>)) -> bool {
        if !row.is_detail {
            self.parent.clone_from(&row.title);
        }

        let fields = [
            row.title.as_str(),
            &row.description,
            &row.keywords,
            &self.section,
            &self.group,
        ];

        if !self.search.matches(&fields) {
            return false;
        }

        let id = self
            .id
            .with((&self.section, &row.title, Id::new(&row.keywords)));

        let revealed = self
            .ui
            .ctx_mut()
            .animate_bool(id.with("revealed"), row.is_shown);

        if revealed <= 0.0 {
            return false;
        }

        if std::mem::take(&mut self.needs_heading) {
            self.show_heading(id);
        }

        // A search can find a detail without the row it refines, and "Strength" alone says little.
        if self.is_searching() && row.is_detail && row.description.is_empty() {
            row.description.clone_from(&self.parent);
        }

        let texts = self.texts_of(&row);
        let height = texts.row_height(&row);
        let area = self
            .ui
            .allocate_space(Vec2::new(self.column.w, height * revealed));

        self.rows += 1;
        self.extend_card(area, row.is_detail);

        if self.wanted == Some(id) {
            self.wanted = None;
            self.state.jump = Some((area.y - self.column.y - JUMP_MARGIN).max(0.0));
            self.state.flash = Some((id, 1.0));
            self.ui.ctx().request_repaint();
        }

        if !self.ui.is_visible(area) {
            return false;
        }

        let areas = self.areas_of(&row, &texts, area, height);
        let flash = self.flash_of(id);
        let search = &self.search;

        let mut inside = self.ui.child(area, Layout::top_down());
        inside.multiply_opacity(revealed * revealed);
        paint_flash(&mut inside, area, flash);
        inside.set_clip_rect(area);
        paint_texts(&mut inside, &row, &areas, &texts, search);

        inside
            .push_id(id, |ui| {
                add(&mut OptionSpace {
                    ui,
                    control: areas.control,
                    block: areas.block,
                });

                let Some(can_reset) = row.can_reset else {
                    return false;
                };

                let is_pointed_at = ui.is_interactive() && ui.rect_contains_pointer(area);
                let reset = UndoButton::new(can_reset && is_pointed_at);
                ui.put(areas.reset, reset).clicked()
            })
            .inner
    }

    /// Lets the card of the current group reach down to the end of `row`.
    fn extend_card(&mut self, row: Rect, is_detail: bool) {
        let card = self.card.get_or_insert_with(|| GroupCard {
            background: self.ui.reserve_background(),
            area: row.with_size(row.w, 0.0),
            lines: Vec::new(),
            details: Vec::new(),
        });

        if is_detail {
            card.details.push(row);
        } else if card.area.h > 0.0 {
            card.lines.push(row.y);
        }

        card.area.h = row.bottom() - card.area.y;
    }

    /// Paints the card of the current group, if it has any rows.
    fn finish_card(&mut self) {
        let Some(card) = self.card.take() else {
            return;
        };

        if self.ui.is_visible(card.area) {
            self.ui.fill_background(card.background, |painter| {
                paint_card(painter, card.area, &card.lines, &card.details);
            });
        }
    }

    /// The name of the group, or of the section and the way there while searching.
    fn show_heading(&mut self, first_row: Id) {
        let is_searching = self.is_searching();
        let name = if is_searching {
            &self.section
        } else {
            &self.group
        };

        let heading = Label::new(name.as_str())
            .style(TextStyle::SecondaryStrong)
            .dim();

        let link = Link::new(format!("Show in {} \u{2192}", self.section))
            .style(TextStyle::Caption)
            .colors(self.ui.style().accent, self.ui.style().accent.lightened(20));

        self.ui.add_space(GROUP_TOP);
        let line = self.ui.ctx().line_height(TextStyle::SecondaryStrong);

        let row = self.ui.row(line, |ui| {
            ui.add(heading);

            is_searching
                && ui
                    .with_layout(Layout::right_to_left(), |ui| ui.add(link).clicked())
                    .inner
        });

        self.ui.add_space(HEADING_BOTTOM);

        if row.inner {
            self.state.wanted = Some(first_row);
            self.was_followed = true;
        }
    }

    /// Fits the texts of a row into the width next to its control, or above it if that is too
    /// little.
    fn texts_of(&self, row: &OptionRow) -> RowTexts {
        let ctx = self.ui.ctx();
        let title_style = row.title_style();

        let mut least = ctx.widest_word(title_style, &row.title);
        if !row.description.is_empty() {
            least = least.max(MIN_DESCRIPTION);
        }

        let beside = self.width_beside_control(row);
        let is_stacked = row.control.x > 0.0 && beside < least;
        let width = if is_stacked {
            beside + row.control.x + ROW_GAP
        } else {
            beside
        };

        let width = width.max(1.0);
        let title = ctx.wrapped_lines(title_style, &row.title, width);
        let mut height = ctx.line_height(title_style) * title.len() as f32;

        let mut description = Vec::new();
        if !row.description.is_empty() {
            description = ctx.wrapped_lines(TextStyle::Secondary, &row.description, width);
            height += DESCRIPTION_GAP;
            height += ctx.line_height(TextStyle::Secondary) * description.len() as f32;
        }

        RowTexts {
            title,
            description,
            is_stacked,
            size: Vec2::new(width, height),
        }
    }

    /// The width left for the texts of a row next to its control. It can be less than none.
    fn width_beside_control(&self, row: &OptionRow) -> f32 {
        let mut taken = row.indent();

        if row.control.x > 0.0 {
            taken += row.control.x + ROW_GAP;
        }

        if row.can_reset.is_some() {
            taken += RESET_SIZE + ROW_GAP;
        }

        self.width() - taken
    }

    fn areas_of(&self, row: &OptionRow, texts: &RowTexts, area: Rect, height: f32) -> RowAreas {
        let ctx = self.ui.ctx();
        let area = area.inset_xy(CARD_PADDING, 0.0);
        let is_stacked = texts.is_stacked;

        // Above something else the texts stay at the top. Otherwise they are in the middle.
        let head = if row.block > 0.0 || is_stacked {
            let height = texts.head_height(row);
            Rect::new(area.x, area.y + ROW_PADDING, area.w, height)
        } else {
            area.with_size(area.w, height)
        };

        let line = if is_stacked {
            head.with_size(head.w, texts.line_height(row))
        } else {
            head
        };

        let middle = line.center().y;

        let texts = Rect::new(
            head.x + row.indent(),
            ctx.snap(middle - texts.size.y * 0.5),
            texts.size.x,
            texts.size.y,
        );

        let (control_x, control_y) = if is_stacked {
            (texts.x, head.bottom() - row.control.y)
        } else {
            (head.right() - row.control.x, middle - row.control.y * 0.5)
        };

        let control = Rect::new(
            ctx.snap(control_x),
            ctx.snap(control_y),
            row.control.x,
            row.control.y,
        );

        let reset_right = if row.control.x > 0.0 && !is_stacked {
            control.x - ROW_GAP
        } else {
            head.right()
        };

        let reset = Rect::new(
            ctx.snap(reset_right - RESET_SIZE),
            ctx.snap(middle - RESET_SIZE * 0.5),
            RESET_SIZE,
            RESET_SIZE,
        );

        RowAreas {
            head: line,
            texts,
            control,
            reset,
            block: Rect::new(area.x, head.bottom() + BLOCK_GAP, area.w, row.block),
        }
    }

    /// The strength of the highlight on a row after a jump to it, from 0 to 1.
    fn flash_of(&self, id: Id) -> f32 {
        /// The light holds at first and fades over this last share of its time.
        const FADE: f32 = 0.65;

        match self.state.flash {
            Some((row, left)) if row == id => (left / FADE).min(1.0),
            _ => 0.0,
        }
    }
}

/// Draws the card of a group.
///
/// It has a line from edge to edge before each option, and a darker strip behind the ones that
/// refine the option above them.
fn paint_card(painter: &mut Painter<'_>, area: Rect, lines: &[f32], details: &[Rect]) {
    let theme = *painter.theme();
    let radius = painter.style().radii.panel;
    let radii = painter.radii(radius);
    let hair = theme.tint(visuals::HAIR);

    painter.rect_with_radii(area, radii, theme.surface);

    // The strips follow the corners of the card where they touch them.
    for &detail in details {
        painter.rect_with_radii(detail, radii.for_part(detail, area), theme.field);
    }

    for &line in lines {
        painter.hline(area.x, area.right(), line, hair);
    }

    painter.outline_with_radii(area, radii, 1.0, hair);
}

/// The light on a row that was jumped to.
fn paint_flash(ui: &mut Ui<'_>, area: Rect, flash: f32) {
    const INSET: f32 = 4.0;
    const SHARE: f32 = 0.12;

    let light = ui.style().accent.faded_by(SHARE * flash);
    let radius = ui.style().radii.card;
    ui.painter().rect(area.inset(INSET), radius, light);
}

fn paint_texts(
    ui: &mut Ui<'_>,
    row: &OptionRow,
    areas: &RowAreas,
    texts: &RowTexts,
    search: &WordSearch,
) {
    let theme = *ui.theme();
    let accent = ui.style().accent;
    let head = areas.head;

    if let Some(logo) = row.logo {
        let place = Rect::new(head.x, head.y, LOGO_SIZE, head.h);
        let place = place.centered(LOGO_SIZE, LOGO_SIZE);
        ui.painter()
            .image(place, logo.id, accent, 0.0, UvRect::FULL);
    }

    let ink = if row.is_detail {
        theme.text_dim
    } else {
        theme.text
    };

    let title_style = row.title_style();
    let title_height = ui.ctx().line_height(title_style);
    let line_height = ui.ctx().line_height(TextStyle::Secondary);

    let mut rest = areas.texts;
    for line in &texts.title {
        let area = rest.split_top(title_height);
        paint_marked(ui, area, title_style, line, ink, search);
    }

    rest.split_top(DESCRIPTION_GAP);

    for line in &texts.description {
        let area = rest.split_top(line_height);
        paint_marked(
            ui,
            area,
            TextStyle::Secondary,
            line,
            theme.text_faint,
            search,
        );
    }
}

/// One line of text, with a highlight behind the words that were searched for.
fn paint_marked(
    ui: &mut Ui<'_>,
    area: Rect,
    style: TextStyle,
    text: &str,
    ink: Color,
    search: &WordSearch,
) {
    const SHARE: f32 = 0.25;
    const RADIUS: f32 = 2.0;
    const PADDING: f32 = 1.0;

    let mark = ui.style().accent.faded_by(SHARE);
    let marks: Vec<Rect> = search
        .matches_in(text)
        .into_iter()
        .map(|range| {
            let start = ui.ctx().text_width(style, &text[..range.start]);
            let width = ui.ctx().text_width(style, &text[range]);

            Rect::new(
                area.x + start - PADDING,
                area.y,
                width + PADDING * 2.0,
                area.h,
            )
        })
        .collect();

    ui.painter()
        .clipped(area.inset_xy(-PADDING, 0.0), |painter| {
            for rect in marks {
                painter.rect(rect, RADIUS, mark);
            }

            let align = Align2 {
                x: Align::Start,
                y: Align::Center,
            };

            painter.text_in(area, align, style, text, ink);
        });
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;
    use std::time::Instant;

    use super::*;
    use crate::input::{InputEvent, Modifiers};
    use crate::text::test_fonts;
    use crate::{Context, RawInput};

    /// A page with one long and one short section, shown frame by frame.
    struct Harness {
        ctx: Context,
        time: Instant,
        section: &'static str,
        query: String,
        value: bool,

        /// The rows of the last frame that were in view, with where they were.
        seen: Vec<(String, Rect)>,
        was_followed: bool,
        found: usize,
    }

    const FRAME: std::time::Duration = std::time::Duration::from_millis(16);
    const LONG: &str = "Long";
    const SHORT: &str = "Short";

    impl Harness {
        fn new() -> Self {
            Self {
                ctx: Context::new(),
                time: Instant::now(),
                section: LONG,
                query: String::new(),
                value: true,
                seen: Vec::new(),
                was_followed: false,
                found: 0,
            }
        }

        fn frame(&mut self, events: Vec<InputEvent>) {
            self.time += FRAME;
            self.seen.clear();
            self.was_followed = false;

            let input = RawInput {
                events,
                time: self.time,
                ..RawInput::default()
            };

            let Self {
                ctx,
                section,
                query,
                value,
                seen,
                was_followed,
                found,
                ..
            } = self;

            ctx.run(input, |ui| {
                OptionsPage::new("page", *section)
                    .search(query.as_str())
                    .show(ui, |page| {
                        for name in [LONG, SHORT] {
                            if !page.is_searching() && *section != name {
                                continue;
                            }

                            page.section(name);
                            page.group("Group");

                            if name == LONG {
                                for index in 0..30 {
                                    add_row(page, seen, &format!("Row {index}"));
                                }

                                add_row(page, seen, "Needle");
                            } else {
                                page.toggle(OptionRow::new("Switch"), value, false);
                            }

                            *was_followed |= page.was_followed();
                        }

                        *found = page.found();
                    });
            });
        }

        fn frames(&mut self, count: usize) {
            for _ in 0..count {
                self.frame(Vec::new());
            }
        }

        fn click(&mut self, position: Vec2) {
            self.frame(vec![InputEvent::PointerMove { position }]);
            self.frame(vec![InputEvent::PointerDown {
                position,
                modifiers: Modifiers::default(),
            }]);

            self.frame(vec![InputEvent::PointerUp { position }]);
        }
    }

    fn add_row(page: &mut OptionsUi<'_>, seen: &mut Vec<(String, Rect)>, title: &str) {
        page.row(OptionRow::new(title), |space| {
            seen.push((title.to_owned(), space.block));
        });
    }

    #[test]
    fn only_rows_in_view_are_filled() {
        let mut page = Harness::new();
        page.frames(3);

        assert!(page.seen.iter().any(|(title, _)| title == "Row 0"));
        assert!(!page.seen.iter().any(|(title, _)| title == "Needle"));
    }

    #[test]
    fn a_search_finds_rows_of_every_section() {
        let mut page = Harness::new();

        page.query = "need".to_owned();
        page.frames(3);
        assert_eq!(page.found, 1);

        // Every row belongs to a group with that name.
        page.query = "group".to_owned();
        page.frames(3);
        assert_eq!(page.found, 32);

        page.query = "nowhere".to_owned();
        page.frames(3);
        assert_eq!(page.found, 0);
    }

    #[test]
    fn a_control_moves_below_a_description_without_room() {
        /// The page keeps this much of its width for its margins and the padding of the card.
        const AROUND: f32 = SIDE_MARGIN * 2.0 + CARD_PADDING * 2.0;

        let control_beside = |width: f32| {
            let mut ctx = Context::new();
            let mut control = Rect::ZERO;

            let input = RawInput {
                screen_size: Vec2::new(width + AROUND, 600.0),
                ..RawInput::default()
            };

            ctx.run(input, |ui| {
                OptionsPage::new("page", "section").show(ui, |page| {
                    let row = OptionRow::new("Weather")
                        .description("Snow or rain behind your games.")
                        .control(Vec2::new(160.0, CHOICE_HEIGHT));

                    page.row(row, |space| control = space.control);
                });
            });

            control
        };

        let wide = control_beside(560.0);
        let narrow = control_beside(260.0);

        assert!(narrow.y > wide.y);
        assert!(narrow.x < wide.x);
    }

    #[test]
    fn a_control_moves_below_a_title_without_room() {
        let control_beside = |title: &str| {
            let mut ctx = Context::new();
            ctx.style_mut().font_sizes.body = 24.0;
            let mut control = Rect::ZERO;

            let input = RawInput {
                screen_size: Vec2::new(420.0, 600.0),
                ..RawInput::default()
            };

            ctx.run(input, |ui| {
                OptionsPage::new("page", "section").show(ui, |page| {
                    let row = OptionRow::new(title).control(Vec2::new(200.0, CHOICE_HEIGHT));
                    page.row(row, |space| control = space.control);
                });
            });

            control
        };

        let beside = control_beside("Wind");
        let below = control_beside("Transparency");

        assert!(below.y > beside.y);
        assert!(below.x < beside.x);
    }

    #[test]
    fn a_long_title_takes_more_lines_instead_of_being_cut_off() {
        let height_of = |title: &str| {
            let mut ctx = Context::new();
            ctx.set_fonts(Rc::new(test_fonts()));
            let mut row = Rect::ZERO;

            let input = RawInput {
                screen_size: Vec2::new(420.0, 600.0),
                ..RawInput::default()
            };

            ctx.run(input, |ui| {
                OptionsPage::new("page", "section").show(ui, |page| {
                    page.row(OptionRow::new(title).block(20.0), |space| row = space.block);
                });
            });

            row.y
        };

        let long = "Hide the list of accounts from screenshots, recordings and shared screens";
        assert!(height_of(long) > height_of("Hide the list"));
    }

    #[test]
    fn following_a_result_scrolls_to_its_row() {
        let mut page = Harness::new();
        page.query = "needle".to_owned();
        page.frames(3);

        // The link is at the right end of the heading, above the only row.
        let row = page.seen[0].1;
        let mut y = TOP;
        while !page.was_followed && y < row.y {
            page.click(Vec2::new(row.right() + CARD_PADDING - 2.0, y));
            y += 4.0;
        }

        assert!(page.was_followed);

        page.query.clear();
        page.frames(4);
        assert!(page.seen.iter().any(|(title, _)| title == "Needle"));
    }

    #[test]
    fn pointing_at_a_changed_option_offers_to_reset_it() {
        let mut page = Harness::new();
        page.section = SHORT;
        page.frames(3);

        let column = MAX_WIDTH;
        let right = 400.0 + column * 0.5 - CARD_PADDING;
        let reset_x = right - TOGGLE.x - ROW_GAP - RESET_SIZE * 0.5;

        let mut y = TOP;
        while page.value && y < 300.0 {
            page.click(Vec2::new(reset_x, y));
            y += 8.0;
        }

        assert!(!page.value);
    }
}
