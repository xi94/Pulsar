//! Keyboard shortcuts drawn as little keys.

use crate::style::TextStyle;
use crate::ui::{Align2, Context, Layout, Painter, Pointing, Response, Sense, Ui, Widget};
use crate::widgets::Label;
use crate::{Color, Rect, Vec2};

const PADDING: f32 = 5.0;
const RADIUS: f32 = 4.0;
const LIP: f32 = 1.0;
const BORDER: f32 = 1.0;
const GAP: f32 = 3.0;
const ARROW: Vec2 = Vec2::new(7.0, 4.0);
const ARROW_STROKE: f32 = 1.5;

/// A shortcut such as "Ctrl+L", one key after the other.
#[derive(Debug, Clone)]
#[must_use = "add it with `ui.add(...)`"]
pub struct Keycaps {
    shortcut: String,
    style: TextStyle,
}

impl Keycaps {
    /// The keys of `shortcut`, which are separated by "+".
    pub fn new(shortcut: impl Into<String>) -> Self {
        Self {
            shortcut: shortcut.into(),
            style: TextStyle::Caption,
        }
    }

    /// Sets the text style of the labels.
    pub fn style(mut self, style: TextStyle) -> Self {
        self.style = style;
        self
    }

    /// The size of the keys.
    pub fn size(&self, ctx: &Context) -> Vec2 {
        keycaps_size(ctx, self.style, &self.shortcut)
    }
}

impl Widget for Keycaps {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        let size = self.size(ui.ctx());
        let response = ui.allocate(size, Sense::DISPLAY);
        let backdrop = ui.theme().field;

        paint_keycaps(
            &mut ui.painter(),
            response.rect,
            self.style,
            &self.shortcut,
            backdrop,
        );

        response
    }
}

/// The up and down arrow keys, side by side.
#[derive(Debug, Clone, Copy)]
#[must_use = "add it with `ui.add(...)`"]
pub struct ArrowKeys {
    style: TextStyle,
}

impl Default for ArrowKeys {
    fn default() -> Self {
        Self {
            style: TextStyle::Caption,
        }
    }
}

impl ArrowKeys {
    /// Makes the keys as tall as [`Keycaps`] with labels of `style`.
    pub fn style(mut self, style: TextStyle) -> Self {
        self.style = style;
        self
    }

    /// The size of the keys.
    pub fn size(self, ctx: &Context) -> Vec2 {
        let side = key_height(ctx, self.style);
        Vec2::new(side * 2.0 + GAP, side)
    }
}

impl Widget for ArrowKeys {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        let size = self.size(ui.ctx());
        let side = size.y;
        let response = ui.allocate(size, Sense::DISPLAY);

        let theme = *ui.theme();
        let ink = key_ink(ui.ctx());
        let mut rest = response.rect;
        let mut painter = ui.painter();

        for pointing in [Pointing::Up, Pointing::Down] {
            let key = rest.split_left(side);
            rest.split_left(GAP);

            paint_key(&mut painter, key, theme.field);
            painter.chevron(
                key_face(key).centered(ARROW.x, ARROW.y),
                pointing,
                ARROW_STROKE,
                ink,
            );
        }

        response
    }
}

/// Keys with a word about what they do, for the bottom of a dialog or palette.
///
/// ```
/// use pgui::prelude::*;
///
/// fn hints(ui: &mut Ui<'_>) {
///     ui.horizontal(|ui| {
///         ui.add(KeyHint::arrows("navigate"));
///         ui.add(KeyHint::new("Enter", "open"));
///     });
/// }
/// ```
#[derive(Debug, Clone)]
#[must_use = "add it with `ui.add(...)`"]
pub struct KeyHint {
    /// The shortcut, or nothing for the arrow keys.
    keys: Option<String>,
    text: String,
}

impl KeyHint {
    /// Says what `shortcut` does.
    pub fn new(shortcut: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            keys: Some(shortcut.into()),
            text: text.into(),
        }
    }

    /// A hint about the up and down arrow keys.
    pub fn arrows(text: impl Into<String>) -> Self {
        Self {
            keys: None,
            text: text.into(),
        }
    }
}

impl Widget for KeyHint {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        const TEXT_GAP: f32 = 5.0;
        const STYLE: TextStyle = TextStyle::Secondary;

        let arrows = ArrowKeys::default().style(STYLE);
        let keys = self.keys.map(|keys| Keycaps::new(keys).style(STYLE));

        let ctx = ui.ctx();
        let mut size = keys
            .as_ref()
            .map_or_else(|| arrows.size(ctx), |keys| keys.size(ctx));

        size.x += TEXT_GAP + ctx.text_width(STYLE, &self.text).ceil();

        let layout = Layout::left_to_right().with_spacing(TEXT_GAP);
        ui.allocate_ui(size, layout, |ui| {
            match keys {
                Some(keys) => ui.add(keys),
                None => ui.add(arrows),
            };

            ui.add(Label::new(self.text).style(STYLE).faint());
        })
        .response
    }
}

fn keys(shortcut: &str) -> impl Iterator<Item = &str> {
    shortcut.split('+').filter(|key| !key.is_empty())
}

fn key_width(ctx: &Context, style: TextStyle, label: &str) -> f32 {
    (ctx.text_width(style, label) + PADDING * 2.0).ceil()
}

fn key_height(ctx: &Context, style: TextStyle) -> f32 {
    (ctx.line_height(style) + LIP + BORDER * 2.0).ceil()
}

/// The colour of the labels on keys.
fn key_ink(ctx: &Context) -> Color {
    let theme = ctx.theme();
    theme.text_faint.mix(theme.text_dim, 0.5)
}

/// The size of the keys of `shortcut`.
pub(crate) fn keycaps_size(ctx: &Context, style: TextStyle, shortcut: &str) -> Vec2 {
    let mut width = 0.0;
    for (index, key) in keys(shortcut).enumerate() {
        if index > 0 {
            width += GAP;
        }

        width += key_width(ctx, style, key);
    }

    Vec2::new(width, key_height(ctx, style))
}

/// Paints the keys of `shortcut` against the right edge of `area`. `backdrop` fills their faces.
pub(crate) fn paint_keycaps(
    painter: &mut Painter<'_>,
    area: Rect,
    style: TextStyle,
    shortcut: &str,
    backdrop: Color,
) {
    let size = keycaps_size(painter.ctx(), style, shortcut);
    let ink = key_ink(painter.ctx());
    let mut rest = Align2::RIGHT_CENTER.place(area, size);

    for label in keys(shortcut) {
        let key = rest.split_left(key_width(painter.ctx(), style, label));
        rest.split_left(GAP);

        paint_key(painter, key, backdrop);
        painter.text_in(key_face(key), Align2::CENTER, style, label, ink);
    }
}

/// The part of a key above its lip.
fn key_face(key: Rect) -> Rect {
    key.with_size(key.w, key.h - LIP)
}

fn paint_key(painter: &mut Painter<'_>, key: Rect, backdrop: Color) {
    let border = painter.theme().border;

    painter.rect(key, RADIUS, border);
    painter.rect(key_face(key).inset(BORDER), RADIUS - BORDER, backdrop);
}
