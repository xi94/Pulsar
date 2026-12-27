//! Tracks which widget the pointer and the keyboard interact with.
//!
//! Interactive widgets register their rectangle in this frame's [`HitMap`]. Hover and press targets
//! for a frame are resolved against the *previous* frame's map: by the time a widget asks "am I
//! hovered?" it knows the answer even though widgets drawn above it later in the frame have not run
//! yet. The cost is one frame of latency on newly appearing widgets, which nobody can see.

use std::collections::{HashMap, HashSet};

use crate::input::{CursorKind, InputEvent, InputState, Key};
use crate::ui::Id;
use crate::{Rect, Vec2};

/// The stacking layers, bottom to top.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Layer {
    /// The window background and full-window art.
    Background,

    /// Ordinary UI.
    #[default]
    Middle,

    /// Dialogs.
    Foreground,

    /// The buttons of the window, which work while a dialog is open.
    TitleBar,

    /// Popups and menus, which can also open from a dialog.
    Popup,

    /// Tooltips and notifications.
    Tooltip,
}

impl Layer {
    /// Every layer, bottom to top.
    pub const ALL: [Self; 6] = [
        Self::Background,
        Self::Middle,
        Self::Foreground,
        Self::TitleBar,
        Self::Popup,
        Self::Tooltip,
    ];

    pub(crate) const fn index(self) -> usize {
        self as usize
    }
}

/// The interactions a widget reacts to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Sense {
    /// Reacts to clicks.
    pub click: bool,

    /// Can be dragged.
    pub drag: bool,

    /// Takes keyboard focus when clicked.
    pub focusable: bool,

    /// Moves the window when pressed (custom title bars).
    pub window_drag: bool,

    /// Leaves keyboard focus where it is when pressed. Pressing anything else that does not take
    /// focus clears it.
    pub keeps_focus: bool,

    /// Lets presses through to what is underneath, the way text on a card does.
    pub passes_presses: bool,

    /// Leaves the window movable by the drag areas underneath, the way the background of a dialog
    /// does.
    pub passes_window_drag: bool,

    /// The cursor over the widget.
    pub cursor: CursorKind,
}

impl Sense {
    /// Hover only. Still blocks the pointer from widgets underneath.
    pub const HOVER: Self = Self {
        click: false,
        drag: false,
        focusable: false,
        window_drag: false,
        keeps_focus: false,
        passes_presses: false,
        passes_window_drag: false,
        cursor: CursorKind::Arrow,
    };

    /// Display only, such as text or a picture. It can have a tooltip, and presses go to what is
    /// under it.
    pub const DISPLAY: Self = Self {
        passes_presses: true,
        ..Self::HOVER
    };

    /// Hover and click.
    pub const CLICK: Self = Self {
        click: true,
        cursor: CursorKind::Hand,
        ..Self::HOVER
    };

    /// Hover and drag.
    pub const DRAG: Self = Self {
        drag: true,
        cursor: CursorKind::Hand,
        ..Self::HOVER
    };

    /// Hover, click and drag.
    pub const CLICK_AND_DRAG: Self = Self {
        click: true,
        drag: true,
        cursor: CursorKind::Hand,
        ..Self::HOVER
    };

    /// A text field: click, drag to select, and keyboard focus.
    pub const TEXT: Self = Self {
        click: true,
        drag: true,
        focusable: true,
        cursor: CursorKind::IBeam,
        ..Self::HOVER
    };

    /// A window drag area.
    pub const WINDOW_DRAG: Self = Self {
        window_drag: true,
        ..Self::HOVER
    };

    /// The same reactions, without taking keyboard focus away from a text field.
    ///
    /// ```
    /// use pgui::Sense;
    ///
    /// let reveal_button = Sense::CLICK.keeping_focus();
    /// assert!(reveal_button.click && reveal_button.keeps_focus);
    /// ```
    pub const fn keeping_focus(self) -> Self {
        Self {
            keeps_focus: true,
            ..self
        }
    }

    /// The same reactions with another cursor, such as an arrow over a large area that takes clicks
    /// but is no button.
    pub const fn with_cursor(self, cursor: CursorKind) -> Self {
        Self { cursor, ..self }
    }

    /// Whether a press on the widget makes it the active widget.
    pub const fn is_pressable(self) -> bool {
        self.click || self.drag || self.focusable
    }
}

