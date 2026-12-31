//! The draw list: one frame of geometry, batched into as few GPU draw calls as possible.
//!
//! Widgets describe what they look like by calling `add_*` methods in back-to-front order. Each
//! call appends vertices and indices to shared buffers and either extends the current
//! [`DrawCommand`] or, when the shader, texture, clip or effect parameters change, starts a new
//! one. The renderer then uploads both buffers once and issues one indexed draw per command.
//!
//! Rounded shapes are tessellated into triangle fans and smoothed by the renderer's 4×
//! multisampling. Soft shadows and glass are evaluated per pixel by dedicated shaders
//! instead, because no amount of tessellation produces a Gaussian edge.

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::OnceLock;

use crate::geometry::lerp;
use crate::graphics::texture::TextureId;
use crate::{Color, CornerRadii, Rect, Vec2, choices};

/// Straight segments used for each rounded corner.
const CORNER_SEGMENTS: usize = 14;
const POINTS_PER_CORNER: usize = CORNER_SEGMENTS + 1;
const ROUNDED_POINT_COUNT: usize = POINTS_PER_CORNER * 4;
const MAX_CLIP_DEPTH: usize = 8;
const MAX_TRANSFORM_DEPTH: usize = 4;

/// A shape at least this opaque hides whatever text is under the truncation probe.
const COVERING_ALPHA: u8 = 96;

/// Pattern swatches smuggle their pattern number through the u coordinate in steps of this size.
const SWATCH_CODE: f32 = 8192.0;

/// One vertex as the GPU reads it: a logical-pixel position, a texture coordinate and an RGBA
/// colour.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 2],

    /// Texture coordinate, or effect-specific data for shaders that do not sample a texture.
    pub uv: [f32; 2],

    /// Colour packed by [`Color::to_packed`].
    pub color: u32,
}

/// Which fragment shader a command uses. The renderer has one pipeline per kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShaderKind {
    /// Flat vertex colour.
    Solid,

    /// A texture multiplied by the vertex colour. Also used for text.
    Textured,

    /// The saturation and value square of a colour picker, for the hue in the vertex colour's red
    /// and green channels.
    ColorPicker,

    /// A Gaussian-blurred rounded rectangle.
    Shadow,

    /// The window background with its optional pattern, light and grain.
    Backdrop,

    /// A blurred copy of everything drawn so far, clipped to a rounded rectangle: frosted glass.
    BackdropBlur,

    /// The same with a rim that bends the picture and catches the light: liquid glass.
    LiquidGlass,
}

impl ShaderKind {
    /// Whether commands of this kind carry [`RoundedBoxParams`] that must match for two commands to
    /// merge.
    fn uses_rounded_box(self) -> bool {
        matches!(self, Self::Shadow | Self::BackdropBlur | Self::LiquidGlass)
    }
}

choices! {
    /// The pattern drawn over the window background. The backdrop shaders number patterns in this
    /// order, so a new one goes to the end and gets the next number in each of them.
    pub enum BackgroundStyle {
        #[default]
        None = "none", "None";
        Dots = "dots", "Dots";
        Grid = "grid", "Grid";
        Lines = "lines", "Lines";
        Polka = "polka", "Polka";
        Topography = "topography", "Topography";
        Starfield = "starfield", "Starfield";
        Scanlines = "scanlines", "Scanlines";
        Crosshatch = "crosshatch", "Crosshatch";
        BarbedWire = "barbed_wire", "Barbed wire";
        Waves = "waves", "Waves";
        Checker = "checker", "Checker";
        Triangles = "triangles", "Triangles";
        Herringbone = "herringbone", "Herringbone";

        /// Overlapping circles with arcs in them, known as seigaiha.
        Scales = "scales", "Scales";

        Bricks = "bricks", "Bricks";
    }
}

impl BackgroundStyle {
    /// The number the backdrop shader uses for this pattern.
    pub fn shader_index(self) -> u32 {
        self as u32
    }
}

/// What liquid glass does to the picture behind it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Lens {
    /// The blur as a Gaussian sigma in logical pixels.
    pub spread: f32,

    /// The width of the rim that bends the picture, in logical pixels.
    pub depth: f32,

    /// How much the glass evens out what is behind it, so that text on it stays readable. Above 0
    /// it darkens what is bright, for light text, and below 0 it brightens what is dark. It has to
    /// be greater than -1.
    pub tone: f32,
}

/// The outline of a [`Lens`], as large as it is in the window.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LensShape {
    /// The radius of every corner, clockwise from the top left.
    pub radii: [f32; 4],

    /// The width of the rim that bends the picture.
    pub depth: f32,

    /// The [tone](Lens::tone) of the lens.
    pub tone: f32,
}

impl LensShape {
    const NONE: Self = Self {
        radii: [0.0; 4],
        depth: 0.0,
        tone: 0.0,
    };
}

/// Per-command parameters for the shadow, glass and backdrop shaders.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RoundedBoxParams {
    /// Width of the quad the shadow is drawn on, including its blur, or of the liquid glass.
    pub quad_width: f32,

    /// Height of the quad the shadow is drawn on, including its blur, or of the liquid glass.
    pub quad_height: f32,

    /// Corner radius of the shape casting the shadow.
    pub corner_radius: f32,

    /// Shadow blur, or glass blur sigma, in logical pixels.
    pub edge_width: f32,

    /// Width of the line along the edge that is all there is of the shape, or 0 for a filled one.
    pub line_width: f32,

    /// The scale of the window's background, up to 1 for its real size.
    pub backdrop_scale: f32,

    /// The visibility of the window's pattern, from 0 to 1.
    pub pattern_shown: f32,

    /// Whether this is a sample of a pattern, which looks the same whatever size the window's own
    /// pattern has.
    pub is_swatch: bool,

    /// The lens of liquid glass.
    pub lens: LensShape,
}

impl RoundedBoxParams {
    const fn backdrop(scale: f32, pattern_shown: f32) -> Self {
        Self {
            quad_width: 0.0,
            quad_height: 0.0,
            corner_radius: 0.0,
            edge_width: 0.0,
            line_width: 0.0,
            backdrop_scale: scale,
            pattern_shown,
            is_swatch: false,
            lens: LensShape::NONE,
        }
    }

    const fn swatch(scale: f32) -> Self {
        Self {
            is_swatch: true,
            ..Self::backdrop(scale, 1.0)
        }
    }
}

/// A run of indices drawn with one pipeline, texture and clip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawCommand {
    pub shader: ShaderKind,

    /// The texture sampled by [`ShaderKind::Textured`].
    pub texture: Option<TextureId>,

    /// The clip rectangle in logical pixels, if clipped.
    pub clip: Option<Rect>,

    /// First index in [`DrawList::indices`].
    pub index_offset: u32,

    pub index_count: u32,

    /// Effect parameters for shadows and glass.
    pub rounded_box: RoundedBoxParams,
}

/// A rectangle of texture coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UvRect {
    /// Left.
    pub u0: f32,

    /// Top.
    pub v0: f32,

    /// Right.
    pub u1: f32,

    /// Bottom.
    pub v1: f32,
}

impl UvRect {
    /// The whole texture.
    pub const FULL: Self = Self {
        u0: 0.0,
        v0: 0.0,
        u1: 1.0,
        v1: 1.0,
    };

    /// The same point everywhere, for shaders that read a value of their own from it.
    const fn everywhere(point: Vec2) -> Self {
        Self {
            u0: point.x,
            v0: point.y,
            u1: point.x,
            v1: point.y,
        }
    }

    /// The part of a texture with aspect `texture_aspect` that covers a box with aspect
    /// `box_aspect`, cropping evenly from both sides like CSS `object-fit: cover`.
    pub fn cover(box_aspect: f32, texture_aspect: f32) -> Self {
        if box_aspect <= 0.0 || texture_aspect <= 0.0 {
            return Self::FULL;
        }

        if texture_aspect > box_aspect {
            let cropped = (1.0 - box_aspect / texture_aspect) * 0.5;
            return Self {
                u0: cropped,
                v0: 0.0,
                u1: 1.0 - cropped,
                v1: 1.0,
            };
        }

        let cropped = (1.0 - texture_aspect / box_aspect) * 0.5;
        Self {
            u0: 0.0,
            v0: cropped,
            u1: 1.0,
            v1: 1.0 - cropped,
        }
    }

