//! The interaction with a widget this frame.

use crate::ui::Id;
use crate::{Rect, Vec2};

/// The result of showing a widget: where it ended up and how the user interacted with it.
///
/// Check it right after adding the widget:
///
/// ```
/// use pgui::prelude::*;
///
/// fn counter(ui: &mut Ui<'_>, count: &mut u32) {
///     let button = ui.button(format!("Clicked {count} times"));
///
///     if button.clicked() {
///         *count += 1;
///     }
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Response {
    /// The widget's id.
    pub id: Id,

    /// The area of the widget in window coordinates.
    pub rect: Rect,

    /// Whether the pointer is on the widget and a press would go to it. Text and pictures on top of
    /// it do not get in the way, and are hovered themselves.
    pub hovered: bool,

    /// Whether the pointer is inside the widget and no higher layer covers it. A child on top does
    /// not count, so a card stays lit while the pointer is on its button.
    pub contains_pointer: bool,

    /// Whether the primary button went down on the widget this frame.
    pub pressed: bool,

    /// Whether the widget is being held down.
    pub is_pointer_down_on: bool,

    /// The position at which the pointer holds the widget. It is still set in the frame that lets
    /// go, so a quick click and the last bit of a drag count too.
    pub held_at: Option<Vec2>,

    /// Whether the primary button was pressed and released on the widget.
    pub clicked: bool,

    /// Whether the click was the second of a double click.
    pub double_clicked: bool,

    /// Whether the secondary button was clicked on the widget.
    pub secondary_clicked: bool,

    /// Whether the widget is being dragged, which means held and moved past the drag threshold.
    pub dragged: bool,

    /// The movement of the pointer this frame while dragging.
    pub drag_delta: Vec2,

    /// The position of the pointer while it interacts with the widget.
    pub pointer: Option<Vec2>,

    /// Whether the widget has the keyboard focus.
    pub has_focus: bool,

    /// The widget took focus this frame.
    pub gained_focus: bool,

    /// The widget lost the focus this frame.
    pub lost_focus: bool,

    /// The widget changed the value it edits this frame.
    pub changed: bool,

    /// The widget can be used.
    pub enabled: bool,
}

impl Response {
    /// A response for a widget nothing happened to.
    pub fn inert(id: Id, rect: Rect) -> Self {
        Self {
            id,
            rect,
            hovered: false,
            contains_pointer: false,
            pressed: false,
            is_pointer_down_on: false,
            held_at: None,
            clicked: false,
            double_clicked: false,
            secondary_clicked: false,
            dragged: false,
            drag_delta: Vec2::ZERO,
            pointer: None,
            has_focus: false,
            gained_focus: false,
            lost_focus: false,
            changed: false,
            enabled: true,
        }
    }

    /// Whether the widget was clicked.
    pub fn clicked(&self) -> bool {
        self.clicked
    }

    /// Whether this click made it a double click.
    pub fn double_clicked(&self) -> bool {
        self.double_clicked
    }

    /// Whether the widget was right-clicked.
    pub fn secondary_clicked(&self) -> bool {
        self.secondary_clicked
    }

    /// Whether the pointer is on the widget.
    pub fn hovered(&self) -> bool {
        self.hovered
    }

    /// Whether the widget changed the value it edits.
    pub fn changed(&self) -> bool {
        self.changed
    }

    /// Whether the widget has keyboard focus.
    pub fn has_focus(&self) -> bool {
        self.has_focus
    }

    /// Marks the value as changed. Widgets call this when they edit their value.
    pub fn mark_changed(&mut self) {
        self.changed = true;
    }

    /// Merges two responses for one logical widget made of parts: any part's interaction counts.
    #[must_use]
    pub fn union(self, other: Self) -> Self {
        Self {
            id: self.id,
            rect: self.rect.union(other.rect),
            hovered: self.hovered || other.hovered,
            contains_pointer: self.contains_pointer || other.contains_pointer,
            pressed: self.pressed || other.pressed,
            is_pointer_down_on: self.is_pointer_down_on || other.is_pointer_down_on,
            held_at: self.held_at.or(other.held_at),
            clicked: self.clicked || other.clicked,
            double_clicked: self.double_clicked || other.double_clicked,
            secondary_clicked: self.secondary_clicked || other.secondary_clicked,
            dragged: self.dragged || other.dragged,
            drag_delta: if self.dragged {
                self.drag_delta
            } else {
                other.drag_delta
            },
            pointer: self.pointer.or(other.pointer),
            has_focus: self.has_focus || other.has_focus,
            gained_focus: self.gained_focus || other.gained_focus,
            lost_focus: self.lost_focus || other.lost_focus,
            changed: self.changed || other.changed,
            enabled: self.enabled && other.enabled,
        }
    }
}

/// A container's response together with what its contents returned.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InnerResponse<R> {
    /// The value returned by the closure for the contents.
    pub inner: R,

    /// The container's response.
    pub response: Response,
}
