//! Shows the whole of a text that was cut short, once the pointer rests on it.
//!
//! No widget has to ask for this. Text that is drawn with an ellipsis under the pointer reports
//! itself, and the hint picks it up at the end of the frame.

use std::time::{Duration, Instant};

use crate::animation::STANDARD_RATE;
use crate::style::visuals::POPUP_ROUNDNESS;
use crate::style::{GlassSurface, TextStyle};
use crate::ui::{Id, Ui};
use crate::{Rect, Vec2};

const DELAY: Duration = Duration::from_millis(450);

/// The opacity a hint counts as gone at.
const HIDDEN: f32 = 0.01;

const PADDING: Vec2 = Vec2::new(10.0, 7.0);
const RADIUS: f32 = 8.0;
const ANCHOR_GAP: f32 = 6.0;
const WINDOW_MARGIN: f32 = 8.0;
const RISE: f32 = 4.0;
const MIN_WRAP_WIDTH: f32 = 40.0;
const MAX_WRAP_WIDTH: f32 = 360.0;
const MAX_LINES: usize = 8;

#[derive(Debug, Clone, Default)]
struct HintState {
    text: String,
    anchor: Rect,
    waiting_since: Option<Instant>,
    shown: f32,
}

fn state_id() -> Id {
    Id::ROOT.with("pgui.truncation_hint")
}

/// Fades the hint and draws it. `ui` covers the window on the tooltip layer. A tooltip and a held
/// button both take precedence over the hint.
pub(super) fn show_truncation_hint(ui: &mut Ui<'_>, is_suppressed: bool) {
    let now = ui.input().time;
    let mut state = ui
        .ctx_mut()
        .memory_mut()
        .take::<HintState>(state_id())
        .unwrap_or_default();

    let under_pointer = ui
        .ctx()
        .truncated_text_under_pointer()
        .filter(|_| !is_suppressed)
        .map(|found| (found.text.clone(), found.bounds));

    if let Some((text, bounds)) = under_pointer {
        if state.text != text && state.shown <= HIDDEN {
            state.waiting_since = None;
        }

        state.waiting_since.get_or_insert(now);
        state.text = text;
        state.anchor = bounds;
    } else {
        state.waiting_since = None;
    }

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

fn paint(ui: &mut Ui<'_>, state: &HintState) {
    let window = ui.ctx().screen_rect();
    let room = window.inset(WINDOW_MARGIN);
    let wrap_width = (room.w - PADDING.x * 2.0).clamp(MIN_WRAP_WIDTH, MAX_WRAP_WIDTH);

    let text = ui
        .ctx()
        .wrapped_text_size(TextStyle::Secondary, &state.text, wrap_width, MAX_LINES);

    let size = text + PADDING * 2.0;
    let rise = RISE * (1.0 - state.shown);

    let below = state.anchor.bottom() + ANCHOR_GAP + rise;
    let above = state.anchor.y - ANCHOR_GAP - size.y - rise;
    let fits_below = below + size.y <= room.bottom();

    let last_x = (room.right() - size.x).max(room.x);
    let x = (state.anchor.x - PADDING.x).clamp(room.x, last_x);
    let y = if fits_below { below } else { above };
    let card = Rect::new(ui.ctx().snap(x), ui.ctx().snap(y), size.x, size.y);

    let mut painter = ui.painter();
    let ink = painter.theme().text;

    painter.faded(state.shown, |painter| {
        painter.with_roundness(POPUP_ROUNDNESS, |painter| {
            painter.popup_shadow(card, RADIUS, 1.0);
            painter.framed_glass(card, RADIUS, GlassSurface::Soft);
        });

        painter.text_wrapped(
            card.origin() + PADDING,
            wrap_width,
            TextStyle::Secondary,
            &state.text,
            ink,
            MAX_LINES,
        );
    });
}
