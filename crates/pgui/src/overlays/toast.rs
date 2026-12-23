//! Toasts: a short message at the bottom of the window that leaves by itself.
//!
//! One toast is shown at a time, and a new one replaces it. Resting the pointer on a toast stops its
//! clock.

use std::time::{Duration, Instant};

use crate::animation::STANDARD_RATE;
use crate::style::visuals::POPUP_ROUNDNESS;
use crate::style::{Icon, TextStyle, visuals};
use crate::ui::{Context, Id, Painter, Sense, Ui};
use crate::widgets::paint_progress;
use crate::{Rect, Vec2};

const LIFETIME: Duration = Duration::from_secs(4);

/// The presence a leaving toast counts as gone at.
const HIDDEN: f32 = 0.01;

/// A toast that is still arriving cannot be clicked by accident.
const CLICKABLE_PRESENCE: f32 = 0.6;

const PADDING: Vec2 = Vec2::new(16.0, 9.0);
const MAX_RADIUS: f32 = 22.0;
const SLIDE: f32 = 14.0;
const ICON: f32 = 15.0;
const ICON_GAP: f32 = 8.0;
const ICON_TURNS_PER_SECOND: f32 = 0.2;
const BAR_HEIGHT: f32 = 3.0;
const BAR_GAP: f32 = 7.0;
const BREATHING_ROOM: f32 = 26.0;
const MIN_WIDTH: f32 = 150.0;
const MAX_WIDTH: f32 = 300.0;
const MAX_LINES: usize = 2;

/// Identifies a toast that was shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ToastId(u64);

/// A short message for the user. Show it with [`Context::toast`].
///
/// ```
/// use pgui::prelude::*;
///
/// fn undo_toast(ui: &mut Ui<'_>, undo: &mut Option<ToastId>) {
///     if ui.button("Delete").clicked() {
///         let toast = Toast::new("Deleted. Click to undo.").icon(Icon::Trash);
///         *undo = Some(ui.ctx_mut().toast(toast));
///     }
///
///     if undo.is_some_and(|toast| ui.ctx_mut().take_toast_click(toast)) {
///         // Bring the item back.
///     }
/// }
/// ```
#[derive(Debug, Clone, PartialEq)]
#[must_use = "show it with `ctx.toast(...)`"]
pub struct Toast {
    text: String,
    icon: Option<Icon>,
    spins: bool,
    lifetime: Duration,
    clickable: bool,
}

impl Toast {
    /// A toast showing `text`, wrapped over a few lines when it is long.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            icon: None,
            spins: false,
            lifetime: LIFETIME,
            clickable: true,
        }
    }

    /// A toast that counts down to something and cannot be clicked away.
    pub fn countdown(text: impl Into<String>, lifetime: Duration) -> Self {
        Self {
            lifetime,
            clickable: false,
            ..Self::new(text)
        }
    }

    /// Shows `icon` before the text.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Shows `icon` before the text and keeps it turning, for work that is still going on.
    pub fn spinning_icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self.spins = true;
        self
    }

    /// Keeps the toast up for `lifetime`.
    pub fn lifetime(mut self, lifetime: Duration) -> Self {
        self.lifetime = lifetime;
        self
    }
}

#[derive(Debug, Clone)]
struct LiveToast {
    id: ToastId,
    toast: Toast,
    time_left: Duration,

    /// When the clock last ran. It runs on real time, since the animation step is capped and barely
    /// moves while the window idles.
    ticked_at: Option<Instant>,

    is_leaving: bool,
    presence: f32,
}

#[derive(Debug, Clone, Default)]
struct ToastState {
    live: Option<LiveToast>,
    clicked: Option<ToastId>,
    shown_count: u64,
}

fn state_id() -> Id {
    Id::ROOT.with("pgui.toast")
}

impl Context {
    /// Shows `toast` at the bottom of the window in place of the current one. Keep the id to learn
    /// about a click with [`Context::take_toast_click`].
    pub fn toast(&mut self, toast: Toast) -> ToastId {
        let state = self.memory_mut().data_mut::<ToastState>(state_id());
        state.shown_count += 1;
        state.clicked = None;

        let id = ToastId(state.shown_count);
        let presence = state.live.as_ref().map_or(0.0, |live| live.presence);
        state.live = Some(LiveToast {
            id,
            time_left: toast.lifetime,
            toast,
            ticked_at: None,
            is_leaving: false,
            presence,
        });

        self.request_repaint();
        id
    }

    /// Whether the toast `id` was clicked. A click is reported once.
    pub fn take_toast_click(&mut self, id: ToastId) -> bool {
        let state = self.memory_mut().data_mut::<ToastState>(state_id());
        state.clicked.take_if(|clicked| *clicked == id).is_some()
    }

    /// Whether the toast `id` is still up and not leaving.
    pub fn is_toast_showing(&self, id: ToastId) -> bool {
        self.memory()
            .get::<ToastState>(state_id())
            .and_then(|state| state.live)
            .is_some_and(|live| live.id == id && !live.is_leaving)
    }

