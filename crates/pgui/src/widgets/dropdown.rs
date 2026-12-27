//! A button that opens a list of options and shows the chosen one.

use crate::choice::SelectOption;
use crate::graphics::Texture;
use crate::overlays::Popup;
use crate::style::TextStyle;
use crate::ui::visuals::{ACCENT_TINT, FieldLook, FieldState};
use crate::ui::{Align2, Id, Response, Sense, Ui, Widget, visuals};
use crate::widgets::list_arrow::{ListArrow, paint_list_arrow};
use crate::widgets::option_list::{LabelPainter, ListPlace, OptionList};
use crate::{Rect, Vec2};

const PADDING_LEFT: f32 = 11.0;
const PADDING_RIGHT: f32 = 9.0;
const WORD_GAP: f32 = 5.0;
const ARROW: ListArrow = ListArrow {
    size: Vec2::new(8.0, 4.0),
    gap: 7.0,
};

const VISIBLE_ROWS: usize = 12;

const FIELD_PADDING: f32 = 10.0;
const FIELD_ARROW: ListArrow = ListArrow {
    size: Vec2::new(9.0, 5.0),
    gap: 8.0,
};

/// Room the list leaves between itself and the window's edge.
const WINDOW_MARGIN: f32 = 48.0;

/// A button that shows one of several options and opens a list to pick another.
///
/// The list opens on the chosen option. The arrow and page keys move through it, Enter picks and
/// Escape closes. A longer list gets a scroll bar, and [`searchable`](Self::searchable) adds a
/// search above it. A [`ListBox`](crate::widgets::ListBox) is the same list, always open.
///
/// ```
/// use pgui::prelude::*;
///
/// fn city_picker(ui: &mut Ui<'_>, city: &mut String) {
///     ui.dropdown(city, ["Oslo", "Stockholm", "Copenhagen"]);
/// }
/// ```
///
/// An enum made with [`choices!`](crate::choices) brings its own labels. Everything beyond the
/// value and its options is set on the dropdown before it is added:
///
/// ```
/// use pgui::prelude::*;
///
/// pgui::choices! {
///     enum Sort {
///         #[default]
///         Name = "name", "By name";
///         Rank = "rank", "By rank";
///     }
/// }
///
/// fn sort_menu(ui: &mut Ui<'_>, sort: &mut Sort) {
///     let dropdown = Dropdown::new(sort, Sort::ALL).name("Sort");
///
///     if ui.add(dropdown).changed() {
///         // Sort the list again.
///     }
/// }
/// ```
#[derive(Debug)]
#[must_use = "add it with `ui.add(...)`"]
pub struct Dropdown<'a, T> {
    id_salt: Id,
    selected: &'a mut T,
    list: OptionList<'a, T>,
    name: String,
    resting_value: Option<T>,
    width: Option<f32>,
    height: Option<f32>,
    list_width: f32,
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

impl<'a, T: PartialEq + Clone> Dropdown<'a, T> {
    /// A dropdown that writes the picked option to `selected`. Each option is a value and its label.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # struct Form { city: String }
    /// # impl Form { fn show(&mut self, ui: &mut Ui<'_>) {
    /// let cities = ["Oslo", "Stockholm", "Copenhagen"];
    /// ui.add(Dropdown::new(&mut self.city, cities).name("City").searchable("Search cities"));
    /// # }}
    /// ```
    #[track_caller]
    pub fn new(
        selected: &'a mut T,
        options: impl IntoIterator<Item = impl SelectOption<T>>,
    ) -> Self {
        Self {
            id_salt: Id::of_caller(),
            selected,
            list: OptionList::new(options, VISIBLE_ROWS),
            name: String::new(),
            resting_value: None,
            width: None,
            height: None,
            list_width: 160.0,
            field: None,
            value_text: None,
        }
    }

    /// Adds a search above the options, which shows `hint` while it is empty.
    pub fn searchable(mut self, hint: impl Into<String>) -> Self {
        self.list.search_hint = Some(hint.into());
        self
    }

    /// Sets how many options are in view before the list scrolls, 12 by default.
    pub fn visible_rows(mut self, rows: usize) -> Self {
        self.list.visible_rows = rows;
        self
    }

    /// Sets the text in place of the options when there are none.
    pub fn empty_text(mut self, text: impl Into<String>) -> Self {
        self.list.empty_text = text.into();
        self
    }

    /// Draws the options and the picked one with `painter` instead of as plain text.
    pub(super) fn labels_from(mut self, painter: impl LabelPainter<T> + 'a) -> Self {
        self.list.painter = Some(Box::new(painter));
        self
    }

