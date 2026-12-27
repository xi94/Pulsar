//! The state kept between frames, and the frame loop.

use std::rc::Rc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::animation::{Animator, MAX_ENTRANCE_STEP, RESUME_FRAME, STANDARD_RATE};
use crate::graphics::draw_list::TruncatedText;
use crate::graphics::{DrawList, Gradient};
use crate::input::{CursorKind, InputEvent, InputState};
use crate::style::theme::ThemeState;
use crate::style::{Style, TextStyle, Theme};
use crate::text::editor::{Clipboard, MemoryClipboard};
use crate::text::{FontSizes, Fonts, InstalledFonts};
use crate::ui::interaction::{HitEntry, Interaction};
use crate::ui::{HitSlot, Id, Layer, Memory, Response, Sense, Ui};
use crate::{Color, Rect, Vec2};

/// The longest frame step animations see, so that a slow frame does not skip most of a movement.
const MAX_FRAME_STEP: Duration = Duration::from_millis(50);

/// The answer for how long to sleep when nothing has to happen.
const NO_WAKE_UP: Duration = Duration::from_secs(3600);

/// Vertex and index capacity each layer starts with.
const LAYER_CAPACITY: (usize, usize) = (4096, 8192);

/// The platform's input for one frame.
#[derive(Debug, Clone)]
pub struct RawInput {
    /// Input events since the previous frame, in order.
    pub events: Vec<InputEvent>,

    /// The window's client area in logical pixels.
    pub screen_size: Vec2,

    /// The number of physical pixels per logical pixel.
    pub pixel_scale: f32,

    /// When the frame started.
    pub time: Instant,

    /// Whether Caps Lock is on.
    pub is_caps_lock_on: bool,

    /// The window's state.
    pub window: WindowState,
}

impl Default for RawInput {
    fn default() -> Self {
        Self {
            events: Vec::new(),
            screen_size: Vec2::new(800.0, 600.0),
            pixel_scale: 1.0,
            time: Instant::now(),
            is_caps_lock_on: false,
            window: WindowState::default(),
        }
    }
}

/// The window state widgets can react to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowState {
    /// The window fills the screen's work area.
    pub maximized: bool,

    /// The window has keyboard focus.
    pub focused: bool,

    /// The platform draws the window buttons itself (macOS traffic lights), so the app should not.
    pub native_buttons: bool,

    /// The width the native buttons take at the left of the title area, to keep clear of.
    pub native_buttons_width: f32,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            maximized: false,
            focused: true,
            native_buttons: false,
            native_buttons_width: 0.0,
        }
    }
}

/// The side of the point it was opened at that a flyout is on. It grows away from that point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FlyoutSide {
    Above,
    Below,
}

/// A request from the UI to the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewportCommand {
    /// Minimize the window.
    Minimize,

    /// Maximize the window, or restore it when it is maximized.
    ToggleMaximize,

    /// Ask to close the window. The application still gets to veto it.
    Close,

    /// Change the window title.
    SetTitle(String),
}

/// The requests of a frame to the platform, besides drawing.
#[derive(Debug, Clone, Default)]
pub struct FrameOutput {
    /// Window requests, in the order the UI made them.
    pub commands: Vec<ViewportCommand>,

    /// The pointer cursor to show.
    pub cursor: CursorKind,

    /// The time the platform may sleep before the next frame. Zero means draw again right away.
    pub repaint_after: Duration,

    /// Whether something is not in its place yet, because its size was only known once it was laid
    /// out. The picture should stay off the screen, and the next frame, which is due right away,
    /// has it right.
    pub is_provisional: bool,

    /// Where text is being typed, so that an input method can show its suggestions beside it.
    /// `None` while nothing takes such text.
    pub text_input: Option<Rect>,

    /// Whether a field kept what an input method had put together so far. The input method has to
    /// let go of that text and start on a new one.
    pub ends_composition: bool,
}

