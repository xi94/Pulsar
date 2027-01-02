//! Drawing in theme terms.
//!
//! A [`Painter`] draws into one layer of the frame. It knows the theme, the fonts, the icon
//! textures and the user's corner roundness, so widget code says *what* to draw (a rounded control,
//! a line of body text, an icon in the dim text colour) rather than computing glyph quads. Every
//! colour passes through the painter's opacity, which is how whole subtrees fade in and out.
//!
//! Radii given to the painter are *designed* radii: the user's roundness preference scales them.

use std::f32::consts::{SQRT_2, TAU};

use crate::color::to_alpha;
use crate::geometry::{CornerRadii, lerp};
use crate::graphics::{BackgroundStyle, DrawList, Gradient, TextureId, UvRect};
use crate::style::{Glass, GlassKind, GlassSurface, Icon, Style, TextStyle, Theme};
use crate::text::FontSample;
use crate::ui::context::PaintParts;
use crate::ui::{Align2, Context, Layer, visuals};
use crate::{Color, Rect, Vec2};

const WINDOW_GLYPH_STROKE: f32 = 1.5;

/// Which way a chevron or arrow points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[expect(missing_docs, reason = "there is nothing to add to the names")]
pub enum Pointing {
    Up,
    Down,
    Left,
    Right,
}

/// Draws into one layer of the current frame. Get one from [`Ui::painter`](crate::Ui::painter).
pub struct Painter<'a> {
    ctx: &'a mut Context,
    layer: Layer,
    opacity: f32,
}

impl<'a> Painter<'a> {
    pub(crate) fn new(ctx: &'a mut Context, layer: Layer, opacity: f32) -> Self {
        Self {
            ctx,
            layer,
            opacity,
        }
    }

