//! A button that opens a list of options and shows the chosen one.

use std::hash::Hash;

use crate::containers::ScrollArea;
use crate::graphics::{Texture, UvRect};
use crate::input::Key;
use crate::overlays::Popup;
use crate::style::visuals::{ACCENT_TINT, FieldLook, FieldState, POPUP_ROUNDNESS, POPUP_ROW_LIFT};
use crate::style::{TextStyle, visuals};
use crate::ui::{Align2, Id, Painter, Response, Sense, Ui, Widget};
use crate::widgets::ListCursor;
use crate::widgets::list_arrow::{ListArrow, paint_list_arrow};
use crate::{Color, Rect, Vec2};

const PADDING_LEFT: f32 = 11.0;
const PADDING_RIGHT: f32 = 9.0;
const WORD_GAP: f32 = 5.0;
const ARROW: ListArrow = ListArrow {
    size: Vec2::new(8.0, 4.0),
    gap: 7.0,
};

const LIST_PADDING: f32 = 6.0;
const MAX_ROWS: usize = 12;
const MIN_ROW_HEIGHT: f32 = 30.0;
const ROW_PADDING_Y: f32 = 5.0;
const OPTION_INSET: f32 = 10.0;
const OPTION_GAP: f32 = 10.0;
const CHECK: f32 = 14.0;

const FIELD_PADDING: f32 = 10.0;
const FIELD_ARROW: ListArrow = ListArrow {
    size: Vec2::new(9.0, 5.0),
    gap: 8.0,
};

/// Room the list leaves between itself and the window's edge.
const WINDOW_MARGIN: f32 = 48.0;

/// Finds the picture of an option.
type PictureOf<'a, T> = Box<dyn Fn(T) -> Option<Texture> + 'a>;

/// A dropdown that picks one of several values and shows it as "Name Value".
///
/// The list opens on the chosen option. The arrow and page keys move through it, Enter picks and
/// Escape closes.
///
/// ```
/// use pgui::prelude::*;
///
/// #[derive(Clone, Copy, PartialEq, Hash)]
/// enum Sort {
///     Name,
///     Rank,
/// }
///
/// fn sort_filter(ui: &mut Ui<'_>, sort: &mut Sort) {
///     let options = [(Sort::Name, "By name"), (Sort::Rank, "By rank")];
///     let dropdown = Dropdown::new("sort", sort, options)
///         .name("Sort")
///         .highlight_unless(Sort::Name);
///
///     if ui.add(dropdown).changed() {
///         // Sort the list again.
///     }
/// }
/// ```
#[must_use = "add it with `ui.add(...)`"]
pub struct Dropdown<'a, T> {
    id_salt: Id,
    selected: &'a mut T,
    options: Vec<(T, String)>,
    name: String,
    resting_value: Option<T>,
    width: Option<f32>,
    height: Option<f32>,
    list_width: f32,
    pictures: Option<(Vec2, PictureOf<'a, T>)>,
    field: Option<FieldButton>,
    value_text: Option<String>,
}

/// The looks of a dropdown among the fields of a form.
#[derive(Debug)]
struct FieldButton {
    hint: String,
    failed: bool,

    /// The area the list opens under, when it is wider than the button.
    row: Option<Rect>,
}

impl<T: std::fmt::Debug> std::fmt::Debug for Dropdown<'_, T> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Dropdown")
            .field("name", &self.name)
            .field("selected", &self.selected)
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}

impl<'a, T: PartialEq + Copy + Hash> Dropdown<'a, T> {
    /// A dropdown that writes the picked option to `selected`.
    pub fn new(
        id_salt: impl Hash,
        selected: &'a mut T,
        options: impl IntoIterator<Item = (T, impl Into<String>)>,
    ) -> Self {
        let options = options
            .into_iter()
            .map(|(value, label)| (value, label.into()))
            .collect();

        Self {
            id_salt: Id::new(id_salt),
            selected,
            options,
            name: String::new(),
            resting_value: None,
            width: None,
            height: None,
            list_width: 160.0,
            pictures: None,
            field: None,
            value_text: None,
        }
    }

