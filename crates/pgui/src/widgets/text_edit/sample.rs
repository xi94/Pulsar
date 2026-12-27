//! A field that types by itself, to show how the text cursor looks and moves.

use std::time::{Duration, Instant};

use super::{END_OF_TEXT_CELL, EditState, PADDING, TextEdit};
use crate::Vec2;
use crate::style::TextStyle;
use crate::ui::visuals::FieldLook;
use crate::ui::{Id, Response, Sense, Ui, Widget};

/// The current step of the sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Typing,
    Resting,
    Selected,
    Cleared,
}

impl Step {
    /// The duration of the step.
    fn duration(self) -> Duration {
        Duration::from_millis(match self {
            Self::Typing => 80,
            Self::Resting => 2200,
            Self::Selected => 600,
            Self::Cleared => 400,
        })
    }
}

#[derive(Debug)]
struct SampleState {
    edit: EditState,
    step: Step,
    since: Instant,
}

/// Text that is typed, selected and deleted over and over, for a settings page about the cursor.
///
/// It takes no input of its own and follows [`Style::caret`](crate::Style::caret).
///
/// ```
/// use pgui::prelude::*;
///
/// fn cursor_preview(ui: &mut Ui<'_>) {
///     ui.add(CaretSample::new("The quick brown fox", Vec2::new(220.0, 34.0)));
/// }
/// ```
#[derive(Debug, Clone, Copy)]
#[must_use = "add it with `ui.add(...)`"]
pub struct CaretSample<'a> {
    text: &'a str,
    size: Vec2,
}

impl<'a> CaretSample<'a> {
    /// A field of `size` in which `text` is typed.
    pub fn new(text: &'a str, size: Vec2) -> Self {
        Self { text, size }
    }

    /// The width that shows the whole text with the cursor behind it.
    pub fn natural_width(&self, ui: &Ui<'_>) -> f32 {
        let width_of = |text| ui.ctx().text_width(TextStyle::Body, text);
        (width_of(self.text) + width_of(END_OF_TEXT_CELL) + PADDING * 2.0).ceil()
    }

    fn start(self, now: Instant) -> SampleState {
        let mut edit = EditState::default();
        edit.editor.set_value(self.text);

        SampleState {
            edit,
            step: Step::Resting,
            since: now,
        }
    }

    /// Does what comes after the current step.
    fn advance(self, state: &mut SampleState, now: Instant) {
        state.step = match state.step {
            Step::Typing => {
                let typed = state.edit.editor.value().len();
                if let Some(next) = self.text.get(typed..).and_then(|rest| rest.chars().next()) {
                    state.edit.type_char(next);
                }

                if state.edit.editor.value().len() >= self.text.len() {
                    Step::Resting
                } else {
                    Step::Typing
                }
            }
            Step::Resting => {
                state.edit.editor.select_all();
                Step::Selected
            }
            Step::Selected => {
                state.edit.editor.set_value("");
                Step::Cleared
            }
            Step::Cleared => Step::Typing,
        };

        state.since = now;
        state.edit.blink_start = now;
    }
}

impl Widget for CaretSample<'_> {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        let id = ui.widget_id("caret_sample", Id::ROOT);
        let response = ui.allocate_with_id(id, self.size, Sense::DISPLAY);
        let now = ui.input().time;

        let mut state = ui
            .ctx_mut()
            .memory_mut()
            .take::<SampleState>(id)
            .unwrap_or_else(|| self.start(now));

        let waited = now.saturating_duration_since(state.since);
        if waited >= state.step.duration() {
            self.advance(&mut state, now);
        }

        let left = (state.since + state.step.duration()).saturating_duration_since(now);
        ui.ctx().request_repaint_after(left);

        let mut text = String::new();
        let field = TextEdit::new(&mut text).look(FieldLook::Quiet);
        let areas = field.areas(ui, response.rect);
        let focused = Response {
            has_focus: true,
            hovered: false,
            ..response
        };

        field.paint(ui, &mut state.edit, &focused, &areas);

        ui.ctx_mut().memory_mut().insert(id, state);
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{Context, RawInput};

    #[test]
    fn a_caret_does_not_fly_over_to_a_sample() {
        let mut ctx = Context::new();
        let mut text = String::new();
        let mut field = None;

        ctx.run(RawInput::default(), |ui| {
            field = Some(TextEdit::new(&mut text).show(ui).response.id);
        });

        ctx.request_focus(field.expect("the field was shown"));
        ctx.run(RawInput::default(), |ui| {
            TextEdit::new(&mut text).show(ui);
        });

        let mut sample = None;
        ctx.run(RawInput::default(), |ui| {
            ui.add_space(200.0);
            sample = Some(
                ui.add(CaretSample::new("Sample", Vec2::new(200.0, 30.0)))
                    .id,
            );
        });

        let caret = sample
            .and_then(|id| ctx.memory_mut().take::<SampleState>(id))
            .and_then(|state| state.edit.caret)
            .expect("the sample always has a caret");

        assert_eq!(caret.head, caret.target);
    }
}