    /// Like [`UvRect::cover`], but keeps `focus` in view. It goes from 0 at the left and the top to
    /// 1 at the right and the bottom.
    pub fn cover_focused(box_aspect: f32, texture_aspect: f32, focus: Vec2) -> Self {
        let crop = Self::cover(box_aspect, texture_aspect);
        let (width, height) = (crop.u1 - crop.u0, crop.v1 - crop.v0);
        let (left, top) = ((1.0 - width) * focus.x, (1.0 - height) * focus.y);

        Self {
            u0: left,
            v0: top,
            u1: left + width,
            v1: top + height,
        }
    }

    fn at(self, rect: Rect, point: Vec2) -> [f32; 2] {
        [
            self.u0 + (self.u1 - self.u0) * (point.x - rect.x) / rect.w,
            self.v0 + (self.v1 - self.v0) * (point.y - rect.y) / rect.h,
        ]
    }
}

/// The four corner colours of a gradient.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(missing_docs, reason = "the colours are named after their corners")]
pub struct Gradient {
    pub top_left: Color,
    pub top_right: Color,
    pub bottom_left: Color,
    pub bottom_right: Color,
}

impl Gradient {
    /// The same colour everywhere.
    pub const fn flat(color: Color) -> Self {
        Self {
            top_left: color,
            top_right: color,
            bottom_left: color,
            bottom_right: color,
        }
    }

    /// From `top` down to `bottom`.
    pub const fn vertical(top: Color, bottom: Color) -> Self {
        Self {
            top_left: top,
            top_right: top,
            bottom_left: bottom,
            bottom_right: bottom,
        }
    }

    /// From `left` across to `right`.
    pub const fn horizontal(left: Color, right: Color) -> Self {
        Self {
            top_left: left,
            top_right: right,
            bottom_left: left,
            bottom_right: right,
        }
    }

    /// The colour that the gradient has at `point` when it fills `rect`.
    fn at(self, rect: Rect, point: Vec2) -> Color {
        let across = (point.x - rect.x) / rect.w;
        let down = (point.y - rect.y) / rect.h;

        let top = self.top_left.mix_with_alpha(self.top_right, across);
        let bottom = self.bottom_left.mix_with_alpha(self.bottom_right, across);
        top.mix_with_alpha(bottom, down)
    }
}

/// A uniform scale applied to everything drawn while it is pushed: `point * factor + offset`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Transform {
    offset: Vec2,
    factor: f32,
}

impl Transform {
    const IDENTITY: Self = Self {
        offset: Vec2::ZERO,
        factor: 1.0,
    };

    fn point(self, point: Vec2) -> Vec2 {
        Vec2::new(
            point.x * self.factor + self.offset.x,
            point.y * self.factor + self.offset.y,
        )
    }

    fn rect(self, rect: Rect) -> Rect {
        let origin = self.point(rect.origin());
        Rect::new(
            origin.x,
            origin.y,
            rect.w * self.factor,
            rect.h * self.factor,
        )
    }
}

/// A piece of text that was cut short with an ellipsis and lies under the truncation probe.
#[derive(Debug, Clone, PartialEq)]
pub struct TruncatedText {
    /// The bounds of the visible part of the text, in logical pixels.
    pub bounds: Rect,

    pub text: String,
    covers_when_drawn: u32,
}

/// One frame of geometry, in as few draw calls as possible.
///
/// Shapes are added from back to front. Applications draw through a [`Painter`](crate::Painter),
/// which knows the clip, the opacity and the theme.
#[derive(Debug, Clone)]
pub struct DrawList {
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
    commands: Vec<DrawCommand>,
    open: Option<DrawCommand>,

    clip_stack: Vec<Rect>,
    transform: Transform,
    transform_stack: Vec<Transform>,

    pixel_scale: f32,
    user_roundness: f32,
    corner_roundness: f32,

    probe: Option<Vec2>,
    probe_cover_count: u32,
    truncated: Option<TruncatedText>,

    open_slots: u32,
}

/// A place in a [`DrawList`] reserved with [`DrawList::reserve_slot`], filled later with shapes
/// that must appear behind everything drawn since.
///
/// Containers use slots to paint their background after laying out their children, once the
/// background's size is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use = "a reserved slot must be filled with `DrawList::fill_slot`"]
pub struct DrawSlot {
    command: usize,
    index: usize,
    depth: u32,
}

/// A slot being filled. See [`DrawList::begin_fill`].
#[derive(Debug, Clone, Copy)]
#[must_use = "pass it to DrawList::end_fill"]
pub struct SlotFill {
    slot: DrawSlot,
    first_command: usize,
    first_index: usize,
}

impl Default for DrawList {
    fn default() -> Self {
        Self::with_capacity(16_384, 32_768)
    }
}

impl DrawList {
    /// A draw list with room for the given number of vertices and indices before it has to grow.
    pub fn with_capacity(vertices: usize, indices: usize) -> Self {
        Self {
            vertices: Vec::with_capacity(vertices),
            indices: Vec::with_capacity(indices),
            commands: Vec::with_capacity(256),
            open: None,
            clip_stack: Vec::with_capacity(MAX_CLIP_DEPTH),
            transform: Transform::IDENTITY,
            transform_stack: Vec::with_capacity(MAX_TRANSFORM_DEPTH),
            pixel_scale: 1.0,
            user_roundness: 1.0,
            corner_roundness: 1.0,
            probe: None,
            probe_cover_count: 0,
            truncated: None,
            open_slots: 0,
        }
    }

    /// Empties the list for a new frame, keeping its allocations and settings.
    pub fn clear(&mut self) {
        self.vertices.clear();
        self.indices.clear();
        self.commands.clear();
        self.open = None;
        self.clip_stack.clear();
        self.transform = Transform::IDENTITY;
        self.transform_stack.clear();
        self.probe = None;
        self.probe_cover_count = 0;
        self.truncated = None;
        self.open_slots = 0;
    }

    /// Closes the last command. Call once after drawing and before rendering.
    pub fn finish(&mut self) {
        self.close_command();
        self.open = None;
    }

    /// The draw calls, in the order they are drawn.
    pub fn commands(&self) -> &[DrawCommand] {
        &self.commands
    }

    /// The smallest rectangle that everything drawn fits in, or nothing if the list is empty.
    pub fn bounds(&self) -> Option<Rect> {
        self.commands
            .iter()
            .filter_map(|command| self.command_bounds(command))
            .reduce(Rect::union)
    }

    /// The smallest rectangle that all that can be seen of `command` fits in, or `None` if nothing
    /// can.
    pub(crate) fn command_bounds(&self, command: &DrawCommand) -> Option<Rect> {
        let first = command.index_offset as usize;
        let indices = &self.indices[first..first + command.index_count as usize];

        let mut corners = indices
            .iter()
            .map(|index| self.vertices[*index as usize].position);

        let [mut left, mut top] = corners.next()?;
        let (mut right, mut bottom) = (left, top);

        for [x, y] in corners {
            (left, right) = (left.min(x), right.max(x));
            (top, bottom) = (top.min(y), bottom.max(y));
        }

        let drawn = Rect::new(left, top, right - left, bottom - top);
        let shown = command.clip.map_or(drawn, |clip| drawn.intersect(clip));
        (shown.w > 0.0 && shown.h > 0.0).then_some(shown)
    }

    /// The corners of every triangle, which the [indices](Self::indices) put together.
    pub fn vertices(&self) -> &[Vertex] {
        &self.vertices
    }

    /// Three places in the [vertices](Self::vertices) for each triangle.
    pub fn indices(&self) -> &[u32] {
        &self.indices
    }

    // ---- Frame settings -------------------------------------------------------------------------

