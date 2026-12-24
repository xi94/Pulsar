//! Single-line text editing: caret movement, selection, clipboard and undo, with no drawing.
//!
//! [`TextEditor`] is the model behind every text field. It knows nothing about fonts or pixels. The
//! field widget converts pointer positions to byte indices and hands them over. Indices are byte
//! offsets into the UTF-8 text and always sit on a character boundary.

use std::time::{Duration, Instant};

use zeroize::{Zeroize as _, Zeroizing};

use crate::input::{Key, Modifiers};

/// Longest text a field accepts unless told otherwise, in bytes.
pub(crate) const DEFAULT_MAX_LENGTH: usize = 128;

/// Hard upper limit for [`TextEditor::set_max_length`], in bytes.
pub(crate) const MAX_CAPACITY: usize = 512;

/// The largest distance between two clicks of a double click, in logical pixels.
const MULTI_CLICK_SLOP: f32 = 4.0;

/// Clicks cycle caret, word, all, then back to caret.
const CLICKS_PER_CYCLE: u32 = 3;

/// The number of undo steps that are kept.
const UNDO_DEPTH: usize = 100;

/// The double-click time used when the platform cannot report its own.
pub(crate) const DEFAULT_DOUBLE_CLICK: Duration = Duration::from_millis(500);

/// Access to the system clipboard. The platform layer implements it. Tests use an in-memory one.
pub trait Clipboard {
    /// The clipboard's text, if it holds any.
    fn text(&mut self) -> Option<String>;

    /// Replaces the clipboard's contents with `text`.
    fn set_text(&mut self, text: &str);

    /// Copies a password or another secret. Where the system allows it, the text stays out of the
    /// clipboard history and is not synced to other devices.
    fn set_secret(&mut self, text: &str);

    /// Empties the clipboard if it still holds the last secret. Anything copied since then stays.
    fn clear_secret(&mut self);

    /// Whether the clipboard holds text that could be pasted.
    fn has_text(&mut self) -> bool {
        self.text().is_some_and(|text| !text.is_empty())
    }
}

/// A clipboard that lives in memory, for tests and for platforms without one.
#[derive(Debug, Default, Clone)]
pub(crate) struct MemoryClipboard {
    pub contents: Option<String>,
    pub holds_secret: bool,
}

impl Clipboard for MemoryClipboard {
    fn text(&mut self) -> Option<String> {
        self.contents.clone()
    }

    fn set_text(&mut self, text: &str) {
        self.contents = Some(text.to_owned());
        self.holds_secret = false;
    }

    fn set_secret(&mut self, text: &str) {
        self.set_text(text);
        self.holds_secret = true;
    }

    fn clear_secret(&mut self) {
        if std::mem::take(&mut self.holds_secret) {
            self.contents = None;
        }
    }
}

/// A clipboard or selection command, as offered by a field's context menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum TextEdit {
    /// Copy the selection, then delete it.
    Cut,

    /// Copy the selection.
    Copy,

    /// Replace the selection with the clipboard's text.
    Paste,

    /// Select everything.
    SelectAll,
}

/// A half-open byte range, `start..end`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(crate) struct TextRange {
    /// First byte in the range.
    pub start: usize,

    /// One past the last byte.
    pub end: usize,
}

impl TextRange {
    /// Creates a range, putting the ends in order.
    pub(crate) fn new(a: usize, b: usize) -> Self {
        Self {
            start: a.min(b),
            end: a.max(b),
        }
    }

    /// Whether the range covers nothing.
    pub(crate) fn is_empty(self) -> bool {
        self.start == self.end
    }
}

/// The relation of the next undo snapshot to the last one: consecutive keystrokes of the same kind
/// undo together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EditGroup {
    None,
    Typing,
    Deleting,
}

#[derive(Debug, Clone)]
struct Snapshot {
    text: String,
    cursor: usize,
    anchor: usize,
}

impl Drop for Snapshot {
    fn drop(&mut self) {
        self.text.zeroize();
    }
}