/// The search for installed fonts, which only starts once something asks for them.
enum FontScan {
    NotStarted,
    Running(JoinHandle<InstalledFonts>),
    Done(Rc<InstalledFonts>),
}

impl FontScan {
    fn poll(&mut self) -> Option<Rc<InstalledFonts>> {
        match self {
            Self::NotStarted => {
                *self = Self::Running(std::thread::spawn(InstalledFonts::scan));
                None
            }
            Self::Running(search) if !search.is_finished() => None,
            Self::Running(_) | Self::Done(_) => Some(self.wait()),
        }
    }

    fn wait(&mut self) -> Rc<InstalledFonts> {
        let found = match std::mem::replace(self, Self::NotStarted) {
            Self::NotStarted => Rc::new(InstalledFonts::scan()),
            Self::Running(search) => Rc::new(search.join().unwrap_or_else(|_| {
                tracing::error!("looking up the installed fonts failed");
                InstalledFonts::default()
            })),
            Self::Done(fonts) => fonts,
        };

        *self = Self::Done(Rc::clone(&found));
        found
    }
}

/// The state that pgui keeps between frames.
///
/// There is one context per window, and [`run`](crate::run) takes care of it. Each frame it takes
/// the input that arrived, runs the application's UI function against a fresh root [`Ui`], and
/// leaves a draw list for the renderer and a [`FrameOutput`] for the platform.
///
/// It works without a window as well, which makes an interface testable:
///
/// ```
/// use pgui::RawInput;
/// use pgui::prelude::*;
///
/// let mut ctx = Context::new();
/// let mut save = Rect::ZERO;
///
/// ctx.run(RawInput::default(), |ui| {
///     save = ui.button("Save").rect;
/// });
///
/// assert!(save.w > 0.0);
/// ```
pub struct Context {
    pub(crate) memory: Memory,
    pub(crate) input: InputState,
    pub(crate) interaction: Interaction,
    theme: ThemeState,
    style: Style,
    animator: Animator,
    fonts: Option<Rc<Fonts>>,
    font_scan: FontScan,
    clipboard: Box<dyn Clipboard>,
    layers: [DrawList; Layer::ALL.len()],
    merged: DrawList,
    screen: Rect,
    pixel_scale: f32,
    window: WindowState,

    /// The side the window opened on, if it is a flyout. What is behind it shows where nothing is
    /// drawn.
    flyout: Option<FlyoutSide>,

    output: FrameOutput,
    last_frame: Option<Instant>,

    /// Whether nothing was moving after the last frame, so the next one comes after a pause.
    was_resting: bool,

    /// Whether the last frame was kept off the screen, so that the next one is shown in any case.
    was_provisional: bool,
    started: Option<Instant>,
}

impl std::fmt::Debug for Context {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Context")
            .field("screen", &self.screen)
            .field("memory", &self.memory)
            .field("theme", &self.theme.target())
            .finish_non_exhaustive()
    }
}

impl Default for Context {
    fn default() -> Self {
        Self::new()
    }
}

impl Context {
    /// A context with the default theme and style, no fonts and an in-memory clipboard.
    pub fn new() -> Self {
        let layer = || DrawList::with_capacity(LAYER_CAPACITY.0, LAYER_CAPACITY.1);

        Self {
            memory: Memory::default(),
            input: InputState::default(),
            interaction: Interaction::default(),
            theme: ThemeState::default(),
            style: Style::default(),
            animator: Animator::default(),
            fonts: None,
            font_scan: FontScan::NotStarted,
            clipboard: Box::new(MemoryClipboard::default()),
            layers: std::array::from_fn(|_| layer()),
            merged: DrawList::with_capacity(LAYER_CAPACITY.0 * 2, LAYER_CAPACITY.1 * 2),
            screen: Rect::from_size(Vec2::new(800.0, 600.0)),
            pixel_scale: 1.0,
            window: WindowState::default(),
            flyout: None,
            output: FrameOutput::default(),
            last_frame: None,
            was_resting: true,
            was_provisional: false,
            started: None,
        }
    }

