//! Application windows.

use std::cell::Cell;
use std::fmt;
use std::sync::Arc;

use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};
use winit::dpi::{LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event_loop::ActiveEventLoop;
use winit::window::{CursorIcon, Icon, WindowAttributes, WindowButtons, WindowLevel};

use crate::error::Result;
use crate::input::CursorKind;
use crate::platform::chrome::ResizeEdge;
use crate::platform::screen::{ScreenPoint, ScreenRect, opening_place};
use crate::platform::{drag_frames, floating, occlusion, shadow};
use crate::{Rect, Vec2};

/// Width of the macOS traffic-light buttons plus their margins, in logical pixels.
///
/// The application keeps this much of its title bar free on macOS. AppKit does not report the value
/// through the windowing layer, so it is the measured width of the standard buttons.
const MACOS_TRAFFIC_LIGHTS_WIDTH: f32 = 70.0;

/// Identifies a window in [`crate::platform::WindowEvent`]s.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct WindowId(winit::window::WindowId);

impl From<winit::window::WindowId> for WindowId {
    fn from(id: winit::window::WindowId) -> Self {
        Self(id)
    }
}

/// The purpose of a window, which decides how it can be resized.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum WindowKind {
    /// The application's main window: resizable, with minimize, maximize and close.
    #[default]
    Main,

    /// A fixed-size dialog with minimize and close only.
    Dialog,

    /// A small window in front of everything else, without a place in the taskbar. What is behind
    /// it shows where it draws nothing.
    Flyout {
        /// Whether it gets the keyboard focus when it opens or is clicked.
        takes_focus: bool,
    },
}

/// An RGBA image for the window and taskbar icon.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct WindowIcon {
    pub width: u32,
    pub height: u32,

    /// Row-major RGBA pixels, four bytes each.
    pub rgba: Vec<u8>,
}

impl fmt::Debug for WindowIcon {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("WindowIcon")
            .field("width", &self.width)
            .field("height", &self.height)
            .finish_non_exhaustive()
    }
}

/// The initial state of a window.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct WindowOptions {
    /// The title shown in the taskbar, dock and window switcher.
    pub title: String,

    /// The initial client-area size in logical pixels.
    pub size: Vec2,

    /// The smallest client-area size the user can resize to, in logical pixels.
    pub min_size: Vec2,

    pub kind: WindowKind,

    /// The name of the window's class on Windows, by which other programs can find it.
    pub class: Option<String>,

    /// The last position of the top left corner. Without it, or if it is out of reach, the window
    /// opens in the middle of the main display.
    pub position: Option<ScreenPoint>,

    /// The exact place and size on the desktop, for windows that belong to something there.
    pub area: Option<ScreenRect>,

    /// Whether the graphics API hands its pictures straight to the compositor, so the window needs
    /// none of its own. Only windows that let something shine through do.
    pub is_composited: bool,

    /// The window and taskbar icon. Ignored on macOS, where the application bundle supplies it.
    pub icon: Option<WindowIcon>,

    /// Whether the window appears immediately. Applications usually start hidden and call
    /// [`Window::show`] after drawing the first frame, so the window never flashes empty.
    pub visible: bool,
}

impl Default for WindowOptions {
    fn default() -> Self {
        Self {
            title: String::from("pgui"),
            size: Vec2::new(1100.0, 720.0),
            min_size: Vec2::new(640.0, 440.0),
            kind: WindowKind::Main,
            class: None,
            position: None,
            area: None,
            is_composited: false,
            icon: None,
            visible: false,
        }
    }
}

/// A window whose whole area, title bar included, is drawn by the application.
#[derive(Debug)]
pub struct Window {
    native: Arc<winit::window::Window>,
    kind: WindowKind,

    /// The cursor last set, so redundant calls do not reach the operating system every frame.
    cursor: Cell<CursorIcon>,

    /// Whether input methods can type into the window.
    takes_text: Cell<bool>,

