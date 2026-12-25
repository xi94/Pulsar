//! Toasts: a short message at the bottom of the window that leaves by itself.
//!
//! One toast is shown at a time, and a new one replaces it. Resting the pointer on a toast stops
//! its clock, and a right click sends it away.

use std::time::{Duration, Instant};

use crate::animation::STANDARD_RATE;
use crate::style::theme::hovered;
use crate::style::visuals::POPUP_ROUNDNESS;
use crate::style::{Icon, TextStyle, visuals};
use crate::ui::{Align2, Context, Id, Painter, Sense, Ui};
use crate::widgets::{EDGE_BAR, paint_edge_progress};
use crate::{Rect, Vec2};

const LIFETIME: Duration = Duration::from_secs(4);

/// The presence a leaving toast counts as gone at.
const HIDDEN: f32 = 0.01;

/// A toast that is still arriving cannot be clicked by accident.
const CLICKABLE_PRESENCE: f32 = 0.6;

const STYLE: TextStyle = TextStyle::Body;
const PADDING: Vec2 = Vec2::new(14.0, 11.0);
const SLIDE: f32 = 14.0;
const ICON: f32 = 16.0;
const ICON_GAP: f32 = 10.0;

/// The space between the text and what is at the other end.
const END_GAP: f32 = 28.0;

const MAX_WIDTH: f32 = 460.0;
const WINDOW_MARGIN: f32 = 16.0;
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
///         let toast = Toast::new("Deleted").icon(Icon::Trash).action("Undo");
///         *undo = Some(ui.ctx_mut().toast(toast));
///     }
///
///     if undo.is_some_and(|toast| ui.ctx_mut().take_toast_click(toast)) {
///         // Bring the item back.
///     }
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use = "show it with `ctx.toast(...)`"]
pub struct Toast {
    text: String,
    glyph: Option<Glyph>,
    end: End,
    lifetime: Duration,
}

/// The sign before the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Glyph {
    Icon(Icon),
    Success,
    Error,
}

/// What is at the other end of the toast.
#[derive(Debug, Clone, PartialEq, Eq)]
enum End {
    Nothing,

    /// What a click does.
    Action(String),

    /// The words before the seconds that are left.
    Countdown(String),
}

impl Toast {
    /// A toast showing `text`, wrapped over two lines when it is long.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            glyph: None,
            end: End::Nothing,
            lifetime: LIFETIME,
        }
    }

    /// A toast about something that worked, with a check mark.
    pub fn success(text: impl Into<String>) -> Self {
        Self {
            glyph: Some(Glyph::Success),
            ..Self::new(text)
        }
    }

    /// A toast about something that went wrong, with an exclamation mark.
    pub fn error(text: impl Into<String>) -> Self {
        Self {
            glyph: Some(Glyph::Error),
            ..Self::new(text)
        }
    }

    /// Shows `icon` before the text.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.glyph = Some(Glyph::Icon(icon));
        self
    }

    /// Says what a click on the toast does, such as "Undo". Without an action, a click only sends
    /// the toast away, like a right click always does.
    pub fn action(mut self, action: impl Into<String>) -> Self {
        self.end = End::Action(action.into());
        self
    }

    /// Counts down the seconds until something happens after `words`, such as "Closes in". The
    /// toast stays up for all of `lifetime`, unless a right click sends it away.
    pub fn countdown(mut self, words: impl Into<String>, lifetime: Duration) -> Self {
        self.end = End::Countdown(words.into());
        self.lifetime = lifetime;
        self
    }

    /// Keeps the toast up for `lifetime`.
    pub fn lifetime(mut self, lifetime: Duration) -> Self {
        self.lifetime = lifetime;
        self
    }

    fn is_clickable(&self) -> bool {
        !matches!(self.end, End::Countdown(_))
    }

    /// The text at the other end with `left` to go.
    fn end_text(&self, left: Duration) -> String {
        match &self.end {
            End::Nothing => String::new(),
            End::Action(action) => action.clone(),
            End::Countdown(words) => format!("{words} {} s", whole_seconds(left)),
        }
    }
}

