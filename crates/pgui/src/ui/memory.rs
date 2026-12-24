//! State the framework keeps for widgets between frames.
//!
//! Widgets are values that live for one call, so anything that must outlive the frame (a hover
//! fade, a caret, a scroll offset, whether a popup is open) is stored here under the widget's
//! [`Id`] and its own type. A widget can keep several kinds of state that way without one replacing
//! another. Entries that go unused for a while are dropped, so memory follows what is on screen.

use std::any::{Any, TypeId};
use std::cell::Cell;
use std::collections::HashMap;
use std::hash::BuildHasherDefault;
use std::time::{Duration, Instant};

use crate::ui::Id;
use crate::ui::id::IdHasher;

/// The number of frames an entry survives without being used.
const KEEP_FRAMES: u64 = 120;

/// The time an entry survives without being used, if that is longer than [`KEEP_FRAMES`]. Idle
/// windows draw few frames, so frames alone would keep state far too long or drop it while it is
/// still needed.
const KEEP_TIME: Duration = Duration::from_secs(10);

/// When an entry was last used.
#[derive(Clone, Copy)]
struct Usage {
    frame: u64,
    at: Instant,
}

struct Entry {
    value: Box<dyn Any>,

    /// Reading counts as well, and that only has a shared reference.
    last_used: Cell<Usage>,
}

/// The key of one kind of state of one widget.
type Slot = (Id, TypeId);

/// Type-erased widget state. Each type has a place of its own under the same [`Id`].
#[derive(Default)]
pub struct Memory {
    entries: HashMap<Slot, Entry, BuildHasherDefault<IdHasher>>,
    frame: u64,
    now: Option<Instant>,
}

impl std::fmt::Debug for Memory {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Memory")
            .field("entries", &self.entries.len())
            .field("frame", &self.frame)
            .finish_non_exhaustive()
    }
}

impl Memory {
    /// The state of type `T` stored for `id`, inserting `T::default()` first if there is none.
    pub fn data_mut<T: Default + 'static>(&mut self, id: Id) -> &mut T {
        let usage = self.usage_now();
        let entry = self.entries.entry(slot::<T>(id)).or_insert_with(|| Entry {
            value: Box::new(T::default()),
            last_used: Cell::new(usage),
        });

        entry.last_used.set(usage);
        entry
            .value
            .downcast_mut::<T>()
            .unwrap_or_else(|| unreachable!("a slot only holds its own type"))
    }

    /// A copy of the state stored for `id`, if any of type `T`. An entry that is read in every
    /// frame stays, also when it never changes.
    pub fn get<T: Clone + 'static>(&self, id: Id) -> Option<T> {
        let entry = self.entries.get(&slot::<T>(id))?;
        entry.last_used.set(self.usage_now());
        entry.value.downcast_ref::<T>().cloned()
    }

    /// Removes the state of type `T` stored for `id` and returns it, if any. Put it back with
    /// [`Memory::insert`]. Taking state out lets a widget edit it while it also borrows the
    /// context.
    pub fn take<T: 'static>(&mut self, id: Id) -> Option<T> {
        let entry = self.entries.remove(&slot::<T>(id))?;
        entry.value.downcast::<T>().ok().map(|value| *value)
    }

    /// Stores `value` for `id`, replacing the last value of the same type.
    pub fn insert<T: 'static>(&mut self, id: Id, value: T) {
        let usage = self.usage_now();

        // Most state is written again on every frame, which needs no new allocation.
        if let Some(entry) = self.entries.get_mut(&slot::<T>(id))
            && let Some(kept) = entry.value.downcast_mut::<T>()
        {
            *kept = value;
            entry.last_used.set(usage);
            return;
        }

        let entry = Entry {
            value: Box::new(value),
            last_used: Cell::new(usage),
        };

        self.entries.insert(slot::<T>(id), entry);
    }

    /// Forgets the state of type `T` stored for `id`.
    pub fn remove<T: 'static>(&mut self, id: Id) {
        self.entries.remove(&slot::<T>(id));
    }

    /// The number of stored entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether nothing is stored.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Starts a frame: entries used from now on count as used in this frame.
    pub(crate) fn begin_frame(&mut self, now: Instant) {
        self.frame += 1;
        self.now = Some(now);
    }

    /// Drops entries that have not been used recently.
    pub(crate) fn collect_garbage(&mut self) {
        let now = self.usage_now();
        self.entries.retain(|_, entry| {
            let last_used = entry.last_used.get();

            now.frame.saturating_sub(last_used.frame) <= KEEP_FRAMES
                || now.at.duration_since(last_used.at) <= KEEP_TIME
        });
    }

    pub(crate) fn frame(&self) -> u64 {
        self.frame
    }

    fn usage_now(&self) -> Usage {
        Usage {
            frame: self.frame,
            at: self.now.unwrap_or_else(Instant::now),
        }
    }
}

fn slot<T: 'static>(id: Id) -> Slot {
    (id, TypeId::of::<T>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_is_created_on_first_use_and_kept() {
        let mut memory = Memory::default();
        let id = Id::new("fade");

        *memory.data_mut::<f32>(id) = 0.5;
        assert_eq!(memory.get::<f32>(id), Some(0.5));
        assert_eq!(*memory.data_mut::<f32>(id), 0.5);
    }

    #[test]
    fn every_type_has_a_place_of_its_own() {
        let mut memory = Memory::default();
        let id = Id::new("field");

        memory.insert(id, String::from("typed"));
        *memory.data_mut::<f32>(id) = 0.5;
        assert_eq!(memory.get::<String>(id).as_deref(), Some("typed"));

        memory.remove::<f32>(id);
        assert_eq!(memory.get::<f32>(id), None);
        assert_eq!(memory.take::<String>(id).as_deref(), Some("typed"));
    }

    #[test]
    fn state_that_is_only_read_stays() {
        let mut memory = Memory::default();
        let start = Instant::now();
        let id = Id::new("size");

        memory.begin_frame(start);
        memory.insert(id, 1_u8);

        for _ in 0..=KEEP_FRAMES {
            memory.begin_frame(start + KEEP_TIME * 2);
            assert_eq!(memory.get::<u8>(id), Some(1));
            memory.collect_garbage();
        }

        assert_eq!(memory.len(), 1);
    }

    #[test]
    fn unused_state_is_collected_only_after_frames_and_time() {
        let mut memory = Memory::default();
        let start = Instant::now();
        memory.begin_frame(start);
        memory.insert(Id::new("old"), 1_u8);

        for _ in 0..=KEEP_FRAMES {
            memory.begin_frame(start);
        }

        memory.collect_garbage();
        assert_eq!(memory.len(), 1, "still recent in time");

        memory.begin_frame(start + KEEP_TIME + Duration::from_secs(1));
        memory.collect_garbage();
        assert!(memory.is_empty());
    }
}