    /// Sets the number of physical pixels per logical pixel, used for pixel snapping.
    pub fn set_pixel_scale(&mut self, scale: f32) {
        self.pixel_scale = scale.max(0.1);
    }

    /// The number of physical pixels per logical pixel.
    pub fn pixel_scale(&self) -> f32 {
        self.pixel_scale
    }

    /// Rounds a logical coordinate to the nearest physical pixel, which keeps hairlines and text
    /// crisp.
    pub fn snap(&self, value: f32) -> f32 {
        (value * self.pixel_scale).round() / self.pixel_scale
    }

    /// Sets the user's corner roundness preference: 0 is square, 1 is the designed radius.
    pub fn set_corner_roundness(&mut self, roundness: f32) {
        self.user_roundness = roundness.max(0.0);
        self.corner_roundness = self.user_roundness;
    }

    /// The user's corner roundness preference.
    pub fn user_roundness(&self) -> f32 {
        self.user_roundness
    }

    /// Runs `draw` with corners at a fixed roundness instead of the user's preference.
    ///
    /// Popups use this to keep their corners from looking toy-like when the user picks very round
    /// corners, while the buttons inside them still follow the preference.
    pub fn with_roundness<R>(&mut self, roundness: f32, draw: impl FnOnce(&mut Self) -> R) -> R {
        let previous = std::mem::replace(&mut self.corner_roundness, roundness.max(0.0));
        let result = draw(self);
        self.corner_roundness = previous;
        result
    }

    /// Switches to another roundness and returns the previous one, for callers that cannot use the
    /// closure of [`DrawList::with_roundness`].
    pub fn replace_roundness(&mut self, roundness: f32) -> f32 {
        std::mem::replace(&mut self.corner_roundness, roundness.max(0.0))
    }

    /// A designed corner radius adjusted for the current roundness.
    pub fn scaled_radius(&self, radius: f32) -> f32 {
        radius * self.corner_roundness
    }

    /// Equal corner radii adjusted for the current roundness.
    pub fn rounded(&self, radius: f32) -> CornerRadii {
        CornerRadii::all(self.scaled_radius(radius))
    }

    // ---- Composition ----------------------------------------------------------------------------

    /// Appends every shape of `other` on top of this list's shapes.
    ///
    /// Layers are recorded into separate lists and merged at the end of a frame, so a popup
    /// recorded early in a frame still draws over everything recorded after it.
    pub fn append(&mut self, other: &Self) {
        self.close_command();
        self.open = None;

        let vertex_base = self.vertices.len() as u32;
        let index_base = self.indices.len() as u32;

        self.vertices.extend_from_slice(&other.vertices);
        self.indices
            .extend(other.indices.iter().map(|index| index + vertex_base));

        self.commands
            .extend(other.commands.iter().map(|command| DrawCommand {
                index_offset: command.index_offset + index_base,
                ..*command
            }));
    }

    /// Reserves the current position for shapes drawn later with [`DrawList::fill_slot`].
    ///
    /// Slots nest: always fill the most recently reserved slot first.
    pub fn reserve_slot(&mut self) -> DrawSlot {
        self.close_command();
        self.open = None;

        let slot = DrawSlot {
            command: self.commands.len(),
            index: self.indices.len(),
            depth: self.open_slots,
        };

        self.open_slots += 1;
        slot
    }

    /// Draws with `draw`, then moves what it drew back to `slot`, behind everything drawn since the
    /// slot was reserved.
    pub fn fill_slot<R>(&mut self, slot: DrawSlot, draw: impl FnOnce(&mut Self) -> R) -> R {
        let filling = self.begin_fill(slot);
        let result = draw(self);
        self.end_fill(filling);
        result
    }

    /// Starts filling `slot`: shapes drawn until [`DrawList::end_fill`] move back to it. The split
    /// form of [`DrawList::fill_slot`], for callers that draw through something else that owns the
    /// list.
    pub fn begin_fill(&mut self, slot: DrawSlot) -> SlotFill {
        debug_assert_eq!(
            slot.depth + 1,
            self.open_slots,
            "fill the most recently reserved slot first"
        );

        self.open_slots = slot.depth;

        self.close_command();
        self.open = None;
        SlotFill {
            slot,
            first_command: self.commands.len(),
            first_index: self.indices.len(),
        }
    }

    /// Moves everything drawn since [`DrawList::begin_fill`] back to its slot.
    pub fn end_fill(&mut self, filling: SlotFill) {
        let SlotFill {
            slot,
            first_command,
            first_index,
        } = filling;

        self.close_command();
        self.open = None;
        let new_commands = self.commands.len() - first_command;
        let new_indices = self.indices.len() - first_index;

        if new_commands > 0 {
            self.commands[slot.command..].rotate_right(new_commands);
            self.indices[slot.index..].rotate_right(new_indices);

            // The commands after the slot are contiguous runs of indices, so their offsets follow
            // from their counts.
            let mut offset = slot.index as u32;
            for command in &mut self.commands[slot.command..] {
                command.index_offset = offset;
                offset += command.index_count;
            }
        }
    }

    // ---- Clipping, scaling and probing ----------------------------------------------------------

    /// Clips everything drawn until the matching [`DrawList::pop_clip`] to `rect`, intersected with
    /// any outer clip.
    pub fn push_clip(&mut self, rect: Rect) {
        debug_assert!(
            self.clip_stack.len() < MAX_CLIP_DEPTH,
            "clip stack overflow"
        );

        let clip = self.transform.rect(rect);
        let clip = self
            .clip_stack
            .last()
            .map_or(clip, |outer| outer.intersect(clip));

        self.clip_stack.push(clip);
    }

    /// Ends the innermost clip.
    pub fn pop_clip(&mut self) {
        debug_assert!(!self.clip_stack.is_empty(), "pop_clip without push_clip");
        self.clip_stack.pop();
    }

    /// Cuts off what `draw` draws outside of `rect`.
    pub fn clipped<R>(&mut self, rect: Rect, draw: impl FnOnce(&mut Self) -> R) -> R {
        self.push_clip(rect);
        let result = draw(self);
        self.pop_clip();
        result
    }

    /// Scales everything drawn until the matching [`DrawList::pop_scale`] by `factor` about
    /// `origin`.
    pub fn push_scale(&mut self, origin: Vec2, factor: f32) {
        debug_assert!(
            self.transform_stack.len() < MAX_TRANSFORM_DEPTH,
            "transform stack overflow"
        );

        self.transform_stack.push(self.transform);

        let pull = (1.0 - factor) * self.transform.factor;
        self.transform = Transform {
            offset: Vec2::new(
                self.transform.offset.x + origin.x * pull,
                self.transform.offset.y + origin.y * pull,
            ),
            factor: self.transform.factor * factor,
        };
    }

    /// Ends the innermost scale.
    pub fn pop_scale(&mut self) {
        debug_assert!(
            !self.transform_stack.is_empty(),
            "pop_scale without push_scale"
        );

        self.transform = self.transform_stack.pop().unwrap_or(Transform::IDENTITY);
    }

    /// The part of `rect` that is visible after the current scale and clip, in window coordinates.
    pub fn visible_rect(&self, rect: Rect) -> Rect {
        let screen = self.transform.rect(rect);
        self.clip_stack
            .last()
            .map_or(screen, |clip| screen.intersect(*clip))
    }

    /// Starts watching `point` for truncated text, so a tooltip can show the whole text under the
    /// pointer.
    pub fn set_probe(&mut self, point: Option<Vec2>) {
        self.probe = point;
        self.probe_cover_count = 0;
        self.truncated = None;
    }

    /// Records text drawn cut short at `bounds`, if it lies under the probe.
    pub fn note_truncated_text(&mut self, bounds: Rect, text: &str) {
        let Some(probe) = self.probe else {
            return;
        };

        if self.visible_rect(bounds).contains(probe) {
            self.truncated = Some(TruncatedText {
                bounds: self.visible_rect(bounds),
                text: text.to_owned(),
                covers_when_drawn: self.probe_cover_count,
            });
        }
    }

