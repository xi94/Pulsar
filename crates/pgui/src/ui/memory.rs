//! State the framework keeps for widgets between frames.
//!
//! Widgets are values that live for one call, so anything that must outlive the frame (a hover fade,
//! a caret, a scroll offset, whether a popup is open) is stored here under the widget's [`Id`].
//! Entries that go unused for a while are dropped, so memory follows what is on screen.

use std::any::Any;
use std::time::{Duration, Instant};

use crate::ui::Id;
use crate::ui::id::IdMap;

/// How many frames an entry survives without being used...
const KEEP_FRAMES: u64 = 120;

/// ...and how long, whichever is later. Idle windows draw few frames, so frames alone would keep
/// state far too long or drop it while it is still needed.
const KEEP_TIME: Duration = Duration::from_secs(10);

struct Entry {
    value: Box<dyn Any>,
    used_frame: u64,
    used_at: Instant,
}

/// Type-erased widget state keyed by [`Id`].
#[derive(Default)]
pub struct Memory {
    entries: IdMap<Entry>,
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
    /// The state stored for `id`, inserting `T::default()` first if there is none (or it has another type).
    pub fn data_mut<T: Default + 'static>(&mut self, id: Id) -> &mut T {
        let (frame, now) = (self.frame, self.now());
        let entry = self.entries.entry(id).or_insert_with(|| Entry {
            value: Box::new(T::default()),
            used_frame: frame,
            used_at: now,
        });

        if !entry.value.is::<T>() {
            tracing::debug!(?id, "a widget's state changed its type and starts over");
            entry.value = Box::new(T::default());
        }

        entry.used_frame = frame;
        entry.used_at = now;
        entry
            .value
            .downcast_mut::<T>()
            .unwrap_or_else(|| unreachable!("the entry was just given this type"))
    }

    /// A copy of the state stored for `id`, if any of type `T`. Reading does not keep the entry alive.
    pub fn get<T: Clone + 'static>(&self, id: Id) -> Option<T> {
        self.entries.get(&id)?.value.downcast_ref::<T>().cloned()
    }

    /// Removes the state stored for `id` and returns it, if it has type `T`. Put it back with
    /// [`Memory::insert`]. Taking state out lets a widget edit it while it also borrows the context.
    pub fn take<T: 'static>(&mut self, id: Id) -> Option<T> {
        let entry = self.entries.remove(&id)?;
        entry.value.downcast::<T>().ok().map(|value| *value)
    }

    /// Stores `value` for `id`, replacing what was there.
    pub fn insert<T: 'static>(&mut self, id: Id, value: T) {
        let (frame, now) = (self.frame, self.now());
        self.entries.insert(
            id,
            Entry {
                value: Box::new(value),
                used_frame: frame,
                used_at: now,
            },
        );
    }

    /// Forgets the state stored for `id`.
    pub fn remove(&mut self, id: Id) {
        self.entries.remove(&id);
    }

    /// How many entries are stored.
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
        let (frame, now) = (self.frame, self.now());
        self.entries.retain(|_, entry| {
            frame.saturating_sub(entry.used_frame) <= KEEP_FRAMES
                || now.duration_since(entry.used_at) <= KEEP_TIME
        });
    }

    pub(crate) fn frame(&self) -> u64 {
        self.frame
    }

    fn now(&self) -> Instant {
        self.now.unwrap_or_else(Instant::now)
    }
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
    fn a_new_type_replaces_the_old_state() {
        let mut memory = Memory::default();
        let id = Id::new("state");

        *memory.data_mut::<u32>(id) = 7;
        assert!(!(*memory.data_mut::<bool>(id)));
        assert_eq!(memory.get::<u32>(id), None);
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
