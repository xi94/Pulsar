//! Keeps a renderer that crashes Pulsar from doing so at every start.
//!
//! A bad graphics driver can end the program before there is a window to change the setting in. So
//! a renderer that the user picked is on trial at first, and a file says so. The file goes away once
//! the window has been drawn for a while. If it is still there at the next start, the renderer took
//! Pulsar down with it, and the system's own one is used instead.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use pgui::{Choice as _, GraphicsApi};

const TRIAL_FILE: &str = "renderer-trial";

/// The time a window has to be drawn for until its renderer is trusted.
const TRIAL_TIME: Duration = Duration::from_secs(3);

/// The renderer of this run, and whether it still has to prove itself.
#[derive(Debug)]
pub(crate) struct RendererTrial {
    renderer: GraphicsApi,

    /// The renderer that the user picked, if it did not get through its last trial.
    failed: Option<GraphicsApi>,

    /// The file that says a trial is going on. There is none without a trial.
    file: Option<PathBuf>,

    first_drawn_at: Option<Instant>,
}

impl RendererTrial {
    /// Decides on the renderer when the user picked `chosen`. The trial's file goes into `folder`.
    pub(crate) fn begin(folder: &Path, chosen: GraphicsApi) -> Self {
        let file = folder.join(TRIAL_FILE);
        let had_trial = fs::read_to_string(&file).is_ok_and(|tried| tried == chosen.id());
        let is_trusted = chosen == GraphicsApi::Native;

        let mut trial = Self {
            renderer: chosen,
            failed: None,
            file: Some(file),
            first_drawn_at: None,
        };

        if is_trusted {
            trial.pass();
        } else if had_trial {
            tracing::warn!(
                renderer = chosen.name(),
                "the renderer did not get through its last start"
            );

            trial.renderer = GraphicsApi::Native;
            trial.failed = Some(chosen);
            trial.pass();
        } else {
            trial.note_start();
        }

        trial
    }

    /// The renderer to use in this run.
    pub(crate) fn renderer(&self) -> GraphicsApi {
        self.renderer
    }

    /// The renderer that was given up on, the first time this is asked.
    pub(crate) fn take_failed(&mut self) -> Option<GraphicsApi> {
        self.failed.take()
    }

    /// Notes that the window is being drawn. Returns how long the trial still takes, if it goes on.
    pub(crate) fn drawn(&mut self, now: Instant) -> Option<Duration> {
        self.file.as_ref()?;

        let first = *self.first_drawn_at.get_or_insert(now);
        let left = TRIAL_TIME.saturating_sub(now.saturating_duration_since(first));
        if left.is_zero() {
            self.pass();
            return None;
        }

        Some(left)
    }

    /// Ends the trial. A program that ends in good order has not crashed either.
    pub(crate) fn pass(&mut self) {
        let Some(file) = self.file.take() else {
            return;
        };

        if file.exists()
            && let Err(error) = fs::remove_file(&file)
        {
            tracing::warn!(%error, "could not end the trial of the renderer");
        }
    }

    /// Pulsar runs without the file as well, only without this protection.
    fn note_start(&mut self) {
        let Some(file) = &self.file else {
            return;
        };

        if let Err(error) = fs::write(file, self.renderer.id()) {
            tracing::warn!(%error, "could not begin the trial of the renderer");
            self.file = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use GraphicsApi::{Native, OpenGl};

    #[test]
    fn a_renderer_that_crashed_is_not_started_again() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let begin = |chosen| RendererTrial::begin(folder.path(), chosen);

        // This run ends without another word.
        assert_eq!(begin(OpenGl).renderer(), OpenGl);

        let mut next = begin(OpenGl);
        assert_eq!(next.renderer(), Native);
        assert_eq!(next.take_failed(), Some(OpenGl));
        assert_eq!(next.take_failed(), None);

        // The user may well try it again.
        assert_eq!(begin(OpenGl).renderer(), OpenGl);
    }

    #[test]
    fn a_renderer_that_draws_for_a_while_is_trusted() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let mut trial = RendererTrial::begin(folder.path(), OpenGl);
        let start = Instant::now();

        assert_eq!(trial.drawn(start), Some(TRIAL_TIME));
        assert_eq!(trial.drawn(start + TRIAL_TIME), None);

        let next = RendererTrial::begin(folder.path(), OpenGl);
        assert_eq!(next.renderer(), OpenGl);
    }

    #[test]
    fn the_systems_own_renderer_needs_no_trial() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let mut trial = RendererTrial::begin(folder.path(), Native);

        assert_eq!(trial.drawn(Instant::now()), None);
        assert!(!folder.path().join(TRIAL_FILE).exists());
    }
}
