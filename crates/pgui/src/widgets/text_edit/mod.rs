//! A single-line text field bound to a `String`.
//!
//! Editing (selection, words, undo, clipboard) comes from [`crate::text::editor::TextEditor`].
//! This module adds focus, pointer handling, scrolling, the caret and drawing. The editor lives in
//! the context's memory under the field's id, and the application's `String` stays the source of
//! truth: if the application changes it, the field follows.

mod caret;
mod sample;
mod typed;

use std::time::{Duration, Instant};

use caret::CaretMotion;
use typed::TypedLetters;
use zeroize::Zeroizing;

pub use sample::CaretSample;

use crate::input::{InputEvent, Key, Modifiers};
use crate::overlays::{MenuItem, tooltip};
use crate::style::visuals::{FieldLook, FieldState};
use crate::style::{CaretShape, Icon, TextStyle, visuals};
use crate::text::editor::{Clipboard, Press, TextEdit as EditCommand, TextEditor};
use crate::ui::{Align2, Id, Layer, Layout, Painter, Response, Sense, Ui, Widget};
use crate::{Color, Rect, Vec2};

const PADDING: f32 = 8.0;
const HIGHLIGHT_INSET: f32 = 4.0;
const HIGHLIGHT_OVERHANG: f32 = 2.0;
const SELECTION_ALPHA: u8 = 70;
const MASK: char = '\u{2022}';

const CARET_WIDTH: f32 = 1.5;
const UNDERLINE_HEIGHT: f32 = 2.0;
const BLINK_HALF_PERIOD: f32 = 0.5;

/// Block and underline carets are as wide as this at the end of the text.
const END_OF_TEXT_CELL: &str = "0";

const SEARCH_INSET: f32 = 10.0;
const SEARCH_ICON: f32 = 13.0;
const SEARCH_GAP: f32 = 7.0;
const CLEAR_MARGIN: f32 = 8.0;

/// A single-line text field.
#[derive(Debug)]
#[must_use = "add it with `ui.add(...)` or `.show(ui)`"]
pub struct TextEdit<'a> {
    text: &'a mut String,
    hint: String,
    id_salt: Option<Id>,
    width: Option<f32>,
    height: Option<f32>,
    text_style: TextStyle,
    max_length: Option<usize>,
    accepts: Option<fn(char) -> bool>,
    look: Option<FieldLook>,
    failed: bool,
    search: bool,
    leaves_on_keys: bool,
    is_secret: bool,
    masked: bool,
    catches_typing: bool,
    is_wanted: bool,
    holds_focus: bool,
    prefix: Option<Prefix>,
    padding: f32,
    trailing: f32,
    trailing_margin: f32,
}

/// Fixed text at the start of a field.
#[derive(Debug)]
struct Prefix {
    text: String,
    style: TextStyle,
    min_width: f32,
    gap: f32,

    /// The blend into the accent colour while the field has focus.
    accent: f32,
}

/// The result of showing a [`TextEdit`], with more than the usual [`Response`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextEditResponse<R = ()> {
    /// The field's response. `changed` is set when the text was edited.
    pub response: Response,

    /// Enter was pressed while the field had focus. The key press itself is left for others, such
    /// as a dialog that saves on Enter.
    pub submitted: bool,

    /// The value returned by the controls inside the field.
    pub inner: R,
}

/// Whether something was typed that can begin a word. A space or a shortcut cannot.
fn has_typed(ui: &Ui<'_>) -> bool {
    ui.input().events().any(|event| {
        matches!(event, InputEvent::Character(character)
            if !character.is_control() && !character.is_whitespace())
    })
}

impl<'a> TextEdit<'a> {
    /// A field that edits `text`.
    pub fn new(text: &'a mut String) -> Self {
        Self {
            text,
            hint: String::new(),
            id_salt: None,
            width: None,
            height: None,
            text_style: TextStyle::Body,
            max_length: None,
            accepts: None,
            look: Some(FieldLook::Strong),
            failed: false,
            search: false,
            leaves_on_keys: false,
            is_secret: false,
            masked: false,
            catches_typing: false,
            is_wanted: false,
            holds_focus: false,
            prefix: None,
            padding: PADDING,
            trailing: 0.0,
            trailing_margin: PADDING,
        }
    }

