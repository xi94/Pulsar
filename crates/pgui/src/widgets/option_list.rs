//! The rows of a list box and of the popup of a dropdown, with everything that both can do: a
//! search, a highlight, the arrow keys and a scroll bar.

use std::fmt;

use crate::choice::SelectOption;
use crate::containers::ScrollArea;
use crate::graphics::{Texture, UvRect};
use crate::input::Key;
use crate::style::TextStyle;
use crate::ui::visuals::{HAIR, POPUP_ROUNDNESS, POPUP_ROW_LIFT};
use crate::ui::{Align2, Id, Painter, Sense, Ui};
use crate::widgets::{ListCursor, TextEdit};
use crate::{Color, Rect, Vec2};

const PADDING: f32 = 6.0;
const SEARCH_HEIGHT: f32 = 38.0;

const MIN_ROW_HEIGHT: f32 = 30.0;
const ROW_PADDING_Y: f32 = 5.0;

/// Labels in a face of their own can be taller than the usual text.
const PAINTED_ROW_HEIGHT: f32 = 36.0;

const ROW_INSET: f32 = 10.0;
const ROW_GAP: f32 = 10.0;
const CHECK: f32 = 14.0;

/// Finds the picture of an option.
type PictureOf<'a, T> = Box<dyn Fn(&T) -> Option<Texture> + 'a>;

/// Draws the labels of a list in another way than as plain text.
pub(super) trait LabelPainter<T> {
    /// Whether the option can be picked.
    fn is_usable(&self, ui: &Ui<'_>, value: &T) -> bool;

    /// Draws the label of `value`.
    fn paint(&self, ui: &mut Ui<'_>, area: Rect, value: &T, ink: Color);
}

/// Where a list is shown, which decides what its keys do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ListPlace {
    /// On a page. The arrow keys pick the next option at once while the list has the focus.
    Page { has_focus: bool },

    /// In a popup. The arrow keys move a highlight, and Enter picks what is under it.
    Popup { is_open: bool, just_opened: bool },
}

/// The options of a list and how they are shown.
pub(super) struct OptionList<'a, T> {
    pub(super) options: Vec<(T, String)>,
    pub(super) search_hint: Option<String>,
    pub(super) empty_text: String,
    pub(super) visible_rows: usize,
    pub(super) pictures: Option<(Vec2, PictureOf<'a, T>)>,
    pub(super) painter: Option<Box<dyn LabelPainter<T> + 'a>>,
}

/// What a list remembers between frames.
#[derive(Debug, Clone, Default)]
struct ListState {
    cursor: ListCursor,
    query: String,
    is_searching: bool,
}

impl<T: fmt::Debug> fmt::Debug for OptionList<'_, T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("OptionList")
            .field("options", &self.options)
            .field("search_hint", &self.search_hint)
            .finish_non_exhaustive()
    }
}

