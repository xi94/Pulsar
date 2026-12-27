//! Fixed sets of choices, such as the themes and patterns, with what they are called on screen and
//! in a file.

/// One of a fixed set of choices. [`choices!`](crate::choices) defines such a set.
///
/// Lists and segmented controls take [`Self::ALL`] as their options. For saving a choice there is
/// [`Self::id`], which stays the same when the label or the order changes.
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
}

/// Something that can be picked for a value of type `T`, in a [`Dropdown`](crate::widgets::Dropdown),
/// a [`ListBox`](crate::widgets::ListBox) or a [`Segmented`](crate::widgets::Segmented) control.
///
/// Texts and every [`Choice`] are options by themselves. Anything else comes with its label:
///
/// ```
/// use pgui::prelude::*;
///
/// fn options(ui: &mut Ui<'_>, city: &mut String, theme: &mut ThemeKind, minutes: &mut u32) {
///     ui.dropdown(city, ["Oslo", "Stockholm"]);
///     ui.dropdown(theme, ThemeKind::ALL);
///     ui.dropdown(minutes, [(5, "Five minutes"), (60, "An hour")]);
/// }
/// ```
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be an option for a value of type `{T}`",
    label = "expected texts, an enum made with `choices!`, or pairs of a value and its label",
    note = "for a `String`: `[\"Oslo\", \"Stockholm\"]`",
    note = "for anything else: `[(5, \"Five minutes\"), (60, \"An hour\")]`"
)]
pub trait SelectOption<T> {
    /// The value and its label.
    fn into_parts(self) -> (T, String);
}

impl<T, L: Into<String>> SelectOption<T> for (T, L) {
    fn into_parts(self) -> (T, String) {
        (self.0, self.1.into())
    }
}

impl<C: Choice> SelectOption<C> for C {
    fn into_parts(self) -> (C, String) {
        (self, self.label().to_owned())
    }
}

impl<C: Choice> SelectOption<C> for &C {
    fn into_parts(self) -> (C, String) {
        (*self).into_parts()
    }
}

impl SelectOption<String> for &str {
    fn into_parts(self) -> (String, String) {
        (self.to_owned(), self.to_owned())
    }
}

impl SelectOption<String> for String {
    fn into_parts(self) -> (String, String) {
        (self.clone(), self)
    }
}

impl SelectOption<String> for &String {
    fn into_parts(self) -> (String, String) {
        self.as_str().into_parts()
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
