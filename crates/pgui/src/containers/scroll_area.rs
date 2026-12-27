//! A viewport that scrolls its contents, with an eased offset and a scroll bar drawn over them.

use std::hash::Hash;
use std::ops::Range;
use std::time::{Duration, Instant};

use crate::animation::{SETTLED_PIXELS, STANDARD_RATE};
use crate::geometry::lerp;
use crate::graphics::Gradient;
use crate::ui::{Context, Id, Layout, Response, Sense, Ui};
use crate::{Color, CornerRadii, Rect};

const PIXELS_PER_LINE: f32 = 48.0;

/// A frame after an idle wait carries the whole wait, which would finish a scroll in one jump.
const MAX_STEP: f32 = 1.0 / 30.0;

/// Contents that overflow by less than this do not scroll.
const MIN_OVERFLOW: f32 = 0.5;

const MIN_THUMB: f32 = 24.0;
const THIN_BAR: f32 = 3.0;
const GRAB_MARGIN: f32 = 4.0;

/// The bar grows as fast as everything else moves, but takes its time to become thin again.
const SHRINK_RATE: f32 = 13.5;

/// The time the bar stays wide after scrolling, and after the pointer left it.
const ACTIVE_AFTER_SCROLL: Duration = Duration::from_millis(900);
const ACTIVE_AFTER_HOVER: Duration = Duration::from_millis(350);

/// The reach of the shadow on a single tile.
const TILE_SHADOW: f32 = 14.0;

/// The reach of the shadow at an edge, into the contents and past both of their sides.
const EDGE_SHADOW: f32 = 32.0;

/// The thickness of a panel's outline.
const OUTLINE: f32 = 1.0;

/// The distance to scroll until the shadow at an edge is at full strength.
const EDGE_RAMP: f32 = 24.0;

/// The state of a scroll area between frames. Distances are measured from the top of the contents.
#[derive(Debug, Clone, Copy, Default)]
struct ScrollState {
    offset: f32,
    target: f32,

    /// The height of the contents, once they have been laid out or announced.
    content_height: Option<f32>,

    /// The distance from the top of the thumb to the pointer while it is dragged.
    grab: Option<f32>,

    /// When the bar gets narrow again.
    active_until: Option<Instant>,

    thickness: f32,
    thumb_glow: f32,
}

impl ScrollState {
    fn limit(&self, viewport: Rect) -> f32 {
        self.content_height
            .map_or(f32::INFINITY, |height| (height - viewport.h).max(0.0))
    }

    fn scroll_to(&mut self, target: f32, viewport: Rect) {
        self.target = target.clamp(0.0, self.limit(viewport));
    }

    fn jump_to(&mut self, target: f32, viewport: Rect) {
        self.scroll_to(target, viewport);
        self.offset = self.target;
    }

    /// Scrolls just far enough to show `span`.
    fn reveal(&mut self, span: &Range<f32>, viewport: Rect) {
        if span.start < self.target {
            self.scroll_to(span.start, viewport);
        } else if span.end > self.target + viewport.h {
            self.scroll_to(span.end - viewport.h, viewport);
        }
    }

    /// Eases the offset toward its target.
    fn advance(&mut self, ctx: &Context, viewport: Rect) {
        let delta = ctx.input().delta_seconds;

        self.scroll_to(self.target, viewport);
        self.offset = ctx
            .animator()
            .ease_toward_within(
                self.offset.min(self.limit(viewport)),
                self.target,
                STANDARD_RATE,
                delta.min(MAX_STEP),
                SETTLED_PIXELS,
            )
            .max(0.0);
    }

    /// Keeps the bar wide for at least `time` from now.
    fn stay_active(&mut self, now: Instant, time: Duration) {
        self.active_until = self.active_until.max(Some(now + time));
    }

    /// Whether the bar is wide. Asks for the frame in which that ends.
    fn is_active(&self, ctx: &Context) -> bool {
        let left = self.active_until.map_or(Duration::ZERO, |end| {
            end.saturating_duration_since(ctx.input().time)
        });

        if left.is_zero() {
            return false;
        }

        ctx.request_repaint_after(left);
        true
    }
}

