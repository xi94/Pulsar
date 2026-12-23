//! Stable widget identities.
//!
//! An immediate-mode UI is rebuilt every frame, so a widget cannot be recognised by its address. It
//! is recognised by its [`Id`] instead: a hash of where it sits (its parent's id) and what it is
//! (its label, or a salt the application picks). The same widget gets the same id frame after frame,
//! which is what lets pgui keep its hover fade, focus, caret and scroll position.

use std::fmt;
use std::hash::{BuildHasherDefault, DefaultHasher, Hash, Hasher};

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
        self.0 = value;
    }
}

/// The map type used for everything keyed by [`Id`].
pub(crate) type IdMap<V> = std::collections::HashMap<Id, V, BuildHasherDefault<IdHasher>>;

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
