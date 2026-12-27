//! A frame on its way from the interface to a graphics API.

use crate::Color;
use crate::graphics::DrawList;
use crate::render::plan::Backdrop;
use crate::weather::{Particle, WeatherKind};

/// Everything the renderer needs to draw one frame.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Frame<'a> {
    /// The finished geometry.
    pub draw_list: &'a DrawList,

    /// The colour the frame is cleared to before drawing. Only transparent windows use its alpha.
    pub clear_color: Color,

    /// The look of the window background.
    pub backdrop: Backdrop,

    /// The weather between the window background and everything else.
    pub weather: Option<(WeatherKind, &'a [Particle])>,

    /// Whether only the weather is different from the frame before, so the rest is not uploaded
    /// again.
    pub only_weather_moved: bool,
}

impl Frame<'_> {
    /// The frame as a window shows it. Without particles there is no weather, and only what is
    /// behind a transparent window shines through.
    pub(super) fn for_window(self, is_transparent: bool) -> Self {
        let clear_color = if is_transparent {
            self.clear_color
        } else {
            self.clear_color.with_alpha(u8::MAX)
        };

        Self {
            clear_color,
            weather: self.weather.filter(|(_, particles)| !particles.is_empty()),
            ..self
        }
    }
}

/// What became of a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FrameStatus {
    /// The frame is on its way to the screen.
    Presented,

    /// The window had no room for the frame, for example because it is covered or being resized.
    /// Draw it again after a short wait.
    Skipped,
}

#[cfg(test)]
mod tests {
    use super::*;

    const HALF_CLEAR: Color = Color::rgba(10, 20, 30, 128);

    fn frame<'a>(list: &'a DrawList, particles: &'a [Particle]) -> Frame<'a> {
        Frame {
            draw_list: list,
            clear_color: HALF_CLEAR,
            backdrop: Backdrop::default(),
            weather: Some((WeatherKind::Snow, particles)),
            only_weather_moved: false,
        }
    }

    #[test]
    fn only_transparent_windows_let_something_through() {
        let list = DrawList::default();
        let frame = frame(&list, &[]);

        assert_eq!(frame.for_window(true).clear_color, HALF_CLEAR);
        assert_eq!(frame.for_window(false).clear_color.a, u8::MAX);
    }

    #[test]
    fn weather_without_particles_is_no_weather() {
        let list = DrawList::default();
        let flake = [bytemuck::Zeroable::zeroed()];

        assert!(frame(&list, &[]).for_window(false).weather.is_none());
        assert!(frame(&list, &flake).for_window(false).weather.is_some());
    }
}
