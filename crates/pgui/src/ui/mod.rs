//! Regions of the window, and how widgets are placed and used in them.

pub(crate) mod context;
pub(crate) mod countdown;
pub(crate) mod highlight;
pub(crate) mod id;
pub(crate) mod interaction;
pub(crate) mod layout;
pub(crate) mod memory;
pub(crate) mod painter;
pub(crate) mod response;
pub mod visuals;

pub(crate) use context::FlyoutSide;
pub use context::{Context, FrameOutput, RawInput, ViewportCommand, WindowState};
pub(crate) use highlight::Highlight;
pub use id::Id;
pub use interaction::{HitSlot, Layer, Sense};
pub use layout::{Align, Align2, Direction, Layout, Side};
pub use memory::Memory;
pub use painter::{Painter, Pointing};
pub use response::{InnerResponse, Response};

use std::hash::Hash;
use std::time::Instant;

use crate::animation::{MAX_ENTRANCE_STEP, STANDARD_SECONDS, ease_out_cubic};
use crate::geometry::lerp;
use crate::graphics::DrawSlot;
use crate::input::InputState;
use crate::style::{Glass, Style, TextStyle, Theme};
use crate::ui::context::InteractTarget;
use crate::{Margin, Rect, Vec2};

const DISABLED_OPACITY: f32 = 0.45;

/// A region of the window that widgets are added to.
///
/// Every frame starts with a root `Ui` covering the window. Adding a widget places it at the
/// cursor, according to the `Ui`'s [`Layout`], and returns a [`Response`]. Containers (rows,
/// columns, frames, scroll areas, panels) hand their contents a child `Ui` for a smaller region.
///
/// ```
/// use pgui::prelude::*;
///
/// /// Returns whether the name should be saved.
/// fn name_form(ui: &mut Ui<'_>, name: &mut String) -> bool {
///     ui.horizontal(|ui| {
///         ui.label("Name");
///         ui.text_edit(name);
///     });
///
///     ui.button("Save").clicked()
/// }
/// ```
///
/// Widgets are told apart by the place in the code that adds them, and those that a loop adds are
/// counted. Wrap the rows of a list that can change its order in [`Ui::push_id`], so that focus and
/// animations move with them.
pub struct Ui<'a> {
    ctx: &'a mut Context,
    id: Id,
    layer: Layer,
    region: Rect,
    clip: Rect,
    layout: Layout,
    cursor: Vec2,
    used: Option<Rect>,
    enabled: bool,

    /// Contents that are on their way out keep their look but no longer react.
    inert: bool,

    /// Whether the pointer goes through to what is underneath. That is for what is drawn at another
    /// size than it is laid out at, where it would find things that nobody sees, and for what it
    /// drags along.
    is_out_of_reach: bool,

    opacity: f32,

    /// The namespace automatic ids are made in. Unique per child, so siblings never collide, while
    /// `id` (used for explicit salts) stays the parent's.
    auto_base: Id,

    auto_ids: u64,
    pushed_clip: bool,
}

impl Drop for Ui<'_> {
    fn drop(&mut self) {
        if self.pushed_clip {
            self.ctx.layer_list(self.layer).pop_clip();
        }
    }
}

impl<'a> Ui<'a> {
    pub(crate) fn root(ctx: &'a mut Context, screen: Rect) -> Self {
        Self::new(
            ctx,
            Id::ROOT,
            Layer::Middle,
            screen,
            screen,
            Layout::top_down(),
        )
    }

    /// A `Ui` covering `region` on `layer`, outside any other. Overlays use this.
    pub(crate) fn new(
        ctx: &'a mut Context,
        id: Id,
        layer: Layer,
        region: Rect,
        clip: Rect,
        layout: Layout,
    ) -> Self {
        let cursor = layout.start(region);
        Self {
            ctx,
            id,
            layer,
            region,
            clip,
            layout,
            cursor,
            used: None,
            enabled: true,
            inert: false,
            is_out_of_reach: false,
            opacity: 1.0,
            auto_base: id,
            auto_ids: 0,
            pushed_clip: false,
        }
    }

    // ---- Context --------------------------------------------------------------------------------

    /// The context.
    pub fn ctx(&self) -> &Context {
        self.ctx
    }

    /// The context, to change it.
    pub fn ctx_mut(&mut self) -> &mut Context {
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

    /// This frame's input.
    pub fn input(&self) -> &InputState {
        self.ctx.input()
    }

    /// This frame's input, to consume events.
    pub fn input_mut(&mut self) -> &mut InputState {
        self.ctx.input_mut()
    }

    /// A painter for this `Ui`'s layer, with its opacity.
    pub fn painter(&mut self) -> Painter<'_> {
        Painter::new(self.ctx, self.layer, self.opacity)
    }