/// A pointer press on the text, already converted to a byte index by the field.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Press {
    /// The byte index under the pointer.
    pub index: usize,

    /// The pointer's horizontal position, used to tell double clicks from separate clicks.
    pub x: f32,

    /// When the press happened.
    pub at: Instant,

    /// Whether Shift was held, which extends the selection instead of moving the caret.
    pub extend: bool,
}

/// The class of a character, for word-wise movement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CharClass {
    Space,
    Word,
    Symbol,
}

fn class_of(byte: u8) -> CharClass {
    match byte {
        b' ' => CharClass::Space,
        // Every byte of a multi-byte character counts as part of a word, so accented and CJK text
        // moves by word.
        0x80.. | b'_' => CharClass::Word,
        _ if byte.is_ascii_alphanumeric() => CharClass::Word,
        _ => CharClass::Symbol,
    }
}

/// Whether a character may be stored in a field: printable, not a control code and not an invisible
/// mark.
pub(crate) fn is_printable(character: char) -> bool {
    !character.is_control() && !is_invisible_mark(character)
}

/// Zero-width and direction-changing marks that would make two different strings look identical.
fn is_invisible_mark(character: char) -> bool {
    matches!(
        character,
        '\u{00AD}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}'
    )
}

/// The clipboard command a shortcut letter triggers, such as Ctrl+C or ⌘C.
fn shortcut_edit(key: Key) -> Option<TextEdit> {
    match key {
        Key::Letter('a') => Some(TextEdit::SelectAll),
        Key::Letter('c') => Some(TextEdit::Copy),
        Key::Letter('x') => Some(TextEdit::Cut),
        Key::Letter('v') => Some(TextEdit::Paste),
        _ => None,
    }
}

/// Trims whitespace and unprintable marks from both ends, which pasted text often carries.
fn without_edge_fillers(text: &str) -> &str {
    text.trim_matches(|character: char| character.is_whitespace() || !is_printable(character))
}

/// The single-line editing model behind text fields.
#[derive(Debug, Clone)]
pub(crate) struct TextEditor {
    text: String,
    max_length: usize,
    cursor: usize,
    anchor: usize,

    click_count: u32,
    last_click: Option<(Instant, f32)>,
    double_click: Duration,
    selecting: bool,

    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    group: EditGroup,

    /// Shows every character as a bullet and refuses to copy, for passwords.
    pub masked: bool,

    /// Whether the text is a password, shown or not. Spaces around a pasted one stay, since they
    /// may be part of it.
    holds_secret: bool,

    /// Which characters can be typed and pasted.
    pub accepts: fn(char) -> bool,
}

impl Default for TextEditor {
    fn default() -> Self {
        Self {
            text: String::new(),
            max_length: DEFAULT_MAX_LENGTH,
            cursor: 0,
            anchor: 0,
            click_count: 0,
            last_click: None,
            double_click: DEFAULT_DOUBLE_CLICK,
            selecting: false,
            undo: Vec::new(),
            redo: Vec::new(),
            group: EditGroup::None,
            masked: false,
            holds_secret: false,
            accepts: is_printable,
        }
    }
}

/// The text may be a password, so it is wiped from memory rather than just freed.
impl Drop for TextEditor {
    fn drop(&mut self) {
        self.text.zeroize();
    }
}

impl TextEditor {
    pub(crate) fn value(&self) -> &str {
        &self.text
    }

    /// The caret's byte index.
    pub(crate) fn cursor(&self) -> usize {
        self.cursor
    }

    /// The selection, which is empty when nothing is selected.
    pub(crate) fn selection(&self) -> TextRange {
        TextRange::new(self.anchor, self.cursor)
    }

    /// Whether any text is selected.
    pub(crate) fn has_selection(&self) -> bool {
        self.anchor != self.cursor
    }

    /// Whether a pointer drag is currently selecting text.
    pub(crate) fn is_selecting(&self) -> bool {
        self.selecting
    }

    fn takes(&self, character: char) -> bool {
        is_printable(character) && (self.accepts)(character)
    }

    pub(crate) fn select_all(&mut self) {
        self.select(TextRange::new(0, self.text.len()));
    }

