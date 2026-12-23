//! The colours of a theme that people can choose.

use crate::Color;
use crate::style::Theme;
use crate::style::theme::hovered;

/// A colour of a [`Theme`] that makes sense to choose on its own. The shades that belong to it, such
/// as the one of a button under the pointer, follow it.
///
/// ```
/// use pgui::prelude::*;
///
/// // A theme like Nord, on black.
/// let night = Theme::from(ThemeKind::Nord).with_color(ThemeColor::Window, Color::rgb(0, 0, 0));
///
/// assert_eq!(ThemeColor::Window.of(&night), Color::rgb(0, 0, 0));
/// assert_eq!(night.text, ThemeKind::Nord.theme().text);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThemeColor {
    /// The window behind everything.
    Window,

    /// The solid panels that hold options.
    Panel,

    /// Cards, menus and dialogs, and what glass is tinted with.
    Popup,

    /// Buttons.
    Control,

    /// Text fields.
    Field,

    /// The outlines of controls, and the lines between things.
    Line,

    /// What is chosen, focused or most important.
    Accent,

    /// Most text.
    Text,

    /// Descriptions and other text that matters less.
    DimText,

    /// Hints and text that is switched off.
    FaintText,

    /// Good news.
    Success,

    /// Problems, and buttons that delete something.
    Error,
}

impl ThemeColor {
    /// The colour in `theme`.
    pub fn of(self, theme: &Theme) -> Color {
        match self {
            Self::Window => theme.window,
            Self::Panel => theme.surface,
            Self::Popup => theme.popup,
            Self::Control => theme.control,
            Self::Field => theme.field,
            Self::Line => theme.border,
            Self::Accent => theme.default_accent,
            Self::Text => theme.text,
            Self::DimText => theme.text_dim,
            Self::FaintText => theme.text_faint,
            Self::Success => theme.success,
            Self::Error => theme.error,
        }
    }
}

impl Theme {
    /// The theme with another colour in one place, and with the shades that belong to it.
    #[must_use]
    pub fn with_color(mut self, place: ThemeColor, color: Color) -> Self {
        /// How far the lines between rows fade into the panel they are on.
        const SEPARATOR_FADE: f32 = 0.4;

        match place {
            ThemeColor::Window => {
                self.window = color;
                self.chrome = color;
            }
            ThemeColor::Panel => {
                self.surface = color;
                self.row_hover = hovered(color);
                self.row_selected = hovered(self.row_hover);
            }
            ThemeColor::Popup => self.popup = color,
            ThemeColor::Control => {
                self.control = color;
                self.control_hover = hovered(color);
                self.track = hovered(self.control_hover);
            }
            ThemeColor::Field => self.field = color,
            ThemeColor::Line => {
                self.border = color;
                self.separator = color.mix(self.surface, SEPARATOR_FADE);
                self.chrome_seam = self.separator;
            }
            ThemeColor::Accent => self.default_accent = color,
            ThemeColor::Text => self.text = color,
            ThemeColor::DimText => {
                self.text_dim = color;
                self.scroll_thumb = color.with_alpha(self.scroll_thumb.a);
            }
            ThemeColor::FaintText => self.text_faint = color,
            ThemeColor::Success => self.success = color,
            ThemeColor::Error => self.error = color,
        }

        self
    }

    /// The theme on another background and with another colour for most text. Panels, buttons, lines
    /// and quieter text stand out from the new background as much as they did from the old one.
    ///
    /// ```
    /// use pgui::prelude::*;
    ///
    /// let nord = Theme::from(ThemeKind::Nord);
    /// let wine = Color::rgb(48, 12, 20);
    ///
    /// // Its panels are a lighter wine red now.
    /// let theme = nord.on_background(wine, nord.contrasting_text(wine));
    ///
    /// assert!(theme.surface.r > theme.surface.b);
    /// ```
    #[must_use]
    pub fn on_background(self, window: Color, text: Color) -> Self {
        const SURFACES: [ThemeColor; 5] = [
            ThemeColor::Panel,
            ThemeColor::Popup,
            ThemeColor::Control,
            ThemeColor::Field,
            ThemeColor::Line,
        ];

        const QUIET_TEXT: [ThemeColor; 2] = [ThemeColor::DimText, ThemeColor::FaintText];

        let moved = |place: ThemeColor| {
            let share = share_between(place.of(&self), self.window, self.text);
            between(window, text, share)
        };

        let mut theme = self;
        if window != self.window {
            theme = theme.with_color(ThemeColor::Window, window);

            for place in SURFACES {
                theme = theme.with_color(place, moved(place));
            }
        }

        for place in QUIET_TEXT {
            theme = theme.with_color(place, moved(place));
        }

        theme.with_color(ThemeColor::Text, text)
    }
}