    /// A context for a flyout that belongs to the window of `main`. It has the same look, and shows
    /// what is behind it wherever it draws nothing.
    pub(crate) fn for_flyout_of(main: &Self, side: FlyoutSide) -> Self {
        let mut ctx = Self {
            flyout: Some(side),
            ..Self::new()
        };

        ctx.set_theme(*main.chosen_theme());
        ctx.follow_look_of(main);

        ctx
    }

    /// Takes over the style and theme of `main`, where they are different.
    pub(crate) fn follow_look_of(&mut self, main: &Self) {
        if self.style != main.style {
            self.style = main.style.clone();
        }

        if self.chosen_theme() != main.chosen_theme() {
            self.fade_to_theme(*main.chosen_theme());
        }
    }

    /// The side the window opened on, if it is a flyout.
    pub(crate) fn flyout_side(&self) -> Option<FlyoutSide> {
        self.flyout
    }

    // ---- The frame ------------------------------------------------------------------------------

    /// Does work between frames that may ask for the next one, such as clearing something after a
    /// while. Returns how long the platform may sleep before it has to be done again.
    pub(crate) fn update(&mut self, work: impl FnOnce(&mut Self)) -> Duration {
        work(self);
        self.animator.take_idle_wait(NO_WAKE_UP)
    }