    /// Replaces the text, truncating it to the maximum length, and clears the undo history.
    pub(crate) fn set_value(&mut self, value: &str) {
        self.text.zeroize();
        truncate_to_boundary(value, self.max_length).clone_into(&mut self.text);
        self.move_cursor(self.text.len(), false);
        self.undo.clear();
        self.redo.clear();
    }

    /// Limits the text to `max_length` bytes, at most [`MAX_CAPACITY`].
    pub(crate) fn set_max_length(&mut self, max_length: usize) {
        self.max_length = max_length.min(MAX_CAPACITY);
    }

    /// Gets ready for a password that also goes into `target`. Both have room for the longest one
    /// from the start, so neither moves in memory and leaves a copy behind while it grows.
    pub(crate) fn hold_secret_of(&mut self, target: &mut String) {
        self.holds_secret = true;

        for text in [&mut self.text, target] {
            make_room(text, self.max_length);
        }
    }

    /// Whether `edit` would do anything right now.
    pub(crate) fn can_apply(&self, edit: TextEdit, clipboard: &mut dyn Clipboard) -> bool {
        match edit {
            TextEdit::Cut | TextEdit::Copy => self.has_selection() && !self.masked,
            TextEdit::Paste => clipboard.has_text(),
            TextEdit::SelectAll => !self.text.is_empty(),
        }
    }

    /// Applies a clipboard or selection command. Returns whether anything happened.
    pub(crate) fn apply(&mut self, edit: TextEdit, clipboard: &mut dyn Clipboard) -> bool {
        if !self.can_apply(edit, clipboard) {
            return false;
        }

        let range = self.selection();

        match edit {
            TextEdit::Cut => {
                clipboard.set_text(&self.text[range.start..range.end]);
                self.remember(EditGroup::None);
                self.erase(range);
            }
            TextEdit::Copy => clipboard.set_text(&self.text[range.start..range.end]),
            TextEdit::Paste => {
                let pasted = Zeroizing::new(clipboard.text().unwrap_or_default());
                let accepted = if self.holds_secret {
                    pasted.as_str()
                } else {
                    without_edge_fillers(&pasted)
                };

                self.remember(EditGroup::None);
                self.insert(accepted);
            }
            TextEdit::SelectAll => self.select_all(),
        }

        true
    }

    /// Types one character, replacing the selection. Unprintable characters are ignored.
    pub(crate) fn type_char(&mut self, character: char) -> bool {
        if !self.takes(character) {
            return false;
        }

        self.remember(EditGroup::Typing);
        self.insert(character.encode_utf8(&mut [0; 4]));

        true
    }

    /// Handles a key press. Returns whether the editor used the key.
    pub(crate) fn press_key(
        &mut self,
        key: Key,
        held: Modifiers,
        clipboard: &mut dyn Clipboard,
    ) -> bool {
        if held.shortcut {
            if let Some(edit) = shortcut_edit(key) {
                // The shortcut is used even when it changes nothing, so it never falls through as
                // typing.
                self.apply(edit, clipboard);
                return true;
            }

            match key {
                Key::Letter('z') => return if held.shift { self.redo() } else { self.undo() },
                Key::Letter('y') => return self.redo(),
                // Emacs-style "end of line", which macOS text fields honour.
                Key::Letter('e') => {
                    self.move_cursor(self.text.len(), false);
                    return true;
                }
                _ => {}
            }
        }

        let range = self.selection();
        let previous = if held.word_step {
            self.previous_word_start(self.cursor)
        } else {
            self.previous_char(self.cursor)
        };

        let next = if held.word_step {
            self.next_word_start(self.cursor)
        } else {
            self.next_char(self.cursor)
        };

        let collapse_selection = self.has_selection() && !held.shift;

        match key {
            Key::Backspace => self.erase_with_history(if range.is_empty() {
                TextRange::new(previous, self.cursor)
            } else {
                range
            }),
            Key::ForwardDelete => self.erase_with_history(if range.is_empty() {
                TextRange::new(self.cursor, next)
            } else {
                range
            }),
            Key::Left => self.move_cursor(
                if collapse_selection {
                    range.start
                } else {
                    previous
                },
                held.shift,
            ),
            Key::Right => self.move_cursor(
                if collapse_selection { range.end } else { next },
                held.shift,
            ),
            Key::Home => self.move_cursor(0, held.shift),
            Key::End => self.move_cursor(self.text.len(), held.shift),
            _ => return false,
        }

        true
    }