/// One registered widget.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct HitEntry {
    pub id: Id,

    /// Its visible rectangle.
    pub rect: Rect,

    /// Its whole rectangle, which may be scrolled out of view.
    pub bounds: Rect,

    /// The interactions it reacts to.
    pub sense: Sense,

    pub layer: Layer,
}

/// A reserved place in a frame's stacking order. See
/// [`Ui::reserve_interaction`](crate::Ui::reserve_interaction).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use = "fill the slot, or the place stays empty"]
pub struct HitSlot {
    layer: Layer,
    index: usize,
}

/// Every interactive rectangle of one frame, in stacking order.
#[derive(Debug, Clone, Default)]
pub(crate) struct HitMap {
    layers: [Vec<HitEntry>; Layer::ALL.len()],
    focus_order: Vec<Id>,

    /// Ids registered this frame, to catch two widgets sharing one (debug builds only).
    seen: HashSet<Id>,

    /// Ids already warned about, so a clash is reported once instead of every frame.
    warned: HashSet<Id>,
}

impl HitMap {
    pub(crate) fn clear(&mut self) {
        self.layers.iter_mut().for_each(Vec::clear);
        self.focus_order.clear();
        self.seen.clear();
    }

    pub(crate) fn register(&mut self, entry: HitEntry) {
        if cfg!(debug_assertions) && !self.seen.insert(entry.id) && self.warned.insert(entry.id) {
            tracing::warn!(id = ?entry.id, "two widgets share an id, so one needs another salt");
        }

        if entry.sense.focusable {
            self.focus_order.push(entry.id);
        }

        self.layers[entry.layer.index()].push(entry);
    }

    /// Holds a place in the stacking order for a widget whose rectangle is not known yet (a frame
    /// whose size depends on its contents). Widgets registered later still stack above it.
    pub(crate) fn reserve(&mut self, layer: Layer) -> HitSlot {
        let entries = &mut self.layers[layer.index()];
        entries.push(HitEntry {
            id: Id::ROOT,
            rect: Rect::ZERO,
            bounds: Rect::ZERO,
            sense: Sense::HOVER,
            layer,
        });

        HitSlot {
            layer,
            index: entries.len() - 1,
        }
    }

    /// Fills a reserved place.
    pub(crate) fn fill(&mut self, slot: HitSlot, entry: HitEntry) {
        if let Some(reserved) = self.layers[slot.layer.index()].get_mut(slot.index) {
            *reserved = HitEntry {
                layer: slot.layer,
                ..entry
            };
        }
    }

    /// The topmost entry containing `point`: the highest layer first, and within a layer the one
    /// registered last.
    pub(crate) fn topmost(&self, point: Vec2) -> Option<&HitEntry> {
        self.layers
            .iter()
            .rev()
            .find_map(|layer| layer.iter().rev().find(|entry| entry.rect.contains(point)))
    }

    /// The topmost entry that a press at `point` belongs to.
    pub(crate) fn press_target(&self, point: Vec2) -> Option<&HitEntry> {
        self.layers.iter().rev().find_map(|layer| {
            layer
                .iter()
                .rev()
                .find(|entry| entry.rect.contains(point) && !entry.sense.passes_presses)
        })
    }

    /// Whether a press at `point` moves the window.
    pub(crate) fn moves_window(&self, point: Vec2) -> bool {
        let Some(target) = self.press_target(point) else {
            return false;
        };

        let has_drag_area = || {
            self.layers
                .iter()
                .flatten()
                .any(|entry| entry.sense.window_drag && entry.rect.contains(point))
        };

        target.sense.window_drag || (target.sense.passes_window_drag && has_drag_area())
    }

    /// The entry registered for `id`.
    pub(crate) fn get(&self, id: Id) -> Option<&HitEntry> {
        self.layers
            .iter()
            .find_map(|layer| layer.iter().find(|entry| entry.id == id))
    }

    /// The number of registered widgets that take the keyboard.
    pub(crate) fn focusable_count(&self) -> usize {
        self.focus_order.len()
    }

    /// Whether `id` takes the keyboard and was registered after the first `count` that do.
    fn is_focusable_after(&self, count: usize, id: Id) -> bool {
        self.focus_order
            .iter()
            .skip(count)
            .any(|&other| other == id)
    }