impl<T: PartialEq> OptionList<'_, T> {
    pub(super) fn new(
        options: impl IntoIterator<Item = impl SelectOption<T>>,
        visible_rows: usize,
    ) -> Self {
        let options = options.into_iter().map(SelectOption::into_parts).collect();

        Self {
            options,
            search_hint: None,
            empty_text: "Nothing found".to_owned(),
            visible_rows,
            pictures: None,
            painter: None,
        }
    }

    pub(super) fn position(&self, value: &T) -> Option<usize> {
        self.options.iter().position(|(option, _)| option == value)
    }

    // ---- The size -------------------------------------------------------------------------------

    pub(super) fn row_height(&self, ui: &Ui<'_>) -> f32 {
        if self.painter.is_some() {
            return PAINTED_ROW_HEIGHT;
        }

        let line = ui.ctx().line_height(TextStyle::Body);
        (line + ROW_PADDING_Y * 2.0).max(MIN_ROW_HEIGHT)
    }

    /// The number of rows in view when there is room for `room` pixels, and at least one.
    pub(super) fn rows_in(&self, ui: &Ui<'_>, room: f32) -> usize {
        let fitting = (room - self.height_with(ui, 0)).max(0.0) / self.row_height(ui);

        self.options
            .len()
            .min(self.visible_rows)
            .min(fitting as usize)
            .max(1)
    }

    /// The height of the list with `rows` rows in view.
    pub(super) fn height_with(&self, ui: &Ui<'_>, rows: usize) -> f32 {
        let search = if self.search_hint.is_some() {
            SEARCH_HEIGHT
        } else {
            0.0
        };

        search + PADDING * 2.0 + rows as f32 * self.row_height(ui)
    }

    /// The width with room for the longest label. Labels that are not plain text do not count.
    pub(super) fn natural_width(&self, ui: &Ui<'_>) -> f32 {
        if self.painter.is_some() {
            return 0.0;
        }

        let longest = self
            .options
            .iter()
            .map(|(_, label)| ui.ctx().text_width(TextStyle::Body, label))
            .fold(0.0, f32::max);

        let picture = match &self.pictures {
            Some((size, _)) => size.x + ROW_GAP,
            None => 0.0,
        };

        let bar = if self.options.len() > self.visible_rows {
            bar_space(ui)
        } else {
            0.0
        };

        let row = ROW_INSET * 2.0 + picture + longest + ROW_GAP + CHECK;
        let rows = row + bar + PADDING * 2.0;

        let search = match &self.search_hint {
            Some(hint) => search_field(hint, &mut String::new()).natural_width(ui),
            None => 0.0,
        };

        rows.max(search).ceil()
    }

    // ---- The list -------------------------------------------------------------------------------

    /// Shows the list with `rows` rows in view, across the width of `ui`. Returns the index of the
    /// option that was picked.
    pub(super) fn show(
        &self,
        ui: &mut Ui<'_>,
        id: Id,
        chosen: Option<usize>,
        rows: usize,
        place: ListPlace,
    ) -> Option<usize> {
        let (mut state, is_new) = self.current_state(ui, id, chosen, place);
        let mut found = self.matching(&state.query);

        // The keys come before the search, which would take them as well.
        let (key_pick, has_moved) = Self::take_keys(ui, &mut state, &found, chosen, rows, place);
        let has_searched = self.show_search(ui, id, &mut state, place);

        if has_searched {
            found = self.matching(&state.query);
            state.cursor = ListCursor::default();
        }

        let row_height = self.row_height(ui);
        let size = Vec2::new(
            ui.available_width(),
            rows as f32 * row_height + PADDING * 2.0,
        );

        let area = ui.allocate_space(size).inset(PADDING);
        let top_of = |row: usize| row as f32 * row_height;
        let row = state.cursor.row();

        let mut scroll = ScrollArea::vertical()
            .id_salt("options")
            .bleed(PADDING)
            .content_height(top_of(found.len()));

        if has_searched {
            scroll = scroll.jump_to(0.0);
        } else if is_new {
            scroll = scroll.jump_to(top_of(row) - (area.h - row_height) * 0.5);
        } else if has_moved {
            scroll = scroll.reveal(top_of(row)..top_of(row + 1));
        }

        let click_pick = if found.is_empty() {
            self.show_empty(ui, area);
            None
        } else {
            self.show_options(ui, area, scroll, &found, &mut state, chosen)
        };

        ui.ctx_mut().memory_mut().insert(id, state);

        click_pick
            .or(key_pick)
            .filter(|&index| self.is_usable(ui, index))
    }

    /// The state from the last frame, and whether the list was not there yet. It then starts at the
    /// chosen option.
    fn current_state(
        &self,
        ui: &mut Ui<'_>,
        id: Id,
        chosen: Option<usize>,
        place: ListPlace,
    ) -> (ListState, bool) {
        let last = ui.ctx_mut().memory_mut().take::<ListState>(id);
        let mut is_new = last.is_none();
        let mut state = last.unwrap_or_default();

        match place {
            ListPlace::Page { .. } => {
                let found = self.matching(&state.query);
                let row = found.iter().position(|&index| Some(index) == chosen);
                state.cursor = ListCursor::at(row.unwrap_or_default());
            }
            ListPlace::Popup {
                just_opened: true, ..
            } => {
                state = ListState {
                    cursor: ListCursor::at(chosen.unwrap_or_default()),
                    ..ListState::default()
                };

                is_new = true;
            }
            ListPlace::Popup { .. } => {}
        }

        (state, is_new)
    }

    /// The options whose labels contain `query`.
    fn matching(&self, query: &str) -> Vec<usize> {
        let wanted = query.trim().to_lowercase();
        let is_wanted = |label: &str| wanted.is_empty() || label.to_lowercase().contains(&wanted);

        (0..self.options.len())
            .filter(|&index| is_wanted(&self.options[index].1))
            .collect()
    }

    /// Answers the keys. Returns the option that they picked, and whether the highlight moved.
    fn take_keys(
        ui: &mut Ui<'_>,
        state: &mut ListState,
        found: &[usize],
        chosen: Option<usize>,
        rows: usize,
        place: ListPlace,
    ) -> (Option<usize>, bool) {
        let has_keys = match place {
            ListPlace::Page { has_focus } => has_focus || state.is_searching,
            ListPlace::Popup { is_open, .. } => is_open,
        };

        if !has_keys {
            return (None, false);
        }

        let has_moved = state
            .cursor
            .take_keys(ui, found.len(), rows.saturating_sub(1));

        let picks = match place {
            ListPlace::Page { .. } => has_moved,
            ListPlace::Popup { .. } => ui.input_mut().consume_key(Key::Enter),
        };

        // On a page the keys go on from the chosen option, or start at the top if it is not there.
        let is_chosen_shown = found.iter().any(|&index| Some(index) == chosen);
        if picks && !is_chosen_shown && matches!(place, ListPlace::Page { .. }) {
            state.cursor = ListCursor::default();
        }

        let picked = found.get(state.cursor.row()).copied();
        (picked.filter(|_| picks), has_moved)
    }

    /// Shows the search above the options, if there is one. Returns whether its text changed.
    fn show_search(
        &self,
        ui: &mut Ui<'_>,
        id: Id,
        state: &mut ListState,
        place: ListPlace,
    ) -> bool {
        let Some(hint) = &self.search_hint else {
            return false;
        };

        let just_opened = matches!(
            place,
            ListPlace::Popup {
                just_opened: true,
                ..
            }
        );

        let search = search_field(hint, &mut state.query)
            .id_salt(id)
            .focus_when(just_opened)
            .leaves_on_keys();

        let response = ui.add(search);
        state.is_searching = response.has_focus();

        let area = response.rect;
        let hair = ui.theme().tint(HAIR);
        ui.painter()
            .hline(area.x, area.right(), area.bottom(), hair);

        response.changed()
    }

    fn show_empty(&self, ui: &mut Ui<'_>, area: Rect) {
        let ink = ui.theme().text_faint;
        let style = TextStyle::Secondary;

        ui.painter()
            .text_in(area, Align2::CENTER, style, &self.empty_text, ink);
    }

    /// Shows the options in `found`. Returns the one that was clicked.
    fn show_options(
        &self,
        ui: &mut Ui<'_>,
        area: Rect,
        scroll: ScrollArea,
        found: &[usize],
        state: &mut ListState,
        chosen: Option<usize>,
    ) -> Option<usize> {
        let height = self.row_height(ui);
        let is_scrolling = found.len() as f32 * height > area.h;

        // The check marks stay clear of the scroll bar.
        let width = if is_scrolling {
            area.w - bar_space(ui)
        } else {
            area.w
        };

        let mut clicked = None;
        let mut list = ui.child(area, ui.layout());

        scroll.show(&mut list, |ui| {
            ui.set_spacing(0.0);

            for (row, &index) in found.iter().enumerate() {
                let space = ui.allocate_space(Vec2::new(width, height));
                let place = space.with_size(width, height);

                if ui.is_visible(place)
                    && self.show_option(ui, place, index, row, &mut state.cursor, chosen)
                {
                    clicked = Some(index);
                }
            }
        });

        clicked
    }

    /// Shows one option. Returns whether it was clicked.
    fn show_option(
        &self,
        ui: &mut Ui<'_>,
        place: Rect,
        index: usize,
        row: usize,
        cursor: &mut ListCursor,
        chosen: Option<usize>,
    ) -> bool {
        const RADIUS: f32 = 6.0;

        let (value, label) = &self.options[index];
        let is_usable = self.is_usable(ui, index);

        let id = ui.make_id(("option", index));
        let touch = ui.interact(place, id, Sense::CLICK.keeping_focus());
        if touch.hovered {
            cursor.point_at(ui, row);
        }

        let is_lit = is_usable && cursor.row() == row;
        let lit = ui.ctx_mut().animate_bool(id.with("highlight"), is_lit);

        let mut content = place.inset_xy(ROW_INSET, 0.0);
        let check = content.split_right(CHECK).centered(CHECK, CHECK);
        content.split_right(ROW_GAP);

        let mut painter = ui.painter();
        let theme = *painter.theme();
        let accent = painter.accent();
        painter.with_roundness(POPUP_ROUNDNESS, |painter| {
            painter.rect(place, RADIUS, theme.tint(POPUP_ROW_LIFT * lit));
        });

        if let Some((size, picture_of)) = &self.pictures {
            let area = content.split_left(size.x).centered(size.x, size.y);
            content.split_left(ROW_GAP);

            if let Some(picture) = picture_of(value) {
                paint_picture(&mut painter, area, picture);
            }
        }

        if chosen == Some(index) {
            painter.check(check, accent);
        }

        let ink = if is_usable {
            theme.text
        } else {
            theme.text_faint
        };

        match &self.painter {
            Some(labels) => labels.paint(ui, content, value, ink),
            None => painter.text_in(content, Align2::LEFT_CENTER, TextStyle::Body, label, ink),
        }

        touch.clicked()
    }

    fn is_usable(&self, ui: &Ui<'_>, index: usize) -> bool {
        self.painter
            .as_ref()
            .is_none_or(|labels| labels.is_usable(ui, &self.options[index].0))
    }
}

/// The room beside the rows for the scroll bar.
fn bar_space(ui: &Ui<'_>) -> f32 {
    ui.style().spacing.scrollbar_width + PADDING
}

/// Paints a picture as large as fits in `area`, without stretching it.
fn paint_picture(painter: &mut Painter<'_>, area: Rect, picture: Texture) {
    let aspect = picture.aspect();
    let width = area.w.min(area.h * aspect);
    let fitted = area.centered(width, width / aspect);

    painter.image(fitted, picture.id, Color::WHITE, 0.0, UvRect::FULL);
}

/// The field above the options that says `hint` until something is typed.
fn search_field<'a>(hint: &str, query: &'a mut String) -> TextEdit<'a> {
    const MAX_LENGTH: usize = 48;

    TextEdit::new(query)
        .hint(hint)
        .text_style(TextStyle::Secondary)
        .max_length(MAX_LENGTH)
        .height(SEARCH_HEIGHT)
        .search()
        .frameless()
}
