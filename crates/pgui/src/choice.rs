//! Fixed sets of choices, such as the themes and patterns, with what they are called on screen and
//! in a file.

/// One of a fixed set of choices. [`choices!`](crate::choices) defines such a set.
///
/// Lists and segmented controls show [`Self::labelled`]. For saving a choice there is [`Self::id`],
/// which stays the same when the label or the order changes.
///
/// ```
/// use pgui::prelude::*;
///
/// let saved = ThemeKind::TokyoNight.id();
///
/// assert_eq!(saved, "tokyo_night");
/// assert_eq!(ThemeKind::from_id(saved), Some(ThemeKind::TokyoNight));
/// assert_eq!(ThemeKind::from_id("from the future"), None);
/// ```
pub trait Choice: Copy + PartialEq + 'static {
    /// Every choice, in the order lists show them.
    const ALL: &'static [Self];

    /// The name to save.
    fn id(self) -> &'static str;

    /// The name to show.
    fn label(self) -> &'static str;

    /// The choice with this id, if there is one.
    fn from_id(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|choice| choice.id() == id)
    }

    /// Every choice with its label, for a control that offers all of them.
    ///
    /// ```
    /// use pgui::prelude::*;
    ///
    /// fn cursor_choice(ui: &mut Ui<'_>, shape: &mut CaretShape) {
    ///     ui.add(Segmented::new("shape", shape, CaretShape::labelled()));
    /// }
    /// ```
    fn labelled() -> impl Iterator<Item = (Self, &'static str)> {
        Self::ALL.iter().map(|&choice| (choice, choice.label()))
    }
}

/// Defines an enum that is a [`Choice`].
///
/// Each line describes one choice: its name in the code, the one to save and the one to show.
///
/// ```
/// use pgui::prelude::*;
///
/// pgui::choices! {
///     /// How a list is laid out.
///     pub enum Arrangement {
///         #[default]
///         Cards = "cards", "Cards";
///         List = "list", "Plain list";
///     }
/// }
///
/// assert_eq!(Arrangement::default(), Arrangement::Cards);
/// assert_eq!(Arrangement::List.label(), "Plain list");
/// ```
#[macro_export]
macro_rules! choices {
    ($(#[$meta:meta])* $visibility:vis enum $name:ident {
        $($(#[$choice_meta:meta])* $choice:ident = $id:literal, $label:literal;)+
    }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
        $visibility enum $name {
            $(
                $(#[$choice_meta])*
                #[doc = concat!("Shown as \"", $label, "\".")]
                $choice,
            )+
        }

        impl $crate::Choice for $name {
            const ALL: &'static [Self] = &[$(Self::$choice),+];

            fn id(self) -> &'static str {
                match self { $(Self::$choice => $id,)+ }
            }

            fn label(self) -> &'static str {
                match self { $(Self::$choice => $label,)+ }
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::fmt::Debug;

    use super::Choice;
    use crate::graphics::BackgroundStyle;
    use crate::render::GraphicsApi;
    use crate::style::{CaretShape, ThemeColor, ThemeFamily, ThemeKind};

    fn check<T: Choice + Debug>() {
        let ids: HashSet<_> = T::ALL.iter().map(|choice| choice.id()).collect();
        assert_eq!(ids.len(), T::ALL.len(), "two choices share an id");

        for &choice in T::ALL {
            assert_eq!(T::from_id(choice.id()), Some(choice));
        }
    }

    #[test]
    fn every_choice_is_found_by_its_id() {
        check::<BackgroundStyle>();
        check::<CaretShape>();
        check::<GraphicsApi>();
        check::<ThemeColor>();
        check::<ThemeFamily>();
        check::<ThemeKind>();
    }
}
