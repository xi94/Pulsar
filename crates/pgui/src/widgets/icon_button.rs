//! Square buttons that show only an icon.

use crate::overlays::tooltip;
use crate::style::Icon;
use crate::style::theme::hovered;
use crate::ui::visuals::LIFT_STRONG;
use crate::ui::{Id, Painter, Response, Sense, Ui, Widget};
use crate::widgets::button::{ButtonKind, SurfaceLook, paint_surface};
use crate::widgets::progress::busy_turn;
use crate::{Color, Rect, Vec2};

/// A square button that shows only an icon.
///
/// Always give it a tooltip, since nothing else says what it does:
///
/// ```
/// use pgui::prelude::*;
///
/// fn sync_button(ui: &mut Ui<'_>, is_syncing: bool) -> bool {
///     let sync = IconButton::new(Icon::Sync)
///         .busy(is_syncing)
///         .tooltip("Update ranks");
///
///     ui.add(sync).clicked()
/// }
/// ```
#[derive(Debug, Clone)]
#[must_use = "add it with `ui.add(...)`"]
pub struct IconButton {
    icon: Icon,
    kind: ButtonKind,
    size: Option<f32>,
    icon_size: Option<f32>,
    radius: Option<f32>,
    tooltip: Option<String>,
    selected: bool,
    enabled: bool,
    busy: bool,
    tint: Option<Color>,
    fill: Option<Color>,
    turned: f32,
    keeps_focus: bool,
    id_salt: Id,
}

impl IconButton {
    /// A ghost icon button: no surface until hovered.
    #[track_caller]
    pub fn new(icon: Icon) -> Self {
        Self {
            icon,
            kind: ButtonKind::Ghost,
            size: None,
            icon_size: None,
            radius: None,
            tooltip: None,
            selected: false,
            enabled: true,
            busy: false,
            tint: None,
            fill: None,
            turned: 0.0,
            keeps_focus: false,
            id_salt: Id::of_caller(),
        }
    }

    /// Sets how prominent the button is.
    pub fn kind(mut self, kind: ButtonKind) -> Self {
        self.kind = kind;
        self
    }

    /// Sets the button's side length (the style's tool button size by default).
    pub fn size(mut self, size: f32) -> Self {
        self.size = Some(size);
        self
    }

    /// Sets the icon's size.
    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = Some(size);
        self
    }

    /// Sets the designed corner radius.
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = Some(radius);
        self
    }

    /// Shows `text` when the pointer rests on the button.
    pub fn tooltip(mut self, text: impl Into<String>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    /// Shows the button as chosen.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Turns the button off when `enabled` is false.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Spins the icon in the accent colour while `busy`. It finishes its last turn afterwards.
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    /// The colour of the resting icon, instead of the kind's text colour. It still brightens to the
    /// text colour under the pointer.
    pub fn tint(mut self, color: Color) -> Self {
        self.tint = Some(color);
        self
    }

    /// Fills the button with `color`, brighter under the pointer.
    pub fn fill(mut self, color: Color) -> Self {
        self.fill = Some(color);
        self
    }

    /// Turns the icon by `turns` full turns, such as a half to point an arrow the other way.
    pub fn turned(mut self, turns: f32) -> Self {
        self.turned = turns;
        self
    }

    /// Leaves the keyboard with the field that has it, for buttons inside or beside a text field.
    pub fn keeps_focus(mut self) -> Self {
        self.keeps_focus = true;
        self
    }

    /// Ties the button to `salt` instead of its place in the code, so it stays the same one when it moves
    /// in a list.
    pub fn id_salt(mut self, salt: impl std::hash::Hash) -> Self {
        self.id_salt = Id::new(salt);
        self
    }
}

impl IconButton {
    /// Draws what is behind the icon, and returns the colour of the icon.
    fn paint_surface(
        &self,
        painter: &mut Painter<'_>,
        rect: Rect,
        radius: f32,
        hover: f32,
        selected: f32,
    ) -> Color {
        let theme = *painter.theme();

        if let Some(fill) = self.fill {
            painter.rect(rect, radius, fill.mix(hovered(fill), hover));
            return theme.contrasting_text(fill);
        }

        // A bare icon only gets a faint lift, lighter than the ghost button's control fill.
        if self.kind == ButtonKind::Ghost && self.enabled {
            painter.rect(rect, radius, theme.tint(LIFT_STRONG * hover.max(selected)));

            let resting = self.tint.unwrap_or(theme.text_dim);
            return resting.mix(theme.text, hover.max(selected));
        }

        let look = SurfaceLook {
            kind: self.kind,
            radius,
            enabled: self.enabled,
            hover,
            selected,
        };

        let ink = paint_surface(painter, rect, look);
        self.tint.unwrap_or(ink)
    }
}