    /// Placeholder text shown while the field is empty.
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = hint.into();
        self
    }

    /// Gives the field a stable id. Fields without one are told apart by their hint.
    pub fn id_salt(mut self, salt: impl std::hash::Hash) -> Self {
        self.id_salt = Some(Id::new(salt));
        self
    }

    /// Sets the width (the available width by default).
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Sets the height (the style's control height by default).
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// Sets the text style ([`TextStyle::Body`] by default).
    pub fn text_style(mut self, style: TextStyle) -> Self {
        self.text_style = style;
        self
    }

    /// Limits the length in characters.
    pub fn max_length(mut self, length: usize) -> Self {
        self.max_length = Some(length);
        self
    }

    /// Only takes characters that `accepts` returns true for, such as `|c| c.is_ascii_digit()`.
    pub fn accepts(mut self, accepts: fn(char) -> bool) -> Self {
        self.accepts = Some(accepts);
        self
    }

    /// Sets how the field's background looks.
    pub fn look(mut self, look: FieldLook) -> Self {
        self.look = Some(look);
        self
    }

    /// Leaves out the field's own background and outline.
    ///
    /// This suits fields on a surface that already frames them, like the top of a search panel.
    pub fn frameless(mut self) -> Self {
        self.look = None;
        self
    }

    /// Rings the field in the error colour, for values that were refused.
    pub fn failed(mut self, failed: bool) -> Self {
        self.failed = failed;
        self
    }

    /// Shows a search lens before the text and a × that clears it. In a framed search field, Escape
    /// clears the text first and then leaves the field.
    pub fn search(mut self) -> Self {
        self.search = true;
        self
    }

    /// Handles Escape and Enter like a framed search field does, for a [frameless](Self::frameless)
    /// one on a surface that does not use these keys itself.
    pub fn leaves_on_keys(mut self) -> Self {
        self.leaves_on_keys = true;
        self
    }

    /// Makes this a field for a password, hidden behind dots while `masked` is true. A masked field
    /// also refuses to copy or cut, and keeps no undo history.
    ///
    /// Typing leaves no copies of the password in memory. Bind the field to a string that is wiped
    /// when it is dropped, and nothing is left of it afterwards.
    pub fn password(mut self, masked: bool) -> Self {
        self.is_secret = true;
        self.masked = masked;
        self
    }

    /// Lets people start typing without clicking the field first. It takes the focus with the first
    /// character while nothing else has it.
    pub fn catches_typing(mut self, catches_typing: bool) -> Self {
        self.catches_typing = catches_typing;
        self
    }

    /// Takes the focus and selects the text in a frame where `is_wanted` is true, such as when a
    /// shortcut for the field was pressed.
    pub fn focus_when(mut self, is_wanted: bool) -> Self {
        self.is_wanted = is_wanted;
        self
    }

    /// Takes the focus back whenever something else has it, for a search that is always typed into.
    pub fn holds_focus(mut self) -> Self {
        self.holds_focus = true;
        self
    }

    /// Sets the space between the text and the ends of the field.
    pub fn padding(mut self, padding: f32) -> Self {
        self.padding = padding;
        self
    }

    /// Shows a small label inside the field, before the text. Fields with the same `min_width` line
    /// up under each other.
    pub fn label(mut self, label: impl Into<String>, min_width: f32) -> Self {
        self.prefix = Some(Prefix {
            text: label.into(),
            style: TextStyle::Secondary,
            min_width,
            gap: 6.0,
            accent: 0.0,
        });

        self
    }

    /// Shows a symbol that belongs to the value but is not typed, such as `#` or `$`.
    pub fn symbol(mut self, symbol: impl Into<String>) -> Self {
        self.prefix = Some(Prefix {
            text: symbol.into(),
            style: TextStyle::Body,
            min_width: 0.0,
            gap: 4.0,
            accent: 0.6,
        });

        self
    }

    /// Sets how far controls inside the field stay from its right end.
    pub fn trailing_margin(mut self, margin: f32) -> Self {
        self.trailing_margin = margin;
        self
    }

    /// The id this field gets in `ui`, to give it focus from outside.
    pub fn id_in(&self, ui: &Ui<'_>) -> Id {
        let salt = self.id_salt.unwrap_or_else(|| Id::new(&self.hint));
        ui.make_id(("text_edit", salt))
    }

    /// The width that shows the hint in full, to see how narrow the field can be. Controls inside
    /// the field come on top of it.
    pub fn natural_width(&self, ui: &Ui<'_>) -> f32 {
        let hint = ui.ctx().text_width(self.text_style, &self.hint);
        (self.width_around_text(ui) + hint).ceil()
    }

    /// The width that shows all of `text` with the caret behind it.
    pub fn width_for(&self, ui: &Ui<'_>, text: &str) -> f32 {
        let text = ui.ctx().text_width(self.text_style, text);
        (self.width_around_text(ui) + text + CARET_WIDTH).ceil()
    }

    /// The width that everything beside the text takes.
    fn width_around_text(&self, ui: &Ui<'_>) -> f32 {
        const ANY_WIDTH: f32 = 1000.0;

        let field = Rect::new(0.0, 0.0, ANY_WIDTH, 0.0);
        field.w - self.areas(ui, field).text.w
    }

    /// Shows the field and reports edits and submission.
    pub fn show(self, ui: &mut Ui<'_>) -> TextEditResponse {
        self.show_with(ui, 0.0, |_| {})
    }

    /// Shows a password field with an eye that shows and hides what was typed.
    pub fn show_password(self, ui: &mut Ui<'_>, eye: RevealButton<'_>) -> TextEditResponse {
        self.password(*eye.masked).show_with(ui, eye.size, |ui| {
            ui.add(eye);
        })
    }

    /// Shows the field with controls inside its right end, laid out from right to left in the last
    /// `trailing` pixels.
    pub fn show_with<R>(
        mut self,
        ui: &mut Ui<'_>,
        trailing: f32,
        add: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> TextEditResponse<R> {
        self.trailing = trailing;

        let id = self.id_in(ui);
        let size = Vec2::new(
            self.width.unwrap_or_else(|| ui.available_width()),
            self.height.unwrap_or(ui.style().spacing.control_height),
        );

        let mut response = ui.allocate_with_id(id, size, Sense::TEXT);
        let areas = self.areas(ui, response.rect);

        let mut state = self.take_state(ui, id);
        if self.is_wanted {
            state.editor.select_all();
            ui.ctx_mut().request_focus(id);
        } else if self.holds_focus && response.enabled && ui.is_interactive() {
            ui.ctx_mut().request_focus(id);
        }

        self.handle_pointer(ui, &mut state, &response, areas.text);
        let submitted = self.handle_keys(ui, &mut state, &response);
        Self::show_menu(ui, &mut state, &response);

        if state.editor.value() != self.text.as_str() {
            state.editor.value().clone_into(self.text);
            response.mark_changed();
        }

        self.paint(ui, &mut state, &response, &areas);
        ui.ctx_mut().memory_mut().insert(id, state);

        // The controls inside come last, so they take the pointer before the field does.
        if self.search && self.show_clear_button(ui, id, areas.clear) {
            response.mark_changed();
        }

        let inner = add(&mut ui.child(areas.trailing, Layout::right_to_left()));

        TextEditResponse {
            response,
            submitted,
            inner,
        }
    }

    fn areas(&self, ui: &Ui<'_>, field: Rect) -> FieldAreas {
        let mut rest = field;
        let mut areas = FieldAreas::default();

        if self.search {
            rest.split_left(SEARCH_INSET);
            areas.lens = rest
                .split_left(SEARCH_ICON)
                .centered(SEARCH_ICON, SEARCH_ICON);

            // The text brings its own padding, which is part of the gap.
            rest.split_left(SEARCH_GAP);

            rest.split_right(CLEAR_MARGIN);
            areas.clear = rest
                .split_right(SEARCH_ICON)
                .centered(SEARCH_ICON, SEARCH_ICON);

            rest.split_right(SEARCH_GAP * 0.5);
        }

        if self.trailing > 0.0 {
            rest.split_right(self.trailing_margin);
            areas.trailing = rest.split_right(self.trailing);
        }

        areas.text = rest.inset_xy(self.padding, 0.0);
        if let Some(prefix) = &self.prefix {
            let width = ui.ctx().text_width(prefix.style, &prefix.text).ceil();
            areas.prefix = areas.text.split_left(width.max(prefix.min_width));
            areas.text.split_left(prefix.gap);
        }

        areas
    }

    fn take_state(&mut self, ui: &mut Ui<'_>, id: Id) -> EditState {
        let mut state = ui
            .ctx_mut()
            .memory_mut()
            .take::<EditState>(id)
            .unwrap_or_default();

        state.editor.masked = self.masked;

        if let Some(accepts) = self.accepts {
            state.editor.accepts = accepts;
        }

        if let Some(length) = self.max_length {
            state.editor.set_max_length(length);
        }

        if self.is_secret {
            state.editor.hold_secret_of(self.text);
        }

        if state.editor.value() != self.text.as_str() {
            state.editor.set_value(self.text);
        }

        state
    }

    /// Places the caret, extends the selection by dragging, and selects words and all of the text
    /// by multi-clicks.
    fn handle_pointer(
        &self,
        ui: &mut Ui<'_>,
        state: &mut EditState,
        response: &Response,
        text: Rect,
    ) {
        let now = ui.input().time;
        let pointer = ui.input().pointer;

        if let Some(position) = response.pointer {
            let index = state.index_at(ui, self.text_style, text, position.x);

            if response.pressed {
                state.editor.press(Press {
                    index,
                    x: position.x,
                    at: now,
                    extend: pointer.press.is_some_and(|press| press.modifiers.shift),
                });

                state.blink_start = now;
            } else if response.is_pointer_down_on
                && state.editor.is_selecting()
                && state.editor.drag_to(index)
            {
                state.blink_start = now;
            }
        }

        if response.secondary_clicked
            && let Some(position) = pointer.secondary_click
        {
            let index = state.index_at(ui, self.text_style, text, position.x);
            state.editor.right_click_at(index);
            ui.ctx_mut().request_focus(response.id);
        }

        if pointer.release.is_some() && state.editor.is_selecting() {
            state.editor.release();
        }
    }

    /// Edits the text while the field has focus. Returns whether Enter was pressed.
    fn handle_keys(&self, ui: &mut Ui<'_>, state: &mut EditState, response: &Response) -> bool {
        if response.gained_focus {
            state.blink_start = ui.input().time;
        }

        let is_caught = self.catches_typing
            && response.enabled
            && ui.ctx().focused().is_none()
            && (ui.layer() >= Layer::Foreground || !ui.ctx().is_dialog_open())
            && has_typed(ui);

        if is_caught {
            ui.ctx_mut().request_focus(response.id);
            state.blink_start = ui.input().time;
        }

        if !response.has_focus && !is_caught {
            return false;
        }

        let submitted = ui.input().key_pressed(Key::Enter);

        if self.leaves_on_keys || (self.search && self.look.is_some()) {
            Self::leave_search_on_key(ui, state);
        }

        for event in ui.input_mut().take_text_events() {
            let edited = match event {
                InputEvent::KeyDown { key, modifiers } => {
                    state.press_key(key, modifiers, ui.ctx_mut().clipboard())
                }
                InputEvent::Character(character) => state.type_char(character),
                _ => false,
            };

            if edited {
                state.blink_start = ui.input().time;
            }
        }

        submitted
    }

    /// Escape empties a search first and leaves it once it is empty. Enter leaves it at once.
    fn leave_search_on_key(ui: &mut Ui<'_>, state: &mut EditState) {
        let escaped = ui.input_mut().consume_key(Key::Escape);

        if escaped && !state.editor.value().is_empty() {
            state.editor.set_value("");
        } else if escaped || ui.input_mut().consume_key(Key::Enter) {
            ui.ctx_mut().clear_focus();
        }
    }

    /// The right-click menu with the clipboard commands.
    fn show_menu(ui: &mut Ui<'_>, state: &mut EditState, response: &Response) {
        const COMMANDS: [(&str, &str, EditCommand); 4] = [
            ("Cut", "X", EditCommand::Cut),
            ("Copy", "C", EditCommand::Copy),
            ("Paste", "V", EditCommand::Paste),
            ("Select all", "A", EditCommand::SelectAll),
        ];

        let chosen = ui.context_menu(response, |ui| {
            let mut chosen = None;

            for (label, letter, command) in COMMANDS {
                let clipboard = ui.ctx_mut().clipboard();
                let item = MenuItem::new(label)
                    .shortcut(crate::input::shortcut_label(letter))
                    .enabled(state.editor.can_apply(command, clipboard));

                if ui.add(item).clicked() {
                    chosen = Some(command);
                }
            }

            chosen
        });

        if let Some(command) = chosen.flatten() {
            state.editor.apply(command, ui.ctx_mut().clipboard());
            state.blink_start = ui.input().time;
            ui.ctx_mut().request_focus(response.id);
        }
    }

    /// Shows the × that empties a search. Returns whether it was clicked.
    fn show_clear_button(&mut self, ui: &mut Ui<'_>, field: Id, area: Rect) -> bool {
        const REACH: f32 = 3.0;
        const CROSS_INSET: f32 = 1.5;

        if self.text.is_empty() {
            return false;
        }

        let id = field.with("clear");
        let touch = ui.interact(area.outset(REACH), id, Sense::CLICK);
        let hover = ui.ctx_mut().animate_bool(id, touch.hovered);

        let theme = *ui.theme();
        let ink = theme.text_faint.mix(theme.text, hover);
        ui.painter().small_cross(area.inset(CROSS_INSET), ink);

        if touch.clicked() {
            self.text.clear();
            ui.ctx_mut().request_focus(field);
        }

        touch.clicked()
    }

    fn paint(
        &self,
        ui: &mut Ui<'_>,
        state: &mut EditState,
        response: &Response,
        areas: &FieldAreas,
    ) {
        let focus = ui
            .ctx_mut()
            .animate_bool(response.id.with("focus"), response.has_focus);

        let hover = ui.ctx_mut().animate_bool(response.id, response.hovered);
        let theme = *ui.theme();

        if let Some(look) = self.look {
            let radius = match look {
                FieldLook::Strong | FieldLook::Quiet => ui.style().radii.field,
                FieldLook::Toolbar => ui.style().radii.control,
            };

            let reaction = FieldState {
                hover,
                focus,
                failed: self.failed,
            };

            visuals::field_surface(&mut ui.painter(), response.rect, radius, look, reaction);
        }

        if self.search {
            let ink = if response.has_focus || !self.text.is_empty() {
                theme.text_dim
            } else {
                theme.text_faint
            };

            ui.painter().magnifier(areas.lens, ink);
        }

        if let Some(prefix) = &self.prefix {
            let accent = ui.style().accent;
            let ink = theme.text_faint.mix(accent, prefix.accent * focus);

            ui.painter().text_in(
                areas.prefix,
                Align2::LEFT_CENTER,
                prefix.style,
                &prefix.text,
                ink,
            );
        }

        state.typed.advance(ui.ctx());

        let line = TextLine::new(ui, state, self.text_style, areas.text);
        let caret = Self::advance_caret(ui, state, response, &line);
        let accent = ui.style().accent;

        let mut painter = ui.painter();
        painter.clipped(areas.text, |painter| {
            if response.has_focus && state.editor.has_selection() {
                let color = accent.with_alpha(SELECTION_ALPHA);
                painter.rect(line.selection, 0.0, color);
            }

            if line.shown.is_empty() {
                painter.text_in(
                    areas.text,
                    Align2::LEFT_CENTER,
                    self.text_style,
                    &self.hint,
                    theme.text_faint,
                );
            }
        });

        // The caret is not clipped, so one that flies over from another field shows on its way.
        // The text goes on top of it.
        if let Some(caret) = &caret {
            painter.polygon(&caret.trail.points, &caret.trail.colors);
            painter.rect(caret.rect, 0.0, caret.color);
        }

        painter.clipped(areas.text, |painter| {
            line.paint(painter, self.text_style, theme.text, &state.typed);

            // A block caret shows the character under it in a contrasting colour, as a terminal
            // does.
            if let Some(caret) = &caret
                && painter.style().caret.shape == CaretShape::Block
            {
                let ink = theme.contrasting_text(caret.color);
                painter.clipped(caret.rect, |painter| {
                    line.paint(painter, self.text_style, ink, &state.typed);
                });
            }
        });
    }

    /// Moves the caret and returns how to draw it, or nothing while it is hidden.
    fn advance_caret(
        ui: &mut Ui<'_>,
        state: &mut EditState,
        response: &Response,
        line: &TextLine,
    ) -> Option<VisibleCaret> {
        if !response.has_focus {
            state.caret = None;
            return None;
        }

        let style = ui.style().caret;
        let size = match style.shape {
            CaretShape::Bar => Vec2::new(CARET_WIDTH, line.highlight.h),
            CaretShape::Block => Vec2::new(line.next_char_width, line.highlight.h),
            CaretShape::Underline => Vec2::new(line.next_char_width, UNDERLINE_HEIGHT),
        };

        let origin = line.highlight.origin();
        let target = Vec2::new(line.caret_x - origin.x, line.highlight.h - size.y);

        // A sample looks focused without having the focus. Its caret stays out of the real fields.
        let is_real = ui.ctx().focused() == Some(response.id);
        let layer = ui.layer();

        let mut motion = state.caret.unwrap_or_else(|| {
            if is_real {
                CaretMotion::entering(ui.ctx(), target, origin, layer)
            } else {
                CaretMotion::at(target)
            }
        });

        motion.advance(ui.ctx(), target);
        if is_real {
            motion.remember(ui.ctx_mut(), origin, layer);
        }

        state.caret = Some(motion);

        if style.blink && !is_blinked_on(ui, state.blink_start) {
            return None;
        }

        let color = style.color.unwrap_or(ui.style().accent);
        let place = origin + motion.head;

        Some(VisibleCaret {
            rect: Rect::new(place.x, place.y, size.x, size.y),
            trail: motion.trail(origin, size, color, style.trail),
            color,
        })
    }
}

impl Widget for TextEdit<'_> {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        self.show(ui).response
    }
}

