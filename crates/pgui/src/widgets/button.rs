//! Buttons.

use std::hash::Hash;
use std::time::Duration;

use crate::graphics::{Texture, UvRect};
use crate::style::theme::hovered;
use crate::style::{Icon, Radii, Spacing, TextStyle};
use crate::ui::countdown::Countdown;
use crate::ui::visuals::{ACCENT_TINT, HAIR, LIFT, LIFT_STRONG};
use crate::ui::{Align2, Id, Painter, Pointing, Response, Sense, Ui, Widget, visuals};
use crate::{Color, Rect, Vec2};

const TOOL_RADIUS: f32 = 8.0;
const PLAY_TRIANGLE: Vec2 = Vec2::new(7.65, 9.0);
const PLAY_ADVANCE: f32 = 9.0;
const CHEVRON: Vec2 = Vec2::new(8.0, 4.0);
const CHEVRON_STROKE: f32 = 1.5;
const CHEVRON_SHARE: f32 = 0.7;

/// The prominence of a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ButtonKind {
    /// A quiet glass control, for toolbars.
    #[default]
    Quiet,

    /// A solid control, for the ordinary actions of dialogs and forms.
    Neutral,

    /// Tinted and outlined with the accent: the one main action on a screen.
    Primary,

    /// A faint lift that fills with the accent on hover: actions repeated across cards or rows.
    Soft,

    /// A compact glass control with a bright rim, for actions beside a line of text.
    Tool,

    /// No surface until hovered: inline and secondary actions.
    Ghost,

    /// Small and without a surface until hovered: the way back to another page.
    Back,

    /// Tinted with the error colour: destructive actions.
    Danger,

    /// Filled with the error colour: a destructive action waiting for its second click.
    DangerArmed,
}

impl ButtonKind {
    /// The designed corner radius of this kind.
    fn radius(self, radii: &Radii) -> f32 {
        match self {
            Self::Tool => TOOL_RADIUS,
            Self::Quiet | Self::Soft => radii.control,
            Self::Back => radii.card,
            Self::Neutral | Self::Primary | Self::Ghost | Self::Danger | Self::DangerArmed => {
                radii.button
            }
        }
    }

    /// The text style labels of this kind use unless told otherwise.
    fn text_style(self) -> TextStyle {
        match self {
            Self::Quiet | Self::Tool | Self::Back => TextStyle::Secondary,
            Self::Soft => TextStyle::SecondaryStrong,
            Self::Neutral | Self::Primary | Self::Ghost | Self::Danger | Self::DangerArmed => {
                TextStyle::Body
            }
        }
    }

    fn metrics(self, spacing: &Spacing) -> ButtonMetrics {
        match self {
            Self::Tool => ButtonMetrics {
                padding_left: 9.0,
                padding_right: 12.0,
                icon: 15.0,
                icon_gap: 6.0,
            },
            Self::Back => ButtonMetrics {
                padding_left: 8.0,
                padding_right: 8.0,
                icon: 14.0,
                icon_gap: 7.0,
            },
            _ => ButtonMetrics {
                padding_left: spacing.button_padding,
                padding_right: spacing.button_padding,
                icon: spacing.button_icon,
                icon_gap: spacing.icon_gap,
            },
        }
    }
}

/// The space around and between the parts of a button.
#[derive(Debug, Clone, Copy)]
struct ButtonMetrics {
    padding_left: f32,
    padding_right: f32,
    icon: f32,
    icon_gap: f32,
}

/// The glyph before a button's label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Leading {
    /// A built-in icon.
    Icon(Icon),

    /// A play triangle.
    Play,

    /// A white picture of the application's own, in the same colour as the label. Its place stays
    /// empty while it is still loading.
    Logo(Option<Texture>),
}

