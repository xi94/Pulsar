//! The narrow strip of pictures beside a page, for switching between a few big things.

use std::collections::HashMap;
use std::hash::Hash;
use std::time::{Duration, Instant};

use crate::animation::{SETTLED_PIXELS, STANDARD_RATE};
use crate::containers::ScrollArea;
use crate::geometry::lerp;
use crate::graphics::{Texture, UvRect};
use crate::input::{CursorKind, Key};
use crate::overlays::tooltip_beside;
use crate::style::visuals::{LIFT, LIFT_STRONG};
use crate::style::{GlassSurface, Icon, TextStyle};
use crate::ui::{Align2, Context, Highlight, Id, Layer, Painter, Response, Sense, Ui, Widget};
use crate::widgets::progress::busy_turn;
use crate::{Color, CornerRadii, Rect, Vec2};

const GAP: f32 = 4.0;
const MARKER: Vec2 = Vec2::new(3.0, 18.0);

/// How clearly the tiles that are not chosen show. A light window needs more, since pale pictures
/// fade into it.
const IDLE_ON_DARK: f32 = 0.8;
const IDLE_ON_LIGHT: f32 = 1.0;

/// How strong the backing is that keeps pale pictures visible on a light window.
const BACKING: f32 = 0.7;

/// How large a rail and its buttons are.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Size {
    tile: f32,
    radius: f32,
    picture: f32,
    picture_radius: f32,

    /// A button without a picture, which is lower than the tiles in a small rail.
    button: Vec2,
    icon: f32,

    /// The space above and below the tiles.
    padding: f32,
}

const REGULAR: Size = Size {
    tile: 40.0,
    radius: 6.0,
    picture: 24.0,
    picture_radius: 3.0,
    button: Vec2::new(40.0, 40.0),
    icon: 18.0,
    padding: 10.0,
};

const SMALL: Size = Size {
    tile: 38.0,
    radius: 4.0,
    picture: 22.0,
    picture_radius: 4.0,
    button: Vec2::new(34.0, 30.0),
    icon: 15.0,
    padding: 12.0,
};

impl Size {
    /// From the top of one tile to the top of the next.
    fn pitch(self) -> f32 {
        self.tile + GAP
    }
}

/// Holding a tile this long lifts it, or this long when it is also pulled away.
const LONG_PRESS: Duration = Duration::from_millis(500);
const PULLED_PRESS: Duration = Duration::from_millis(180);

/// A held tile starts to rise after this long, so ordinary clicks do not move it.
const RISE_DELAY: Duration = Duration::from_millis(80);
const PULL_DISTANCE: f32 = 6.0;
const RISE_WHILE_PRESSED: f32 = 0.8;
const LIFT_GROWTH: f32 = 0.06;
const PLACEHOLDER_ALPHA: u8 = 34;

/// How hard a tile is pulled to its place. Without any bounce, so that it only ever moves one way.
const STIFFNESS: f32 = 950.0;
const DAMPING: f32 = 1.0;

const AUTO_SCROLL_ZONE: f32 = 48.0;
const AUTO_SCROLL_SPEED: f32 = 720.0;

/// A tile with an icon, for the fixed buttons above and below a [`Rail`].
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

/// What a button's colour says about it.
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

    /// A smaller button, for a [`Rail::small`].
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

                let area = tile.centered(size.icon, size.icon);

                if turns == 0.0 {
                    painter.icon(area, icon, ink);
                } else {
                    painter.rotated_icon(area, icon, turns, ink);
                }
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

/// One entry of a [`Rail`].
#[derive(Debug, Clone, Copy)]
pub struct RailItem<'a, T> {
    pub value: T,
    pub name: &'a str,

    /// Shown once it has loaded.
    pub picture: Option<Texture>,
}

