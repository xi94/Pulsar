//! Tooltips: a short label next to a widget the pointer rests on.
//!
//! Widgets ask for a tooltip while they are hovered. The bubble itself is drawn once, at the end of
//! the frame, so it can fade out after its widget let go of it.

use std::time::{Duration, Instant};

use crate::animation::STANDARD_RATE;
use crate::style::visuals::POPUP_ROUNDNESS;
use crate::style::{GlassSurface, TextStyle};
use crate::ui::{Align2, Id, Response, Ui};
use crate::{Rect, Vec2};

const DELAY: Duration = Duration::from_millis(350);

/// The opacity a tooltip counts as gone at.
const HIDDEN: f32 = 0.01;

const PADDING: Vec2 = Vec2::new(10.0, 6.0);
const RADIUS: f32 = 6.0;
const ANCHOR_GAP: f32 = 8.0;
const WINDOW_MARGIN: f32 = 6.0;
const RISE: f32 = 4.0;

/// Which side of its widget a tooltip prefers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Side {
    #[default]
    Above,
    Right,
}

#[derive(Debug, Clone, Default)]
struct TooltipState {
    text: String,
    anchor: Rect,
    side: Side,

    /// Whether a widget asked for the tooltip this frame.
    requested: bool,

    /// Since when a widget has been asking without a break.
    waiting_since: Option<Instant>,

    shown: f32,
}

fn state_id() -> Id {
    Id::ROOT.with("pgui.tooltip")
}

/// Shows `text` above the widget behind `response` once the pointer has rested on it. The tooltip
/// goes below when there is no room above.
///
/// [`Response::on_hover_text`] does the same and chains after adding a widget.
pub fn tooltip(ui: &mut Ui<'_>, response: &Response, text: &str) {
    request(ui, response, text, Side::Above);
}

/// Shows `text` to the right of the widget behind `response`, for the icons of a side rail.
pub fn tooltip_beside(ui: &mut Ui<'_>, response: &Response, text: &str) {
    request(ui, response, text, Side::Right);
}

fn request(ui: &mut Ui<'_>, response: &Response, text: &str, side: Side) {
    if !response.hovered {
        return;
    }

    let now = ui.input().time;
    let state = ui
        .ctx_mut()
        .memory_mut()
        .data_mut::<TooltipState>(state_id());

    if state.text != text {
        text.clone_into(&mut state.text);

        // Moving straight from one widget to the next swaps the text without waiting again.
        if state.shown <= HIDDEN {
            state.waiting_since = None;
        }
    }

    state.waiting_since.get_or_insert(now);
    state.anchor = response.rect;
    state.side = side;
    state.requested = true;
}

/// Whether a widget asked for a tooltip this frame.
pub(super) fn is_tooltip_requested(ui: &Ui<'_>) -> bool {
    ui.ctx()
        .memory()
        .get::<TooltipState>(state_id())
        .is_some_and(|state| state.requested)
}

/// Fades the tooltip and draws it. `ui` covers the window on the tooltip layer.
pub(super) fn show_tooltip(ui: &mut Ui<'_>) {
    let Some(mut state) = ui.ctx_mut().memory_mut().take::<TooltipState>(state_id()) else {
        return;
    };

    if !std::mem::take(&mut state.requested) {
        state.waiting_since = None;
    }

    let now = ui.input().time;
    let waited = state
        .waiting_since
        .map(|since| now.saturating_duration_since(since));

    let is_due = waited.is_some_and(|waited| waited >= DELAY);

    if let Some(waited) = waited
        && !is_due
    {
        ui.ctx().request_repaint_after(DELAY.saturating_sub(waited));
    }

    let target = if is_due { 1.0 } else { 0.0 };
    let delta = ui.input().delta_seconds;
    state.shown = ui
        .ctx()
        .animator()
        .ease_toward(state.shown, target, STANDARD_RATE, delta);

    if state.shown > HIDDEN {
        paint(ui, &state);
    }

    ui.ctx_mut().memory_mut().insert(state_id(), state);
}

fn paint(ui: &mut Ui<'_>, state: &TooltipState) {
    let text = Vec2::new(
        ui.ctx().text_width(TextStyle::Secondary, &state.text),
        ui.ctx().line_height(TextStyle::Secondary),
    );

    let rise = ui.ctx().snap(RISE * (1.0 - state.shown));
    let bubble = place(state, text + PADDING * 2.0, rise, ui.ctx().screen_rect());

    let mut painter = ui.painter();
    let ink = painter.theme().text;

    painter.faded(state.shown, |painter| {
        painter.with_roundness(POPUP_ROUNDNESS, |painter| {
            painter.framed_glass(bubble, RADIUS, GlassSurface::Soft);
        });

        painter.text_in(
            bubble,
            Align2::CENTER,
            TextStyle::Secondary,
            &state.text,
            ink,
        );
    });
}

/// Where a bubble of `size` goes. It starts `rise` closer to its widget and moves away from it.
fn place(state: &TooltipState, size: Vec2, rise: f32, window: Rect) -> Rect {
    let anchor = state.anchor;
    let room = window.inset(WINDOW_MARGIN);
    let last_x = (room.right() - size.x).max(room.x);
    let last_y = (room.bottom() - size.y).max(room.y);

    let (x, y) = match state.side {
        Side::Above => {
            let above = anchor.y - size.y - ANCHOR_GAP + rise;
            let below = anchor.bottom() + ANCHOR_GAP - rise;

            let x = anchor.center().x - size.x * 0.5;
            let y = if above < room.y { below } else { above };
            (x.clamp(room.x, last_x), y)
        }
        Side::Right => {
            let x = anchor.right() + ANCHOR_GAP - rise;
            let y = anchor.center().y - size.y * 0.5;
            (x.min(last_x), y.clamp(room.y, last_y))
        }
    };

    Rect::new(x, y, size.x, size.y)
}

impl Response {
    /// Shows `text` as a tooltip once the pointer rests on the widget. Returns the response, so it
    /// chains after adding a widget.
    ///
    /// ```
    /// # fn example(ui: &mut pgui::Ui<'_>) {
    /// let sync = ui.button("Sync");
    ///
    /// if sync.on_hover_text(ui, "Update every rank").clicked() {
    ///     // Start the update.
    /// }
    /// # }
    /// ```
    pub fn on_hover_text(self, ui: &mut Ui<'_>, text: &str) -> Self {
        tooltip(ui, &self, text);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Rect = Rect::new(0.0, 0.0, 400.0, 300.0);
    const BUBBLE: Vec2 = Vec2::new(80.0, 24.0);

    fn asking_at(anchor: Rect, side: Side) -> TooltipState {
        TooltipState {
            anchor,
            side,
            ..TooltipState::default()
        }
    }

    #[test]
    fn a_tooltip_sits_above_its_widget() {
        let state = asking_at(Rect::new(100.0, 100.0, 40.0, 20.0), Side::Above);
        let bubble = place(&state, BUBBLE, 0.0, WINDOW);

        assert_eq!(bubble, Rect::new(80.0, 68.0, 80.0, 24.0));
    }

    #[test]
    fn a_tooltip_moves_below_when_there_is_no_room_above() {
        let state = asking_at(Rect::new(100.0, 10.0, 40.0, 20.0), Side::Above);
        let bubble = place(&state, BUBBLE, 0.0, WINDOW);

        assert_eq!(bubble.y, 38.0);
    }
}