    fn focus_after(&self, current: Option<Id>, backwards: bool) -> Option<Id> {
        let order = &self.focus_order;
        if order.is_empty() {
            return None;
        }

        let position = current.and_then(|id| order.iter().position(|&other| other == id));
        let next = match (position, backwards) {
            (None, false) => 0,
            (None, true) => order.len() - 1,
            (Some(at), false) => (at + 1) % order.len(),
            (Some(at), true) => (at + order.len() - 1) % order.len(),
        };

        Some(order[next])
    }
}

/// Pointer and keyboard ownership, carried from frame to frame.
#[derive(Debug, Default)]
pub(crate) struct Interaction {
    /// The widget under the pointer that a press would go to.
    pub hovered: Option<Id>,

    /// The text or picture under the pointer that is on top of everything else. A press goes
    /// through it, so what it lies on is hovered as well.
    pub hovered_display: Option<Id>,

    /// The layer of whatever is topmost under the pointer, widget or not.
    pub hovered_layer: Option<Layer>,

    /// The widget the primary button went down on, while held (and through the frame it is
    /// released).
    pub active: Option<Id>,

    /// The click count of the active press.
    pub active_clicks: u8,

    pub pressed: Option<Id>,

    /// The widget that was right-clicked this frame.
    pub secondary: Option<Id>,

    /// The widget with keyboard focus.
    pub focused: Option<Id>,

    /// Focus at the start of the frame, to report focus changes.
    pub focused_before: Option<Id>,

    /// The previous frame's hit map.
    pub previous: HitMap,

    /// This frame's hit map, filled as widgets register.
    pub current: HitMap,

    /// The number of widgets that asked for the same id in this frame.
    pub repeats: HashMap<Id, u32>,

    /// Whether a widget of the last frame wants the Tab key for itself.
    pub keeps_tab: bool,

    /// Whether a dialog was open in the last frame.
    pub is_dialog_open: bool,

    /// Whether a dialog is open in this frame.
    pub has_dialog: bool,
}

impl Interaction {
    /// Gives a widget the id it asks for, or one next to it when others in this frame came first.
    pub(crate) fn number(&mut self, id: Id) -> Id {
        let numbered = self.next_numbered(id);
        *self.repeats.entry(id).or_default() += 1;
        numbered
    }

    /// The id that [`Interaction::number`] will give out next.
    pub(crate) fn next_numbered(&self, id: Id) -> Id {
        match self.repeats.get(&id) {
            Some(before) => id.with(before),
            None => id,
        }
    }

    /// Resolves this frame's targets from the previous frame's map.
    pub(crate) fn begin_frame(&mut self, input: &mut InputState) {
        std::mem::swap(&mut self.previous, &mut self.current);
        self.current.clear();
        self.repeats.clear();
        self.focused_before = self.focused;
        self.is_dialog_open = std::mem::take(&mut self.has_dialog);
        self.pressed = None;
        self.secondary = None;

        let pointer = input.pointer;
        let top = pointer
            .position
            .and_then(|position| self.previous.topmost(position))
            .copied();

        self.hovered_layer = top.map(|entry| entry.layer);
        self.hovered_display = top
            .filter(|entry| entry.sense.passes_presses)
            .map(|entry| entry.id);

        self.hovered = pointer
            .position
            .and_then(|position| self.previous.press_target(position))
            .map(|entry| entry.id);

        // While a widget is held, nothing else lights up under the pointer.
        if let Some(active) = self.active {
            self.hovered = self.hovered.filter(|&hovered| hovered == active);
            self.hovered_display = None;
        }

        if let Some(press) = pointer.press {
            let target = self.previous.press_target(press.position).copied();
            self.pressed = target
                .filter(|entry| entry.sense.is_pressable())
                .map(|entry| entry.id);

            self.active = self.pressed;
            self.active_clicks = press.click_count;

            let keeps_focus = target.is_some_and(|entry| entry.sense.keeps_focus);
            if !keeps_focus {
                self.focused = target
                    .filter(|entry| entry.sense.focusable)
                    .map(|entry| entry.id);
            }
        }

        if let Some(position) = pointer.secondary_click {
            self.secondary = self.previous.press_target(position).map(|entry| entry.id);
        }

        // With Ctrl it is for applications, which often switch between pages with it.
        let is_tab_free = !std::mem::take(&mut self.keeps_tab) && !input.modifiers.control;
        if is_tab_free && input.key_pressed(Key::Tab) {
            let backwards = input.modifiers.shift;
            if let Some(next) = self.previous.focus_after(self.focused, backwards) {
                input.consume_where(|event| {
                    matches!(event, InputEvent::KeyDown { key: Key::Tab, .. })
                });

                self.focused = Some(next);
            }
        }
    }