/// A clickable button with a label and optional leading glyph.
#[derive(Debug, Clone)]
#[must_use = "add it with `ui.add(...)`"]
pub struct Button {
    label: String,
    kind: ButtonKind,
    leading: Option<Leading>,
    trailing_chevron: bool,
    text_style: Option<TextStyle>,
    radius: Option<f32>,
    padding: Option<f32>,
    min_width: f32,
    height: Option<f32>,
    fill_width: bool,
    hangs: bool,
    selected: bool,
    enabled: bool,
    id_salt: Id,
}

impl Button {
    /// A quiet button.
    #[track_caller]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            kind: ButtonKind::Quiet,
            leading: None,
            trailing_chevron: false,
            text_style: None,
            radius: None,
            padding: None,
            min_width: 0.0,
            height: None,
            fill_width: false,
            hangs: false,
            selected: false,
            enabled: true,
            id_salt: Id::of_caller(),
        }
    }

    /// The one main action on a screen, tinted with the accent.
    #[track_caller]
    pub fn primary(label: impl Into<String>) -> Self {
        Self::new(label).kind(ButtonKind::Primary)
    }

    /// A solid button for dialogs and forms.
    #[track_caller]
    pub fn neutral(label: impl Into<String>) -> Self {
        Self::new(label).kind(ButtonKind::Neutral)
    }

    /// A compact button with an icon, for actions beside a line of text such as "Browse".
    #[track_caller]
    pub fn tool(icon: Icon, label: impl Into<String>) -> Self {
        Self::new(label).kind(ButtonKind::Tool).icon(icon)
    }

    /// A small button with an arrow that leads back to the page called `label`.
    #[track_caller]
    pub fn back(label: impl Into<String>) -> Self {
        const HEIGHT: f32 = 28.0;

        Self::new(label)
            .kind(ButtonKind::Back)
            .icon(Icon::ArrowBack)
            .height(HEIGHT)
    }

    /// Sets how prominent the button is.
    pub fn kind(mut self, kind: ButtonKind) -> Self {
        self.kind = kind;
        self
    }

    /// Shows an icon before the label.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.leading = Some(Leading::Icon(icon));
        self
    }

    /// Shows a glyph before the label.
    pub fn leading(mut self, leading: Leading) -> Self {
        self.leading = Some(leading);
        self
    }

    /// Shows a chevron after the label, for buttons that open a menu.
    pub fn chevron(mut self) -> Self {
        self.trailing_chevron = true;
        self
    }

    /// Sets the label's text style.
    pub fn text_style(mut self, style: TextStyle) -> Self {
        self.text_style = Some(style);
        self
    }

    /// Overrides the kind's corner radius.
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = Some(radius);
        self
    }

    /// Overrides the space on both sides of what the button shows.
    pub fn padding(mut self, padding: f32) -> Self {
        self.padding = Some(padding);
        self
    }

    /// Makes the button at least `width` wide.
    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width;
        self
    }

    /// Overrides the height (the style's control height by default).
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// Stretches the button across the available width.
    pub fn fill_width(mut self) -> Self {
        self.fill_width = true;
        self
    }

    /// Lets the padding reach out to the left, so that the icon or label lines up with what is
    /// above and below the button.
    pub fn hanging(mut self) -> Self {
        self.hangs = true;
        self
    }

    /// Shows the button as chosen, for buttons that toggle a mode.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Turns the button off when `enabled` is false: it greys out and ignores clicks.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Ties the button to `salt` instead of its place in the code, so it stays the same one when it moves
    /// in a list.
    pub fn id_salt(mut self, salt: impl Hash) -> Self {
        self.id_salt = Id::new(salt);
        self
    }

    /// The width this button takes when nothing stretches it.
    pub fn natural_width(&self, ui: &Ui<'_>) -> f32 {
        let metrics = self.metrics(ui);

        (self.content_width(ui) + metrics.padding_left + metrics.padding_right)
            .ceil()
            .max(self.min_width)
    }

    fn label_style(&self) -> TextStyle {
        self.text_style.unwrap_or(self.kind.text_style())
    }

    fn metrics(&self, ui: &Ui<'_>) -> ButtonMetrics {
        let metrics = self.kind.metrics(&ui.style().spacing);

        ButtonMetrics {
            padding_left: self.padding.unwrap_or(metrics.padding_left),
            padding_right: self.padding.unwrap_or(metrics.padding_right),
            ..metrics
        }
    }

    fn leading_width(&self, ui: &Ui<'_>) -> f32 {
        let metrics = self.metrics(ui);

        match self.leading {
            Some(Leading::Icon(_) | Leading::Logo(_)) => metrics.icon + metrics.icon_gap,
            Some(Leading::Play) => PLAY_ADVANCE + metrics.icon_gap,
            None => 0.0,
        }
    }

    fn content_width(&self, ui: &Ui<'_>) -> f32 {
        let label = ui.ctx().text_width(self.label_style(), &self.label);

        let chevron = if self.trailing_chevron {
            self.metrics(ui).icon_gap + CHEVRON.x
        } else {
            0.0
        };

        self.leading_width(ui) + label + chevron
    }
}

