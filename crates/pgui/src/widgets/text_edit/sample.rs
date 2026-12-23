//! A field that types by itself, to show how the text cursor looks and moves.

use std::time::{Duration, Instant};

use super::{EditState, TextEdit};
use crate::Vec2;
use crate::style::visuals::FieldLook;
use crate::ui::{Response, Sense, Ui, Widget};

/// Where the sample is in its round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Typing,
    Resting,
    Selected,
    Cleared,
}

impl Step {
    /// How long the step lasts.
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
    pub fn new(text: &'a str, size: Vec2) -> Self {
        Self { text, size }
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
        let editor = &mut state.edit.editor;

        state.step = match state.step {
            Step::Typing => {
                let typed = editor.value().len();
                if let Some(next) = self.text.get(typed..).and_then(|rest| rest.chars().next()) {
                    editor.type_char(next);
                }

                if editor.value().len() >= self.text.len() {
                    Step::Resting
                } else {
                    Step::Typing
                }
            }
            Step::Resting => {
                editor.select_all();
                Step::Selected
            }
            Step::Selected => {
                editor.set_value("");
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
        let id = ui.make_id("caret_sample");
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
