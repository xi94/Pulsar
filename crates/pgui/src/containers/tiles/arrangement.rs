//! The placement of the tiles: their slots, their remaining motion, and the drag that moves them.

use std::collections::HashMap;
use std::hash::Hash;

use crate::Vec2;
use crate::animation::{Animator, Glide, STANDARD_RATE, STANDARD_SECONDS};
use crate::containers::GridLayout;

/// The tiles in order, and how each one gets to its slot.
///
/// The order on screen runs ahead of the application's while tiles are dragged. Every change goes
/// through [`Arrangement::rearrange`], which keeps the tiles where they are and lets them slide.
#[derive(Debug)]
pub(super) struct Arrangement<T> {
    pub order: Vec<T>,
    pub slots: GridLayout,
    pub drag: Option<Drag<T>>,

    /// The lift of the dragged tiles, from 0 to 1.
    pub lift: f32,

    /// The tiles drawn above the others: dragged, or still on their way back down.
    pub raised: Vec<T>,

    glides: HashMap<T, Glide>,

    /// The remaining entrance of new tiles, from 1 to 0.
    arriving: HashMap<T, f32>,
}

/// Tiles held by the pointer. Several travel as one block.
#[derive(Debug, Clone)]
pub(super) struct Drag<T> {
    /// The held tiles, in order.
    pub keys: Vec<T>,

    /// Which of them is under the pointer.
    rank: usize,

    /// The position of the pointer in that tile.
    grab: Vec2,

    /// The position of that tile.
    position: Vec2,

    start_order: Vec<T>,
}

impl<T: Copy + PartialEq> Drag<T> {
    /// The index of `key` before the drag.
    pub(super) fn start_index(&self, key: T) -> Option<usize> {
        self.start_order.iter().position(|other| *other == key)
    }
}

impl<T: Copy + Eq + Hash> Arrangement<T> {
    pub(super) fn new(order: Vec<T>, slots: GridLayout) -> Self {
        Self {
            order,
            slots,
            drag: None,
            lift: 0.0,
            raised: Vec::new(),
            glides: HashMap::new(),
            arriving: HashMap::new(),
        }
    }

    /// Takes over the application's tiles and the slots there are for them.
    pub(super) fn follow(&mut self, keys: &[T], slots: GridLayout) {
        let is_same = if let Some(drag) = &self.drag {
            drag.start_order == keys
        } else {
            self.order == keys
        };

        // Tiles of another width have moved along with the window, so they do not slide.
        if is_same && self.slots.columns == slots.columns {
            self.slots = slots;
            return;
        }

        if !is_same {
            self.cancel_drag();
        }

        let known: Vec<T> = self.order.clone();
        self.rearrange(|tiles| {
            if !is_same {
                tiles.order = keys.to_vec();
            }

            tiles.slots = slots;
        });

        for key in keys.iter().filter(|key| !known.contains(key)) {
            self.arriving.insert(*key, 1.0);
        }

        self.glides.retain(|key, _| keys.contains(key));
        self.arriving.retain(|key, _| keys.contains(key));
        self.raised.retain(|key| keys.contains(key));
    }

    /// Shows other tiles instead, without any of them moving. Those that are in the same slot as
    /// before keep still, and the others fade in where they belong.
    pub(super) fn replace(&mut self, keys: &[T], slots: GridLayout) {
        self.cancel_drag();
        self.raised.clear();
        self.glides.clear();

        let before: HashMap<T, Vec2> = (0..self.order.len())
            .map(|index| (self.order[index], self.home(index)))
            .collect();

        self.order = keys.to_vec();
        self.slots = slots;
        self.arriving.retain(|key, _| keys.contains(key));

        for (index, key) in keys.iter().enumerate() {
            if before.get(key) != Some(&self.home(index)) {
                self.arriving.insert(*key, 1.0);
            }
        }
    }

    /// The current position of the tile at `index`.
    pub(super) fn position(&self, index: usize) -> Vec2 {
        let key = self.order[index];
        let glide = self.glides.get(&key).map_or(Vec2::ZERO, Glide::offset);

        self.home(index) + glide
    }

