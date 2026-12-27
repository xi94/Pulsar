//! The input method of a window, for languages whose letters are put together from several keys.

use crate::Rect;
use crate::input::InputEvent;
use crate::ui::FrameOutput;

/// Follows where text is typed, and keeps out what an input method still sends for a text that is
/// over.
#[derive(Debug, Default)]
pub(super) struct InputMethod {
    /// Where text is typed, as far as the system was told.
    area: Option<Rect>,

    /// Whether what arrives still belongs to a text that is over.
    is_late: bool,
}

impl InputMethod {
    /// Follows what a frame asked for. `tell_system` gets the area in which text is typed whenever
    /// it changes, and `None` to turn the input method off.
    pub(super) fn follow(
        &mut self,
        output: &FrameOutput,
        mut tell_system: impl FnMut(Option<Rect>),
    ) {
        // Being turned off is the only thing that makes an input method let go of its text.
        if output.ends_composition && self.area.take().is_some() {
            tell_system(None);
        }

        if output.ends_composition || output.text_input.is_none() {
            self.is_late = true;
        }

        if self.area != output.text_input {
            self.area = output.text_input;
            tell_system(self.area);
        }
    }

    /// Whether `event` is for the text that is being typed now.
    pub(super) fn lets_through(&mut self, event: &InputEvent) -> bool {
        match event {
            InputEvent::CompositionStart => {
                self.is_late = false;
                true
            }
            InputEvent::Composition { .. } | InputEvent::Committed(_) => !self.is_late,
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIELD: Rect = Rect::new(10.0, 10.0, 2.0, 16.0);
    const BESIDE: Rect = Rect::new(18.0, 10.0, 2.0, 16.0);

    /// What the system is told after a frame with text at `text_input`.
    fn told(
        input_method: &mut InputMethod,
        text_input: Option<Rect>,
        ends_composition: bool,
    ) -> Vec<Option<Rect>> {
        let output = FrameOutput {
            text_input,
            ends_composition,
            ..FrameOutput::default()
        };

        let mut told = Vec::new();
        input_method.follow(&output, |area| told.push(area));
        told
    }

    #[test]
    fn the_system_only_hears_of_changes() {
        let mut input_method = InputMethod::default();

        assert_eq!(told(&mut input_method, None, false), []);
        assert_eq!(told(&mut input_method, Some(FIELD), false), [Some(FIELD)]);
        assert_eq!(told(&mut input_method, Some(FIELD), false), []);
        assert_eq!(told(&mut input_method, Some(BESIDE), false), [Some(BESIDE)]);
        assert_eq!(told(&mut input_method, None, false), [None]);
    }

    #[test]
    fn it_starts_over_after_a_field_kept_the_text() {
        let mut input_method = InputMethod::default();
        told(&mut input_method, Some(FIELD), false);

        assert_eq!(
            told(&mut input_method, Some(FIELD), true),
            [None, Some(FIELD)]
        );
    }

    #[test]
    fn text_that_comes_late_stays_out() {
        let late = InputEvent::Committed("한".into());

        for (text_input, ends_composition) in [(Some(FIELD), true), (None, false)] {
            let mut input_method = InputMethod::default();
            told(&mut input_method, Some(FIELD), false);
            assert!(input_method.lets_through(&InputEvent::CompositionStart));
            assert!(input_method.lets_through(&late));

            told(&mut input_method, text_input, ends_composition);
            assert!(!input_method.lets_through(&late));
            assert!(input_method.lets_through(&InputEvent::Character('a')));

            told(&mut input_method, Some(FIELD), false);
            assert!(input_method.lets_through(&InputEvent::CompositionStart));
            assert!(input_method.lets_through(&late));
        }
    }
}