    fn parts(&mut self) -> PaintParts<'_> {
        self.ctx.paint_parts(self.layer)
    }

    fn fade(&self, color: Color) -> Color {
        if self.opacity >= 1.0 {
            color
        } else {
            color.faded(to_alpha(self.opacity))
        }
    }

    pub(crate) fn ctx(&self) -> &Context {
        self.ctx
    }

    /// The colours to draw with.
    pub fn theme(&self) -> &Theme {
        self.ctx.theme()
    }

    /// The current style: sizes, fonts, glass and motion.
    pub fn style(&self) -> &Style {
        self.ctx.style()
    }

    /// The accent colour.
    pub fn accent(&self) -> Color {
        self.ctx.style().accent
    }

    /// The opacity everything this painter draws is multiplied by.
    pub fn opacity(&self) -> f32 {
        self.opacity
    }

    /// The layer's raw draw list, for drawing the painter has no method for. Colours drawn this way
    /// do not get the painter's opacity.
    pub fn list(&mut self) -> &mut DrawList {
        self.ctx.layer_list(self.layer)
    }

    /// Runs `draw` with everything outside `rect` clipped away.
    pub fn clipped<R>(&mut self, rect: Rect, draw: impl FnOnce(&mut Self) -> R) -> R {
        self.list().push_clip(rect);
        let result = draw(self);
        self.list().pop_clip();
        result
    }

    /// Runs `draw` with everything it draws faded to `opacity`.
    pub fn faded<R>(&mut self, opacity: f32, draw: impl FnOnce(&mut Self) -> R) -> R {
        let previous = self.opacity;
        self.opacity *= opacity.clamp(0.0, 1.0);

        let result = draw(self);
        self.opacity = previous;

        result
    }

    /// Runs `draw` with corners at a fixed roundness instead of the user's preference.
    pub fn with_roundness<R>(&mut self, roundness: f32, draw: impl FnOnce(&mut Self) -> R) -> R {
        let previous = self.list().replace_roundness(roundness);
        let result = draw(self);
        self.list().replace_roundness(previous);
        result
    }

    /// Runs `draw` with everything scaled by `factor` about `origin`.
    pub fn scaled<R>(&mut self, origin: Vec2, factor: f32, draw: impl FnOnce(&mut Self) -> R) -> R {
        self.list().push_scale(origin, factor);
        let result = draw(self);
        self.list().pop_scale();
        result
    }

    /// Corner radii for a designed `radius`, scaled by the user's roundness.
    pub fn radii(&mut self, radius: f32) -> CornerRadii {
        self.list().rounded(radius)
    }

    // ---- Shapes ---------------------------------------------------------------------------------

    /// A filled rectangle with rounded corners.
    pub fn rect(&mut self, rect: Rect, radius: f32, color: Color) {
        let radii = self.radii(radius);
        self.rect_with_radii(rect, radii, color);
    }

    /// A filled rectangle with explicit (already scaled) corner radii.
    pub fn rect_with_radii(&mut self, rect: Rect, radii: CornerRadii, color: Color) {
        let color = self.fade(color);
        if color.a == 0 {
            return;
        }

        if radii.is_square() {
            self.list().add_rect(rect, color);
        } else {
            self.list().add_rounded_rect(rect, radii, color);
        }
    }

    /// A rounded outline drawn inside `rect`.
    pub fn outline(&mut self, rect: Rect, radius: f32, thickness: f32, color: Color) {
        let color = self.fade(color);
        if color.a == 0 {
            return;
        }

        let radii = self.radii(radius);
        self.list()
            .add_rounded_outline(rect, radii, thickness, color);
    }

    /// A rounded outline with explicit radii.
    pub fn outline_with_radii(
        &mut self,
        rect: Rect,
        radii: CornerRadii,
        thickness: f32,
        color: Color,
    ) {
        let color = self.fade(color);
        if color.a > 0 {
            self.list()
                .add_rounded_outline(rect, radii, thickness, color);
        }
    }

    /// The dashed box drawn around things to pick several at once.
    pub fn selection_box(&mut self, rect: Rect) {
        const RADIUS: f32 = 6.0;
        const LINE: f32 = 1.5;
        const DASH: (f32, f32) = (6.0, 4.0);
        const FILL_ALPHA: u8 = 26;
        const EDGE_ALPHA: u8 = 230;

        let accent = self.accent();
        let top_left = self.snapped(rect).origin();
        let bottom_right = self.snapped(rect.translate(rect.size())).origin();
        let rect = Rect::from_corners(top_left, bottom_right);

        self.rect(rect, RADIUS, accent.with_alpha(FILL_ALPHA));

        let edge = self.fade(accent.with_alpha(EDGE_ALPHA));
        self.list()
            .add_dashed_outline(rect, RADIUS, LINE, DASH.0, DASH.1, edge);
    }

    /// A straight line.
    pub fn line(&mut self, from: Vec2, to: Vec2, thickness: f32, color: Color) {
        let color = self.fade(color);
        self.list().add_line(from, to, thickness, color);
    }

    /// A one-pixel horizontal hairline.
    pub fn hline(&mut self, left: f32, right: f32, y: f32, color: Color) {
        let color = self.fade(color);
        let list = self.list();
        let y = list.snap(y);
        list.add_rect(Rect::new(left, y, (right - left).max(0.0), 1.0), color);
    }

    /// A one-pixel vertical hairline.
    pub fn vline(&mut self, x: f32, top: f32, bottom: f32, color: Color) {
        let color = self.fade(color);
        let list = self.list();
        let x = list.snap(x);
        list.add_rect(Rect::new(x, top, 1.0, (bottom - top).max(0.0)), color);
    }

    /// A filled triangle.
    pub fn triangle(&mut self, a: Vec2, b: Vec2, c: Vec2, color: Color) {
        let color = self.fade(color);
        self.list().add_triangle(a, b, c, color);
    }

    /// A filled convex shape with a colour per corner. `points` and `colors` are equally long.
    pub fn polygon(&mut self, points: &[Vec2], colors: &[Color]) {
        let colors: Vec<Color> = colors.iter().map(|&color| self.fade(color)).collect();
        self.list().add_convex_polygon(points, &colors);
    }

    /// A filled circle.
    pub fn circle(&mut self, center: Vec2, radius: f32, color: Color) {
        let color = self.fade(color);
        self.list().add_circle(center, radius, color);
    }

    /// A rectangle filled with a gradient.
    pub fn gradient(&mut self, rect: Rect, gradient: Gradient) {
        let gradient = self.fade_gradient(gradient);
        self.list().add_gradient(rect, gradient);
    }

    /// A rounded rectangle filled with a gradient.
    pub fn rounded_gradient(&mut self, rect: Rect, radius: f32, gradient: Gradient) {
        let gradient = self.fade_gradient(gradient);
        let radii = self.radii(radius);
        self.list().add_rounded_gradient(rect, radii, gradient);
    }

    fn fade_gradient(&self, gradient: Gradient) -> Gradient {
        Gradient {
            top_left: self.fade(gradient.top_left),
            top_right: self.fade(gradient.top_right),
            bottom_left: self.fade(gradient.bottom_left),
            bottom_right: self.fade(gradient.bottom_right),
        }
    }

    /// Every saturation, left to right, and value, bottom to top, of a hue in degrees.
    pub(crate) fn color_square(&mut self, rect: Rect, radius: f32, hue: f32) {
        let alpha = self.fade(Color::WHITE).a;
        let radii = self.radii(radius);
        self.list().add_color_picker_square(rect, radii, hue, alpha);
    }

    /// The middle of the window's background with another pattern on it, at half its size to show
    /// more of the pattern.
    pub fn pattern_swatch(&mut self, rect: Rect, radius: f32, pattern: BackgroundStyle) {
        const SCALE: f32 = 0.5;

        let color = self.fade(self.theme().window);
        let radii = self.radii(radius);
        self.list()
            .add_pattern_swatch(rect, radii, color, pattern, SCALE);
    }

    /// The upper left part of the window's own background at another `scale`, such as 0.5 for half
    /// its size, with or without its pattern.
    pub fn window_miniature(&mut self, rect: Rect, radius: f32, scale: f32, has_pattern: bool) {
        let pattern_shown = if has_pattern { 1.0 } else { 0.0 };
        let color = self.fade(self.theme().window);
        let radii = self.radii(radius);
        self.list()
            .add_backdrop_miniature(rect, radii, color, scale, pattern_shown);
    }

    /// Covers the pattern of the window's background with the same background without one, as far
    /// as the opacities in `cover` say. `start` and `scale` are those of the background: zero and 1
    /// for the window itself.
    pub(crate) fn cover_pattern(
        &mut self,
        rect: Rect,
        radii: CornerRadii,
        cover: Gradient,
        start: Vec2,
        scale: f32,
    ) {
        let cover = self.fade_gradient(cover);
        self.list()
            .add_plain_backdrop(rect, radii, cover, start, scale);
    }

    // ---- Depth ----------------------------------------------------------------------------------

    /// A soft shadow under a rounded rectangle, reaching `blur` pixels beyond it.
    pub fn shadow(&mut self, rect: Rect, radius: f32, blur: f32, color: Color) {
        let color = self.fade(color);
        if color.a > 0 {
            self.list().add_shadow(rect, radius, blur, color);
        }
    }

    /// The shadow under a raised control: offset down a little and soft.
    pub fn control_shadow(&mut self, rect: Rect, radius: f32, amount: f32) {
        const DROP: f32 = 2.0;
        const BLUR: f32 = 10.0;
        const SHARE: f32 = 0.3;

        self.dropped_shadow(rect, radius, DROP, BLUR, SHARE * amount);
    }

    /// The shadow under menus, popups and lifted cards.
    pub fn popup_shadow(&mut self, rect: Rect, radius: f32, amount: f32) {
        const DROP: f32 = 3.0;
        const BLUR: f32 = 10.0;
        const SHARE: f32 = 90.0 / 255.0;

        self.dropped_shadow(rect, radius, DROP, BLUR, SHARE * amount);
    }

    /// The deep shadow under large floating panels.
    pub fn panel_shadow(&mut self, rect: Rect, radius: f32, amount: f32) {
        const DROP: f32 = 8.0;
        const BLUR: f32 = 22.0;
        const SHARE: f32 = 120.0 / 255.0;

        self.dropped_shadow(rect, radius, DROP, BLUR, SHARE * amount);
    }

    /// The shadow of something that the pointer lifted by `amount`. It stays outside, so that what is
    /// lifted can be glass.
    pub fn lifted_shadow(&mut self, rect: Rect, radius: f32, amount: f32) {
        const DROP: f32 = 6.0;
        const BLUR: f32 = 18.0;
        const SHARE: f32 = 0.42;

        self.shadow_around(rect, radius, DROP, BLUR, SHARE * amount);
    }

    fn dropped_shadow(&mut self, rect: Rect, radius: f32, drop: f32, blur: f32, share: f32) {
        // A shadow underneath glass shows through it and looks like dirt.
        if self.style().glass.kind != GlassKind::Off {
            self.shadow_around(rect, radius, drop, blur, share);
            return;
        }

        let shadow = self.theme().shadow.with_alpha(to_alpha(share));
        self.shadow(rect.translate(Vec2::new(0.0, drop)), radius, blur, shadow);
    }

    /// A dropped shadow that leaves the inside of `rect` untouched.
    fn shadow_around(&mut self, rect: Rect, radius: f32, drop: f32, blur: f32, share: f32) {
        let color = self.theme().shadow.with_alpha(to_alpha(share));
        let color = self.fade(color);
        if color.a == 0 {
            return;
        }

        let shape = rect.translate(Vec2::new(0.0, drop));
        let reach = shape.outset(blur).union(rect);

        self.outside_of(rect, radius, reach, |list| {
            list.add_shadow(shape, radius, blur, color);
        });
    }

    /// The coloured halo around a filled button under the pointer.
    pub fn halo(&mut self, rect: Rect, radius: f32, color: Color, amount: f32) {
        const SPREAD: f32 = 9.0;
        const SHARE: f32 = 70.0 / 255.0;

        self.shadow(
            rect,
            radius,
            SPREAD,
            color.with_alpha(to_alpha(SHARE * amount)),
        );
    }

    /// A glow around `rect` that leaves its inside untouched, for focus rings on translucent
    /// controls.
    pub fn glow(&mut self, rect: Rect, radius: f32, blur: f32, color: Color, amount: f32) {
        if amount <= 0.0 {
            return;
        }

        let color = self.fade(color.faded_by(amount));

        self.outside_of(rect, radius, rect.outset(blur), |list| {
            list.add_shadow(rect, radius, blur, color);
        });
    }

    /// Runs `draw` once for each side of a rounded rectangle, clipped to what is within `reach` but
    /// not inside of it.
    fn outside_of(&mut self, rect: Rect, radius: f32, reach: Rect, draw: impl Fn(&mut DrawList)) {
        let inside_corner = self.radii(radius).top_left * (1.0 - SQRT_2 * 0.5);
        let inner = rect.inset(inside_corner);

        let bands = [
            Rect::new(reach.x, reach.y, reach.w, inner.y - reach.y),
            Rect::new(
                reach.x,
                inner.bottom(),
                reach.w,
                reach.bottom() - inner.bottom(),
            ),
            Rect::new(reach.x, inner.y, inner.x - reach.x, inner.h),
            Rect::new(
                inner.right(),
                inner.y,
                reach.right() - inner.right(),
                inner.h,
            ),
        ];

        let list = self.list();
        for band in bands {
            list.clipped(band, &draw);
        }
    }

    // ---- Glass ----------------------------------------------------------------------------------

    /// A glass surface: what is behind it, blurred, under a tint of the popup colour. It is solid
    /// while glass is turned off.
    pub fn glass(&mut self, rect: Rect, radii: CornerRadii, surface: GlassSurface) {
        self.glass_blur(rect, radii, surface);
        self.glass_tint(rect, radii, surface);
    }

    /// Glass with a lit top edge and a border, for surfaces that float above the rest.
    pub fn framed_glass(&mut self, rect: Rect, radius: f32, surface: GlassSurface) {
        const SHINE: Color = Color::rgba(255, 255, 255, 10);

        let radii = self.radii(radius);
        let border = self.theme().border;
        let corner = radii.top_left.max(radii.top_right);

        self.glass(rect, radii, surface);

        // The edge of liquid glass catches the light by itself.
        if self.style().glass.kind != GlassKind::Liquid {
            self.hline(rect.x + corner, rect.right() - corner, rect.y + 1.0, SHINE);
        }

        self.glass_edge(rect, radii, border, 0.0);
    }

    /// A small glass control with a thin rim, brighter the more it is `lit`.
    pub fn glass_control(&mut self, rect: Rect, radius: f32, lit: f32) {
        const RIM: u8 = 46;
        const RIM_LIT: u8 = 90;

        let radii = self.radii(radius);
        let text = self.theme().text;
        let rim = text
            .with_alpha(RIM)
            .mix_with_alpha(text.with_alpha(RIM_LIT), lit);

        self.glass(rect, radii, GlassSurface::Soft);
        self.rect_with_radii(rect, radii, text.faded_by(visuals::POPUP_ROW_LIFT * lit));
        self.glass_edge(rect, radii, rim, lit);
    }

    /// The edge of a glass surface: a thin `line`, or a paler one on liquid glass, which catches the
    /// light by itself. That one gets brighter the more the surface is `lit`.
    pub fn glass_edge(&mut self, rect: Rect, radii: CornerRadii, line: Color, lit: f32) {
        if self.style().glass.kind == GlassKind::Liquid {
            self.liquid_edge(rect, radii, lit);
        } else {
            self.outline_with_radii(rect, radii, 1.0, line);
        }
    }

    /// Keeps the shape of liquid glass in sight where there is nothing for it to bend.
    fn liquid_edge(&mut self, rect: Rect, radii: CornerRadii, lit: f32) {
        /// The strength of the line at rest and when lit. White needs more to show on a light theme.
        const ON_DARK: (f32, f32) = (0.08, 0.2);
        const ON_LIGHT: (f32, f32) = (0.4, 0.75);

        /// The line around the glass on light themes, where white alone has no contrast.
        const CONTOUR: f32 = 0.14;

        let theme = *self.theme();
        let (resting, bright) = if theme.is_light() { ON_LIGHT } else { ON_DARK };

        if theme.is_light() {
            let around = rect.outset(1.0);
            self.outline_with_radii(around, radii.outset(1.0), 1.0, theme.tint(CONTOUR));
        }

        let share = lerp(resting, bright, lit);
        self.outline_with_radii(rect, radii, 1.0, Color::WHITE.with_alpha(to_alpha(share)));
    }

    /// Dims and blurs everything behind a dialog, by `amount`.
    pub fn dialog_backdrop(&mut self, rect: Rect, amount: f32) {
        /// The dialog is glass as well, and shows nothing if all that is behind it is dark.
        const BLURRED_SCRIM_SHARE: f32 = 0.32;

        let glass = self.style().glass;
        let scrim = self.theme().scrim;
        let share = if glass.blurs() {
            let alpha = to_alpha(self.opacity * amount);
            let spread = glass.spread(GlassSurface::Backdrop);
            self.list()
                .add_blurred_backdrop(rect, CornerRadii::SQUARE, spread, alpha);

            BLURRED_SCRIM_SHARE
        } else {
            1.0
        };

        self.rect_with_radii(rect, CornerRadii::SQUARE, scrim.faded_by(amount * share));
    }

    /// Blurs what is behind a glass surface, if glass is turned on. The [tint](Self::glass_tint)
    /// comes on top.
    pub fn glass_blur(&mut self, rect: Rect, radii: CornerRadii, surface: GlassSurface) {
        let spread = self.style().glass.spread(surface);
        self.blur_behind(rect, radii, surface, spread);
    }

    /// Tints a glass surface. It is solid while glass is turned off.
    pub fn glass_tint(&mut self, rect: Rect, radii: CornerRadii, surface: GlassSurface) {
        let opacity = self.style().glass.opacity(surface);
        self.tint_glass(rect, radii, opacity);
    }

    /// `color` as the fill of something that sits on a glass surface, such as a text field, so that
    /// the glass shows through. It stays solid while glass is turned off.
    pub fn on_glass(&self, color: Color) -> Color {
        color.faded_by(self.style().glass.opacity(GlassSurface::Inlay))
    }

    /// A card whose glass gets as dense as that of anything else that is held, on its way up.
    pub(crate) fn lifted_card(&mut self, rect: Rect, radii: CornerRadii, lift: f32) {
        let glass = self.style().glass;
        let on_the_way = |of: fn(&Glass, GlassSurface) -> f32| {
            lerp(
                of(&glass, GlassSurface::Card),
                of(&glass, GlassSurface::Held),
                lift,
            )
        };

        self.blur_behind(rect, radii, GlassSurface::Card, on_the_way(Glass::spread));
        self.tint_glass(rect, radii, on_the_way(Glass::opacity));
    }

    fn blur_behind(&mut self, rect: Rect, radii: CornerRadii, surface: GlassSurface, spread: f32) {
        let glass = self.style().glass;
        let alpha = to_alpha(self.opacity);

        match glass.kind {
            GlassKind::Off => {}

            GlassKind::Frosted => {
                if glass.blurs() {
                    self.list().add_blurred_backdrop(rect, radii, spread, alpha);
                }
            }

            GlassKind::Liquid => {
                let lens = surface.lens(spread, self.theme().is_light());
                self.list().add_liquid_glass(rect, radii, lens, alpha);
            }
        }
    }

    fn tint_glass(&mut self, rect: Rect, radii: CornerRadii, opacity: f32) {
        let color = self.theme().popup.with_alpha(to_alpha(opacity));
        self.rect_with_radii(rect, radii, color);
    }

    // ---- Text -----------------------------------------------------------------------------------

    /// The width of a line of text.
    pub fn text_width(&self, style: TextStyle, text: &str) -> f32 {
        self.ctx.text_width(style, text)
    }

    /// The width of text with `tracking` extra pixels between its letters.
    pub fn tracked_text_width(&self, style: TextStyle, text: &str, tracking: f32) -> f32 {
        self.ctx.fonts().map_or(0.0, |fonts| {
            crate::text::measure_tracked(style.font(fonts), text, tracking)
        })
    }

    /// The size of `text` wrapped to `max_width`, up to `max_lines` lines.
    pub fn wrapped_text_size(
        &self,
        style: TextStyle,
        text: &str,
        max_width: f32,
        max_lines: usize,
    ) -> Vec2 {
        self.ctx
            .wrapped_text_size(style, text, max_width, max_lines)
    }

    /// The height of a line of text.
    pub fn line_height(&self, style: TextStyle) -> f32 {
        self.ctx.line_height(style)
    }

    /// Draws one line of text with its top-left corner at `position`. Returns the area it covers.
    pub fn text(&mut self, position: Vec2, style: TextStyle, text: &str, color: Color) -> Rect {
        let width = self.ctx.text_width(style, text);
        let height = self.ctx.line_height(style);
        let rect = Rect::new(position.x, position.y, width, height);
        self.text_in(rect, Align2::LEFT_CENTER, style, text, color);
        rect
    }

    /// Draws one line of text whose letters each have their own colour. `color_of` gets the number
    /// of letters before the one to draw.
    pub(crate) fn text_by_letter(
        &mut self,
        position: Vec2,
        style: TextStyle,
        text: &str,
        color_of: impl Fn(usize) -> Color,
    ) {
        let opacity = self.opacity;
        let height = self.ctx.line_height(style);
        let parts = self.parts();
        let Some(fonts) = parts.fonts else {
            return;
        };

        let font = style.font(fonts);
        let line = Rect::new(position.x, position.y, 0.0, height);
        let baseline = Vec2::new(line.x, font.centered_baseline(line));

        // The letters come in order, so counting goes on from the last one.
        let mut offsets = text.char_indices().map(|(offset, _)| offset).enumerate();
        let color_at = |offset| {
            let letter = offsets
                .find(|(_, start)| *start == offset)
                .map_or(0, |(letter, _)| letter);

            color_of(letter).faded_by(opacity)
        };

        crate::text::draw_colored(parts.list, font, baseline, text, 0.0, color_at);
    }

    /// Draws one line of text aligned inside `rect` (vertically centred on its line), cut short
    /// with an ellipsis if it does not fit.
    pub fn text_in(
        &mut self,
        rect: Rect,
        align: Align2,
        style: TextStyle,
        text: &str,
        color: Color,
    ) {
        self.text_tracked_in(rect, align, style, text, 0.0, color);
    }

    /// Like [`Painter::text_in`] with `tracking` extra pixels between letters, for small capitals.
    pub fn text_tracked_in(
        &mut self,
        rect: Rect,
        align: Align2,
        style: TextStyle,
        text: &str,
        tracking: f32,
        color: Color,
    ) {
        let color = self.fade(color);
        let parts = self.parts();
        let Some(fonts) = parts.fonts else {
            return;
        };

        let font = style.font(fonts);
        let width = crate::text::measure_tracked(font, text, tracking);
        let line = font.line_height();
        let line_box = Rect::new(rect.x, align.y.place(rect.y, rect.h, line), rect.w, line);
        let baseline_y = font.centered_baseline(line_box);

        if tracking == 0.0 && width > rect.w + 0.5 {
            crate::text::draw_truncated(
                parts.list,
                font,
                Vec2::new(rect.x, baseline_y),
                text,
                rect.w,
                color,
            );

            return;
        }

        let x = parts.list.snap(align.x.place(rect.x, rect.w, width));
        crate::text::draw_tracked(
            parts.list,
            font,
            Vec2::new(x, baseline_y),
            text,
            tracking,
            color,
        );
    }

    /// Draws text on the baseline that a line of `line_style` has in `rect`, so text in several
    /// styles can stand on one line.
    pub(crate) fn text_on_line_of(
        &mut self,
        line_style: TextStyle,
        rect: Rect,
        style: TextStyle,
        text: &str,
        tracking: f32,
        color: Color,
    ) {
        let color = self.fade(color);
        let parts = self.parts();
        let Some(fonts) = parts.fonts else {
            return;
        };

        let font = style.font(fonts);
        let baseline = Vec2::new(rect.x, line_style.font(fonts).centered_baseline(rect));

        if tracking > 0.0 {
            crate::text::draw_tracked(parts.list, font, baseline, text, tracking, color);
        } else {
            crate::text::draw_truncated(parts.list, font, baseline, text, rect.w, color);
        }
    }

    /// Draws text wrapped to `width`, starting at `position`, up to `max_lines` lines. Returns the
    /// height used.
    pub fn text_wrapped(
        &mut self,
        position: Vec2,
        width: f32,
        style: TextStyle,
        text: &str,
        color: Color,
        max_lines: usize,
    ) -> f32 {
        let color = self.fade(color);
        let parts = self.parts();
        let Some(fonts) = parts.fonts else {
            return 0.0;
        };

        let font = style.font(fonts);
        let first = Rect::new(position.x, position.y, width, font.line_height());
        let baseline = Vec2::new(position.x, font.centered_baseline(first));
        crate::text::draw_wrapped(parts.list, font, baseline, width, text, color, max_lines)
    }

    /// A sample of another font, centred vertically in `rect` and cut off at its right edge.
    pub(crate) fn font_sample(&mut self, rect: Rect, sample: &FontSample, color: Color) {
        let color = self.fade(color);
        let parts = self.parts();
        let Some(fonts) = parts.fonts else {
            return;
        };

        let baseline = Vec2::new(rect.x, sample.centered_baseline(rect));
        crate::text::draw_sample(parts.list, fonts, baseline, sample, rect.w, color);
    }

    // ---- Icons and images -----------------------------------------------------------------------

    /// A built-in icon, scaled to fit `rect` and tinted `color`.
    pub fn icon(&mut self, rect: Rect, icon: Icon, color: Color) {
        self.rotated_icon(rect, icon, 0.0, color);
    }

    /// A built-in icon turned by `turns` full turns clockwise.
    pub fn rotated_icon(&mut self, rect: Rect, icon: Icon, turns: f32, color: Color) {
        let color = self.fade(color);
        let parts = self.parts();
        let Some(fonts) = parts.fonts else {
            return;
        };

        let list = parts.list;
        let scale = list.pixel_scale();
        let pixels = (rect.w.min(rect.h) * scale).round() as u32;

        let (Some(texture), Some(glyph)) = (fonts.body.texture(), fonts.icon(icon, pixels)) else {
            return;
        };

        let size = glyph.pixels as f32 / scale;
        let square = Rect::new(
            list.snap(rect.center().x - size * 0.5),
            list.snap(rect.center().y - size * 0.5),
            size,
            size,
        );

        if turns == 0.0 {
            list.add_glyph_quad(square, texture, glyph.uv, color);
        } else {
            list.add_rotated_image(square, turns * TAU, texture, color, glyph.uv);
        }
    }

    /// An image, tinted (white draws it as is), with rounded corners.
    pub fn image(&mut self, rect: Rect, texture: TextureId, tint: Color, radius: f32, uv: UvRect) {
        let tint = self.fade(tint);
        let radii = self.radii(radius);
        self.list().add_image(rect, texture, tint, radii, uv);
    }

    /// A soft, dark silhouette of an image, to go behind art with glowing parts. Light only shows
    /// against something darker, so on a light theme such art looks washed out without it. Dark
    /// themes need nothing and get nothing.
    pub fn glow_backing(&mut self, rect: Rect, texture: TextureId, opacity: f32, uv: UvRect) {
        /// The opacity right behind the art.
        const CORE: f32 = 0.6;

        /// The opacity of each copy that softens the edges.
        const SOFT: f32 = 0.05;
        const COPIES: usize = 12;

        /// The reach of the soft edge, as a share of the image's size.
        const REACH: f32 = 0.022;

        if !self.theme().is_light() {
            return;
        }

        let core = Color::BLACK.faded_by(CORE * opacity);
        let soft = Color::BLACK.faded_by(SOFT * opacity);
        let reach = rect.w.max(rect.h) * REACH;

        for copy in 0..COPIES {
            let (sin, cos) = (copy as f32 / COPIES as f32 * TAU).sin_cos();
            let around = rect.translate(Vec2::new(cos, sin) * reach);

            self.image(around, texture, soft, 0.0, uv);
        }

        self.image(rect, texture, core, 0.0, uv);
    }

    /// An image with a different tint at each corner, for fading art into the background. Its radii
    /// are used as they are, whatever the user's corner preference is.
    pub fn shaded_image(
        &mut self,
        rect: Rect,
        texture: TextureId,
        radii: CornerRadii,
        uv: UvRect,
        gradient: Gradient,
    ) {
        let gradient = Gradient {
            top_left: self.fade(gradient.top_left),
            top_right: self.fade(gradient.top_right),
            bottom_left: self.fade(gradient.bottom_left),
            bottom_right: self.fade(gradient.bottom_right),
        };

        self.list()
            .add_shaded_image(rect, texture, radii, uv, gradient);
    }

    // ---- Vector glyphs --------------------------------------------------------------------------

    /// The arrow of a pressed Caps Lock key.
    pub fn caps_lock(&mut self, rect: Rect, color: Color) {
        const GRID: f32 = 24.0;
        const ARROW: [(f32, f32); 7] = [
            (9.0, 11.5),
            (5.0, 11.5),
            (12.0, 4.0),
            (19.0, 11.5),
            (15.0, 11.5),
            (15.0, 16.0),
            (9.0, 16.0),
        ];

        const BAR_Y: f32 = 20.0;

        let color = self.fade(color);
        let size = rect.w.min(rect.h);
        let unit = size / GRID;
        let thickness = glyph_stroke(size);
        let overhang = thickness * 0.5;
        let at = |x: f32, y: f32| Vec2::new(rect.x + x * unit, rect.y + y * unit);
        let arrow = ARROW.map(|(x, y)| at(x, y));
        let bar_start = at(9.0, BAR_Y) - Vec2::new(overhang, 0.0);
        let bar_end = at(15.0, BAR_Y) + Vec2::new(overhang, 0.0);

        let list = self.list();
        list.add_closed_stroke(&arrow, thickness, color);
        list.add_line(bar_start, bar_end, thickness, color);
    }

    /// An exclamation mark in a ring.
    pub fn alert(&mut self, rect: Rect, color: Color) {
        const STEM_TOP: f32 = 0.5;
        const STEM_BOTTOM: f32 = 0.12;
        const DOT_TOP: f32 = 0.38;

        let size = rect.w.min(rect.h);
        let thickness = glyph_stroke(size);
        let radius = (size - thickness) * 0.5;
        let center = rect.center();

        self.ring(center, radius, thickness, color);
        self.line(
            Vec2::new(center.x, center.y - radius * STEM_TOP),
            Vec2::new(center.x, center.y + radius * STEM_BOTTOM),
            thickness,
            color,
        );

        self.rect_with_radii(
            Rect::new(
                center.x - thickness * 0.5,
                center.y + radius * DOT_TOP,
                thickness,
                thickness,
            ),
            CornerRadii::SQUARE,
            color,
        );
    }

    /// A small × in the middle of `rect`, for clear buttons.
    pub fn small_cross(&mut self, rect: Rect, color: Color) {
        const ARM: f32 = 0.24;
        const STROKE: f32 = 0.09;
        const MIN_STROKE: f32 = 2.0;

        let size = rect.w.min(rect.h);
        let arms = rect.centered(size * ARM * 2.0, size * ARM * 2.0);

        self.cross(arms, (rect.h * STROKE).max(MIN_STROKE), color);
    }

    /// A chevron filling `rect`.
    pub fn chevron(&mut self, rect: Rect, pointing: Pointing, thickness: f32, color: Color) {
        let color = self.fade(color);
        let center = rect.center();
        let (a, tip, b) = match pointing {
            Pointing::Down => (
                Vec2::new(rect.x, rect.y),
                Vec2::new(center.x, rect.bottom()),
                Vec2::new(rect.right(), rect.y),
            ),
            Pointing::Up => (
                Vec2::new(rect.x, rect.bottom()),
                Vec2::new(center.x, rect.y),
                Vec2::new(rect.right(), rect.bottom()),
            ),
            Pointing::Right => (
                Vec2::new(rect.x, rect.y),
                Vec2::new(rect.right(), center.y),
                Vec2::new(rect.x, rect.bottom()),
            ),
            Pointing::Left => (
                Vec2::new(rect.right(), rect.y),
                Vec2::new(rect.x, center.y),
                Vec2::new(rect.right(), rect.bottom()),
            ),
        };

        let list = self.list();
        list.add_line(a, tip, thickness, color);
        list.add_line(tip, b, thickness, color);
    }

    /// A check mark in the middle of `rect`.
    pub fn check(&mut self, rect: Rect, color: Color) {
        self.check_drawn(rect, 1.0, color);
    }

    /// Like [`Painter::check`], but only as much of it as a pen has drawn after `progress` of the
    /// way, from 0 to 1.
    pub fn check_drawn(&mut self, rect: Rect, progress: f32, color: Color) {
        const WIDTH: f32 = 0.7;
        const HEIGHT: f32 = 0.62;
        const STROKE: f32 = 0.125;
        const MIN_STROKE: f32 = 1.5;

        let size = rect.w.min(rect.h);
        let mark = rect.centered(size * WIDTH, size * HEIGHT);

        self.check_stroke(mark, progress, (size * STROKE).max(MIN_STROKE), color);
    }

    /// The part of a check mark that a pen has drawn after `progress` of the way, from 0 to 1. The
    /// pen starts at the top right, goes down to the corner and ends at the left. The mark has
    /// round ends and fills `rect` once it is complete.
    pub fn check_stroke(&mut self, rect: Rect, progress: f32, thickness: f32, color: Color) {
        /// The start, the corner and the end, as shares of the rectangle.
        const START: Vec2 = Vec2::new(1.0, 0.12);
        const CORNER: Vec2 = Vec2::new(0.35, 0.88);
        const END: Vec2 = Vec2::new(0.0, 0.53);

        if progress <= 0.0 {
            return;
        }

        let color = self.fade(color);
        let list = self.list();
        let point = |share: Vec2| rect.origin() + Vec2::new(rect.w * share.x, rect.h * share.y);
        let (start, corner, end) = (point(START), point(CORNER), point(END));

        let first = start.distance(corner);
        let second = corner.distance(end);
        let mut left = (first + second) * progress.min(1.0);

        let radius = thickness * 0.5;
        let dot = |list: &mut DrawList, center: Vec2| {
            let square = Rect::new(center.x, center.y, 0.0, 0.0).outset(radius);
            list.add_rounded_rect(square, CornerRadii::all(radius), color);
        };

        dot(list, start);

        for (from, to, length) in [(start, corner, first), (corner, end, second)] {
            if left <= 0.0 || length <= 0.0 {
                break;
            }

            let tip = from + (to - from) * (left / length).min(1.0);
            dot(list, tip);
            list.add_line(from, tip, thickness, color);
            left -= length;
        }
    }

    /// An × filling `rect`, drawn with lines `thickness` wide.
    pub fn cross(&mut self, rect: Rect, thickness: f32, color: Color) {
        let color = self.fade(color);
        let list = self.list();
        list.add_line(
            rect.origin(),
            Vec2::new(rect.right(), rect.bottom()),
            thickness,
            color,
        );

        list.add_line(
            Vec2::new(rect.x, rect.bottom()),
            Vec2::new(rect.right(), rect.y),
            thickness,
            color,
        );
    }

    /// A magnifying glass, for search fields.
    pub fn magnifier(&mut self, rect: Rect, color: Color) {
        const SEGMENTS: u32 = 20;

        let color = self.fade(color);
        let size = rect.w.min(rect.h);
        let thickness = (size * 0.11).max(1.5);
        let radius = size * 0.34;
        let center = Vec2::new(
            rect.x + radius + thickness * 0.5,
            rect.y + radius + thickness * 0.5,
        );

        let list = self.list();
        let mut previous = Vec2::new(center.x + radius, center.y);
        for segment in 1..=SEGMENTS {
            let angle = segment as f32 / SEGMENTS as f32 * TAU;
            let point = Vec2::new(
                center.x + radius * angle.cos(),
                center.y + radius * angle.sin(),
            );

            list.add_line(previous, point, thickness, color);
            previous = point;
        }

        let handle_start = radius * SQRT_2 * 0.5;
        list.add_line(
            Vec2::new(center.x + handle_start, center.y + handle_start),
            Vec2::new(rect.x + size, rect.y + size),
            thickness,
            color,
        );
    }

    /// A solid triangle filling `rect` and pointing right, for play buttons.
    pub fn play(&mut self, rect: Rect, color: Color) {
        self.triangle(
            rect.origin(),
            Vec2::new(rect.right(), rect.center().y),
            Vec2::new(rect.x, rect.bottom()),
            color,
        );
    }

    /// The outline of a square, which windows use for their maximize button.
    pub fn maximize_glyph(&mut self, rect: Rect, color: Color) {
        let color = self.fade(color);
        let square = self.snapped(rect);

        self.list()
            .add_rect_outline(square, WINDOW_GLYPH_STROKE, color);
    }

    /// Two overlapping squares, which a maximized window shows on that button instead.
    pub fn restore_glyph(&mut self, rect: Rect, color: Color) {
        const SQUARE_SHARE: f32 = 0.8;
        const OFFSET_SHARE: f32 = 0.3;

        let square = rect.centered(rect.w * SQUARE_SHARE, rect.h * SQUARE_SHARE);
        let offset = rect.w * OFFSET_SHARE;

        self.maximize_glyph(square.translate(Vec2::new(offset, -offset)), color);
        self.maximize_glyph(square.translate(Vec2::new(-offset, offset)), color);
    }

    /// `rect` moved onto whole physical pixels, so thin lines stay crisp.
    pub(crate) fn snapped(&mut self, rect: Rect) -> Rect {
        let list = self.list();
        Rect::new(list.snap(rect.x), list.snap(rect.y), rect.w, rect.h)
    }

    /// The strip of `whole` between two shares of its width and two of its height. Strips meet
    /// between two pixels, because a seam in the middle of one shows as a faint line.
    pub(crate) fn strip_of(&mut self, whole: Rect, across: (f32, f32), down: (f32, f32)) -> Rect {
        let list = self.list();

        // The outer edges stay where they are, so that the strips fill all of it.
        let cut = |start: f32, length: f32, share: f32| {
            if share > 0.0 && share < 1.0 {
                list.snap(start + length * share)
            } else {
                start + length * share
            }
        };

        let (left, right) = (
            cut(whole.x, whole.w, across.0),
            cut(whole.x, whole.w, across.1),
        );

        let (top, bottom) = (cut(whole.y, whole.h, down.0), cut(whole.y, whole.h, down.1));

        Rect::new(left, top, right - left, bottom - top)
    }

    /// The outline of a circle, drawn with a line `thickness` wide.
    pub fn ring(&mut self, center: Vec2, radius: f32, thickness: f32, color: Color) {
        let color = self.fade(color);
        self.list()
            .add_ring(center, radius + thickness * 0.5, thickness, color);
    }

    /// Part of a circle's outline, from `start` to `end` in radians, clockwise on screen.
    pub fn arc(
        &mut self,
        center: Vec2,
        radius: f32,
        start: f32,
        end: f32,
        thickness: f32,
        color: Color,
    ) {
        // Enough segments that the arc looks smooth at any size, without wasting vertices on
        // small ones.
        let sweep = (end - start).abs();
        let segments = ((radius * sweep * 0.5).ceil() as u32).clamp(6, 96);

        let color = self.fade(color);
        let list = self.list();
        let point = |angle: f32| {
            Vec2::new(
                center.x + radius * angle.cos(),
                center.y + radius * angle.sin(),
            )
        };

        let mut previous = point(start);
        for segment in 1..=segments {
            let angle = start + (end - start) * segment as f32 / segments as f32;
            let next = point(angle);
            list.add_line(previous, next, thickness, color);
            previous = next;
        }
    }
}

/// The stroke width of a small vector glyph.
fn glyph_stroke(size: f32) -> f32 {
    const SHARE: f32 = 0.09;
    const MIN: f32 = 1.25;

    (size * SHARE).max(MIN)
}

impl std::fmt::Debug for Painter<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Painter")
            .field("layer", &self.layer)
            .field("opacity", &self.opacity)
            .finish_non_exhaustive()
    }
}