    /// Makes the button look like a text field, for forms. It shows `hint` while the value is none
    /// of the options.
    pub fn as_field(mut self, hint: impl Into<String>) -> Self {
        self.field = Some(FieldButton {
            hint: hint.into(),
            failed: false,
            row: None,
        });

        self
    }

    /// Shows `text` on the button instead of the picked option's label, such as a short code.
    pub fn value_text(mut self, text: impl Into<String>) -> Self {
        self.value_text = Some(text.into());
        self
    }

    /// Rings a dropdown that is shown [as a field](Self::as_field) in the error colour.
    pub fn failed(mut self, failed: bool) -> Self {
        if let Some(field) = &mut self.field {
            field.failed = failed;
        }

        self
    }

    /// Opens the list of a dropdown that is shown [as a field](Self::as_field) under the whole
    /// `row` it stands in.
    pub fn list_under(mut self, row: Rect) -> Self {
        if let Some(field) = &mut self.field {
            field.row = Some(row);
        }

        self
    }

    /// Names what is being picked, in front of the value.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    /// Tints the button while the value is anything but `resting`, so filters that are set stand
    /// out.
    pub fn highlight_unless(mut self, resting: T) -> Self {
        self.resting_value = Some(resting);
        self
    }

    /// Sets the button's width. It fits its text by default.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Sets the button's height, to line up with a taller field next to it.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// Makes the list at least `width` wide. It is never narrower than the button.
    pub fn list_width(mut self, width: f32) -> Self {
        self.list_width = width;
        self
    }

    /// Shows a picture of `size` in front of each option that has one.
    pub fn pictures(mut self, size: Vec2, picture_of: impl Fn(T) -> Option<Texture> + 'a) -> Self {
        self.pictures = Some((size, Box::new(picture_of)));
        self
    }

    fn selected_index(&self) -> Option<usize> {
        self.options
            .iter()
            .position(|(value, _)| value == self.selected)
    }

    fn selected_label(&self) -> &str {
        if let Some(text) = &self.value_text {
            return text;
        }

        self.selected_index()
            .map_or("", |index| self.options[index].1.as_str())
    }

    fn name_space(&self, ui: &Ui<'_>) -> f32 {
        if self.name.is_empty() {
            0.0
        } else {
            let word = ui.ctx().text_width(TextStyle::Body, &self.name);
            word + (WORD_GAP * ui.ctx().text_scale()).round()
        }
    }

    /// The value only has to stand out where there is a name beside it.
    fn value_style(&self) -> TextStyle {
        if self.name.is_empty() {
            TextStyle::Body
        } else {
            TextStyle::BodyStrong
        }
    }

    /// The width the button takes with its current value, to see whether it fits before adding it.
    pub fn natural_width(&self, ui: &Ui<'_>) -> f32 {
        let value = self.selected_label();

        let Some(field) = &self.field else {
            return self.width_with(ui, value);
        };

        // The hint has room while a value is shown as well, so the width stays the same.
        let widest = [field.hint.as_str(), value]
            .into_iter()
            .map(|text| ui.ctx().text_width(TextStyle::Body, text))
            .fold(0.0, f32::max);

        (FIELD_PADDING * 2.0 + widest + FIELD_ARROW.width()).ceil()
    }

    /// The width with room for every option, so the button stays the same whichever one is picked.
    pub fn widest_width(&self, ui: &Ui<'_>) -> f32 {
        self.options
            .iter()
            .map(|(_, label)| self.width_with(ui, label))
            .fold(0.0, f32::max)
    }

    fn width_with(&self, ui: &Ui<'_>, value: &str) -> f32 {
        let value = ui.ctx().text_width(self.value_style(), value);
        let texts = self.name_space(ui) + value;

        (PADDING_LEFT + texts + ARROW.width() + PADDING_RIGHT).ceil()
    }

