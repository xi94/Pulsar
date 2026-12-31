//! Shared visual recipes: the surfaces every built-in widget is made of.
//!
//! pgui's look is *quiet glass*: controls are translucent panes edged by a hairline of the text
//! colour, they lift slightly on hover, and the accent appears only where something is chosen,
//! focused or primary. Custom widgets that use these recipes match the built-in ones.

use crate::color::to_alpha;
use crate::geometry::lerp;
use crate::style::{GlassKind, GlassSurface};
use crate::ui::Painter;
use crate::{Color, CornerRadii, Gradient, Rect, Vec2};

/// The faint text-coloured edge around quiet controls and cards.
pub const HAIR: f32 = 0.07;

/// The edge when hovered or emphasised.
pub const HAIR_STRONG: f32 = 0.12;

/// The fill a hovered row or control lifts by.
pub const LIFT: f32 = 0.04;

/// The fill of a chosen row or pressed control.
pub const LIFT_STRONG: f32 = 0.08;

/// The strength of the hairline around a control under the pointer.
const HAIR_HOVERED: f32 = 0.3;

/// The strength of the accent tint on a set filter or chosen control.
pub const ACCENT_TINT: f32 = 0.14;

/// The roundness popups keep, whatever the user's corner preference is.
pub const POPUP_ROUNDNESS: f32 = 0.4;

/// The fill of a hovered row in a popup.
pub const POPUP_ROW_LIFT: f32 = 26.0 / 255.0;

/// Draws the surface of a quiet toolbar control.
///
/// It is a pane of glass with a soft shadow and a hairline edge. As `lit` goes from 0 to 1 it gets a
/// thin veil and a firmer edge, and what is behind the glass still shows through.
pub fn quiet_surface(painter: &mut Painter<'_>, rect: Rect, radius: f32, lit: f32) {
    let theme = *painter.theme();
    let radii = painter.radii(radius);
    let hair = lerp(HAIR_STRONG, HAIR_HOVERED, lit);

    painter.control_shadow(rect, radius, 1.0);
    painter.glass(rect, radii, GlassSurface::Soft);
    painter.rect_with_radii(rect, radii, theme.tint(LIFT_STRONG * lit));
    painter.glass_edge(rect, radii, theme.tint(hair), lit);
}

/// The look of a [`field_surface`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FieldLook {
    /// A field with a firm edge, for forms.
    #[default]
    Strong,

    /// A field with a faint edge, for controls that sit inside settings rows.
    Quiet,

    /// Glass over a soft shadow, for search fields in a toolbar.
    Toolbar,
}

/// The current interaction state of a field.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FieldState {
    /// The strength of the hover highlight, 0 to 1.
    pub hover: f32,

    /// The strength of the focus highlight, 0 to 1.
    pub focus: f32,

    /// Whether its value was refused. The ring turns to the error colour and stays on.
    pub failed: bool,
}

/// The background of a text field: its edge turns to the accent and glows while it has focus.
pub fn field_surface(
    painter: &mut Painter<'_>,
    rect: Rect,
    radius: f32,
    look: FieldLook,
    state: FieldState,
) {
    const FOCUS_RING: f32 = 1.5;
    const GLOW: (f32, f32) = (8.0, 0.24);
    const QUIET_RING_SHARE: f32 = 0.6;
    const QUIET_GLOW: (f32, f32) = (10.0, 0.45);

    let theme = *painter.theme();
    let radii = painter.radii(radius);
    let (ring, lit) = if state.failed {
        (theme.error, 1.0)
    } else {
        (painter.accent(), state.focus)
    };

    let (hair, ring_share, ring_width, (glow_blur, glow_share)) = match look {
        FieldLook::Strong => (
            lerp(HAIR_STRONG, HAIR_HOVERED, state.hover),
            1.0,
            FOCUS_RING,
            GLOW,
        ),
        FieldLook::Quiet => (HAIR, QUIET_RING_SHARE, 1.0, QUIET_GLOW),
        FieldLook::Toolbar => (HAIR_STRONG, 1.0, FOCUS_RING, GLOW),
    };

    painter.glow(rect, radius, glow_blur, ring, glow_share * lit);

    if look == FieldLook::Toolbar {
        painter.control_shadow(rect, radius, 1.0);
        painter.glass(rect, radii, GlassSurface::Soft);
    } else {
        painter.rect_with_radii(rect, radii, painter.on_glass(theme.field));
    }

    let ring = ring.faded_by(ring_share);
    let ring_width = lerp(1.0, ring_width, lit);

    // The light on liquid glass is no line that could turn into the ring, so the ring covers it.
    if look == FieldLook::Toolbar && painter.style().glass.kind == GlassKind::Liquid {
        painter.glass_edge(rect, radii, ring, state.hover);
        painter.outline_with_radii(rect, radii, ring_width, ring.faded_by(lit));
        return;
    }

    let edge = theme.tint(hair).mix_with_alpha(ring, lit);
    painter.outline_with_radii(rect, radii, ring_width, edge);
}

/// A card: glass that lets the most of the background through, and a hairline that firms on hover.
pub fn card_surface(painter: &mut Painter<'_>, rect: Rect, radius: f32, hover: f32) {
    let radii = painter.radii(radius);
    painter.glass_blur(rect, radii, GlassSurface::Card);
    card_face(painter, rect, radius, hover);
}

