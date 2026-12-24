//! Picking tiles: with the modifier keys, or with a box drawn around them.

use std::collections::HashSet;
use std::hash::Hash;

use crate::{Rect, Vec2};

/// The distance the pointer moves before a press on the background becomes a box.
const BOX_THRESHOLD: f32 = 4.0;

/// The state of making a selection. The selection itself belongs to the application.
#[derive(Debug)]
pub(super) struct Picker<T> {
    /// The tile that Shift extends from.
    anchor: Option<T>,

    pub drawn: Option<PickBox<T>>,
}

/// A box being drawn, in the coordinates of the list, so it stays on its tiles while they scroll.
#[derive(Debug)]
pub(super) struct PickBox<T> {
    start: Vec2,
    end: Vec2,

    /// Set once the pointer moved far enough to mean it.
    is_shown: bool,

    /// The selection before the box was drawn. The box adds to it.
    base: HashSet<T>,
    keeps_base: bool,
}

impl<T> Default for Picker<T> {
    fn default() -> Self {
        Self {
            anchor: None,
            drawn: None,
        }
    }
}

impl<T: Copy + Eq + Hash> Picker<T> {
    pub(super) fn toggle(&mut self, selection: &mut HashSet<T>, key: T) {
        if !selection.remove(&key) {
            selection.insert(key);
        }

        self.anchor = Some(key);
    }

    /// Picks everything between the anchor and `key`.
    pub(super) fn extend(&mut self, selection: &mut HashSet<T>, order: &[T], key: T) {
        let place_of = |key| order.iter().position(|&other| other == key);

        let anchor = self.anchor.filter(|&anchor| place_of(anchor).is_some());
        let anchor = *self.anchor.insert(anchor.unwrap_or(key));
        let (Some(from), Some(to)) = (place_of(anchor), place_of(key)) else {
            return;
        };

        selection.clear();
        selection.extend(&order[from.min(to)..=from.max(to)]);
    }

    pub(super) fn start_box(&mut self, selection: &HashSet<T>, point: Vec2, keeps_base: bool) {
        let base = if keeps_base {
            selection.clone()
        } else {
            HashSet::new()
        };

        self.drawn = Some(PickBox {
            start: point,
            end: point,
            is_shown: false,
            base,
            keeps_base,
        });
    }

    /// Picks the tiles the box covers. `tiles` gives each tile and where it is in the list.
    pub(super) fn draw_box(
        &mut self,
        selection: &mut HashSet<T>,
        point: Vec2,
        tiles: impl Iterator<Item = (T, Rect)>,
    ) {
        let Some(drawn) = &mut self.drawn else {
            return;
        };

        drawn.end = point;
        drawn.is_shown |= point.distance(drawn.start) > BOX_THRESHOLD;
        if !drawn.is_shown {
            return;
        }

        let area = drawn.area();
        selection.clone_from(&drawn.base);
        selection.extend(
            tiles
                .filter(|(_, tile)| tile.overlaps_vertically(area))
                .map(|(key, _)| key),
        );
    }

    /// Finishes the box. A click that drew none clears the selection.
    pub(super) fn end_box(&mut self, selection: &mut HashSet<T>) {
        if let Some(drawn) = self.drawn.take()
            && !drawn.is_shown
            && !drawn.keeps_base
        {
            selection.clear();
        }
    }

    pub(super) fn cancel_box(&mut self, selection: &mut HashSet<T>) {
        if let Some(drawn) = self.drawn.take() {
            *selection = drawn.base;
        }
    }

    /// The box on screen, if there is one.
    pub(super) fn shown_box(&self) -> Option<Rect> {
        self.drawn
            .as_ref()
            .filter(|drawn| drawn.is_shown)
            .map(PickBox::area)
    }
}

impl<T> PickBox<T> {
    fn area(&self) -> Rect {
        let top_left = Vec2::new(self.start.x.min(self.end.x), self.start.y.min(self.end.y));
        let bottom_right = Vec2::new(self.start.x.max(self.end.x), self.start.y.max(self.end.y));

        Rect::from_corners(top_left, bottom_right)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORDER: [u8; 5] = [1, 2, 3, 4, 5];

    fn rows() -> impl Iterator<Item = (u8, Rect)> {
        ORDER
            .into_iter()
            .map(|key| (key, Rect::new(0.0, f32::from(key - 1) * 10.0, 100.0, 10.0)))
    }

    fn sorted(selection: &HashSet<u8>) -> Vec<u8> {
        let mut keys: Vec<u8> = selection.iter().copied().collect();
        keys.sort_unstable();
        keys
    }

    #[test]
    fn shift_extends_from_the_last_toggled_tile() {
        let mut picker = Picker::default();
        let mut selection = HashSet::new();

        picker.toggle(&mut selection, 4);
        picker.extend(&mut selection, &ORDER, 2);
        assert_eq!(sorted(&selection), [2, 3, 4]);

        picker.extend(&mut selection, &ORDER, 5);
        assert_eq!(sorted(&selection), [4, 5]);
    }

    #[test]
    fn a_box_picks_what_it_covers() {
        let mut picker = Picker::default();
        let mut selection = HashSet::from([5]);

        picker.start_box(&selection, Vec2::new(5.0, 12.0), true);
        picker.draw_box(&mut selection, Vec2::new(8.0, 28.0), rows());
        assert_eq!(sorted(&selection), [2, 3, 5]);

        picker.cancel_box(&mut selection);
        assert_eq!(sorted(&selection), [5]);
    }

    #[test]
    fn a_click_on_the_background_clears_the_selection() {
        let mut picker = Picker::default();
        let mut selection = HashSet::from([1, 2]);

        picker.start_box(&selection, Vec2::new(5.0, 12.0), false);
        picker.draw_box(&mut selection, Vec2::new(6.0, 12.0), rows());
        assert_eq!(selection.len(), 2);

        picker.end_box(&mut selection);
        assert!(selection.is_empty());
    }
}