/// A scrolling column of pictures with one chosen. People put them in another order by holding one
/// and dragging it.
///
/// ```
/// use pgui::prelude::*;
/// use pgui::widgets::{Rail, RailItem};
///
/// fn album_rail(ui: &mut Ui<'_>, albums: &mut Vec<u32>, selected: &mut u32) {
///     let items = albums.iter().map(|&album| RailItem {
///         value: album,
///         name: "Album",
///         picture: None,
///     });
///
///     let rail = Rail::new("albums", items, *selected).show(ui);
///
///     if let Some(album) = rail.clicked {
///         *selected = album;
///     }
///     if let Some(order) = rail.reordered {
///         *albums = order;
///     }
/// }
/// ```
#[derive(Debug, Clone)]
#[must_use = "show it with `.show(ui)`"]
pub struct Rail<'a, T> {
    id_salt: Id,
    items: Vec<RailItem<'a, T>>,
    selected: T,
    shown: f32,
    size: Size,
    is_reorderable: bool,

    highlight: Highlight<T>,
}

/// What people did with a [`Rail`] this frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RailResponse<T> {
    pub clicked: Option<T>,
    pub hovered: Option<T>,

    /// Every value in its new order, once a dragged tile was put down somewhere else.
    pub reordered: Option<Vec<T>>,
}

/// What a rail remembers between frames.
#[derive(Debug)]
struct RailState<T> {
    /// The order on screen. It runs ahead of the application's while a tile is dragged.
    order: Vec<T>,
    motion: HashMap<T, Motion>,
    press: Option<HeldTile<T>>,
    drag: Option<Drag<T>>,

    /// The tile drawn above the others: held, dragged or still settling.
    raised: Option<T>,

    /// Set once the raised tile was picked up, so letting go does not count as a click.
    was_dragged: bool,
    lift: f32,

    selected: Option<T>,
    scroll: f32,
}

impl<T> Default for RailState<T> {
    fn default() -> Self {
        Self {
            order: Vec::new(),
            motion: HashMap::new(),
            press: None,
            drag: None,
            raised: None,
            was_dragged: false,
            lift: 0.0,
            selected: None,
            scroll: 0.0,
        }
    }
}

/// How far a tile is from its slot, on its way back.
#[derive(Debug, Clone, Copy, Default)]
struct Motion {
    offset: f32,
    velocity: f32,
}

#[derive(Debug, Clone, Copy)]
struct HeldTile<T> {
    value: T,
    since: Instant,
    point: Vec2,
}

#[derive(Debug)]
struct Drag<T> {
    value: T,

    /// Where in the tile the pointer holds it.
    grab: Vec2,
    pointer: Vec2,
    start_order: Vec<T>,
}

impl<T: Copy + Eq + Hash> RailState<T> {
    fn slot_of(&self, value: T) -> usize {
        self.order
            .iter()
            .position(|&other| other == value)
            .unwrap_or(0)
    }

    fn tile(&self, slots: Slots, value: T) -> Rect {
        if let Some(drag) = &self.drag
            && drag.value == value
        {
            let corner = drag.pointer - drag.grab;
            return Rect::new(corner.x, corner.y, slots.size.tile, slots.size.tile);
        }

        let offset = self.motion.get(&value).map_or(0.0, |motion| motion.offset);
        slots
            .rect(self.slot_of(value) as f32)
            .translate(Vec2::new(0.0, offset))
    }

    /// Lifts a tile that was held for long enough, or sooner when it is pulled away.
    fn follow_press(&mut self, ui: &Ui<'_>, slots: Slots) {
        let Some(press) = self.press else {
            return;
        };

        let pointer = ui.input().pointer;
        let Some(position) = pointer.position.filter(|_| pointer.is_down) else {
            self.press = None;
            return;
        };

        let held = ui.input().time.saturating_duration_since(press.since);
        let is_pulled = position.distance(press.point) > PULL_DISTANCE;

        let rising = held.saturating_sub(RISE_DELAY).as_secs_f32();
        let charge = rising / LONG_PRESS.saturating_sub(RISE_DELAY).as_secs_f32();
        self.lift = RISE_WHILE_PRESSED * charge.min(1.0).powi(2);
        ui.ctx().request_repaint();

        let needed = if is_pulled { PULLED_PRESS } else { LONG_PRESS };
        if held >= needed {
            self.pick_up(press, slots);
        } else if is_pulled {
            self.press = None;
        }
    }