    fn show_button(&self, ui: &mut Ui<'_>, id: Id) -> Response {
        const ARROW_SHARE: f32 = 0.7;

        let value = self.selected_label();
        let name_space = self.name_space(ui);

        let size = Vec2::new(
            self.width.unwrap_or_else(|| self.natural_width(ui)),
            self.height.unwrap_or(ui.style().spacing.control_height),
        );

        let response = ui.allocate_with_id(id, size, Sense::CLICK);

        let is_open = ui.ctx().is_popup_open(list_id(id));
        let is_set = self
            .resting_value
            .is_some_and(|resting| *self.selected != resting);

        let hover = ui.ctx_mut().animate_bool(id, response.hovered);
        let lit = if is_open { 1.0 } else { hover };

        let theme = *ui.theme();
        let accent = ui.style().accent;
        let radius = ui.style().radii.control;
        let (name_ink, value_ink) = if is_set {
            (theme.text, accent)
        } else {
            (theme.text_dim.mix(theme.text, lit), theme.text)
        };

        let mut content = response.rect;
        content.split_left(PADDING_LEFT);
        content.split_right(PADDING_RIGHT);
        let arrow = ARROW.split_from(&mut content);
        let name_area = content.split_left(name_space);

        let mut painter = ui.painter();
        visuals::quiet_surface(&mut painter, response.rect, radius, lit);
        if is_set {
            painter.rect(response.rect, radius, accent.faded_by(ACCENT_TINT));
        }

        painter.text_in(
            name_area,
            Align2::LEFT_CENTER,
            TextStyle::Body,
            &self.name,
            name_ink,
        );

        painter.text_in(
            content,
            Align2::LEFT_CENTER,
            self.value_style(),
            value,
            value_ink,
        );

        paint_list_arrow(&mut painter, arrow, is_open, name_ink.faded_by(ARROW_SHARE));

        response
    }

    fn show_field(&self, ui: &mut Ui<'_>, id: Id, field: &FieldButton) -> Response {
        let value = self.selected_label();
        let size = Vec2::new(
            self.width.unwrap_or_else(|| self.natural_width(ui)),
            self.height.unwrap_or(ui.style().spacing.control_height),
        );

        let response = ui.allocate_with_id(id, size, Sense::CLICK);

        let is_open = ui.ctx().is_popup_open(list_id(id));
        let hover = ui.ctx_mut().animate_bool(id, response.hovered);
        let open = if is_open { 1.0 } else { 0.0 };
        let theme = *ui.theme();
        let radius = ui.style().radii.field;

        let state = FieldState {
            hover,
            focus: open,
            failed: field.failed,
        };

        let mut painter = ui.painter();
        visuals::field_surface(
            &mut painter,
            response.rect,
            radius,
            FieldLook::Strong,
            state,
        );

        let mut content = response.rect.inset_xy(FIELD_PADDING, 0.0);
        let arrow = FIELD_ARROW.split_from(&mut content);

        let (text, ink) = if value.is_empty() {
            (field.hint.as_str(), theme.text_faint)
        } else {
            (value, theme.text)
        };

        painter.text_in(content, Align2::LEFT_CENTER, TextStyle::Body, text, ink);

        let arrow_ink = theme.text_faint.mix(theme.text, hover.max(open));
        paint_list_arrow(&mut painter, arrow, is_open, arrow_ink);

        response
    }

    /// Shows the list while it is open. Returns the index of the option that was picked.
    /// The width of the list, with room for its longest option.
    fn natural_list_width(&self, ui: &Ui<'_>) -> f32 {
        let longest = self
            .options
            .iter()
            .map(|(_, label)| ui.ctx().text_width(TextStyle::Body, label))
            .fold(0.0, f32::max);

        let picture = match &self.pictures {
            Some((size, _)) => size.x + OPTION_GAP,
            None => 0.0,
        };

        let option = OPTION_INSET * 2.0 + picture + longest + OPTION_GAP + CHECK;
        let window = ui.ctx().screen_rect().w - WINDOW_MARGIN;

        (option + LIST_PADDING * 2.0)
            .ceil()
            .min(window)
            .max(self.list_width)
    }