    /// The truncated text under the probe, unless something opaque was drawn over it afterwards.
    pub fn truncated_text_under_probe(&self) -> Option<&TruncatedText> {
        self.truncated
            .as_ref()
            .filter(|hit| hit.covers_when_drawn == self.probe_cover_count)
    }

    /// Whether something opaque was drawn over the probe.
    pub fn is_probe_covered(&self) -> bool {
        self.probe_cover_count > 0
    }

    fn note_cover(&mut self, rect: Rect, color: Color) {
        if let Some(probe) = self.probe
            && color.a >= COVERING_ALPHA
            && self.visible_rect(rect).contains(probe)
        {
            self.probe_cover_count += 1;
        }
    }

    // ---- Shapes ---------------------------------------------------------------------------------

    /// Fills a rectangle with sharp corners.
    pub fn add_rect(&mut self, rect: Rect, color: Color) {
        self.note_cover(rect, color);
        self.target(ShaderKind::Solid, None, RoundedBoxParams::default());
        self.push_quad(rect, UvRect::FULL, color.to_packed());
    }

    /// A rectangle with a different colour at each corner.
    pub fn add_gradient(&mut self, rect: Rect, gradient: Gradient) {
        self.target(ShaderKind::Solid, None, RoundedBoxParams::default());
        self.push_gradient_quad(rect, UvRect::FULL, gradient);
    }

    /// A rounded rectangle filled with a gradient.
    pub fn add_rounded_gradient(&mut self, rect: Rect, radii: CornerRadii, gradient: Gradient) {
        if radii.is_square() {
            self.add_gradient(rect, gradient);
            return;
        }

        self.target(ShaderKind::Solid, None, RoundedBoxParams::default());
        self.push_rounded_fan(rect, radii, UvRect::FULL, |point| {
            gradient.at(rect, point).to_packed()
        });
    }

    /// Fills a triangle.
    pub fn add_triangle(&mut self, a: Vec2, b: Vec2, c: Vec2, color: Color) {
        self.target(ShaderKind::Solid, None, RoundedBoxParams::default());

        let base = self.vertices.len() as u32;
        let color = color.to_packed();
        for point in [a, b, c] {
            self.push_vertex(point, [0.0, 0.0], color);
        }

        self.indices.extend_from_slice(&[base, base + 1, base + 2]);
    }

    /// A rectangular outline drawn inside `rect`.
    pub fn add_rect_outline(&mut self, rect: Rect, thickness: f32, color: Color) {
        let inner_height = rect.h - thickness * 2.0;

        self.add_rect(Rect::new(rect.x, rect.y, rect.w, thickness), color);
        self.add_rect(
            Rect::new(rect.x, rect.bottom() - thickness, rect.w, thickness),
            color,
        );

        self.add_rect(
            Rect::new(rect.x, rect.y + thickness, thickness, inner_height),
            color,
        );

        self.add_rect(
            Rect::new(
                rect.right() - thickness,
                rect.y + thickness,
                thickness,
                inner_height,
            ),
            color,
        );
    }

    /// A filled convex polygon with a colour per point.
    pub fn add_convex_polygon(&mut self, points: &[Vec2], colors: &[Color]) {
        debug_assert_eq!(points.len(), colors.len(), "one colour per point");
        if points.len() < 3 {
            return;
        }

        self.target(ShaderKind::Solid, None, RoundedBoxParams::default());

        let base = self.vertices.len() as u32;
        for (point, color) in points.iter().zip(colors) {
            self.push_vertex(*point, [0.0, 0.0], color.to_packed());
        }

        for i in 1..points.len() as u32 - 1 {
            self.indices
                .extend_from_slice(&[base, base + i, base + i + 1]);
        }
    }

    /// A straight line of the given thickness, with square ends at the endpoints.
    pub fn add_line(&mut self, from: Vec2, to: Vec2, thickness: f32, color: Color) {
        let delta = to - from;
        let length = delta.length();
        if length < 0.0001 {
            return;
        }

        self.target(ShaderKind::Solid, None, RoundedBoxParams::default());

        let half = thickness * 0.5;
        let normal = Vec2::new(-delta.y / length * half, delta.x / length * half);
        let color = color.to_packed();

        self.push_quad_corners([
            (from + normal, [0.0; 2], color),
            (to + normal, [0.0; 2], color),
            (to - normal, [0.0; 2], color),
            (from - normal, [0.0; 2], color),
        ]);
    }

    /// Lines through `points`, closing back to the first. Each segment is stretched by half its
    /// thickness at both ends so the corners close up.
    pub fn add_closed_stroke(&mut self, points: &[Vec2], thickness: f32, color: Color) {
        for (index, &from) in points.iter().enumerate() {
            let to = points[(index + 1) % points.len()];
            let length = from.distance(to);
            if length <= 0.0 {
                continue;
            }

            let reach = (to - from) * (thickness * 0.5 / length);
            self.add_line(from - reach, to + reach, thickness, color);
        }
    }

    /// Fills a rectangle with rounded corners.
    pub fn add_rounded_rect(&mut self, rect: Rect, radii: CornerRadii, color: Color) {
        self.note_cover(rect, color);
        self.target(ShaderKind::Solid, None, RoundedBoxParams::default());
        self.push_rounded(rect, radii, UvRect::FULL, color.to_packed());
    }

    /// A rounded outline of the given thickness drawn inside `rect`.
    pub fn add_rounded_outline(
        &mut self,
        rect: Rect,
        radii: CornerRadii,
        thickness: f32,
        color: Color,
    ) {
        if color.a == 0 || thickness <= 0.0 {
            return;
        }

        self.target(ShaderKind::Solid, None, RoundedBoxParams::default());
        self.push_rounded_ring(rect, radii, thickness, 1, |_| color.to_packed());
    }

    /// A rounded outline drawn inside `rect` whose colour changes on the way round. `color_at` gets
    /// a place from (0, 0) at the top left to (1, 1) at the bottom right.
    pub fn add_shaded_outline(
        &mut self,
        rect: Rect,
        radii: CornerRadii,
        thickness: f32,
        color_at: impl Fn(Vec2) -> Color,
    ) {
        /// The colour blends evenly along each piece of a side, so there have to be a few of them.
        const PIECES: usize = 12;

        if thickness <= 0.0 || rect.w <= 0.0 || rect.h <= 0.0 {
            return;
        }

        self.target(ShaderKind::Solid, None, RoundedBoxParams::default());
        self.push_rounded_ring(rect, radii, thickness, PIECES, |point| {
            let place = Vec2::new((point.x - rect.x) / rect.w, (point.y - rect.y) / rect.h);
            color_at(place).to_packed()
        });
    }

    /// Dashes just inside the edge of a rounded rectangle, stretched slightly so a whole number of
    /// them goes round evenly.
    pub fn add_dashed_outline(
        &mut self,
        rect: Rect,
        radius: f32,
        thickness: f32,
        dash: f32,
        gap: f32,
        color: Color,
    ) {
        // Arcs are approximated by short straight pieces that share their ends, so the dashes stay
        // unbroken.
        const PIECE: f32 = 3.0;
        const NUDGE: f32 = 0.05;

        if color.a == 0
            || thickness <= 0.0
            || dash <= 0.0
            || rect.w <= thickness * 2.0
            || rect.h <= thickness * 2.0
        {
            return;
        }

        let half = thickness * 0.5;
        let gap = gap.max(0.0);
        let path = rect.inset(half);
        let radius = (self.scaled_radius(radius) - half).clamp(0.0, path.w.min(path.h) * 0.5);
        let perimeter =
            (path.w - radius * 2.0) * 2.0 + (path.h - radius * 2.0) * 2.0 + TAU * radius;

        let count = (perimeter / (dash + gap)).round().max(1.0);
        let period = perimeter / count;
        let dash = period * dash / (dash + gap);
        let pieces = (dash / PIECE).ceil() as u32;
        let color = color.to_packed();

        let edges_at = |distance: f32| {
            let point = rounded_path_point(path, radius, distance);
            let ahead = rounded_path_point(path, radius, distance + NUDGE);
            let behind = rounded_path_point(path, radius, distance - NUDGE);
            let length = behind.distance(ahead).max(0.0001);
            let side = Vec2::new(
                (behind.y - ahead.y) / length * half,
                (ahead.x - behind.x) / length * half,
            );

            (point + side, point - side)
        };

        self.target(ShaderKind::Solid, None, RoundedBoxParams::default());

        for index in 0..count as u32 {
            let start = index as f32 * period;
            let mut from = edges_at(start);

            for piece in 1..=pieces {
                let to = edges_at(start + dash * piece as f32 / pieces as f32);
                self.push_quad_corners([
                    (from.0, [0.0; 2], color),
                    (to.0, [0.0; 2], color),
                    (to.1, [0.0; 2], color),
                    (from.1, [0.0; 2], color),
                ]);

                from = to;
            }
        }
    }