    /// The resting position of the tile at `index`: its slot, or its place in the block being
    /// dragged.
    fn home(&self, index: usize) -> Vec2 {
        let held = self.drag.as_ref().and_then(|drag| {
            let rank = drag.keys.iter().position(|&key| key == self.order[index])?;
            let rows_away = rank as f32 - drag.rank as f32;
            let pitch = self.slots.item_height + self.slots.gap;

            Some(drag.position + Vec2::new(0.0, rows_away * pitch))
        });

        held.unwrap_or_else(|| self.slots.item_rect(index).origin())
    }

    /// Changes where tiles belong and leaves them where they are. They slide home from there.
    fn rearrange(&mut self, change: impl FnOnce(&mut Self)) {
        let before: HashMap<T, (Vec2, Vec2)> = (0..self.order.len())
            .map(|index| (self.order[index], (self.home(index), self.position(index))))
            .collect();

        change(self);

        for index in 0..self.order.len() {
            let key = self.order[index];
            let home = self.home(index);

            if let Some(&(old_home, position)) = before.get(&key)
                && old_home != home
            {
                self.glides.insert(key, Glide::from(position - home));
            }
        }
    }

    pub(super) fn is_raised(&self, key: T) -> bool {
        self.raised.contains(&key)
    }

    /// The opacity of a tile that joined the list.
    pub(super) fn arrival(&self, key: T) -> f32 {
        1.0 - self.arriving.get(&key).copied().unwrap_or(0.0)
    }

    /// Picks up `keys`, held at `point` by the tile `held`.
    pub(super) fn pick_up(&mut self, held: T, keys: Vec<T>, point: Vec2) {
        let (Some(rank), Some(index)) = (
            keys.iter().position(|&key| key == held),
            self.order.iter().position(|&key| key == held),
        ) else {
            return;
        };

        let position = self.position(index);
        self.raised.clone_from(&keys);

        self.rearrange(|tiles| {
            tiles.drag = Some(Drag {
                keys,
                rank,
                grab: point - position,
                position,
                start_order: tiles.order.clone(),
            });
        });

        self.make_room();
    }

    /// Moves the dragged tiles with the pointer and opens a gap for them.
    pub(super) fn drag_to(&mut self, point: Vec2) {
        if let Some(drag) = &mut self.drag {
            drag.position = point - drag.grab;
            self.make_room();
        }
    }

    /// Puts the dragged tiles into the slots nearest to them.
    fn make_room(&mut self) {
        let Some(drag) = &self.drag else {
            return;
        };

        let is_held = |key: &T| drag.keys.contains(key);
        let mut order: Vec<T> = self
            .order
            .iter()
            .copied()
            .filter(|key| !is_held(key))
            .collect();

        let slot = self.slots.nearest_item(drag.position);
        let insert = slot.saturating_sub(drag.rank).min(order.len());
        order.splice(insert..insert, drag.keys.iter().copied());

        if order != self.order {
            self.rearrange(|tiles| tiles.order = order);
        }
    }

    /// Lets go of the dragged tiles. Returns the new order if it is another one.
    pub(super) fn drop_tiles(&mut self) -> Option<Vec<T>> {
        let start_order = self.drag.as_ref()?.start_order.clone();
        self.rearrange(|tiles| tiles.drag = None);

        (self.order != start_order).then(|| self.order.clone())
    }

    /// Lets go of the dragged tiles and puts them back.
    pub(super) fn cancel_drag(&mut self) {
        self.rearrange(|tiles| {
            if let Some(drag) = tiles.drag.take() {
                tiles.order = drag.start_order;
            }
        });
    }

