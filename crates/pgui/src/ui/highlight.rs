//! Which item of a list is lit.

/// Which item of a list is lit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Highlight<T> {
    #[default]
    UnderPointer,

    /// This one or none, wherever the pointer is.
    Only(Option<T>),
}

impl<T: PartialEq> Highlight<T> {
    /// Whether `item` is lit, given whether the pointer is on it.
    pub(crate) fn is_on(&self, item: T, is_hovered: bool) -> bool {
        match self {
            Self::UnderPointer => is_hovered,
            Self::Only(lit) => *lit == Some(item),
        }
    }
}
