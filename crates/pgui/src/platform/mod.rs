//! The operating system: windows, events, the clipboard and the installed fonts.
//!
//! Everything native stays in here. Events reach the rest of the library in logical pixels, with
//! modifiers mapped to their meaning on the platform.
//!
//! Windows are drawn edge to edge. On Windows and Linux they have no system frame, so
//! [`WindowChrome`] brings back dragging, double-click to maximize and resizing from the edges. On
//! macOS the native traffic lights stay, over a transparent title bar.

use std::time::Duration;

pub(crate) mod chrome;
pub(crate) mod clipboard;
pub(crate) mod drag_frames;
pub(crate) mod event_loop;
pub(crate) mod floating;
pub(crate) mod fonts;
pub(crate) mod injection;
pub(crate) mod input;
pub(crate) mod instance;
pub(crate) mod keyboard;
pub(crate) mod occlusion;
pub(crate) mod screen;
pub(crate) mod shadow;
pub(crate) mod taskbar;
pub mod tray;
#[cfg(windows)]
mod win32;
pub(crate) mod window;

pub(crate) use chrome::WindowChrome;
pub(crate) use clipboard::SystemClipboard;
pub use event_loop::Waker;
pub(crate) use event_loop::{EventLoopContext, Platform, PlatformHandler, Wake, WindowEvent};
pub(crate) use fonts::{system_font_folder, system_fonts};
pub use instance::{AppIdentity, Claim, RunningCopy, SingleInstance};
pub(crate) use instance::{Signal, Signals};
pub(crate) use screen::{Placement, Screen};
pub use screen::{ScreenPoint, ScreenRect};
pub use window::Window;
pub(crate) use window::WindowId;
pub(crate) use window::{NativeHandle, WindowIcon, WindowKind, WindowOptions};

/// The longest time between two clicks of a double-click. This is the default on every supported
/// system.
pub(crate) const DOUBLE_CLICK_TIME: Duration = Duration::from_millis(500);
