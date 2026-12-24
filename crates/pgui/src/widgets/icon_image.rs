//! An icon that is only looked at.

use crate::style::Icon;
use crate::ui::{Response, Sense, Ui, Widget};
use crate::{Color, Vec2};

/// A built-in icon on its own.
#[derive(Debug, Clone, Copy)]
#[must_use = "add it with `ui.add(...)`"]
pub struct IconImage {
    icon: Icon,
    size: f32,
    color: Option<Color>,
}

impl IconImage {
    /// The icon at `size`, in the dim text colour.
    pub fn new(icon: Icon, size: f32) -> Self {
        Self {
            icon,
            size,
            color: None,
        }
    }

    /// Sets another colour.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

impl Widget for IconImage {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        let response = ui.allocate(Vec2::new(self.size, self.size), Sense::DISPLAY);
        let color = self.color.unwrap_or(ui.theme().text_dim);

        ui.painter().icon(response.rect, self.icon, color);

        response
    }
}