/// The state of a field between frames.
#[derive(Debug, Clone)]
struct EditState {
    editor: TextEditor,
    typed: TypedLetters,
    scroll_x: f32,
    caret: Option<CaretMotion>,
    blink_start: Instant,
}

impl Default for EditState {
    fn default() -> Self {
        Self {
            editor: TextEditor::default(),
            typed: TypedLetters::default(),
            scroll_x: 0.0,
            caret: None,
            blink_start: Instant::now(),
        }
    }
}

impl EditState {
    /// Types one character, which fades in. Returns whether the field took it.
    fn type_char(&mut self, character: char) -> bool {
        let is_taken = self.editor.type_char(character);

        if is_taken {
            let before_caret = &self.editor.value()[..self.editor.cursor()];
            self.typed.push(before_caret.chars().count());
        }

        is_taken
    }

    /// Handles a key press. Returns whether the editor used the key.
    fn press_key(&mut self, key: Key, modifiers: Modifiers, clipboard: &mut dyn Clipboard) -> bool {
        let is_used = self.editor.press_key(key, modifiers, clipboard);
        if is_used {
            self.typed.clear();
        }

        is_used
    }

    /// The text as it is drawn: dots while masked. It is wiped after use, like the password that it
    /// may be.
    fn shown_text(&self) -> Zeroizing<String> {
        let value = self.editor.value();

        Zeroizing::new(if self.editor.masked {
            MASK.to_string().repeat(value.chars().count())
        } else {
            value.to_owned()
        })
    }