    /// Whether the pointer is on `id`.
    pub(crate) fn is_hovered(&self, id: Id) -> bool {
        self.hovered == Some(id) || self.hovered_display == Some(id)
    }

    /// Whether the widget with the focus was registered in `layer` this frame.
    pub(crate) fn is_focused_in(&self, layer: Layer) -> bool {
        self.focused
            .and_then(|id| self.current.get(id))
            .is_some_and(|entry| entry.layer == layer)
    }

    /// The area of the widget that got the keyboard this frame, if it was registered after the
    /// first `count` that take it.
    pub(crate) fn newly_focused_after(&self, count: usize) -> Option<Rect> {
        let focused = self
            .focused
            .filter(|_| self.focused != self.focused_before)
            .filter(|&id| self.current.is_focusable_after(count, id))?;

        self.current.get(focused).map(|entry| entry.bounds)
    }

    /// Ends the frame: a released button frees the active widget.
    pub(crate) fn end_frame(&mut self, input: &InputState) {
        if !input.pointer.is_down {
            self.active = None;
        }

        // A focused widget that was not drawn this frame cannot keep focus.
        if let Some(focused) = self.focused
            && self.current.get(focused).is_none()
        {
            self.focused = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, rect: Rect, layer: Layer) -> HitEntry {
        HitEntry {
            bounds: rect,
            id: Id::new(id),
            rect,
            sense: Sense::CLICK,
            layer,
        }
    }

    #[test]
    fn later_entries_and_higher_layers_are_on_top() {
        let mut map = HitMap::default();
        let rect = Rect::new(0.0, 0.0, 10.0, 10.0);
        map.register(entry("card", rect, Layer::Middle));
        map.register(entry("button", rect, Layer::Middle));
        assert_eq!(
            map.topmost(Vec2::new(5.0, 5.0)).map(|hit| hit.id),
            Some(Id::new("button"))
        );

        map.register(entry(
            "menu",
            Rect::new(4.0, 4.0, 10.0, 10.0),
            Layer::Foreground,
        ));

        map.register(entry("toolbar", rect, Layer::Middle));
        assert_eq!(
            map.topmost(Vec2::new(5.0, 5.0)).map(|hit| hit.id),
            Some(Id::new("menu"))
        );
    }

    #[test]
    fn a_press_goes_through_text_but_not_through_a_surface() {
        let mut map = HitMap::default();
        let rect = Rect::new(0.0, 0.0, 10.0, 10.0);
        let point = Vec2::new(5.0, 5.0);
        let pressed = |map: &HitMap| map.press_target(point).map(|entry| entry.id);

        map.register(entry("card", rect, Layer::Middle));
        map.register(HitEntry {
            sense: Sense::DISPLAY,
            ..entry("label", rect, Layer::Middle)
        });

        assert_eq!(pressed(&map), Some(Id::new("card")));

        map.register(HitEntry {
            sense: Sense::HOVER,
            ..entry("sheet", rect, Layer::Foreground)
        });

        assert_eq!(pressed(&map), Some(Id::new("sheet")));
    }

    #[test]
    fn tab_order_wraps() {
        let mut map = HitMap::default();
        for name in ["a", "b"] {
            map.register(HitEntry {
                id: Id::new(name),
                rect: Rect::ZERO,
                bounds: Rect::ZERO,
                sense: Sense::TEXT,
                layer: Layer::Middle,
            });
        }

        assert_eq!(map.focus_after(None, false), Some(Id::new("a")));
        assert_eq!(
            map.focus_after(Some(Id::new("b")), false),
            Some(Id::new("a"))
        );

        assert_eq!(
            map.focus_after(Some(Id::new("a")), true),
            Some(Id::new("b"))
        );
    }
}