    fn pick_up(&mut self, press: HeldTile<T>, slots: Slots) {
        let tile = self.tile(slots, press.value);

        self.drag = Some(Drag {
            value: press.value,
            grab: press.point - tile.origin(),
            pointer: press.point,
            start_order: self.order.clone(),
        });

        self.motion.remove(&press.value);
        self.press = None;
        self.was_dragged = true;
    }

    /// Moves the dragged tile with the pointer. Returns the new order once it was put down in a
    /// different place.
    fn follow_drag(&mut self, ui: &mut Ui<'_>, slots: Slots) -> Option<Vec<T>> {
        let drag = self.drag.as_mut()?;
        let pointer = ui.input().pointer;
        let was_cancelled = ui.input_mut().consume_key(Key::Escape);

        if let Some(position) = pointer.position {
            drag.pointer = position;
        }

        if was_cancelled || !pointer.is_down {
            return self.put_down(slots, was_cancelled);
        }

        let value = drag.value;
        let last = self.order.len().saturating_sub(1) as f32;
        let reached = (self.tile(slots, value).y - slots.rect(0.0).y) / slots.size.pitch();
        let slot = reached.round().clamp(0.0, last) as usize;

        if slot != self.slot_of(value) {
            let mut order = self.order.clone();
            order.retain(|&other| other != value);
            order.insert(slot, value);
            self.reorder(order, slots);
        }

        ui.ctx_mut().set_cursor(CursorKind::Move);
        ui.ctx().request_repaint();
        None
    }

    fn put_down(&mut self, slots: Slots, was_cancelled: bool) -> Option<Vec<T>> {
        let drag = self.drag.as_ref()?;
        let value = drag.value;
        let start_order = drag.start_order.clone();
        let top = self.tile(slots, value).y;

        self.drag = None;
        if was_cancelled {
            self.reorder(start_order.clone(), slots);
        }

        let slot = slots.rect(self.slot_of(value) as f32);
        let landing = Motion {
            offset: top - slot.y,
            velocity: 0.0,
        };

        self.motion.insert(value, landing);

        (self.order != start_order).then(|| self.order.clone())
    }

    /// Takes over a new order. Every tile stays where it is and slides to its new slot from there.
    fn reorder(&mut self, order: Vec<T>, slots: Slots) {
        let tops: Vec<(T, f32)> = order
            .iter()
            .map(|&value| (value, self.tile(slots, value).y))
            .collect();

        self.order = order;

        for (slot, (value, top)) in tops.into_iter().enumerate() {
            let motion = self.motion.entry(value).or_default();
            motion.offset = top - slots.rect(slot as f32).y;
        }
    }

    fn settle(&mut self, ctx: &Context, delta: f32) {
        self.motion.retain(|_, motion| {
            motion.offset = ctx.animator().spring_toward(
                motion.offset,
                &mut motion.velocity,
                0.0,
                STIFFNESS,
                DAMPING,
                delta,
                SETTLED_PIXELS,
            );

            motion.offset != 0.0
        });

        if self.press.is_some() {
            return;
        }

        let target = if self.drag.is_some() { 1.0 } else { 0.0 };
        self.lift = ctx
            .animator()
            .ease_toward(self.lift, target, STANDARD_RATE, delta);

        if self.drag.is_none() && self.lift == 0.0 && self.motion.is_empty() {
            self.raised = None;
            self.was_dragged = false;
        }
    }

    /// How fast the rail scrolls while a tile is held near one of its ends, in pixels per second.
    fn auto_scroll_speed(&self, viewport: Rect) -> f32 {
        let Some(drag) = &self.drag else {
            return 0.0;
        };

        let above = (viewport.y + AUTO_SCROLL_ZONE - drag.pointer.y) / AUTO_SCROLL_ZONE;
        let below = (drag.pointer.y - viewport.bottom() + AUTO_SCROLL_ZONE) / AUTO_SCROLL_ZONE;

        (below.clamp(0.0, 1.0) - above.clamp(0.0, 1.0)) * AUTO_SCROLL_SPEED
    }
}

/// Where the slots of a rail are on screen.
#[derive(Debug, Clone, Copy)]
struct Slots {
    column: Rect,
    size: Size,
}

impl Slots {
    fn rect(self, slot: f32) -> Rect {
        let tile = self.size.tile;

        Rect::new(
            self.column.center().x - tile * 0.5,
            self.column.y + self.size.padding + slot * self.size.pitch(),
            tile,
            tile,
        )
    }
}