    /// Runs one frame: folds in `raw`, calls `build` with the root [`Ui`] covering the window, and
    /// finishes the draw list. Read the result with [`Context::draw_list`].
    pub fn run(&mut self, raw: RawInput, build: impl FnOnce(&mut Ui<'_>)) -> FrameOutput {
        self.begin_frame(raw);
        {
            let screen = self.screen;
            let mut ui = Ui::root(self, screen);
            build(&mut ui);
        }

        self.end_frame()
    }

    fn begin_frame(&mut self, raw: RawInput) {
        // Whatever starts to move after a pause starts now. The pause is no part of its way.
        let longest_step = if self.was_resting {
            RESUME_FRAME
        } else {
            MAX_FRAME_STEP
        };

        let delta_seconds = self
            .last_frame
            .map_or(Duration::ZERO, |last| {
                raw.time.saturating_duration_since(last)
            })
            .min(longest_step)
            .as_secs_f32();

        self.last_frame = Some(raw.time);
        self.started.get_or_insert(raw.time);

        self.screen = Rect::from_size(raw.screen_size);
        self.pixel_scale = raw.pixel_scale;
        self.window = raw.window;

        self.animator.set_enabled(self.style.motion.enabled);
        self.animator.set_speed(self.style.motion.speed);
        self.theme.update(&self.animator, delta_seconds);

        // A click or key press often changes something after it was drawn (a button near the end
        // of the frame opens a dialog, say), so one more frame always follows to show the result.
        let acted = raw.events.iter().any(|event| {
            !matches!(
                event,
                InputEvent::PointerMove { .. } | InputEvent::PointerLeave
            )
        });

        if acted {
            self.animator.request_frame();
        }

        self.memory.begin_frame(raw.time);
        self.input.begin_frame(raw.events, raw.time, delta_seconds);
        self.input.is_caps_lock_on = raw.is_caps_lock_on;
        self.interaction.begin_frame(&mut self.input);
        crate::overlays::begin_frame(self);

        for list in &mut self.layers {
            list.clear();
            list.set_pixel_scale(self.pixel_scale);
            list.set_corner_roundness(self.style.corner_roundness);
            list.set_probe(self.input.pointer.position);
        }

        if self.flyout.is_none() {
            let window = self.theme.current().window;
            let pattern_shown = self.style.backdrop.shown;

            self.layers[Layer::Background.index()].add_backdrop(
                self.screen,
                Gradient::flat(window),
                pattern_shown,
            );
        }
    }

    fn end_frame(&mut self) -> FrameOutput {
        crate::overlays::end_frame(self);

        self.interaction.end_frame(&self.input);
        self.memory.collect_garbage();

        self.merged.clear();
        self.merged.set_pixel_scale(self.pixel_scale);
        for list in &mut self.layers {
            list.finish();
            self.merged.append(list);
        }

        self.merged.finish();

        if self
            .fonts
            .as_ref()
            .is_some_and(|fonts| fonts.needs_redraw())
        {
            self.animator.request_frame();
        }

        let mut output = std::mem::take(&mut self.output);
        output.repaint_after = self.animator.take_idle_wait(NO_WAKE_UP);
        self.was_resting = !output.repaint_after.is_zero();
        self.was_provisional = output.is_provisional;
        output
    }

    /// The draw list of the last frame, bottom layer first.
    pub fn draw_list(&self) -> &DrawList {
        &self.merged
    }

    /// The window's area in logical pixels.
    pub fn screen_rect(&self) -> Rect {
        self.screen
    }

    /// The number of physical pixels per logical pixel.
    pub fn pixel_scale(&self) -> f32 {
        self.pixel_scale
    }

    /// `value` rounded to the nearest physical pixel.
    pub fn snap(&self, value: f32) -> f32 {
        (value * self.pixel_scale).round() / self.pixel_scale
    }

    /// The window's state this frame.
    pub fn window(&self) -> WindowState {
        self.window
    }

    // ---- Platform hooks -------------------------------------------------------------------------

    /// Whether a press at `point` lands on a window drag area (a custom title bar) rather than a
    /// widget. The runtime asks while the button is going down, because moving a window must begin
    /// while it is held.
    pub fn is_window_drag_area(&self, point: Vec2) -> bool {
        self.interaction.current.moves_window(point)
    }

    /// Queues a request for the window.
    pub fn send_viewport_command(&mut self, command: ViewportCommand) {
        self.output.commands.push(command);
    }

    /// Sets the cursor for this frame. Later calls win.
    pub fn set_cursor(&mut self, cursor: CursorKind) {
        self.output.cursor = cursor;
    }

    /// Says that text is typed at `area`, so that input methods work and show their suggestions
    /// beside it. Fields for text do this themselves.
    pub fn set_text_input(&mut self, area: Rect) {
        self.output.text_input = Some(area);
    }

    /// Has the input method let go of what it has put together so far, because a field kept it.
    pub(crate) fn end_composition(&mut self) {
        self.output.ends_composition = true;
    }

    /// Installs the fonts. The runtime does this at start-up and whenever the scale or sizes
    /// change.
    pub fn set_fonts(&mut self, fonts: Rc<Fonts>) {
        self.fonts = Some(fonts);
    }

    /// The fonts, once installed.
    pub fn fonts(&self) -> Option<&Fonts> {
        self.fonts.as_deref()
    }

    /// The fonts installed on this computer, or `None` while they are being looked up.
    ///
    /// The first call starts looking on another thread, and the UI is drawn again once the list is
    /// there. [`FontPicker`](crate::widgets::FontPicker) shows it.
    pub fn installed_fonts(&mut self) -> Option<Rc<InstalledFonts>> {
        /// The interval for checking whether the list is ready.
        const CHECK_AGAIN_AFTER: Duration = Duration::from_millis(30);

        let fonts = self.font_scan.poll();
        if fonts.is_none() {
            self.request_repaint_after(CHECK_AGAIN_AFTER);
        }

        fonts
    }

    /// Like [`Context::installed_fonts`], but waits for the list.
    pub(crate) fn wait_for_installed_fonts(&mut self) -> Rc<InstalledFonts> {
        self.font_scan.wait()
    }

    /// Replaces the clipboard, normally with the system one.
    pub fn set_clipboard(&mut self, clipboard: Box<dyn Clipboard>) {
        self.clipboard = clipboard;
    }

    /// The system's clipboard.
    pub fn clipboard(&mut self) -> &mut dyn Clipboard {
        self.clipboard.as_mut()
    }

    // ---- Look -----------------------------------------------------------------------------------

    /// The current theme colours (mid-fade while switching).
    pub fn theme(&self) -> &Theme {
        self.theme.current()
    }

    /// The theme that was set last, which the colours on screen may still be fading to.
    pub fn chosen_theme(&self) -> &Theme {
        self.theme.target()
    }

    /// Switches theme instantly.
    pub fn set_theme(&mut self, theme: impl Into<Theme>) {
        self.theme.apply(theme.into());
    }

    /// Fades to another theme, either a built-in one or any other colours.
    pub fn fade_to_theme(&mut self, theme: impl Into<Theme>) {
        self.theme.fade_to(theme.into());
        self.animator.request_frame();
    }

    /// Has everything drawn in `theme` and `accent` from here on. Returns the two from before.
    pub(crate) fn swap_colors(&mut self, theme: Theme, accent: Color) -> (Theme, Color) {
        let theme = self.theme.swap_current(theme);
        let accent = std::mem::replace(&mut self.style.accent, accent);

        (theme, accent)
    }

    /// The current style: sizes, fonts, glass and motion.
    pub fn style(&self) -> &Style {
        &self.style
    }

    /// The style, to change it. Changes apply from the next widget on.
    pub fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }

