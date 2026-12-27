//! Stable widget identities.
//!
//! An immediate-mode UI is rebuilt every frame, so a widget cannot be recognised by its address. It
//! is recognised by its [`Id`] instead: a hash of where it sits (its parent's id) and the place in
//! the code that made it. Widgets that a loop makes in the same place are numbered. The same widget
//! gets the same id frame after frame, which is what lets pgui keep its hover fade, focus, caret and
//! scroll position.

use std::fmt;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::panic::Location;

/// A widget's identity. Cheap to copy, compare and hash.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Id(u64);

impl Id {
    /// The id of the root of every frame's UI.
    pub const ROOT: Self = Self(0x9E37_79B9_7F4A_7C15);

    /// An id derived from any hashable value.
    pub fn new(source: impl Hash) -> Self {
        let mut hasher = DefaultHasher::new();
        source.hash(&mut hasher);
        Self(hasher.finish())
    }

    /// An id for the place in the code that called the function this is used in. That function and
    /// those around it have to be marked with `#[track_caller]`.
    #[track_caller]
    pub(crate) fn of_caller() -> Self {
        let place = Location::caller();
        Self::new((place.file(), place.line(), place.column()))
    }

    /// A child id: unique to this parent and `salt`.
    #[must_use]
    pub fn with(self, salt: impl Hash) -> Self {
        let mut hasher = DefaultHasher::new();
        self.0.hash(&mut hasher);
        salt.hash(&mut hasher);
        Self(hasher.finish())
    }

    /// The raw hash, for logging.
    pub const fn value(self) -> u64 {
        self.0
    }
}

impl fmt::Debug for Id {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Id({:04x})", self.0 >> 48)
    }
}

/// A hasher for maps keyed by [`Id`]. Ids are already well-mixed hashes, so hashing them again
/// would only cost time.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct IdHasher(u64);

impl Hasher for IdHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        // Only reached for keys other than `Id`. Fold the bytes in so the hasher stays correct.
        for &byte in bytes {
            self.0 = self.0.rotate_left(5) ^ u64::from(byte);
        }
    }

    fn write_u64(&mut self, value: u64) {
        // A key can be an `Id` together with something else, and both have to count.
        self.0 = self.0.rotate_left(26) ^ value;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_stable_and_salted() {
        assert_eq!(Id::new("button"), Id::new("button"));
        assert_ne!(Id::ROOT.with("edit"), Id::ROOT.with("card").with("edit"));
        assert_eq!(Id::ROOT.with(3_u32), Id::ROOT.with(3_u32));
    }
}
