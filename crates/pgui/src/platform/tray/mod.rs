//! The application's icon in the notification area on Windows, or in the menu bar on macOS.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "macos")]
use macos as system;
#[cfg(windows)]
use windows as system;

#[cfg(any(windows, target_os = "macos"))]
use crate::Error;
use crate::platform::{ScreenRect, Waker};

/// The appearance of the icon.
///
/// ```
/// use pgui::tray::TrayIcon;
///
/// const LOGO: &[u8] = include_bytes!("../../../assets/icons/account.png");
///
/// let icon = TrayIcon::new(LOGO, "Notes").dimmed(true);
/// # let _ = icon;
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayIcon {
    png: &'static [u8],
    tooltip: String,
    is_dimmed: bool,
}

impl TrayIcon {
    /// An icon from a square PNG. macOS only uses its shape, in the colour of the menu bar.
    /// `tooltip` shows while the pointer rests on it.
    pub fn new(png: &'static [u8], tooltip: impl Into<String>) -> Self {
        Self {
            png,
            tooltip: tooltip.into(),
            is_dimmed: false,
        }
    }

    /// Shows the icon faded, for an application that is locked or paused.
    #[must_use]
    pub fn dimmed(mut self, is_dimmed: bool) -> Self {
        self.is_dimmed = is_dimmed;
        self
    }
}

/// One entry of the menu that macOS shows under the icon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayMenuItem {
    /// An item to choose, which comes back as [`TrayEvent::MenuItem`] with this number.
    #[expect(missing_docs, reason = "described with the item")]
    Action { id: u32, label: String },

    /// Text that cannot be chosen.
    Note(String),

    /// A line between groups of items.
    Separator,

    /// An item that opens another menu, with a PNG in front of it.
    #[expect(missing_docs, reason = "described with the item")]
    Submenu {
        label: String,
        icon_png: Option<&'static [u8]>,
        items: Vec<Self>,
    },
}

/// An event on the icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    /// The icon was clicked. People expect the application's window.
    Clicked,

    /// The icon was clicked with the other button. The application opens its menu there, which is
    /// what a [`Flyout`](crate::Flyout) is for. The area is where the icon is on the screen.
    MenuRequested(ScreenRect),

    /// An item of the [system's own menu](Tray::set_menu) was chosen.
    MenuItem(u32),
}

/// The icon in the notification area or the menu bar.
///
/// An application gets to it through [`AppContext::tray`](crate::AppContext::tray), and hears about
/// clicks in [`App::on_tray`](crate::App::on_tray). Nothing shows until it asks for an icon.
///
/// ```no_run
/// use pgui::prelude::*;
/// use pgui::tray::{TrayEvent, TrayIcon};
///
/// const LOGO: &[u8] = include_bytes!("../../../assets/icons/account.png");
///
/// struct Notes;
///
/// impl App for Notes {
///     fn update(&mut self, _ctx: &mut Context, app: &mut AppContext<'_>) {
///         app.tray().show(TrayIcon::new(LOGO, "Notes"));
///     }
///
///     fn ui(&mut self, ui: &mut Ui<'_>, _app: &mut AppContext<'_>) {
///         ui.label("Close me, I stay in the tray.");
///     }
///
///     fn on_tray(&mut self, event: TrayEvent, _ctx: &mut Context, app: &mut AppContext<'_>) {
///         if event == TrayEvent::Clicked {
///             app.show_window();
///         }
///     }
///
///     fn on_close_requested(&mut self, _ctx: &mut Context, app: &mut AppContext<'_>) -> bool {
///         app.hide_window();
///         !app.tray().is_visible()
///     }
/// }
/// ```
#[derive(Debug)]
pub struct Tray {
    waker: Waker,
    shown: Option<TrayIcon>,
    menu: Vec<TrayMenuItem>,

    #[cfg(any(windows, target_os = "macos"))]
    system: Option<system::SystemTray>,
}

impl Tray {
    /// Whether the system opens a menu of its own under the icon, filled by [`Tray::set_menu`].
    /// Elsewhere the application shows one when it gets [`TrayEvent::MenuRequested`].
    pub const HAS_SYSTEM_MENU: bool = cfg!(target_os = "macos");

    pub(crate) fn new(waker: Waker) -> Self {
        Self {
            waker,
            shown: None,
            menu: Vec::new(),

            #[cfg(any(windows, target_os = "macos"))]
            system: None,
        }
    }

    /// Shows the icon, or changes the one that is there. Asking for the same icon again costs
    /// nothing, so this can be called with every update.
    pub fn show(&mut self, icon: TrayIcon) {
        if self.shown.as_ref() == Some(&icon) {
            return;
        }

        #[cfg(any(windows, target_os = "macos"))]
        self.show_in_system(&icon);
        self.shown = Some(icon);
    }

    #[cfg(any(windows, target_os = "macos"))]
    fn show_in_system(&mut self, icon: &TrayIcon) {
        let shown = match &mut self.system {
            Some(system) => system.change(icon),
            None => system::SystemTray::show(icon, self.waker.clone()).map(|system| {
                system.set_menu(&self.menu);
                self.system = Some(system);
            }),
        };

        // The application can do without, and asks whether there is an icon before it hides.
        if let Err(error) = shown {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "the tray icon could not be shown"
            );
        }
    }

    /// Takes the icon away.
    pub fn hide(&mut self) {
        self.shown = None;

        #[cfg(any(windows, target_os = "macos"))]
        {
            self.system = None;
        }
    }

    /// Whether the icon is really there. The system may refuse it, or not have started its taskbar
    /// yet. An application that hides its window should ask first.
    pub fn is_visible(&self) -> bool {
        #[cfg(any(windows, target_os = "macos"))]
        return self
            .system
            .as_ref()
            .is_some_and(system::SystemTray::is_visible);

        #[cfg(not(any(windows, target_os = "macos")))]
        false
    }

    /// Fills the menu that the system opens under the icon, where it
    /// [has one](Tray::HAS_SYSTEM_MENU). Setting the same items again costs nothing.
    pub fn set_menu(&mut self, items: Vec<TrayMenuItem>) {
        if self.menu == items {
            return;
        }

        self.menu = items;

        #[cfg(any(windows, target_os = "macos"))]
        if let Some(system) = &self.system {
            system.set_menu(&self.menu);
        }
    }

    /// The oldest thing the user did that the application has not heard of yet.
    pub(crate) fn take_event(&self) -> Option<TrayEvent> {
        #[cfg(any(windows, target_os = "macos"))]
        return self.system.as_ref()?.take_event();

        #[cfg(not(any(windows, target_os = "macos")))]
        None
    }
}

/// Wraps what the system said when it did not take the icon.
#[cfg(any(windows, target_os = "macos"))]
fn refused(reason: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> Error {
    Error::TrayIcon(reason.into())
}