    /// Starts a pointer press: one click places the caret, two select a word, three select
    /// everything.
    pub(crate) fn press(&mut self, press: Press) {
        let index = self.clamp_to_boundary(press.index);
        let repeated = self.last_click.is_some_and(|(at, x)| {
            press.at.saturating_duration_since(at) <= self.double_click
                && (press.x - x).abs() <= MULTI_CLICK_SLOP
        });

        self.click_count = if repeated {
            self.click_count % CLICKS_PER_CYCLE + 1
        } else {
            1
        };

        self.last_click = Some((press.at, press.x));

        match self.click_count {
            1 => self.move_cursor(index, press.extend),
            2 => self.select(self.word_at(index)),
            _ => self.select(TextRange::new(0, self.text.len())),
        }

        self.selecting = true;
    }

    /// Extends a single-click selection to `index` while the pointer drags. Returns whether it
    /// moved.
    pub(crate) fn drag_to(&mut self, index: usize) -> bool {
        if !self.selecting || self.click_count != 1 {
            return false;
        }

        let index = self.clamp_to_boundary(index);
        let moved = index != self.cursor;
        self.cursor = index;

        moved
    }

    /// Ends a pointer press.
    pub(crate) fn release(&mut self) {
        self.selecting = false;
    }

    /// Moves the caret to a right click outside the selection, so the context menu acts on what was
    /// clicked.
    pub(crate) fn right_click_at(&mut self, index: usize) {
        let index = self.clamp_to_boundary(index);
        let range = self.selection();

        if index < range.start || index > range.end {
            self.move_cursor(index, false);
        }
    }

    /// Reverts the last edit. Returns whether there was one.
    pub(crate) fn undo(&mut self) -> bool {
        let Some(snapshot) = self.undo.pop() else {
            return false;
        };

        self.redo.push(self.snapshot());
        self.restore(snapshot);

        true
    }

    /// Re-applies the last undone edit. Returns whether there was one.
    pub(crate) fn redo(&mut self) -> bool {
        let Some(snapshot) = self.redo.pop() else {
            return false;
        };

        self.undo.push(self.snapshot());
        self.restore(snapshot);

        true
    }

    fn move_cursor(&mut self, index: usize, extend_selection: bool) {
        self.cursor = index;
        self.group = EditGroup::None;

        if !extend_selection {
            self.anchor = index;
        }
    }

    fn select(&mut self, range: TextRange) {
        self.anchor = range.start;
        self.cursor = range.end;
        self.group = EditGroup::None;
    }

    fn collapse_to(&mut self, index: usize) {
        self.cursor = index;
        self.anchor = index;
    }

    fn erase(&mut self, range: TextRange) {
        self.text.replace_range(range.start..range.end, "");
        self.collapse_to(range.start);
    }

    fn erase_with_history(&mut self, range: TextRange) {
        if range.is_empty() {
            return;
        }

        self.remember(EditGroup::Deleting);
        self.erase(range);
    }

    fn insert(&mut self, text: &str) {
        self.erase(self.selection());

        let room = self.max_length.saturating_sub(self.text.len());
        let mut accepted = Zeroizing::new(String::with_capacity(text.len().min(room)));

        for character in text.chars().filter(|character| self.takes(*character)) {
            if accepted.len() + character.len_utf8() > room {
                break;
            }

            accepted.push(character);
        }

        self.text.insert_str(self.cursor, &accepted);
        self.collapse_to(self.cursor + accepted.len());
    }