    /// A painter for another layer, for decorations that must sit above or below everything else.
    pub fn painter_on(&mut self, layer: Layer) -> Painter<'_> {
        Painter::new(self.ctx, layer, self.opacity)
    }

    // ---- Identity -------------------------------------------------------------------------------

    /// This `Ui`'s id. Widgets inside derive theirs from it.
    pub fn id(&self) -> Id {
        self.id
    }

    /// An id unique to this `Ui` and `salt`.
    pub fn make_id(&self, salt: impl Hash) -> Id {
        self.id.with(salt)
    }

    /// The id of a widget that `salt` stands for, usually the place in the code that made it. Widgets
    /// of one `kind` with the same salt are numbered, so every one of them has an id of its own.
    pub(crate) fn widget_id(&mut self, kind: &str, salt: Id) -> Id {
        let id = self.make_id((kind, salt));
        self.ctx.interaction.number(id)
    }

    /// The id that [`Ui::widget_id`] will give out next for `kind` and `salt`.
    pub(crate) fn next_widget_id(&self, kind: &str, salt: Id) -> Id {
        let id = self.make_id((kind, salt));
        self.ctx.interaction.next_numbered(id)
    }

    /// An id for something that keeps nothing between frames that matters, such as a hover fade. It
    /// depends on how many of them came before in this `Ui`, so it changes when a row is added or
    /// removed above.
    pub fn next_auto_id(&mut self) -> Id {
        self.auto_ids += 1;
        self.auto_base.with(self.auto_ids)
    }

    // ---- Geometry -------------------------------------------------------------------------------

    /// Which layer the widgets are drawn in.
    pub fn layer(&self) -> Layer {
        self.layer
    }

    /// The whole region this `Ui` lays out in.
    pub fn max_rect(&self) -> Rect {
        self.region
    }

    /// The position of the next widget.
    pub fn cursor(&self) -> Vec2 {
        self.cursor
    }

    /// The room left from the cursor to the region's far edge.
    pub fn available_size(&self) -> Vec2 {
        self.layout.available(self.region, self.cursor)
    }

    /// The width left.
    pub fn available_width(&self) -> f32 {
        self.available_size().x
    }

    /// The height left.
    pub fn available_height(&self) -> f32 {
        self.available_size().y
    }

    /// The unused part of the region, from the cursor on.
    pub fn available_rect(&self) -> Rect {
        let size = self.available_size();
        let origin = match self.layout.direction {
            Direction::TopDown => Vec2::new(self.region.x, self.cursor.y),
            Direction::LeftToRight => Vec2::new(self.cursor.x, self.region.y),
            Direction::BottomUp | Direction::RightToLeft => self.region.origin(),
        };

        Rect::new(origin.x, origin.y, size.x, size.y)
    }

    /// The area widgets have covered so far.
    pub fn min_rect(&self) -> Rect {
        self.used
            .unwrap_or_else(|| Rect::new(self.cursor.x, self.cursor.y, 0.0, 0.0))
    }

    /// The visible area. Everything outside is clipped.
    pub fn clip_rect(&self) -> Rect {
        self.clip
    }

    /// Whether any part of `rect` is visible.
    pub fn is_visible(&self, rect: Rect) -> bool {
        rect.overlaps(self.clip)
    }

    /// Asks for another frame while `rect` is in view, for something that never stops moving. Out
    /// of view it would only cost power.
    pub fn repaint_while_visible(&self, rect: Rect) {
        if self.is_visible(rect) {
            self.ctx.request_repaint();
        }
    }

    /// Whether the pointer is over `rect` and not covered by a higher layer. Unlike a response's
    /// `hovered`, widgets inside `rect` do not take it away.
    pub fn rect_contains_pointer(&self, rect: Rect) -> bool {
        self.ctx.pointer_inside(self.reachable(rect), self.layer)
    }

    /// The placement of widgets.
    pub fn layout(&self) -> Layout {
        self.layout
    }

    /// The gap between items.
    pub fn spacing(&self) -> f32 {
        self.layout.spacing.unwrap_or(self.ctx.style().spacing.item)
    }

    /// Changes the gap between the items added from now on.
    pub fn set_spacing(&mut self, spacing: f32) {
        self.layout.spacing = Some(spacing);
    }

    /// Whether widgets react to the user.
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Enables or disables the widgets added from now on.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # struct Form { has_proxy: bool, proxy: String }
    /// # impl Form { fn show(&mut self, ui: &mut Ui<'_>) {
    /// ui.checkbox(&mut self.has_proxy, "Use a proxy");
    ///
    /// ui.scope(|ui| {
    ///     ui.set_enabled(self.has_proxy);
    ///     ui.text_edit(&mut self.proxy);
    /// });
    /// # }}
    /// ```
    pub fn set_enabled(&mut self, enabled: bool) {
        if self.enabled && !enabled {
            self.opacity *= DISABLED_OPACITY;
        }

        self.enabled &= enabled;
    }

    /// Stops the widgets added from now on from reacting, without greying them out. Used for
    /// contents that are fading away.
    pub fn set_inert(&mut self, inert: bool) {
        self.inert |= inert;
    }

    /// Whether widgets added now react to anything: they are neither disabled nor inert.
    pub fn is_interactive(&self) -> bool {
        self.enabled && !self.inert
    }

    /// The opacity everything in this `Ui` is drawn with.
    pub fn opacity(&self) -> f32 {
        self.opacity
    }

    /// Multiplies the opacity of what is added from now on.
    pub fn multiply_opacity(&mut self, opacity: f32) {
        self.opacity *= opacity.clamp(0.0, 1.0);
    }

    // ---- Allocation -----------------------------------------------------------------------------

    /// Takes room for an item of `size` at the cursor and moves the cursor past it.
    pub fn allocate_space(&mut self, size: Vec2) -> Rect {
        let (mut rect, cursor) = self.layout.place(self.region, self.cursor, size);
        rect.x = self.ctx.snap(rect.x);
        rect.y = self.ctx.snap(rect.y);

        self.cursor = self.layout.advance(cursor, self.spacing());
        self.extend_used(rect);
        rect
    }

    /// Takes room for an item of `size` and makes it interactive with an automatic id.
    pub fn allocate(&mut self, size: Vec2, sense: Sense) -> Response {
        let id = self.next_auto_id();
        self.allocate_with_id(id, size, sense)
    }

    /// Takes room for an item of `size` and makes it interactive.
    pub fn allocate_with_id(&mut self, id: Id, size: Vec2, sense: Sense) -> Response {
        let rect = self.allocate_space(size);
        self.interact(rect, id, sense)
    }

    /// Adds empty space along the main axis.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # fn show(ui: &mut Ui<'_>) {
    /// ui.heading("Settings");
    /// ui.add_space(12.0);
    /// ui.label("Everything is saved right away.");
    /// # }
    /// ```
    pub fn add_space(&mut self, amount: f32) {
        self.cursor = self.layout.advance(self.cursor, amount);
    }

    /// Makes `rect` interactive this frame and reports what happened to it.
    pub fn interact(&mut self, rect: Rect, id: Id, sense: Sense) -> Response {
        let response = self.ctx.interact(self.target(rect, id, sense), None);

        Response {
            enabled: self.enabled,
            ..response
        }
    }

    /// Holds a place in the stacking order for a widget whose rectangle is known only after its
    /// contents are laid out. Widgets added before [`Ui::fill_interaction`] still stack above it.
    pub fn reserve_interaction(&mut self) -> HitSlot {
        self.ctx.reserve_hit(self.layer)
    }

    /// Registers the widget for a reserved place.
    pub fn fill_interaction(
        &mut self,
        slot: HitSlot,
        rect: Rect,
        id: Id,
        sense: Sense,
    ) -> Response {
        self.ctx.interact(self.target(rect, id, sense), Some(slot))
    }

    /// Holds a place in the draw order for a background painted after the contents above it.
    pub fn reserve_background(&mut self) -> DrawSlot {
        self.ctx.layer_list(self.layer).reserve_slot()
    }

    /// Paints into a reserved background place: what is drawn here appears behind everything drawn
    /// since the place was reserved.
    pub fn fill_background(&mut self, slot: DrawSlot, paint: impl FnOnce(&mut Painter<'_>)) {
        let filling = self.ctx.layer_list(self.layer).begin_fill(slot);
        paint(&mut self.painter());
        self.ctx.layer_list(self.layer).end_fill(filling);
    }

    /// The part of `rect` where the pointer finds it.
    fn reachable(&self, rect: Rect) -> Rect {
        if self.is_out_of_reach {
            Rect::ZERO
        } else {
            rect.intersect(self.clip)
        }
    }

    fn target(&self, rect: Rect, id: Id, sense: Sense) -> InteractTarget {
        InteractTarget {
            id,
            rect,
            visible: self.reachable(rect),
            sense,
            layer: self.layer,
            enabled: self.enabled && !self.inert,
        }
    }

    fn extend_used(&mut self, rect: Rect) {
        self.used = Some(match self.used {
            Some(used) => used.union(rect),
            None => rect,
        });
    }

    /// Counts `rect` as used and moves the cursor past its far edge along the main axis.
    pub fn advance_past(&mut self, rect: Rect) {
        self.extend_used(rect);
        let spacing = self.spacing();
        self.cursor = match self.layout.direction {
            Direction::TopDown => Vec2::new(self.cursor.x, rect.bottom() + spacing),
            Direction::BottomUp => Vec2::new(self.cursor.x, rect.y - spacing),
            Direction::LeftToRight => Vec2::new(rect.right() + spacing, self.cursor.y),
            Direction::RightToLeft => Vec2::new(rect.x - spacing, self.cursor.y),
        };
    }

    /// Asks for `width` pixels across, without placing anything.
    ///
    /// Items in a stretched column get the column's width, however much they need. A container that
    /// sizes itself by its contents, such as a menu, grows for the ones that ask.
    pub fn reserve_width(&mut self, width: f32) {
        let start = self.max_rect();
        self.extend_used(Rect::new(start.x, start.y, width, 0.0));
    }

    /// Takes a strip off one side of the remaining region and returns it. Panels use this. Call it
    /// before adding other widgets to this `Ui`.
    pub fn cut(&mut self, side: Side, amount: f32) -> Rect {
        let strip = match side {
            Side::Left => self.region.split_left(amount),
            Side::Right => self.region.split_right(amount),
            Side::Top => self.region.split_top(amount),
            Side::Bottom => self.region.split_bottom(amount),
        };

        if self.used.is_none() {
            self.cursor = self.layout.start(self.region);
        }

        strip
    }

    // ---- Children -------------------------------------------------------------------------------

    /// A child `Ui` for `region` with `layout`, sharing this one's id, layer, clip and state. The
    /// parent does not count the child's area as used. Containers do that themselves.
    pub fn child(&mut self, region: Rect, layout: Layout) -> Ui<'_> {
        self.auto_ids += 1;
        let auto_base = self.auto_base.with(("child", self.auto_ids));
        Ui {
            ctx: self.ctx,
            id: self.id,
            layer: self.layer,
            region,
            clip: self.clip,
            layout,
            cursor: layout.start(region),
            used: None,
            enabled: self.enabled,
            inert: self.inert,
            is_out_of_reach: self.is_out_of_reach,
            opacity: self.opacity,
            auto_base,
            auto_ids: 0,
            pushed_clip: false,
        }
    }

    /// Shows widgets in the colours of another theme, with its own accent.
    ///
    /// ```
    /// use pgui::prelude::*;
    ///
    /// fn sample(ui: &mut Ui<'_>) {
    ///     ui.with_theme(ThemeKind::Nord, |ui| {
    ///         ui.primary_button("This is Nord");
    ///     });
    /// }
    /// ```
    pub fn with_theme<R>(
        &mut self,
        theme: impl Into<Theme>,
        add: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let theme = theme.into();
        let (usual_theme, usual_accent) = self.ctx.swap_colors(theme, theme.default_accent);
        let inner = add(self);

        self.ctx.swap_colors(usual_theme, usual_accent);
        inner
    }

    /// Lets the pointer through to what is underneath, for something that hangs on the pointer.
    pub(crate) fn put_out_of_reach(&mut self) {
        self.is_out_of_reach = true;
    }

    /// Runs `add` in a child with room for `size`, which is drawn smaller or larger so that it is
    /// as wide as `area`. Only for things that nobody can click, since presses are not scaled.
    pub(crate) fn scaled_into(&mut self, area: Rect, size: Vec2, add: impl FnOnce(&mut Ui<'_>)) {
        let layer = self.layer;
        let room = area.centered(size.x, size.y);

        self.ctx
            .layer_list(layer)
            .push_scale(area.center(), area.w / size.x);

        let mut child = self.child(room, Layout::top_down());

        // The clip of this `Ui` is in another scale. What is drawn still stays inside of it.
        child.clip = room;
        child.set_clip_rect(room);
        child.set_inert(true);
        child.is_out_of_reach = true;
        add(&mut child);
        drop(child);

        self.ctx.layer_list(layer).pop_scale();
    }

    /// Clips everything this `Ui` draws from now on to `rect` (within the current clip).
    pub fn set_clip_rect(&mut self, rect: Rect) {
        let clip = rect.intersect(self.clip);
        if self.pushed_clip {
            self.ctx.layer_list(self.layer).pop_clip();
        }

        self.ctx.layer_list(self.layer).push_clip(clip);
        self.clip = clip;
        self.pushed_clip = true;
    }

    /// Runs `add` in a child covering `region`, counts what it used and returns its result.
    pub fn scope_at<R>(
        &mut self,
        region: Rect,
        layout: Layout,
        add: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> InnerResponse<R> {
        let (inner, used) = {
            let mut child = self.child(region, layout);
            let inner = add(&mut child);
            (inner, child.min_rect())
        };

        self.advance_past(used);
        let id = self.next_auto_id();
        InnerResponse {
            inner,
            response: self.hover_response(used, id),
        }
    }

    /// A response for `rect` that reports hover without registering it, so it blocks nothing.
    pub fn hover_response(&mut self, rect: Rect, id: Id) -> Response {
        let mut response = Response::inert(id, rect);
        response.contains_pointer = self.ctx.pointer_inside(self.reachable(rect), self.layer);

        response.hovered = response.contains_pointer;
        response
    }

    /// Runs `add` with other glass than the rest of the window, such as a more solid one over a
    /// bright picture.
    ///
    /// ```
    /// use pgui::prelude::*;
    ///
    /// fn over_a_photo(ui: &mut Ui<'_>) {
    ///     let solid = Glass {
    ///         tint: 0.9,
    ///         ..ui.style().glass
    ///     };
    ///
    ///     ui.with_glass(solid, |ui| {
    ///         Frame::card().show(ui, |ui| ui.label("Easy to read"));
    ///     });
    /// }
    /// ```
    pub fn with_glass<R>(&mut self, glass: Glass, add: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        let usual = std::mem::replace(&mut self.ctx.style_mut().glass, glass);
        let inner = add(self);
        self.ctx.style_mut().glass = usual;

        inner
    }

    /// Runs `add` in a child with the same layout over the remaining space.
    pub fn scope<R>(&mut self, add: impl FnOnce(&mut Ui<'_>) -> R) -> InnerResponse<R> {
        let region = self.available_rect();
        let layout = self.layout;
        self.scope_at(region, layout, add)
    }

    /// Runs `add` with widget ids salted by `salt`, for repeated content such as list rows.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # struct Person { id: u32, name: String }
    /// # struct Form { people: Vec<Person> }
    /// # impl Form { fn show(&mut self, ui: &mut Ui<'_>) {
    /// for person in &mut self.people {
    ///     ui.push_id(person.id, |ui| ui.text_edit(&mut person.name));
    /// }
    /// # }}
    /// ```
    pub fn push_id<R>(
        &mut self,
        salt: impl Hash,
        add: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> InnerResponse<R> {
        let id = self.id.with(salt);
        let region = self.available_rect();
        let layout = self.layout;
        let (inner, used) = {
            let mut child = self.child(region, layout);
            child.id = id;
            child.auto_base = id;
            let inner = add(&mut child);
            (inner, child.min_rect())
        };

        self.advance_past(used);
        InnerResponse {
            inner,
            response: self.hover_response(used, id),
        }
    }

    /// Runs `add` with `layout` over the remaining space.
    pub fn with_layout<R>(
        &mut self,
        layout: Layout,
        add: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> InnerResponse<R> {
        let region = self.available_rect();
        self.scope_at(region, layout, add)
    }

    /// Lays `add`'s widgets out left to right in a row as tall as a control, vertically centred.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # struct Form { name: String }
    /// # impl Form { fn show(&mut self, ui: &mut Ui<'_>) {
    /// ui.horizontal(|ui| {
    ///     ui.label("Name");
    ///     ui.text_edit(&mut self.name);
    /// });
    /// # }}
    /// ```
    pub fn horizontal<R>(&mut self, add: impl FnOnce(&mut Ui<'_>) -> R) -> InnerResponse<R> {
        let height = self.ctx.style().spacing.control_height;
        self.horizontal_with_height(height, add)
    }

    fn horizontal_with_height<R>(
        &mut self,
        height: f32,
        add: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> InnerResponse<R> {
        let available = self.available_rect();
        let region = Rect::new(available.x, available.y, available.w, height);
        let (inner, used) = {
            let mut child = self.child(region, Layout::left_to_right());
            let inner = add(&mut child);
            let used = child.min_rect();
            (
                inner,
                Rect::new(
                    region.x,
                    region.y.min(used.y),
                    used.right() - region.x,
                    used.bottom().max(region.bottom()) - region.y.min(used.y),
                ),
            )
        };

        self.advance_past(used);
        let id = self.next_auto_id();
        InnerResponse {
            inner,
            response: self.hover_response(used, id),
        }
    }

    /// A full-width row exactly `height` tall. Widgets run left to right, vertically centred.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # fn show(ui: &mut Ui<'_>) {
    /// ui.row(48.0, |ui| {
    ///     ui.label("A taller row");
    /// });
    /// # }
    /// ```
    pub fn row<R>(&mut self, height: f32, add: impl FnOnce(&mut Ui<'_>) -> R) -> InnerResponse<R> {
        let available = self.available_rect();
        let region = Rect::new(available.x, available.y, available.w, height);
        let inner = {
            let mut child = self.child(region, Layout::left_to_right());
            add(&mut child)
        };

        self.advance_past(region);
        let id = self.next_auto_id();
        InnerResponse {
            inner,
            response: self.hover_response(region, id),
        }
    }

    /// Lays `add`'s widgets out top to bottom.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # fn show(ui: &mut Ui<'_>) {
    /// ui.horizontal(|ui| {
    ///     ui.spinner();
    ///
    ///     ui.vertical(|ui| {
    ///         ui.label("Downloading");
    ///         ui.weak("12 of 40 files");
    ///     });
    /// });
    /// # }
    /// ```
    pub fn vertical<R>(&mut self, add: impl FnOnce(&mut Ui<'_>) -> R) -> InnerResponse<R> {
        self.with_layout(Layout::top_down(), add)
    }

    /// Like [`Ui::vertical`], with every widget stretched to the full width.
    pub fn vertical_justified<R>(
        &mut self,
        add: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> InnerResponse<R> {
        self.with_layout(Layout::top_down().with_cross_justify(true), add)
    }

    /// Runs `add` in a box as tall as one line of each of `styles`, `gap` apart. In a row this
    /// centres several lines of text next to a picture.
    ///
    /// ```
    /// use pgui::prelude::*;
    ///
    /// fn contact(ui: &mut Ui<'_>, photo: Texture, name: &str, city: &str) {
    ///     ui.row(48.0, |ui| {
    ///         ui.image(photo, Vec2::new(40.0, 40.0));
    ///
    ///         let width = ui.available_width();
    ///         ui.text_block(width, &[TextStyle::Body, TextStyle::Secondary], 2.0, |ui| {
    ///             ui.label(name);
    ///             ui.weak(city);
    ///         });
    ///     });
    /// }
    /// ```
    pub fn text_block<R>(
        &mut self,
        width: f32,
        styles: &[TextStyle],
        gap: f32,
        add: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> InnerResponse<R> {
        let lines: f32 = styles
            .iter()
            .map(|&style| self.ctx.line_height(style))
            .sum();

        let gaps = gap * styles.len().saturating_sub(1) as f32;
        let size = Vec2::new(width.max(0.0), lines + gaps);

        self.allocate_ui(size, Layout::top_down().with_spacing(gap), add)
    }

    /// The width for a widget that gives way to others in the same row.
    ///
    /// This is `ideal`, or less when `reserved` pixels are needed next to it, down to `min`. Below
    /// that the others have to go.
    ///
    /// ```
    /// use pgui::prelude::*;
    ///
    /// fn search_row(ui: &mut Ui<'_>, query: &mut String) {
    ///     ui.horizontal(|ui| {
    ///         let filter = Button::new("Filter");
    ///         let width = ui.width_beside(300.0, 160.0, filter.natural_width(ui));
    ///
    ///         ui.add(TextEdit::new(query).search().width(width));
    ///         if ui.available_width() >= filter.natural_width(ui) {
    ///             ui.add(filter);
    ///         }
    ///     });
    /// }
    /// ```
    pub fn width_beside(&self, ideal: f32, min: f32, reserved: f32) -> f32 {
        let room = self.available_width();
        let left = room - reserved - self.spacing();

        ideal.min(left).max(min).min(room).floor()
    }

    /// Runs `add` over the space left, `margin` from its edges, without taking any of it. For
    /// something in the corner of a card.
    pub fn overlay<R>(
        &mut self,
        margin: Margin,
        layout: Layout,
        add: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> R {
        let area = margin.shrink(self.available_rect());
        add(&mut self.child(area, layout))
    }

    /// Runs `add` for something that comes and goes. It is as visible as `amount` says, from 0 to
    /// 1, takes only that share of its room, and reacts once it is fully there.
    ///
    /// ```
    /// use pgui::prelude::*;
    ///
    /// fn toolbar(ui: &mut Ui<'_>, can_share: bool) {
    ///     let id = ui.make_id("share");
    ///     let shown = ui.ctx_mut().animate_bool(id, can_share);
    ///
    ///     ui.horizontal(|ui| {
    ///         ui.partly_shown(shown, |ui| ui.button("Share"));
    ///         ui.button("Print");
    ///     });
    /// }
    /// ```
    pub fn partly_shown<R>(
        &mut self,
        amount: f32,
        add: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> Option<R> {
        if amount <= 0.0 {
            return None;
        }

        let region = self.available_rect();
        let layout = self.layout;
        let mut child = self.child(region, layout);
        child.multiply_opacity(amount);
        child.set_inert(amount < 1.0);
        let inner = add(&mut child);
        let used = child.min_rect();
        drop(child);

        let length = if layout.direction.is_horizontal() {
            used.w
        } else {
            used.h
        };

        self.extend_used(used);
        self.add_space((length + self.spacing()) * amount);

        Some(inner)
    }

    /// Runs `add` and fades it in whenever `key` changes, such as the title of a page that shows
    /// something else.
    pub fn fading_in<R>(&mut self, key: impl Hash, add: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        let id = self.next_auto_id().with("fading_in");
        let key = Id::new(key);

        let (shown_key, progress) = self.ctx.memory().get::<(Id, f32)>(id).unwrap_or((key, 0.0));
        let progress = if shown_key == key { progress } else { 0.0 };

        let step = self.input().delta_seconds.min(MAX_ENTRANCE_STEP);
        let progress = self
            .ctx
            .animator()
            .step_toward(progress, 1.0, STANDARD_SECONDS, step);

        self.ctx.memory_mut().insert(id, (key, progress));

        let opacity = self.opacity;
        self.multiply_opacity(ease_out_cubic(progress));
        let result = add(self);
        self.opacity = opacity;

        result
    }

    /// Runs `add` for one of several parts that appear one after the other, each rising into its
    /// place. The part with the lowest `order` comes first. Every part needs an order of its own.
    ///
    /// ```
    /// use pgui::prelude::*;
    ///
    /// fn welcome(ui: &mut Ui<'_>) {
    ///     ui.rising_in(0, |ui| ui.heading("Welcome"));
    ///     ui.rising_in(1, |ui| ui.label("This only takes a minute."));
    ///     ui.rising_in(2, |ui| ui.button("Start"));
    /// }
    /// ```
    pub fn rising_in<R>(&mut self, order: u32, add: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        const STAGGER: f32 = 0.04;
        const DISTANCE: f32 = 8.0;

        let id = self.make_id(("rising_in", order));
        let delay = STAGGER * order as f32;
        let total = delay + STANDARD_SECONDS;

        let step = self.input().delta_seconds.min(MAX_ENTRANCE_STEP);
        let progress = self.ctx.memory().get::<f32>(id).unwrap_or(0.0);
        let progress = self.ctx.animator().step_toward(progress, 1.0, total, step);
        self.ctx.memory_mut().insert(id, progress);

        let shown = ease_out_cubic(((progress * total - delay) / STANDARD_SECONDS).clamp(0.0, 1.0));
        let offset = Vec2::new(0.0, self.ctx.snap((1.0 - shown) * DISTANCE));

        let region = self.available_rect().translate(offset);
        let layout = self.layout;
        let mut child = self.child(region, layout);
        child.multiply_opacity(shown);
        let result = add(&mut child);
        let used = child.min_rect();
        drop(child);

        // What comes below stays where it belongs.
        self.advance_past(used.translate(Vec2::new(0.0, -offset.y)));
        result
    }

    /// Runs `add` in a box of exactly `size`, placed by this `Ui`'s layout.
    pub fn allocate_ui<R>(
        &mut self,
        size: Vec2,
        layout: Layout,
        add: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> InnerResponse<R> {
        let rect = self.allocate_space(size);
        let inner = {
            let mut child = self.child(rect, layout);
            add(&mut child)
        };

        let id = self.next_auto_id();
        InnerResponse {
            inner,
            response: self.hover_response(rect, id),
        }
    }

    /// A column at most `max_width` wide, centred in the space left.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # struct Form { name: String }
    /// # impl Form { fn show(&mut self, ui: &mut Ui<'_>) {
    /// ui.centered_column(320.0, |ui| {
    ///     ui.heading("Sign in");
    ///     ui.text_edit(&mut self.name);
    /// });
    /// # }}
    /// ```
    pub fn centered_column<R>(
        &mut self,
        max_width: f32,
        add: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> InnerResponse<R> {
        let available = self.available_rect();
        let width = available.w.min(max_width);
        let region = Rect::new(
            Align::Center.place(available.x, available.w, width),
            available.y,
            width,
            available.h,
        );

        self.scope_at(region, Layout::top_down().with_cross_justify(true), add)
    }

    /// Lays `add`'s widgets out left to right in the middle of the width left, `gap` apart.
    ///
    /// The row is placed by the size it had last frame. It stays invisible on its first one, so it
    /// never jumps into place.
    ///
    /// ```
    /// use pgui::prelude::*;
    ///
    /// fn answer_buttons(ui: &mut Ui<'_>) -> bool {
    ///     ui.centered_row(8.0, |ui| {
    ///         ui.button("Later");
    ///         ui.primary_button("Install").clicked()
    ///     })
    /// }
    /// ```
    pub fn centered_row<R>(&mut self, gap: f32, add: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        let id = self.next_auto_id();
        let last_size = self.ctx.memory().get::<Vec2>(id);

        let available = self.available_rect();
        let first_size = Vec2::new(available.w, self.ctx.line_height(TextStyle::Body));
        let size = last_size.unwrap_or(first_size);

        let inset = (available.w - size.x).max(0.0) * 0.5;
        let mut region = available;
        region.split_left(self.ctx.snap(inset));
        region.h = size.y;

        let layout = Layout::left_to_right().with_spacing(gap);
        let mut row = self.child(region, layout);
        if last_size.is_none() {
            row.multiply_opacity(0.0);
        }

        let inner = add(&mut row);
        let used = Vec2::new(row.min_rect().w, row.min_rect().h);
        drop(row);

        if last_size != Some(used) {
            self.ctx.memory_mut().insert(id, used);
            self.ctx.request_repaint();
        }

        self.advance_past(Rect::new(available.x, available.y, available.w, used.y));

        inner
    }

    /// Shows contents of unknown size in the middle of the space left, at least `margin` from its
    /// sides.
    ///
    /// The block is centred by the height it had last frame. It stays invisible on its first frame,
    /// so it never jumps into place.
    pub fn centered_block<R>(
        &mut self,
        id_salt: impl Hash,
        margin: f32,
        layout: Layout,
        add: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> R {
        const MIDDLE: f32 = 0.5;
        self.block_centered_at(MIDDLE, id_salt, margin, layout, add)
    }

    /// A [`Ui::centered_block`] whose middle sits at `share` of the height, from the top. A little
    /// under a half looks centred for forms.
    pub fn block_centered_at<R>(
        &mut self,
        share: f32,
        id_salt: impl Hash,
        margin: f32,
        layout: Layout,
        add: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> R {
        let id = self.id.with(("centered_block", Id::new(id_salt)));
        let known_height = self.ctx.memory().get::<f32>(id);
        let height = known_height.unwrap_or(0.0);

        let area = self.available_rect().inset_xy(margin, 0.0);
        let top = area.y + ((area.h - height).max(0.0) * share);
        let region = Rect::new(area.x, self.ctx.snap(top), area.w, area.h);

        let mut child = self.child(region, layout);
        if known_height.is_none() {
            child.multiply_opacity(0.0);
        }

        let result = add(&mut child);
        let used = child.min_rect().h;
        drop(child);

        if known_height != Some(used) {
            self.ctx.request_repaint();
        }

        self.ctx.memory_mut().insert(id, used);

        result
    }

    /// Splits the width left into `count` equal columns `gap` apart and fills each with `add`,
    /// called with the column index.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # fn show(ui: &mut Ui<'_>) {
    /// ui.columns(2, 12.0, |column, ui| {
    ///     ui.label(format!("Column {column}"));
    /// });
    /// # }
    /// ```
    pub fn columns(
        &mut self,
        count: usize,
        gap: f32,
        mut add: impl FnMut(usize, &mut Ui<'_>),
    ) -> Response {
        let available = self.available_rect();
        let count_f = count.max(1) as f32;
        let width = ((available.w - gap * (count_f - 1.0)) / count_f).max(0.0);
        let mut bottom = available.y;

        for index in 0..count {
            let region = Rect::new(
                available.x + (width + gap) * index as f32,
                available.y,
                width,
                available.h,
            );

            let mut child = self.child(region, Layout::top_down().with_cross_justify(true));
            child.id = child.id.with(("column", index));
            add(index, &mut child);
            bottom = bottom.max(child.min_rect().bottom());
        }

        let used = Rect::new(available.x, available.y, available.w, bottom - available.y);
        self.advance_past(used);
        let id = self.next_auto_id();
        self.hover_response(used, id)
    }

    /// Runs `add` for something flexible and a column of a fixed width beside it, `gap` apart. The
    /// column goes below when there would be fewer than `min_width` pixels left next to it.
    ///
    /// `add` gets the width for the flexible part, which comes first.
    ///
    /// ```
    /// use pgui::prelude::*;
    ///
    /// fn photo_editor(ui: &mut Ui<'_>, photo: Texture, brightness: &mut f32) {
    ///     const CONTROLS: f32 = 300.0;
    ///
    ///     ui.beside_column(200.0, CONTROLS, 24.0, |ui, width| {
    ///         ui.image(photo, Vec2::new(width, width * 0.6));
    ///         ui.vertical(|ui| ui.slider(brightness, 0.0..=1.0));
    ///     });
    /// }
    /// ```
    pub fn beside_column<R>(
        &mut self,
        min_width: f32,
        column: f32,
        gap: f32,
        add: impl FnOnce(&mut Ui<'_>, f32) -> R,
    ) -> InnerResponse<R> {
        let room = self.available_width();
        let beside = room - gap - column;

        let (width, layout) = if beside >= min_width {
            (beside, Layout::left_to_right())
        } else {
            (room, Layout::top_down())
        };

        let layout = layout.with_cross_align(Align::Start).with_spacing(gap);

        self.with_layout(layout, |ui| add(ui, width))
    }

    /// Runs `add` with corners at a fixed roundness instead of the user's preference.
    pub fn with_roundness<R>(&mut self, roundness: f32, add: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        let layer = self.layer;
        let previous = self.ctx.layer_list(layer).replace_roundness(roundness);

        let result = add(self);
        self.ctx.layer_list(layer).replace_roundness(previous);

        result
    }

    /// Runs `add` drawn at `factor` times its size around the middle of this `Ui`, for things that
    /// grow into place or away. Only the drawing changes, so leave it at 1 while people can click.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// fn card(ui: &mut Ui<'_>, is_open: bool) {
    ///     let id = ui.make_id("card");
    ///     let open = ui.ctx_mut().animate_in(id, is_open);
    ///
    ///     ui.multiply_opacity(open);
    ///     ui.zoomed(0.94 + 0.06 * open, |ui| ui.heading("Hello"));
    /// }
    /// ```
    pub fn zoomed<R>(&mut self, factor: f32, add: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        let layer = self.layer;
        let middle = self.region.center();

        self.ctx.layer_list(layer).push_scale(middle, factor);
        let result = add(self);
        self.ctx.layer_list(layer).pop_scale();

        result
    }

    /// The size to draw a pressed widget at, where 1 is its full size.
    ///
    /// Buttons give way a little while they are held, so that a press is felt. Everything gives way
    /// by the same distance, however large it is.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// fn swatch(ui: &mut Ui<'_>, color: Color) -> Response {
    ///     let response = ui.allocate(Vec2::new(32.0, 32.0), Sense::CLICK);
    ///     let scale = ui.press_scale(&response);
    ///
    ///     let middle = response.rect.center();
    ///     ui.painter().scaled(middle, scale, |painter| {
    ///         painter.rect(response.rect, 6.0, color);
    ///     });
    ///
    ///     response
    /// }
    /// ```
    pub fn press_scale(&mut self, response: &Response) -> f32 {
        /// The distance that the ends of a widget move, both together.
        const DEPTH: f32 = 3.0;

        /// The most that a small widget shrinks, as a share of its size.
        const MOST: f32 = 0.07;

        let id = response.id.with("press");
        let held = self.ctx_mut().animate_bool(id, response.is_pointer_down_on);

        let length = response.rect.w.max(response.rect.h).max(1.0);
        1.0 - (DEPTH / length).min(MOST) * held
    }

    /// Grows and fades the contents in when the window has just opened.
    ///
    /// ```
    /// use pgui::prelude::*;
    ///
    /// fn window(ui: &mut Ui<'_>) {
    ///     ui.opening(|ui| {
    ///         ui.heading("Library");
    ///     });
    /// }
    /// ```
    pub fn opening<R>(&mut self, add: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        const START_SCALE: f32 = 0.97;

        let id = self.make_id("opening");
        let delta = self.input().delta_seconds;
        let progress = self.ctx.memory().get::<f32>(id).unwrap_or(0.0);
        let progress = self
            .ctx
            .animator()
            .step_toward(progress, 1.0, STANDARD_SECONDS, delta);

        self.ctx.memory_mut().insert(id, progress);

        if progress >= 1.0 {
            return add(self);
        }

        let shown = ease_out_cubic(progress);
        let result = self.zoomed(lerp(START_SCALE, 1.0, shown), add);

        let cover = self.theme().window.faded_by(1.0 - shown);
        let window = self.ctx.screen_rect();
        self.painter_on(Layer::Tooltip).rect(window, 0.0, cover);

        result
    }

    /// Runs `add` in the space left and shakes it from side to side when it `starts`, the way a
    /// form says no.
    pub fn shaking<R>(
        &mut self,
        id_salt: impl Hash,
        starts: bool,
        add: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> R {
        const DURATION: f32 = 0.4;
        const DISTANCE: f32 = 8.0;
        const TURNS: f32 = 3.0;

        let id = self.make_id(("shake", Id::new(id_salt)));
        let now = self.input().time;
        if starts {
            self.ctx.memory_mut().insert(id, now);
        }

        let started = self.ctx.memory().get::<Instant>(id);
        let elapsed = started.map_or(DURATION, |started| {
            now.saturating_duration_since(started).as_secs_f32()
        });

        let mut region = self.available_rect();
        if elapsed < DURATION && self.ctx.animator().is_enabled() {
            let progress = elapsed / DURATION;
            let swing = (progress * TURNS * std::f32::consts::TAU).sin();

            region.x += swing * DISTANCE * (1.0 - progress);
            self.ctx.request_repaint();
        }

        let layout = self.layout;
        self.scope_at(region, layout, add).inner
    }

    /// Runs `add` on another layer over `region`, clipped to the window. Used by overlays.
    pub fn on_layer<R>(
        &mut self,
        layer: Layer,
        id: Id,
        region: Rect,
        add: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> R {
        let screen = self.ctx.screen_rect();
        let mut child = Ui::new(self.ctx, id, layer, region, screen, Layout::top_down());
        child.opacity = self.opacity;
        child.inert = self.inert;
        child.is_out_of_reach = self.is_out_of_reach;
        add(&mut child)
    }

    // ---- Widgets --------------------------------------------------------------------------------

    /// Shows a widget in the next place of the layout.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # struct Form { can_delete: bool }
    /// # impl Form { fn show(&mut self, ui: &mut Ui<'_>) {
    /// ui.add(Button::new("Delete").icon(Icon::Trash).enabled(self.can_delete));
    /// # }}
    /// ```
    pub fn add(&mut self, widget: impl Widget) -> Response {
        widget.ui(self)
    }

    /// Adds a widget in an exact rectangle instead of at the cursor.
    pub fn put(&mut self, rect: Rect, widget: impl Widget) -> Response {
        let mut child = self.child(rect, Layout::top_down().with_cross_justify(true));
        let response = widget.ui(&mut child);
        drop(child);
        self.extend_used(rect);
        response
    }
}

/// Anything that can be added to a [`Ui`].
///
/// Implement it for your own widgets: take the room you need with [`Ui::allocate_with_id`], draw
/// with [`Ui::painter`] and return the response.
pub trait Widget {
    /// Places and draws the widget, and reports what happened to it.
    fn ui(self, ui: &mut Ui<'_>) -> Response;
}

impl<F: FnOnce(&mut Ui<'_>) -> Response> Widget for F {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        self(ui)
    }
}

impl std::fmt::Debug for Ui<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Ui")
            .field("id", &self.id)
            .field("layer", &self.layer)
            .field("region", &self.region)
            .field("cursor", &self.cursor)
            .field("layout", &self.layout)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::{Context, RawInput};

    #[test]
    fn a_column_goes_below_when_there_is_too_little_room_beside_it() {
        const MIN_WIDTH: f32 = 200.0;
        const COLUMN: Vec2 = Vec2::new(300.0, 80.0);
        const GAP: f32 = 20.0;

        let layout_at = |window: f32| {
            let input = RawInput {
                screen_size: Vec2::new(window, 600.0),
                ..RawInput::default()
            };

            let mut places = (Rect::ZERO, Rect::ZERO);
            Context::new().run(input, |ui| {
                ui.beside_column(MIN_WIDTH, COLUMN.x, GAP, |ui, width| {
                    let flexible = ui.allocate_space(Vec2::new(width, 50.0));
                    places = (flexible, ui.allocate_space(COLUMN));
                });
            });

            places
        };

        let (flexible, column) = layout_at(520.0);
        assert_eq!(flexible.w, MIN_WIDTH);
        assert_eq!(column.origin(), Vec2::new(MIN_WIDTH + GAP, 0.0));

        let (flexible, column) = layout_at(519.0);
        assert_eq!(flexible.w, 519.0);
        assert_eq!(column.origin(), Vec2::new(0.0, 50.0 + GAP));
    }

    #[test]
    fn a_centred_row_puts_tall_widgets_in_the_middle_and_below_what_came_before() {
        const ABOVE: f32 = 50.0;
        const WIDGET: Vec2 = Vec2::new(100.0, 60.0);

        let mut ctx = Context::new();
        let mut placed = Rect::default();
        let mut below = 0.0;

        for _ in 0..2 {
            ctx.run(RawInput::default(), |ui| {
                ui.set_spacing(0.0);
                ui.add_space(ABOVE);

                let top = ui.cursor().y;
                placed = ui.centered_row(0.0, |ui| ui.allocate_space(WIDGET));
                below = ui.cursor().y;

                assert_eq!(top, ABOVE);
            });
        }

        assert_eq!(placed.center().x, 400.0);
        assert_eq!(placed.y, ABOVE);
        assert_eq!(below, ABOVE + WIDGET.y);
    }

    #[test]
    fn several_texts_fade_in_beside_each_other() {
        const FRAME: Duration = Duration::from_millis(16);
        const FRAMES: u32 = 60;

        let start = Instant::now();
        let mut ctx = Context::new();
        let mut shown = [0.0; 2];

        for frame in 0..FRAMES {
            let input = RawInput {
                time: start + FRAME * frame,
                ..RawInput::default()
            };

            ctx.run(input, |ui| {
                for (opacity, text) in shown.iter_mut().zip(["Copying", "3 files left"]) {
                    ui.vertical(|ui| {
                        *opacity = ui.fading_in(text, |ui| ui.opacity);
                    });
                }
            });
        }

        assert_eq!(shown, [1.0, 1.0]);
    }

    #[test]
    fn a_centered_row_stays_visible_for_as_long_as_it_is_shown() {
        const FRAME: Duration = Duration::from_millis(16);
        const SHOWN_FOR: Duration = Duration::from_secs(25);
        const WIDGET: Vec2 = Vec2::new(80.0, 24.0);

        let start = Instant::now();
        let mut ctx = Context::new();
        let mut frame_with = |time: Duration| {
            let input = RawInput {
                time: start + time,
                ..RawInput::default()
            };

            let mut opacity = 0.0;
            ctx.run(input, |ui| {
                ui.centered_row(0.0, |ui| {
                    ui.allocate_space(WIDGET);
                    opacity = ui.opacity;
                });
            });

            opacity
        };

        assert_eq!(frame_with(Duration::ZERO), 0.0, "it is not measured yet");

        let mut time = FRAME;
        while time < SHOWN_FOR {
            assert_eq!(frame_with(time), 1.0, "it is gone after {time:?}");
            time += FRAME;
        }
    }

    #[test]
    fn what_moves_after_a_pause_starts_at_its_beginning() {
        const PAUSE: Duration = Duration::from_secs(3);

        let start = Instant::now();
        let mut ctx = Context::new();
        let mut shown_at = |time: Instant, is_on: bool| {
            let input = RawInput {
                time,
                ..RawInput::default()
            };

            let mut shown = 0.0;
            ctx.run(input, |ui| {
                shown = ui.ctx_mut().animate_bool(Id::new("light"), is_on);
            });

            shown
        };

        shown_at(start, false);
        let first = shown_at(start + PAUSE, true);
        assert!(first > 0.0 && first < 0.5, "it jumped to {first}");

        let second = shown_at(start + PAUSE + Duration::from_millis(16), true);
        assert!(second > first && second < 0.75, "it jumped to {second}");
    }
}
