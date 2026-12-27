//! [`AppContext`]: what an application reaches the runtime through.

use std::collections::VecDeque;

use crate::graphics::texture::TexelRect;
use crate::graphics::{ImageData, Texture, TextureHost};
use crate::platform::tray::Tray;
use crate::platform::{SingleInstance, Waker, Window};
use crate::render::{GraphicsApi, Renderer};
use crate::{Flyout, Result};

/// The runtime services available to an application: textures, its windows, the tray icon, waking
/// and exiting.
#[derive(Debug)]
pub struct AppContext<'a> {
    pub(super) window: &'a Window,
    pub(super) renderer: &'a mut Renderer,
    pub(super) services: &'a mut Services,
}

/// What an application reaches the same way from all of its windows.
#[derive(Debug)]
pub(super) struct Services {
    pub(super) waker: Waker,
    pub(super) tray: Tray,

    /// Keeps other copies out, if the application wants to be the only one.
    pub(super) instance: Option<SingleInstance>,

    /// The application's requests since the last update.
    pub(super) requests: Requests,
}

/// Requests from the application to the runtime, which carries them out after the frame.
#[derive(Debug, Default)]
pub(super) struct Requests {
    pub(super) exit: bool,
    pub(super) window: Option<WindowRequest>,
    pub(super) flyouts: VecDeque<FlyoutRequest>,

    /// The flyouts that will be open once the requests have been carried out.
    pub(super) open_flyouts: Vec<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WindowRequest {
    Show,
    Minimize,
    Hide,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum FlyoutRequest {
    Open(Flyout),
    Close(&'static str),
}

impl Requests {
    fn open_flyout(&mut self, flyout: Flyout) {
        if !self.open_flyouts.contains(&flyout.name()) {
            self.open_flyouts.push(flyout.name());
        }

        self.flyouts.push_back(FlyoutRequest::Open(flyout));
    }

    pub(super) fn close_flyout(&mut self, name: &'static str) {
        if self.open_flyouts.contains(&name) {
            self.open_flyouts.retain(|open| *open != name);
            self.flyouts.push_back(FlyoutRequest::Close(name));
        }
    }
}

impl AppContext<'_> {
    /// Hands an image to the GPU. Small ones made in code are fine to load like this, but decoding
    /// files belongs on another thread, which [`ImageStore`](crate::ImageStore) takes care of.
    ///
    /// # Errors
    ///
    /// Fails if the GPU refuses the texture.
    pub fn load_image(&mut self, image: &ImageData) -> Result<Texture> {
        self.renderer.create_texture(image)
    }

    /// Shows `image` in place of what `texture` showed so far. Both have the same size.
    pub(crate) fn replace_image(&mut self, texture: Texture, image: &ImageData) {
        let all = TexelRect {
            x: 0,
            y: 0,
            width: image.width(),
            height: image.height(),
        };

        self.renderer.update_texture(texture.id, all, &image.pixels);
    }

    /// Frees a texture the application no longer draws.
    pub fn free_texture(&mut self, texture: Texture) {
        self.renderer.destroy_texture(texture.id);
    }

    /// The application's own window.
    pub fn window(&self) -> &Window {
        self.window
    }

    /// Shows the window, in front of the others and with the keyboard focus. It is drawn anew
    /// first, so what it showed before it was hidden is never seen again.
    pub fn show_window(&mut self) {
        self.services.requests.window = Some(WindowRequest::Show);
    }

    /// Minimizes the window to the taskbar or the dock.
    pub fn minimize_window(&mut self) {
        self.services.requests.window = Some(WindowRequest::Minimize);
    }

    /// Takes the window off the screen and out of the taskbar, while the application keeps running.
    /// Make sure that there is a way back to it, such as a [tray icon](AppContext::tray).
    pub fn hide_window(&mut self) {
        self.services.requests.window = Some(WindowRequest::Hide);
    }

    /// Opens a small window outside of the application's own, which
    /// [`App::flyout_ui`](crate::App::flyout_ui) fills. One with the same name is replaced.
    pub fn open_flyout(&mut self, flyout: Flyout) {
        self.services.requests.open_flyout(flyout);
    }

    /// Closes the flyout with this name, if it is open.
    pub fn close_flyout(&mut self, name: &'static str) {
        self.services.requests.close_flyout(name);
    }

    /// The icon in the notification area or the menu bar.
    pub fn tray(&mut self) -> &mut Tray {
        &mut self.services.tray
    }

    /// A handle other threads can use to wake the event loop and get
    /// [`App::on_wake`](crate::App::on_wake) called.
    pub fn waker(&self) -> Waker {
        self.services.waker.clone()
    }

    /// The graphics API that draws the window. It is not the
    /// [preferred one](crate::AppOptions::graphics_api) if that did not start.
    pub fn graphics_api(&self) -> GraphicsApi {
        self.renderer.api()
    }

    /// The graphics backend and adapter, for diagnostics.
    pub fn graphics_description(&self) -> String {
        self.renderer.description()
    }

    /// Lets another copy start, although this one still runs. Call it before starting a program
    /// that takes the place of this one, such as a new version.
    pub fn release_instance(&mut self) {
        self.services.instance = None;
    }

    /// Ends the application after this frame, without asking
    /// [`App::on_close_requested`](crate::App::on_close_requested).
    pub fn exit(&mut self) {
        self.services.requests.exit = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Vec2;

    #[test]
    fn a_flyout_counts_as_open_as_soon_as_it_is_asked_for() {
        let mut requests = Requests::default();
        let notice = Flyout::notice("notice", Vec2::new(100.0, 50.0));

        requests.open_flyout(notice);
        assert_eq!(requests.open_flyouts, ["notice"]);

        requests.close_flyout("notice");
        assert_eq!(requests.open_flyouts.len(), 0);
        assert_eq!(requests.flyouts.len(), 2);
    }

    #[test]
    fn closing_what_is_not_open_asks_for_nothing() {
        let mut requests = Requests::default();
        requests.close_flyout("menu");

        assert_eq!(requests.flyouts.len(), 0);
    }
}
