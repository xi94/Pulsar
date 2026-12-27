//! A thin line between two things.

use crate::Vec2;
use crate::ui::visuals::HAIR;
use crate::ui::{Response, Sense, Ui, Widget};

/// A hairline across the layout's cross axis, with space around it.
#[derive(Debug, Clone, Copy)]
#[must_use = "add it with `ui.add(...)`"]
pub struct Separator {
    spacing: f32,
    strength: f32,
}

impl Default for Separator {
    fn default() -> Self {
        Self {
            spacing: 6.0,
            strength: HAIR,
        }
    }
}

impl Separator {
    /// Sets the total space the separator takes along the main axis.
    pub fn spacing(mut self, spacing: f32) -> Self {
        self.spacing = spacing;
        self
    }

    /// Sets how strongly the line shows, as a share of the text colour.
    pub fn strength(mut self, strength: f32) -> Self {
        self.strength = strength;
        self
    }
}

impl Widget for Separator {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        let horizontal_layout = ui.layout().direction.is_horizontal();
        let available = ui.available_size();
        let size = if horizontal_layout {
            Vec2::new(self.spacing, available.y)
        } else {
            Vec2::new(available.x, self.spacing)
        };

        let response = ui.allocate(size, Sense::DISPLAY);
        let rect = response.rect;
        let color = ui.theme().tint(self.strength);

        let mut painter = ui.painter();
        if horizontal_layout {
            painter.vline(rect.center().x, rect.y, rect.bottom(), color);
        } else {
            painter.hline(rect.x, rect.right(), rect.center().y, color);
        }

        response
    }
}

impl Ui<'_> {
    /// A hairline separator.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # fn show(ui: &mut Ui<'_>) {
    /// ui.label("Above");
    /// ui.separator();
    /// ui.label("Below");
    /// # }
    /// ```
    pub fn separator(&mut self) -> Response {
        self.add(Separator::default())
    }
}