    // ---- Effects --------------------------------------------------------------------------------

    /// A soft shadow cast by a rounded rectangle, spreading `blur` logical pixels beyond it.
    pub fn add_shadow(&mut self, rect: Rect, corner_radius: f32, blur: f32, color: Color) {
        let quad = rect.outset(blur);
        let params = RoundedBoxParams {
            quad_width: quad.w,
            quad_height: quad.h,
            corner_radius: self
                .scaled_radius(corner_radius)
                .min(rect.w.min(rect.h) * 0.5),
            edge_width: blur,
            ..RoundedBoxParams::default()
        };

        self.target(ShaderKind::Shadow, None, params);
        self.push_quad(quad, UvRect::FULL, color.to_packed());
    }

    /// A filled circle. Its edge is worked out for every pixel, which is what small round shapes
    /// need to look round.
    pub fn add_circle(&mut self, center: Vec2, radius: f32, color: Color) {
        self.push_circle(center, radius, 0.0, color);
    }

    /// A line around a circle, `thickness` wide and inside `radius`.
    pub fn add_ring(&mut self, center: Vec2, radius: f32, thickness: f32, color: Color) {
        self.push_circle(center, radius, thickness, color);
    }

    /// A shadow with a blur so small that it only smooths the edge.
    fn push_circle(&mut self, center: Vec2, radius: f32, line_width: f32, color: Color) {
        /// In physical pixels.
        const SOFTNESS: f32 = 0.8;

        if color.a == 0 || radius <= 0.0 {
            return;
        }

        let softness = SOFTNESS / self.pixel_scale;
        let reach = radius + softness;
        let quad = Rect::new(center.x - reach, center.y - reach, reach * 2.0, reach * 2.0);

        let params = RoundedBoxParams {
            quad_width: quad.w,
            quad_height: quad.h,
            corner_radius: radius,
            edge_width: softness,
            line_width,
            ..RoundedBoxParams::default()
        };

        self.target(ShaderKind::Shadow, None, params);
        self.push_quad(quad, UvRect::FULL, color.to_packed());
    }

    /// The window background: the backdrop shader adds the user's pattern, light and grain on top
    /// of the gradient.
    pub fn add_backdrop(&mut self, rect: Rect, gradient: Gradient, pattern_shown: f32) {
        self.target(
            ShaderKind::Backdrop,
            None,
            RoundedBoxParams::backdrop(1.0, pattern_shown),
        );

        self.push_gradient_quad(rect, UvRect::everywhere(Vec2::ZERO), gradient);

        let weakest = gradient
            .top_left
            .a
            .min(gradient.top_right.a)
            .min(gradient.bottom_left.a)
            .min(gradient.bottom_right.a);

        self.note_cover(rect, gradient.top_left.with_alpha(weakest));
    }

    /// The middle of the window background with another pattern, at a `scale` of up to 1, for
    /// pattern pickers.
    pub fn add_pattern_swatch(
        &mut self,
        rect: Rect,
        radii: CornerRadii,
        color: Color,
        style: BackgroundStyle,
        scale: f32,
    ) {
        let center = self.transform.point(rect.center());
        let u =
            (style.shader_index() + 1) as f32 * SWATCH_CODE + (center.x * self.pixel_scale).round();

        let v = (center.y * self.pixel_scale).round();

        self.note_cover(rect, color);
        self.target(ShaderKind::Backdrop, None, RoundedBoxParams::swatch(scale));

        self.push_rounded(
            rect,
            radii,
            UvRect::everywhere(Vec2::new(u, v)),
            color.to_packed(),
        );
    }

    /// The upper left part of the window background at another `scale`, with the user's pattern,
    /// light and grain.
    pub fn add_backdrop_miniature(
        &mut self,
        rect: Rect,
        radii: CornerRadii,
        color: Color,
        scale: f32,
        pattern_shown: f32,
    ) {
        let start = self.backdrop_start(Vec2::new(rect.x, rect.y));

        self.note_cover(rect, color);
        self.target(
            ShaderKind::Backdrop,
            None,
            RoundedBoxParams::backdrop(scale, pattern_shown),
        );

        self.push_rounded(rect, radii, UvRect::everywhere(start), color.to_packed());
    }

    /// Covers the pattern of a window background at `scale` that starts at `start`, with the same
    /// background without one. The opacities of `gradient` say how much of the pattern goes.
    pub fn add_plain_backdrop(
        &mut self,
        rect: Rect,
        radii: CornerRadii,
        gradient: Gradient,
        start: Vec2,
        scale: f32,
    ) {
        let uv = UvRect::everywhere(self.backdrop_start(start));
        let scale = scale * self.transform.factor;

        self.target(
            ShaderKind::Backdrop,
            None,
            RoundedBoxParams::backdrop(scale, 0.0),
        );

        if radii.is_square() {
            self.push_gradient_quad(rect, uv, gradient);
        } else {
            self.push_rounded_fan(rect, radii, uv, |point| {
                gradient.at(rect, point).to_packed()
            });
        }
    }

    /// The screen position of a window background that starts at `point`, in whole pixels.
    fn backdrop_start(&self, point: Vec2) -> Vec2 {
        let start = self.transform.point(point);

        Vec2::new(
            (start.x * self.pixel_scale).round(),
            (start.y * self.pixel_scale).round(),
        )
    }

    /// Frosted glass: a copy of everything drawn so far, inside the shape, blurred with a Gaussian
    /// whose sigma is `spread` logical pixels.
    pub fn add_blurred_backdrop(&mut self, rect: Rect, radii: CornerRadii, spread: f32, alpha: u8) {
        if alpha == 0 || spread <= 0.0 {
            return;
        }

        let tint = Color::rgba(255, 255, 255, alpha);
        self.note_cover(rect, tint);
        self.target(
            ShaderKind::BackdropBlur,
            None,
            RoundedBoxParams {
                edge_width: spread,
                ..RoundedBoxParams::default()
            },
        );

        self.push_rounded(rect, radii, UvRect::FULL, tint.to_packed());
    }

    /// Liquid glass: a copy of everything drawn so far, seen through a `lens` of this shape.
    pub fn add_liquid_glass(&mut self, rect: Rect, radii: CornerRadii, lens: Lens, alpha: u8) {
        /// The most of a pane that its rim takes on each side. Some of the middle has to stay.
        const MAX_RIM_SHARE: f32 = 0.45;

        let shorter_side = rect.w.min(rect.h);
        if alpha == 0 || lens.depth <= 0.0 || shorter_side <= 0.0 {
            return;
        }

        let scale = self.transform.factor;
        let shape = LensShape {
            radii: radii
                .to_array()
                .map(|radius| radius.min(shorter_side * 0.5) * scale),
            depth: lens.depth.min(shorter_side * MAX_RIM_SHARE) * scale,
            tone: lens.tone,
        };

        let params = RoundedBoxParams {
            quad_width: rect.w * scale,
            quad_height: rect.h * scale,
            edge_width: lens.spread,
            lens: shape,
            ..RoundedBoxParams::default()
        };

        let tint = Color::rgba(255, 255, 255, alpha);
        self.note_cover(rect, tint);
        self.target(ShaderKind::LiquidGlass, None, params);
        self.push_rounded(rect, radii, UvRect::FULL, tint.to_packed());
    }

