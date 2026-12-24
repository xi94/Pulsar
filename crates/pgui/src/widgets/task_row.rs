//! One task of several that run after each other.

use std::f32::consts::TAU;

use crate::style::TextStyle;
use crate::ui::{Align, Align2, Painter, Response, Sense, Ui, Widget};
use crate::{Color, Rect, Vec2};

const HEIGHT: f32 = 34.0;
const MARK: f32 = 16.0;
const LABEL_GAP: f32 = 12.0;

const MESSAGE_STYLE: TextStyle = TextStyle::Secondary;
const MESSAGE_MAX_LINES: usize = 3;

/// How far the message reaches up into the row, so that it stays close to its label.
const MESSAGE_RISE: f32 = 6.0;
const MESSAGE_BOTTOM_GAP: f32 = 8.0;

/// How far a task is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TaskStatus {
    /// It has not started yet.
    #[default]
    Waiting,
    Running,
    Done,

    /// It stopped, and the user has to take it from there.
    NeedsAttention,
    Failed,
}

impl TaskStatus {
    fn mark_color(self, painter: &Painter<'_>) -> Color {
        match self {
            Self::Waiting => painter.theme().text_faint,
            Self::Running | Self::NeedsAttention => painter.accent(),
            Self::Done => painter.theme().success,
            Self::Failed => painter.theme().error,
        }
    }

    fn label_color(self, ui: &Ui<'_>) -> Color {
        match self {
            Self::Waiting => ui.theme().text_faint,
            Self::Done => ui.theme().text_dim,
            Self::Running | Self::NeedsAttention | Self::Failed => ui.theme().text,
        }
    }

    fn message_color(self, ui: &Ui<'_>) -> Color {
        /// Plain error red is hard to read as a sentence, so it takes some of the text's colour.
        const TEXT_SHARE: f32 = 0.25;

        let theme = ui.theme();
        if self == Self::Failed {
            theme.error.mix(theme.text, TEXT_SHARE)
        } else {
            theme.text_dim
        }
    }
}

/// A task with a mark for how far it is, across the available width.
///
/// Put several under each other for work that goes on in steps. The mark of the running one turns.
///
/// ```
/// use pgui::prelude::*;
///
/// fn backup(ui: &mut Ui<'_>, copied: bool, problem: Option<&str>) {
///     let copying = if copied { TaskStatus::Done } else { TaskStatus::Running };
///     ui.add(TaskRow::new("Copying files", copying).detail("12s"));
///
///     let mut checking = TaskRow::new("Checking the copy", TaskStatus::Waiting);
///     if let Some(problem) = problem {
///         checking = TaskRow::new("Copy not checked", TaskStatus::Failed).message(problem);
///     }
///     ui.add(checking);
/// }
/// ```
#[derive(Debug, Clone)]
#[must_use = "add it with `ui.add(...)`"]
pub struct TaskRow {
    label: String,
    status: TaskStatus,
    detail: String,
    align: Align,
    message: Option<String>,
}

impl TaskRow {
    pub fn new(label: impl Into<String>, status: TaskStatus) -> Self {
        Self {
            label: label.into(),
            status,
            detail: String::new(),
            align: Align::Start,
            message: None,
        }
    }

    /// Shows a few words at the end of the row, such as how long the task took.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }

    /// Aligns the row and its message within the width. The middle suits a task that is shown on its
    /// own.
    ///
    /// ```
    /// use pgui::prelude::*;
    ///
    /// fn install(ui: &mut Ui<'_>) {
    ///     ui.add(TaskRow::new("Installing", TaskStatus::Running).align(Align::Center));
    /// }
    /// ```
    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    /// Says more about how the task ended. The text unfolds under the label.
    pub fn message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }

    /// How far the message has unfolded, from 0 to 1.
    fn unfold(&self, ui: &mut Ui<'_>) -> f32 {
        let id = ui.next_auto_id().with("message");

        if self.message.is_none() {
            ui.ctx_mut().forget_animation(id);
            return 0.0;
        }

        ui.ctx_mut().animate_in(id, true)
    }
}

impl Widget for TaskRow {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        let width = ui.available_width();