    fn show_list(&self, ui: &mut Ui<'_>, button: &Response) -> Option<usize> {
        let id = list_id(button.id);
        let cursor_id = id.with("cursor");
        let count = self.options.len();
        let just_opened = button.clicked();

        if just_opened {
            let cursor = ListCursor::at(self.selected_index().unwrap_or(0));
            ui.ctx_mut().memory_mut().insert(cursor_id, cursor);
            ui.ctx_mut().open_popup(id);
        }

        let line = ui.ctx().line_height(TextStyle::Body);
        let row_height = (line + ROW_PADDING_Y * 2.0).max(MIN_ROW_HEIGHT);
        let anchor = self
            .field
            .as_ref()
            .and_then(|field| field.row)
            .unwrap_or(button.rect);

        let rows = visible_rows(count, row_height, anchor, ui.ctx().screen_rect());
        let is_open = ui.ctx().is_popup_open(id);

        Popup::below(id, anchor)
            .min_width(self.natural_list_width(ui).max(anchor.w))
            .padding(LIST_PADDING)
            .show(ui, |ui| {
                let mut cursor = ui
                    .ctx()
                    .memory()
                    .get::<ListCursor>(cursor_id)
                    .unwrap_or_default();

                let mut scroll = ScrollArea::vertical()
                    .id_salt("options")
                    .max_height(rows as f32 * row_height)
                    .bleed(LIST_PADDING)
                    .content_height(count as f32 * row_height);

                let top_of = |row: usize| row as f32 * row_height;
                if just_opened {
                    let hidden_rows = rows.saturating_sub(1) as f32 * 0.5;
                    scroll = scroll.jump_to(top_of(cursor.row()) - hidden_rows * row_height);
                }

                let mut picked = None;
                if is_open {
                    if cursor.take_keys(ui, count, rows.saturating_sub(1)) {
                        let row = cursor.row();
                        scroll = scroll.reveal(top_of(row)..top_of(row + 1));
                    }

                    if ui.input_mut().consume_key(Key::Enter) && count > 0 {
                        picked = Some(cursor.row());
                    }
                }

                scroll.show(ui, |ui| {
                    ui.set_spacing(0.0);

                    for index in 0..count {
                        if self.show_option(ui, &mut cursor, index, row_height) {
                            picked = Some(index);
                        }
                    }
                });

                ui.ctx_mut().memory_mut().insert(cursor_id, cursor);
                if picked.is_some() {
                    ui.ctx_mut().close_popup();
                }

                picked
            })
            .flatten()
    }

    /// Shows one option. Returns whether it was picked.
    fn show_option(
        &self,
        ui: &mut Ui<'_>,
        cursor: &mut ListCursor,
        index: usize,
        height: f32,
    ) -> bool {
        const RADIUS: f32 = 6.0;

        let (value, label) = &self.options[index];
        let id = ui.make_id(("option", index));
        let size = Vec2::new(ui.available_width(), height);
        let touch = ui.allocate_with_id(id, size, Sense::CLICK);

        if touch.hovered {
            cursor.point_at(ui, index);
        }

        let is_lit = cursor.row() == index;
        let lit = ui.ctx_mut().animate_bool(id.with("highlight"), is_lit);

        if !ui.is_visible(touch.rect) {
            return false;
        }

        let mut content = touch.rect.inset_xy(OPTION_INSET, 0.0);
        let check = content.split_right(CHECK).centered(CHECK, CHECK);
        content.split_right(OPTION_GAP);

        let mut painter = ui.painter();
        let theme = *painter.theme();
        let accent = painter.accent();
        painter.with_roundness(POPUP_ROUNDNESS, |painter| {
            painter.rect(touch.rect, RADIUS, theme.tint(POPUP_ROW_LIFT * lit));
        });

        if let Some((size, picture_of)) = &self.pictures {
            let area = content.split_left(size.x).centered(size.x, size.y);
            content.split_left(OPTION_GAP);

            if let Some(picture) = picture_of(*value) {
                paint_picture(&mut painter, area, picture);
            }
        }

        if value == self.selected {
            painter.check(check, accent);
        }

        painter.text_in(
            content,
            Align2::LEFT_CENTER,
            TextStyle::Body,
            label,
            theme.text,
        );

        touch.clicked()
    }
}