    /// The saturation and value square of a colour picker for `hue_degrees`.
    pub fn add_color_picker_square(
        &mut self,
        rect: Rect,
        radii: CornerRadii,
        hue_degrees: f32,
        alpha: u8,
    ) {
        self.target(ShaderKind::ColorPicker, None, RoundedBoxParams::default());

        let hue = (hue_degrees / 360.0).clamp(0.0, 1.0) * f32::from(u16::MAX);
        let [coarse, fine] = (hue.round() as u16).to_be_bytes();
        let color = Color::rgba(coarse, fine, 0, alpha);

        self.push_rounded(rect, radii, UvRect::FULL, color.to_packed());
    }

    // ---- Images ---------------------------------------------------------------------------------

    /// A texture tinted by `tint`, optionally with rounded corners and a sub-rectangle.
    pub fn add_image(
        &mut self,
        rect: Rect,
        texture: TextureId,
        tint: Color,
        radii: CornerRadii,
        uv: UvRect,
    ) {
        self.target(
            ShaderKind::Textured,
            Some(texture),
            RoundedBoxParams::default(),
        );

        self.push_rounded(rect, radii, uv, tint.to_packed());
    }

    /// A texture with a different tint at each corner, used to fade images into the background.
    pub fn add_shaded_image(
        &mut self,
        rect: Rect,
        texture: TextureId,
        radii: CornerRadii,
        uv: UvRect,
        gradient: Gradient,
    ) {
        self.target(
            ShaderKind::Textured,
            Some(texture),
            RoundedBoxParams::default(),
        );

        if radii.is_square() {
            self.push_gradient_quad(rect, uv, gradient);
        } else {
            self.push_rounded_fan(rect, radii, uv, |point| {
                gradient.at(rect, point).to_packed()
            });
        }
    }

    /// A texture rotated by `radians` about the centre of `rect`, for spinners.
    pub fn add_rotated_image(
        &mut self,
        rect: Rect,
        radians: f32,
        texture: TextureId,
        tint: Color,
        uv: UvRect,
    ) {
        self.target(
            ShaderKind::Textured,
            Some(texture),
            RoundedBoxParams::default(),
        );

        let center = rect.center();
        let (sin, cos) = radians.sin_cos();
        let (half_w, half_h) = (rect.w * 0.5, rect.h * 0.5);
        let tint = tint.to_packed();
        let corner = |dx: f32, dy: f32, uv: [f32; 2]| {
            (
                Vec2::new(
                    center.x + dx * cos - dy * sin,
                    center.y + dx * sin + dy * cos,
                ),
                uv,
                tint,
            )
        };

        self.push_quad_corners([
            corner(-half_w, -half_h, [uv.u0, uv.v0]),
            corner(half_w, -half_h, [uv.u1, uv.v0]),
            corner(half_w, half_h, [uv.u1, uv.v1]),
            corner(-half_w, half_h, [uv.u0, uv.v1]),
        ]);
    }

    /// One textured quad with explicit texture coordinates. Text drawing uses this for every glyph.
    pub fn add_glyph_quad(&mut self, rect: Rect, texture: TextureId, uv: UvRect, color: Color) {
        self.target(
            ShaderKind::Textured,
            Some(texture),
            RoundedBoxParams::default(),
        );

        self.push_quad(rect, uv, color.to_packed());
    }

    // ---- Batching -------------------------------------------------------------------------------

    fn target(
        &mut self,
        shader: ShaderKind,
        texture: Option<TextureId>,
        rounded_box: RoundedBoxParams,
    ) {
        let clip = self.clip_stack.last().copied();

        if let Some(open) = &self.open
            && open.shader == shader
            && open.texture == texture
            && open.clip == clip
            && (!shader.uses_rounded_box() || open.rounded_box == rounded_box)
        {
            return;
        }

        self.close_command();
        self.open = Some(DrawCommand {
            shader,
            texture,
            clip,
            index_offset: self.indices.len() as u32,
            index_count: 0,
            rounded_box,
        });
    }

    fn close_command(&mut self) {
        let index_count = self.indices.len() as u32;

        if let Some(open) = &mut self.open
            && index_count > open.index_offset
        {
            open.index_count = index_count - open.index_offset;
            self.commands.push(*open);
            open.index_offset = index_count;
        }
    }

    fn push_vertex(&mut self, point: Vec2, uv: [f32; 2], color: u32) {
        let position = self.transform.point(point);
        self.vertices.push(Vertex {
            position: [position.x, position.y],
            uv,
            color,
        });
    }

    fn push_quad_corners(&mut self, corners: [(Vec2, [f32; 2], u32); 4]) {
        let base = self.vertices.len() as u32;
        for (point, uv, color) in corners {
            self.push_vertex(point, uv, color);
        }

        self.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    fn push_quad(&mut self, rect: Rect, uv: UvRect, color: u32) {
        self.push_quad_corners([
            (Vec2::new(rect.x, rect.y), [uv.u0, uv.v0], color),
            (Vec2::new(rect.right(), rect.y), [uv.u1, uv.v0], color),
            (
                Vec2::new(rect.right(), rect.bottom()),
                [uv.u1, uv.v1],
                color,
            ),
            (Vec2::new(rect.x, rect.bottom()), [uv.u0, uv.v1], color),
        ]);
    }

    fn push_gradient_quad(&mut self, rect: Rect, uv: UvRect, gradient: Gradient) {
        self.push_quad_corners([
            (
                Vec2::new(rect.x, rect.y),
                [uv.u0, uv.v0],
                gradient.top_left.to_packed(),
            ),
            (
                Vec2::new(rect.right(), rect.y),
                [uv.u1, uv.v0],
                gradient.top_right.to_packed(),
            ),
            (
                Vec2::new(rect.right(), rect.bottom()),
                [uv.u1, uv.v1],
                gradient.bottom_right.to_packed(),
            ),
            (
                Vec2::new(rect.x, rect.bottom()),
                [uv.u0, uv.v1],
                gradient.bottom_left.to_packed(),
            ),
        ]);
    }

    /// A rounded rectangle as a fan around its centre.
    fn push_rounded(&mut self, rect: Rect, radii: CornerRadii, uv: UvRect, color: u32) {
        if radii.is_square() {
            self.push_quad(rect, uv, color);
        } else {
            self.push_rounded_fan(rect, radii, uv, |_| color);
        }
    }

    fn push_rounded_fan(
        &mut self,
        rect: Rect,
        radii: CornerRadii,
        uv: UvRect,
        color_at: impl Fn(Vec2) -> u32,
    ) {
        let largest = rect.w.min(rect.h) * 0.5;
        let radii = radii.to_array().map(|radius| radius.min(largest));

        let center_vertex = self.vertices.len() as u32;
        let center = rect.center();
        self.push_vertex(center, uv.at(rect, center), color_at(center));

        for point in rounded_points(rect, radii) {
            self.push_vertex(point, uv.at(rect, point), color_at(point));
        }

        let count = ROUNDED_POINT_COUNT as u32;
        for index in 0..count {
            self.indices.extend_from_slice(&[
                center_vertex,
                center_vertex + 1 + index,
                center_vertex + 1 + (index + 1) % count,
            ]);
        }
    }

    /// The band between a rounded rectangle and the same shape inset by `thickness`. Its straight
    /// sides are made of `pieces` each.
    fn push_rounded_ring(
        &mut self,
        rect: Rect,
        radii: CornerRadii,
        thickness: f32,
        pieces: usize,
        color_at: impl Fn(Vec2) -> u32,
    ) {
        let inner = rect.inset(thickness);
        let outer_largest = rect.w.min(rect.h) * 0.5;
        let inner_largest = (inner.w.min(inner.h) * 0.5).max(0.0);

        let outer_radii = radii.to_array().map(|radius| radius.min(outer_largest));
        let inner_radii = radii
            .to_array()
            .map(|radius| (radius - thickness).clamp(0.0, inner_largest));

        let first = self.vertices.len() as u32;

        for (bounds, radii) in [(rect, outer_radii), (inner, inner_radii)] {
            let points = rounded_points(bounds, radii);

            for (index, &point) in points.iter().enumerate() {
                self.push_vertex(point, [0.0, 0.0], color_at(point));

                let ends_corner = (index + 1).is_multiple_of(POINTS_PER_CORNER);
                if !ends_corner {
                    continue;
                }

                let next = points[(index + 1) % ROUNDED_POINT_COUNT];
                for piece in 1..pieces {
                    let point = lerp(point, next, piece as f32 / pieces as f32);
                    self.push_vertex(point, [0.0, 0.0], color_at(point));
                }
            }
        }

        let count = (ROUNDED_POINT_COUNT + 4 * (pieces - 1)) as u32;
        for index in 0..count {
            let next = (index + 1) % count;
            self.indices.extend_from_slice(&[
                first + index,
                first + next,
                first + count + index,
                first + next,
                first + count + next,
                first + count + index,
            ]);
        }
    }
}

/// The points around a rounded rectangle, clockwise from the top-left corner's leftmost point.
fn rounded_points(bounds: Rect, radii: [f32; 4]) -> [Vec2; ROUNDED_POINT_COUNT] {
    let [top_left, top_right, bottom_right, bottom_left] = radii;
    let centers = [
        Vec2::new(bounds.x + top_left, bounds.y + top_left),
        Vec2::new(bounds.right() - top_right, bounds.y + top_right),
        Vec2::new(
            bounds.right() - bottom_right,
            bounds.bottom() - bottom_right,
        ),
        Vec2::new(bounds.x + bottom_left, bounds.bottom() - bottom_left),
    ];

    let directions = corner_arc_directions();
    std::array::from_fn(|index| {
        let corner = index / POINTS_PER_CORNER;
        centers[corner] + directions[index] * radii[corner]
    })
}

/// Unit vectors around a rounded rectangle, clockwise from the top-left corner's leftmost point.
fn corner_arc_directions() -> &'static [Vec2; ROUNDED_POINT_COUNT] {
    static DIRECTIONS: OnceLock<[Vec2; ROUNDED_POINT_COUNT]> = OnceLock::new();

