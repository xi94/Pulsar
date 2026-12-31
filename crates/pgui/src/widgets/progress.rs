//! Busy and progress indicators: the spinner, the progress bar and the meter.

use crate::graphics::Gradient;
use crate::style::Icon;
use crate::ui::{Id, Painter, Response, Sense, Ui, Widget};
use crate::{Color, Rect, Vec2};

/// An icon that keeps turning while something is busy.
#[derive(Debug, Clone, Copy)]
#[must_use = "add it with `ui.add(...)`"]
pub struct Spinner {
    icon: Icon,
    size: f32,
    turns_per_second: f32,
    color: Option<Color>,
}

impl Default for Spinner {
    fn default() -> Self {
        Self {
            icon: Icon::Update,
            size: 16.0,
            turns_per_second: 1.0,
            color: None,
        }
    }
}

impl Spinner {
    /// Sets the diameter.
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// Turns another icon.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = icon;
        self
    }

    /// Sets how many turns the icon makes per second.
    pub fn speed(mut self, turns_per_second: f32) -> Self {
        self.turns_per_second = turns_per_second;
        self
    }

    /// Draws in `color` instead of the accent.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

impl Widget for Spinner {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        let response = ui.allocate(Vec2::new(self.size, self.size), Sense::DISPLAY);
        let turns = (ui.ctx().seconds() * self.turns_per_second).fract();
        let color = self.color.unwrap_or(ui.style().accent);

        ui.painter()
            .rotated_icon(response.rect, self.icon, turns, color);

        ui.repaint_while_visible(response.rect);

        response
    }
}

/// The turn of an icon that spins while `busy` and finishes its last lap afterwards, in full turns.
pub(crate) fn busy_turn(ui: &mut Ui<'_>, id: Id, busy: bool) -> f32 {
    const TURNS_PER_SECOND: f32 = 1.2;
    const LAST_LAP_RATE: f32 = 15.0;

    let delta = ui.input().delta_seconds;
    let turn = ui.ctx().memory().get::<f32>(id).unwrap_or(0.0);

    let next = if busy {
        ui.ctx().request_repaint();
        (turn + TURNS_PER_SECOND * delta).fract()
    } else if turn > 0.0 {
        let animator = ui.ctx().animator();
        // A whole turn looks like no turn at all, so the lap ends by starting over.
        animator
            .ease_toward(turn, 1.0, LAST_LAP_RATE, delta)
            .fract()
    } else {
        0.0
    };

    if next != turn {
        ui.ctx_mut().memory_mut().insert(id, next);
    }

    next
}

/// A glowing bar that fills up, with a sheen running along it.
#[derive(Debug, Clone, Copy)]
#[must_use = "add it with `ui.add(...)`"]
pub struct ProgressBar {
    fraction: f32,
    height: f32,
}

impl ProgressBar {
    /// A bar filled to `fraction`, 0 to 1.
    pub fn new(fraction: f32) -> Self {
        Self {
            fraction: fraction.clamp(0.0, 1.0),
            height: 3.0,
        }
    }

    /// Sets the thickness.
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }
}

impl Widget for ProgressBar {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        let size = Vec2::new(ui.available_width(), self.height);
        let response = ui.allocate(size, Sense::DISPLAY);
        let seconds = ui.ctx().seconds();

        paint_progress(&mut ui.painter(), response.rect, self.fraction, seconds);

        if self.fraction > 0.0 {
            ui.repaint_while_visible(response.rect);
        }

        response
    }
}

/// Paints a progress bar into `track`. `seconds` drives the sheen.
pub(crate) fn paint_progress(painter: &mut Painter<'_>, track: Rect, fraction: f32, seconds: f32) {
    const GLOW_LAYERS: [(f32, u8); 2] = [(2.0, 54), (4.0, 27)];

    let accent = painter.accent();
    let control = painter.theme().control;
    let radius = track.h * 0.5;
    let fill = track.with_size(track.w * fraction.clamp(0.0, 1.0), track.h);

    painter.rect(track, radius, control);

    if fill.w <= 0.0 {
        return;
    }

    for (spread, alpha) in GLOW_LAYERS {
        painter.rect(
            fill.outset(spread),
            radius + spread,
            accent.with_alpha(alpha),
        );
    }

    painter.rect(fill, radius, accent);
    painter.clipped(fill, |painter| paint_sheen(painter, fill, seconds));
}

/// The height of the bar from [`paint_edge_progress`].
pub(crate) const EDGE_BAR: f32 = 3.0;

