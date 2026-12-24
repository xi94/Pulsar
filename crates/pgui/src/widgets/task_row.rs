//! One task of several that run after each other.

use std::f32::consts::TAU;

use crate::animation::STANDARD_SECONDS;
use crate::style::TextStyle;
use crate::ui::{Align, Align2, Painter, Response, Sense, Ui, Widget};
use crate::{Color, Rect, Vec2};

const HEIGHT: f32 = 34.0;
const MARK: f32 = 16.0;
const LABEL_GAP: f32 = 12.0;

/// The status of a task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TaskStatus {
    /// It has not started yet.
    #[default]
    Waiting,

    /// It is going on right now.
    Running,

    /// It worked.
    Done,

    /// It stopped, and the user has to take it from there.
    NeedsAttention,

    /// It did not work.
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

    fn label_color(self, painter: &Painter<'_>) -> Color {
        match self {
            Self::Waiting => painter.theme().text_faint,
            Self::Running | Self::Done | Self::NeedsAttention | Self::Failed => {
                painter.theme().text
            }
        }
    }
}

/// A task with a mark for how far it is, across the available width.
///
/// Put several under each other for work that goes on in steps. The mark of the running one turns,
/// and a check mark draws itself once it is done.
///
/// ```
/// use pgui::prelude::*;
///
/// fn backup(ui: &mut Ui<'_>) {
///     ui.add(TaskRow::new("Files copied", TaskStatus::Done).detail("12s"));
///     ui.add(TaskRow::new("Checking the copy", TaskStatus::Running));
///     ui.add(TaskRow::new("Cleaning up", TaskStatus::Waiting));
/// }
/// ```
#[derive(Debug, Clone)]
#[must_use = "add it with `ui.add(...)`"]
pub struct TaskRow {
    label: String,
    status: TaskStatus,
    detail: String,
    align: Align,
}

impl TaskRow {
    /// A task called `label`.
    pub fn new(label: impl Into<String>, status: TaskStatus) -> Self {
        Self {
            label: label.into(),
            status,
            detail: String::new(),
            align: Align::Start,
        }
    }

    /// Shows a few words at the end of the row, such as how long the task took.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }

    /// Aligns the row within the width. The middle suits a task that is shown on its own.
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

    fn paint(&self, painter: &mut Painter<'_>, row: Rect, motion: Motion) {
        const DETAIL_STYLE: TextStyle = TextStyle::Caption;

        let is_running = self.status == TaskStatus::Running;
        let label_style = if is_running {
            TextStyle::SecondaryStrong
        } else {
            TextStyle::Secondary
        };

        let label_color = self.status.label_color(painter);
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
            &self.detail,
            detail_color,
        );

        if !self.detail.is_empty() {
            rest.split_right(painter.text_width(DETAIL_STYLE, &self.detail) + LABEL_GAP);
        }

        let needed = MARK + LABEL_GAP + painter.text_width(label_style, &self.label);
        let start = self.align.place(rest.x, rest.w, needed.min(rest.w));
        rest.split_left(start - rest.x);

        let mark = rest.split_left(MARK).centered(MARK, MARK);
        let mark = painter.snapped(mark);
        paint_mark(painter, mark, self.status, motion);

        rest.split_left(LABEL_GAP);
        painter.text_in(
            rest,
            Align2::LEFT_CENTER,
            label_style,
            &self.label,
            label_color,
        );
    }
}

impl Widget for TaskRow {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        let size = Vec2::new(ui.available_width(), HEIGHT);
        let response = ui.allocate(size, Sense::DISPLAY);

        let id = ui.next_auto_id().with("check");
        let is_done = self.status == TaskStatus::Done;
        let motion = Motion {
            seconds: ui.ctx().seconds(),
            check: ui.ctx_mut().animate_over(id, is_done, STANDARD_SECONDS),
        };

        self.paint(&mut ui.painter(), response.rect, motion);

        if self.status == TaskStatus::Running {
            ui.repaint_while_visible(response.rect);
        }

        response
    }
}

/// The state of a mark's moving parts.
#[derive(Debug, Clone, Copy)]
struct Motion {
    /// Turns the ring of a running task.
    seconds: f32,

    /// The drawn share of the check mark, from 0 to 1.
    check: f32,
}

/// Draws the mark of a task into the square `area`.
fn paint_mark(painter: &mut Painter<'_>, area: Rect, status: TaskStatus, motion: Motion) {
    const RING_RADIUS: f32 = 0.42;
    const STROKE: f32 = 0.125;
    const WAITING_OPACITY: f32 = 0.7;
    const CROSS_SIZE: f32 = 0.6;

    let color = status.mark_color(painter);
    let radius = area.w * RING_RADIUS;
    let stroke = area.w * STROKE;

    match status {
        TaskStatus::Waiting => {
            painter.ring(
                area.center(),
                radius,
                stroke,
                color.faded_by(WAITING_OPACITY),
            );
        }
        TaskStatus::Running => {
            paint_turning_ring(
                painter,
                area.center(),
                radius,
                stroke,
                color,
                motion.seconds,
            );
        }
        TaskStatus::Done => painter.check_drawn(area, motion.check, color),
        TaskStatus::NeedsAttention => paint_exclamation_mark(painter, area, stroke, color),
        TaskStatus::Failed => painter.cross(area.scale_from_center(CROSS_SIZE), stroke, color),
    }
}

/// Draws a faint ring with a brighter part that goes around it.
fn paint_turning_ring(
    painter: &mut Painter<'_>,
    center: Vec2,
    radius: f32,
    stroke: f32,
    color: Color,
    seconds: f32,
) {
    const TRACK_OPACITY: f32 = 0.18;
    const ARC_TURNS: f32 = 0.28;
    const SECONDS_PER_TURN: f32 = 0.9;

    let start = (seconds / SECONDS_PER_TURN).fract() * TAU;
    let end = start + ARC_TURNS * TAU;

    painter.ring(center, radius, stroke, color.faded_by(TRACK_OPACITY));
    painter.arc(center, radius, start, end, stroke, color);

    for angle in [start, end] {
        let tip = center + Vec2::new(angle.cos(), angle.sin()) * radius;
        painter.circle(tip, stroke * 0.5, color);
    }
}

fn paint_exclamation_mark(painter: &mut Painter<'_>, area: Rect, stroke: f32, color: Color) {
    const STEM_TOP: f32 = 0.36;
    const STEM_BOTTOM: f32 = 0.08;
    const DOT_CENTER: f32 = 0.33;
    const DOT_RADIUS: f32 = 0.6;

    let center = area.center();
    let at_height = |share: f32| Vec2::new(center.x, center.y + area.h * share);

    painter.line(at_height(-STEM_TOP), at_height(STEM_BOTTOM), stroke, color);
    painter.circle(at_height(DOT_CENTER), stroke * DOT_RADIUS, color);
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;
    use crate::RawInput;
    use crate::ui::Context;

    const FRAME: Duration = Duration::from_millis(16);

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

            let mut show = |frame: u32| {
                let input = RawInput {
                    time: start + FRAME * frame,
                    ..RawInput::default()
                };

                ctx.run(input, |ui| {
                    ui.add(TaskRow::new("Copying", status));
                })
            };

            for frame in 0..10 {
                show(frame);
            }

            let output = show(10);
            assert_eq!(output.repaint_after.is_zero(), is_animated, "{status:?}");
        }
    }
}
