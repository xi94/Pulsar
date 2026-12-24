//! The fixed buttons above and below a rail.

use super::{BACKING, REGULAR, SMALL, Size, paint_marker};
use crate::Vec2;
use crate::graphics::{Texture, UvRect};
use crate::overlays::tooltip_beside;
use crate::style::Icon;
use crate::style::visuals::{LIFT, LIFT_STRONG};
use crate::ui::{Response, Sense, Ui, Widget};
use crate::widgets::progress::busy_turn;

/// A tile with an icon, for the fixed buttons above and below a [`Rail`](super::Rail).
///
/// ```
/// use pgui::prelude::*;
///
/// fn settings_button(ui: &mut Ui<'_>, is_open: &mut bool) {
///     let button = RailButton::new(Icon::Settings, "Settings").chosen(*is_open);
///
///     if ui.add(button).clicked() {
///         *is_open = !*is_open;
///     }
/// }
/// ```
#[derive(Debug, Clone)]
#[must_use = "add it with `ui.add(...)`"]
pub struct RailButton {
    glyph: Glyph,
    name: String,
    chosen: f32,
    size: Size,
    tone: Tone,
    is_busy: bool,
    highlighted: Option<bool>,
}

/// The meaning of a button's colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tone {
    Plain,
    Accented,
    Destructive,
}

#[derive(Debug, Clone, Copy)]
enum Glyph {
    Icon(Icon),
    Mark(Option<Texture>),
}

impl RailButton {
    /// A button named by a tooltip beside it.
    pub fn new(icon: Icon, name: impl Into<String>) -> Self {
        Self::with_glyph(Glyph::Icon(icon), name.into())
    }

    /// A button with the application's own mark, drawn in the accent colour. The picture should be
    /// white. It stays empty while the mark is still loading.
    pub fn mark(mark: Option<Texture>, name: impl Into<String>) -> Self {
        Self::with_glyph(Glyph::Mark(mark), name.into())
    }

    fn with_glyph(glyph: Glyph, name: String) -> Self {
        Self {
            glyph,
            name,
            chosen: 0.0,
            size: REGULAR,
            tone: Tone::Plain,
            is_busy: false,
            highlighted: None,
        }
    }

    /// A smaller button, for a [`Rail::small`](super::Rail::small).
    pub fn small(mut self) -> Self {
        self.size = SMALL;
        self
    }

    /// Shows the icon in the accent colour, for something new.
    pub fn accented(mut self) -> Self {
        self.tone = Tone::Accented;
        self
    }

    /// Turns red under the pointer, for a button that ends or removes something.
    pub fn destructive(mut self) -> Self {
        self.tone = Tone::Destructive;
        self
    }

    /// Spins the icon while `is_busy`.
    pub fn busy(mut self, is_busy: bool) -> Self {
        self.is_busy = is_busy;
        self
    }

    /// Whether the button is lit, instead of lighting up under the pointer. For a rail that the
    /// arrow keys move through as well.
    pub fn highlighted(mut self, highlighted: bool) -> Self {
        self.highlighted = Some(highlighted);
        self
    }

    /// Marks the button as the current page.
    pub fn chosen(self, chosen: bool) -> Self {
        self.chosen_by(if chosen { 1.0 } else { 0.0 })
    }

    /// Marks the button by an `amount` from 0 to 1, for a marker that follows a page fading in.
    pub fn chosen_by(mut self, amount: f32) -> Self {
        self.chosen = amount;
        self
    }
}

impl Widget for RailButton {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        const MARK: f32 = 22.0;
        const DANGER_LIFT: f32 = 0.1;

        let size = self.size;
        let id = ui.make_id(("rail_button", &self.name));
        let row = ui.allocate_space(Vec2::new(ui.available_width(), size.button.y));
        let tile = row.centered(size.button.x, size.button.y);
        let response = ui.interact(tile, id, Sense::CLICK);

        let is_lit = self.highlighted.unwrap_or(response.hovered);
        let hover = ui.ctx_mut().animate_bool(id, is_lit) * (1.0 - self.chosen);
        let turns = busy_turn(ui, id.with("turn"), self.is_busy);

        let mut painter = ui.painter();
        let theme = *painter.theme();
        let accent = painter.accent();

        let face = match self.tone {
            Tone::Destructive => theme.error.faded_by(DANGER_LIFT * hover),
            Tone::Plain | Tone::Accented => theme.tint(LIFT * hover + LIFT_STRONG * self.chosen),
        };

        painter.rect(tile, size.radius, face);
        paint_marker(&mut painter, row, self.chosen, accent);

        match self.glyph {
            Glyph::Icon(icon) => {
                let lit = hover.max(self.chosen);
                let ink = match self.tone {
                    Tone::Plain => theme.text_dim.mix(theme.text, lit),
                    Tone::Accented => accent,
                    Tone::Destructive => theme.text_dim.mix(theme.error, lit),
                };

                painter.rotated_icon(tile.centered(size.icon, size.icon), icon, turns, ink);
            }
            Glyph::Mark(Some(mark)) => {
                let area = tile.centered(MARK, MARK);

                painter.glow_backing(area, mark.id, BACKING, UvRect::FULL);
                painter.image(area, mark.id, accent, 0.0, UvRect::FULL);
            }
            Glyph::Mark(None) => {}
        }

        tooltip_beside(ui, &response, &self.name);
        response
    }
}
