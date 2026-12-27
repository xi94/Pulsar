//! The fixed buttons above and below a rail.

use super::{BACKING, REGULAR, SMALL, Size, paint_marker};
use crate::animation::STANDARD_RATE;
use crate::graphics::{Texture, UvRect};
use crate::overlays::tooltip_beside;
use crate::style::Icon;
use crate::ui::visuals::{LIFT, LIFT_STRONG};
use crate::ui::{Id, Painter, Response, Sense, Ui, Widget};
use crate::widgets::TextTone;
use crate::widgets::progress::busy_turn;
use crate::{Color, Rect, Vec2};

/// The presence that a leaving sign counts as gone at.
const HIDDEN: f32 = 0.01;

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
    id_salt: Id,
    glyph: Glyph,
    name: String,
    chosen: f32,
    size: Size,
    tone: Tone,
    is_busy: bool,
    highlighted: Option<bool>,
    status: Option<RailStatus>,
    hint: Option<String>,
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
    #[track_caller]
    pub fn new(icon: Icon, name: impl Into<String>) -> Self {
        Self::with_glyph(Glyph::Icon(icon), name.into())
    }

    /// A button with the application's own mark, drawn in the accent colour. The picture should be
    /// white. It stays empty while the mark is still loading.
    #[track_caller]
    pub fn mark(mark: Option<Texture>, name: impl Into<String>) -> Self {
        Self::with_glyph(Glyph::Mark(mark), name.into())
    }

    #[track_caller]
    fn with_glyph(glyph: Glyph, name: String) -> Self {
        Self {
            id_salt: Id::of_caller(),
            glyph,
            name,
            chosen: 0.0,
            size: REGULAR,
            tone: Tone::Plain,
            is_busy: false,
            highlighted: None,
            status: None,
            hint: None,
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

    /// Shows `status` in place of the button's own icon. One makes way for the other by itself.
    ///
    /// ```
    /// use pgui::prelude::*;
    ///
    /// fn app_button(ui: &mut Ui<'_>, mark: Option<Texture>, is_syncing: bool) {
    ///     let syncing = RailStatus::new(Icon::Sync, TextTone::Accent).turning();
    ///     let status = is_syncing.then_some(syncing);
    ///
    ///     ui.add(RailButton::mark(mark, "Menu").status(status));
    /// }
    /// ```
    pub fn status(mut self, status: Option<RailStatus>) -> Self {
        self.status = status;
        self
    }

    /// Shows `hint` in the tooltip in place of the button's name.
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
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

/// A sign that a [`RailButton`] shows for a while in place of its own icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use = "give it to a button with `.status(...)`"]
pub struct RailStatus {
    icon: Icon,
    tone: TextTone,
    is_turning: bool,
}

impl RailStatus {
    /// An `icon` in the colour of `tone`.
    pub fn new(icon: Icon, tone: TextTone) -> Self {
        Self {
            icon,
            tone,
            is_turning: false,
        }
    }

    /// Keeps the icon turning, while something is going on.
    pub fn turning(mut self) -> Self {
        self.is_turning = true;
        self
    }

    /// Draws the sign. A check mark is drawn with a pen, as far as it is `present`.
    fn paint(self, painter: &mut Painter<'_>, area: Rect, turns: f32, present: f32, ink: Color) {
        if self.icon == Icon::Check {
            painter.check_drawn(area, present, ink);
        } else {
            painter.rotated_icon(area, self.icon, turns, ink);
        }
    }
}

/// The sign on a button, which leaves before another one comes.
#[derive(Debug, Clone, Copy)]
struct ShownStatus {
    status: Option<RailStatus>,

    /// Its visibility, from 0 to 1.
    present: f32,
}

impl ShownStatus {
    /// Moves on towards `wanted`, and returns what to show in this frame.
    fn follow(ui: &mut Ui<'_>, id: Id, wanted: Option<RailStatus>) -> Self {
        /// One leaves and the other comes in the time that everything else takes.
        const RATE: f32 = STANDARD_RATE * 2.0;

        let settled = Self {
            status: wanted,
            present: 1.0,
        };

        let mut shown = ui.ctx().memory().get::<Self>(id).unwrap_or(settled);
        let is_leaving = shown.status != wanted;
        let target = if is_leaving { 0.0 } else { 1.0 };
        let delta = ui.input().delta_seconds;

        shown.present = ui
            .ctx()
            .animator()
            .ease_toward(shown.present, target, RATE, delta);

        if is_leaving && shown.present <= HIDDEN {
            shown.status = wanted;
            shown.present = 0.0;
            ui.ctx().request_repaint();
        }

        ui.ctx_mut().memory_mut().insert(id, shown);
        shown
    }
}

impl Widget for RailButton {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        const MARK: f32 = 22.0;
        const DANGER_LIFT: f32 = 0.1;

        let size = self.size;
        let id = ui.widget_id("rail_button", self.id_salt);
        let row = ui.allocate_space(Vec2::new(ui.available_width(), size.button.y));
        let tile = row.centered(size.button.x, size.button.y);
        let response = ui.interact(tile, id, Sense::CLICK);

        let is_lit = self.highlighted.unwrap_or(response.hovered);
        let hover = ui.ctx_mut().animate_bool(id, is_lit) * (1.0 - self.chosen);

        let shown = ShownStatus::follow(ui, id.with("status"), self.status);
        let is_turning = shown
            .status
            .map_or(self.is_busy, |status| status.is_turning);

        let turns = busy_turn(ui, id.with("turn"), is_turning);
        let status_ink = shown.status.map(|status| status.tone.color(ui));

        let mut painter = ui.painter();
        let theme = *painter.theme();
        let accent = painter.accent();

        let face = match self.tone {
            Tone::Destructive => theme.error.faded_by(DANGER_LIFT * hover),
            Tone::Plain | Tone::Accented => theme.tint(LIFT * hover + LIFT_STRONG * self.chosen),
        };

        painter.rect(tile, size.radius, face);
        paint_marker(&mut painter, row, self.chosen, accent);

        painter.faded(shown.present, |painter| match self.glyph {
            _ if let Some((status, ink)) = shown.status.zip(status_ink) => {
                let area = tile.centered(size.icon, size.icon);
                status.paint(painter, area, turns, shown.present, ink);
            }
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
        });

        tooltip_beside(ui, &response, self.hint.as_ref().unwrap_or(&self.name));
        response
    }
}
