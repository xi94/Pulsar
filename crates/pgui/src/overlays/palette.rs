//! A search that drops down over the window, with rows to pick from by keyboard or pointer.

use std::hash::Hash;
use std::ops::Range;

use super::ModalResponse;
use crate::containers::{Frame, ScrollArea};
use crate::input::{CursorKind, InputEvent, InputState, Key};
use crate::style::{GlassSurface, Icon, TextStyle};
use crate::ui::visuals::{self, POPUP_ROUNDNESS};
use crate::ui::{Align, Context, Id, Layer, Layout, Sense, Ui};
use crate::widgets::{IconButton, Keycaps, Label, ListCursor, TextEdit};
use crate::{Color, CornerRadii, Margin, Rect, Vec2};

/// The opacity a closing palette counts as gone at.
const HIDDEN: f32 = 0.01;

const TOP: f32 = 56.0;
const DROP: f32 = 8.0;
const SIDE_MARGIN: f32 = 24.0;

const HEADER_HEIGHT: f32 = 46.0;
const HEADER_PADDING: f32 = 14.0;
const HEADER_GAP: f32 = 10.0;
const LIST_PADDING: f32 = 4.0;
const FOOTER_PADDING: Vec2 = Vec2::new(12.0, 6.0);
const HINT_GAP: f32 = 14.0;
const LINE: f32 = 1.0;

/// The space around the line between the two parts of a split list.
const SPLIT_GAP: f32 = 9.0;

/// The most rows that show before the list scrolls. A low window has room for fewer.
const MAX_ROWS: usize = 8;

/// The space left below the palette in a low window.
const BOTTOM_MARGIN: f32 = 24.0;

/// A search over a dimmed and blurred window, for finding and doing things by keyboard.
///
/// Like a [`Modal`](super::Modal), it is shown in every frame and fades by itself. The contents are
/// a header, one list of rows and a footer, from top to bottom. A row can lead to another page,
/// which starts with a [`page_header`](PaletteUi::page_header) instead of the search.
///
/// ```
/// use pgui::prelude::*;
///
/// fn command_palette(ui: &mut Ui<'_>, is_open: &mut bool, query: &mut String) -> Option<usize> {
///     const COMMANDS: [&str; 3] = ["New file", "Open file", "Quit"];
///
///     let palette = Palette::new().show(ui, *is_open, |palette| {
///         palette.search(query, "Type a command");
///
///         let rows = PaletteRows::new(COMMANDS.len(), 36.0);
///         let picked = palette.rows(&rows, |ui, row, color| {
///             ui.add(Label::new(COMMANDS[row]).color(color));
///         });
///
///         palette.footer(|ui| ui.add(KeyHint::new("Enter", "run")));
///         picked
///     })?;
///
///     if palette.close_requested || palette.inner.is_some() {
///         *is_open = false;
///     }
///     palette.inner
/// }
/// ```
#[derive(Debug, Clone, Copy)]
#[must_use = "show it with `.show(ui, ...)`"]
pub struct Palette {
    id: Id,
    width: f32,
    area: Option<Rect>,
    dimmed: Option<Rect>,
}