    /// Ties the dropdown to `salt` instead of its place in the code, so it stays the same one when
    /// it moves in a list.
    pub fn id_salt(mut self, salt: impl std::hash::Hash) -> Self {
        self.id_salt = Id::new(salt);
        self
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

    /// Names what is being picked, in front of the value, as in "Sort By name".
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
    pub fn pictures(mut self, size: Vec2, picture_of: impl Fn(&T) -> Option<Texture> + 'a) -> Self {
        self.list.pictures = Some((size, Box::new(picture_of)));
        self
    }

    fn selected_label(&self) -> &str {
        if let Some(text) = &self.value_text {
            return text;
        }

        self.list
            .position(self.selected)
            .map_or("", |index| &self.list.options[index].1)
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
        self.list
            .options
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
            .as_ref()
            .is_some_and(|resting| self.selected != resting);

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

        paint_list_arrow(&mut painter, arrow, is_open, name_ink.faded_by(ARROW_SHARE));

        match &self.list.painter {
            Some(labels) if self.value_text.is_none() => {
                labels.paint(ui, content, self.selected, value_ink);
            }
            _ => painter.text_in(
                content,
                Align2::LEFT_CENTER,
                self.value_style(),
                value,
                value_ink,
            ),
        }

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
    fn show_list(&self, ui: &mut Ui<'_>, button: &Response) -> Option<usize> {
        let id = list_id(button.id);
        let just_opened = button.clicked();
        if just_opened {
            ui.ctx_mut().open_popup(id);
        }

        let anchor = self
            .field
            .as_ref()
            .and_then(|field| field.row)
            .unwrap_or(button.rect);

        let popup = Popup::below(id, anchor);
        if !popup.is_visible(ui) {
            return None;
        }

        let window = ui.ctx().screen_rect();
        let width = self
            .list
            .natural_width(ui)
            .max(self.list_width)
            .min(window.w - WINDOW_MARGIN)
            .max(anchor.w);

        let rows = self.list.rows_in(ui, room_around(anchor, window));
        let chosen = self.list.position(self.selected);
        let place = ListPlace::Popup {
            is_open: ui.ctx().is_popup_open(id),
            just_opened,
        };

        let picked = popup
            .min_width(width)
            .padding(0.0)
            .show(ui, |ui| {
                self.list.show(ui, id.with("options"), chosen, rows, place)
            })
            .flatten();

        if picked.is_some() {
            ui.ctx_mut().close_popup();
        }

        picked
    }
}

impl<T: PartialEq + Clone> Widget for Dropdown<'_, T> {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        let id = ui.widget_id("dropdown", self.id_salt);
        let mut response = match &self.field {
            Some(field) => self.show_field(ui, id, field),
            None => self.show_button(ui, id),
        };

        if let Some(index) = self.show_list(ui, &response) {
            let picked = &self.list.options[index].0;

            if picked != self.selected {
                self.selected.clone_from(picked);
                response.mark_changed();
            }
        }

        response
    }
}

impl Ui<'_> {
    /// A button that opens a list to pick one of `options`. The picked one is written to `selected`.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// #[derive(Clone, PartialEq)]
    /// enum Sort {
    ///     Name,
    ///     Rank,
    /// }
    ///
    /// # struct Form { city: String, sort: Sort }
    /// # impl Form { fn show(&mut self, ui: &mut Ui<'_>) {
    /// // Texts go into a `String`.
    /// ui.dropdown(&mut self.city, ["Oslo", "Stockholm"]);
    ///
    /// // Anything else comes with its label.
    /// let sorts = [(Sort::Name, "By name"), (Sort::Rank, "By rank")];
    ///
    /// if ui.dropdown(&mut self.sort, sorts).changed() {
    ///     println!("Another order was picked");
    /// }
    /// # }}
    /// ```
    ///
    /// A [`Dropdown`] can also have a name, a search and a width.
    #[track_caller]
    pub fn dropdown<T: PartialEq + Clone>(
        &mut self,
        selected: &mut T,
        options: impl IntoIterator<Item = impl SelectOption<T>>,
    ) -> Response {
        self.add(Dropdown::new(selected, options))
    }
}

fn list_id(button: Id) -> Id {
    button.with("list")
}

/// The room for a list above or below `button`, whichever is larger.
fn room_around(button: Rect, window: Rect) -> f32 {
    let below = window.bottom() - button.bottom();
    let above = button.y - window.y;

    below.max(above) - WINDOW_MARGIN
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{InputEvent, Key, Modifiers};
    use crate::{Context, RawInput};

    const WINDOW: Rect = Rect::new(0.0, 0.0, 800.0, 600.0);

    #[test]
    fn a_list_shows_as_many_rows_as_fit_and_at_least_one() {
        let button = Rect::new(0.0, 0.0, 100.0, 32.0);
        let window = |height| Rect::new(0.0, 0.0, 800.0, height);

        let mut ctx = Context::new();
        ctx.run(RawInput::default(), |ui| {
            let (mut first, mut second) = (0, 0);
            let short = Dropdown::new(&mut first, (0..3).map(|row| (row, "Row")));
            assert_eq!(short.list.rows_in(ui, room_around(button, WINDOW)), 3);

            let long = Dropdown::new(&mut second, (0..40).map(|row| (row, "Row")));
            let rows = |height| long.list.rows_in(ui, room_around(button, window(height)));

            assert_eq!(rows(600.0), VISIBLE_ROWS);
            assert_eq!(rows(200.0), 3);
            assert_eq!(rows(40.0), 1);
        });
    }

    #[test]
    fn the_list_has_room_for_its_longest_option() {
        const LONGEST: &str = "A theme with quite a long name of its own";

        let mut ctx = Context::new();
        ctx.run(RawInput::default(), |ui| {
            let mut picked = 0;
            let dropdown = Dropdown::new(&mut picked, [(0, "Short"), (1, LONGEST)]);

            let text = ui.ctx().text_width(TextStyle::Body, LONGEST);
            assert!(dropdown.list.natural_width(ui) > text);
        });
    }

    #[test]
    fn a_field_has_room_for_its_hint() {
        const HINT: &str = "The region of the account";

        let mut ctx = Context::new();
        ctx.run(RawInput::default(), |ui| {
            let mut picked = 0;
            let field = Dropdown::new(&mut picked, [(1, "EUW")]).as_field(HINT);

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
                button = ui.add(Dropdown::new(&mut selected, options)).rect;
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