/// The result of showing a [`ScrollArea`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollAreaOutput<R> {
    /// The value returned by the contents.
    pub inner: R,

    /// The visible area, in window coordinates.
    pub viewport: Rect,

    /// The scroll offset of the contents.
    pub offset: f32,

    /// The full height of the contents.
    pub content_height: f32,
}

/// A viewport that scrolls its contents vertically.
///
/// The bar is a thin line that widens while the contents move or the pointer is on it, and it never
/// takes room from the contents. A shadow falls on them from an edge past which there is more. The
/// wheel scrolls the innermost area under the pointer.
///
/// ```
/// use pgui::prelude::*;
///
/// fn names(ui: &mut Ui<'_>, names: &[String]) {
///     ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
///         for name in names {
///             ui.label(name);
///         }
///     });
/// }
/// ```
#[derive(Debug, Clone)]
#[must_use = "show it with `.show(ui, ...)`"]
pub struct ScrollArea {
    id_salt: Id,
    max_height: Option<f32>,
    fits_contents: bool,
    content_height: Option<f32>,
    motion: Option<Motion>,
    bar: Option<Rect>,
    bleed: f32,
    has_shadows: bool,
    layout: Layout,
    clips_when_fitting: bool,
}

/// A move the application asked for.
#[derive(Debug, Clone, PartialEq)]
enum Motion {
    Jump(f32),
    Glide(f32),
    Reveal(Range<f32>),
}

impl ScrollArea {
    /// A vertical scroll area that fills the space left.
    #[track_caller]
    pub fn vertical() -> Self {
        Self {
            id_salt: Id::of_caller(),
            max_height: None,
            fits_contents: false,
            content_height: None,
            motion: None,
            bar: None,
            bleed: 0.0,
            has_shadows: true,
            layout: Layout::top_down().with_cross_justify(true),
            clips_when_fitting: true,
        }
    }

    /// Ties the area to `salt` instead of its place in the code, so it stays the same one when it moves
    /// in a list.
    pub fn id_salt(mut self, salt: impl Hash) -> Self {
        self.id_salt = Id::new(salt);
        self
    }

    /// Limits the viewport's height.
    pub fn max_height(mut self, height: f32) -> Self {
        self.max_height = Some(height);
        self
    }

    /// Shrinks the area to its contents when they are shorter than its height.
    pub fn fit_contents(mut self) -> Self {
        self.fits_contents = true;
        self
    }

    /// Announces how tall the contents are. The area measures them otherwise, which takes a frame.
    pub fn content_height(mut self, height: f32) -> Self {
        self.content_height = Some(height);
        self
    }

    /// Moves straight to `offset`.
    pub fn jump_to(mut self, offset: f32) -> Self {
        self.motion = Some(Motion::Jump(offset));
        self
    }

    /// Scrolls smoothly to `offset`.
    pub fn scroll_to(mut self, offset: f32) -> Self {
        self.motion = Some(Motion::Glide(offset));
        self
    }

    /// Scrolls just far enough to show `span`, measured from the top of the contents.
    pub fn reveal(mut self, span: Range<f32>) -> Self {
        self.motion = Some(Motion::Reveal(span));
        self
    }

    /// Draws the scroll bar in `bar` instead of along the right edge, for a bar beside the
    /// contents.
    pub fn bar(mut self, bar: Rect) -> Self {
        self.bar = Some(bar);
        self
    }

    /// Lets the contents scroll through the `padding` around the area as well.
    ///
    /// A list in a padded panel then reaches the panel's outline.
    ///
    /// ```
    /// use pgui::prelude::*;
    ///
    /// const PADDING: f32 = 6.0;
    ///
    /// fn panel(ui: &mut Ui<'_>, names: &[String]) {
    ///     Frame::popup().margin(Margin::same(PADDING)).show(ui, |ui| {
    ///         let list = ScrollArea::vertical().max_height(180.0).bleed(PADDING);
    ///
    ///         list.show(ui, |ui| {
    ///             for name in names {
    ///                 ui.label(name);
    ///             }
    ///         });
    ///     });
    /// }
    /// ```
    pub fn bleed(mut self, padding: f32) -> Self {
        // The outline of the panel stays in view.
        self.bleed = (padding - OUTLINE).max(0.0);
        self
    }