impl<'a, T: Copy + Eq + Hash + 'static> Rail<'a, T> {
    /// The space the rail leaves above its first tile.
    pub const PADDING: f32 = REGULAR.padding;

    pub fn new(
        id_salt: impl Hash,
        items: impl IntoIterator<Item = RailItem<'a, T>>,
        selected: T,
    ) -> Self {
        Self {
            id_salt: Id::new(id_salt),
            items: items.into_iter().collect(),
            selected,
            shown: 1.0,
            size: REGULAR,
            is_reorderable: true,
            highlight: Highlight::UnderPointer,
        }
    }

    /// A smaller rail, for a menu. Its marker is in the colour of the text.
    pub fn small(mut self) -> Self {
        self.size = SMALL;
        self
    }

    /// Whether people can drag the tiles into another order. They can unless this says otherwise.
    pub fn reorderable(mut self, is_reorderable: bool) -> Self {
        self.is_reorderable = is_reorderable;
        self
    }

    /// Lights this tile up instead of the one under the pointer, for a rail that the arrow keys
    /// move through as well.
    pub fn highlight(mut self, value: Option<T>) -> Self {
        self.highlight = Highlight::Only(value);
        self
    }

    /// How high the rail is when it does not have to scroll.
    pub fn height(&self) -> f32 {
        let tiles = self.items.len() as f32 * self.size.pitch() - GAP;
        self.size.padding * 2.0 + tiles.max(0.0)
    }

    /// Marks the selection by an `amount` from 0 to 1, for a marker that follows a page fading in.
    pub fn selection_shown(mut self, amount: f32) -> Self {
        self.shown = amount;
        self
    }

    /// Shows the rail in the space left.
    pub fn show(self, ui: &mut Ui<'_>) -> RailResponse<T> {
        let id = ui.make_id(("rail", self.id_salt));
        let mut state = ui
            .ctx_mut()
            .memory_mut()
            .take::<RailState<T>>(id)
            .unwrap_or_default();

        if state.drag.is_none() {
            state.order = self.items.iter().map(|item| item.value).collect();
        }

        let height = self.height();
        let output = self.scroll_area(ui, &mut state, height).show(ui, |ui| {
            let column = ui.allocate_space(Vec2::new(ui.available_width(), height));
            let slots = Slots {
                column,
                size: self.size,
            };

            self.show_tiles(ui, id, &mut state, slots)
        });

        state.scroll = output.offset;
        show_drag_hint(ui, id, state.drag.is_some());
        ui.ctx_mut().memory_mut().insert(id, state);

        output.inner
    }

    fn scroll_area(&self, ui: &Ui<'_>, state: &mut RailState<T>, height: f32) -> ScrollArea {
        let mut area = ScrollArea::vertical()
            .id_salt("rail")
            .content_height(height);

        let speed = state.auto_scroll_speed(ui.available_rect());
        if speed != 0.0 {
            area = area.jump_to(state.scroll + speed * ui.input().delta_seconds);
        }

        if state.selected.replace(self.selected) != Some(self.selected) {
            let slot = state.slot_of(self.selected) as f32;
            let top = self.size.padding + slot * self.size.pitch();
            area = area.reveal(top..top + self.size.tile);
        }

        area
    }

    fn show_tiles(
        &self,
        ui: &mut Ui<'_>,
        id: Id,
        state: &mut RailState<T>,
        slots: Slots,
    ) -> RailResponse<T> {
        state.follow_press(ui, slots);
        let reordered = state.follow_drag(ui, slots);
        state.settle(ui.ctx(), ui.input().delta_seconds);

        let slot = state.slot_of(self.selected) as f32;
        let slot = ui.ctx_mut().animate(id.with("selection"), slot);
        let chosen = slots.rect(slot);

        let mut painter = ui.painter();
        let tint = painter.theme().tint(LIFT_STRONG * self.shown);
        painter.rect(chosen, self.size.radius, tint);

        let row = Rect::new(slots.column.x, chosen.y, slots.column.w, chosen.h);
        let marker = if self.size == SMALL {
            painter.theme().text
        } else {
            painter.accent()
        };

        paint_marker(&mut painter, row, self.shown, marker);

        let mut clicked = None;
        let mut hovered = None;
        for item in &self.items {
            let tile = state.tile(slots, item.value);
            let tile_id = id.with(item.value);
            let response = ui.interact(tile, tile_id, Sense::CLICK);
            let is_lit = self.highlight.is_on(item.value, response.hovered);
            let hover = ui.ctx_mut().animate_bool(tile_id, is_lit);

            if response.hovered {
                hovered = Some(item.value);
            }

            if self.is_reorderable
                && response.pressed
                && let Some(point) = response.pointer
            {
                state.press = Some(HeldTile {
                    value: item.value,
                    since: ui.input().time,
                    point,
                });

                state.raised = Some(item.value);
                state.was_dragged = false;
            }

            if response.clicked() && !state.was_dragged {
                clicked = Some(item.value);
            }

            if state.drag.is_none() {
                tooltip_beside(ui, &response, item.name);
            }

            if state.raised == Some(item.value) {
                self.paint_raised(ui, state, slots, item, hover);
            } else if ui.is_visible(tile) {
                self.paint_tile(&mut ui.painter(), tile, item, hover);
            }
        }

        RailResponse {
            clicked,
            hovered,
            reordered,
        }
    }

    fn paint_tile(
        &self,
        painter: &mut Painter<'_>,
        tile: Rect,
        item: &RailItem<'_, T>,
        hover: f32,
    ) {
        let chosen = if item.value == self.selected {
            self.shown
        } else {
            0.0
        };

        let hover = hover * (1.0 - chosen);

        let tint = painter.theme().tint(LIFT * hover);
        painter.rect(tile, self.size.radius, tint);

        let Some(picture) = item.picture else {
            return;
        };

        let idle = if painter.theme().is_light() {
            IDLE_ON_LIGHT
        } else {
            IDLE_ON_DARK
        };

        let tint = Color::WHITE.faded_by(lerp(idle, 1.0, chosen.max(hover)));
        let area = tile.centered(self.size.picture, self.size.picture);
        let uv = UvRect::cover(1.0, picture.aspect());

        painter.glow_backing(area, picture.id, BACKING, uv);
        painter.image(area, picture.id, tint, self.size.picture_radius, uv);
    }

    /// Draws the held tile. Once it is picked up it leaves the rail and floats above the window.
    fn paint_raised(
        &self,
        ui: &mut Ui<'_>,
        state: &RailState<T>,
        slots: Slots,
        item: &RailItem<'_, T>,
        hover: f32,
    ) {
        let lift = state.lift;
        let tile = state
            .tile(slots, item.value)
            .scale_from_center(1.0 + LIFT_GROWTH * lift);

        if state.drag.is_some() {
            let slot = slots.rect(state.slot_of(item.value) as f32);
            let mut painter = ui.painter();
            let placeholder = painter.accent().with_alpha(PLACEHOLDER_ALPHA);
            painter.rect(slot, self.size.radius, placeholder);
        }

        let mut painter = if state.was_dragged {
            ui.painter_on(Layer::Popup)
        } else {
            ui.painter()
        };

        let surface = painter.theme().popup.faded_by(lift);
        painter.panel_shadow(tile, self.size.radius, lift);
        painter.rect(tile, self.size.radius, surface);
        self.paint_tile(&mut painter, tile, item, hover);
    }
}