    fn remember(&mut self, group: EditGroup) {
        let continues = group != EditGroup::None && group == self.group;
        self.group = group;
        self.redo.clear();

        // A masked field holds a secret: keep no copies of it in the history.
        if continues || self.masked {
            return;
        }

        if self.undo.len() == UNDO_DEPTH {
            self.undo.remove(0);
        }

        self.undo.push(self.snapshot());
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            text: self.text.clone(),
            cursor: self.cursor,
            anchor: self.anchor,
        }
    }

    fn restore(&mut self, mut snapshot: Snapshot) {
        self.text.zeroize();
        self.text = std::mem::take(&mut snapshot.text);
        self.cursor = snapshot.cursor;
        self.anchor = snapshot.anchor;
        self.group = EditGroup::None;
    }

    fn previous_char(&self, index: usize) -> usize {
        self.text[..index]
            .char_indices()
            .next_back()
            .map_or(0, |(start, _)| start)
    }

    fn next_char(&self, index: usize) -> usize {
        self.text[index..]
            .chars()
            .next()
            .map_or(index, |character| index + character.len_utf8())
    }

    fn previous_word_start(&self, mut index: usize) -> usize {
        // A masked field shows only bullets, so it has no words to stop at.
        if self.masked {
            return 0;
        }

        let bytes = self.text.as_bytes();
        while index > 0 && class_of(bytes[index - 1]) == CharClass::Space {
            index -= 1;
        }

        let word = if index > 0 {
            class_of(bytes[index - 1])
        } else {
            CharClass::Space
        };

        while index > 0 && class_of(bytes[index - 1]) == word {
            index -= 1;
        }

        index
    }

    fn next_word_start(&self, mut index: usize) -> usize {
        if self.masked {
            return self.text.len();
        }

        let bytes = self.text.as_bytes();
        let word = bytes
            .get(index)
            .map_or(CharClass::Space, |byte| class_of(*byte));

        while index < bytes.len() && class_of(bytes[index]) == word {
            index += 1;
        }

        while index < bytes.len() && class_of(bytes[index]) == CharClass::Space {
            index += 1;
        }

        index
    }

    fn word_at(&self, index: usize) -> TextRange {
        let bytes = self.text.as_bytes();
        if bytes.is_empty() || self.masked {
            return TextRange::new(0, bytes.len());
        }

        let inside = index.min(bytes.len() - 1);
        let word = class_of(bytes[inside]);
        let mut range = TextRange::new(inside, inside + 1);

        while range.start > 0 && class_of(bytes[range.start - 1]) == word {
            range.start -= 1;
        }

        while range.end < bytes.len() && class_of(bytes[range.end]) == word {
            range.end += 1;
        }

        TextRange::new(
            self.clamp_to_boundary(range.start),
            self.clamp_to_boundary(range.end),
        )
    }

    fn clamp_to_boundary(&self, index: usize) -> usize {
        let mut index = index.min(self.text.len());
        while !self.text.is_char_boundary(index) {
            index -= 1;
        }

        index
    }
}

/// Makes room for `length` bytes in `text`, and wipes the place that it moves away from.
fn make_room(text: &mut String, length: usize) {
    if text.capacity() >= length {
        return;
    }

    let mut roomy = String::with_capacity(length);
    roomy.push_str(text);

    text.zeroize();
    *text = roomy;
}