    is_visible: Cell<bool>,

    /// Whether the system said that other windows hide this one. Windows never says so.
    is_reported_occluded: Cell<bool>,

    is_hidden_from_capture: Cell<bool>,

    /// What the system was last told about captures. It learns of a change once the window is on
    /// the screen.
    is_capture_blocked: Cell<bool>,
}

impl Window {
    /// The window itself, for system dialogs that open over it.
    pub(crate) fn native(&self) -> &winit::window::Window {
        &self.native
    }

    pub(crate) fn create(event_loop: &ActiveEventLoop, options: &WindowOptions) -> Result<Self> {
        let icon = options
            .icon
            .as_ref()
            .map(|icon| Icon::from_rgba(icon.rgba.clone(), icon.width, icon.height))
            .transpose()?;

        let buttons = match options.kind {
            WindowKind::Main => WindowButtons::all(),
            WindowKind::Dialog => WindowButtons::CLOSE | WindowButtons::MINIMIZE,
            WindowKind::Flyout { .. } => WindowButtons::empty(),
        };

        let mut attributes = winit::window::Window::default_attributes()
            .with_title(&options.title)
            .with_inner_size(LogicalSize::new(options.size.x, options.size.y))
            .with_min_inner_size(LogicalSize::new(options.min_size.x, options.min_size.y))
            .with_resizable(options.kind == WindowKind::Main)
            .with_enabled_buttons(buttons)
            .with_window_icon(icon)
            .with_visible(options.visible);

        if let Some(area) = options.area {
            let size = PhysicalSize::new(area.width() as u32, area.height() as u32);
            attributes = attributes
                .with_position(PhysicalPosition::new(area.left, area.top))
                .with_inner_size(size)
                .with_min_inner_size(size);
        } else if let Some(place) = opening_place(event_loop, options.position, options.size) {
            attributes = attributes.with_position(PhysicalPosition::new(place.x, place.y));
        }

        let native = if let WindowKind::Flyout { takes_focus } = options.kind {
            let attributes = attributes
                .with_active(takes_focus)
                .with_window_level(WindowLevel::AlwaysOnTop)
                .with_transparent(true);

            let native = event_loop.create_window(as_flyout(attributes, options.is_composited))?;

            floating::detach(&native, takes_focus);
            native
        } else {
            let native = event_loop.create_window(with_platform_frame(attributes, options))?;

            shadow::add(&native);
            drag_frames::keep_coming(&native);
            native
        };

        Ok(Self {
            native: Arc::new(native),
            kind: options.kind,
            cursor: Cell::new(CursorIcon::Default),
            takes_text: Cell::new(false),
            is_visible: Cell::new(options.visible),
            is_reported_occluded: Cell::new(false),
            is_hidden_from_capture: Cell::new(false),
            is_capture_blocked: Cell::new(false),
        })
    }

    pub(crate) fn native_id(&self) -> winit::window::WindowId {
        self.native.id()
    }

    /// The identifier events for this window carry.
    pub(crate) fn id(&self) -> WindowId {
        WindowId(self.native.id())
    }

    /// A handle the renderer can create a drawing surface from.
    pub(crate) fn handle(&self) -> NativeHandle {
        NativeHandle(Arc::clone(&self.native))
    }

    /// The client-area size in logical pixels.
    pub fn size(&self) -> Vec2 {
        let (width, height) = self.physical_size();
        let scale = self.scale_factor();

        Vec2::new(width as f32 / scale, height as f32 / scale)
    }

    /// The client-area size in physical pixels.
    pub fn physical_size(&self) -> (u32, u32) {
        let size = self.native.inner_size();
        (size.width, size.height)
    }

    /// The position of the top left corner on the desktop. Save it and give it to
    /// [`AppOptions::with_position`](crate::AppOptions::with_position) to open there the next time.
    ///
    /// The place of a maximized or minimized window says little, so skip those.
    pub fn position(&self) -> Option<ScreenPoint> {
        let position = self.native.outer_position().ok()?;

        Some(ScreenPoint {
            x: position.x,
            y: position.y,
        })
    }

