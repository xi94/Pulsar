//! The strip at the top of a window with its title and buttons.

use crate::style::TextStyle;
use crate::ui::{Align2, Layer, Layout, Side, Ui};
use crate::widgets::{WINDOW_BUTTON, WindowControls};
use crate::{Color, Rect};

const PADDING: f32 = 12.0;

/// The strip at the top of a window with its title and buttons, by which the window can be moved.
///
/// [`run`](crate::run) adds one by itself. An application that wants another at its top leaves it
/// out with [`AppOptions::without_title_bar`](crate::AppOptions::without_title_bar), and shows this
/// or something of its own:
///
/// ```
/// use pgui::prelude::*;
///
/// fn window(ui: &mut Ui<'_>, document: &str) {
///     TitleBar::new(format!("{document} - Notes")).show(ui);
///     CentralPanel::default().show(ui, |ui| ui.heading(document));
/// }
/// ```
#[derive(Debug, Clone)]
#[must_use = "show it with `.show(ui)`"]
pub struct TitleBar {
    title: String,
    controls: WindowControls,
}

impl TitleBar {
    /// The height of the strip.
    pub const HEIGHT: f32 = WINDOW_BUTTON.y;

    /// A bar with `title` in it.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            controls: WindowControls::default(),
        }
    }

    /// Leaves out the maximize button, for windows that cannot be resized.
    pub fn without_maximize(mut self) -> Self {
        self.controls = self.controls.without_maximize();
        self
    }

    pub(crate) fn set_title(&mut self, title: String) {
        self.title = title;
    }

    /// Cuts the bar off the top of `ui` and shows it.
    pub fn show(&self, ui: &mut Ui<'_>) {
        let bar = ui.cut(Side::Top, Self::HEIGHT);
        ui.window_drag_area(bar);
        self.show_title(ui, bar);

        let id = ui.make_id("title_bar");
        ui.on_layer(Layer::TitleBar, id, bar, |ui| {
            ui.with_layout(Layout::right_to_left().with_spacing(0.0), |ui| {
                ui.add(self.controls);
            });
        });
    }

    fn show_title(&self, ui: &mut Ui<'_>, bar: Rect) {
        let window = ui.ctx().window();
        let ink = title_color(ui, window.focused);

        // macOS has its buttons at the left, and the title in the middle.
        let (area, align) = if window.native_buttons {
            let area = bar.inset_xy(window.native_buttons_width + PADDING, 0.0);
            (area, Align2::CENTER)
        } else {
            let mut area = bar.inset_xy(PADDING, 0.0);
            area.split_right(self.controls.width());
            (area, Align2::LEFT_CENTER)
        };

        let style = TextStyle::Secondary;
        ui.painter().text_in(area, align, style, &self.title, ink);
    }
}

/// The title steps back while another window is in use, as those of the system do.
fn title_color(ui: &Ui<'_>, is_focused: bool) -> Color {
    let theme = ui.theme();

    if is_focused {
        theme.text
    } else {
        theme.text_faint
    }
}