    /// Sets how the contents are laid out. They go from top to bottom and across the whole width by
    /// default.
    pub fn layout(mut self, layout: Layout) -> Self {
        self.layout = layout;
        self
    }

    /// Lets shadows and focus rings reach out of the area while there is nothing to scroll, for
    /// containers that usually have room for everything.
    pub(crate) fn unclipped_when_fitting(mut self) -> Self {
        self.clips_when_fitting = false;
        self
    }

    /// Leaves out the shadows at the edges, for contents that shade themselves with
    /// [`ScrollView::shade`].
    pub(crate) fn without_shadows(mut self) -> Self {
        self.has_shadows = false;
        self
    }

    /// Shows the contents.
    pub fn show<R>(
        self,
        ui: &mut Ui<'_>,
        add: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> ScrollAreaOutput<R> {
        self.show_viewport(ui, |ui, _| add(ui))
    }

    /// Like [`ScrollArea::show`], for contents that need to know which part of them is visible.
    pub(crate) fn show_viewport<R>(
        self,
        ui: &mut Ui<'_>,
        add: impl FnOnce(&mut Ui<'_>, &ScrollView) -> R,
    ) -> ScrollAreaOutput<R> {
        let id = ui.widget_id("scroll", self.id_salt);

        let available = ui.available_rect();
        let height = self
            .max_height
            .map_or(available.h, |height| height.min(available.h));

        let mut viewport = available.with_size(available.w, height);

        let mut state = ui.ctx().memory().get::<ScrollState>(id).unwrap_or_default();
        if self.content_height.is_some() {
            state.content_height = self.content_height;
        }

        self.apply_motion(&mut state, viewport);
        state.advance(ui.ctx(), viewport);

        let fields_before = ui.ctx().interaction.current.focusable_count();
        let (inner, content_height) = self.show_contents(ui, &state, viewport, add);
        state.content_height = Some(content_height);

        // Afterwards, so a list inside the contents scrolls before they do.
        take_wheel(ui, &mut state, viewport);

        if let Some(field) = ui.ctx().interaction.newly_focused_after(fields_before) {
            let top = viewport.y - ui.ctx().snap(state.offset);
            state.reveal(&(field.y - top..field.bottom() - top), viewport);
            ui.ctx().request_repaint();
        }

        // The bar comes after the contents, so it takes the pointer before they do.
        if state.limit(viewport) > MIN_OVERFLOW {
            self.show_bar(ui, id, &mut state, viewport);
        }

        if self.fits_contents {
            viewport.h = viewport.h.min(content_height);
        }

        ui.advance_past(viewport);
        ui.ctx_mut().memory_mut().insert(id, state);

        ScrollAreaOutput {
            inner,
            viewport,
            offset: state.offset,
            content_height,
        }
    }

    fn apply_motion(&self, state: &mut ScrollState, viewport: Rect) {
        match &self.motion {
            Some(Motion::Jump(offset)) => state.jump_to(*offset, viewport),
            Some(Motion::Glide(offset)) => state.scroll_to(*offset, viewport),
            Some(Motion::Reveal(span)) => state.reveal(span, viewport),
            None => {}
        }
    }

    /// Shows the contents clipped to the viewport. Returns their height too.
    fn show_contents<R>(
        &self,
        ui: &mut Ui<'_>,
        state: &ScrollState,
        viewport: Rect,
        add: impl FnOnce(&mut Ui<'_>, &ScrollView) -> R,
    ) -> (R, f32) {
        let top = viewport.y - ui.ctx().snap(state.offset);
        let region = Rect::new(viewport.x, top, viewport.w, viewport.h);

        let mut child = ui.child(region, self.layout);
        let visible = viewport.outset(self.bleed);

        let is_scrolling = state.content_height.is_some() && state.limit(viewport) > MIN_OVERFLOW;
        if is_scrolling || self.clips_when_fitting {
            child.set_clip_rect(visible);
        }

        let view = ScrollView {
            viewport: visible,
            above: state.offset,
            below: state.limit(viewport) - state.offset,
        };

        let inner = add(&mut child, &view);
        let contents = child.min_rect();
        let content_height = (contents.bottom() - top).max(0.0);

        // By now the real height is known, which can be another one than in the last frame.
        let limit = content_height - viewport.h;
        if self.has_shadows && limit > MIN_OVERFLOW {
            let view = ScrollView {
                below: limit - state.offset,
                ..view
            };

            view.paint_shadows(&mut child, contents);
        }

        (inner, content_height)
    }

    /// Lets the user drag the bar, and draws it.
    fn show_bar(&self, ui: &mut Ui<'_>, id: Id, state: &mut ScrollState, viewport: Rect) {
        let width = ui.style().spacing.scrollbar_width;
        let track = self
            .bar
            .unwrap_or_else(|| Rect::new(viewport.right() - width, viewport.y, width, viewport.h));

        let bar = Bar::new(track, viewport, state.limit(viewport));

        let sense = Sense::DRAG.keeping_focus();
        let track_touch = ui.interact(
            track.inset_xy(-GRAB_MARGIN, 0.0),
            id.with("track"),
            Sense::HOVER.keeping_focus(),
        );

        let thumb_touch = ui.interact(
            bar.thumb(state.offset).inset_xy(-GRAB_MARGIN, 0.0),
            id.with("thumb"),
            sense,
        );

        drag_thumb(state, &bar, &thumb_touch, viewport);

        let is_engaged =
            thumb_touch.is_pointer_down_on || thumb_touch.hovered || track_touch.hovered;

        if is_engaged {
            state.stay_active(ui.input().time, ACTIVE_AFTER_HOVER);
        }

        let is_active = state.is_active(ui.ctx());
        let is_lit = thumb_touch.hovered || thumb_touch.is_pointer_down_on;
        let delta = ui.input().delta_seconds;
        let animator = ui.ctx().animator();

        let (thickness, rate) = if is_active {
            (1.0, STANDARD_RATE)
        } else {
            (0.0, SHRINK_RATE)
        };

        state.thickness = animator.ease_toward(state.thickness, thickness, rate, delta);
        state.thumb_glow = animator.ease_toward(
            state.thumb_glow,
            if is_lit { 1.0 } else { 0.0 },
            STANDARD_RATE,
            delta,
        );

        paint_bar(ui, state, &bar);
    }
}

/// Scrolls by the wheel when the pointer is over the viewport.
fn take_wheel(ui: &mut Ui<'_>, state: &mut ScrollState, viewport: Rect) {
    if state.limit(viewport) <= MIN_OVERFLOW || !ui.rect_contains_pointer(viewport) {
        return;
    }

    if let Some(lines) = ui.input_mut().take_wheel_in(viewport) {
        state.scroll_to(state.target - lines * PIXELS_PER_LINE, viewport);
        state.stay_active(ui.input().time, ACTIVE_AFTER_SCROLL);
        ui.ctx().request_repaint();
    }
}

/// Follows the pointer while the thumb is held.
fn drag_thumb(state: &mut ScrollState, bar: &Bar, touch: &Response, viewport: Rect) {
    let Some(pointer) = touch.held_at else {
        state.grab = None;
        return;
    };

    let under_pointer = bar.offset_at(pointer.y);
    let grab = *state.grab.get_or_insert(state.target - under_pointer);
    state.jump_to(under_pointer + grab, viewport);
}

/// The visible part of a scroll area, for contents that draw more than widgets.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ScrollView {
    /// The visible area, in window coordinates.
    pub viewport: Rect,

    /// The length scrolled out of sight at either end.
    above: f32,
    below: f32,
}

impl ScrollView {
    /// Drops the shadow of the edges on `part` only, so the gaps between tiles stay clear.
    pub(crate) fn shade(&self, ui: &mut Ui<'_>, part: Rect, color: Color) {
        let is_clear_of_edges = part.y >= self.viewport.y + TILE_SHADOW
            && part.bottom() <= self.viewport.bottom() - TILE_SHADOW;

        if is_clear_of_edges || self.above + self.below <= MIN_OVERFLOW {
            return;
        }

        let mut inside = ui.child(part, Layout::top_down());
        inside.set_clip_rect(part);

        let (above, below) = self.edge_strengths();
        let height = TILE_SHADOW.min(self.viewport.h * 0.5);
        let mut rest = Rect::new(part.x, self.viewport.y, part.w, self.viewport.h);
        let top = rest.split_top(height);
        let bottom = rest.split_bottom(height);

        let clear = color.with_alpha(0);
        let mut painter = inside.painter();
        painter.gradient(top, Gradient::vertical(color.faded_by(above), clear));
        painter.gradient(bottom, Gradient::vertical(clear, color.faded_by(below)));
    }

    /// The strength of the shadows at the top and the bottom, from 0 to 1.
    fn edge_strengths(&self) -> (f32, f32) {
        let strength = |hidden: f32| (hidden / EDGE_RAMP).clamp(0.0, 1.0);
        (strength(self.above), strength(self.below))
    }

    /// Lets a soft shadow fall in from the edges past which there is more to see. It fades out
    /// beside `contents` when the area is much wider than they are.
    fn paint_shadows(&self, ui: &mut Ui<'_>, contents: Rect) {
        /// A shadow has to be much darker to show on something dark.
        const ON_DARK: f32 = 1.0;
        const ON_LIGHT: f32 = 0.3;

        /// The top edge has something lighter right above it, which makes a shadow there look
        /// harder than the same one at the bottom.
        const TOP_SHARE: f32 = 0.45;

        let (above, below) = self.edge_strengths();
        let theme = ui.theme();
        let strength = if theme.is_light() { ON_LIGHT } else { ON_DARK };
        let shadow = theme.shadow.faded_by(strength);

        let view = self.viewport;
        let across = if contents.w + EDGE_SHADOW * 2.0 < view.w {
            contents
        } else {
            view.outset(EDGE_SHADOW)
        };

        // What casts the shadows lies just outside, where the clip hides it.
        let top = Rect::new(across.x, view.y - EDGE_SHADOW, across.w, EDGE_SHADOW);
        let bottom = Rect::new(across.x, view.bottom(), across.w, EDGE_SHADOW);

        let mut painter = ui.painter();
        painter.shadow(top, 0.0, EDGE_SHADOW, shadow.faded_by(above * TOP_SHARE));
        painter.shadow(bottom, 0.0, EDGE_SHADOW, shadow.faded_by(below));
    }
}

fn paint_bar(ui: &mut Ui<'_>, state: &ScrollState, bar: &Bar) {
    const THUMB_LIT_SHARE: f32 = 0.3;

    let theme = *ui.theme();
    let width = lerp(THIN_BAR, bar.track.w, state.thickness);
    let inset = (bar.track.w - width) * 0.5;
    let radii = CornerRadii::all(width * 0.5);

    let resting = theme.scroll_thumb;
    let lit = resting
        .mix(theme.text, THUMB_LIT_SHARE)
        .with_alpha(resting.a);

    let mut painter = ui.painter();
    painter.rect_with_radii(
        bar.track.inset_xy(inset, 0.0),
        radii,
        theme.separator.faded_by(state.thickness),
    );

    painter.rect_with_radii(
        bar.thumb(state.offset).inset_xy(inset, 0.0),
        radii,
        resting.mix_with_alpha(lit, state.thumb_glow),
    );
}

/// Translates between places on the bar and places in the contents.
#[derive(Debug, Clone, Copy)]
struct Bar {
    track: Rect,
    thumb_height: f32,
    limit: f32,
}

impl Bar {
    fn new(track: Rect, viewport: Rect, limit: f32) -> Self {
        let visible_share = viewport.h / (viewport.h + limit);

        Self {
            track,
            thumb_height: (track.h * visible_share).max(MIN_THUMB).min(track.h),
            limit,
        }
    }

    /// The distance the thumb can travel.
    fn travel(&self) -> f32 {
        (self.track.h - self.thumb_height).max(1.0)
    }

    fn thumb(&self, offset: f32) -> Rect {
        let y = self.track.y + self.travel() * (offset / self.limit).clamp(0.0, 1.0);
        Rect::new(self.track.x, y, self.track.w, self.thumb_height)
    }

    /// The offset at which the thumb's top edge would be at `y`.
    fn offset_at(&self, y: f32) -> f32 {
        (y - self.track.y) * self.limit / self.travel()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEWPORT: Rect = Rect::new(0.0, 100.0, 200.0, 100.0);

    fn state(content_height: f32) -> ScrollState {
        ScrollState {
            content_height: Some(content_height),
            ..ScrollState::default()
        }
    }

    #[test]
    fn the_bar_gets_narrow_again_in_time() {
        let start = Instant::now();
        let mut ctx = Context::new();
        let mut scroll = state(500.0);
        scroll.stay_active(start, ACTIVE_AFTER_SCROLL);
        scroll.stay_active(start, ACTIVE_AFTER_HOVER);

        let mut is_active_after = |passed: Duration| {
            let input = crate::RawInput {
                time: start + passed,
                ..crate::RawInput::default()
            };

            ctx.run(input, |_| {});
            scroll.is_active(&ctx)
        };

        assert!(is_active_after(ACTIVE_AFTER_HOVER));
        assert!(!is_active_after(ACTIVE_AFTER_SCROLL));
    }

    #[test]
    fn revealing_scrolls_only_as_far_as_needed() {
        let mut scroll = state(500.0);

        scroll.reveal(&(20.0..50.0), VIEWPORT);
        assert_eq!(scroll.target, 0.0);

        scroll.reveal(&(150.0..180.0), VIEWPORT);
        assert_eq!(scroll.target, 80.0);

        scroll.reveal(&(60.0..90.0), VIEWPORT);
        assert_eq!(scroll.target, 60.0);
    }

    #[test]
    fn a_fitted_area_is_as_tall_as_its_contents_up_to_its_limit() {
        let height_of = |contents: f32| {
            let mut height = 0.0;
            Context::new().run(crate::RawInput::default(), |ui| {
                let area = ScrollArea::vertical().max_height(100.0).fit_contents();
                height = area.show(ui, |ui| ui.add_space(contents)).viewport.h;
            });

            height
        };

        assert_eq!(height_of(40.0), 40.0);
        assert_eq!(height_of(400.0), 100.0);
    }

    #[test]
    fn a_shadow_falls_from_an_edge_past_which_there_is_more() {
        let view = |above: f32, below: f32| ScrollView {
            viewport: VIEWPORT,
            above,
            below,
        };

        assert_eq!(view(0.0, 100.0).edge_strengths(), (0.0, 1.0));
        assert_eq!(view(100.0, 0.0).edge_strengths(), (1.0, 0.0));
        assert_eq!(view(EDGE_RAMP * 0.5, 0.0).edge_strengths(), (0.5, 0.0));
    }

    #[test]
    fn contents_show_in_the_padding_without_getting_more_room() {
        let mut area = Rect::ZERO;
        let mut room = Rect::ZERO;
        let mut visible = Rect::ZERO;

        Context::new().run(crate::RawInput::default(), |ui| {
            let padded = ui.max_rect().inset(6.0);
            let mut panel = ui.child(padded, Layout::top_down());
            let scroll = ScrollArea::vertical().max_height(100.0).bleed(6.0);

            let output = scroll.show(&mut panel, |ui| {
                room = ui.max_rect();
                visible = ui.clip_rect();
            });

            area = output.viewport;
        });

        assert_eq!(room, area);
        assert_eq!(visible, area.outset(5.0));
    }

    #[test]
    fn scrolling_stops_at_both_ends() {
        let mut scroll = state(250.0);

        scroll.scroll_to(900.0, VIEWPORT);
        assert_eq!(scroll.target, 150.0);

        scroll.scroll_to(-20.0, VIEWPORT);
        assert_eq!(scroll.target, 0.0);
    }

    #[test]
    fn the_thumb_and_the_offset_agree() {
        let track = Rect::new(190.0, 100.0, 8.0, 100.0);
        let bar = Bar::new(track, VIEWPORT, 100.0);

        let thumb = bar.thumb(40.0);
        assert_eq!(thumb.h, 50.0);
        assert_eq!(bar.offset_at(thumb.y), 40.0);
    }
}
