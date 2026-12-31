//! A scrolling list of cards or rows that people can pick, drag into another order and act on.

mod arrangement;
mod selection;

use std::collections::HashSet;
use std::hash::Hash;

use arrangement::Arrangement;
use selection::Picker;

use crate::animation::{MAX_ENTRANCE_STEP, STANDARD_SECONDS, ease_out_cubic};
use crate::color::to_alpha;
use crate::containers::scroll_area::ScrollView;
use crate::containers::{Grid, GridLayout, ScrollArea};
use crate::geometry::lerp;
use crate::input::{CursorKind, Key};
use crate::style::{GlassSurface, Radii, Theme};
use crate::ui::visuals::{HAIR, HAIR_STRONG, LIFT};
use crate::ui::{Highlight, Id, Layer, Layout, Painter, Response, Sense, Ui};
use crate::{Margin, Rect, Vec2};

const DRAG_THRESHOLD: f32 = 4.0;

/// The growth of a tile that is picked up. Rows are so wide that a little of it goes a long way.
const CARD_GROWTH: f32 = 0.035;
const ROW_GROWTH: f32 = 0.015;

const ROW_RADIUS: f32 = 3.0;

const AUTO_SCROLL_ZONE: f32 = 34.0;
const AUTO_SCROLL_SPEED: f32 = 540.0;

/// The space around the scroll bar.
const BAR_MARGIN: f32 = 4.0;

/// The first tiles come in one after the other, each this share of the entrance later.
const STAGGER: f32 = 0.06;
const STAGGERED_TILES: usize = 6;

const FLASH_SECONDS: f32 = 0.8;
const FLASH_ALPHA: f32 = 46.0 / 255.0;
const SELECTED_ALPHA: u8 = 38;
const OUTLINE: f32 = 1.5;
const EDGE_SHADE: f32 = 0.45;

#[derive(Debug, Clone, Copy)]
enum Shape {
    Cards(Grid),
    Rows { height: f32 },
}

impl Shape {
    fn slots(self, width: f32) -> GridLayout {
        match self {
            Self::Cards(grid) => grid.layout_for(width),
            Self::Rows { height } => GridLayout {
                columns: 1,
                item_width: width,
                item_height: height,
                gap: 0.0,
                row_gap: 0.0,
            },
        }
    }

    fn is_rows(self) -> bool {
        matches!(self, Self::Rows { .. })
    }

    fn radius(self, radii: &Radii) -> f32 {
        match self {
            Self::Cards(_) => radii.card,
            Self::Rows { .. } => ROW_RADIUS,
        }
    }

    fn growth(self) -> f32 {
        match self {
            Self::Cards(_) => CARD_GROWTH,
            Self::Rows { .. } => ROW_GROWTH,
        }
    }
}

/// A scrolling list of same-sized tiles, as cards in columns or as rows.
///
/// Every tile is known by a key of the application's choice. When the keys change, tiles slide to
/// their new places, new ones fade in, and nothing else is needed for sorting, filtering, adding or
/// removing.
///
/// People can drag tiles into another order once the list is [`TileList::reorderable`], and pick
/// several with Ctrl, Shift or a box drawn across rows once it has a [`TileList::selection`].
///
/// ```
/// use std::collections::HashSet;
/// use pgui::prelude::*;
///
/// struct Song {
///     id: u32,
///     title: String,
/// }
///
/// fn songs(ui: &mut Ui<'_>, songs: &mut Vec<Song>, picked: &mut HashSet<u32>) {
///     let ids: Vec<u32> = songs.iter().map(|song| song.id).collect();
///
///     let list = TileList::cards(210.0, 96.0)
///         .reorderable(true)
///         .selection(picked)
///         .show(ui, &ids, |ui, tile| {
///             ui.strong(&songs[tile.index].title);
///         });
///
///     if let Some(order) = list.reordered {
///         songs.sort_by_key(|song| order.iter().position(|&id| id == song.id));
///     }
/// }
/// ```
#[derive(Debug)]
#[must_use = "show it with `.show(ui, ...)`"]
pub struct TileList<'a, T> {
    id_salt: Id,
    shape: Shape,
    pub(super) margin: Margin,
    reorderable: bool,
    selection: Option<&'a mut HashSet<T>>,
    contents: Id,
    rewinds: bool,
    revealed: Option<T>,
    flashed: Option<T>,
    outlined: Option<(T, f32)>,

    /// The insets of the lines between rows from the left and the right end.
    rules: Option<(f32, f32)>,

    highlight: Highlight<T>,
    has_entrance: bool,
}

/// One tile, as its contents are shown.
#[derive(Debug, Clone, Copy)]
pub struct Tile<T> {
    /// Which of the keys that the list was given this tile is for.
    pub key: T,

    /// The tile's place among the keys the list was given.
    pub index: usize,

    /// The interaction with the tile itself, for a context menu. Buttons inside have their own.
    pub response: Response,

