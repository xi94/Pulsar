//! The event loop: one [`PlatformHandler`] receives every window event and decides when to wake next.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::event::WindowEvent as NativeWindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};

use crate::error::Result;
use crate::input::InputEvent;
use crate::platform::input::InputTranslator;
use crate::platform::screen::{Screen, ScreenPoint};
use crate::platform::window::{Window, WindowId, WindowOptions};

/// Something that happened to a window, already translated from the native event.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum WindowEvent {
    Input(InputEvent),

    /// The window's client area changed size. Read the new size from [`Window::size`].
    Resized,

    /// The window moved to a display with a different scale factor. Fonts should be rebuilt at the new
    /// [`Window::scale_factor`]. A [`WindowEvent::Resized`] follows.
    ScaleFactorChanged,

    /// The system asks the window to repaint, for example after it was uncovered.
    RedrawRequested,

    /// The user asked to close the window.
    CloseRequested,

    /// The window gained (`true`) or lost (`false`) keyboard focus.
    FocusChanged(bool),

    /// The window became fully hidden (`true`) or visible again (`false`). A hidden window need not draw.
    Occluded(bool),
}

/// When the event loop should next call [`PlatformHandler::idle`] if no event arrives first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Wake {
    /// Sleep until an event arrives. Use when nothing is animating.
    OnEvent,

    /// Wake after this long even if nothing happens, to draw the next animation frame.
    After(Duration),

    /// Stop the event loop.
    Exit,
}

/// The application side of the event loop.
///
/// Every method runs on the main thread, which on macOS is the only thread allowed to touch windows.
pub(crate) trait PlatformHandler {
    /// The platform is ready. Create the application's windows here.
    fn started(&mut self, cx: &mut EventLoopContext<'_>);

    /// An event arrived for one of the application's windows.
    fn window_event(&mut self, cx: &mut EventLoopContext<'_>, window: WindowId, event: WindowEvent);

    /// A [`Waker`] was triggered from another thread.
    fn woken(&mut self, cx: &mut EventLoopContext<'_>) {
        let _ = cx;
    }

    /// The event queue is empty. Do per-frame work here and say when to wake next.
    fn idle(&mut self, cx: &mut EventLoopContext<'_>) -> Wake;

    /// The event loop is about to stop. Windows are still alive.
    fn exiting(&mut self) {}
}

/// Access to the running event loop, handed to every [`PlatformHandler`] method.
#[derive(Debug)]
pub(crate) struct EventLoopContext<'a> {
    active: &'a ActiveEventLoop,
    translators: &'a mut HashMap<winit::window::WindowId, InputTranslator>,
}

impl EventLoopContext<'_> {
    /// Opens a window.
    ///
    /// # Errors
    ///
    /// Fails if the operating system cannot create the window or the icon is malformed.
    pub(crate) fn create_window(&mut self, options: &WindowOptions) -> Result<Window> {
        let window = Window::create(self.active, options)?;
        self.translators.insert(
            window.native_id(),
            InputTranslator::new(window.scale_factor()),
        );

        Ok(window)
    }

    /// The display that `point` is on, or the nearest one.
    pub(crate) fn screen_at(&self, point: ScreenPoint) -> Option<Screen> {
        Screen::at(self.active, point)
    }

    /// The display with the taskbar or the menu bar.
    pub(crate) fn main_screen(&self) -> Option<Screen> {
        Screen::main(self.active)
    }

    /// Stops the event loop once the current event has been handled.
    pub(crate) fn exit(&self) {
        self.active.exit();
    }
}

/// Wakes the event loop from any thread, for example when a background download finishes.
#[derive(Debug, Clone)]
pub struct Waker {
    /// Nothing for one that wakes nobody.
    proxy: Option<EventLoopProxy<WakeUp>>,
}

impl Waker {
    /// A waker that wakes nobody, to try out code that needs one without opening a window.
    ///
    /// ```
    /// use pgui::Waker;
    ///
    /// assert!(!Waker::noop().wake());
    /// ```
    pub fn noop() -> Self {
        Self { proxy: None }
    }

    /// Wakes the main thread, which calls [`App::on_wake`](crate::App::on_wake) and draws a frame.
    /// Returns `false` once the application has ended.
    pub fn wake(&self) -> bool {
        self.proxy
            .as_ref()
            .is_some_and(|proxy| proxy.send_event(WakeUp).is_ok())
    }
}

/// The only user event the loop carries. The payload of a wake-up lives with whoever sent it.
#[derive(Debug, Clone, Copy)]
struct WakeUp;

/// The platform's event loop. Create one at startup on the main thread, then [`Platform::run`] it.
#[derive(Debug)]
pub(crate) struct Platform {
    event_loop: EventLoop<WakeUp>,
}

impl Platform {
    /// Connects to the windowing system.
    ///
    /// # Errors
    ///
    /// Fails when there is no display to connect to, or when called off the main thread on macOS.
    pub(crate) fn new() -> Result<Self> {
        let event_loop = EventLoop::with_user_event().build()?;
        Ok(Self { event_loop })
    }