    /// The colour of the window background, or none for a window that shows what is behind it.
    pub fn clear_color(&self) -> Color {
        if self.flyout.is_some() {
            Color::TRANSPARENT
        } else {
            self.theme.current().window
        }
    }

    // ---- State ----------------------------------------------------------------------------------

    /// Widget state kept between frames.
    pub fn memory(&self) -> &Memory {
        &self.memory
    }

    /// Widget state kept between frames, to change it.
    pub fn memory_mut(&mut self) -> &mut Memory {
        &mut self.memory
    }

    /// This frame's input.
    pub fn input(&self) -> &InputState {
        &self.input
    }

    /// This frame's input, to consume events.
    pub fn input_mut(&mut self) -> &mut InputState {
        &mut self.input
    }

    /// Seconds since the first frame, for endless animations such as spinners.
    pub fn seconds(&self) -> f32 {
        self.started.map_or(0.0, |started| {
            self.input
                .time
                .saturating_duration_since(started)
                .as_secs_f32()
        })
    }

    /// The animation clock and frame scheduler.
    pub fn animator(&self) -> &Animator {
        &self.animator
    }

    /// Asks for another frame right away.
    pub fn request_repaint(&self) {
        self.animator.request_frame();
    }

    /// Keeps this frame off the screen and asks for the next one, for a layout that has to know its
    /// own size first. Two frames in a row are never held back.
    pub(crate) fn hold_back_frame(&mut self) {
        self.output.is_provisional = !self.was_provisional;
        self.request_repaint();
    }

    /// Asks for a frame after `delay`.
    pub fn request_repaint_after(&self, delay: Duration) {
        self.animator.request_frame_after(delay);
    }

    /// The value [`Context::animate`] last stored for `id`, without moving it.
    pub(crate) fn animated_value(&self, id: Id) -> Option<f32> {
        self.memory.get::<AnimatedValue>(id).map(|value| value.0)
    }

    /// Eases a stored value toward `target` and returns it, asking for frames until it settles. Use
    /// it for hover fades, open and close animations and selection markers.
    ///
    /// Everything moves at the same quick pace, so the interface feels like one thing.
    ///
    /// ```
    /// use pgui::{Context, Id};
    ///
    /// let mut ctx = Context::new();
    /// let height = ctx.animate(Id::new("panel_height"), 120.0);
    /// assert_eq!(height, 120.0, "it starts where it belongs");
    /// ```
    pub fn animate(&mut self, id: Id, target: f32) -> f32 {
        self.animate_at(id, target, STANDARD_RATE)
    }