    /// The strength of the hover highlight, from 0 to 1. For controls that only show on hover.
    pub hover: f32,

    /// The number of tiles that a command on this one applies to: the whole selection if it is part
    /// of it.
    pub picked: usize,
}

/// The user's interaction with a [`TileList`] this frame.
#[derive(Debug, Clone, PartialEq)]
pub struct TileListResponse<T> {
    /// The tile that was clicked. Letting go of one after dragging it is not a click.
    pub clicked: Option<T>,

    /// The tile under the pointer.
    pub hovered: Option<T>,

    /// Every key in its new order, once dragged tiles were put down somewhere else.
    pub reordered: Option<Vec<T>>,

    /// Whether tiles are being dragged into another order.
    pub is_dragging: bool,

    /// The visible area, and how far down in it the tiles reach.
    pub(super) viewport: Rect,
    pub(super) tiles_bottom: f32,
}

/// The state of a list between frames.
#[derive(Debug)]
struct ListState<T> {
    /// The contents of the last frame.
    contents: Id,

    tiles: Arrangement<T>,
    picker: Picker<T>,
    press: Option<HeldTile<T>>,
    flash: Option<(T, f32)>,
    entrance: f32,
    scroll: f32,
}

/// A tile the pointer went down on, before it moved far enough to drag it.
#[derive(Debug, Clone, Copy)]
struct HeldTile<T> {
    key: T,
    point: Vec2,
}