    pub(super) fn advance(&mut self, animator: &Animator, delta: f32) {
        self.glides.retain(|_, glide| {
            glide.advance(animator, delta);
            !glide.is_resting()
        });

        self.arriving.retain(|_, left| {
            *left = animator.step_toward(*left, 0.0, STANDARD_SECONDS, delta);
            *left > 0.0
        });

        let target = if self.drag.is_some() { 1.0 } else { 0.0 };
        self.lift = animator.ease_toward(self.lift, target, STANDARD_RATE, delta);

        let has_landed = self.raised.iter().all(|key| !self.glides.contains_key(key));
        if self.drag.is_none() && self.lift == 0.0 && has_landed {
            self.raised.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROWS: GridLayout = GridLayout {
        columns: 1,
        item_width: 100.0,
        item_height: 10.0,
        gap: 0.0,
        row_gap: 0.0,
    };

    fn rows() -> Arrangement<u8> {
        Arrangement::new(vec![1, 2, 3, 4], ROWS)
    }

    fn tops(tiles: &Arrangement<u8>) -> Vec<(u8, f32)> {
        let mut tops: Vec<(u8, f32)> = (0..tiles.order.len())
            .map(|index| (tiles.order[index], tiles.position(index).y))
            .collect();

        tops.sort_by_key(|&(key, _)| key);
        tops
    }

    #[test]
    fn a_new_order_leaves_the_tiles_where_they_are_at_first() {
        let mut tiles = rows();
        let before = tops(&tiles);

        tiles.follow(&[4, 3, 2, 1], ROWS);
        assert_eq!(tops(&tiles), before);

        for _ in 0..60 {
            tiles.advance(&Animator::default(), 1.0 / 60.0);
        }

        assert_eq!(tops(&tiles), [(1, 30.0), (2, 20.0), (3, 10.0), (4, 0.0)]);
    }

    #[test]
    fn a_dragged_tile_changes_places() {
        let mut tiles = rows();
        tiles.pick_up(1, vec![1], Vec2::new(5.0, 5.0));

        tiles.drag_to(Vec2::new(5.0, 26.0));
        assert_eq!(tiles.order, [2, 3, 1, 4]);
        assert_eq!(tiles.position(2).y, 21.0);

        assert_eq!(tiles.drop_tiles(), Some(vec![2, 3, 1, 4]));
        assert_eq!(
            tiles.position(2).y,
            21.0,
            "it slides home from where it was"
        );
    }

    #[test]
    fn several_tiles_travel_as_one_block() {
        let mut tiles = rows();
        tiles.pick_up(4, vec![1, 4], Vec2::new(5.0, 35.0));
        assert_eq!(tiles.order, [2, 3, 1, 4]);

        tiles.drag_to(Vec2::new(5.0, 15.0));
        assert_eq!(tiles.order, [1, 4, 2, 3]);
    }

    #[test]
    fn letting_go_in_the_same_place_or_cancelling_changes_nothing() {
        let mut tiles = rows();

        tiles.pick_up(2, vec![2], Vec2::new(5.0, 15.0));
        assert_eq!(tiles.drop_tiles(), None);

        tiles.pick_up(2, vec![2], Vec2::new(5.0, 15.0));
        tiles.drag_to(Vec2::new(5.0, 39.0));
        tiles.cancel_drag();
        assert_eq!(tiles.order, [1, 2, 3, 4]);
    }

    #[test]
    fn tiles_that_stay_keep_still_when_the_list_shows_something_else() {
        let mut tiles = rows();
        tiles.replace(&[1, 7, 2], ROWS);

        assert_eq!(tops(&tiles), [(1, 0.0), (2, 20.0), (7, 10.0)]);
        assert_eq!(tiles.arrival(1), 1.0, "it was there already");
        assert_eq!(tiles.arrival(7), 0.0);
        assert_eq!(tiles.arrival(2), 0.0, "it fades in at its new place");
    }

    #[test]
    fn a_tile_that_joins_fades_in() {
        let mut tiles = rows();
        tiles.follow(&[1, 2, 3, 4, 5], ROWS);

        assert_eq!(tiles.arrival(1), 1.0);
        assert_eq!(tiles.arrival(5), 0.0);
    }
}