    /// Lets the current toast leave early.
    pub fn dismiss_toast(&mut self) {
        let state = self.memory_mut().data_mut::<ToastState>(state_id());

        if let Some(live) = &mut state.live {
            live.is_leaving = true;
        }

        self.request_repaint();
    }
}

/// Runs the toast's clock and draws it. `ui` covers the window on the tooltip layer.
pub(super) fn show_toast(ui: &mut Ui<'_>) {
    let Some(mut state) = ui.ctx_mut().memory_mut().take::<ToastState>(state_id()) else {
        return;
    };

    if let Some(mut live) = state.live.take() {
        if show_live(ui, &mut live) {
            state.clicked = Some(live.id);
        }

        let is_gone = live.is_leaving && live.presence <= HIDDEN;
        state.live = (!is_gone).then_some(live);
    }

    ui.ctx_mut().memory_mut().insert(state_id(), state);
}

/// Shows the toast for one frame. Returns whether it was clicked.
fn show_live(ui: &mut Ui<'_>, live: &mut LiveToast) -> bool {
    let target = if live.is_leaving { 0.0 } else { 1.0 };
    let delta = ui.input().delta_seconds;
    live.presence = ui
        .ctx()
        .animator()
        .ease_toward(live.presence, target, STANDARD_RATE, delta);

    let card = place(ui, live);
    let can_click = live.toast.clickable && !live.is_leaving && live.presence >= CLICKABLE_PRESENCE;
    let touch = can_click.then(|| ui.interact(card, state_id().with("card"), Sense::CLICK));

    let is_hovered = touch.is_some_and(|touch| touch.hovered);
    let is_clicked = touch.is_some_and(|touch| touch.clicked());

    run_clock(ui, live, is_hovered);
    live.is_leaving |= is_clicked;

    let seconds = ui.ctx().seconds();
    ui.painter()
        .faded(live.presence, |painter| paint(painter, live, card, seconds));

    // The bar under the text moves all the time.
    ui.ctx().request_repaint();

    is_clicked
}

/// Takes the time since the last frame off the toast's life, unless the pointer rests on it.
fn run_clock(ui: &Ui<'_>, live: &mut LiveToast, is_paused: bool) {
    let now = ui.input().time;
    let since_tick = live
        .ticked_at
        .map_or(Duration::ZERO, |tick| now.saturating_duration_since(tick));

    live.ticked_at = Some(now);

    if !is_paused {
        live.time_left = live.time_left.saturating_sub(since_tick);
    }

    live.is_leaving |= live.time_left.is_zero();
}

fn icon_space(toast: &Toast) -> f32 {
    toast.icon.map_or(0.0, |_| ICON + ICON_GAP)
}

fn place(ui: &Ui<'_>, live: &LiveToast) -> Rect {
    let ctx = ui.ctx();
    let toast = &live.toast;

    let chrome = PADDING.x * 2.0 + icon_space(toast);
    let text_width = ctx.text_width(TextStyle::Secondary, &toast.text);
    let width = (chrome + text_width + BREATHING_ROOM).clamp(MIN_WIDTH, MAX_WIDTH);

    let text = ctx.wrapped_text_size(TextStyle::Secondary, &toast.text, width - chrome, MAX_LINES);
    let height = PADDING.y * 2.0 + text.y + BAR_GAP + BAR_HEIGHT;

    let window = ctx.screen_rect();
    let slide = ctx.snap(SLIDE * (1.0 - live.presence));
    let bottom = window.bottom() - ctx.style().spacing.toast_margin;

    Rect::new(
        window.center().x - width * 0.5,
        bottom - height + slide,
        width,
        height,
    )
}

fn paint(painter: &mut Painter<'_>, live: &LiveToast, card: Rect, seconds: f32) {
    let toast = &live.toast;
    let accent = painter.accent();
    let ink = painter.theme().text;
    let radius = MAX_RADIUS.min(card.h * 0.5);

    painter.with_roundness(POPUP_ROUNDNESS, |painter| {
        visuals::popup_surface(painter, card, radius, 1.0);
    });

    let mut content = card.inset_xy(PADDING.x, PADDING.y);
    let bar = content.split_bottom(BAR_HEIGHT);

    if let Some(icon) = toast.icon {
        let line = painter.line_height(TextStyle::Secondary);
        let turns = if toast.spins {
            (seconds * ICON_TURNS_PER_SECOND).fract()
        } else {
            0.0
        };

        let area = content.split_left(ICON).with_size(ICON, line);
        painter.rotated_icon(area.centered(ICON, ICON), icon, turns, accent);
        content.split_left(ICON_GAP);
    }

    painter.text_wrapped(
        content.origin(),
        content.w,
        TextStyle::Secondary,
        &toast.text,
        ink,
        MAX_LINES,
    );

    let left = live.time_left.as_secs_f32() / toast.lifetime.as_secs_f32().max(f32::EPSILON);
    paint_progress(painter, bar, left, seconds);
}