impl Widget for Button {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        let metrics = self.metrics(ui);
        let text_style = self.label_style();
        let leading_width = self.leading_width(ui);
        let content_width = self.content_width(ui);

        let width = if self.fill_width {
            ui.available_width()
        } else {
            self.natural_width(ui)
        };

        let height = self.height.unwrap_or(ui.style().spacing.control_height);

        let id = ui.widget_id("button", self.id_salt);

        let sense = if self.enabled {
            Sense::CLICK
        } else {
            Sense::HOVER
        };

        let overhang = if self.hangs {
            metrics.padding_left
        } else {
            0.0
        };

        let place = ui.allocate_space(Vec2::new(width - overhang, height));
        let area = Rect::new(place.x - overhang, place.y, width, height);
        let response = ui.interact(area, id, sense);

        let lit = self.enabled && response.hovered;
        let look = SurfaceLook {
            kind: self.kind,
            radius: self.radius.unwrap_or(self.kind.radius(&ui.style().radii)),
            enabled: self.enabled,
            hover: ui.ctx_mut().animate_bool(id, lit),
            selected: ui
                .ctx_mut()
                .animate_bool(id.with("selected"), self.selected),
        };

        let rect = response.rect;
        let mut content = rect;
        content.split_left(metrics.padding_left);
        content.split_right(metrics.padding_right);
        content = content.centered(content_width.min(content.w), rect.h);

        let scale = if self.enabled {
            ui.press_scale(&response)
        } else {
            1.0
        };

        ui.painter().scaled(rect.center(), scale, |painter| {
            let ink = paint_surface(painter, rect, look);

            if let Some(leading) = self.leading {
                let glyph = content.split_left(leading_width);
                paint_leading(painter, leading, glyph, metrics.icon, ink);
            }

            if self.trailing_chevron {
                let chevron = content.split_right(metrics.icon_gap + CHEVRON.x);
                let area = Rect::new(
                    chevron.right() - CHEVRON.x,
                    rect.center().y - CHEVRON.y * 0.5,
                    CHEVRON.x,
                    CHEVRON.y,
                );

                let ink = ink.faded_by(CHEVRON_SHARE);
                painter.chevron(area, Pointing::Down, CHEVRON_STROKE, ink);
            }

            painter.text_in(content, Align2::LEFT_CENTER, text_style, &self.label, ink);
        });

        response
    }
}

/// Paints an icon or play triangle at the left end of `area`.
fn paint_leading(
    painter: &mut Painter<'_>,
    leading: Leading,
    area: Rect,
    icon_size: f32,
    ink: Color,
) {
    let size = match leading {
        Leading::Icon(_) | Leading::Logo(_) => Vec2::new(icon_size, icon_size),
        Leading::Play => PLAY_TRIANGLE,
    };

    let glyph = Rect::new(area.x, area.center().y - size.y * 0.5, size.x, size.y);

    match leading {
        Leading::Icon(icon) => painter.icon(glyph, icon, ink),
        Leading::Play => painter.play(glyph, ink),
        Leading::Logo(Some(logo)) => painter.image(glyph, logo.id, ink, 0.0, UvRect::FULL),
        Leading::Logo(None) => {}
    }
}