/// Paints a progress bar along the whole bottom edge of `card`, round corners included. Its glow
/// swells and fades with `seconds`, and the sheen runs along it.
pub(crate) fn paint_edge_progress(
    painter: &mut Painter<'_>,
    card: Rect,
    radius: f32,
    fraction: f32,
    seconds: f32,
) {
    const GLOW: f32 = 10.0;
    const FAINTEST: f32 = 0.45;
    const STRONGEST: f32 = 0.95;
    const PULSES_PER_SECOND: f32 = 0.7;

    let accent = painter.accent();
    let control = painter.theme().control;

    let mut inside = card;
    let track = inside.split_bottom(EDGE_BAR);
    let fill = track.with_size(track.w * fraction.clamp(0.0, 1.0), track.h);

    // Only the strip of the card's own shape shows, so the bar has the same corners.
    painter.clipped(track, |painter| painter.rect(card, radius, control));

    if fill.w <= 0.0 {
        return;
    }

    let swell = 0.5 + 0.5 * (seconds * PULSES_PER_SECOND * std::f32::consts::TAU).sin();
    let glow = FAINTEST + (STRONGEST - FAINTEST) * swell;
    painter.glow(fill, EDGE_BAR * 0.5, GLOW, accent, glow);
    painter.clipped(fill, |painter| painter.rect(card, radius, accent));

    // The sheen has square ends, so it stays between the corners.
    let corner = painter.radii(radius).bottom_left;
    let straight = track.inset_xy(corner, 0.0);
    painter.clipped(fill, |painter| {
        painter.clipped(straight, |painter| paint_sheen(painter, fill, seconds));
    });
}

/// The bright band that runs along a progress bar.
fn paint_sheen(painter: &mut Painter<'_>, fill: Rect, seconds: f32) {
    const WIDTH: f32 = 46.0;
    const RUNS_PER_SECOND: f32 = 0.55;
    const LIFT: u8 = 70;
    const ALPHA: u8 = 120;

    let progress = (seconds * RUNS_PER_SECOND).fract();
    let left = fill.x - WIDTH + progress * (fill.w + WIDTH);
    let half = WIDTH * 0.5;

    let peak = painter.accent().lightened(LIFT).with_alpha(ALPHA);
    let edge = peak.with_alpha(0);

    painter.gradient(
        Rect::new(left, fill.y, half, fill.h),
        Gradient::horizontal(edge, peak),
    );

    painter.gradient(
        Rect::new(left + half, fill.y, half, fill.h),
        Gradient::horizontal(peak, edge),
    );
}

/// A thin square-ended bar that shows how full something is, in a colour of its own. When that
/// changes, it glides to the new fraction.
#[derive(Debug, Clone, Copy)]
#[must_use = "add it with `ui.add(...)`"]
pub struct Meter {
    id_salt: Id,
    fraction: f32,
    size: Vec2,
    color: Color,
}

impl Meter {
    /// A meter filled to `fraction`, 0 to 1, in `color`.
    #[track_caller]
    pub fn new(fraction: f32, size: Vec2, color: Color) -> Self {
        Self {
            id_salt: Id::of_caller(),
            fraction: fraction.clamp(0.0, 1.0),
            size,
            color,
        }
    }
}

impl Widget for Meter {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        const TRACK_TINT: f32 = 0.16;
        const GLOW_BLUR: f32 = 8.0;
        const GLOW_ALPHA: u8 = 60;

        let id = ui.widget_id("meter", self.id_salt);
        let fraction = ui.ctx_mut().animate(id, self.fraction);

        let response = ui.allocate(self.size, Sense::DISPLAY);
        let track = response.rect;
        let fill = track.with_size(ui.ctx().snap(track.w * fraction), track.h);

        let mut painter = ui.painter();
        let track_color = painter.theme().tint(TRACK_TINT);
        painter.rect(track, 0.0, track_color);

        if fill.w > 0.0 {
            let glow = self.color.with_alpha(GLOW_ALPHA);
            painter.shadow(fill, fill.h * 0.5, GLOW_BLUR, glow);
            painter.rect(fill, 0.0, self.color);
        }

        response
    }
}

impl Ui<'_> {
    /// A bar filled to `fraction`, 0 to 1.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # struct Form { loaded: u32, total: u32 }
    /// # impl Form { fn show(&mut self, ui: &mut Ui<'_>) {
    /// ui.progress_bar(self.loaded as f32 / self.total as f32);
    /// # }}
    /// ```
    pub fn progress_bar(&mut self, fraction: f32) -> Response {
        self.add(ProgressBar::new(fraction))
    }

    /// An icon that keeps turning while something is busy.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # fn show(ui: &mut Ui<'_>) {
    /// ui.horizontal(|ui| {
    ///     ui.spinner();
    ///     ui.label("Loading");
    /// });
    /// # }
    /// ```
    pub fn spinner(&mut self) -> Response {
        self.add(Spinner::default())
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;
    use crate::{Context, RawInput};

    #[test]
    fn a_meter_glides_to_another_fraction() {
        const SIZE: Vec2 = Vec2::new(200.0, 2.0);

        let mut ctx = Context::new();
        let mut time = Instant::now();

        // The right end of the fill, which is the last thing the meter draws.
        let mut filled_to = |fraction: f32| {
            time += Duration::from_millis(16);
            let input = RawInput {
                time,
                ..RawInput::default()
            };

            ctx.run(input, |ui| {
                ui.add(Meter::new(fraction, SIZE, Color::WHITE));
            });

            let vertices = ctx.draw_list().vertices();
            let fill = &vertices[vertices.len() - 4..];
            fill.iter()
                .fold(0.0, |right: f32, vertex| right.max(vertex.position[0]))
        };

        let low = filled_to(0.2);
        let gliding = filled_to(0.8);
        let high = (0..60).fold(gliding, |_, _| filled_to(0.8));

        assert!(low < gliding && gliding < high, "{low}, {gliding}, {high}");
        assert!((high - low - SIZE.x * 0.6).abs() < 1.5, "{low}, {high}");
    }
}