        // Under a row that starts at the edge, the message starts where the label does.
        let message_inset = if self.align == Align::Start {
            MARK + LABEL_GAP
        } else {
            0.0
        };

        let message_width = (width - message_inset).max(0.0);

        let unfolded = self.unfold(ui);
        let message = self.message.unwrap_or_default();
        let message_room = if message.is_empty() {
            0.0
        } else {
            let text = ui.ctx().wrapped_text_size(
                MESSAGE_STYLE,
                &message,
                message_width,
                MESSAGE_MAX_LINES,
            );

            (text.y - MESSAGE_RISE + MESSAGE_BOTTOM_GAP) * unfolded
        };

        let response = ui.allocate(Vec2::new(width, HEIGHT + message_room), Sense::DISPLAY);
        let row = response.rect.with_size(width, HEIGHT);

        let label_color = self.status.label_color(ui);
        let message_color = self.status.message_color(ui);
        let seconds = ui.ctx().seconds();

        let mut painter = ui.painter();
        paint_row(
            &mut painter,
            row,
            self.status,
            seconds,
            &self.label,
            label_color,
            &self.detail,
            self.align,
        );

        if message_room > 0.0 {
            let start = Vec2::new(row.x + message_inset, row.bottom() - MESSAGE_RISE);

            painter.clipped(response.rect, |painter| {
                painter.faded(unfolded, |painter| {
                    painter.text_wrapped_aligned(
                        start,
                        message_width,
                        self.align,
                        MESSAGE_STYLE,
                        &message,
                        message_color,
                        MESSAGE_MAX_LINES,
                    );
                });
            });
        }

        if self.status == TaskStatus::Running {
            ui.ctx().request_repaint();
        }

        response
    }
}

fn paint_row(
    painter: &mut Painter<'_>,
    row: Rect,
    status: TaskStatus,
    seconds: f32,
    label: &str,
    label_color: Color,
    detail: &str,
    align: Align,
) {
    const DETAIL_STYLE: TextStyle = TextStyle::Caption;

    let is_running = status == TaskStatus::Running;
    let label_style = if is_running {
        TextStyle::SecondaryStrong
    } else {
        TextStyle::Secondary
    };

    let detail_color = if is_running {
        painter.accent()
    } else {
        painter.theme().text_faint
    };

    let mut rest = row;
    painter.text_in(
        rest,
        Align2::RIGHT_CENTER,
        DETAIL_STYLE,
        detail,
        detail_color,
    );

    if !detail.is_empty() {
        rest.split_right(painter.text_width(DETAIL_STYLE, detail) + LABEL_GAP);
    }

    let needed = MARK + LABEL_GAP + painter.text_width(label_style, label);
    let start = align.place(rest.x, rest.w, needed.min(rest.w));
    rest.split_left(start - rest.x);

    let mark = rest.split_left(MARK).centered(MARK, MARK);
    let mark = painter.snapped(mark);
    paint_mark(painter, mark, status, seconds);

    rest.split_left(LABEL_GAP);
    painter.text_in(rest, Align2::LEFT_CENTER, label_style, label, label_color);
}

/// Draws the mark of a task into the square `area`. `seconds` turns the one of a running task.
fn paint_mark(painter: &mut Painter<'_>, area: Rect, status: TaskStatus, seconds: f32) {
    const RING_RADIUS: f32 = 0.4;
    const RING_STROKE: f32 = 0.09;
    const WAITING_OPACITY: f32 = 0.7;
    const TRACK_OPACITY: f32 = 0.22;
    const ARC_TURNS: f32 = 0.28;
    const SECONDS_PER_TURN: f32 = 1.1;

    let color = status.mark_color(painter);
    let center = area.center();
    let radius = area.w * RING_RADIUS;
    let stroke = area.w * RING_STROKE;

    match status {
        TaskStatus::Waiting => {
            painter.ring(center, radius, stroke, color.faded_by(WAITING_OPACITY));
        }
        TaskStatus::Running => {
            let start = (seconds / SECONDS_PER_TURN).fract() * TAU;

            painter.ring(center, radius, stroke, color.faded_by(TRACK_OPACITY));
            painter.arc(
                center,
                radius,
                start,
                start + ARC_TURNS * TAU,
                stroke,
                color,
            );
        }
        TaskStatus::Done => paint_badge(painter, area, color, paint_check),
        TaskStatus::NeedsAttention | TaskStatus::Failed => {
            paint_badge(painter, area, color, paint_exclamation_mark);
        }
    }
}

