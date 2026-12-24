//! Telling the sign-in arrow apart from the other buttons on the form.
//!
//! The arrow has no name, and its place differs between versions and languages of the client. What
//! gives it away is that it is disabled until the form is filled in.

/// An area of the screen, in pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Bounds {
    pub(crate) left: i32,
    pub(crate) top: i32,
    pub(crate) right: i32,
    pub(crate) bottom: i32,
}

/// One button on the sign-in form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FormButton {
    pub(crate) bounds: Bounds,
    pub(crate) is_named: bool,

    /// Whether it can be pressed without the mouse.
    pub(crate) is_invokable: bool,
    pub(crate) is_enabled: bool,
}

/// Finds the arrow by comparing the buttons from before and after the form was filled in, and
/// returns its position in `after`.
///
/// It is the one button that became enabled. If that doesn't settle it, it is the lowest button
/// without a name below the password box.
pub(crate) fn find_sign_in_arrow(
    before: &[FormButton],
    after: &[FormButton],
    password_box: Bounds,
) -> Option<usize> {
    let was_disabled = |button: &FormButton| {
        before
            .iter()
            .any(|earlier| earlier.bounds == button.bounds && !earlier.is_enabled)
    };

    let pressable = || {
        after
            .iter()
            .enumerate()
            .filter(|(_, button)| button.is_invokable)
    };

    let mut turned_enabled = pressable()
        .filter(|(_, button)| button.is_enabled && was_disabled(button))
        .map(|(index, _)| index);

    if let (Some(only), None) = (turned_enabled.next(), turned_enabled.next()) {
        return Some(only);
    }

    // The first of several at the same height, which is why this looks from the back.
    pressable()
        .filter(|(_, button)| !button.is_named && is_below(button.bounds, password_box))
        .rev()
        .max_by_key(|(_, button)| button.bounds.top)
        .filter(|(_, button)| button.is_enabled)
        .map(|(index, _)| index)
}

/// Whether something lies below `other`, with its center within the width of it.
fn is_below(bounds: Bounds, other: Bounds) -> bool {
    let center = i32::midpoint(bounds.left, bounds.right);
    bounds.top >= other.bottom && (other.left..=other.right).contains(&center)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PASSWORD_BOX: Bounds = Bounds {
        left: 570,
        top: 592,
        right: 854,
        bottom: 636,
    };

    const ARROW: usize = 6;

    fn button(left: i32, top: i32, size: i32, is_named: bool, is_enabled: bool) -> FormButton {
        FormButton {
            bounds: Bounds {
                left,
                top,
                right: left + size,
                bottom: top + size,
            },
            is_named,
            is_invokable: true,
            is_enabled,
        }
    }

    /// The buttons of the real form.
    ///
    /// These are the window's close button, five other ways to sign in below the password box, the
    /// arrow, and the version.
    fn form(is_arrow_enabled: bool) -> Vec<FormButton> {
        vec![
            button(1984, 288, 32, true, true),
            button(568, 666, 52, false, true),
            button(627, 666, 52, false, true),
            button(686, 666, 52, false, true),
            button(745, 666, 52, false, true),
            button(804, 666, 52, false, true),
            button(680, 938, 64, false, is_arrow_enabled),
            button(806, 1084, 50, true, true),
        ]
    }

    #[test]
    fn it_is_the_button_that_became_enabled() {
        let arrow = find_sign_in_arrow(&form(false), &form(true), PASSWORD_BOX);
        assert_eq!(arrow, Some(ARROW));
    }

    #[test]
    fn without_a_comparison_it_is_the_lowest_one_below_the_password() {
        let arrow = find_sign_in_arrow(&[], &form(true), PASSWORD_BOX);
        assert_eq!(arrow, Some(ARROW));
    }

    #[test]
    fn a_disabled_arrow_is_not_pressed() {
        let arrow = find_sign_in_arrow(&form(false), &form(false), PASSWORD_BOX);
        assert_eq!(arrow, None);
    }

    #[test]
    fn when_several_became_enabled_its_place_decides() {
        let mut before = form(false);
        before[1].is_enabled = false;

        let arrow = find_sign_in_arrow(&before, &form(true), PASSWORD_BOX);
        assert_eq!(arrow, Some(ARROW));
    }

    #[test]
    fn buttons_beside_the_password_box_are_never_taken_for_it() {
        let elsewhere = [button(1200, 938, 64, false, true)];
        assert_eq!(find_sign_in_arrow(&[], &elsewhere, PASSWORD_BOX), None);
    }
}
