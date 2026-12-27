//! A window together with the interface in it.

use std::time::Instant;

use super::input_method::InputMethod;
use super::schedule::NextFrame;
use crate::Result;
use crate::graphics::ImageData;
use crate::input::InputEvent;
use crate::platform::Window;
use crate::render::{Backdrop, Frame, FrameSize, FrameStatus, Renderer, SurfaceId, SurfaceTarget};
use crate::ui::{Context, FrameOutput, RawInput, WindowState};
use crate::weather::{Particle, WeatherKind};

/// A window, the interface it shows, and when that is drawn next.
pub(super) struct View {
    pub(super) window: Window,
    pub(super) surface: SurfaceId,
    pub(super) ctx: Context,

    /// The user's input since the last frame.
    pending: Vec<InputEvent>,

    input_method: InputMethod,

    pub(super) next_frame: NextFrame,

    /// When the window last had its turn to draw.
    pub(super) last_turn: Instant,
}

impl View {
    pub(super) fn new(window: Window, surface: SurfaceId, ctx: Context) -> Self {
        Self {
            window,
            surface,
            ctx,
            pending: Vec::new(),
            input_method: InputMethod::default(),
            next_frame: NextFrame::Now,
            last_turn: Instant::now(),
        }
    }

    pub(super) fn schedule_frame(&mut self) {
        self.next_frame = NextFrame::Now;
    }

    /// Whether the interface has something new to show, rather than only what moves behind it.
    pub(super) fn is_interface_due(&self) -> bool {
        !self.pending.is_empty() || self.next_frame.is_due()
    }

    /// Has the system ask for the frame that is due, which arrives as an event.
    pub(super) fn take_turn(&mut self) {
        self.last_turn = Instant::now();
        self.window.request_redraw();
    }

    /// Keeps `event` for the next frame.
    pub(super) fn add_input(&mut self, event: InputEvent) {
        if self.input_method.lets_through(&event) {
            self.pending.push(event);
        }
    }

    /// Tells the system where text is typed after a frame, so that input methods work there.
    pub(super) fn follow_text_input(&mut self, output: &FrameOutput) {
        let window = &self.window;
        self.input_method
            .follow(output, |area| window.set_text_input(area));
    }

    /// Takes the input for the next frame.
    pub(super) fn take_input(&mut self, now: Instant) -> RawInput {
        let window = &self.window;

        RawInput {
            events: std::mem::take(&mut self.pending),
            screen_size: window.size(),
            pixel_scale: window.scale_factor(),
            time: now,
            is_caps_lock_on: crate::platform::keyboard::is_caps_lock_on(),
            window: WindowState {
                maximized: window.is_maximized(),
                focused: window.is_focused(),
                native_buttons: Window::has_native_window_buttons(),
                native_buttons_width: Window::native_controls_width(),
            },
        }
    }

    /// Hands new letters to the GPU, and gives a full atlas more room.
    pub(super) fn sync_fonts(&self, renderer: &mut Renderer) {
        if let Some(fonts) = self.ctx.fonts()
            && let Err(error) = fonts.sync(renderer)
        {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                "could not update the glyph atlas"
            );
        }
    }

    pub(super) fn follow_size(&mut self, renderer: &mut Renderer) {
        renderer.resize(self.surface, frame_size(&self.window));
        self.schedule_frame();
    }

    /// Draws the last frame that the interface ran, with `weather` behind it. Returns whether it is
    /// on its way to the screen.
    pub(super) fn present(
        &mut self,
        renderer: &mut Renderer,
        weather: Option<(WeatherKind, &[Particle])>,
        only_weather_moved: bool,
    ) -> bool {
        self.window.pre_present_notify();

        let backdrop = self.ctx.style().backdrop;
        let frame = Frame {
            draw_list: self.ctx.draw_list(),
            clear_color: self.ctx.clear_color(),
            backdrop: Backdrop {
                style: backdrop.pattern,
                intensity: backdrop.intensity,
                size: backdrop.size,
                light: backdrop.light,
                grain: backdrop.grain,
            },
            weather,
            only_weather_moved,
        };

        let is_presented = match renderer.render(self.surface, &frame) {
            Ok(FrameStatus::Presented) => true,
            Ok(FrameStatus::Skipped) => {
                let retry = NextFrame::At(Instant::now() + crate::animation::RESUME_FRAME);
                self.next_frame = self.next_frame.min_with(retry);
                false
            }
            Err(error) => {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    "could not draw a frame"
                );

                self.ctx.request_repaint();
                false
            }
        };

        // A frame requested while presenting must still be drawn.
        if self.ctx.animator().is_frame_requested() {
            self.schedule_frame();
        }

        is_presented
    }
}

/// The description of `window` that the renderer draws into.
pub(super) fn surface_target(window: &Window, is_transparent: bool) -> SurfaceTarget {
    SurfaceTarget {
        window: window.handle(),
        size: frame_size(window),
        is_transparent,
    }
}

fn frame_size(window: &Window) -> FrameSize {
    let (physical_width, physical_height) = window.physical_size();
    let logical = window.size();

    FrameSize {
        physical_width,
        physical_height,
        logical_width: logical.x,
        logical_height: logical.y,
    }
}

/// Decodes a PNG into an icon for a window.
pub(super) fn decode_icon(png: &[u8]) -> Result<crate::platform::WindowIcon> {
    let image = ImageData::decode(png)?;

    Ok(crate::platform::WindowIcon {
        width: image.width,
        height: image.height,
        rgba: image.pixels,
    })
}