/// The parameters of a button's surface.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SurfaceLook {
    pub kind: ButtonKind,
    pub radius: f32,
    pub enabled: bool,
    pub hover: f32,
    pub selected: f32,
}

/// Paints a button's surface and returns the colour its content should use.
pub(crate) fn paint_surface(painter: &mut Painter<'_>, rect: Rect, look: SurfaceLook) -> Color {
    const ACCENT_FILL: f32 = 0.26;
    const ACCENT_FILL_HOVERED: f32 = 0.42;
    const ACCENT_EDGE: f32 = 0.55;
    const ARMED_LIFT: u8 = 15;
    const DANGER_FILL: f32 = 0.22;
    const DANGER_FILL_HOVERED: f32 = 0.38;
    const DANGER_LABEL_SOFTENING: f32 = 0.25;

    let theme = *painter.theme();
    let accent = painter.accent();
    let SurfaceLook {
        kind,
        radius,
        enabled,
        hover,
        selected,
    } = look;

    let solid = |painter: &mut Painter<'_>, resting: Color, hovered: Color| {
        painter.halo(rect, radius, resting, hover);
        painter.rect(rect, radius, resting.mix(hovered, hover));
    };

    if !enabled {
        if !matches!(kind, ButtonKind::Ghost | ButtonKind::Back) {
            painter.rect(rect, radius, theme.control);
        }

        return theme.text_faint;
    }

    match kind {
        ButtonKind::Quiet => {
            visuals::quiet_surface(painter, rect, radius, hover);
            painter.rect(rect, radius, accent.faded_by(ACCENT_TINT * selected));

            theme.text
        }

        ButtonKind::Neutral => {
            solid(painter, theme.control, theme.control_hover);
            theme.text
        }

        ButtonKind::Primary => {
            solid(
                painter,
                theme.control.mix(accent, ACCENT_FILL),
                theme.control.mix(accent, ACCENT_FILL_HOVERED),
            );

            painter.outline(rect, radius, 1.0, accent.faded_by(ACCENT_EDGE));

            theme.text
        }

        ButtonKind::Soft => {
            painter.rect(rect, radius, theme.tint(LIFT));
            painter.outline(rect, radius, 1.0, theme.tint(HAIR));
            painter.rect(rect, radius, accent.faded_by(hover));

            theme.text.mix(theme.contrasting_text(accent), hover)
        }

        ButtonKind::Tool => {
            painter.glass_control(rect, radius, hover.max(selected));
            theme.text
        }

        ButtonKind::Ghost => {
            painter.rect(rect, radius, theme.control_hover.faded_by(hover));
            painter.rect(rect, radius, theme.tint(LIFT_STRONG * selected));

            theme.text_dim.mix(theme.text, hover.max(selected))
        }

        ButtonKind::Back => {
            painter.rect(rect, radius, theme.tint(LIFT_STRONG * hover));
            theme.text_dim.mix(theme.text, hover)
        }

        ButtonKind::Danger => {
            solid(
                painter,
                theme.control.mix(theme.error, DANGER_FILL),
                theme.control.mix(theme.error, DANGER_FILL_HOVERED),
            );

            theme.error.mix(theme.text, DANGER_LABEL_SOFTENING)
        }

        ButtonKind::DangerArmed => {
            solid(painter, theme.error, theme.error.lightened(ARMED_LIFT));
            theme.error.contrasting_text()
        }
    }
}

/// The label of a control that waits for its second click.
pub(crate) const CONFIRM_LABEL: &str = "Confirm";