/// A [`card_surface`] without its blur. Grids draw every blur first, so no card shows up blurred in
/// the one next to it.
pub fn card_face(painter: &mut Painter<'_>, rect: Rect, radius: f32, hover: f32) {
    let theme = *painter.theme();
    let radii = painter.radii(radius);

    painter.glass_tint(rect, radii, GlassSurface::Card);
    painter.glass_edge(
        rect,
        radii,
        theme.tint(lerp(HAIR, HAIR_STRONG, hover)),
        hover,
    );
}

/// A menu, dropdown list or popup: a shadow, blurred glass and a framed edge.
pub fn popup_surface(painter: &mut Painter<'_>, rect: Rect, radius: f32, amount: f32) {
    painter.with_roundness(POPUP_ROUNDNESS, |painter| {
        painter.popup_shadow(rect, radius, amount);
        painter.framed_glass(rect, radius, GlassSurface::Menu);
    });
}

/// The corners of a flyout, whatever the user's corner preference is. They meet the desktop there.
pub const FLYOUT_RADIUS: f32 = 6.0;

/// The band behind the buttons at the bottom of a panel, with a line above it. It is slightly
/// sunken, so that the buttons stand out from it.
pub fn footer(painter: &mut Painter<'_>, band: Rect, radii: CornerRadii) {
    const DEPTH: f32 = 0.6;

    let theme = *painter.theme();
    painter.rect_with_radii(band, radii, painter.on_glass(theme.field).faded_by(DEPTH));
    painter.hline(band.x, band.right(), band.y, theme.separator);
}

/// The solid panel of a flyout with its shadow. What is behind a flyout cannot be blurred, so there
/// is no glass.
pub fn flyout_surface(painter: &mut Painter<'_>, rect: Rect) {
    const DROP: f32 = 3.0;
    const BLUR: f32 = 13.0;
    const SHADOW: f32 = 0.28;

    let theme = *painter.theme();

    painter.with_roundness(1.0, |painter| {
        let shadow = theme.shadow.with_alpha(to_alpha(SHADOW));

        painter.shadow(
            rect.translate(Vec2::new(0.0, DROP)),
            FLYOUT_RADIUS,
            BLUR,
            shadow,
        );

        painter.rect(rect, FLYOUT_RADIUS, theme.surface);
    });
}

/// A thin bar along the lower edge of a flyout that is filled to `fraction` in `color`. A band of
/// light runs along it, as strong as `sheen` says and `run` of the way.
pub fn flyout_progress(
    painter: &mut Painter<'_>,
    panel: Rect,
    fraction: f32,
    color: Color,
    sheen: f32,
    run: f32,
) {
    const HEIGHT: f32 = 2.0;
    const TRACK_TINT: f32 = 0.09;
    const GLOW_BLUR: f32 = 6.0;
    const GLOW_SHARE: f32 = 0.24;
    const SHEEN_SHARE: f32 = 0.55;
    const SHEEN_WIDTH: f32 = 0.35;

    let mut above = panel;
    let track = above.split_bottom(HEIGHT);
    let fill = track.with_size(track.w * fraction.clamp(0.0, 1.0), HEIGHT);

    // The bar is cut out of the panel's own shape, so its ends follow the round corners.
    let radii = CornerRadii::all(FLYOUT_RADIUS);
    let empty = painter.theme().tint(TRACK_TINT);
    painter.clipped(track, |painter| {
        painter.rect_with_radii(panel, radii, empty);
    });

    if fill.w <= 0.0 {
        return;
    }

    painter.clipped(above, |painter| {
        painter.shadow(fill, 0.0, GLOW_BLUR, color.faded_by(GLOW_SHARE));
    });

    painter.clipped(fill, |painter| {
        painter.rect_with_radii(panel, radii, color);

        let width = panel.w * SHEEN_WIDTH;
        let mut band = fill.with_size(width, HEIGHT);
        band.x += (fill.w + width) * run - width;
        let rising = band.split_left(width * 0.5);

        let peak = Color::WHITE.faded_by(SHEEN_SHARE * sheen);
        let edge = peak.with_alpha(0);
        painter.gradient(rising, Gradient::horizontal(edge, peak));
        painter.gradient(band, Gradient::horizontal(peak, edge));
    });
}

/// The edge of a flyout with the light along its top, which goes over everything in it.
pub fn flyout_edge(painter: &mut Painter<'_>, rect: Rect) {
    const SHINE: Color = Color::rgba(255, 255, 255, 18);
    const EDGE: f32 = 0.55;
    const EDGE_ON_LIGHT: f32 = 0.8;

    let theme = *painter.theme();
    let edge = if theme.is_light() {
        EDGE_ON_LIGHT
    } else {
        EDGE
    };

    painter.with_roundness(1.0, |painter| {
        painter.hline(
            rect.x + FLYOUT_RADIUS,
            rect.right() - FLYOUT_RADIUS,
            rect.y + 1.0,
            SHINE,
        );

        painter.outline(rect, FLYOUT_RADIUS, 1.0, theme.border.faded_by(edge));
    });
}

/// A row in a list: a lift on hover, a stronger one when chosen.
pub fn row_highlight(
    painter: &mut Painter<'_>,
    rect: Rect,
    radius: f32,
    hover: f32,
    selected: f32,
) {
    let theme = *painter.theme();
    let share = LIFT * hover * (1.0 - selected) + LIFT_STRONG * selected;

    painter.rect(rect, radius, theme.tint(share));
}