impl Widget for IconButton {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        let spacing = ui.style().spacing;
        let size = self.size.unwrap_or(spacing.tool_button);
        let icon_size = self.icon_size.unwrap_or(spacing.tool_icon);
        let radius = self.radius.unwrap_or(ui.style().radii.control);

        let id = ui.widget_id("icon_button", self.id_salt);

        let sense = match (self.enabled, self.keeps_focus) {
            (false, _) => Sense::HOVER,
            (true, false) => Sense::CLICK,
            (true, true) => Sense::CLICK.keeping_focus(),
        };

        let response = ui.allocate_with_id(id, Vec2::new(size, size), sense);

        let lit = self.enabled && response.hovered;
        let hover = ui.ctx_mut().animate_bool(id, lit);
        let selected = ui
            .ctx_mut()
            .animate_bool(id.with("selected"), self.selected);

        let turns = busy_turn(ui, id.with("turn"), self.busy);
        let busy = ui.ctx_mut().animate_bool(id.with("busy"), self.busy);

        let rect = response.rect;
        let scale = if self.enabled {
            ui.press_scale(&response)
        } else {
            1.0
        };

        ui.painter().scaled(rect.center(), scale, |painter| {
            let ink = self.paint_surface(painter, rect, radius, hover, selected);
            let icon = rect.centered(icon_size, icon_size);
            let ink = if self.fill.is_none() {
                ink.mix(painter.accent(), busy)
            } else {
                ink
            };

            painter.rotated_icon(icon, self.icon, turns + self.turned, ink);
        });

        if let Some(text) = &self.tooltip {
            tooltip(ui, &response, text);
        }

        response
    }
}

/// A small button that turns a setting back to its default.
///
/// It only takes part while there is something to undo, and fades out in place otherwise so the
/// row around it keeps its layout.
///
/// ```
/// use pgui::prelude::*;
///
/// const DEFAULT_VOLUME: f32 = 0.5;
///
/// fn volume(ui: &mut Ui<'_>, volume: &mut f32) {
///     ui.horizontal(|ui| {
///         ui.add(Slider::new(volume, 0.0..=1.0));
///
///         let can_reset = *volume != DEFAULT_VOLUME;
///         if ui.add(UndoButton::new(can_reset).tooltip("Reset")).clicked() {
///             *volume = DEFAULT_VOLUME;
///         }
///     });
/// }
/// ```
#[derive(Debug, Clone)]
#[must_use = "add it with `ui.add(...)`"]
pub struct UndoButton {
    id_salt: Id,
    shown: bool,
    tooltip: String,
}

impl UndoButton {
    /// The width and height, which it takes up while it is hidden as well.
    pub const SIZE: f32 = 26.0;

    /// A button that is there while `shown` is true.
    #[track_caller]
    pub fn new(shown: bool) -> Self {
        Self {
            id_salt: Id::of_caller(),
            shown,
            tooltip: "Reset to default".to_owned(),
        }
    }

    /// Sets the tooltip ("Reset to default" unless this says otherwise).
    pub fn tooltip(mut self, text: impl Into<String>) -> Self {
        self.tooltip = text.into();
        self
    }
}

impl Widget for UndoButton {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        const ICON: f32 = 15.0;
        const RADIUS: f32 = 4.0;
        const SPIN_RATE: f32 = 9.0;

        let id = ui.widget_id("undo", self.id_salt);
        let sense = if self.shown {
            Sense::CLICK
        } else {
            Sense::HOVER
        };

        let size = Vec2::new(Self::SIZE, Self::SIZE);
        let response = ui.allocate_with_id(id, size, sense);

        let shown = ui.ctx_mut().animate_bool(id.with("shown"), self.shown);
        let hover = ui.ctx_mut().animate_bool(id, response.hovered);

        // A click sets the icon off on one full turn backwards, slowing down as it lands.
        let turn = ui
            .ctx_mut()
            .pulse(id.with("turn"), response.clicked(), SPIN_RATE);

        if shown > 0.0 {
            ui.painter().faded(shown, |painter| {
                let theme = *painter.theme();
                let ink = theme.text_faint.mix(theme.text, hover);

                painter.rect(response.rect, RADIUS, theme.tint(LIFT_STRONG * hover));
                painter.rotated_icon(response.rect.centered(ICON, ICON), Icon::Reset, -turn, ink);
            });
        }

        if self.shown {
            tooltip(ui, &response, &self.tooltip);
        }

        response
    }
}

impl Ui<'_> {
    /// A ghost icon button with a tooltip.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # fn show(ui: &mut Ui<'_>) {
    /// if ui.icon_button(Icon::Settings, "Settings").clicked() {
    ///     println!("Open the settings");
    /// }
    /// # }
    /// ```
    #[track_caller]
    pub fn icon_button(&mut self, icon: Icon, tooltip: impl Into<String>) -> Response {
        self.add(IconButton::new(icon).tooltip(tooltip))
    }
}