    /// Converts a byte index of the value to one of the drawn text.
    fn shown_index(&self, value_index: usize) -> usize {
        if self.editor.masked {
            let characters = self.editor.value()[..value_index].chars().count();
            characters * MASK.len_utf8()
        } else {
            value_index
        }
    }

    /// Converts a byte index of the drawn text to one of the value.
    fn value_index(&self, shown_index: usize) -> usize {
        if !self.editor.masked {
            return shown_index;
        }

        let value = self.editor.value();
        let characters = shown_index / MASK.len_utf8();

        value
            .char_indices()
            .nth(characters)
            .map_or(value.len(), |(index, _)| index)
    }

    /// The byte index in the value closest to `x`.
    fn index_at(&self, ui: &Ui<'_>, style: TextStyle, area: Rect, x: f32) -> usize {
        let Some(fonts) = ui.ctx().fonts() else {
            return 0;
        };

        let offset = x - (area.x - self.scroll_x);
        let shown = self.shown_text();

        self.value_index(crate::text::index_at(style.font(fonts), &shown, offset))
    }
}

/// The areas of a field's parts.
#[derive(Debug, Clone, Copy, Default)]
struct FieldAreas {
    prefix: Rect,

    text: Rect,
    lens: Rect,
    clear: Rect,
    trailing: Rect,
}