    /// [`Context::animate`] at a pace of its own, for what should not move like everything else. A
    /// progress bar that glides from one step to the next is an example. A higher `rate` is faster.
    pub fn animate_at(&mut self, id: Id, target: f32, rate: f32) -> f32 {
        let delta = self.input.delta_seconds;
        let fresh = self.memory.get::<AnimatedValue>(id).is_none();
        let value = self.memory.data_mut::<AnimatedValue>(id);

        value.0 = if fresh {
            target
        } else {
            self.animator.ease_toward(value.0, target, rate, delta)
        };

        value.0
    }

    /// Makes [`Context::animate`] start over at its target, for something that will appear anew.
    pub fn forget_animation(&mut self, id: Id) {
        self.memory.remove::<AnimatedValue>(id);
    }

    /// [`Context::animate`] toward 1 while `on` and 0 otherwise.
    pub fn animate_bool(&mut self, id: Id, on: bool) -> f32 {
        self.animate(id, if on { 1.0 } else { 0.0 })
    }

    /// Like [`Context::animate_bool`], but starting from 0 the first time, so things fade in.
    pub fn animate_in(&mut self, id: Id, on: bool) -> f32 {
        if self.memory.get::<AnimatedValue>(id).is_none() {
            self.memory.insert(id, AnimatedValue(0.0));
        }

        self.animate_bool(id, on)
    }

    /// Moves a stored value evenly toward 1 while `on` and toward 0 otherwise, taking `seconds` for
    /// the whole way at normal speed. Use it for something that is drawn or played, where
    /// [`Context::animate_bool`] would rush through the start.
    ///
    /// ```
    /// use pgui::{Context, Id};
    ///
    /// let mut ctx = Context::new();
    /// let drawn = ctx.animate_over(Id::new("signature"), true, 0.4);
    /// assert_eq!(drawn, 1.0, "it is already there the first time");
    /// ```
    pub fn animate_over(&mut self, id: Id, on: bool, seconds: f32) -> f32 {
        let target = if on { 1.0 } else { 0.0 };
        let delta = self.input.delta_seconds.min(MAX_ENTRANCE_STEP);

        let progress = match self.animated_value(id) {
            Some(value) => self.animator.step_toward(value, target, seconds, delta),
            None => target,
        };

        self.memory.insert(id, AnimatedValue(progress));
        progress
    }

    /// A value that jumps to 1 when it `starts` and fades back to 0, for flashes and shakes.
    pub fn pulse(&mut self, id: Id, starts: bool, rate: f32) -> f32 {
        let fading = self.animate_at(id, 0.0, rate);

        if starts {
            self.memory.insert(id, AnimatedValue(1.0));
            self.request_repaint();
            1.0
        } else {
            fading
        }
    }

    /// The widget with keyboard focus.
    pub fn focused(&self) -> Option<Id> {
        self.interaction.focused
    }

    /// Gives `id` keyboard focus.
    pub fn request_focus(&mut self, id: Id) {
        self.interaction.focused = Some(id);
        self.request_repaint();
    }

    /// Whether a dialog or palette is open, so shortcuts of the page under it should wait.
    pub fn is_dialog_open(&self) -> bool {
        self.interaction.is_dialog_open
    }

    /// Keeps typing away from fields under a dialog that wait for it.
    pub(crate) fn hold_keyboard(&mut self) {
        self.interaction.has_dialog = true;
    }

    /// Leaves the Tab key to widgets in the next frame, instead of moving the focus with it. Call
    /// it in every frame that wants the key.
    pub fn keep_tab(&mut self) {
        self.interaction.keeps_tab = true;
    }

    /// Takes keyboard focus away from whatever has it.
    pub fn clear_focus(&mut self) {
        self.interaction.focused = None;
    }

