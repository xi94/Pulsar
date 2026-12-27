//! [`Flyout`]: a small window that opens outside of the application's own.

use std::rc::Rc;
use std::time::{Duration, Instant};

use super::schedule::NextFrame;
use super::view::{View, surface_target};
use crate::input::{InputEvent, Key};
use crate::platform::{
    EventLoopContext, Placement, Screen, ScreenRect, SystemClipboard, WindowKind, WindowOptions,
};
use crate::render::Renderer;
use crate::text::Fonts;
use crate::ui::{Context, FlyoutSide, Ui};
use crate::{Error, Result, Vec2};

/// Notices come back in front of other windows that stay on top this often.
const RAISE_INTERVAL: Duration = Duration::from_millis(500);

/// The interval at which a menu without the focus looks for clicks elsewhere.
const WATCH_INTERVAL: Duration = Duration::from_millis(50);

/// A small window without a frame that opens outside of the application's own.
///
/// Typical uses are the menu of a tray icon and a notice in the corner of the screen. It works
/// while the application's window is hidden.
///
/// Open one with [`AppContext::open_flyout`](crate::AppContext::open_flyout). From then on
/// [`App::flyout_ui`](crate::App::flyout_ui) shows what is in it, normally inside of a
/// [`FlyoutPanel`](crate::containers::FlyoutPanel).
///
/// ```no_run
/// use pgui::prelude::*;
/// use pgui::tray::TrayEvent;
/// use pgui::Flyout;
///
/// const TRAY_MENU: &str = "tray menu";
///
/// struct Notes;
///
/// impl App for Notes {
///     fn ui(&mut self, _ui: &mut Ui<'_>, _app: &mut AppContext<'_>) {}
///
///     fn on_tray(&mut self, event: TrayEvent, _ctx: &mut Context, app: &mut AppContext<'_>) {
///         if let TrayEvent::MenuRequested(icon) = event {
///             app.open_flyout(Flyout::menu(TRAY_MENU, icon, Vec2::new(220.0, 300.0)));
///         }
///     }
///
///     fn flyout_ui(&mut self, _name: &'static str, ui: &mut Ui<'_>, app: &mut AppContext<'_>) {
///         FlyoutPanel::new().show(ui, |ui| {
///             if ui.button("Quit").clicked() {
///                 app.exit();
///             }
///
///             ui.min_rect().h
///         });
///     }
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flyout {
    name: &'static str,
    place: Place,
    size: Vec2,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Place {
    Menu(ScreenRect),
    Notice,
}

impl Flyout {
    /// The room around the contents for their shadow.
    pub(crate) const SHADOW_MARGIN: f32 = 16.0;

    /// A menu above or below something on the screen, such as the icon in the tray. It takes the
    /// keyboard focus and closes when it loses it.
    ///
    /// `size` is the most that it can take up, and grows with large text. Clicks beside what it
    /// shows go through to whatever is there.
    pub fn menu(name: &'static str, beside: ScreenRect, size: Vec2) -> Self {
        Self {
            name,
            place: Place::Menu(beside),
            size,
        }
    }

    /// A notice of up to `size`, or more with large text, in the bottom right corner of the main
    /// display. It stays in front of everything and never takes the focus from what the user is
    /// doing.
    pub fn notice(name: &'static str, size: Vec2) -> Self {
        Self {
            name,
            place: Place::Notice,
            size,
        }
    }

    /// The name that [`App::flyout_ui`](crate::App::flyout_ui) gets.
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// The same flyout for text that is `scale` times larger than usual.
    fn for_text(self, scale: f32) -> Self {
        Self {
            size: Vec2::new((self.size.x * scale).round(), (self.size.y * scale).round()),
            ..self
        }
    }

    fn is_menu(&self) -> bool {
        matches!(self.place, Place::Menu(_))
    }

    /// Finds the display it opens on and its place there.
    fn placement(&self, cx: &EventLoopContext<'_>) -> Option<(Screen, Placement)> {
        match self.place {
            Place::Menu(beside) => {
                let screen = cx.screen_at(beside.center())?;
                Some((screen, screen.place_menu(beside, self.size)))
            }
            Place::Notice => {
                let screen = cx.main_screen()?;
                Some((screen, screen.place_notice(self.size)))
            }
        }
    }
}

/// A flyout that is open.
pub(super) struct FlyoutWindow {
    flyout: Flyout,
    pub(super) view: View,

    /// Whether a menu got the focus. It closes when it loses it again.
    had_focus: bool,

    /// When to look after it again, apart from drawing it.
    next_check: Instant,

    /// The part of the window that takes clicks.
    limits: Option<ScreenRect>,
}

impl FlyoutWindow {
    /// Opens the window without showing it yet.
    pub(super) fn open(
        cx: &mut EventLoopContext<'_>,
        flyout: Flyout,
        main: &View,
        renderer: &mut Renderer,
    ) -> Result<Self> {
        let flyout = flyout.for_text(main.ctx.text_scale());
        let (screen, placement) = flyout.placement(cx).ok_or(Error::NoDisplay)?;

        let margin = screen.to_physical(Flyout::SHADOW_MARGIN);
        let window = cx.create_window(&WindowOptions {
            kind: WindowKind::Flyout {
                takes_focus: flyout.is_menu(),
            },
            area: Some(placement.area.outset(margin)),
            is_composited: renderer.composites_transparent_windows(),
            ..WindowOptions::default()
        })?;

        if main.window.is_hidden_from_capture() {
            window.set_hidden_from_capture(true);
        }

        let surface = renderer.open_surface(surface_target(&window, true))?;
        let side = if placement.opens_upwards {
            FlyoutSide::Above
        } else {
            FlyoutSide::Below
        };

        let mut ctx = Context::for_flyout_of(&main.ctx, side);
        ctx.set_clipboard(Box::new(SystemClipboard::new()));

        Ok(Self {
            flyout,
            view: View::new(window, surface, ctx),
            had_focus: false,
            next_check: Instant::now(),
            limits: None,
        })
    }

    pub(super) fn name(&self) -> &'static str {
        self.flyout.name
    }

    /// Follows the keyboard focus. Returns whether the menu lost it, and should close.
    pub(super) fn lost_focus(&mut self, is_focused: bool) -> bool {
        let had_focus = std::mem::replace(&mut self.had_focus, is_focused);
        self.flyout.is_menu() && had_focus && !is_focused
    }

    /// Whether Escape was pressed and nothing in the menu had a use for it.
    pub(super) fn is_dismissed(&self) -> bool {
        self.flyout.is_menu() && self.view.ctx.input().key_pressed(Key::Escape)
    }

    /// Runs `build` once to measure and once to draw, and then shows the window.
    pub(super) fn show(
        &mut self,
        renderer: &mut Renderer,
        main: &View,
        fonts: Rc<Fonts>,
        mut build: impl FnMut(&mut Ui<'_>, &mut Renderer),
    ) {
        self.view.ctx.set_fonts(fonts);
        self.view.sync_fonts(renderer);

        // Containers only know how large their contents are after they have shown them once.
        let raw = self.view.take_input(Instant::now());
        self.view
            .ctx
            .run(raw, |ui| build(&mut inside(ui), renderer));

        self.frame(renderer, main, build);
        self.view.window.show();
    }

    /// Runs `build` for one frame, and draws it. Returns whether the user did more than move the
    /// pointer.
    pub(super) fn frame(
        &mut self,
        renderer: &mut Renderer,
        main: &View,
        build: impl FnOnce(&mut Ui<'_>, &mut Renderer),
    ) -> bool {
        let now = Instant::now();
        let view = &mut self.view;

        view.next_frame = NextFrame::Idle;
        view.ctx.follow_look_of(&main.ctx);
        view.sync_fonts(renderer);

        let raw = view.take_input(now);
        let acted = raw.events.iter().any(|event| {
            !matches!(
                event,
                InputEvent::PointerMove { .. } | InputEvent::PointerLeave
            )
        });

        let output = view.ctx.run(raw, |ui| build(&mut inside(ui), renderer));

        view.sync_fonts(renderer);
        view.follow_text_input(&output);
        view.window.set_cursor(output.cursor);
        view.next_frame = NextFrame::after(output.repaint_after, now).min_with(view.next_frame);

        self.let_clicks_through();
        self.view.present(renderer, None, false);

        acted
    }

    /// Leaves the clicks beside what was drawn to the windows behind.
    fn let_clicks_through(&mut self) {
        let drawn = self.view.ctx.draw_list().bounds().unwrap_or_default();
        let scale = self.view.window.scale_factor();

        let limits = ScreenRect {
            left: (drawn.x * scale).floor() as i32,
            top: (drawn.y * scale).floor() as i32,
            right: (drawn.right() * scale).ceil() as i32,
            bottom: (drawn.bottom() * scale).ceil() as i32,
        };

        if self.limits.replace(limits) != Some(limits) {
            self.view.window.limit_to(limits);
        }
    }

    /// Looks after the window between frames. Returns whether it should close.
    pub(super) fn check(&mut self) -> bool {
        if Instant::now() < self.next_check {
            return false;
        }

        if !self.flyout.is_menu() {
            self.next_check = Instant::now() + RAISE_INTERVAL;
            self.view.window.raise();
            return false;
        }

        // Windows does not always let a menu have the focus, and then it never loses it either.
        self.next_check = Instant::now() + WATCH_INTERVAL;
        !self.had_focus && self.view.window.is_pressed_elsewhere()
    }

    /// When the window needs something next.
    pub(super) fn next_wake(&self) -> NextFrame {
        // A frame that is due arrives as an event, so there is nothing to wake up for.
        let next_frame = match self.view.next_frame {
            NextFrame::Now => NextFrame::Idle,
            later => later,
        };

        if self.flyout.is_menu() && self.had_focus {
            next_frame
        } else {
            next_frame.min_with(NextFrame::At(self.next_check))
        }
    }
}

/// The part of the window that the contents may use. Their shadow falls on the rest.
fn inside<'a>(ui: &'a mut Ui<'_>) -> Ui<'a> {
    let area = ui.max_rect().inset(Flyout::SHADOW_MARGIN);
    let layout = ui.layout();

    ui.child(area, layout)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn larger_text_makes_it_larger() {
        let notice = Flyout::notice("test", Vec2::new(300.0, 181.0));

        assert_eq!(notice.for_text(1.0), notice);
        assert_eq!(notice.for_text(1.5).size, Vec2::new(450.0, 272.0));
    }
}