/// The measured text of a field, scrolled so the caret is in view.
#[derive(Debug)]
struct TextLine {
    shown: Zeroizing<String>,

    /// The start of the text. It is left of the field's text area once it is scrolled.
    origin: Vec2,

    /// The band behind the text that the caret and the selection fill.
    highlight: Rect,

    selection: Rect,
    caret_x: f32,
    next_char_width: f32,
}

impl TextLine {
    fn new(ui: &Ui<'_>, state: &mut EditState, style: TextStyle, area: Rect) -> Self {
        let shown = state.shown_text();
        let width_up_to = |index: usize| ui.ctx().text_width(style, &shown[..index]);

        let caret_index = state.shown_index(state.editor.cursor());
        let caret_offset = width_up_to(caret_index);
        let text_width = width_up_to(shown.len());

        let room = (area.w - CARET_WIDTH).max(0.0);
        state.scroll_x = state
            .scroll_x
            .clamp(caret_offset - room, caret_offset)
            .clamp(0.0, (text_width - room).max(0.0));

        let line_height = ui.ctx().line_height(style);
        let left = area.x - state.scroll_x;
        let band = area.centered(area.w, line_height + HIGHLIGHT_OVERHANG * 2.0);
        let highlight = band.intersect(area.inset_xy(0.0, HIGHLIGHT_INSET));

        let range = state.editor.selection();
        let selection_start = left + width_up_to(state.shown_index(range.start));
        let selection_end = left + width_up_to(state.shown_index(range.end));

        let next_char = shown[caret_index..]
            .chars()
            .next()
            .map_or(END_OF_TEXT_CELL.to_owned(), String::from);

        let next_char_width = ui.ctx().text_width(style, &next_char).max(CARET_WIDTH);

        Self {
            origin: Vec2::new(left, area.center().y - line_height * 0.5),
            highlight,
            selection: Rect::new(
                selection_start,
                highlight.y,
                selection_end - selection_start,
                highlight.h,
            ),
            caret_x: left + caret_offset,
            next_char_width,
            shown,
        }
    }