/// The bar at the window's edge beside the chosen tile.
fn paint_marker(painter: &mut Painter<'_>, row: Rect, shown: f32, color: Color) {
    let outer = MARKER.x * 0.5;
    let marker = Rect::new(row.x, row.center().y - MARKER.y * 0.5, MARKER.x, MARKER.y);

    let radii = CornerRadii::new(0.0, outer, outer, 0.0);
    painter.rect_with_radii(marker, radii, color.faded_by(shown));
}

/// Says at the bottom of the window how to finish or cancel a drag.
fn show_drag_hint(ui: &mut Ui<'_>, id: Id, is_dragging: bool) {
    const PLACE: &str = "Release to place";
    const CANCEL: &str = "Esc to cancel";
    const STYLE: TextStyle = TextStyle::Secondary;

    const PADDING: Vec2 = Vec2::new(14.0, 7.0);
    const MARGIN: f32 = 14.0;
    const RISE: f32 = 8.0;
    const DOT: f32 = 3.0;
    const DOT_GAP: f32 = 9.0;

    let shown = ui.ctx_mut().animate_in(id.with("drag_hint"), is_dragging);
    if shown <= 0.0 {
        return;
    }

    let window = ui.ctx().screen_rect();
    let mut painter = ui.painter_on(Layer::Popup);
    let theme = *painter.theme();

    let place_width = painter.text_width(STYLE, PLACE);
    let cancel_width = painter.text_width(STYLE, CANCEL);
    let width = PADDING.x * 2.0 + place_width + DOT_GAP * 2.0 + DOT + cancel_width;
    let height = painter.line_height(STYLE) + PADDING.y * 2.0;

    let pill = Rect::new(
        window.center().x - width * 0.5,
        window.bottom() - MARGIN - height + (1.0 - shown) * RISE,
        width,
        height,
    );

    let mut rest = pill.inset_xy(PADDING.x, 0.0);

    painter.faded(shown, |painter| {
        painter.popup_shadow(pill, height * 0.5, 1.0);
        painter.framed_glass(pill, height * 0.5, GlassSurface::Soft);

        let place = rest.split_left(place_width);
        painter.text_in(place, Align2::LEFT_CENTER, STYLE, PLACE, theme.text);

        rest.split_left(DOT_GAP);
        let dot = rest.split_left(DOT).centered(DOT, DOT);
        painter.rect(dot, DOT * 0.5, theme.text_faint);

        rest.split_left(DOT_GAP);
        painter.text_in(rest, Align2::LEFT_CENTER, STYLE, CANCEL, theme.text_dim);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const SLOTS: Slots = Slots {
        column: Rect::new(0.0, 100.0, 60.0, 400.0),
        size: REGULAR,
    };

    fn state(order: &[u8]) -> RailState<u8> {
        RailState {
            order: order.to_vec(),
            ..RailState::default()
        }
    }

    #[test]
    fn tiles_stay_where_they_are_when_the_order_changes() {
        let mut state = state(&[1, 2, 3]);
        let before: Vec<f32> = [1, 2, 3].map(|tile| state.tile(SLOTS, tile).y).to_vec();

        state.reorder(vec![3, 1, 2], SLOTS);
        let after: Vec<f32> = [1, 2, 3].map(|tile| state.tile(SLOTS, tile).y).to_vec();

        assert_eq!(before, after);
        assert_eq!(state.slot_of(3), 0);
    }

    #[test]
    fn putting_a_tile_down_reports_a_changed_order_only() {
        let mut state = state(&[1, 2]);
        let press = HeldTile {
            value: 1,
            since: Instant::now(),
            point: SLOTS.rect(0.0).center(),
        };

        state.pick_up(press, SLOTS);
        assert_eq!(state.put_down(SLOTS, false), None);

        state.pick_up(press, SLOTS);
        state.reorder(vec![2, 1], SLOTS);
        assert_eq!(state.put_down(SLOTS, false), Some(vec![2, 1]));
    }

    #[test]
    fn cancelling_a_drag_restores_the_order() {
        let mut state = state(&[1, 2]);
        let press = HeldTile {
            value: 1,
            since: Instant::now(),
            point: SLOTS.rect(0.0).center(),
        };

        state.pick_up(press, SLOTS);
        state.reorder(vec![2, 1], SLOTS);

        assert_eq!(state.put_down(SLOTS, true), None);
        assert_eq!(state.order, [1, 2]);
    }

    #[test]
    fn holding_a_tile_near_an_end_scrolls_toward_it() {
        let viewport = Rect::new(0.0, 100.0, 60.0, 300.0);
        let mut state = state(&[1, 2]);
        assert_eq!(state.auto_scroll_speed(viewport), 0.0);

        state.drag = Some(Drag {
            value: 1,
            grab: Vec2::ZERO,
            pointer: Vec2::new(30.0, 395.0),
            start_order: vec![1, 2],
        });

        assert!(state.auto_scroll_speed(viewport) > 0.0);
    }
}