/// A destructive button that asks for a second click.
///
/// The first click turns the label into "Confirm" and starts a countdown. Clicking again before it
/// ends reports the click. The response's `clicked` is only set for that second click.
#[derive(Debug, Clone)]
#[must_use = "add it with `ui.add(...)`"]
pub struct ConfirmButton {
    button: Button,
    is_subtle: bool,
}

impl ConfirmButton {
    /// A confirm button showing `label` until it is armed.
    #[track_caller]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            button: Button::new(label).kind(ButtonKind::Danger),
            is_subtle: false,
        }
    }

    /// A confirm button without a surface that only turns red once it matters, for a rare action
    /// next to the usual ones.
    #[track_caller]
    pub fn subtle(label: impl Into<String>, icon: Icon) -> Self {
        Self {
            button: Button::new(label).icon(icon),
            is_subtle: true,
        }
    }

    /// Makes the button at least `width` wide.
    pub fn min_width(mut self, width: f32) -> Self {
        self.button = self.button.min_width(width);
        self
    }

    /// Overrides the height.
    pub fn height(mut self, height: f32) -> Self {
        self.button = self.button.height(height);
        self
    }

    /// Stretches the button across the available width.
    pub fn fill_width(mut self) -> Self {
        self.button = self.button.fill_width();
        self
    }

    fn show_subtle(&self, ui: &mut Ui<'_>) -> Response {
        const TIME_TO_CONFIRM: Duration = Duration::from_secs(3);
        const STYLE: TextStyle = TextStyle::Body;
        const PADDING: f32 = 8.0;
        const ICON: f32 = 14.0;
        const ICON_GAP: f32 = 6.0;
        const TINT: f32 = 0.1;
        const BAR_HEIGHT: f32 = 1.5;

        let label = &self.button.label;
        let id = ui.widget_id("button", self.button.id_salt);
        let countdown = id.with(("confirm", label));
        let left = Countdown::remaining(ui, countdown, TIME_TO_CONFIRM);

        let text = if left.is_some() { CONFIRM_LABEL } else { label };
        let text_width = ui.ctx().text_width(STYLE, text);
        let widest = ui
            .ctx()
            .text_width(STYLE, label)
            .max(ui.ctx().text_width(STYLE, CONFIRM_LABEL));

        let size = Vec2::new(
            (PADDING * 2.0 + ICON + ICON_GAP + widest).ceil(),
            self.button
                .height
                .unwrap_or(ui.style().spacing.control_height),
        );

        let mut response = ui.allocate_with_id(id, size, Sense::CLICK);
        let hover = ui.ctx_mut().animate_bool(id, response.hovered);

        let theme = *ui.theme();
        let (red, lit) = if left.is_some() {
            (theme.confirm_red(), 1.0)
        } else {
            (theme.error, hover)
        };

        let ink = theme.text_faint.mix(red, lit);
        let radius = ui.style().radii.control;

        let mut content = response.rect.inset_xy(PADDING, 0.0);
        let icon = content.split_left(ICON);
        content.split_left(ICON_GAP);

        let mut painter = ui.painter();
        painter.rect(response.rect, radius, red.faded_by(TINT * lit));
        if let Some(leading) = self.button.leading {
            paint_leading(&mut painter, leading, icon, ICON, ink);
        }

        painter.text_in(content, Align2::LEFT_CENTER, STYLE, text, ink);

        if let Some(left) = left {
            let line = content.centered(content.w, painter.line_height(STYLE));
            let bar = Rect::new(content.x, line.bottom(), text_width * left, BAR_HEIGHT);
            painter.rect(bar, BAR_HEIGHT * 0.5, red);
        }

        if response.clicked() {
            if left.is_some() {
                Countdown::stop(ui, countdown);
            } else {
                Countdown::start(ui, countdown);
                response.clicked = false;
            }
        }

        response
    }
}

impl Widget for ConfirmButton {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        const TIME_TO_CONFIRM: Duration = Duration::from_secs(4);
        const BAR_INSET: f32 = 10.0;
        const BAR_BOTTOM: f32 = 6.0;
        const BAR_HEIGHT: f32 = 2.0;