impl<T: PartialEq + Copy + Hash> Widget for Dropdown<'_, T> {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        let id = ui.make_id(("dropdown", self.id_salt));
        let mut response = match &self.field {
            Some(field) => self.show_field(ui, id, field),
            None => self.show_button(ui, id),
        };

        if let Some(index) = self.show_list(ui, &response) {
            let picked = self.options[index].0;

            if picked != *self.selected {
                *self.selected = picked;
                response.mark_changed();
            }
        }

        response
    }
}

fn list_id(button: Id) -> Id {
    button.with("list")
}

/// The number of rows the list shows at once, given `count` rows and the room around `button`.
fn visible_rows(count: usize, row_height: f32, button: Rect, window: Rect) -> usize {
    let room_below = window.bottom() - button.bottom();
    let room_above = button.y - window.y;
    let room = (room_below.max(room_above) - WINDOW_MARGIN).max(0.0);
    let fitting = ((room / row_height) as usize).max(1);

    count.min(MAX_ROWS).min(fitting)
}

/// Paints a picture as large as fits in `area`, without stretching it.
fn paint_picture(painter: &mut Painter<'_>, area: Rect, picture: Texture) {
    let aspect = picture.aspect();
    let width = area.w.min(area.h * aspect);
    let fitted = area.centered(width, width / aspect);

    painter.image(fitted, picture.id, Color::WHITE, 0.0, UvRect::FULL);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{InputEvent, Modifiers};
    use crate::{Context, RawInput};

    const WINDOW: Rect = Rect::new(0.0, 0.0, 800.0, 600.0);

    #[test]
    fn a_long_list_is_capped_and_a_short_one_is_not() {
        let button = Rect::new(0.0, 0.0, 100.0, 32.0);

        assert_eq!(visible_rows(3, 30.0, button, WINDOW), 3);
        assert_eq!(visible_rows(40, 30.0, button, WINDOW), MAX_ROWS);
    }

    #[test]
    fn a_small_window_shows_fewer_rows_but_at_least_one() {
        let button = Rect::new(0.0, 0.0, 100.0, 32.0);
        let small = Rect::new(0.0, 0.0, 800.0, 200.0);
        let tiny = Rect::new(0.0, 0.0, 800.0, 40.0);

        assert_eq!(visible_rows(40, 30.0, button, small), 4);
        assert_eq!(visible_rows(40, 30.0, button, tiny), 1);
    }

    #[test]
    fn the_list_has_room_for_its_longest_option() {
        const LONGEST: &str = "A theme with quite a long name of its own";

        let mut ctx = Context::new();
        ctx.run(RawInput::default(), |ui| {
            let mut picked = 0;
            let dropdown = Dropdown::new("theme", &mut picked, [(0, "Short"), (1, LONGEST)]);

            let text = ui.ctx().text_width(TextStyle::Body, LONGEST);
            assert!(dropdown.natural_list_width(ui) > text);
        });
    }

    #[test]
    fn a_field_has_room_for_its_hint() {
        const HINT: &str = "The region of the account";

        let mut ctx = Context::new();
        ctx.run(RawInput::default(), |ui| {
            let mut picked = 0;
            let field = Dropdown::new("region", &mut picked, [(1, "EUW")]).as_field(HINT);

            let text = ui.ctx().text_width(TextStyle::Body, HINT);
            assert!(field.natural_width(ui) > text);
        });
    }

    #[test]
    fn enter_in_an_empty_list_picks_nothing() {
        let mut ctx = Context::new();
        let mut selected = 7;

        let mut frame = |events: Vec<InputEvent>| {
            let input = RawInput {
                events,
                ..RawInput::default()
            };

            let mut button = Rect::ZERO;
            ctx.run(input, |ui| {
                let options: [(i32, &str); 0] = [];
                button = ui.add(Dropdown::new("empty", &mut selected, options)).rect;
            });

            button.center()
        };

        let position = frame(vec![]);
        frame(vec![InputEvent::PointerMove { position }]);
        frame(vec![InputEvent::PointerDown {
            position,
            modifiers: Modifiers::default(),
        }]);

        frame(vec![InputEvent::PointerUp { position }]);
        frame(vec![InputEvent::KeyDown {
            key: Key::Enter,
            modifiers: Modifiers::default(),
        }]);

        assert_eq!(selected, 7);
    }
}