    fn paint(
        &self,
        painter: &mut Painter<'_>,
        style: TextStyle,
        color: Color,
        typed: &TypedLetters,
    ) {
        painter.text_by_letter(self.origin, style, &self.shown, |letter| {
            color.faded_by(typed.opacity(letter))
        });
    }
}

/// A caret in the shown half of its blink.
#[derive(Debug)]
struct VisibleCaret {
    rect: Rect,
    trail: caret::Trail,
    color: Color,
}

/// Whether the caret is in the shown half of its blink. Also asks for the frame that changes it.
fn is_blinked_on(ui: &Ui<'_>, blink_start: Instant) -> bool {
    let since_start = ui.input().time.saturating_duration_since(blink_start);
    let half_periods = since_start.as_secs_f32() / BLINK_HALF_PERIOD;

    let until_next = (1.0 - half_periods.fract()) * BLINK_HALF_PERIOD;
    ui.ctx()
        .request_repaint_after(Duration::from_secs_f32(until_next));

    (half_periods as u32).is_multiple_of(2)
}

/// The eye inside a password field.
#[derive(Debug)]
#[must_use = "add it with `ui.add(...)`"]
pub struct RevealButton<'a> {
    masked: &'a mut bool,
    size: f32,
    icon_size: f32,
}

impl<'a> RevealButton<'a> {
    /// An eye of `size` that flips `masked`.
    pub fn new(masked: &'a mut bool, size: f32) -> Self {
        Self {
            masked,
            size,
            icon_size: size,
        }
    }