        if self.is_subtle {
            return self.show_subtle(ui);
        }

        // A button that starts to say something else has to be confirmed again.
        let countdown = ui
            .next_widget_id("button", self.button.id_salt)
            .with(("confirm", &self.button.label));

        // The width stays the same when armed, so nothing next to the button moves.
        let width = self.button.natural_width(ui);
        let button = self.button.min_width(width);

        let Some(left) = Countdown::remaining(ui, countdown, TIME_TO_CONFIRM) else {
            let mut response = ui.add(button);

            if response.clicked() {
                Countdown::start(ui, countdown);
                response.clicked = false;
            }

            return response;
        };

        let response = ui.add(Button {
            label: CONFIRM_LABEL.to_owned(),
            ..button.kind(ButtonKind::DangerArmed)
        });

        let track = response.rect.inset_xy(BAR_INSET, 0.0);
        let bar = Rect::new(
            track.x,
            track.bottom() - BAR_BOTTOM,
            track.w * left,
            BAR_HEIGHT,
        );

        let mut painter = ui.painter();
        let ink = painter.theme().contrasting_text(painter.theme().error);
        painter.rect(bar, BAR_HEIGHT * 0.5, ink);

        if response.clicked() {
            Countdown::stop(ui, countdown);
        }

        response
    }
}

/// Clickable text without a surface.
#[derive(Debug, Clone)]
#[must_use = "add it with `ui.add(...)`"]
pub struct Link {
    id_salt: Id,
    text: String,
    style: TextStyle,
    colors: Option<(Color, Color)>,
}

impl Link {
    /// A link in the accent colour.
    #[track_caller]
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            id_salt: Id::of_caller(),
            text: text.into(),
            style: TextStyle::Secondary,
            colors: None,
        }
    }

    /// Sets the text style ([`TextStyle::Secondary`] by default).
    pub fn style(mut self, style: TextStyle) -> Self {
        self.style = style;
        self
    }

    /// Fades from `resting` to `lit` under the pointer instead of using the accent.
    pub fn colors(mut self, resting: Color, lit: Color) -> Self {
        self.colors = Some((resting, lit));
        self
    }
}

impl Widget for Link {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        let id = ui.widget_id("link", self.id_salt);
        let size = Vec2::new(
            ui.ctx().text_width(self.style, &self.text),
            ui.ctx().line_height(self.style),
        );

        let response = ui.allocate_with_id(id, size, Sense::CLICK);
        let hover = ui.ctx_mut().animate_bool(id, response.hovered);

        let accent = ui.style().accent;
        let (resting, lit) = self.colors.unwrap_or((accent, hovered(accent)));

        ui.painter().text_in(
            response.rect,
            Align2::CENTER,
            self.style,
            &self.text,
            resting.mix(lit, hover),
        );

        response
    }
}

impl Ui<'_> {
    /// A quiet button.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # fn show(ui: &mut Ui<'_>) {
    /// if ui.button("Save").clicked() {
    ///     println!("Saved");
    /// }
    /// # }
    /// ```
    #[track_caller]
    pub fn button(&mut self, label: impl Into<String>) -> Response {
        self.add(Button::new(label))
    }

    /// The button for the one main action on a screen.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # fn show(ui: &mut Ui<'_>) {
    /// if ui.primary_button("Create account").clicked() {
    ///     println!("Created");
    /// }
    /// # }
    /// ```
    #[track_caller]
    pub fn primary_button(&mut self, label: impl Into<String>) -> Response {
        self.add(Button::primary(label))
    }

    /// Clickable text in the accent colour.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # fn show(ui: &mut Ui<'_>) {
    /// if ui.link("What is new?").clicked() {
    ///     println!("Show the notes");
    /// }
    /// # }
    /// ```
    #[track_caller]
    pub fn link(&mut self, text: impl Into<String>) -> Response {
        self.add(Link::new(text))
    }
}
