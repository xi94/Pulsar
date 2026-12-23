//! How an application starts.

use crate::Vec2;
use crate::platform::{ScreenPoint, SingleInstance};
use crate::render::RendererSettings;
use crate::style::{Style, Theme, ThemeKind};
use crate::text::FontSources;

/// Settings an application starts with. Everything but the title has a sensible default. Set
/// fields with the builder methods.
#[derive(Debug)]
pub struct AppOptions {
    /// The window title shown in the taskbar, dock and window switcher.
    pub title: String,

    pub size: Vec2,

    /// The smallest size the window can be resized to.
    pub min_size: Vec2,

    /// Where the window opens. Without a place it opens in the middle of the main display.
    pub position: Option<ScreenPoint>,

    /// Whether the user can change the size of the window. One that keeps its size cannot be
    /// maximized either.
    pub is_resizable: bool,

    /// A PNG used as the window and taskbar icon. Ignored on macOS, where the bundle supplies it.
    pub icon_png: Option<&'static [u8]>,

    pub theme: Theme,

    /// The starting style: accent, roundness, glass, motion, backdrop, spacing and text sizes.
    pub style: Style,

    /// Fonts to use instead of the system interface font.
    pub fonts: Option<FontSources>,

    pub renderer: RendererSettings,

    /// The proof that no other copy runs. The window comes to the front when one is started.
    pub instance: Option<SingleInstance>,

    /// Whether to keep out code that other programs try to run inside this one.
    pub blocks_injection: bool,
}

impl AppOptions {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            size: Vec2::new(1180.0, 760.0),
            min_size: Vec2::new(720.0, 480.0),
            position: None,
            is_resizable: true,
            icon_png: None,
            theme: ThemeKind::default().into(),
            style: Style::default(),
            fonts: None,
            renderer: RendererSettings::default(),
            instance: None,
            blocks_injection: false,
        }
    }

    #[must_use]
    pub fn with_size(mut self, width: f32, height: f32) -> Self {
        self.size = Vec2::new(width, height);
        self
    }

    #[must_use]
    pub fn with_min_size(mut self, width: f32, height: f32) -> Self {
        self.min_size = Vec2::new(width, height);
        self
    }

    /// Opens the window where [`Window::position`](crate::Window::position) said it was the last
    /// time. It opens in the middle of the main display if that is `None`, or if the place is out of
    /// reach because a display is gone.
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

    #[must_use]
    pub fn with_icon(mut self, png: &'static [u8]) -> Self {
        self.icon_png = Some(png);
        self
    }

    #[must_use]
    pub fn with_theme(mut self, theme: impl Into<Theme>) -> Self {
        self.theme = theme.into();
        self
    }

    #[must_use]
    pub fn with_style(mut self, style: Style) -> Self {
        self.style = style;
        self
    }

    /// Uses these fonts instead of the system interface font.
    #[must_use]
    pub fn with_fonts(mut self, fonts: FontSources) -> Self {
        self.fonts = Some(fonts);
        self
    }

    #[must_use]
    pub fn with_renderer(mut self, renderer: RendererSettings) -> Self {
        self.renderer = renderer;
        self
    }

    /// Lets the application run only once at a time. See [`SingleInstance`].
    #[must_use]
    pub fn with_instance(mut self, instance: SingleInstance) -> Self {
        self.instance = Some(instance);
        self
    }

    /// Keeps out code that other programs try to run inside this one, where the system can do that.
    /// It stops overlays and some programs that listen to the keyboard, and also some input
    /// methods.
    #[must_use]
    pub fn with_injection_blocked(mut self, is_blocked: bool) -> Self {
        self.blocks_injection = is_blocked;
        self
    }
}