/// The longest prefix of `text` that fits in `max_length` bytes without splitting a character.
fn truncate_to_boundary(text: &str, max_length: usize) -> &str {
    let mut end = text.len().min(max_length);
    while !text.is_char_boundary(end) {
        end -= 1;
    }

    &text[..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shortcut() -> Modifiers {
        Modifiers {
            shortcut: true,
            ..Modifiers::default()
        }
    }

    fn word_step() -> Modifiers {
        Modifiers {
            word_step: true,
            ..Modifiers::default()
        }
    }

    fn typed(text: &str) -> TextEditor {
        let mut editor = TextEditor::default();
        text.chars().for_each(|character| {
            editor.type_char(character);
        });

        editor
    }

    #[test]
    fn typing_groups_into_one_undo_step() {
        let mut editor = typed("hello");
        let mut clipboard = MemoryClipboard::default();

        editor.press_key(Key::Letter('z'), shortcut(), &mut clipboard);
        assert_eq!(editor.value(), "");

        editor.press_key(Key::Letter('y'), shortcut(), &mut clipboard);
        assert_eq!(editor.value(), "hello");
    }

    #[test]
    fn word_step_moves_over_words_and_spaces() {
        let mut editor = typed("one two.three");
        let mut clipboard = MemoryClipboard::default();

        editor.press_key(Key::Left, word_step(), &mut clipboard);
        assert_eq!(editor.cursor(), 8);
        editor.press_key(Key::Left, word_step(), &mut clipboard);
        assert_eq!(editor.cursor(), 7);
        editor.press_key(Key::Left, word_step(), &mut clipboard);
        assert_eq!(editor.cursor(), 4);

        editor.press_key(Key::Right, word_step(), &mut clipboard);
        assert_eq!(editor.cursor(), 7);
    }

    #[test]
    fn backspace_deletes_whole_characters() {
        let mut editor = typed("añ");
        let mut clipboard = MemoryClipboard::default();

        editor.press_key(Key::Backspace, Modifiers::default(), &mut clipboard);
        assert_eq!(editor.value(), "a");
    }

    #[test]
    fn cut_and_paste_round_trip_through_the_clipboard() {
        let mut editor = typed("copy me");
        let mut clipboard = MemoryClipboard::default();

        editor.press_key(Key::Letter('a'), shortcut(), &mut clipboard);
        editor.press_key(Key::Letter('x'), shortcut(), &mut clipboard);
        assert_eq!(editor.value(), "");
        assert_eq!(clipboard.contents.as_deref(), Some("copy me"));

        editor.press_key(Key::Letter('v'), shortcut(), &mut clipboard);
        assert_eq!(editor.value(), "copy me");
    }

    #[test]
    fn paste_trims_edge_fillers_unless_spaces_are_kept() {
        let mut clipboard = MemoryClipboard {
            contents: Some("  \u{200B}name\t ".to_owned()),
            ..MemoryClipboard::default()
        };

        let mut editor = TextEditor::default();
        editor.apply(TextEdit::Paste, &mut clipboard);
        assert_eq!(editor.value(), "name");

        let mut password = TextEditor::default();
        password.hold_secret_of(&mut String::new());
        password.apply(TextEdit::Paste, &mut clipboard);
        assert_eq!(password.value(), "  name ");
    }

    #[test]
    fn masked_fields_refuse_to_copy() {
        let mut editor = typed("secret");
        editor.masked = true;
        let mut clipboard = MemoryClipboard::default();

        editor.press_key(Key::Letter('a'), shortcut(), &mut clipboard);
        editor.press_key(Key::Letter('c'), shortcut(), &mut clipboard);
        assert_eq!(clipboard.contents, None);
    }

    #[test]
    fn inserts_stop_at_max_length_without_splitting_characters() {
        let mut editor = TextEditor::default();
        editor.set_max_length(3);
        editor.type_char('a');
        editor.type_char('é');
        editor.type_char('b');

        assert_eq!(editor.value(), "aé");
    }

    #[test]
    fn rejects_invisible_marks() {
        let mut editor = TextEditor::default();

        assert!(!editor.type_char('\u{200B}'));
        assert!(!editor.type_char('\n'));
        assert_eq!(editor.value(), "");
    }

    #[test]
    fn clicks_cycle_caret_word_and_all() {
        let mut editor = typed("alpha beta");
        let start = Instant::now();
        let press = |offset_ms: u64| Press {
            index: 7,
            x: 50.0,
            at: start + Duration::from_millis(offset_ms),
            extend: false,
        };

        editor.press(press(0));
        assert_eq!(editor.selection(), TextRange::new(7, 7));

        editor.press(press(100));
        assert_eq!(editor.selection(), TextRange::new(6, 10));

        editor.press(press(200));
        assert_eq!(editor.selection(), TextRange::new(0, 10));

        editor.press(press(5_000));
        assert_eq!(editor.selection(), TextRange::new(7, 7));
    }

    #[test]
    fn drag_extends_a_single_click_selection() {
        let mut editor = typed("drag across");
        editor.press(Press {
            index: 0,
            x: 0.0,
            at: Instant::now(),
            extend: false,
        });

        assert!(editor.drag_to(4));
        editor.release();

        assert_eq!(editor.selection(), TextRange::new(0, 4));
        assert!(!editor.drag_to(6));
    }
}