/// How far `color` is on the way from `from` to `to`. Below 0 it lies before `from`, like the white
/// panels of a light theme.
fn share_between(color: Color, from: Color, to: Color) -> f32 {
    const MIN_DISTANCE: f32 = 1.0;

    // Mixing works on the channels as they are, so this has to measure them the same way.
    let brightness = |color: Color| f32::from(color.r) + f32::from(color.g) + f32::from(color.b);

    let distance = brightness(to) - brightness(from);
    if distance.abs() < MIN_DISTANCE {
        return 0.0;
    }

    (brightness(color) - brightness(from)) / distance
}

/// The colour at `share` of the way from `from` to `to`, which may lie outside of the two.
fn between(from: Color, to: Color, share: f32) -> Color {
    let channel = |from: u8, to: u8| {
        let (from, to) = (f32::from(from), f32::from(to));
        (from + (to - from) * share).round() as u8
    };

    Color::rgb(
        channel(from.r, to.r),
        channel(from.g, to.g),
        channel(from.b, to.b),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::ThemeKind;

    const PLACES: [ThemeColor; 12] = [
        ThemeColor::Window,
        ThemeColor::Panel,
        ThemeColor::Popup,
        ThemeColor::Control,
        ThemeColor::Field,
        ThemeColor::Line,
        ThemeColor::Accent,
        ThemeColor::Text,
        ThemeColor::DimText,
        ThemeColor::FaintText,
        ThemeColor::Success,
        ThemeColor::Error,
    ];

    #[test]
    fn a_chosen_colour_changes_its_own_place_only() {
        let chosen = Color::rgb(1, 2, 3);
        let base = Theme::from(ThemeKind::Forest);

        for place in PLACES {
            let theme = base.with_color(place, chosen);

            for other in PLACES {
                let expected = if other == place {
                    chosen
                } else {
                    other.of(&base)
                };

                assert_eq!(other.of(&theme), expected, "{other:?} after {place:?}");
            }
        }
    }

    #[test]
    fn everything_stands_out_from_another_background_as_before() {
        let nord = Theme::from(ThemeKind::Nord);
        let wine = Color::rgb(48, 12, 20);
        let theme = nord.on_background(wine, nord.contrasting_text(wine));

        assert_eq!(theme.window, wine);
        assert_eq!(theme.text, nord.text);
        assert!(theme.text_faint.luminance() > nord.text_faint.luminance() * 0.6);

        for surface in [theme.surface, theme.popup, theme.control, theme.border] {
            assert!(surface.luminance() > theme.window.luminance());
            assert!(surface.r > surface.g, "{surface:?} is not red");
        }
    }

    #[test]
    fn a_dark_theme_can_get_a_light_background() {
        let dark = Theme::from(ThemeKind::Dark);
        let paper = Color::rgb(245, 240, 230);
        let theme = dark.on_background(paper, dark.contrasting_text(paper));

        assert!(theme.is_light());
        assert!(theme.control.luminance() < theme.window.luminance());
        assert!(theme.text_dim.luminance() < theme.window.luminance());
        assert!(theme.text_dim.luminance() > theme.text.luminance());
    }

    #[test]
    fn another_text_colour_leaves_the_surfaces_alone() {
        let dark = Theme::from(ThemeKind::Dark);
        let theme = dark.on_background(dark.window, Color::rgb(250, 220, 160));

        assert_eq!(theme.surface, dark.surface);
        assert_eq!(theme.control_hover, dark.control_hover);
        assert!(theme.text_dim.r > theme.text_dim.b);
    }

    #[test]
    fn a_button_lights_up_from_its_chosen_colour() {
        let base = Theme::from(ThemeKind::Dark);
        let theme = base.with_color(ThemeColor::Control, Color::rgb(80, 20, 20));

        assert!(theme.control_hover.luminance() > theme.control.luminance());
        assert_ne!(theme.control_hover, base.control_hover);
    }
}