impl<'a, T: Copy + Eq + Hash + 'static> TileList<'a, T> {
    #[track_caller]
    fn new(shape: Shape) -> Self {
        Self {
            id_salt: Id::of_caller(),
            shape,
            margin: Margin::default(),
            reorderable: false,
            selection: None,
            contents: Id::ROOT,
            rewinds: false,
            revealed: None,
            flashed: None,
            outlined: None,
            rules: None,
            highlight: Highlight::UnderPointer,
            has_entrance: true,
        }
    }

    /// Cards at least `min_width` wide, in as many columns as fit.
    #[track_caller]
    pub fn cards(min_width: f32, height: f32) -> Self {
        let grid = Grid::new(min_width, height);
        Self::new(Shape::Cards(grid))
    }

    /// Sets how far cards grow to fill the width. Space they leave stays empty beside the last
    /// column. Rows always take the whole width.
    ///
    /// ```
    /// use pgui::prelude::*;
    ///
    /// fn albums(ui: &mut Ui<'_>, ids: &[u32]) {
    ///     TileList::cards(320.0, 96.0)
    ///         .max_width(360.0)
    ///         .show(ui, ids, |ui, tile| {
    ///             ui.label(format!("Album {}", tile.key));
    ///         });
    /// }
    /// ```
    pub fn max_width(mut self, width: f32) -> Self {
        if let Shape::Cards(grid) = self.shape {
            self.shape = Shape::Cards(grid.max_item_width(width));
        }

        self
    }

    /// Rows across the whole width.
    #[track_caller]
    pub fn rows(height: f32) -> Self {
        Self::new(Shape::Rows { height })
    }

    /// Ties the list to `salt` instead of its place in the code. Another one starts the list over: it
    /// scrolls to the top and its tiles fade in again.
    pub fn id_salt(mut self, salt: impl Hash) -> Self {
        self.id_salt = Id::new(salt);
        self
    }

    /// Sets the space around the tiles. It scrolls with them, and the scroll bar lies in it.
    pub fn margin(mut self, margin: Margin) -> Self {
        self.margin = margin;
        self
    }

    /// Lets people drag tiles into another order.
    pub fn reorderable(mut self, reorderable: bool) -> Self {
        self.reorderable = reorderable;
        self
    }

    /// Lets people pick several tiles. Keys that are no longer in the list leave the selection.
    pub fn selection(mut self, selection: &'a mut HashSet<T>) -> Self {
        self.selection = Some(selection);
        self
    }

    /// Says what the list shows, such as a category. When that changes, the list goes to the top
    /// and no tile slides anywhere: the ones that stay keep still, the others fade in where they
    /// belong.
    ///
    /// ```
    /// use pgui::prelude::*;
    ///
    /// fn songs(ui: &mut Ui<'_>, playlist: &str, ids: &[u32]) {
    ///     TileList::rows(40.0)
    ///         .contents(playlist)
    ///         .show(ui, ids, |ui, tile| {
    ///             ui.label(format!("Song {}", tile.key));
    ///         });
    /// }
    /// ```
    pub fn contents(mut self, contents: impl Hash) -> Self {
        self.contents = Id::new(contents);
        self
    }

    /// Goes back to the top, for a list that was just filtered or sorted.
    pub fn rewind(mut self, rewinds: bool) -> Self {
        self.rewinds = rewinds;
        self
    }

    /// Scrolls just far enough to show a tile.
    pub fn reveal(mut self, key: T) -> Self {
        self.revealed = Some(key);
        self
    }

    /// Lights a tile up for a moment, to show where something ended up.
    pub fn flash(mut self, key: T) -> Self {
        self.flashed = Some(key);
        self
    }

    /// Outlines a tile by an `amount` from 0 to 1, for one that is open somewhere else.
    pub fn outline(mut self, key: T, amount: f32) -> Self {
        self.outlined = Some((key, amount));
        self
    }

    /// Draws a line between rows, from `left` of their start to `right` before their end. It makes
    /// way for a row that is lit.
    pub fn ruled(mut self, left: f32, right: f32) -> Self {
        self.rules = Some((left, right));
        self
    }

    /// Lights this tile up instead of the one under the pointer, for a list that the arrow keys
    /// move through as well.
    pub fn highlight(mut self, key: Option<T>) -> Self {
        self.highlight = Highlight::Only(key);
        self
    }

    /// Shows the first tiles at once instead of one after the other, for a menu.
    pub fn without_entrance(mut self) -> Self {
        self.has_entrance = false;
        self
    }

    /// Shows the list in the space left. `add` fills each visible tile.
    pub fn show(
        mut self,
        ui: &mut Ui<'_>,
        keys: &[T],
        mut add: impl FnMut(&mut Ui<'_>, &Tile<T>),
    ) -> TileListResponse<T> {
        let id = ui.widget_id("tiles", self.id_salt);
        let viewport = ui.available_rect();
        let slots = self.shape.slots(viewport.w - self.margin.horizontal());

        let mut state = ui
            .ctx_mut()
            .memory_mut()
            .take::<ListState<T>>(id)
            .unwrap_or_else(|| ListState::new(self.contents, keys, slots));

        if !self.has_entrance {
            state.entrance = 1.0;
        }

        let shows_something_else = state.contents != self.contents;
        if shows_something_else {
            state.start_over(self.contents, keys, slots);
            ui.ctx_mut().forget_animation(id.with("height"));
            self.rewinds = true;
        } else {
            state.tiles.follow(keys, slots);
        }

        if let Some(selection) = self.selection.as_deref_mut() {
            selection.retain(|key| keys.contains(key));
        }

        let tiles_height = slots.height(keys.len());
        let shown_height = ui.ctx_mut().animate(id.with("height"), tiles_height);

        let area = self.scroll_area(ui, id, &state, slots, tiles_height, viewport);
        let output = area.show_viewport(ui, |ui, view| {
            let origin = ui.max_rect().origin() + Vec2::new(self.margin.left, self.margin.top);
            let tiles_bottom = (origin.y + shown_height).max(viewport.y);

            // The space below the rows takes presses too, so this comes before the clip.
            self.press_background(ui, &mut state, id, viewport, origin);

            // Rows sit in a frame that shrinks and grows more slowly than they change. A row that
            // is held may leave it.
            if self.shape.is_rows() && state.tiles.drag.is_none() {
                let shown = viewport.with_size(viewport.w, tiles_bottom - viewport.y);
                ui.set_clip_rect(shown);
            }

            let touched = self.show_tiles(ui, view, id, &mut state, origin, &mut add);
            ui.allocate_space(Vec2::new(viewport.w, tiles_height + self.margin.vertical()));

            (touched, tiles_bottom, origin)
        });

        let (touched, tiles_bottom, origin) = output.inner;

        if let Some(shown) = state.picker.shown_box() {
            ui.painter().clipped(viewport, |painter| {
                painter.selection_box(shown.translate(origin));
            });
        }

        state.scroll = output.offset;
        let is_dragging = state.tiles.drag.is_some();
        ui.ctx_mut().memory_mut().insert(id, state);

        TileListResponse {
            clicked: touched.clicked,
            hovered: touched.hovered,
            reordered: touched.reordered,
            is_dragging,
            viewport,
            tiles_bottom,
        }
    }

    fn scroll_area(
        &self,
        ui: &Ui<'_>,
        id: Id,
        state: &ListState<T>,
        slots: GridLayout,
        tiles_height: f32,
        viewport: Rect,
    ) -> ScrollArea {
        let bar_width = ui.style().spacing.scrollbar_width;
        let bar = viewport.inset(BAR_MARGIN).split_right(bar_width);

        let mut area = ScrollArea::vertical()
            .id_salt(id)
            .content_height(tiles_height + self.margin.vertical())
            .bar(bar)
            .without_shadows();

        let speed = state.auto_scroll_speed(ui, viewport);
        if speed != 0.0 {
            area = area.jump_to(state.scroll + speed * ui.input().delta_seconds);
        }

        if self.rewinds {
            area = area.jump_to(0.0);
        }

        let revealed = self
            .revealed
            .and_then(|key| state.tiles.order.iter().position(|&other| other == key));

        if let Some(index) = revealed {
            let slot = slots.item_rect(index);
            area = area.reveal(slot.y..slot.bottom() + self.margin.vertical());
        }

        area
    }

    /// Follows the pointer and shows the tiles.
    fn show_tiles(
        &mut self,
        ui: &mut Ui<'_>,
        view: &ScrollView,
        id: Id,
        state: &mut ListState<T>,
        origin: Vec2,
        add: &mut impl FnMut(&mut Ui<'_>, &Tile<T>),
    ) -> Touched<T> {
        let held = state.press.map(|press| press.key);

        self.cancel_on_escape(ui, state);
        self.follow_press(ui, state, origin);
        let reordered = follow_drag(ui, state, self.shape, origin);
        self.follow_box(ui, state, view.viewport, origin);
        state.advance(ui, self.flashed);

        let (raised, resting): (Vec<PlacedTile<T>>, Vec<PlacedTile<T>>) = state
            .place_tiles(ui, origin)
            .into_iter()
            .partition(|tile| tile.is_raised);

        let resting: Vec<_> = resting
            .into_iter()
            .filter(|tile| tile.opacity > 0.0 && ui.is_visible(tile.rect))
            .collect();

        // Every blur comes before any card, so no card shows up blurred in the one next to it.
        let radius = self.shape.radius(&ui.style().radii);
        if !self.shape.is_rows() {
            for tile in &resting {
                let mut painter = ui.painter();
                painter.faded(tile.opacity, |painter| {
                    let radii = painter.radii(radius);
                    painter.glass_blur(tile.rect, radii, GlassSurface::Card);
                });
            }
        }

        let mut touched = Touched {
            clicked: None,
            hovered: None,
            reordered,
        };

        for tile in &resting {
            let response = self.show_tile(ui, state, id, tile, add);
            let was_held = held.or(state.press.map(|press| press.key)) == Some(tile.key);

            if response.clicked() && was_held {
                touched.clicked = Some(tile.key);
            }

            // The text on a tile can have a tooltip of its own, and still belongs to the tile.
            if response.contains_pointer {
                touched.hovered = Some(tile.key);
            }
        }

        let shade = ui.theme().shadow.with_alpha(to_alpha(EDGE_SHADE));
        for tile in &resting {
            view.shade(ui, tile.rect, shade);
        }

        self.show_raised(ui, state, id, &raised, add);

        touched
    }

    /// Shows lifted tiles above everything else in the window, so that they stay whole when they are
    /// dragged out of the list. Their shadows come first, so none falls across another lifted tile.
    fn show_raised(
        &mut self,
        ui: &mut Ui<'_>,
        state: &mut ListState<T>,
        id: Id,
        raised: &[PlacedTile<T>],
        add: &mut impl FnMut(&mut Ui<'_>, &Tile<T>),
    ) {
        if raised.is_empty() {
            return;
        }

        let lift = state.tiles.lift;
        let scale = 1.0 + self.shape.growth() * lift;
        let radius = self.shape.radius(&ui.style().radii);
        let is_dragging = state.tiles.drag.is_some();

        // The list cuts a tile off again bit by bit as it comes down.
        let window = ui.ctx().screen_rect();
        let clip = lerp(ui.clip_rect(), window, lift);

        let layer = ui.layer().max(Layer::Popup);
        ui.on_layer(layer, ui.id(), window, |ui| {
            ui.set_clip_rect(clip);

            // The wheel still has to find the list below.
            if is_dragging {
                ui.put_out_of_reach();
            }

            for tile in raised {
                let lifted = tile.rect.scale_from_center(scale);
                ui.painter().lifted_shadow(lifted, radius, lift);
            }

            for tile in raised {
                let mut lifted = ui.child(tile.rect, Layout::top_down());

                lifted.zoomed(scale, |ui| {
                    self.show_tile(ui, state, id, tile, add);
                });
            }
        });
    }

    fn show_tile(
        &mut self,
        ui: &mut Ui<'_>,
        state: &mut ListState<T>,
        id: Id,
        placed: &PlacedTile<T>,
        add: &mut impl FnMut(&mut Ui<'_>, &Tile<T>),
    ) -> Response {
        let key = placed.key;
        let tile_id = id.with(key);
        let sense = Sense::CLICK.with_cursor(CursorKind::Arrow);
        let response = ui.interact(placed.rect, tile_id, sense);

        if response.pressed {
            self.press_tile(ui, state, key, &response);
        }

        if response.secondary_clicked
            && let Some(selection) = self.selection.as_deref_mut()
            && !selection.contains(&key)
        {
            selection.clear();
        }

        let is_lit = self.highlight.is_on(key, response.contains_pointer);
        let hover = ui
            .ctx_mut()
            .animate_bool(tile_id, is_lit && !placed.is_raised);

        let lift = placed.is_raised.then_some(state.tiles.lift);

        let mut inside = ui.child(placed.rect, Layout::top_down());
        inside.multiply_opacity(placed.opacity);

        if let Some(above) = placed.above.filter(|_| !placed.is_raised) {
            let hover_above = inside.ctx().animated_value(id.with(above)).unwrap_or(0.0);
            self.paint_rule(&mut inside.painter(), placed.rect, hover.max(hover_above));
        }

        let mut painter = inside.painter();
        self.paint_face(&mut painter, placed.rect, hover, lift);
        self.paint_highlights(&mut painter, state, placed);

        let picked = self
            .selection
            .as_deref()
            .filter(|selection| selection.contains(&key))
            .map_or(1, HashSet::len);

        let tile = Tile {
            key,
            index: placed.index,
            response,
            hover,
            picked,
        };

        inside.push_id(("tile", key), |ui| add(ui, &tile));
        response
    }

    /// Draws the line above a row, unless one of the rows beside it is lit.
    fn paint_rule(&self, painter: &mut Painter<'_>, row: Rect, lit: f32) {
        const SHARE: f32 = 0.7;

        if let Some((left, right)) = self.rules {
            let line = painter.theme().separator.faded_by(SHARE * (1.0 - lit));
            painter.hline(row.x + left, row.right() - right, row.y, line);
        }
    }

    /// Draws the surface of a tile, and its `lift` if it is above the others. What is behind a card
    /// that is not has been blurred already.
    fn paint_face(&self, painter: &mut Painter<'_>, tile: Rect, hover: f32, lift: Option<f32>) {
        let theme: Theme = *painter.theme();

        match self.shape {
            Shape::Cards(_) => {
                let radius = painter.style().radii.card;
                let radii = painter.radii(radius);
                let lit = hover.max(lift.unwrap_or(0.0));

                match lift {
                    Some(lift) => painter.lifted_card(tile, radii, lift),
                    None => painter.glass_tint(tile, radii, GlassSurface::Card),
                }

                painter.glass_edge(tile, radii, theme.tint(lerp(HAIR, HAIR_STRONG, lit)), lit);
            }

            Shape::Rows { .. } => {
                painter.faded(lift.unwrap_or(0.0), |painter| {
                    let radii = painter.radii(ROW_RADIUS);
                    painter.glass(tile, radii, GlassSurface::Held);
                    painter.glass_edge(tile, radii, theme.border, 0.0);
                });

                painter.rect(tile, ROW_RADIUS, theme.tint(LIFT * hover));
            }
        }
    }

    fn paint_highlights(
        &self,
        painter: &mut Painter<'_>,
        state: &ListState<T>,
        tile: &PlacedTile<T>,
    ) {
        let accent = painter.accent();
        let radius = self.shape.radius(&painter.style().radii);

        let is_picked = self
            .selection
            .as_deref()
            .is_some_and(|selection| selection.contains(&tile.key));

        if is_picked {
            painter.rect(tile.rect, radius, accent.with_alpha(SELECTED_ALPHA));
        }

        if let Some((_, amount)) = state.flash.filter(|(key, _)| *key == tile.key) {
            painter.rect(tile.rect, radius, accent.faded_by(FLASH_ALPHA * amount));
        }

        if let Some((_, amount)) = self.outlined.filter(|(key, _)| *key == tile.key) {
            painter.outline(tile.rect, radius, OUTLINE, accent.faded_by(amount));
        }
    }

    /// Starts a drag, or picks the tile when a modifier key is held.
    fn press_tile(&mut self, ui: &Ui<'_>, state: &mut ListState<T>, key: T, response: &Response) {
        let modifiers = ui.input().modifiers;

        if let Some(selection) = self.selection.as_deref_mut() {
            if modifiers.shift {
                state.picker.extend(selection, &state.tiles.order, key);
                return;
            }

            if modifiers.shortcut {
                state.picker.toggle(selection, key);
                return;
            }
        }

        if let Some(point) = response.pointer {
            state.press = Some(HeldTile { key, point });
        }
    }

    /// Picks the pressed tile up once the pointer moved, or drops the selection once it let go.
    fn follow_press(&mut self, ui: &Ui<'_>, state: &mut ListState<T>, origin: Vec2) {
        let Some(press) = state.press else {
            return;
        };

        let pointer = ui.input().pointer;

        if !pointer.is_down {
            state.press = None;
            self.clear_selection();
            return;
        }

        let is_pulled = pointer
            .position
            .is_some_and(|position| position.distance(press.point) > DRAG_THRESHOLD);

        if !is_pulled || !self.reorderable {
            return;
        }

        let picked = self
            .selection
            .as_deref()
            .filter(|selection| self.shape.is_rows() && selection.contains(&press.key));

        let keys: Vec<T> = match picked {
            Some(selection) => state
                .tiles
                .order
                .iter()
                .copied()
                .filter(|key| selection.contains(key))
                .collect(),
            None => vec![press.key],
        };

        if keys.len() == 1 {
            self.clear_selection();
        }

        state.press = None;
        let point = list_point(self.shape, press.point, origin);
        state.tiles.pick_up(press.key, keys, point);
    }

    /// Picks what the box covers. It follows the pointer in every frame, since the list can scroll
    /// under it.
    fn follow_box(&mut self, ui: &Ui<'_>, state: &mut ListState<T>, viewport: Rect, origin: Vec2) {
        let Some(selection) = self.selection.as_deref_mut() else {
            state.picker.drawn = None;
            return;
        };

        if state.picker.drawn.is_none() {
            return;
        }

        let pointer = ui.input().pointer;
        if !pointer.is_down {
            state.picker.end_box(selection);
            return;
        }

        if let Some(position) = pointer.position {
            let slots = state.tiles.slots;
            let tiles = state
                .tiles
                .order
                .iter()
                .enumerate()
                .map(|(index, &key)| (key, slots.item_rect(index)));

            state.picker.draw_box(selection, position - origin, tiles);
        }

        if state.auto_scroll_speed(ui, viewport) != 0.0 {
            ui.ctx().request_repaint();
        }
    }

    /// Starts a box where rows leave room for one.
    fn press_background(
        &mut self,
        ui: &mut Ui<'_>,
        state: &mut ListState<T>,
        id: Id,
        viewport: Rect,
        origin: Vec2,
    ) {
        if !self.shape.is_rows() {
            return;
        }

        let sense = Sense::CLICK.with_cursor(CursorKind::Arrow);
        let background = ui.interact(viewport, id.with("background"), sense);
        let Some(selection) = self.selection.as_deref_mut() else {
            return;
        };

        if background.pressed
            && let Some(point) = background.pointer
        {
            let modifiers = ui.input().modifiers;
            let keeps_selection = modifiers.shortcut || modifiers.shift;

            state
                .picker
                .start_box(selection, point - origin, keeps_selection);
        }
    }

    /// Escape takes back a drag, a box or the selection, whichever is going on.
    fn cancel_on_escape(&mut self, ui: &mut Ui<'_>, state: &mut ListState<T>) {
        let is_dragging = state.tiles.drag.is_some();
        let is_drawing = state.picker.drawn.is_some();
        let has_selection = self
            .selection
            .as_deref()
            .is_some_and(|selection| !selection.is_empty());

        let has_gesture = is_dragging || is_drawing || has_selection;
        if !has_gesture || !ui.is_enabled() || !ui.input_mut().consume_key(Key::Escape) {
            return;
        }

        if is_dragging {
            state.tiles.cancel_drag();
        } else if let Some(selection) = self.selection.as_deref_mut() {
            if is_drawing {
                state.picker.cancel_box(selection);
            } else {
                selection.clear();
            }
        }
    }

    fn clear_selection(&mut self) {
        if let Some(selection) = self.selection.as_deref_mut() {
            selection.clear();
        }
    }
}

/// The interaction with the tiles this frame.
#[derive(Debug)]
struct Touched<T> {
    clicked: Option<T>,
    hovered: Option<T>,
    reordered: Option<Vec<T>>,
}

/// A tile and where it is drawn this frame.
#[derive(Debug, Clone, Copy)]
struct PlacedTile<T> {
    key: T,

    /// The tile before this one.
    above: Option<T>,

    index: usize,
    rect: Rect,
    is_raised: bool,
    opacity: f32,
}

impl<T: Copy + Eq + Hash> ListState<T> {
    fn new(contents: Id, keys: &[T], slots: GridLayout) -> Self {
        Self {
            contents,
            tiles: Arrangement::new(keys.to_vec(), slots),
            picker: Picker::default(),
            press: None,
            flash: None,
            entrance: 0.0,
            scroll: 0.0,
        }
    }

    fn start_over(&mut self, contents: Id, keys: &[T], slots: GridLayout) {
        self.contents = contents;
        self.tiles.replace(keys, slots);
        self.picker = Picker::default();
        self.press = None;
        self.flash = None;
    }

    fn advance(&mut self, ui: &Ui<'_>, flashed: Option<T>) {
        let animator = ui.ctx().animator();
        let delta = ui.input().delta_seconds;
        let step = delta.min(MAX_ENTRANCE_STEP);

        self.tiles.advance(animator, step);
        self.entrance = animator.step_toward(self.entrance, 1.0, STANDARD_SECONDS, step);

        if let Some(key) = flashed {
            self.flash = Some((key, 1.0));
        }

        if let Some((_, amount)) = &mut self.flash {
            *amount = animator.step_toward(*amount, 0.0, FLASH_SECONDS, delta);
        }

        self.flash = self.flash.filter(|(_, amount)| *amount > 0.0);
    }

    /// The areas of all tiles on screen, in the application's order.
    fn place_tiles(&self, ui: &Ui<'_>, origin: Vec2) -> Vec<PlacedTile<T>> {
        let size = Vec2::new(self.tiles.slots.item_width, self.tiles.slots.item_height);

        self.tiles
            .order
            .iter()
            .enumerate()
            .map(|(place, &key)| {
                let corner = origin + self.tiles.position(place);
                let rect = Rect::new(
                    ui.ctx().snap(corner.x),
                    ui.ctx().snap(corner.y),
                    size.x,
                    size.y,
                );

                let is_raised = self.tiles.is_raised(key);

                PlacedTile {
                    key,
                    above: place.checked_sub(1).map(|above| self.tiles.order[above]),
                    index: self.index_of(key, place),
                    rect,
                    is_raised,
                    opacity: if is_raised {
                        1.0
                    } else {
                        entrance_of(place, self.entrance) * self.tiles.arrival(key)
                    },
                }
            })
            .collect()
    }

    /// The place of `key` among the keys the application gave. A drag shows them in another order.
    fn index_of(&self, key: T, place: usize) -> usize {
        self.tiles
            .drag
            .as_ref()
            .and_then(|drag| drag.start_index(key))
            .unwrap_or(place)
    }

    /// The scroll speed while something is held near one end of the list.
    fn auto_scroll_speed(&self, ui: &Ui<'_>, viewport: Rect) -> f32 {
        let is_held = self.tiles.drag.is_some() || self.picker.shown_box().is_some();
        let Some(pointer) = ui.input().pointer.position.filter(|_| is_held) else {
            return 0.0;
        };

        let above = (viewport.y + AUTO_SCROLL_ZONE - pointer.y) / AUTO_SCROLL_ZONE;
        let below = (pointer.y - viewport.bottom() + AUTO_SCROLL_ZONE) / AUTO_SCROLL_ZONE;

        (below.clamp(0.0, 1.0) - above.clamp(0.0, 1.0)) * AUTO_SCROLL_SPEED
    }
}

/// Moves dragged tiles with the pointer. Returns the new order once they were put down elsewhere.
fn follow_drag<T: Copy + Eq + Hash>(
    ui: &mut Ui<'_>,
    state: &mut ListState<T>,
    shape: Shape,
    origin: Vec2,
) -> Option<Vec<T>> {
    state.tiles.drag.as_ref()?;
    let pointer = ui.input().pointer;

    if let Some(position) = pointer.position {
        state.tiles.drag_to(list_point(shape, position, origin));
    }

    if !pointer.is_down {
        return state.tiles.drop_tiles();
    }

    ui.ctx_mut().set_cursor(CursorKind::Move);
    ui.ctx().request_repaint();
    None
}

/// The position of `point` in the list. Rows only move up and down, so for them only the height
/// counts.
fn list_point(shape: Shape, point: Vec2, origin: Vec2) -> Vec2 {
    let point = point - origin;

    if shape.is_rows() {
        Vec2::new(0.0, point.y)
    } else {
        point
    }
}

/// The opacity of the tile at `place` during the list's entrance.
fn entrance_of(place: usize, progress: f32) -> f32 {
    const SPAN: f32 = 1.0 - STAGGER * STAGGERED_TILES as f32;

    let delay = place.min(STAGGERED_TILES) as f32 * STAGGER;

    ease_out_cubic((progress - delay) / SPAN)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;
    use crate::input::{InputEvent, Modifiers};
    use crate::ui::{Context, RawInput};

    const ROW: f32 = 50.0;

    const CTRL: Modifiers = Modifiers {
        shift: false,
        shortcut: true,
        word_step: true,
        control: true,
        alt: false,
    };

    /// A list of four rows in a window of its own, driven by made up input.
    struct Window {
        ctx: Context,
        now: Instant,
        contents: &'static str,
        keys: Vec<u8>,
        selection: HashSet<u8>,

        /// The rows that were visible in the last frame.
        shown: Vec<u8>,
    }

    impl Window {
        fn new() -> Self {
            let mut window = Self {
                ctx: Context::new(),
                now: Instant::now(),
                contents: "all",
                keys: vec![1, 2, 3, 4],
                selection: HashSet::new(),
                shown: vec![],
            };

            window.frame(vec![]);
            window
        }

        fn frame(&mut self, events: Vec<InputEvent>) -> TileListResponse<u8> {
            self.now += Duration::from_millis(16);
            let raw = RawInput {
                events,
                time: self.now,
                ..RawInput::default()
            };

            self.shown.clear();
            let mut response = None;
            self.ctx.run(raw, |ui| {
                let list = TileList::rows(ROW)
                    .contents(self.contents)
                    .reorderable(true)
                    .selection(&mut self.selection)
                    .show(ui, &self.keys, |_, tile| self.shown.push(tile.key));

                response = Some(list);
            });

            let response = response.expect("the list was shown");
            if let Some(order) = &response.reordered {
                self.keys.clone_from(order);
            }

            response
        }

        fn press(&mut self, position: Vec2, modifiers: Modifiers) {
            self.frame(vec![InputEvent::PointerMove { position }]);
            self.frame(vec![InputEvent::PointerDown {
                position,
                modifiers,
            }]);
        }

        fn drag_to(&mut self, position: Vec2) {
            self.frame(vec![InputEvent::PointerMove { position }]);
            self.frame(vec![]);
        }

        fn release(&mut self, position: Vec2) -> TileListResponse<u8> {
            self.frame(vec![InputEvent::PointerUp { position }])
        }

        fn click(&mut self, position: Vec2, modifiers: Modifiers) {
            self.press(position, modifiers);
            self.release(position);
        }

        fn picked(&self) -> Vec<u8> {
            let mut keys: Vec<u8> = self.selection.iter().copied().collect();
            keys.sort_unstable();
            keys
        }
    }

    fn row(index: usize) -> Vec2 {
        Vec2::new(100.0, (index as f32 + 0.5) * ROW)
    }

    #[test]
    fn dragging_a_row_reorders_the_list() {
        let mut window = Window::new();

        window.press(row(0), Modifiers::default());
        window.drag_to(row(2));
        let dropped = window.release(row(2));

        assert_eq!(dropped.reordered, Some(vec![2, 3, 1, 4]));
        assert!(!dropped.is_dragging);
    }

    #[test]
    fn letting_go_of_a_dragged_row_is_not_a_click() {
        let mut window = Window::new();

        window.press(row(1), Modifiers::default());
        assert_eq!(window.release(row(1)).clicked, Some(2));

        window.press(row(1), Modifiers::default());
        window.drag_to(row(1) + Vec2::new(0.0, DRAG_THRESHOLD * 2.0));
        assert_eq!(window.release(row(1)).clicked, None);
    }

    #[test]
    fn the_wheel_scrolls_a_list_that_is_too_long() {
        const FRAMES_TO_SETTLE: usize = 60;

        let mut window = Window::new();
        window.keys = (1..=40).collect();
        for _ in 0..FRAMES_TO_SETTLE {
            window.frame(vec![]);
        }

        assert!(window.shown.contains(&1));

        window.frame(vec![InputEvent::PointerMove { position: row(1) }]);
        window.frame(vec![InputEvent::Scroll {
            position: row(1),
            delta: -3.0,
        }]);

        for _ in 0..FRAMES_TO_SETTLE {
            window.frame(vec![]);
        }

        assert!(!window.shown.contains(&1));
        assert!(window.shown.contains(&10));
    }

    #[test]
    fn a_list_that_shows_something_else_starts_at_the_top_again() {
        const FRAMES_TO_SETTLE: usize = 60;

        let mut window = Window::new();
        window.keys = (1..=40).collect();
        window.frame(vec![InputEvent::PointerMove { position: row(1) }]);
        window.frame(vec![InputEvent::Scroll {
            position: row(1),
            delta: -3.0,
        }]);

        for _ in 0..FRAMES_TO_SETTLE {
            window.frame(vec![]);
        }

        assert!(!window.shown.contains(&1));

        window.contents = "favourites";
        for _ in 0..FRAMES_TO_SETTLE {
            window.frame(vec![]);
        }

        assert!(window.shown.contains(&1));
    }

    #[test]
    fn picked_rows_are_dragged_together() {
        let mut window = Window::new();
        window.click(row(0), CTRL);
        window.click(row(1), CTRL);
        assert_eq!(window.picked(), [1, 2]);

        window.press(row(1), Modifiers::default());
        window.drag_to(row(3));
        window.release(row(3));

        assert_eq!(window.keys, [3, 4, 1, 2]);
        assert_eq!(window.picked(), [1, 2]);
    }

    #[test]
    fn escape_puts_a_dragged_row_back() {
        let mut window = Window::new();
        window.press(row(0), Modifiers::default());
        window.drag_to(row(2));

        window.frame(vec![InputEvent::KeyDown {
            key: Key::Escape,
            modifiers: Modifiers::default(),
        }]);

        let dropped = window.release(row(2));

        assert_eq!(dropped.reordered, None);
        assert_eq!(window.keys, [1, 2, 3, 4]);
    }

    #[test]
    fn a_box_from_below_the_rows_picks_what_it_reaches() {
        let mut window = Window::new();

        window.press(row(6), Modifiers::default());
        window.drag_to(row(2));
        window.release(row(2));
        assert_eq!(window.picked(), [3, 4]);

        window.click(row(6), Modifiers::default());
        assert_eq!(window.picked(), []);
    }

    #[test]
    fn a_plain_click_and_a_removed_key_leave_nothing_picked() {
        let mut window = Window::new();
        window.click(row(1), CTRL);
        window.keys.retain(|&key| key != 2);
        window.frame(vec![]);
        assert_eq!(window.picked(), []);

        window.click(row(0), CTRL);
        window.click(row(2), Modifiers::default());
        assert_eq!(window.picked(), []);
    }

    #[test]
    fn tiles_come_in_one_after_the_other() {
        assert_eq!(entrance_of(0, 0.0), 0.0);
        assert!(entrance_of(0, 0.3) > entrance_of(3, 0.3));

        assert_eq!(entrance_of(0, 1.0), 1.0);
        assert_eq!(entrance_of(40, 1.0), 1.0);
    }
}