/// `left` in seconds, rounded up so that the last one ends at zero.
fn whole_seconds(left: Duration) -> u64 {
    left.as_secs() + u64::from(left.subsec_nanos() > 0)
}

#[derive(Debug, Clone)]
struct LiveToast {
    id: ToastId,
    toast: Toast,
    time_left: Duration,

    /// When the clock last ran. It runs on real time, since the animation step is capped and barely
    /// moves while the window idles.
    ticked_at: Option<Instant>,

    /// Whether the pointer has rested on it since then.
    is_paused: bool,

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
            is_paused: false,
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
    let can_touch = !live.is_leaving && live.presence >= CLICKABLE_PRESENCE;
    let can_click = live.toast.is_clickable();

    let id = state_id().with("card");
    let touch = can_touch.then(|| ui.interact(card, id, Sense::CLICK));
    let is_hovered = can_click && touch.is_some_and(|touch| touch.hovered);
    let is_clicked = can_click && touch.is_some_and(|touch| touch.clicked());
    let is_sent_away = touch.is_some_and(|touch| touch.secondary_clicked());
    let light = ui.ctx_mut().animate_bool(id, is_hovered);

    run_clock(ui, live, is_hovered);
    live.is_leaving |= is_clicked || is_sent_away;

    let seconds = ui.ctx().seconds();
    ui.painter().faded(live.presence, |painter| {
        paint(painter, live, card, light, seconds);
    });

    // The bar moves all the time.
    ui.ctx().request_repaint();

    is_clicked
}

impl LiveToast {
    /// The part of its time that is left, from 1 to 0.
    fn fraction_left(&self) -> f32 {
        self.time_left.as_secs_f32() / self.toast.lifetime.as_secs_f32().max(f32::EPSILON)
    }
}

/// Takes the time since the last frame off the toast's life, unless the pointer rested on it.
fn run_clock(ui: &Ui<'_>, live: &mut LiveToast, is_paused: bool) {
    let now = ui.input().time;
    let since_tick = live
        .ticked_at
        .map_or(Duration::ZERO, |tick| now.saturating_duration_since(tick));

    if !live.is_paused {
        live.time_left = live.time_left.saturating_sub(since_tick);
    }

    live.ticked_at = Some(now);
    live.is_paused = is_paused;
    live.is_leaving |= live.time_left.is_zero();
}

/// The width of everything beside the text. It stays the same while seconds are counted down.
fn chrome_width(ctx: &Context, toast: &Toast) -> f32 {
    let glyph = toast.glyph.map_or(0.0, |_| ICON + ICON_GAP);
    let end = toast.end_text(toast.lifetime);
    let end = if end.is_empty() {
        0.0
    } else {
        END_GAP + ctx.text_width(STYLE, &end).ceil()
    };

    PADDING.x * 2.0 + glyph + end
}

fn place(ui: &Ui<'_>, live: &LiveToast) -> Rect {
    let ctx = ui.ctx();
    let toast = &live.toast;
    let window = ctx.screen_rect();

    let chrome = chrome_width(ctx, toast);
    let natural = chrome + ctx.text_width(STYLE, &toast.text).ceil();
    let room = window.w - WINDOW_MARGIN * 2.0;
    let width = natural.min(MAX_WIDTH * ctx.text_scale()).min(room);

    let text = ctx.wrapped_text_size(STYLE, &toast.text, width - chrome, MAX_LINES);
    let height = PADDING.y * 2.0 + text.y + EDGE_BAR;

    let slide = ctx.snap(SLIDE * (1.0 - live.presence));
    let bottom = window.bottom() - ctx.style().spacing.toast_margin;

    Rect::new(
        ctx.snap(window.center().x - width * 0.5),
        bottom - height + slide,
        width,
        height,
    )
}