    /// The widget being held down.
    pub fn active(&self) -> Option<Id> {
        self.interaction.active
    }

    // ---- Text -----------------------------------------------------------------------------------

    /// The width of `text` in `style`, or an estimate before fonts are installed.
    pub fn text_width(&self, style: TextStyle, text: &str) -> f32 {
        match &self.fonts {
            Some(fonts) => crate::text::measure(style.font(fonts), text),
            None => text.chars().count() as f32 * self.estimated_size(style) * 0.55,
        }
    }

    /// The line height of `style`, or an estimate before fonts are installed.
    pub fn line_height(&self, style: TextStyle) -> f32 {
        match &self.fonts {
            Some(fonts) => style.font(fonts).line_height(),
            None => (self.estimated_size(style) * 1.3).round(),
        }
    }

    /// How many times larger than usual the text is, for boxes that hold a certain amount of it. It
    /// is 1 for smaller text as well.
    pub fn text_scale(&self) -> f32 {
        let usual = FontSizes::default().body;
        (self.style.font_sizes.body / usual).max(1.0)
    }

    /// The width of the longest word of `text`, below which it cannot be wrapped neatly.
    pub(crate) fn widest_word(&self, style: TextStyle, text: &str) -> f32 {
        text.split_whitespace()
            .map(|word| self.text_width(style, word))
            .fold(0.0, f32::max)
    }

    /// `text` broken into lines no wider than `max_width`, or all of it before fonts are installed.
    pub(crate) fn wrapped_lines(
        &self,
        style: TextStyle,
        text: &str,
        max_width: f32,
    ) -> Vec<String> {
        let Some(fonts) = &self.fonts else {
            return vec![text.to_owned()];
        };

        crate::text::wrap(style.font(fonts), text, max_width)
            .into_iter()
            .map(str::to_owned)
            .collect()
    }

    /// The size of `text` wrapped to `max_width`, up to `max_lines` lines.
    pub fn wrapped_text_size(
        &self,
        style: TextStyle,
        text: &str,
        max_width: f32,
        max_lines: usize,
    ) -> Vec2 {
        let Some(fonts) = &self.fonts else {
            let width = self.text_width(style, text).min(max_width);
            return Vec2::new(width, self.line_height(style));
        };

        let font = style.font(fonts);
        let lines = crate::text::wrap(font, text, max_width);
        let shown = &lines[..lines.len().min(max_lines)];

        let widest = shown
            .iter()
            .map(|line| crate::text::measure(font, line))
            .fold(0.0, f32::max);

        Vec2::new(widest.ceil(), font.line_height() * shown.len() as f32)
    }

    fn estimated_size(&self, style: TextStyle) -> f32 {
        let sizes = self.style.font_sizes;
        match style {
            TextStyle::Display => sizes.body * 1.7,
            TextStyle::Title | TextStyle::TitleStrong => sizes.body * 1.25,
            TextStyle::Body | TextStyle::BodyStrong => sizes.body,
            TextStyle::Secondary | TextStyle::SecondaryStrong => sizes.secondary,
            TextStyle::Caption | TextStyle::CaptionStrong => sizes.secondary - 1.0,
        }
    }

    // ---- Internals for Ui and Painter -----------------------------------------------------------

    pub(crate) fn layer_list(&mut self, layer: Layer) -> &mut DrawList {
        &mut self.layers[layer.index()]
    }