    DIRECTIONS.get_or_init(|| {
        const CORNER_START_ANGLES: [f32; 4] = [PI, PI * 1.5, 0.0, FRAC_PI_2];

        std::array::from_fn(|index| {
            let corner = index / POINTS_PER_CORNER;
            let step = (index % POINTS_PER_CORNER) as f32;
            let angle = CORNER_START_ANGLES[corner] + FRAC_PI_2 * step / CORNER_SEGMENTS as f32;

            Vec2::new(angle.cos(), angle.sin())
        })
    })
}

/// The point `distance` along a rounded rectangle's edge, starting at the middle of the top edge
/// and running clockwise.
fn rounded_path_point(path: Rect, radius: f32, distance: f32) -> Vec2 {
    let straight_width = path.w - radius * 2.0;
    let straight_height = path.h - radius * 2.0;
    let arc_length = FRAC_PI_2 * radius;
    let centers = [
        Vec2::new(path.right() - radius, path.y + radius),
        Vec2::new(path.right() - radius, path.bottom() - radius),
        Vec2::new(path.x + radius, path.bottom() - radius),
        Vec2::new(path.x + radius, path.y + radius),
    ];

    let edges = [
        straight_height,
        straight_width,
        straight_height,
        straight_width * 0.5,
    ];

    let mut remaining = distance;
    if remaining <= straight_width * 0.5 {
        return Vec2::new(path.center().x + remaining, path.y);
    }

    remaining -= straight_width * 0.5;

    for (index, center) in centers.iter().enumerate() {
        let start_angle = FRAC_PI_2 * (index as f32 - 1.0);

        if remaining <= arc_length {
            let angle = start_angle
                + if radius > 0.0 {
                    remaining / radius
                } else {
                    0.0
                };

            return Vec2::new(
                center.x + angle.cos() * radius,
                center.y + angle.sin() * radius,
            );
        }

        remaining -= arc_length;

        let end_angle = start_angle + FRAC_PI_2;
        let normal = Vec2::new(end_angle.cos(), end_angle.sin());
        let along = remaining.min(edges[index]);

        if remaining <= edges[index] || index == 3 {
            return Vec2::new(
                center.x + normal.x * radius - normal.y * along,
                center.y + normal.y * radius + normal.x * along,
            );
        }

        remaining -= edges[index];
    }

    Vec2::new(path.center().x, path.y)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finished(draw: impl FnOnce(&mut DrawList)) -> DrawList {
        let mut list = DrawList::default();
        draw(&mut list);
        list.finish();
        list
    }

    fn glyph(list: &mut DrawList, size: f32, texture: u32) {
        list.add_glyph_quad(
            Rect::new(0.0, 0.0, size, size),
            TextureId::from_raw(texture),
            UvRect::FULL,
            Color::WHITE,
        );
    }

    #[test]
    fn append_offsets_indices_and_commands() {
        let mut base = finished(|list| list.add_rect(Rect::new(0.0, 0.0, 1.0, 1.0), Color::WHITE));
        let top = finished(|list| list.add_rect(Rect::new(5.0, 5.0, 1.0, 1.0), Color::BLACK));

        base.append(&top);

        assert_eq!(base.commands().len(), 2);
        assert_eq!(base.commands()[1].index_offset, 6);
        assert_eq!(
            base.indices()[6],
            4,
            "the appended quad's indices point at its own vertices"
        );
    }

    #[test]
    fn slot_content_is_drawn_behind_later_shapes() {
        let mut list = DrawList::default();
        let slot = list.reserve_slot();
        glyph(&mut list, 1.0, 7);
        list.fill_slot(slot, |list| {
            list.add_rect(Rect::new(0.0, 0.0, 4.0, 4.0), Color::BLACK);
        });

        list.finish();

        let commands = list.commands();
        assert_eq!(commands.len(), 2);
        assert_eq!(
            commands[0].shader,
            ShaderKind::Solid,
            "the background moved in front of the glyph"
        );

        assert_eq!((commands[0].index_offset, commands[1].index_offset), (0, 6));
        assert_eq!(
            list.vertices()[list.indices()[1] as usize].position,
            [4.0, 0.0]
        );
    }

    #[test]
    fn nested_slots_fill_inside_out() {
        let mut list = DrawList::default();
        let outer = list.reserve_slot();
        let inner = list.reserve_slot();
        glyph(&mut list, 1.0, 1);
        list.fill_slot(inner, |list| glyph(list, 2.0, 2));
        list.fill_slot(outer, |list| glyph(list, 3.0, 3));
        list.finish();

        let textures: Vec<_> = list
            .commands()
            .iter()
            .map(|command| command.texture.map(TextureId::raw))
            .collect();

        assert_eq!(textures, [Some(3), Some(2), Some(1)]);
    }

    #[test]
    fn consecutive_solid_shapes_share_one_command() {
        let list = finished(|list| {
            list.add_rect(Rect::new(0.0, 0.0, 10.0, 10.0), Color::WHITE);
            list.add_rounded_rect(
                Rect::new(0.0, 0.0, 10.0, 10.0),
                CornerRadii::all(3.0),
                Color::WHITE,
            );

            list.add_line(Vec2::ZERO, Vec2::new(5.0, 5.0), 1.0, Color::WHITE);
        });

        assert_eq!(list.commands().len(), 1);
        assert_eq!(
            list.commands()[0].index_count as usize,
            list.indices().len()
        );
    }

    #[test]
    fn changing_texture_or_clip_starts_a_new_command() {
        let list = finished(|list| {
            list.add_rect(Rect::new(0.0, 0.0, 1.0, 1.0), Color::WHITE);
            list.add_image(
                Rect::new(0.0, 0.0, 1.0, 1.0),
                TextureId::from_raw(1),
                Color::WHITE,
                CornerRadii::SQUARE,
                UvRect::FULL,
            );

            list.add_image(
                Rect::new(0.0, 0.0, 1.0, 1.0),
                TextureId::from_raw(2),
                Color::WHITE,
                CornerRadii::SQUARE,
                UvRect::FULL,
            );

            list.clipped(Rect::new(0.0, 0.0, 5.0, 5.0), |list| {
                list.add_rect(Rect::new(0.0, 0.0, 1.0, 1.0), Color::WHITE);
            });
        });

        let shaders: Vec<_> = list
            .commands()
            .iter()
            .map(|command| (command.shader, command.texture, command.clip.is_some()))
            .collect();

        assert_eq!(
            shaders,
            vec![
                (ShaderKind::Solid, None, false),
                (ShaderKind::Textured, Some(TextureId::from_raw(1)), false),
                (ShaderKind::Textured, Some(TextureId::from_raw(2)), false),
                (ShaderKind::Solid, None, true),
            ]
        );
    }

    #[test]
    fn shadows_only_merge_when_their_parameters_match() {
        let list = finished(|list| {
            list.add_shadow(Rect::new(0.0, 0.0, 10.0, 10.0), 4.0, 6.0, Color::BLACK);
            list.add_shadow(Rect::new(20.0, 0.0, 10.0, 10.0), 4.0, 6.0, Color::BLACK);
            list.add_shadow(Rect::new(0.0, 0.0, 30.0, 10.0), 4.0, 6.0, Color::BLACK);
        });

        assert_eq!(list.commands().len(), 2);
    }

    #[test]
    fn panes_of_liquid_glass_only_merge_when_they_are_equally_large() {
        let lens = Lens {
            spread: 3.0,
            depth: 20.0,
            tone: 0.0,
        };

        let list = finished(|list| {
            for area in [
                Rect::new(0.0, 0.0, 200.0, 100.0),
                Rect::new(220.0, 0.0, 200.0, 100.0),
                Rect::new(0.0, 120.0, 300.0, 100.0),
            ] {
                list.add_liquid_glass(area, CornerRadii::all(8.0), lens, 255);
            }
        });

        let depths: Vec<_> = list
            .commands()
            .iter()
            .map(|command| command.rounded_box.lens.depth)
            .collect();

        assert_eq!(depths, [20.0, 20.0]);
    }

    #[test]
    fn a_lens_fits_into_a_small_pane_and_grows_with_it() {
        let lens = Lens {
            spread: 3.0,
            depth: 20.0,
            tone: 0.0,
        };

        let list = finished(|list| {
            list.push_scale(Vec2::ZERO, 2.0);
            list.add_liquid_glass(
                Rect::new(0.0, 0.0, 80.0, 20.0),
                CornerRadii::all(50.0),
                lens,
                255,
            );

            list.pop_scale();
        });

        let params = list.commands()[0].rounded_box;

        assert_eq!((params.quad_width, params.quad_height), (160.0, 40.0));
        assert_eq!(params.lens.radii, [20.0; 4]);
        assert!(params.lens.depth < 20.0, "both rims have room");
    }

    #[test]
    fn a_shaded_outline_changes_its_color_along_the_sides() {
        let area = Rect::new(10.0, 20.0, 100.0, 50.0);

        let list = finished(|list| {
            list.add_shaded_outline(area, CornerRadii::SQUARE, 1.0, |place| {
                let is_middle = (place.x - 0.5).abs() < 0.01;
                if is_middle {
                    Color::WHITE
                } else {
                    Color::BLACK
                }
            });
        });

        let color_at = |x: f32, y: f32| {
            let mut corners = list.vertices().iter();
            corners
                .find(|vertex| vertex.position == [x, y])
                .map(|vertex| vertex.color)
        };

        assert_eq!(color_at(10.0, 20.0), Some(Color::BLACK.to_packed()));
        assert_eq!(color_at(60.0, 20.0), Some(Color::WHITE.to_packed()));
        assert_eq!(color_at(60.0, 70.0), Some(Color::WHITE.to_packed()));
        assert_eq!(color_at(110.0, 70.0), Some(Color::BLACK.to_packed()));
    }

    #[test]
    fn nested_clips_intersect() {
        let list = finished(|list| {
            list.push_clip(Rect::new(0.0, 0.0, 10.0, 10.0));
            list.push_clip(Rect::new(5.0, 5.0, 10.0, 10.0));
            list.add_rect(Rect::new(0.0, 0.0, 1.0, 1.0), Color::WHITE);
            list.pop_clip();
            list.pop_clip();
        });

        assert_eq!(list.commands()[0].clip, Some(Rect::new(5.0, 5.0, 5.0, 5.0)));
    }

    #[test]
    fn scale_maps_points_about_the_origin() {
        let list = finished(|list| {
            list.push_scale(Vec2::new(50.0, 50.0), 0.5);
            list.add_rect(Rect::new(0.0, 0.0, 100.0, 100.0), Color::WHITE);
            list.pop_scale();
        });

        assert_eq!(list.vertices()[0].position, [25.0, 25.0]);
        assert_eq!(list.vertices()[2].position, [75.0, 75.0]);
    }

    #[test]
    fn rounded_rect_is_a_fan_and_square_corners_are_a_quad() {
        let rounded = finished(|list| {
            list.add_rounded_rect(
                Rect::new(0.0, 0.0, 20.0, 20.0),
                CornerRadii::all(4.0),
                Color::WHITE,
            );
        });

        let square = finished(|list| {
            list.add_rounded_rect(
                Rect::new(0.0, 0.0, 20.0, 20.0),
                CornerRadii::SQUARE,
                Color::WHITE,
            );
        });

        assert_eq!(rounded.vertices().len(), ROUNDED_POINT_COUNT + 1);
        assert_eq!(rounded.indices().len(), ROUNDED_POINT_COUNT * 3);
        assert_eq!(square.vertices().len(), 4);
    }

    #[test]
    fn roundness_scope_restores_the_previous_roundness() {
        let mut list = DrawList::default();
        list.set_corner_roundness(0.5);

        let inside = list.with_roundness(1.0, |list| list.scaled_radius(8.0));

        assert_eq!(inside, 8.0);
        assert_eq!(list.scaled_radius(8.0), 4.0);
    }

    #[test]
    fn truncated_text_is_hidden_by_later_opaque_shapes() {
        let mut list = DrawList::default();
        list.set_probe(Some(Vec2::new(5.0, 5.0)));
        list.note_truncated_text(Rect::new(0.0, 0.0, 10.0, 10.0), "long name");
        assert_eq!(
            list.truncated_text_under_probe()
                .map(|hit| hit.text.as_str()),
            Some("long name")
        );

        list.add_rect(Rect::new(0.0, 0.0, 10.0, 10.0), Color::BLACK);
        assert!(list.truncated_text_under_probe().is_none());
    }

    #[test]
    fn cover_uv_crops_the_longer_side() {
        let wide = UvRect::cover(1.0, 2.0);
        assert_eq!(
            wide,
            UvRect {
                u0: 0.25,
                v0: 0.0,
                u1: 0.75,
                v1: 1.0
            }
        );

        let focused = UvRect::cover_focused(2.0, 1.0, Vec2::new(0.5, 0.0));
        assert_eq!(focused.v0, 0.0);
        assert_eq!(focused.v1, 0.5);

        let focused = UvRect::cover_focused(1.0, 2.0, Vec2::new(1.0, 0.5));
        assert_eq!(focused.u0, 0.5);
        assert_eq!(focused.u1, 1.0);
    }

    #[test]
    fn rounded_path_starts_at_the_top_middle_and_runs_clockwise() {
        let path = Rect::new(0.0, 0.0, 100.0, 50.0);

        assert_eq!(rounded_path_point(path, 0.0, 0.0), Vec2::new(50.0, 0.0));
        assert_eq!(rounded_path_point(path, 0.0, 50.0), Vec2::new(100.0, 0.0));
        assert_eq!(rounded_path_point(path, 0.0, 100.0), Vec2::new(100.0, 50.0));
    }
}