    /// Physical pixels per logical pixel on the window's current display.
    pub fn scale_factor(&self) -> f32 {
        self.native.scale_factor() as f32
    }

    /// Asks for a new frame at the next opportunity.
    pub fn request_redraw(&self) {
        self.native.request_redraw();
    }

    /// Tells the windowing system a frame is about to be presented. Call right before rendering.
    /// Some compositors use it to pace frames.
    pub(crate) fn pre_present_notify(&self) {
        self.native.pre_present_notify();
    }

    /// Shows the window and gives it focus, unless it is one that does without.
    pub(crate) fn show(&self) {
        self.is_visible.set(true);
        self.block_capture();
        self.native.set_visible(true);

        if self.kind != (WindowKind::Flyout { takes_focus: false }) {
            self.native.focus_window();
        }
    }

    /// Whether the window is anywhere on the desktop, even if it is behind others. A minimized
    /// window is not, nor is one after [`AppContext::hide_window`](crate::AppContext::hide_window).
    pub fn is_on_screen(&self) -> bool {
        self.is_visible.get() && !self.is_minimized()
    }

    /// Whether other windows leave nothing of this one to be seen.
    pub(crate) fn is_occluded(&self) -> bool {
        self.is_reported_occluded.get() || occlusion::is_occluded(&self.native)
    }

    /// Keeps what the system says about [`Window::is_occluded`].
    pub(crate) fn set_occluded(&self, is_occluded: bool) {
        self.is_reported_occluded.set(is_occluded);
    }

    /// Whether the window can be drawn. A system that says when other windows hide this one hands
    /// out no pictures to draw into until it can be seen again.
    pub(crate) fn can_be_drawn(&self) -> bool {
        self.is_on_screen() && !self.is_reported_occluded.get()
    }

    /// Whether the window was [taken off the screen](crate::AppContext::hide_window) and out of the
    /// taskbar. A minimized window is not hidden.
    pub fn is_hidden(&self) -> bool {
        !self.is_visible.get()
    }

    /// Keeps the window out of screenshots, recordings and screen shares, or lets it back in.
    /// Works on Windows and macOS, and does nothing on Linux.
    pub fn set_hidden_from_capture(&self, hidden: bool) {
        self.is_hidden_from_capture.set(hidden);
        self.follow_visibility();
    }

    /// Tells the system whether captures may show the window, if that changed.
    ///
    /// Only call this for a window that is on the screen or about to be. Windows draws the empty
    /// frame and shadow of a hidden one as soon as it hears of this.
    fn block_capture(&self) {
        let is_hidden = self.is_hidden_from_capture.get();

        if self.is_capture_blocked.replace(is_hidden) != is_hidden {
            self.native.set_content_protected(is_hidden);
        }
    }

    /// Catches up on what had to wait until the window is on the screen. The user can bring a
    /// minimized one back without the application having a say in it.
    pub(crate) fn follow_visibility(&self) {
        if self.is_on_screen() {
            self.block_capture();
        }
    }

    pub(crate) fn is_hidden_from_capture(&self) -> bool {
        self.is_hidden_from_capture.get()
    }

    /// Hides the window without closing it.
    pub(crate) fn hide(&self) {
        self.is_visible.set(false);
        self.native.set_visible(false);
    }

    /// Minimizes the window to the taskbar or dock.
    pub fn minimize(&self) {
        self.native.set_minimized(true);
    }

    /// Maximizes the window, or restores it if it is already maximized.
    pub fn toggle_maximized(&self) {
        if self.kind == WindowKind::Main {
            self.native.set_maximized(!self.native.is_maximized());
        }
    }

