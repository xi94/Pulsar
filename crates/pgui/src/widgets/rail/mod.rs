//! The narrow strip of pictures beside a page, for switching between a few big things.

mod button;
mod motion;

use std::hash::Hash;

use motion::{RailState, Slots};

pub use button::{RailButton, RailStatus};

use crate::containers::ScrollArea;
use crate::geometry::lerp;
use crate::graphics::{Texture, UvRect};
use crate::overlays::tooltip_beside;
use crate::style::{GlassSurface, TextStyle};
use crate::ui::visuals::{LIFT, LIFT_STRONG};
use crate::ui::{Align2, Highlight, Id, Layer, Painter, Sense, Ui};
use crate::{Color, CornerRadii, Rect, Vec2};

/// The space between two tiles.
const GAP: f32 = 4.0;

/// The bar beside the chosen tile.
const MARKER: Vec2 = Vec2::new(3.0, 18.0);

/// The strength of the backing that keeps pale pictures visible on a light window.
const BACKING: f32 = 0.7;

/// The dimensions of a rail and its buttons.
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

/// The opacity of tiles that are not chosen. A light window needs more, since pale pictures fade
/// into it.
const IDLE_ON_DARK: f32 = 0.8;
const IDLE_ON_LIGHT: f32 = 1.0;

/// The growth of a tile that is picked up, and the opacity of what marks its place.
const LIFT_GROWTH: f32 = 0.06;
const PLACEHOLDER_ALPHA: u8 = 34;

/// One entry of a [`Rail`].
#[derive(Debug, Clone, Copy)]
pub struct RailItem<'a, T> {
    /// The value the entry stands for.
    pub value: T,

    /// The name, shown beside the entry while the pointer is on it.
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
///     let rail = Rail::new(items, *selected).show(ui);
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

/// The user's interaction with a [`Rail`] this frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RailResponse<T> {
    /// The entry that was clicked. Letting go of one after dragging it is not a click.
    pub clicked: Option<T>,

    /// The entry under the pointer.
    pub hovered: Option<T>,

    /// Every value in its new order, once a dragged tile was put down somewhere else.
    pub reordered: Option<Vec<T>>,
}

impl<'a, T: Copy + Eq + Hash + 'static> Rail<'a, T> {
    /// The space the rail leaves above its first tile.
    pub const PADDING: f32 = REGULAR.padding;

    /// A rail of `items` with the marker at `selected`.
    #[track_caller]
    pub fn new(items: impl IntoIterator<Item = RailItem<'a, T>>, selected: T) -> Self {
        Self {
            id_salt: Id::of_caller(),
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

    /// The height of the rail when it does not have to scroll.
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
        let id = ui.widget_id("rail", self.id_salt);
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
                state.hold(item.value, point, ui.input().time);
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

        painter.lifted_shadow(tile, self.size.radius, lift);
        painter.faded(lift, |painter| {
            let radii = painter.radii(self.size.radius);
            painter.glass(tile, radii, GlassSurface::Held);
        });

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