    /// Draws the eye smaller than the area that can be clicked.
    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = size;
        self
    }
}

impl Widget for RevealButton<'_> {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        let id = ui.next_auto_id();
        let response = ui.allocate_with_id(
            id,
            Vec2::new(self.size, self.size),
            Sense::CLICK.keeping_focus(),
        );

        let hover = ui.ctx_mut().animate_bool(id, response.hovered);

        let (icon, name) = if *self.masked {
            (Icon::EyeOff, "Show password")
        } else {
            (Icon::Eye, "Hide password")
        };

        let theme = *ui.theme();
        let ink = theme.text_dim.mix(theme.text, hover);
        let glyph = response.rect.centered(self.icon_size, self.icon_size);
        ui.painter().icon(glyph, icon, ink);
        tooltip(ui, &response, name);

        if response.clicked() {
            *self.masked = !*self.masked;
        }

        response
    }
}

impl Ui<'_> {
    /// A text field over the available width.
    pub fn text_edit(&mut self, text: &mut String) -> Response {
        self.add(TextEdit::new(text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{Context, RawInput};

    fn type_character(ctx: &mut Context, text: &mut String, character: char) {
        for events in [vec![], vec![InputEvent::Character(character)]] {
            let raw = RawInput {
                events,
                ..RawInput::default()
            };

            ctx.run(raw, |ui| {
                TextEdit::new(text).search().catches_typing(true).show(ui);
            });
        }
    }

    #[test]
    fn a_field_that_catches_typing_keeps_the_first_character() {
        let mut ctx = Context::new();
        let mut text = String::new();

        type_character(&mut ctx, &mut text, 'a');
        type_character(&mut ctx, &mut text, 'b');

        assert_eq!(text, "ab");
        assert!(ctx.focused().is_some());
    }

    #[test]
    fn the_natural_width_has_room_for_the_whole_hint() {
        const HINT: &str = "Search accounts";

        let mut ctx = Context::new();
        ctx.run(RawInput::default(), |ui| {
            let mut text = String::new();
            let field = TextEdit::new(&mut text).search().hint(HINT);
            let area = Rect::new(0.0, 0.0, field.natural_width(ui), 30.0);
            let room = field.areas(ui, area).text.w;

            assert!(room >= ui.ctx().text_width(TextStyle::Body, HINT));
            assert!(room < ui.ctx().text_width(TextStyle::Body, HINT) + 1.0);
        });
    }

    #[test]
    fn a_space_does_not_start_a_search() {
        let mut ctx = Context::new();
        let mut text = String::new();

        type_character(&mut ctx, &mut text, ' ');

        assert_eq!(text, "");
        assert_eq!(ctx.focused(), None);
    }

    /// Shows a password field that has the keyboard while `event` happens. Returns its id.
    fn show_password(
        ctx: &mut Context,
        password: &mut String,
        masked: bool,
        event: Option<InputEvent>,
    ) -> Id {
        let raw = RawInput {
            events: event.into_iter().collect(),
            ..RawInput::default()
        };

        let mut id = Id::ROOT;
        ctx.run(raw, |ui| {
            let field = TextEdit::new(password).max_length(256).password(masked);
            id = field.holds_focus().show(ui).response.id;
        });

        id
    }

    #[test]
    fn a_password_leaves_no_copies_behind_while_it_is_typed() {
        const LENGTH: usize = 200;

        let mut ctx = Context::new();
        let mut password = String::new();

        let id = show_password(&mut ctx, &mut password, true, None);
        let places = |ctx: &mut Context, password: &str| {
            let state = ctx.memory_mut().data_mut::<EditState>(id);
            [password.as_ptr(), state.editor.value().as_ptr()]
        };

        let before = places(&mut ctx, &password);
        for _ in 0..LENGTH {
            let typed = InputEvent::Character('x');
            show_password(&mut ctx, &mut password, true, Some(typed));
        }

        assert_eq!(password.len(), LENGTH);
        assert_eq!(places(&mut ctx, &password), before);
    }

    #[test]
    fn a_pasted_password_keeps_its_spaces_whether_it_is_shown_or_not() {
        for masked in [true, false] {
            let mut ctx = Context::new();
            let mut password = String::new();

            show_password(&mut ctx, &mut password, masked, None);
            ctx.clipboard().set_text(" with spaces ");

            let paste = InputEvent::KeyDown {
                key: Key::Letter('v'),
                modifiers: Modifiers {
                    shortcut: true,
                    ..Modifiers::default()
                },
            };

            show_password(&mut ctx, &mut password, masked, Some(paste));
            assert_eq!(password, " with spaces ");
        }
    }

    /// Two fields below each other and a sample, as on a settings page.
    struct Page {
        ctx: Context,
        now: Instant,
        fields: [(Id, Rect); 2],
        texts: [String; 2],
    }

    impl Page {
        fn new() -> Self {
            let mut page = Self {
                ctx: Context::new(),
                now: Instant::now(),
                fields: [(Id::ROOT, Rect::ZERO); 2],
                texts: [String::new(), String::new()],
            };

            page.frame(vec![]);
            page
        }

        fn frame(&mut self, events: Vec<InputEvent>) {
            const FRAME: Duration = Duration::from_millis(16);

            self.now += FRAME;
            let raw = RawInput {
                events,
                time: self.now,
                ..RawInput::default()
            };

            self.ctx.run(raw, |ui| {
                for (index, text) in self.texts.iter_mut().enumerate() {
                    let response = TextEdit::new(text).id_salt(index).show(ui).response;
                    self.fields[index] = (response.id, response.rect);
                }

                ui.add(CaretSample::new("Sample", Vec2::new(200.0, 30.0)));
            });
        }

        fn click(&mut self, position: Vec2) {
            self.frame(vec![InputEvent::PointerDown {
                position,
                modifiers: Modifiers::default(),
            }]);
        }

        fn release(&mut self, position: Vec2) {
            self.frame(vec![InputEvent::PointerUp { position }]);
        }

        /// The distance between a field's caret and its target.
        fn distance_left(&self, field: usize) -> f32 {
            let (id, _) = self.fields[field];
            let state = self.ctx.memory().get::<EditState>(id);

            state
                .and_then(|state| state.caret)
                .map(|caret| caret.head.distance(caret.target))
                .expect("the field should have the focus")
        }
    }

    #[test]
    fn a_caret_flies_over_from_the_field_that_had_the_focus() {
        let mut page = Page::new();
        let [first, second] = page.fields.map(|(_, area)| area.center());

        page.click(first);
        page.release(first);
        page.click(second);

        assert!(page.distance_left(1) > 1.0);
    }

    #[test]
    fn a_caret_sets_off_gently_while_typing() {
        let mut page = Page::new();
        let (_, area) = page.fields[0];

        page.click(area.center());
        page.release(area.center());
        page.frame(vec![InputEvent::Character('m')]);

        let width = page.ctx.text_width(TextStyle::Body, "m");
        let first_step = width - page.distance_left(0);
        page.frame(vec![]);
        let second_step = width - first_step - page.distance_left(0);

        assert!(first_step > 0.0);
        assert!(first_step < width * 0.5);
        assert!(second_step > first_step * 0.5, "it should not stall");
    }

    #[test]
    fn a_caret_does_not_come_from_a_sample() {
        let mut page = Page::new();
        let (_, area) = page.fields[0];

        page.click(area.center());

        assert_eq!(page.distance_left(0), 0.0);
    }

    #[test]
    fn a_caret_does_not_fly_over_into_a_popup() {
        const POPUP: Rect = Rect::new(300.0, 300.0, 200.0, 40.0);

        let mut ctx = Context::new();
        let (mut below, mut above) = (String::new(), String::new());
        let (mut page, mut popup) = (Id::ROOT, Id::ROOT);

        for frame in 0..3 {
            match frame {
                1 => ctx.request_focus(page),
                2 => ctx.request_focus(popup),
                _ => {}
            }

            ctx.run(RawInput::default(), |ui| {
                page = TextEdit::new(&mut below).show(ui).response.id;

                let id = ui.make_id("popup");
                ui.on_layer(Layer::Popup, id, POPUP, |ui| {
                    popup = TextEdit::new(&mut above).show(ui).response.id;
                });
            });
        }

        let caret = ctx
            .memory()
            .get::<EditState>(popup)
            .and_then(|state| state.caret)
            .expect("the field in the popup should have the focus");

        assert_eq!(caret.head, caret.target);
    }

    #[test]
    fn a_caret_does_not_come_from_a_field_that_was_left_before() {
        const ELSEWHERE: Vec2 = Vec2::new(780.0, 580.0);

        let mut page = Page::new();
        let [first, second] = page.fields.map(|(_, area)| area.center());

        page.click(first);
        page.release(first);
        page.click(ELSEWHERE);
        page.release(ELSEWHERE);
        page.click(second);

        assert_eq!(page.distance_left(1), 0.0);
    }
}