    /// Restores a minimized window and brings it in front of other windows.
    pub(crate) fn bring_to_front(&self) {
        self.is_visible.set(true);
        self.block_capture();
        self.native.set_minimized(false);
        self.native.set_visible(true);
        self.native.focus_window();
    }

    /// Shows the window in the taskbar or dock only.
    pub(crate) fn show_minimized(&self) {
        self.is_visible.set(true);
        self.native.set_minimized(true);
        self.native.set_visible(true);
    }

    /// Puts a small window back in front of the ones that came up since.
    pub(crate) fn raise(&self) {
        floating::raise(&self.native);
    }

    /// Lets clicks outside of `area`, in physical pixels of the window, go through to what is
    /// behind it. Only Windows needs to be told.
    pub(crate) fn limit_to(&self, area: ScreenRect) {
        floating::limit_to(&self.native, area);
    }

    /// Whether a mouse button is held down on something else than this window.
    pub(crate) fn is_pressed_elsewhere(&self) -> bool {
        floating::is_pressed_elsewhere(&self.native)
    }

    /// Whether the window fills the screen's work area.
    pub fn is_maximized(&self) -> bool {
        self.native.is_maximized()
    }

    /// Whether the window is minimized. Platforms that cannot tell report `false`.
    pub fn is_minimized(&self) -> bool {
        self.native.is_minimized().unwrap_or(false)
    }

    /// Whether the window has keyboard focus.
    pub fn is_focused(&self) -> bool {
        self.native.has_focus()
    }

    /// Changes the title shown in the taskbar and window switcher.
    pub fn set_title(&self, title: &str) {
        self.native.set_title(title);
    }

    /// Shows `cursor` while the pointer is over the window.
    pub fn set_cursor(&self, cursor: CursorKind) {
        self.set_cursor_icon(match cursor {
            CursorKind::Arrow => CursorIcon::Default,
            CursorKind::Hand => CursorIcon::Pointer,
            CursorKind::IBeam => CursorIcon::Text,
            CursorKind::Grabbing => CursorIcon::Grabbing,
            CursorKind::Move => CursorIcon::Move,
        });
    }

    /// Lets input methods type at `area` and show their suggestions beside it, or turns them off.
    pub(crate) fn set_text_input(&self, area: Option<Rect>) {
        let takes_text = area.is_some();
        if self.takes_text.replace(takes_text) != takes_text {
            self.native.set_ime_allowed(takes_text);
        }

        if let Some(area) = area {
            self.native.set_ime_cursor_area(
                LogicalPosition::new(area.x, area.y),
                LogicalSize::new(area.w, area.h),
            );
        }
    }

    pub(crate) fn set_resize_cursor(&self, edge: ResizeEdge) {
        self.set_cursor_icon(edge.cursor());
    }

    fn set_cursor_icon(&self, icon: CursorIcon) {
        if self.cursor.replace(icon) != icon {
            self.native.set_cursor(icon);
        }
    }

    /// Starts moving the window with the pointer. Call on a primary-button press in the title bar.
    pub fn drag_move(&self) {
        if let Err(error) = self.native.drag_window() {
            tracing::debug!(%error, "the window cannot be dragged");
        }
    }

    /// Starts resizing the window from `edge` with the pointer.
    pub(crate) fn drag_resize(&self, edge: ResizeEdge) {
        if let Err(error) = self.native.drag_resize_window(edge.direction()) {
            tracing::debug!(%error, "the window cannot be resized");
        }
    }

    /// Whether the operating system draws the window buttons. When `false` the application draws
    /// its own minimize, maximize and close buttons in the title bar.
    pub fn has_native_window_buttons() -> bool {
        cfg!(target_os = "macos")
    }

    /// The width of the native window buttons at the title bar's leading edge, in logical pixels.
    /// Zero where the application draws its own buttons.
    pub fn native_controls_width() -> f32 {
        if Self::has_native_window_buttons() {
            MACOS_TRAFFIC_LIGHTS_WIDTH
        } else {
            0.0
        }
    }

