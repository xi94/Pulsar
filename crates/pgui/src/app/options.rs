//! Start-up options of an application.

use crate::Vec2;
use crate::platform::{ScreenPoint, SingleInstance};
use crate::render::GraphicsApi;
use crate::style::{Style, Theme, ThemeKind};

/// Settings an application starts with. Everything but the title has a sensible default. Set
/// fields with the builder methods.
#[derive(Debug)]
pub struct AppOptions {
    /// The window title shown in the taskbar, dock and window switcher.
    pub title: String,

    /// The initial size of the window's contents, in logical pixels.
    pub size: Vec2,

    /// The smallest size the window can be resized to.
    pub min_size: Vec2,

    /// Whether the window has a [`TitleBar`](crate::containers::TitleBar) above what the
    /// application shows.
    pub has_title_bar: bool,

    /// The position at which the window opens. Without one it opens in the middle of the main
    /// display.
    pub position: Option<ScreenPoint>,

    /// Whether the user can change the size of the window. One that keeps its size cannot be
    /// maximized either.
    pub is_resizable: bool,

    /// A PNG used as the window and taskbar icon. Ignored on macOS, where the bundle supplies it.
    pub icon_png: Option<&'static [u8]>,

    /// The colours the application starts with.
    pub theme: Theme,

    /// The starting style: accent, roundness, glass, motion, backdrop, spacing and text sizes.
    pub style: Style,

    /// The graphics API to try first. The others are tried if it fails.
    pub graphics_api: GraphicsApi,

    /// The proof that no other copy runs. The window comes to the front when one is started.
    pub instance: Option<SingleInstance>,

    /// Whether to keep out code that other programs try to run inside this one.
    pub blocks_injection: bool,
}

impl AppOptions {
    /// The defaults, for an application called `title`.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            size: Vec2::new(1180.0, 760.0),
            min_size: Vec2::new(720.0, 480.0),
            has_title_bar: true,
            position: None,
            is_resizable: true,
            icon_png: None,
            theme: ThemeKind::default().into(),
            style: Style::default(),
            graphics_api: GraphicsApi::default(),
            instance: None,
            blocks_injection: false,
        }
    }

    /// Sets how large the window is at first, which is also as small as it gets if that is less than
    /// the smallest size so far.
    #[must_use]
    pub fn with_size(mut self, width: f32, height: f32) -> Self {
        self.size = Vec2::new(width, height);
        self.min_size = Vec2::new(self.min_size.x.min(width), self.min_size.y.min(height));
        self
    }

    /// Sets the smallest size the window can be resized to.
    #[must_use]
    pub fn with_min_size(mut self, width: f32, height: f32) -> Self {
        self.min_size = Vec2::new(width, height);
        self
    }

    /// Leaves out the title bar, for an application that shows its own. The window then needs
    /// [buttons](crate::widgets::WindowControls) and an [area](crate::Ui::window_drag_area) to move
    /// it by.
    #[must_use]
    pub fn without_title_bar(mut self) -> Self {
        self.has_title_bar = false;
        self
    }

    /// Opens the window where [`Window::position`](crate::Window::position) said it was the last
    /// time. It opens in the middle of the main display if that is `None`, or if the place is out
    /// of reach because a display is gone.
    ///
    /// ```
    /// use pgui::{AppOptions, ScreenPoint};
    ///
    /// let saved = Some((240, 120));
    /// let options = AppOptions::new("Notes")
    ///     .with_position(saved.map(|(x, y)| ScreenPoint { x, y }));
    /// ```
    #[must_use]
    pub fn with_position(mut self, position: Option<ScreenPoint>) -> Self {
        self.position = position;
        self
    }

    /// Keeps the window at this size, for assistants and other small programs.
    #[must_use]
    pub fn with_fixed_size(mut self, width: f32, height: f32) -> Self {
        self.is_resizable = false;
        self.with_size(width, height).with_min_size(width, height)
    }

    /// Sets the window and taskbar icon from a PNG.
    #[must_use]
    pub fn with_icon(mut self, png: &'static [u8]) -> Self {
        self.icon_png = Some(png);
        self
    }

    /// Sets the colours the application starts with.
    #[must_use]
    pub fn with_theme(mut self, theme: impl Into<Theme>) -> Self {
        self.theme = theme.into();
        self
    }

    /// Sets the starting style.
    #[must_use]
    pub fn with_style(mut self, style: Style) -> Self {
        self.style = style;
        self
    }

    /// Sets the graphics API to try first. The others are tried if it fails.
    #[must_use]
    pub fn with_graphics_api(mut self, api: GraphicsApi) -> Self {
        self.graphics_api = api;
        self
    }

    /// Lets the application run only once at a time. See [`SingleInstance`].
    #[must_use]
    pub fn with_instance(mut self, instance: SingleInstance) -> Self {
        self.instance = Some(instance);
        self
    }

    /// Keeps out code that other programs try to run inside this one, where the system can do that.
    ///
    /// On Windows it stops the global hooks that some overlays and programs that listen to the
    /// keyboard rely on. It also stops input methods of the old kind, which are built on IMM32.
    /// Those that use the Text Services Framework go on working.
    #[must_use]
    pub fn with_injection_blocked(mut self, is_blocked: bool) -> Self {
        self.blocks_injection = is_blocked;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_window_opens_as_small_as_it_was_asked_for() {
        let options = AppOptions::new("Clock").with_size(300.0, 200.0);
        assert_eq!(options.min_size, Vec2::new(300.0, 200.0));
    }
}