/// Draws the toast. `light` is how much the pointer lights it up, from 0 to 1, and `seconds` moves
/// the bar.
fn paint(painter: &mut Painter<'_>, live: &LiveToast, card: Rect, light: f32, seconds: f32) {
    let toast = &live.toast;
    let theme = *painter.theme();
    let accent = painter.accent();
    let radius = painter.style().radii.popup;

    painter.with_roundness(POPUP_ROUNDNESS, |painter| {
        visuals::popup_surface(painter, card, radius, 1.0);
        paint_edge_progress(painter, card, radius, live.fraction_left(), seconds);
    });

    let mut above_bar = card;
    above_bar.split_bottom(EDGE_BAR);

    let mut content = above_bar.inset_xy(PADDING.x, PADDING.y);

    if let Some(glyph) = toast.glyph {
        let area = content.split_left(ICON).centered(ICON, ICON);
        content.split_left(ICON_GAP);

        match glyph {
            Glyph::Icon(icon) => painter.icon(area, icon, theme.text_dim),
            Glyph::Success => painter.check_drawn(area, live.presence, theme.success),
            Glyph::Error => painter.alert(area, theme.error),
        }
    }

    let end_ink = match toast.end {
        End::Action(_) => accent.mix(hovered(accent), light),
        End::Nothing | End::Countdown(_) => theme.text_faint,
    };

    let end = toast.end_text(live.time_left);
    painter.text_in(content, Align2::RIGHT_CENTER, STYLE, &end, end_ink);

    let text_width = card.w - chrome_width(painter.ctx(), toast);
    painter.text_wrapped(
        content.origin(),
        text_width,
        STYLE,
        &toast.text,
        theme.text,
        MAX_LINES,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{InputEvent, RawInput};

    const WINDOW: Vec2 = Vec2::new(800.0, 600.0);

    /// Shows a frame `later` than the last one, with `events` in it.
    fn frame(ctx: &mut Context, later: Duration, events: Vec<InputEvent>) {
        let input = RawInput {
            time: ctx.input().time + later,
            screen_size: WINDOW,
            events,
            ..RawInput::default()
        };

        ctx.run(input, |_| {});
    }

    fn settle(ctx: &mut Context) {
        const FRAMES: usize = 20;

        for _ in 0..FRAMES {
            frame(ctx, Duration::from_millis(16), Vec::new());
        }
    }

    #[test]
    fn a_toast_waits_while_the_pointer_rests_on_it() {
        let mut ctx = Context::new();
        let toast = ctx.toast(Toast::new("Deleted").action("Undo"));
        settle(&mut ctx);

        let on_it = Vec2::new(WINDOW.x * 0.5, WINDOW.y - 50.0);
        let away = Vec2::new(10.0, 10.0);
        let moved = |position| vec![InputEvent::PointerMove { position }];

        frame(&mut ctx, Duration::from_millis(16), moved(on_it));
        frame(&mut ctx, Duration::from_millis(16), Vec::new());
        frame(&mut ctx, LIFETIME * 2, moved(away));
        assert!(ctx.is_toast_showing(toast));

        frame(&mut ctx, Duration::from_millis(16), Vec::new());
        frame(&mut ctx, LIFETIME, Vec::new());
        assert!(!ctx.is_toast_showing(toast));
    }

    #[test]
    fn a_right_click_sends_any_toast_away_without_its_action() {
        let on_it = Vec2::new(WINDOW.x * 0.5, WINDOW.y - 50.0);
        let right_click = || vec![InputEvent::RightClick { position: on_it }];

        let toasts = [
            Toast::new("Deleted").action("Undo"),
            Toast::new("Copied").countdown("Clears in", LIFETIME),
        ];

        for toast in toasts {
            let mut ctx = Context::new();
            let toast = ctx.toast(toast);
            settle(&mut ctx);

            frame(&mut ctx, Duration::from_millis(16), right_click());
            frame(&mut ctx, Duration::from_millis(16), Vec::new());

            assert!(!ctx.is_toast_showing(toast));
            assert!(!ctx.take_toast_click(toast));
        }
    }

    #[test]
    fn a_countdown_ends_at_zero() {
        let toast = Toast::new("Copied").countdown("Clears in", Duration::from_secs(30));

        assert_eq!(
            toast.end_text(Duration::from_millis(29_001)),
            "Clears in 30 s"
        );

        assert_eq!(toast.end_text(Duration::from_millis(1)), "Clears in 1 s");
        assert_eq!(toast.end_text(Duration::ZERO), "Clears in 0 s");
    }
}