    /// Whether the application must offer resizing from the window edges itself, because the
    /// operating system frame that normally does it is gone.
    pub fn needs_resize_borders(&self) -> bool {
        self.kind == WindowKind::Main && !Self::has_native_window_buttons()
    }

    /// Converts a physical position to logical pixels.
    pub(crate) fn to_logical(position: PhysicalPosition<f64>, scale_factor: f64) -> Vec2 {
        Vec2::new(
            (position.x / scale_factor) as f32,
            (position.y / scale_factor) as f32,
        )
    }
}

/// Removes or merges the system frame so the application can draw its own title bar.
#[cfg(target_os = "macos")]
fn with_platform_frame(attributes: WindowAttributes, _options: &WindowOptions) -> WindowAttributes {
    use winit::platform::macos::WindowAttributesExtMacOS;

    // Content extends under a transparent title bar. The traffic lights stay native.
    attributes
        .with_titlebar_transparent(true)
        .with_title_hidden(true)
        .with_fullsize_content_view(true)
}

/// Removes or merges the system frame so the application can draw its own title bar.
#[cfg(target_os = "windows")]
fn with_platform_frame(attributes: WindowAttributes, options: &WindowOptions) -> WindowAttributes {
    use winit::platform::windows::{CornerPreference, WindowAttributesExtWindows};

    // The shadow this could add moves the window's content down by a pixel, which the compositor
    // makes up for by stretching every frame. The window gets its shadow after it is created.
    let attributes = attributes
        .with_decorations(false)
        .with_undecorated_shadow(false)
        .with_corner_preference(CornerPreference::Round);

    match &options.class {
        Some(class) => attributes.with_class_name(class),
        None => attributes,
    }
}

/// Removes or merges the system frame so the application can draw its own title bar.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn with_platform_frame(attributes: WindowAttributes, _options: &WindowOptions) -> WindowAttributes {
    attributes.with_decorations(false)
}

/// Takes away what a small window has no use for.
#[cfg(target_os = "windows")]
fn as_flyout(attributes: WindowAttributes, is_composited: bool) -> WindowAttributes {
    use winit::platform::windows::{CornerPreference, WindowAttributesExtWindows};

    attributes
        .with_decorations(false)
        .with_undecorated_shadow(false)
        .with_corner_preference(CornerPreference::DoNotRound)
        .with_drag_and_drop(false)
        .with_skip_taskbar(true)
        .with_no_redirection_bitmap(is_composited)
}

/// Takes away what a small window has no use for.
#[cfg(target_os = "macos")]
fn as_flyout(attributes: WindowAttributes, _is_composited: bool) -> WindowAttributes {
    use winit::platform::macos::WindowAttributesExtMacOS;
    attributes.with_decorations(false).with_has_shadow(false)
}

/// Takes away what a small window has no use for.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn as_flyout(attributes: WindowAttributes, _is_composited: bool) -> WindowAttributes {
    attributes.with_decorations(false)
}

/// A cheap, cloneable handle to a window's native surface, for the renderer.
///
/// It implements the `raw-window-handle` traits and is `Send + Sync`, which is what GPU APIs need
/// to create a surface. It keeps the native window alive, so the surface can never outlive it.
#[derive(Clone)]
pub(crate) struct NativeHandle(Arc<winit::window::Window>);

impl fmt::Debug for NativeHandle {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("NativeHandle")
            .field(&self.0.id())
            .finish()
    }
}

#[cfg(windows)]
impl NativeHandle {
    /// The handle that Windows knows the window by.
    pub(crate) fn win32(&self) -> Option<windows::Win32::Foundation::HWND> {
        super::win32::handle_of(&self.0)
    }
}

impl HasWindowHandle for NativeHandle {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        self.0.window_handle()
    }
}

impl HasDisplayHandle for NativeHandle {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.0.display_handle()
    }
}
