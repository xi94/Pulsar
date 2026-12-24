//! Which frame of a moving picture is due.

use std::time::{Duration, Instant};

use crate::MovingImage;

/// The place in a moving picture that is playing.
///
/// It only goes on once somebody has drawn the frame it is at, so a picture that nobody looks at
/// costs nothing. How often it is drawn and advanced in between does not matter.
#[derive(Debug)]
pub(super) struct Playhead {
    frame: usize,
    shown_at: Instant,

    /// Whether the frame was drawn since it is the current one.
    was_drawn: bool,
    state: Playback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Playback {
    Playing,

    /// Nothing is drawing it. It goes on once something does.
    Waiting,

    /// Animations are switched off.
    Still,
}

impl Playhead {
    /// Starts at the first frame, for a picture that somebody has asked for.
    pub(super) fn new(now: Instant) -> Self {
        Self {
            frame: 0,
            shown_at: now,
            was_drawn: true,
            state: Playback::Playing,
        }
    }

    pub(super) fn frame(&self) -> usize {
        self.frame
    }

    /// Notes that the frame is being drawn. Returns whether it has to be advanced for the picture
    /// to move again.
    pub(super) fn draw(&mut self) -> bool {
        let is_first = !std::mem::replace(&mut self.was_drawn, true);
        is_first && self.state == Playback::Waiting
    }

    /// Goes on to the frame that is due at `now`. Returns how long that one stays, or nothing if
    /// the picture stands still.
    pub(super) fn advance(
        &mut self,
        image: &MovingImage,
        now: Instant,
        is_animated: bool,
    ) -> Option<Duration> {
        if !is_animated {
            self.state = Playback::Still;
            self.go_to(0);
            return None;
        }

        let due = self.shown_at + self.frame_time(image);
        if now < due && self.state == Playback::Playing {
            return Some(due - now);
        }

        if !self.was_drawn {
            self.state = Playback::Waiting;
            return None;
        }

        self.state = Playback::Playing;
        if now >= due {
            self.go_to((self.frame + 1) % image.frames().len());

            // One that fell behind goes on from here instead of rushing to catch up.
            let is_behind = now >= due + self.frame_time(image);
            self.shown_at = if is_behind { now } else { due };
        }

        let next = self.shown_at + self.frame_time(image);
        Some(next.saturating_duration_since(now))
    }

    fn go_to(&mut self, frame: usize) {
        if self.frame != frame {
            self.frame = frame;
            self.was_drawn = false;
        }
    }

    fn frame_time(&self, image: &MovingImage) -> Duration {
        image.frames()[self.frame].shown_for
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ImageData;
    use crate::graphics::MovingFrame;

    const FRAME_TIME: Duration = Duration::from_millis(30);
    const FRAME_COUNT: usize = 4;

    fn picture() -> MovingImage {
        let frame = MovingFrame {
            image: ImageData::new(1, 1, vec![u8::MAX; 4]),
            shown_for: FRAME_TIME,
        };

        MovingImage::from_frames(vec![frame; FRAME_COUNT])
    }

    #[test]
    fn a_picture_that_is_drawn_goes_round() {
        let image = picture();
        let start = Instant::now();
        let mut playhead = Playhead::new(start);

        let frames: Vec<usize> = (0..6)
            .map(|step| {
                playhead.advance(&image, start + FRAME_TIME * step, true);
                playhead.draw();
                playhead.frame()
            })
            .collect();

        assert_eq!(frames, [0, 1, 2, 3, 0, 1]);
    }

    #[test]
    fn updates_without_a_drawing_between_them_do_not_hold_it_up() {
        let image = picture();
        let start = Instant::now();
        let mut playhead = Playhead::new(start);

        for millisecond in 0..FRAME_TIME.as_millis() as u64 {
            let now = start + Duration::from_millis(millisecond);
            let wait = playhead.advance(&image, now, true);

            assert_eq!(wait, Some(start + FRAME_TIME - now));
        }

        playhead.advance(&image, start + FRAME_TIME, true);
        assert_eq!(playhead.frame(), 1);
    }

    #[test]
    fn a_picture_that_nobody_draws_waits_for_the_next_one_who_does() {
        let image = picture();
        let start = Instant::now();
        let mut playhead = Playhead::new(start);

        assert!(playhead.advance(&image, start + FRAME_TIME, true).is_some());
        assert_eq!(playhead.advance(&image, start + FRAME_TIME * 2, true), None);
        assert_eq!(playhead.frame(), 1);

        assert!(playhead.draw());
        assert!(!playhead.draw());

        let later = start + FRAME_TIME * 100;
        assert_eq!(playhead.advance(&image, later, true), Some(FRAME_TIME));
        assert_eq!(playhead.frame(), 2);
    }

    #[test]
    fn without_animations_it_stays_at_the_first_frame() {
        let image = picture();
        let start = Instant::now();
        let mut playhead = Playhead::new(start);

        playhead.advance(&image, start + FRAME_TIME, true);
        playhead.draw();

        assert_eq!(playhead.advance(&image, start + FRAME_TIME, false), None);
        assert_eq!(playhead.frame(), 0);
    }
}
