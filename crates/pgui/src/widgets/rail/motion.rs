//! The movement of a rail's tiles while people put them in another order.

use std::collections::HashMap;
use std::hash::Hash;
use std::time::{Duration, Instant};

use super::Size;
use crate::animation::{SETTLED_PIXELS, STANDARD_RATE};
use crate::input::{CursorKind, Key};
use crate::ui::{Context, Ui};
use crate::{Rect, Vec2};

/// Holding a tile this long lifts it, or this long when it is also pulled away.
const LONG_PRESS: Duration = Duration::from_millis(500);
const PULLED_PRESS: Duration = Duration::from_millis(180);

/// A held tile starts to rise after this long, so ordinary clicks do not move it.
const RISE_DELAY: Duration = Duration::from_millis(80);
const PULL_DISTANCE: f32 = 6.0;
const RISE_WHILE_PRESSED: f32 = 0.8;

/// The stiffness of the spring that pulls a tile to its place. Without any bounce, so that it only
/// ever moves one way.
const STIFFNESS: f32 = 950.0;
const DAMPING: f32 = 1.0;

const AUTO_SCROLL_ZONE: f32 = 48.0;
const AUTO_SCROLL_SPEED: f32 = 720.0;

/// The state of a rail between frames.
#[derive(Debug)]
pub(super) struct RailState<T> {
    /// The order on screen. It runs ahead of the application's while a tile is dragged.
    pub order: Vec<T>,
    motion: HashMap<T, Motion>,
    press: Option<HeldTile<T>>,
    pub drag: Option<Drag<T>>,

    /// The tile drawn above the others: held, dragged or still settling.
    pub raised: Option<T>,

    /// Set once the raised tile was picked up, so letting go does not count as a click.
    pub was_dragged: bool,

    /// The height of the raised tile above the others, from 0 to 1.
    pub lift: f32,

    pub selected: Option<T>,
    pub scroll: f32,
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

/// The offset of a tile from its slot.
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
pub(super) struct Drag<T> {
    value: T,

    /// The position in the tile at which the pointer holds it.
    grab: Vec2,
    pointer: Vec2,
    start_order: Vec<T>,
}

impl<T: Copy + Eq + Hash> RailState<T> {
    pub(super) fn slot_of(&self, value: T) -> usize {
        self.order
            .iter()
            .position(|&other| other == value)
            .unwrap_or(0)
    }

    pub(super) fn tile(&self, slots: Slots, value: T) -> Rect {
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

    /// Starts to lift a tile that was pressed at `point`.
    pub(super) fn hold(&mut self, value: T, point: Vec2, now: Instant) {
        self.press = Some(HeldTile {
            value,
            since: now,
            point,
        });

        self.raised = Some(value);
        self.was_dragged = false;
    }

    /// Lifts a tile that was held for long enough, or sooner when it is pulled away.
    pub(super) fn follow_press(&mut self, ui: &Ui<'_>, slots: Slots) {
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
    pub(super) fn follow_drag(&mut self, ui: &mut Ui<'_>, slots: Slots) -> Option<Vec<T>> {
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

    pub(super) fn settle(&mut self, ctx: &Context, delta: f32) {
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

    /// The scroll speed while a tile is held near one end of the rail, in pixels per second.
    pub(super) fn auto_scroll_speed(&self, viewport: Rect) -> f32 {
        let Some(drag) = &self.drag else {
            return 0.0;
        };

        let above = (viewport.y + AUTO_SCROLL_ZONE - drag.pointer.y) / AUTO_SCROLL_ZONE;
        let below = (drag.pointer.y - viewport.bottom() + AUTO_SCROLL_ZONE) / AUTO_SCROLL_ZONE;

        (below.clamp(0.0, 1.0) - above.clamp(0.0, 1.0)) * AUTO_SCROLL_SPEED
    }
}

/// The positions of a rail's slots on screen.
#[derive(Debug, Clone, Copy)]
pub(super) struct Slots {
    pub column: Rect,
    pub size: Size,
}

impl Slots {
    pub(super) fn rect(self, slot: f32) -> Rect {
        let tile = self.size.tile;

        Rect::new(
            self.column.center().x - tile * 0.5,
            self.column.y + self.size.padding + slot * self.size.pitch(),
            tile,
            tile,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::super::REGULAR;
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