impl Palette {
    /// A palette 560 pixels wide.
    #[allow(
        clippy::new_without_default,
        reason = "it is told apart by where it is made"
    )]
    #[track_caller]
    pub fn new() -> Self {
        Self {
            id: Id::ROOT.with(("palette", Id::of_caller())),
            width: 560.0,
            area: None,
            dimmed: None,
        }
    }

    /// Sets the width. Large text makes it wider, and a narrow window makes it smaller.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Covers `area` instead of the whole window, so what is around it stays usable.
    pub fn within(mut self, area: Rect) -> Self {
        self.area = Some(area);
        self
    }

    /// Dims and blocks `area` behind the palette, when that is more than what it is placed in.
    pub fn dim(mut self, area: Rect) -> Self {
        self.dimmed = Some(area);
        self
    }

    /// Shows the palette while it is open or fading out. Returns nothing once it is gone.
    pub fn show<R>(
        self,
        ui: &mut Ui<'_>,
        is_open: bool,
        add: impl FnOnce(&mut PaletteUi<'_, '_>) -> R,
    ) -> Option<ModalResponse<R>> {
        let fade_id = self.id.with("fade");
        let was_shown = ui.ctx().animated_value(fade_id).unwrap_or(0.0);
        if !is_open && was_shown <= HIDDEN {
            ui.ctx_mut()
                .memory_mut()
                .remove::<PaletteState>(self.state_id());

            return None;
        }

        let shown = ui.ctx_mut().animate_in(fade_id, is_open);
        let area = self.area.unwrap_or_else(|| ui.ctx().screen_rect());
        let width = (self.width * ui.ctx().text_scale())
            .round()
            .min(area.w - SIDE_MARGIN * 2.0);

        let top = ui.ctx().snap(area.y + TOP - DROP * (1.0 - shown));

        // It keeps its height while it drops into place, and with that its number of rows.
        let region = Rect::new(
            ui.ctx().snap(area.center().x - width * 0.5),
            top,
            width,
            area.h - TOP,
        );

        // Before a field inside gets to use the key.
        let has_escaped = is_open && ui.input_mut().consume_key(Key::Escape);
        if is_open {
            ui.ctx_mut().hold_keyboard();
            ui.ctx_mut().keep_tab();
        }

        let covered = self.dimmed.unwrap_or(area);
        let (inner, close_requested) = ui.on_layer(Layer::Foreground, self.id, covered, |ui| {
            ui.multiply_opacity(shown);
            ui.set_inert(!is_open);

            let sense = Sense {
                passes_window_drag: true,
                ..Sense::CLICK.with_cursor(CursorKind::Arrow)
            };

            let around = ui.interact(covered, self.id.with("around"), sense);
            ui.painter().dialog_backdrop(covered, 1.0);

            let (inner, has_escaped) = ui.with_roundness(POPUP_ROUNDNESS, |ui| {
                self.show_panel(ui, region, has_escaped, add)
            });

            (inner, has_escaped || around.clicked())
        });

        Some(ModalResponse {
            inner,
            close_requested,
        })
    }

    /// Lays out the contents and draws the panel behind them. Returns whether Escape was pressed on
    /// a page that had no use for it.
    fn show_panel<R>(
        self,
        ui: &mut Ui<'_>,
        region: Rect,
        has_escaped: bool,
        add: impl FnOnce(&mut PaletteUi<'_, '_>) -> R,
    ) -> (R, bool) {
        let blocker = ui.reserve_interaction();
        let background = ui.reserve_background();

        let layout = Layout::top_down()
            .with_cross_justify(true)
            .with_spacing(0.0);

        let mut column = ui.child(region, layout);
        let state = column
            .ctx()
            .memory()
            .get::<PaletteState>(self.state_id())
            .unwrap_or_default();

        let mut palette = PaletteUi {
            ui: &mut column,
            state,
            is_rewound: false,
            has_escaped,
        };

        let inner = add(&mut palette);
        let PaletteUi {
            state, has_escaped, ..
        } = palette;

        let used = column.min_rect();
        drop(column);
        ui.ctx_mut().memory_mut().insert(self.state_id(), state);

        let panel = region.with_size(region.w, used.bottom() - region.y);
        let radius = ui.style().radii.popup;
        ui.fill_background(background, |painter| {
            painter.popup_shadow(panel, radius, 1.0);
            painter.framed_glass(panel, radius, GlassSurface::Panel);
        });

        let _ = ui.fill_interaction(
            blocker,
            panel,
            self.id.with("panel"),
            Sense::CLICK.keeping_focus().with_cursor(CursorKind::Arrow),
        );

        (inner, has_escaped)
    }

    fn state_id(self) -> Id {
        self.id.with("state")
    }
}

/// The state of an open palette.
#[derive(Debug, Clone, Copy, Default)]
struct PaletteState {
    cursor: ListCursor,

    /// The list that was shown last. A different one starts at its own first row.
    list: Option<Id>,
}

/// The rows of a palette.
#[derive(Debug, Clone)]
#[must_use = "show it with `palette.rows(...)`"]
pub struct PaletteRows {
    id: Id,
    count: usize,
    height: f32,
    start: usize,
    split: Option<usize>,
    empty: String,
    opens_with_tab: bool,
}