/// Draws a filled circle with a symbol cut out of it.
fn paint_badge(
    painter: &mut Painter<'_>,
    area: Rect,
    fill: Color,
    paint_symbol: impl FnOnce(&mut Painter<'_>, Vec2, f32, Color),
) {
    const RADIUS: f32 = 0.45;

    let center = area.center();
    let radius = area.w * RADIUS;
    let ink = painter.theme().popup;

    painter.circle(center, radius, fill);
    paint_symbol(painter, center, radius, ink);
}

fn paint_check(painter: &mut Painter<'_>, center: Vec2, radius: f32, ink: Color) {
    const SIZE: f32 = 1.1;

    let size = radius * SIZE;
    let area = Rect::new(center.x - size * 0.5, center.y - size * 0.5, size, size);
    painter.check(area, ink);
}

fn paint_exclamation_mark(painter: &mut Painter<'_>, center: Vec2, radius: f32, ink: Color) {
    const STROKE: f32 = 0.26;
    const STEM_TOP: f32 = 0.46;
    const STEM_BOTTOM: f32 = 0.08;
    const DOT_CENTER: f32 = 0.48;
    const DOT_RADIUS: f32 = 0.55;

    let stroke = radius * STROKE;
    let at_height = |share: f32| Vec2::new(center.x, center.y + radius * share);

    painter.line(at_height(-STEM_TOP), at_height(STEM_BOTTOM), stroke, ink);
    painter.circle(at_height(DOT_CENTER), stroke * DOT_RADIUS, ink);
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;
    use crate::RawInput;
    use crate::ui::Context;

    const FRAME: Duration = Duration::from_millis(16);

    /// Shows a row for `frames` frames and returns its height in each.
    fn heights(ctx: &mut Context, start: Instant, frames: u32, row: &TaskRow) -> Vec<f32> {
        (0..frames)
            .map(|frame| {
                let input = RawInput {
                    time: start + FRAME * frame,
                    ..RawInput::default()
                };

                let mut height = 0.0;
                ctx.run(input, |ui| height = ui.add(row.clone()).rect.h);
                height
            })
            .collect()
    }

    #[test]
    fn a_message_unfolds_under_its_row() {
        let mut ctx = Context::new();
        let row = TaskRow::new("Copying", TaskStatus::Failed).message("The disk is full.");

        let heights = heights(&mut ctx, Instant::now(), 120, &row);

        assert!(heights.is_sorted());
        assert!(heights[0] < heights[10] && heights[10] < heights[119]);
    }

    #[test]
    fn a_row_without_a_message_folds_up_at_once() {
        let mut ctx = Context::new();
        let start = Instant::now();
        let failed = TaskRow::new("Copying", TaskStatus::Failed).message("The disk is full.");
        let running = TaskRow::new("Copying", TaskStatus::Running);

        let unfolded = heights(&mut ctx, start, 60, &failed)[59];
        let retried = heights(&mut ctx, start + FRAME * 60, 1, &running);
        assert_eq!(retried, [HEIGHT]);

        let failed_again = heights(&mut ctx, start + FRAME * 61, 1, &failed);
        let halfway = HEIGHT.midpoint(unfolded);
        assert!(failed_again[0] < halfway, "it has to unfold again");
    }

    #[test]
    fn only_a_running_task_keeps_drawing() {
        for (status, is_animated) in [
            (TaskStatus::Waiting, false),
            (TaskStatus::Running, true),
            (TaskStatus::Done, false),
            (TaskStatus::Failed, false),
        ] {
            let mut ctx = Context::new();
            let start = Instant::now();
            let row = TaskRow::new("Copying", status);

            let _ = heights(&mut ctx, start, 10, &row);
            let input = RawInput {
                time: start + FRAME * 10,
                ..RawInput::default()
            };

            let output = ctx.run(input, |ui| {
                ui.add(row.clone());
            });

            assert_eq!(output.repaint_after.is_zero(), is_animated, "{status:?}");
        }
    }
}