    /// A handle that wakes the loop from other threads.
    pub(crate) fn waker(&self) -> Waker {
        Waker {
            proxy: Some(self.event_loop.create_proxy()),
        }
    }

    /// Runs the loop until the handler exits or every window is gone.
    ///
    /// # Errors
    ///
    /// Fails if the windowing system reports an error while running.
    pub(crate) fn run<H: PlatformHandler>(self, handler: &mut H) -> Result<()> {
        let mut runner = Runner {
            handler,
            translators: HashMap::new(),
            inputs: Vec::new(),
            started: false,
        };

        self.event_loop.run_app(&mut runner)?;

        Ok(())
    }
}

/// Adapts a [`PlatformHandler`] to winit's callbacks and translates events on the way.
struct Runner<'h, H> {
    handler: &'h mut H,
    translators: HashMap<winit::window::WindowId, InputTranslator>,

    /// Inputs translated from the native event being handled, reused to avoid allocating per event.
    inputs: Vec<InputEvent>,

    started: bool,
}

impl<H: PlatformHandler> Runner<'_, H> {
    fn context<'a>(
        active: &'a ActiveEventLoop,
        translators: &'a mut HashMap<winit::window::WindowId, InputTranslator>,
    ) -> EventLoopContext<'a> {
        EventLoopContext {
            active,
            translators,
        }
    }

    fn deliver(&mut self, active: &ActiveEventLoop, window: WindowId, event: WindowEvent) {
        let mut cx = Self::context(active, &mut self.translators);
        self.handler.window_event(&mut cx, window, event);
    }
}

impl<H: PlatformHandler> ApplicationHandler<WakeUp> for Runner<'_, H> {
    fn resumed(&mut self, active: &ActiveEventLoop) {
        // Desktop platforms resume exactly once, at startup. Mobile platforms resume repeatedly.
        if self.started {
            return;
        }

        self.started = true;

        let mut cx = Self::context(active, &mut self.translators);
        self.handler.started(&mut cx);
    }

    fn user_event(&mut self, active: &ActiveEventLoop, _event: WakeUp) {
        let mut cx = Self::context(active, &mut self.translators);
        self.handler.woken(&mut cx);
    }

    fn window_event(
        &mut self,
        active: &ActiveEventLoop,
        native_id: winit::window::WindowId,
        event: NativeWindowEvent,
    ) {
        let window = WindowId::from(native_id);

        match event {
            NativeWindowEvent::CloseRequested => {
                self.deliver(active, window, WindowEvent::CloseRequested);
            }
            NativeWindowEvent::Destroyed => {
                self.translators.remove(&native_id);
            }
            NativeWindowEvent::Resized(_) => self.deliver(active, window, WindowEvent::Resized),
            NativeWindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                if let Some(translator) = self.translators.get_mut(&native_id) {
                    translator.set_scale_factor(scale_factor);
                }

                self.deliver(active, window, WindowEvent::ScaleFactorChanged);
            }
            NativeWindowEvent::RedrawRequested => {
                self.deliver(active, window, WindowEvent::RedrawRequested);
            }
            NativeWindowEvent::Focused(focused) => {
                if !focused && let Some(translator) = self.translators.get_mut(&native_id) {
                    translator.forget_modifiers();
                }

                self.deliver(active, window, WindowEvent::FocusChanged(focused));
            }
            NativeWindowEvent::Occluded(occluded) => {
                self.deliver(active, window, WindowEvent::Occluded(occluded));
            }
            other => {
                let Some(translator) = self.translators.get_mut(&native_id) else {
                    return;
                };

                let mut inputs = std::mem::take(&mut self.inputs);
                translator.translate(&other, |input| inputs.push(input));
                for input in inputs.drain(..) {
                    self.deliver(active, window, WindowEvent::Input(input));
                }

                self.inputs = inputs;
            }
        }
    }

    fn about_to_wait(&mut self, active: &ActiveEventLoop) {
        let mut cx = Self::context(active, &mut self.translators);

        match self.handler.idle(&mut cx) {
            Wake::OnEvent => active.set_control_flow(ControlFlow::Wait),
            Wake::After(delay) => {
                active.set_control_flow(ControlFlow::WaitUntil(Instant::now() + delay));
            }
            Wake::Exit => active.exit(),
        }
    }

    fn exiting(&mut self, _active: &ActiveEventLoop) {
        self.handler.exiting();
    }
}
