//! Custom window chrome: the minimize, maximize and close buttons and title-bar drag areas.
//!
//! Windows without a system title bar draw these themselves. On macOS the platform keeps its own
//! traffic-light buttons, so [`WindowControls`] takes no space there and draws nothing.

use crate::style::Icon;
use crate::ui::{Layout, Painter, Response, Sense, Ui, ViewportCommand, Widget};
use crate::{Color, Rect, Vec2};

pub const WINDOW_BUTTON: Vec2 = Vec2::new(44.0, 34.0);

const ICON_SIZE: f32 = 16.0;
const MAXIMIZE_SIZE: f32 = 10.0;
const HOVER_ALPHA: u8 = 18;

/// The red Windows uses for a hovered close button.
const CLOSE_RED: Color = Color::rgb(232, 17, 35);

/// Minimize, maximize and close buttons, laid out from the right edge of the space left.
///
/// ```
/// use pgui::prelude::*;
///
/// fn title_bar(ui: &mut Ui<'_>) {
///     let bar = ui.cut(Side::Top, 34.0);
///     ui.window_drag_area(bar);
///
///     ui.scope_at(bar, Layout::right_to_left(), |ui| ui.add(WindowControls::default()));
/// }
/// ```
#[derive(Debug, Clone, Copy, Default)]
#[must_use = "add it with `ui.add(...)`"]
pub struct WindowControls {
    hide_maximize: bool,
}

impl WindowControls {
    /// Leaves out the maximize button, for windows that cannot be resized.
    pub fn without_maximize(mut self) -> Self {
        self.hide_maximize = true;
        self
    }

    /// The width the buttons take, or zero where the platform draws its own.
    pub fn width(ui: &Ui<'_>) -> f32 {
        if ui.ctx().window().native_buttons {
            0.0
        } else {
            WINDOW_BUTTON.x * 3.0
        }
    }

    fn buttons(self) -> &'static [WindowButton] {
        use WindowButton::{Close, Maximize, Minimize};

        if self.hide_maximize {
            &[Close, Minimize]
        } else {
            &[Close, Maximize, Minimize]
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum WindowButton {
    Minimize,
    Maximize,
    Close,
}

impl WindowButton {
    fn command(self) -> ViewportCommand {
        match self {
            Self::Minimize => ViewportCommand::Minimize,
            Self::Maximize => ViewportCommand::ToggleMaximize,
            Self::Close => ViewportCommand::Close,
        }
    }

    fn paint(self, painter: &mut Painter<'_>, rect: Rect, hover: f32, is_maximized: bool) {
        let text = painter.theme().text;

        let highlight = match self {
            Self::Close => CLOSE_RED,
            Self::Minimize | Self::Maximize => text.with_alpha(HOVER_ALPHA),
        };

        painter.rect(rect, 0.0, highlight.faded_by(hover));

        let icon = rect.centered(ICON_SIZE, ICON_SIZE);
        let outline = rect.centered(MAXIMIZE_SIZE, MAXIMIZE_SIZE);

        match self {
            Self::Minimize => painter.icon(icon, Icon::Minimize, text),
            Self::Maximize if is_maximized => painter.restore_glyph(outline, text),
            Self::Maximize => painter.maximize_glyph(outline, text),
            Self::Close => painter.icon(icon, Icon::Close, text.mix(Color::WHITE, hover)),
        }
    }
}

impl Widget for WindowControls {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        let window = ui.ctx().window();
        let id = ui.make_id("window_controls");

        if window.native_buttons {
            return Response::inert(id, Rect::new(ui.cursor().x, ui.cursor().y, 0.0, 0.0));
        }

        let buttons = self.buttons();
        let width = WINDOW_BUTTON.x * buttons.len() as f32;
        let area = ui.allocate_space(Vec2::new(width, WINDOW_BUTTON.y));

        ui.scope_at(area, Layout::right_to_left().with_spacing(0.0), |ui| {
            for &button in buttons {
                let button_id = id.with(button);
                let response = ui.allocate_with_id(button_id, WINDOW_BUTTON, Sense::CLICK);
                let hover = ui.ctx_mut().animate_bool(button_id, response.hovered);

                button.paint(&mut ui.painter(), response.rect, hover, window.maximized);

                if response.clicked() {
                    ui.ctx_mut().send_viewport_command(button.command());
                }
            }
        });

        Response::inert(id, area)
    }
}

impl Ui<'_> {
    /// Marks `rect` as a place where pressing and dragging moves the window, and double-clicking
    /// maximizes it. Widgets added afterwards on top of it still get their clicks.
    pub fn window_drag_area(&mut self, rect: Rect) -> Response {
        let id = self.make_id(("window_drag", rect.x.to_bits(), rect.y.to_bits()));
        self.interact(rect, id, Sense::WINDOW_DRAG)
    }
}
