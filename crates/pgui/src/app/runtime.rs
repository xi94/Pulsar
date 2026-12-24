//! The application runtime: owns the windows, renderer, fonts and tray icon, and runs the frame loop.
//!
//! The loop is event-driven. Nothing is drawn while nothing changes: input, a resize or an animation
//! asking for a frame schedules one, and between frames the thread sleeps until the next event or the
//! earliest timer an animation asked for. Presenting waits for the display (vsync) with a frame
//! latency of one, so an animating window draws once per refresh with minimal input lag.
//!
//! While the application's window is hidden or minimized, only [`App::update`] runs.

use std::time::{Duration, Instant};

use super::context::{FlyoutRequest, Requests, WindowRequest};
use super::flyout::FlyoutWindow;
use super::font_shelf::FontShelf;
use super::schedule::NextFrame;
use super::view::{View, decode_icon, surface_target};
use crate::graphics::{ImageData, Texture, TextureHost};
use crate::input::InputEvent;
use crate::platform::tray::Tray;
use crate::platform::{
    EventLoopContext, Platform, PlatformHandler, Signal, Signals, SingleInstance, SystemClipboard,
    Wake, Waker, WindowChrome, WindowEvent, WindowId, WindowKind, WindowOptions, intruders,
    taskbar,
};
use crate::render::{Renderer, SurfaceId};
use crate::style::Icon;
use crate::ui::{Context, ViewportCommand};
use crate::weather::WeatherField;
use crate::{App, AppContext, AppOptions, Error, Flyout, Result};

/// How long to wait before trying again to recreate a lost GPU device.
const GRAPHICS_RETRY: Duration = Duration::from_secs(1);

/// The weather is calmer on the processor while the user works in another window.
const UNFOCUSED_WEATHER_FRAME: Duration = Duration::from_nanos(33_333_333);

/// How often a hidden application may update at most. No display slows it down there.
const HIDDEN_UPDATE_INTERVAL: Duration = Duration::from_millis(50);

/// The same while a flyout is open, which can show something that moves.
const FLYOUT_UPDATE_INTERVAL: Duration = Duration::from_millis(10);

