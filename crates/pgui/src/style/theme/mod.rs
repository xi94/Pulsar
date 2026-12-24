//! Colour themes and the fade between them.
//!
//! A [`Theme`] is a flat set of named colours every widget draws with. [`ThemeKind`] lists the built-in
//! ones, and [`ThemeColor`] the colours that people can change. [`ThemeState`] holds the active theme
//! and fades smoothly from one theme to another.

mod built_in;
mod color;

pub use built_in::{ThemeFamily, ThemeKind};
pub use color::ThemeColor;

use crate::Color;
use crate::animation::Animator;
use crate::color::to_alpha;

/// How quickly a theme change fades in. Higher is faster.
const FADE_RATE: f32 = 13.5;

/// Surfaces brighter than this count as light.
const LIGHT_SURFACE: f32 = 0.3;

/// The colours the interface is drawn with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    /// The window background behind everything.
    pub window: Color,

    /// The title bar and side rail.
    pub chrome: Color,

    /// The thin line where the chrome meets the content.
    pub chrome_seam: Color,

    /// Panels and cards.
    pub surface: Color,

    /// Menus, popups and dialogs.
    pub popup: Color,

    /// Text fields.
    pub field: Color,

    /// Buttons and other controls at rest.
    pub control: Color,

    /// Controls under the pointer.
    pub control_hover: Color,

    /// Outlines of fields and controls.
    pub border: Color,

    /// Lines between rows and sections.
    pub separator: Color,

    /// A list row under the pointer.
    pub row_hover: Color,

    /// The selected list row.
    pub row_selected: Color,

    /// The unfilled part of sliders and switches.
    pub track: Color,

    /// Primary text.
    pub text: Color,

    /// Secondary text.
    pub text_dim: Color,

    /// Hints, placeholders and disabled text.
    pub text_faint: Color,

    /// Scroll bar thumbs.
    pub scroll_thumb: Color,

    /// The dimming layer behind modal dialogs.
    pub scrim: Color,

    /// The colour shadows are drawn in. Widgets set the alpha.
    pub shadow: Color,

    /// Success messages and indicators.
    pub success: Color,

    /// Error messages and destructive actions.
    pub error: Color,

    /// The accent used until the user picks their own.
    pub default_accent: Color,
}

impl Theme {
    /// Every colour blended from `self` towards `to` by `amount` in `0..=1`.
    pub fn blend(&self, to: &Self, amount: f32) -> Self {
        let mut colors = self.colors();
        for (color, target) in colors.iter_mut().zip(to.colors()) {
            *color = blend(*color, target, amount);
        }

        Self::from_colors(colors)
    }

    fn colors(&self) -> [Color; 22] {
        [
            self.window,
            self.chrome,
            self.chrome_seam,
            self.surface,
            self.popup,
            self.field,
            self.control,
            self.control_hover,
            self.border,
            self.separator,
            self.row_hover,
            self.row_selected,
            self.track,
            self.text,
            self.text_dim,
            self.text_faint,
            self.scroll_thumb,
            self.scrim,
            self.shadow,
            self.success,
            self.error,
            self.default_accent,
        ]
    }

    fn from_colors(colors: [Color; 22]) -> Self {
        let [
            window,
            chrome,
            chrome_seam,
            surface,
            popup,
            field,
            control,
            control_hover,
            border,
            separator,
            row_hover,
            row_selected,
            track,
            text,
            text_dim,
            text_faint,
            scroll_thumb,
            scrim,
            shadow,
            success,
            error,
            default_accent,
        ] = colors;

        Self {
            window,
            chrome,
            chrome_seam,
            surface,
            popup,
            field,
            control,
            control_hover,
            border,
            separator,
            row_hover,
            row_selected,
            track,
            text,
            text_dim,
            text_faint,
            scroll_thumb,
            scrim,
            shadow,
            success,
            error,
            default_accent,
        }
    }

    /// Whether this is a light theme, with dark text on light surfaces.
    pub fn is_light(&self) -> bool {
        self.window.luminance() > self.text.luminance()
    }

    /// The text colour at `share` opacity: lifts, hairlines and dividers that read on any theme.
    pub fn tint(&self, share: f32) -> Color {
        self.text.with_alpha(to_alpha(share))
    }