impl PaletteRows {
    /// `count` rows of the same `height`.
    #[track_caller]
    pub fn new(count: usize, height: f32) -> Self {
        Self {
            id: Id::of_caller(),
            count,
            height,
            start: 0,
            split: None,
            empty: String::new(),
            opens_with_tab: false,
        }
    }

    /// Tells pages apart that are made in the same place in the code, so that each one starts at its
    /// own first row.
    pub fn id_salt(mut self, salt: impl Hash) -> Self {
        self.id = Id::new(salt);
        self
    }

    /// Highlights this row at first.
    pub fn start_at(mut self, row: usize) -> Self {
        self.start = row;
        self
    }

    /// Draws a line above this row, which starts another group.
    pub fn split_before(mut self, row: usize) -> Self {
        self.split = Some(row);
        self
    }

    /// Sets the text that shows when there are no rows.
    pub fn empty_text(mut self, text: impl Into<String>) -> Self {
        self.empty = text.into();
        self
    }

    /// Lets the Tab key pick a row like Enter does.
    pub fn opens_with_tab(mut self) -> Self {
        self.opens_with_tab = true;
        self
    }

    /// The rows' position in the list, without its padding.
    /// The number of rows that show at once in `room`, which is never less than one.
    fn fitting(&self, room: f32) -> usize {
        let most = self.count.clamp(1, MAX_ROWS);

        (1..=most)
            .rev()
            .find(|&rows| self.span(rows - 1).end <= room)
            .unwrap_or(1)
    }

    fn span(&self, row: usize) -> Range<f32> {
        let gap = match self.split {
            Some(split) if row >= split && split > 0 => SPLIT_GAP,
            _ => 0.0,
        };

        let top = row as f32 * self.height + gap;

        top..top + self.height
    }
}

/// The inside of a [`Palette`].
#[derive(Debug)]
pub struct PaletteUi<'a, 'u> {
    ui: &'a mut Ui<'u>,
    state: PaletteState,

    /// Whether the rows are new and start from the top.
    is_rewound: bool,

    /// Whether Escape was pressed and nothing has used it yet.
    has_escaped: bool,
}