/// Runs `build`'s application until its window closes.
///
/// `build` runs once the window, renderer and fonts exist, so the application can load textures
/// while it sets itself up. The window shows once `build` is done, unless it called
/// [`AppContext::hide_window`] or [`AppContext::minimize_window`].
///
/// # Errors
///
/// Fails if the window, GPU or fonts cannot be set up, or the windowing system fails while running.
pub fn run<A, F>(options: AppOptions, build: F) -> Result<()>
where
    A: App,
    F: FnOnce(&mut AppContext<'_>) -> A,
{
    if options.blocks_injection {
        intruders::keep_out();
    }

    if let Some(instance) = &options.instance {
        taskbar::name_program(&instance.identity().taskbar_id);
    }

    let platform = Platform::new()?;
    let mut runtime = Runtime {
        options,
        waker: platform.waker(),
        build: Some(build),
        running: None,
        error: None,
    };

    platform.run(&mut runtime)?;

    match runtime.error {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

/// The event-loop handler: before startup it holds the builder, afterwards the running application.
struct Runtime<A, F> {
    options: AppOptions,
    waker: Waker,
    build: Option<F>,
    running: Option<(A, Host)>,
    error: Option<Error>,
}

impl<A, F> PlatformHandler for Runtime<A, F>
where
    A: App,
    F: FnOnce(&mut AppContext<'_>) -> A,
{
    fn started(&mut self, cx: &mut EventLoopContext<'_>) {
        let Some(build) = self.build.take() else {
            return;
        };

        match Host::start(cx, &mut self.options, self.waker.clone()) {
            Ok(mut host) => {
                let mut app = build(&mut host.app_context());

                host.requests.window.get_or_insert(WindowRequest::Show);
                host.carry_out_requests(cx, &mut app);
                self.running = Some((app, host));
            }
            Err(error) => {
                self.error = Some(error);
                cx.exit();
            }
        }
    }

    fn window_event(
        &mut self,
        cx: &mut EventLoopContext<'_>,
        window: WindowId,
        event: WindowEvent,
    ) {
        let Some((app, host)) = &mut self.running else {
            return;
        };

        if window == host.main.window.id() {
            host.main_window_event(app, event);
        } else if let Some(index) = host.flyout_index(window) {
            host.flyout_event(app, index, event);
        }

        host.carry_out_requests(cx, app);
    }

    fn woken(&mut self, cx: &mut EventLoopContext<'_>) {
        let Some((app, host)) = &mut self.running else {
            return;
        };

        while let Some(event) = host.tray.take_event() {
            let (ctx, mut app_context) = host.parts();
            app.on_tray(event, ctx, &mut app_context);
        }

        host.follow_signals(app);
        app.on_wake(&mut host.app_context());

        host.main.schedule_frame();
        host.carry_out_requests(cx, app);
    }

    fn idle(&mut self, cx: &mut EventLoopContext<'_>) -> Wake {
        let Some((app, host)) = &mut self.running else {
            return Wake::OnEvent;
        };

        host.update_unseen_when_due(app);
        host.close_abandoned_flyouts();
        host.carry_out_requests(cx, app);

        if host.requests.exit {
            return Wake::Exit;
        }

        host.give_turn();
        host.next_wake().wait().map_or(Wake::OnEvent, Wake::After)
    }

    fn exiting(&mut self) {
        if let Some((app, host)) = &mut self.running {
            let (ctx, mut app_context) = host.parts();
            app.on_ending(ctx, &mut app_context);
        }
    }
}

/// Everything the runtime owns besides the application, kept apart so both can be borrowed at once.
struct Host {
    main: View,
    flyouts: Vec<FlyoutWindow>,
    renderer: Renderer,
    fonts: FontShelf,
    chrome: WindowChrome,
    tray: Tray,
    waker: Waker,

    /// Keeps other copies out, if the application wants to be the only one.
    instance: Option<SingleInstance>,
    signals: Option<Signals>,

    /// What the application asked for since the last time.
    requests: Requests,

    weather: WeatherField,
    next_weather: NextFrame,

    is_occluded: bool,
    graphics_retry_at: Option<Instant>,
}

impl Host {
    fn start(
        cx: &mut EventLoopContext<'_>,
        options: &mut AppOptions,
        waker: Waker,
    ) -> Result<Self> {
        let mut ctx = Context::new();
        if options.style.font.is_some() {
            // The search takes a while, so it runs while the window and the renderer start.
            ctx.installed_fonts();
        }

        let icon = options.icon_png.map(decode_icon).transpose()?;
        let window = cx.create_window(&WindowOptions {
            title: options.title.clone(),
            size: options.size,
            min_size: options.min_size,
            position: options.position,
            kind: if options.is_resizable {
                WindowKind::Main
            } else {
                WindowKind::Dialog
            },
            class: options
                .instance
                .as_ref()
                .map(|instance| instance.identity().window_class.clone()),
            icon,
            ..WindowOptions::default()
        })?;

        let renderer = Renderer::new(surface_target(&window, false), options.renderer)?;

        ctx.set_theme(options.theme);
        *ctx.style_mut() = options.style.clone();
        ctx.set_clipboard(Box::new(SystemClipboard::new()));

        let mut fonts = FontShelf::new(options.fonts.as_ref(), &options.style)?;
        let loaded = fonts.get(&mut ctx, window.scale_factor())?;
        ctx.set_fonts(loaded);

        let instance = options.instance.take();
        let signals = Signals::listen(&window, instance.as_ref(), waker.clone());

        let mut host = Self {
            main: View::new(window, SurfaceId::MAIN, ctx),
            flyouts: Vec::new(),
            renderer,
            fonts,
            // Every press is offered to the drag logic only after the UI said it is a drag area, so
            // the chrome's own title-bar band covers the whole window.
            chrome: WindowChrome::new(f32::INFINITY),
            tray: Tray::new(waker.clone()),
            waker,
            instance,
            signals,
            requests: Requests::default(),
            weather: WeatherField::default(),
            next_weather: NextFrame::Idle,
            is_occluded: false,
            graphics_retry_at: None,
        };

        host.upload_icons();

        Ok(host)
    }

    fn app_context(&mut self) -> AppContext<'_> {
        self.parts().1
    }

    /// The context of the main window, together with what the application reaches the runtime
    /// through.
    fn parts(&mut self) -> (&mut Context, AppContext<'_>) {
        let app_context = AppContext {
            window: &self.main.window,
            renderer: &mut self.renderer,
            waker: &self.waker,
            tray: &mut self.tray,
            instance: &mut self.instance,
            requests: &mut self.requests,
        };

        (&mut self.main.ctx, app_context)
    }

    /// Whether there is anything to see of the main window.
    fn is_main_on_screen(&self) -> bool {
        self.main.window.is_on_screen() && !self.is_occluded
    }

    // ---- Events ---------------------------------------------------------------------------------

    fn main_window_event<A: App>(&mut self, app: &mut A, event: WindowEvent) {
        match event {
            WindowEvent::Input(input) => self.input(input),
            WindowEvent::Resized => self.follow_size(app),
            WindowEvent::ScaleFactorChanged => {
                self.reload_fonts();
                self.main.follow_size(&mut self.renderer);
            }
            WindowEvent::RedrawRequested => self.redraw(app),
            WindowEvent::CloseRequested => self.close(app),
            WindowEvent::FocusChanged(_) => self.main.schedule_frame(),
            WindowEvent::Occluded(is_occluded) => {
                self.is_occluded = is_occluded;
                self.main.schedule_frame();
            }
        }
    }

    /// Draws at the new size at once where the system would not ask for that.
    ///
    /// Windows only gets to it once the user holds still, as every movement of the mouse comes first.
    fn follow_size<A: App>(&mut self, app: &mut A) {
        self.main.follow_size(&mut self.renderer);

        if cfg!(windows) && self.is_main_on_screen() {
            self.redraw(app);
        }
    }

    fn input(&mut self, event: InputEvent) {
        self.main.schedule_frame();

        let View {
            window,
            ctx,
            pending,
            ..
        } = &mut self.main;

        // Resize borders win over whatever is under them.
        if self.chrome.before_widgets(window, &event) {
            return;
        }

        // Moving a window must begin while the button is held, so drag areas are found right away
        // from the last frame's layout. The system takes over the drag and keeps the release, so
        // the press is not passed on either.
        if let InputEvent::PointerDown { position, .. } = event
            && ctx.is_window_drag_area(position)
        {
            self.chrome.after_widgets(window, &event, false);
            return;
        }

        if self.chrome.is_over_resize_border() && matches!(event, InputEvent::PointerMove { .. }) {
            pending.push(InputEvent::PointerLeave);
            return;
        }

        pending.push(event);
    }

    fn close<A: App>(&mut self, app: &mut A) {
        let (ctx, mut app_context) = self.parts();

        if app.on_close_requested(ctx, &mut app_context) {
            self.requests.exit = true;
        }
    }

    /// Does what other programs and the system want of the application.
    fn follow_signals<A: App>(&mut self, app: &mut A) {
        while let Some(signal) = self.signals.as_ref().and_then(Signals::take) {
            tracing::info!(?signal, "another program asked for something");

            match signal {
                Signal::Show => self.requests.window = Some(WindowRequest::Show),
                Signal::Quit => self.requests.exit = true,

                // Whether the session really ends is up to the other programs, so this one goes on.
                Signal::SessionEnds => {
                    let (ctx, mut app_context) = self.parts();
                    app.on_ending(ctx, &mut app_context);
                }
            }
        }
    }

    // ---- What the application asked for ---------------------------------------------------------

    /// Does what the application asked for, including what it asks for while that is done.
    fn carry_out_requests<A: App>(&mut self, cx: &mut EventLoopContext<'_>, app: &mut A) {
        while !self.requests.exit {
            if let Some(request) = self.requests.window.take() {
                self.change_window(app, request);
            } else if let Some(request) = self.requests.flyouts.pop_front() {
                match request {
                    FlyoutRequest::Open(flyout) => self.open_flyout(cx, app, flyout),
                    FlyoutRequest::Close(name) => self.close_flyout(app, name),
                }
            } else {
                return;
            }
        }

        cx.exit();
    }

    fn change_window<A: App>(&mut self, app: &mut A, request: WindowRequest) {
        match request {
            WindowRequest::Show => {
                // The window still has its last picture, which may be long out of date.
                if !self.is_main_on_screen() {
                    self.frame(app);
                }

                self.main.window.bring_to_front();
            }
            WindowRequest::Minimize => self.main.window.show_minimized(),
            WindowRequest::Hide => self.main.window.hide(),
        }

        self.main.schedule_frame();
    }

    // ---- Flyouts --------------------------------------------------------------------------------

    fn flyout_index(&self, window: WindowId) -> Option<usize> {
        self.flyouts
            .iter()
            .position(|flyout| flyout.view.window.id() == window)
    }

    fn open_flyout<A: App>(&mut self, cx: &mut EventLoopContext<'_>, app: &mut A, flyout: Flyout) {
        self.remove_flyout(flyout.name());

        match self.try_open_flyout(cx, app, flyout) {
            Ok(()) => tracing::debug!(name = flyout.name(), "a flyout opened"),
            Err(error) => {
                tracing::error!(
                    name = flyout.name(),
                    error = &error as &dyn std::error::Error,
                    "a flyout could not be opened"
                );

                self.close_flyout(app, flyout.name());
            }
        }
    }

    fn try_open_flyout<A: App>(
        &mut self,
        cx: &mut EventLoopContext<'_>,
        app: &mut A,
        flyout: Flyout,
    ) -> Result<()> {
        let mut opened = FlyoutWindow::open(cx, flyout, &self.main, &mut self.renderer)?;

        let scale = opened.view.window.scale_factor();
        let fonts = self.fonts.get(&mut self.main.ctx, scale)?;

        opened.show(&mut self.renderer, &self.main, fonts, |ui, renderer| {
            let mut app_context = AppContext {
                window: &self.main.window,
                renderer,
                waker: &self.waker,
                tray: &mut self.tray,
                instance: &mut self.instance,
                requests: &mut self.requests,
            };

            app.flyout_ui(flyout.name(), ui, &mut app_context);
        });

        self.flyouts.push(opened);

        Ok(())
    }

    /// Closes a flyout and tells the application, which may have something to clean up.
    fn close_flyout<A: App>(&mut self, app: &mut A, name: &'static str) {
        self.remove_flyout(name);
        self.requests.open_flyouts.retain(|open| *open != name);

        let (ctx, mut app_context) = self.parts();
        app.on_flyout_closed(name, ctx, &mut app_context);
        self.main.schedule_frame();
    }

    fn remove_flyout(&mut self, name: &'static str) {
        let Some(index) = self.flyouts.iter().position(|flyout| flyout.name() == name) else {
            return;
        };

        let flyout = self.flyouts.remove(index);
        self.renderer.close_surface(flyout.view.surface);
        drop(flyout);

        self.fonts.drop_unused(&mut self.renderer);
    }

    fn close_abandoned_flyouts(&mut self) {
        for flyout in &mut self.flyouts {
            if flyout.check() {
                self.requests.close_flyout(flyout.name());
            }
        }
    }

    fn flyout_event<A: App>(&mut self, app: &mut A, index: usize, event: WindowEvent) {
        let flyout = &mut self.flyouts[index];

        match event {
            WindowEvent::Input(input) => {
                flyout.view.pending.push(input);
                flyout.view.schedule_frame();
            }
            WindowEvent::Resized => flyout.view.follow_size(&mut self.renderer),
            WindowEvent::ScaleFactorChanged => {
                self.reload_fonts();
                self.flyouts[index].view.follow_size(&mut self.renderer);
            }
            WindowEvent::RedrawRequested => self.flyout_frame(app, index),
            WindowEvent::CloseRequested => self.requests.close_flyout(flyout.name()),
            WindowEvent::FocusChanged(is_focused) => {
                if flyout.lost_focus(is_focused) {
                    self.requests.close_flyout(flyout.name());
                }

                flyout.view.schedule_frame();
            }
            WindowEvent::Occluded(_) => {}
        }
    }

    fn flyout_frame<A: App>(&mut self, app: &mut A, index: usize) {
        if self.renderer.is_device_lost() {
            // The main window starts the device again, and closes the flyouts for it.
            self.main.schedule_frame();
            return;
        }

        let flyout = &mut self.flyouts[index];
        let name = flyout.name();

        let acted = flyout.frame(&mut self.renderer, &self.main, |ui, renderer| {
            let mut app_context = AppContext {
                window: &self.main.window,
                renderer,
                waker: &self.waker,
                tray: &mut self.tray,
                instance: &mut self.instance,
                requests: &mut self.requests,
            };

            app.flyout_ui(name, ui, &mut app_context);
        });

        if flyout.is_dismissed() {
            self.requests.close_flyout(name);
        }

        // What was clicked may be something that the application does with its next update.
        if acted {
            self.main.schedule_frame();
        }
    }

    // ---- Fonts and icons ------------------------------------------------------------------------

    /// Gives every window the fonts of the current style, at the scale it is shown at.
    fn reload_fonts(&mut self) {
        if self.fonts.is_outdated(self.main.ctx.style()) {
            self.fonts.follow(self.main.ctx.style());
        }

        let main_scale = self.main.window.scale_factor();
        let fonts = self.fonts.get(&mut self.main.ctx, main_scale);
        use_fonts(&mut self.main, fonts);

        for flyout in &mut self.flyouts {
            let scale = flyout.view.window.scale_factor();
            let fonts = self.fonts.get(&mut self.main.ctx, scale);

            use_fonts(&mut flyout.view, fonts);
            flyout.view.schedule_frame();
        }

        self.fonts.drop_unused(&mut self.renderer);
    }

    /// Uploads the built-in icons. Each is an alpha mask, stored white so tints colour it exactly.
    fn upload_icons(&mut self) {
        for &icon in Icon::ALL {
            let texture = upload_icon(&mut self.renderer, icon)
                .inspect_err(|error| {
                    tracing::error!(
                        icon = icon.name(),
                        error = error as &dyn std::error::Error,
                        "could not load a built-in icon"
                    );
                })
                .ok();

            self.main.ctx.set_icon_texture(icon, texture);
        }
    }

    // ---- Frames ---------------------------------------------------------------------------------

    /// When the main window needs a frame, or an update while nobody can see it.
    fn next_main_frame(&self) -> NextFrame {
        if self.is_main_on_screen() {
            self.main.next_frame.min_with(self.next_weather)
        } else {
            self.main.next_frame
        }
    }

    /// Has one of the windows that are due draw its frame: the one whose last turn is the longest
    /// ago.
    ///
    /// Left to itself, the system always starts with the window in front. A menu that follows the
    /// pointer would then keep the windows behind it from ever being drawn.
    fn give_turn(&mut self) {
        let is_main_due = self.is_main_on_screen() && self.next_main_frame().is_due();
        let main = is_main_due.then_some(&mut self.main);

        let flyouts = self
            .flyouts
            .iter_mut()
            .map(|flyout| &mut flyout.view)
            .filter(|view| view.next_frame.is_due());

        if let Some(next) = main
            .into_iter()
            .chain(flyouts)
            .min_by_key(|view| view.last_turn)
        {
            next.take_turn();
        }
    }

    /// When there is something to do without an event.
    fn next_wake(&self) -> NextFrame {
        let main = self.next_main_frame();

        // A frame that is due arrives as an event, so there is nothing to wake up for.
        let main = if self.is_main_on_screen() && main.is_due() {
            NextFrame::Idle
        } else {
            main
        };

        self.flyouts
            .iter()
            .map(FlyoutWindow::next_wake)
            .fold(main, NextFrame::min_with)
    }

    /// Updates the application in place of drawing it while nobody would see that.
    fn update_unseen_when_due<A: App>(&mut self, app: &mut A) {
        if !self.is_main_on_screen() && self.main.next_frame.is_due() {
            self.update_unseen(app);
        }
    }

    fn update_unseen<A: App>(&mut self, app: &mut A) {
        let now = Instant::now();
        let mut app_context = AppContext {
            window: &self.main.window,
            renderer: &mut self.renderer,
            waker: &self.waker,
            tray: &mut self.tray,
            instance: &mut self.instance,
            requests: &mut self.requests,
        };

        let wait = self
            .main
            .ctx
            .update(|ctx| app.update(ctx, &mut app_context));

        let shortest_wait = if self.flyouts.is_empty() {
            HIDDEN_UPDATE_INTERVAL
        } else {
            FLYOUT_UPDATE_INTERVAL
        };

        self.main.next_frame = NextFrame::after(wait.max(shortest_wait), now);
        self.schedule_flyouts();
    }

    fn schedule_flyouts(&mut self) {
        for flyout in &mut self.flyouts {
            flyout.view.schedule_frame();
        }
    }

    /// Draws what is due: the whole interface, or only the weather behind it.
    fn redraw<A: App>(&mut self, app: &mut A) {
        let is_interface_due = !self.main.pending.is_empty() || self.main.next_frame.is_due();
        let is_only_weather_due = !is_interface_due && self.next_weather.is_due();

        if is_only_weather_due && !self.renderer.is_device_lost() {
            self.move_weather(Instant::now());
            self.present(true);
        } else {
            self.frame(app);
        }
    }

    fn move_weather(&mut self, now: Instant) {
        let View { window, ctx, .. } = &self.main;
        let style = ctx.style();
        let weather = style.backdrop.weather.filter(|_| style.motion.enabled);

        self.weather
            .advance(weather, window.size(), ctx.clear_color(), now);

        self.next_weather = if weather.is_none() {
            NextFrame::Idle
        } else if window.is_focused() {
            NextFrame::Now
        } else {
            NextFrame::At(now + UNFOCUSED_WEATHER_FRAME)
        };
    }

    /// Runs the application's UI for one frame, then draws and presents it.
    fn frame<A: App>(&mut self, app: &mut A) {
        let _span = tracing::info_span!("frame").entered();
        let now = Instant::now();
        self.main.next_frame = NextFrame::Idle;

        if !self.ensure_graphics(app) {
            return;
        }

        let (ctx, mut app_context) = self.parts();
        app.update(ctx, &mut app_context);

        if self.fonts.is_outdated(self.main.ctx.style()) {
            self.reload_fonts();
        }

        // Glyphs are rasterised while widgets draw. The atlas texture must exist first.
        self.main.sync_fonts(&mut self.renderer);

        let raw = self.main.take_input(now);
        let (ctx, mut app_context) = self.parts();
        let output = ctx.run(raw, |ui| app.ui(ui, &mut app_context));

        self.main.sync_fonts(&mut self.renderer);
        for command in output.commands {
            match command {
                ViewportCommand::Minimize => self.main.window.minimize(),
                ViewportCommand::ToggleMaximize => self.main.window.toggle_maximized(),
                ViewportCommand::Close => self.close(app),
                ViewportCommand::SetTitle(title) => self.main.window.set_title(&title),
            }
        }

        if !self.chrome.is_over_resize_border() {
            self.main.window.set_cursor(output.cursor);
        }

        self.move_weather(now);
        if !output.is_provisional {
            self.present(false);
        }

        let next_frame = NextFrame::after(output.repaint_after, now);
        self.main.next_frame = self.main.next_frame.min_with(next_frame);
        self.schedule_flyouts();
    }

    fn present(&mut self, only_weather_moved: bool) {
        let is_presented = self.main.present(
            &mut self.renderer,
            self.weather.particles(),
            only_weather_moved,
        );

        // Without a picture there is no display to wait for either.
        if !is_presented && self.next_weather == NextFrame::Now {
            self.next_weather = NextFrame::At(Instant::now() + crate::animation::RESUME_FRAME);
        }
    }

    /// Recreates the renderer after the GPU device was lost. Returns whether drawing can go ahead.
    fn ensure_graphics<A: App>(&mut self, app: &mut A) -> bool {
        if !self.renderer.is_device_lost() {
            return true;
        }

        if self.graphics_retry_at.is_some_and(|at| Instant::now() < at) {
            self.main.next_frame = NextFrame::At(Instant::now() + GRAPHICS_RETRY);
            return false;
        }

        // A new device starts with the main window only.
        while let Some(flyout) = self.flyouts.last() {
            self.close_flyout(app, flyout.name());
        }

        tracing::warn!("recreating the lost graphics device");
        match self.renderer.restart() {
            Ok(()) => {
                self.graphics_retry_at = None;
                self.fonts.forget_textures();
                self.upload_icons();
                app.on_graphics_restored(&mut self.app_context());
                true
            }
            Err(error) => {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    "could not recreate the graphics device"
                );

                self.graphics_retry_at = Some(Instant::now() + GRAPHICS_RETRY);
                self.main.next_frame = NextFrame::At(Instant::now() + GRAPHICS_RETRY);
                false
            }
        }
    }
}

/// Hands `fonts` to a window, which keeps its old ones if they could not be loaded.
fn use_fonts(view: &mut View, fonts: Result<std::rc::Rc<crate::text::Fonts>>) {
    match fonts {
        Ok(fonts) => view.ctx.set_fonts(fonts),
        Err(error) => tracing::error!(
            error = &error as &dyn std::error::Error,
            "could not reload the fonts"
        ),
    }
}

fn upload_icon(renderer: &mut Renderer, icon: Icon) -> Result<Texture> {
    let mut image = ImageData::decode(icon.png())?;
    for pixel in image.pixels.as_chunks_mut::<4>().0 {
        pixel[..3].fill(255);
    }

    renderer.create_texture(&image.with_mipmaps())
}