    /// Whichever of the theme's own window and text colours reads best on `background`.
    pub fn contrasting_text(&self, background: Color) -> Color {
        const LIGHT_BACKGROUND: f32 = 0.35;

        let is_light_background = background.luminance() > LIGHT_BACKGROUND;

        if is_light_background == self.is_light() {
            self.text
        } else {
            self.window
        }
    }

    /// The deeper red of a destructive action that is waiting for its second click.
    pub fn confirm_red(&self) -> Color {
        const RED_LIFT: u8 = 12;
        const GREEN_SHARE: f32 = 0.62;
        const BLUE_SHARE: f32 = 0.85;

        let cool = f32::from(self.error.g.min(self.error.b));

        Color::rgb(
            self.error.r.saturating_add(RED_LIFT),
            (cool * GREEN_SHARE) as u8,
            (cool * BLUE_SHARE) as u8,
        )
    }

    /// The amber of warnings that are not errors.
    pub fn caution(&self) -> Color {
        const ON_LIGHT: Color = Color::rgb(176, 112, 16);
        const ON_DARK: Color = Color::rgb(240, 190, 90);

        if self.surface.luminance() > LIGHT_SURFACE {
            ON_LIGHT
        } else {
            ON_DARK
        }
    }
}

/// A slightly brighter or darker `base` for hover feedback: light colours darken, dark ones lighten.
pub fn hovered(base: Color) -> Color {
    const DARKEN: f32 = 0.06;
    const LIGHTEN: f32 = 0.08;

    if base.luminance() > LIGHT_SURFACE {
        base.mix(Color::rgb(0, 0, 0), DARKEN)
    } else {
        base.mix(Color::rgb(255, 255, 255), LIGHTEN)
    }
}

fn blend(from: Color, to: Color, amount: f32) -> Color {
    let channel = |from: u8, to: u8| {
        (f32::from(from) + (f32::from(to) - f32::from(from)) * amount).round() as u8
    };

    Color::rgba(
        channel(from.r, to.r),
        channel(from.g, to.g),
        channel(from.b, to.b),
        channel(from.a, to.a),
    )
}

/// The active theme, fading towards the chosen one.
#[derive(Debug, Clone)]
pub struct ThemeState {
    current: Theme,
    from: Theme,
    target: Theme,
    progress: f32,
}

impl ThemeState {
    /// Starts on `theme` with no fade.
    pub fn new(theme: Theme) -> Self {
        Self {
            current: theme,
            from: theme,
            target: theme,
            progress: 1.0,
        }
    }

    pub fn current(&self) -> &Theme {
        &self.current
    }

    /// The theme that is showing or being faded to.
    pub fn target(&self) -> &Theme {
        &self.target
    }

    /// Whether a fade is still in progress.
    pub fn is_fading(&self) -> bool {
        self.progress < 1.0
    }

    /// Switches to `theme` immediately.
    pub fn apply(&mut self, theme: Theme) {
        *self = Self::new(theme);
    }

    /// Starts fading from the colours on screen now to `theme`.
    pub fn fade_to(&mut self, theme: Theme) {
        if theme == self.target {
            return;
        }

        self.from = self.current;
        self.target = theme;
        self.progress = 0.0;
    }

    /// Puts `theme` on screen without choosing it. Returns the one that was there.
    pub(crate) fn swap_current(&mut self, theme: Theme) -> Theme {
        std::mem::replace(&mut self.current, theme)
    }

    /// Advances the fade by `delta_seconds`.
    pub fn update(&mut self, animator: &Animator, delta_seconds: f32) {
        if !self.is_fading() {
            return;
        }

        self.progress = animator.ease_toward(self.progress, 1.0, FADE_RATE, delta_seconds);
        self.current = self.from.blend(&self.target, self.progress);
    }
}

impl Default for ThemeState {
    fn default() -> Self {
        Self::new(ThemeKind::default().into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blending_reaches_both_ends() {
        let dark = ThemeKind::Dark.theme();
        let light = ThemeKind::Light.theme();

        assert_eq!(dark.blend(light, 0.0), *dark);
        assert_eq!(dark.blend(light, 1.0), *light);
    }

    #[test]
    fn fade_settles_on_the_target() {
        let animator = Animator::default();
        let mut state = ThemeState::new(ThemeKind::Dark.into());
        state.fade_to(ThemeKind::Nord.into());

        for _ in 0..240 {
            state.update(&animator, 1.0 / 60.0);
        }

        assert!(!state.is_fading());
        assert_eq!(state.current(), ThemeKind::Nord.theme());
    }
}