impl<'u> PaletteUi<'_, 'u> {
    /// The [`Ui`] of the palette, for reading keys and measuring text.
    pub fn ui(&mut self) -> &mut Ui<'u> {
        self.ui
    }

    /// The header of a page that searches: a field that always has the keyboard. Returns whether
    /// `query` changed.
    pub fn search(&mut self, query: &mut String, hint: &str) -> bool {
        const MAX_LENGTH: usize = 64;
        const LENS: f32 = 15.0;
        const KEY_GAP: f32 = 8.0;

        let band = self.header_band();
        let layout = Layout::left_to_right().with_spacing(HEADER_GAP);
        let mut header = self.ui.child(band.inset_xy(HEADER_PADDING, 0.0), layout);

        let lens = header.allocate_space(Vec2::new(LENS, LENS));
        let color = header.theme().text_dim;
        header.painter().magnifier(lens, color);

        let escape = Keycaps::new("Esc").style(TextStyle::Secondary);
        let room = header.available_width() - escape.size(header.ctx()).x - KEY_GAP;
        let field = TextEdit::new(query)
            .id_salt("palette_query")
            .hint(hint)
            .frameless()
            .padding(0.0)
            .width(room)
            .height(HEADER_HEIGHT)
            .max_length(MAX_LENGTH)
            .holds_focus();

        let has_changed = field.show(&mut header).response.changed();

        header.set_spacing(KEY_GAP);
        header.add(escape);

        self.is_rewound |= has_changed;
        has_changed
    }

    /// The header of a page behind the search, with a button that leads back to it. Returns whether
    /// the user wants to go back.
    ///
    /// Escape, Left and Backspace lead back too, and so does typing, which goes on in `query`.
    pub fn page_header(&mut self, query: &mut String, add: impl FnOnce(&mut Ui<'_>)) -> bool {
        const INSET: f32 = 8.0;
        const ICON: f32 = 15.0;

        let mut band = self.header_band();
        band.split_left(INSET);
        band.split_right(HEADER_PADDING);

        let layout = Layout::left_to_right().with_spacing(HEADER_GAP);
        let mut header = self.ui.child(band, layout);
        let back = IconButton::new(Icon::ArrowBack)
            .id_salt("palette_back")
            .size(HEADER_HEIGHT - INSET * 2.0)
            .icon_size(ICON);

        let is_clicked = header.add(back).clicked();
        add(&mut header);
        drop(header);

        if !self.ui.is_interactive() {
            return false;
        }

        self.ui.ctx_mut().set_text_input(band);
        let has_typed = take_typed(self.ui.input_mut(), query);
        let has_escaped = std::mem::take(&mut self.has_escaped);
        let input = self.ui.input_mut();

        is_clicked
            || has_escaped
            || has_typed
            || input.consume_key(Key::Left)
            || input.consume_key(Key::Backspace)
    }

    /// Takes the room for a header, with a line below it.
    fn header_band(&mut self) -> Rect {
        let size = Vec2::new(self.ui.available_width(), HEADER_HEIGHT);
        let band = self.ui.allocate_space(size);
        self.separator();

        band
    }

    /// The rows. `show_row` gets the row's number and the colour for its title, which is brighter
    /// while the row is highlighted. Returns the row that was picked with a click or Enter.
    pub fn rows(
        &mut self,
        rows: &PaletteRows,
        mut show_row: impl FnMut(&mut Ui<'_>, usize, Color),
    ) -> Option<usize> {
        if self.state.list != Some(rows.id) {
            self.state.list = Some(rows.id);
            self.is_rewound = true;
        }

        if self.is_rewound {
            self.state.cursor = ListCursor::at(rows.start.min(rows.count.saturating_sub(1)));
        }

        let around = LIST_PADDING * 2.0 + footer_height(self.ui.ctx()) + BOTTOM_MARGIN;
        let visible = rows.fitting(self.ui.available_height() - around);
        let height = rows.span(visible - 1).end;
        let list = Frame::none().margin(Margin::same(LIST_PADDING));

        let picked = list
            .show(self.ui, |ui| {
                if rows.count == 0 {
                    show_empty(ui, height, &rows.empty);
                    return None;
                }

                let mut area = ScrollArea::vertical()
                    .id_salt(rows.id)
                    .bleed(LIST_PADDING)
                    .max_height(height)
                    .content_height(rows.span(rows.count - 1).end);

                if self.is_rewound {
                    area = area.jump_to(0.0);
                } else if ui.is_interactive()
                    && self
                        .state
                        .cursor
                        .take_keys(ui, rows.count, visible.saturating_sub(1))
                {
                    area = area.reveal(rows.span(self.state.cursor.row()));
                }

                area.show(ui, |ui| self.state.show_rows(ui, rows, &mut show_row))
                    .inner
            })
            .inner;

        if picked.is_some() || !self.ui.is_interactive() || rows.count == 0 {
            return picked;
        }

        let input = self.ui.input_mut();
        let is_entered =
            input.consume_key(Key::Enter) || (rows.opens_with_tab && input.consume_key(Key::Tab));

        is_entered.then_some(self.state.cursor.row())
    }

    /// The band at the bottom, usually with [`KeyHint`](crate::widgets::KeyHint)s.
    pub fn footer<R>(&mut self, add: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        const FILL: f32 = 110.0 / 255.0;

        self.separator();

        let height = footer_height(self.ui.ctx()) - LINE;
        let band = self
            .ui
            .allocate_space(Vec2::new(self.ui.available_width(), height));

        let radius = self.ui.style().radii.popup - LINE;
        let mut painter = self.ui.painter();
        let radii = CornerRadii {
            top_left: 0.0,
            top_right: 0.0,
            ..painter.radii(radius)
        };

        let fill = painter.theme().field.faded_by(FILL);
        painter.rect_with_radii(band.inset_xy(LINE, 0.0), radii, fill);

        let layout = Layout::left_to_right().with_spacing(HINT_GAP);
        add(&mut self.ui.child(band.inset_xy(FOOTER_PADDING.x, 0.0), layout))
    }

    fn separator(&mut self) {
        let line = self
            .ui
            .allocate_space(Vec2::new(self.ui.available_width(), LINE))
            .inset_xy(LINE, 0.0);

        let color = self.ui.theme().separator;

        self.ui.painter().hline(line.x, line.right(), line.y, color);
    }
}

impl PaletteState {
    fn show_rows(
        &mut self,
        ui: &mut Ui<'_>,
        rows: &PaletteRows,
        show_row: &mut impl FnMut(&mut Ui<'_>, usize, Color),
    ) -> Option<usize> {
        const RADIUS: f32 = 6.0;
        const PADDING: f32 = 10.0;

        let list = ui.max_rect();
        let mut picked = None;

        for row in 0..rows.count {
            let span = rows.span(row);
            let area = Rect::new(list.x, list.y + span.start, list.w, rows.height);
            if !ui.is_visible(area) {
                continue;
            }

            let id = ui.make_id((rows.id, row));
            let response = ui.interact(area, id, Sense::CLICK.keeping_focus());
            if response.hovered() {
                self.cursor.point_at(ui, row);
            }

            if response.clicked() {
                picked = Some(row);
            }

            let lit = ui.ctx_mut().animate_bool(id, self.cursor.row() == row);
            let theme = *ui.theme();
            let resting = theme.text_dim.mix(theme.text, 0.5);

            let mut painter = ui.painter();
            let face = area.inset_xy(0.0, LINE);
            visuals::row_highlight(&mut painter, face, RADIUS, lit, 0.0);

            if rows.split == Some(row) && row > 0 {
                let y = area.y - f32::midpoint(SPLIT_GAP, LINE);
                painter.hline(area.x + PADDING, area.right() - PADDING, y, theme.separator);
            }

            let mut inside = ui.child(
                face.inset_xy(PADDING, 0.0),
                Layout::left_to_right().with_spacing(PADDING),
            );

            inside.push_id(id, |ui| show_row(ui, row, resting.mix(theme.text, lit)));
        }

        picked
    }
}

/// The height of the footer with the line above it.
fn footer_height(ctx: &Context) -> f32 {
    let keys = Keycaps::new("Esc").style(TextStyle::Secondary);
    LINE + keys.size(ctx).y + FOOTER_PADDING.y * 2.0
}

/// Moves what was typed in this frame to the end of `query`. Returns whether there was anything,
/// which includes the start of something that an input method puts together.
fn take_typed(input: &mut InputState, query: &mut String) -> bool {
    let length_before = query.len();

    while input.consume_where(|event| match event {
        InputEvent::Character(character) if !character.is_control() => {
            query.push(*character);
            true
        }
        InputEvent::Committed(text) => {
            query.push_str(text);
            true
        }
        _ => false,
    }) {}

    let is_composing = input
        .events()
        .any(|event| matches!(event, InputEvent::Composition { text, .. } if !text.is_empty()));

    is_composing || query.len() > length_before
}

fn show_empty(ui: &mut Ui<'_>, height: f32, text: &str) {
    ui.row(height, |ui| {
        let label = Label::new(text).style(TextStyle::Secondary).faint();
        ui.add(label.width(ui.available_width()).align(Align::Center));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RawInput;
    use crate::input::Modifiers;

    /// A palette of two pages over an empty window.
    struct Window {
        ctx: Context,
        query: String,
        page: &'static str,
        count: usize,
    }

    impl Window {
        fn new(count: usize) -> Self {
            let mut window = Self {
                ctx: Context::new(),
                query: String::new(),
                page: "results",
                count,
            };

            window.press(&[]);
            window.press(&[]);
            window
        }

        fn press(&mut self, keys: &[Key]) -> Option<ModalResponse<Option<usize>>> {
            let events = keys
                .iter()
                .map(|&key| InputEvent::KeyDown {
                    key,
                    modifiers: Modifiers::default(),
                })
                .collect();

            self.frame(events)
        }

        fn frame(&mut self, events: Vec<InputEvent>) -> Option<ModalResponse<Option<usize>>> {
            let input = RawInput {
                events,
                ..RawInput::default()
            };

            let (query, page, count) = (&mut self.query, &mut self.page, self.count);
            let mut response = None;

            self.ctx.run(input, |ui| {
                response = Palette::new().show(ui, true, |palette| {
                    if *page == "results" {
                        palette.search(query, "Search");
                    } else if palette.page_header(query, |_| {}) {
                        *page = "results";
                    }

                    let rows = PaletteRows::new(count, 40.0)
                        .id_salt(*page)
                        .opens_with_tab();
                    palette.rows(&rows, |_, _, _| {})
                });
            });

            response
        }

        fn picked(&mut self, keys: &[Key]) -> Option<usize> {
            self.press(keys).and_then(|palette| palette.inner)
        }
    }

    #[test]
    fn arrow_keys_choose_and_enter_picks() {
        let mut window = Window::new(3);

        assert_eq!(window.picked(&[Key::Down, Key::Down]), None);
        assert_eq!(window.picked(&[Key::Up]), None);
        assert_eq!(window.picked(&[Key::Enter]), Some(1));
        assert_eq!(window.picked(&[Key::Tab]), Some(1));
    }

    #[test]
    fn typing_and_another_page_start_from_the_top() {
        let mut window = Window::new(3);

        window.press(&[Key::Down]);
        window.frame(vec![InputEvent::Character('a')]);
        assert_eq!(window.query, "a");
        assert_eq!(window.picked(&[Key::Enter]), Some(0));

        window.press(&[Key::Down]);
        window.page = "actions";
        window.press(&[]);
        assert_eq!(window.picked(&[Key::Enter]), Some(0));
    }

    #[test]
    fn escape_and_typing_lead_back_to_the_search() {
        let mut window = Window::new(3);

        window.page = "actions";
        let palette = window.press(&[Key::Escape]);
        assert_eq!(window.page, "results");
        assert!(palette.is_some_and(|palette| !palette.close_requested));

        window.page = "actions";
        window.frame(vec![InputEvent::Character('a')]);
        window.press(&[]);
        window.frame(vec![InputEvent::Character('b')]);
        assert_eq!((window.page, window.query.as_str()), ("results", "ab"));
    }

    #[test]
    fn an_input_method_leads_back_to_the_search_as_well() {
        let composed = |text: &str| InputEvent::Composition {
            text: text.into(),
            clause: text.len()..text.len(),
        };

        let mut window = Window::new(3);
        window.page = "actions";
        window.frame(vec![composed("ㅎ")]);
        assert_eq!(window.page, "results");

        window.press(&[]);
        window.frame(vec![composed("하")]);
        assert_eq!(window.query, "하");

        window.query.clear();
        window.page = "actions";
        window.frame(vec![InputEvent::Committed("한".into())]);
        assert_eq!((window.page, window.query.as_str()), ("results", "한"));
    }

    #[test]
    fn the_list_and_its_footer_stay_in_a_low_window() {
        const WINDOW: Vec2 = Vec2::new(800.0, 300.0);

        let mut ctx = Context::new();
        let mut footer = Rect::ZERO;
        let mut query = String::new();

        for _ in 0..2 {
            let input = RawInput {
                screen_size: WINDOW,
                ..RawInput::default()
            };

            ctx.run(input, |ui| {
                Palette::new().show(ui, true, |palette| {
                    palette.search(&mut query, "Search");
                    palette.rows(&PaletteRows::new(20, 40.0), |_, _, _| {});
                    palette.footer(|ui| footer = ui.max_rect());
                });
            });
        }

        assert!(footer.bottom() < WINDOW.y);
        assert!(footer.y > TOP + HEADER_HEIGHT + 40.0);
    }

    #[test]
    fn larger_text_makes_it_wider() {
        let width_at = |scale: f32| {
            let mut ctx = Context::new();
            ctx.style_mut().font_sizes.body *= scale;

            let mut width = 0.0;
            ctx.run(RawInput::default(), |ui| {
                Palette::new()
                    .width(300.0)
                    .show(ui, true, |palette| width = palette.ui().available_width());
            });

            width
        };

        assert_eq!(width_at(1.0), 300.0);
        assert_eq!(width_at(2.0), 600.0);
    }

    #[test]
    fn an_empty_list_has_nothing_to_pick() {
        assert_eq!(Window::new(0).picked(&[Key::Enter]), None);
    }

    #[test]
    fn escape_is_reported_even_while_the_field_has_the_keyboard() {
        let palette = Window::new(1).press(&[Key::Escape]);
        assert!(palette.is_some_and(|palette| palette.close_requested));
    }
}