    /// Splits the context into the pieces painting needs at once.
    pub(crate) fn paint_parts(&mut self, layer: Layer) -> PaintParts<'_> {
        PaintParts {
            list: &mut self.layers[layer.index()],
            fonts: self.fonts.as_deref(),
        }
    }

    /// Registers a widget for this frame and reports what happened to it, judged against last
    /// frame's hit map. `visible` is the part of `rect` inside the clip. `slot` places the entry in
    /// an earlier-reserved spot of the stacking order.
    pub(crate) fn interact(&mut self, target: InteractTarget, slot: Option<HitSlot>) -> Response {
        let InteractTarget {
            id,
            rect,
            visible,
            sense,
            layer,
            enabled,
        } = target;
        let sense = if enabled { sense } else { Sense::HOVER };

        // The Tab key also reaches fields that are scrolled out of view, which then scroll back in.
        if !visible.is_empty() || sense.focusable {
            let entry = HitEntry {
                id,
                rect: visible,
                bounds: rect,
                sense,
                layer,
            };

            match slot {
                Some(slot) => self.interaction.current.fill(slot, entry),
                None => self.interaction.current.register(entry),
            }
        }

        let interaction = &self.interaction;
        let pointer = self.input.pointer;
        let is_active = interaction.active == Some(id);
        let released_inside = pointer.release.is_some_and(|point| visible.contains(point));

        let mut response = Response::inert(id, rect);
        response.enabled = enabled;
        response.hovered = enabled && interaction.is_hovered(id);
        response.contains_pointer = self.pointer_inside(visible, layer);
        response.pressed = interaction.pressed == Some(id);
        response.is_pointer_down_on = is_active && pointer.is_down;
        response.held_at = pointer.release.or(pointer.position).filter(|_| is_active);
        let dragged_away = sense.drag
            && pointer
                .press_origin
                .zip(pointer.release)
                .is_some_and(|(from, to)| from.distance(to) >= crate::input::state::DRAG_THRESHOLD);

        response.clicked = sense.click && is_active && released_inside && !dragged_away;
        response.double_clicked = response.clicked && interaction.active_clicks == 2;
        response.secondary_clicked = enabled && interaction.secondary == Some(id);
        response.dragged = sense.drag && is_active && pointer.is_dragging();
        response.drag_delta = if response.dragged {
            pointer.delta
        } else {
            Vec2::ZERO
        };

        response.pointer = pointer.position.filter(|_| response.hovered || is_active);
        response.has_focus = interaction.focused == Some(id);
        response.gained_focus = response.has_focus && interaction.focused_before != Some(id);
        response.lost_focus = !response.has_focus && interaction.focused_before == Some(id);

        // Text and pictures leave the cursor to what they lie on.
        let sets_cursor = !sense.passes_presses;
        if sets_cursor && (response.hovered || response.is_pointer_down_on) {
            self.output.cursor = sense.cursor;
        }

        response
    }

    /// Text that was cut short under the pointer, unless a layer above covers it.
    pub(crate) fn truncated_text_under_pointer(&self) -> Option<&TruncatedText> {
        for list in self.layers.iter().rev() {
            let found = list.truncated_text_under_probe();

            if found.is_some() || list.is_probe_covered() {
                return found;
            }
        }

        None
    }

    /// Reserves a place in the stacking order on `layer`.
    pub(crate) fn reserve_hit(&mut self, layer: Layer) -> HitSlot {
        self.interaction.current.reserve(layer)
    }

    pub(crate) fn pointer_inside(&self, rect: Rect, layer: Layer) -> bool {
        let Some(position) = self.input.pointer.position else {
            return false;
        };

        rect.contains(position)
            && self
                .interaction
                .hovered_layer
                .is_none_or(|top| top <= layer)
    }
}

/// The borrowed pieces of a [`Context`] that drawing needs together.
pub(crate) struct PaintParts<'a> {
    pub list: &'a mut DrawList,
    pub fonts: Option<&'a Fonts>,
}

#[derive(Debug, Clone, Copy, Default)]
struct AnimatedValue(f32);

/// A widget asking to be registered and judged this frame.
#[derive(Debug, Clone, Copy)]
pub(crate) struct InteractTarget {
    pub id: Id,
    pub rect: Rect,
    pub visible: Rect,
    pub sense: Sense,
    pub layer: Layer,
    pub enabled: bool,
}
