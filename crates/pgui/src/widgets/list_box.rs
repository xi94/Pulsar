//! A list that is always open, to pick one of its options.

use crate::Vec2;
use crate::choice::SelectOption;
use crate::graphics::Texture;
use crate::ui::visuals::{self, FieldLook, FieldState};
use crate::ui::{Id, Layout, Response, Sense, Ui, Widget};
use crate::widgets::option_list::{ListPlace, OptionList};

const VISIBLE_ROWS: usize = 8;
const MIN_WIDTH: f32 = 160.0;

/// A list of options that is always in view, with a check mark at the picked one.
///
/// A longer list gets a scroll bar, and [`searchable`](Self::searchable) adds a search above it.
/// Once the list has been clicked, the arrow and page keys pick as well. A
/// [`Dropdown`](crate::widgets::Dropdown) shows the same list in a popup.
///
/// ```
/// use pgui::prelude::*;
///
/// fn city_picker(ui: &mut Ui<'_>, city: &mut String, cities: &[String]) {
///     let list = ListBox::new(city, cities).searchable("Search cities");
///
///     if ui.add(list).changed() {
///         // Show the weather there.
///     }
/// }
/// ```
#[derive(Debug)]
#[must_use = "add it with `ui.add(...)`"]
pub struct ListBox<'a, T> {
    id_salt: Id,
    selected: &'a mut T,
    list: OptionList<'a, T>,
    width: Option<f32>,
}

impl<'a, T: PartialEq + Clone> ListBox<'a, T> {
    /// A list that writes the picked option to `selected`. Each option is a value and its label.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # struct Form { city: String }
    /// # impl Form { fn show(&mut self, ui: &mut Ui<'_>) {
    /// let cities = ["Oslo", "Stockholm", "Copenhagen"];
    /// ui.add(ListBox::new(&mut self.city, cities).searchable("Search cities").visible_rows(4));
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
            width: None,
        }
    }

    /// Adds a search above the options, which shows `hint` while it is empty.
    pub fn searchable(mut self, hint: impl Into<String>) -> Self {
        self.list.search_hint = Some(hint.into());
        self
    }

    /// Sets how many options are in view before the list scrolls, 8 by default.
    pub fn visible_rows(mut self, rows: usize) -> Self {
        self.list.visible_rows = rows;
        self
    }

    /// Shows a picture of `size` in front of each option that has one.
    pub fn pictures(mut self, size: Vec2, picture_of: impl Fn(&T) -> Option<Texture> + 'a) -> Self {
        self.list.pictures = Some((size, Box::new(picture_of)));
        self
    }

    /// Sets the text in place of the options when there are none.
    pub fn empty_text(mut self, text: impl Into<String>) -> Self {
        self.list.empty_text = text.into();
        self
    }

    /// Sets the width. The list fits its longest option by default.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Ties the list to `salt` instead of its place in the code, so it stays the same one when it
    /// moves in a list.
    pub fn id_salt(mut self, salt: impl std::hash::Hash) -> Self {
        self.id_salt = Id::new(salt);
        self
    }
}

impl<T: PartialEq + Clone> Widget for ListBox<'_, T> {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        const FOCUSABLE: Sense = Sense {
            focusable: true,
            ..Sense::HOVER
        };

        let id = ui.widget_id("list_box", self.id_salt);
        let rows = self.list.rows_in(ui, f32::INFINITY);
        let natural = self.list.natural_width(ui).max(MIN_WIDTH);
        let width = self.width.unwrap_or(natural.min(ui.available_width()));

        let size = Vec2::new(width, self.list.height_with(ui, rows));
        let mut response = ui.allocate_with_id(id, size, FOCUSABLE);

        let state = FieldState {
            hover: ui.ctx_mut().animate_bool(id, response.contains_pointer),
            focus: ui
                .ctx_mut()
                .animate_bool(id.with("focus"), response.has_focus),
            failed: false,
        };

        let radius = ui.style().radii.field;
        let look = FieldLook::Strong;
        visuals::field_surface(&mut ui.painter(), response.rect, radius, look, state);

        let layout = Layout::top_down()
            .with_cross_justify(true)
            .with_spacing(0.0);

        let chosen = self.list.position(self.selected);
        let place = ListPlace::Page {
            has_focus: response.has_focus,
        };

        let mut inside = ui.child(response.rect, layout);
        let picked = self
            .list
            .show(&mut inside, id.with("list"), chosen, rows, place);

        drop(inside);

        let Some(index) = picked else {
            return response;
        };

        // A search keeps the keyboard, and passes the arrow keys on.
        if self.list.search_hint.is_none() {
            ui.ctx_mut().request_focus(id);
        }

        if picked != chosen {
            self.selected.clone_from(&self.list.options[index].0);
            response.mark_changed();
        }

        response
    }
}

impl Ui<'_> {
    /// A list that is always open, to pick one of `options`. The picked one is written to `selected`.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # struct Form { city: String, minutes: u32 }
    /// # impl Form { fn show(&mut self, ui: &mut Ui<'_>) {
    /// ui.list_box(&mut self.city, ["Oslo", "Stockholm"]);
    /// ui.list_box(&mut self.minutes, [(5, "Five minutes"), (60, "An hour")]);
    /// # }}
    /// ```
    ///
    /// A [`ListBox`] can also have a search and another height.
    #[track_caller]
    pub fn list_box<T: PartialEq + Clone>(
        &mut self,
        selected: &mut T,
        options: impl IntoIterator<Item = impl SelectOption<T>>,
    ) -> Response {
        self.add(ListBox::new(selected, options))
    }
}
