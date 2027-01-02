//! Design tokens: the numbers and preferences every widget reads instead of hard-coding.
//!
//! Colours live in the [`Theme`]. Everything else that shapes the look lives in
//! [`Style`]: the accent, corner roundness, glass, motion, spacing, corner radii and text sizes.
//! Changing a field restyles every widget from the next frame on.

mod icons;
pub mod theme;

pub use icons::Icon;
pub use theme::{Theme, ThemeColor, ThemeFamily, ThemeKind};

use crate::geometry::lerp;
use crate::graphics::{BackgroundStyle, Lens};
use crate::text::{Font, FontSizes, Fonts};
use crate::weather::Weather;
use crate::{Color, choices};

/// The look and motion of widgets, besides their colours.
#[derive(Debug, Clone, PartialEq)]
pub struct Style {
    /// The highlight colour: primary buttons, focus rings, selection markers and progress.
    pub accent: Color,

    /// The user's corner preference: 0 is square, 1 the designed radius, up to about 1.5.
    pub corner_roundness: f32,

    /// The glass of cards, menus and dialogs.
    pub glass: Glass,

    /// Animation.
    pub motion: Motion,

    /// The window background behind everything.
    pub backdrop: Backdrop,

    /// Gaps and control sizes.
    pub spacing: Spacing,

    /// Designed corner radii, before the roundness preference scales them.
    pub radii: Radii,

    /// The font everything is drawn with, as [`InstalledFont::file`](crate::InstalledFont::file)
    /// names it. The interface font of the system by default.
    pub font: Option<String>,

    /// Text sizes. The runtime rebuilds the fonts when these change.
    pub font_sizes: FontSizes,

    /// The look and the motion of the text caret.
    pub caret: CaretStyle,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            accent: Color::rgb(119, 140, 221),
            corner_roundness: 1.0,
            glass: Glass::default(),
            motion: Motion::default(),
            backdrop: Backdrop::default(),
            spacing: Spacing::default(),
            radii: Radii::default(),
            font: None,
            font_sizes: FontSizes::default(),
            caret: CaretStyle::default(),
        }
    }
}

/// Gaps and control sizes, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spacing {
    /// The gap between consecutive items in a layout.
    pub item: f32,

    /// The height of buttons, fields, dropdowns and segmented controls.
    pub control_height: f32,

    /// Horizontal padding inside buttons and dropdowns.
    pub button_padding: f32,

    /// The size of the icon in a button.
    pub button_icon: f32,

    /// The gap between a button's icon and its label.
    pub icon_gap: f32,

    /// The size of square tool buttons.
    pub tool_button: f32,

    /// The size of the icon inside a tool button.
    pub tool_icon: f32,

    /// The width of a scrollbar when hovered.
    pub scrollbar_width: f32,

    /// The distance of toasts from the bottom of the window.
    pub toast_margin: f32,
}

impl Default for Spacing {
    fn default() -> Self {
        Self {
            item: 6.0,
            control_height: 32.0,
            button_padding: 13.0,
            button_icon: 14.0,
            icon_gap: 7.0,
            tool_button: 26.0,
            tool_icon: 14.0,
            scrollbar_width: 8.0,
            toast_margin: 38.0,
        }
    }
}

/// Designed corner radii, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Radii {
    /// Toolbar buttons and small controls.
    pub control: f32,

    /// Buttons in dialogs and forms.
    pub button: f32,

    /// Text fields.
    pub field: f32,

    /// Cards and tiles.
    pub card: f32,

    /// Panels and large surfaces.
    pub panel: f32,

    /// Menus, popups and toasts.
    pub popup: f32,
}

impl Default for Radii {
    fn default() -> Self {
        Self {
            control: 3.0,
            button: 8.0,
            field: 4.0,
            card: 4.0,
            panel: 6.0,
            popup: 10.0,
        }
    }
}

/// Animation preferences.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Motion {
    /// When off, every change is instant.
    pub enabled: bool,

    /// Multiplies the speed of animations. 1 is the designed speed. The caret and the letters
    /// that fade in while typing always keep the designed speed.
    pub speed: f32,
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            enabled: true,
            speed: 1.0,
        }
    }
}

/// The pattern, light and grain the renderer paints behind the window's contents.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Backdrop {
    /// The pattern.
    pub pattern: BackgroundStyle,

    /// The strength of the pattern, 0 to 1.
    pub intensity: f32,

    /// The scale of the pattern, 1 being its designed size.
    pub size: f32,

    /// The current visibility of the pattern, 0 to 1, for pages that go without it. Previews of the
    /// background always show all of it.
    pub shown: f32,

    /// A soft glow from the top of the window, 0 (off) to 1.
    pub light: f32,

    /// Film grain, 0 (off) to 1.
    pub grain: f32,

    /// Snow or rain that falls behind the interface.
    pub weather: Option<Weather>,
}

impl Default for Backdrop {
    fn default() -> Self {
        Self {
            pattern: BackgroundStyle::None,
            intensity: 0.5,
            size: 1.0,
            shown: 1.0,
            light: 0.0,
            grain: 0.0,
            weather: None,
        }
    }
}

choices! {
    /// What the glass of cards, menus, dialogs and toolbar buttons is like.
    pub enum GlassKind {
        /// No glass. Every surface is solid.
        Off = "off", "Off";

        /// Blurs what is behind it, under an even tint.
        #[default]
        Frosted = "frosted", "Frosted";

        /// Clear in the middle. Its rim bends what is behind it like a lens and catches the light.
        Liquid = "liquid", "Liquid";
    }
}

/// The look of glass, by the user's preferences.
///
/// ```
/// use pgui::prelude::*;
///
/// let mut style = Style::default();
/// style.glass.kind = GlassKind::Liquid;
///
/// // Clearer than usual, and with a stronger blur.
/// style.glass.tint = 0.4;
/// style.glass.blur = 0.6;
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glass {
    /// Whether there is any glass, and which.
    pub kind: GlassKind,

    /// The opacity of surfaces, from 0 (clear) to 1 (solid).
    pub tint: f32,

    /// The strength of the blur behind surfaces, from 0 to 1.
    pub blur: f32,
}

impl Default for Glass {
    fn default() -> Self {
        Self {
            kind: GlassKind::default(),
            tint: Self::DESIGNED_TINT,
            blur: 0.3,
        }
    }
}

impl Glass {
    /// The tint setting at which every surface has exactly the opacity it was designed with.
    pub(crate) const DESIGNED_TINT: f32 = 0.64;

    /// Whether surfaces blur what is behind them. A blur too weak to see is not worth its cost.
    pub fn blurs(&self) -> bool {
        const FAINTEST_BLUR: f32 = 0.001;
        self.kind != GlassKind::Off && self.blur > FAINTEST_BLUR
    }

    /// The blur behind `surface` as a Gaussian sigma in logical pixels.
    pub(crate) fn spread(&self, surface: GlassSurface) -> f32 {
        // Each surface has a blur of its own, which is designed for a setting of one half.
        const DESIGNED_FOR: f32 = 0.5;
        surface.spread() * self.blur.max(0.0) / DESIGNED_FOR
    }

    /// The opacity of the tint on `surface`, from 0 to 1.
    pub(crate) fn opacity(&self, surface: GlassSurface) -> f32 {
        let tint = self.tint.clamp(0.0, 1.0);

        match self.kind {
            GlassKind::Off => 1.0,

            GlassKind::Frosted => {
                let clear = (1.0 - surface.tint()) * (1.0 - tint) / (1.0 - Self::DESIGNED_TINT);
                (1.0 - clear).clamp(0.0, 1.0)
            }

            // Liquid glass starts out so clear that a single straight line would reach the end long
            // before the setting does.
            GlassKind::Liquid if tint < Self::DESIGNED_TINT => {
                surface.liquid_tint() * tint / Self::DESIGNED_TINT
            }

            GlassKind::Liquid => {
                let rest = (tint - Self::DESIGNED_TINT) / (1.0 - Self::DESIGNED_TINT);
                lerp(surface.liquid_tint(), 1.0, rest)
            }
        }
    }
}

/// A kind of glass surface.
///
/// Each blurs and tints by its own amount, and the glass settings move them all together. Small
/// surfaces over text stay light, and cards let the most of the background through. Menus cover
/// controls that must not shine through. Sheets are full of text, so they blur the most and let only
/// colours through. The window behind a modal blurs just enough to step back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GlassSurface {
    /// Small controls: fields, quiet buttons, dropdowns.
    Soft,

    /// Cards.
    Card,

    /// Menus and dropdown lists.
    Menu,

    /// Side panels and rails.
    Panel,

    /// Dialogs and sheets.
    Sheet,

    /// Whatever the pointer drags. It covers text and pictures, and still has to look like glass.
    Held,

    /// Text fields and the like that sit on another glass surface and let it show through.
    Inlay,

    /// The window behind a modal.
    Backdrop,
}

impl GlassSurface {
    /// Blur as a Gaussian sigma in logical pixels, at the reference blur setting.
    pub(crate) fn spread(self) -> f32 {
        match self {
            Self::Soft | Self::Inlay | Self::Backdrop => 4.0,
            Self::Menu => 6.0,
            Self::Card | Self::Panel => 9.0,
            Self::Held => 12.0,
            Self::Sheet => 24.0,
        }
    }

    /// The tint's opacity at the default tint setting.
    pub(crate) fn tint(self) -> f32 {
        match self {
            Self::Soft | Self::Panel => 0.58,
            Self::Card => 0.45,
            Self::Menu => 0.9,
            Self::Sheet => 0.78,
            Self::Held => 0.6,
            Self::Inlay => 0.64,
            Self::Backdrop => 0.0,
        }
    }

    /// The same for liquid glass, which lets more colour through.
    fn liquid_tint(self) -> f32 {
        match self {
            Self::Soft | Self::Card => 0.24,
            Self::Panel => 0.28,
            Self::Menu => 0.72,
            Self::Sheet => 0.68,
            Self::Held => 0.42,
            Self::Inlay => 0.58,
            Self::Backdrop => 0.0,
        }
    }

    /// The width of the rim that bends the picture in liquid glass, in logical pixels. Larger
    /// surfaces look thicker.
    fn rim_depth(self) -> f32 {
        match self {
            Self::Soft | Self::Inlay => 13.5,
            Self::Card | Self::Menu | Self::Held => 22.0,
            Self::Panel => 24.0,
            Self::Sheet | Self::Backdrop => 29.0,
        }
    }

    /// The lens of this surface when it is liquid glass that blurs by `spread`, under light or under
    /// dark text.
    pub(crate) fn lens(self, spread: f32, has_dark_text: bool) -> Lens {
        /// A lens has to stay clearer than frosted glass, or nobody sees it bend anything.
        const SPREAD_SHARE: f32 = 0.8;

        /// Even the clearest glass smooths what it bends.
        const MIN_SPREAD: f32 = 0.8;

        const DARKENING: f32 = 1.1;
        const LIGHTENING: f32 = -0.8;

        Lens {
            spread: (spread * SPREAD_SHARE).max(MIN_SPREAD),
            depth: self.rim_depth(),
            tone: if has_dark_text { LIGHTENING } else { DARKENING },
        }
    }
}

/// The text styles, each mapped to one loaded face.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TextStyle {
    /// Page titles.
    Display,

    /// Section and dialog titles.
    Title,

    /// Bold section titles.
    TitleStrong,

    /// Ordinary text.
    #[default]
    Body,

    /// Bold body text, for names and emphasis.
    BodyStrong,

    /// Smaller text for descriptions and controls.
    Secondary,

    /// Bold secondary text, for button labels.
    SecondaryStrong,

    /// The smallest text, for hints and metadata.
    Caption,

    /// Bold captions, for headings in small capitals and tags.
    CaptionStrong,
}

impl TextStyle {
    /// The face this style draws with.
    pub fn font(self, fonts: &Fonts) -> &Font {
        match self {
            Self::Display => &fonts.display_strong,
            Self::Title => &fonts.title,
            Self::TitleStrong => &fonts.title_strong,
            Self::Body => &fonts.body,
            Self::BodyStrong => &fonts.body_strong,
            Self::Secondary => &fonts.secondary,
            Self::SecondaryStrong => &fonts.secondary_strong,
            Self::Caption => &fonts.caption,
            Self::CaptionStrong => &fonts.caption_strong,
        }
    }
}

choices! {
    /// The shape of the text caret.
    pub enum CaretShape {
        /// A thin vertical line between characters.
        #[default]
        Bar = "bar", "Bar";

        /// A box over the character after the caret.
        Block = "block", "Block";

        /// A line under the character after the caret.
        Underline = "underline", "Underline";
    }
}

/// The look and the motion of the text caret.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CaretStyle {
    /// The shape of the caret.
    pub shape: CaretShape,

    /// Whether it blinks while idle.
    pub blink: bool,

    /// The length of the fading trail behind a moving caret, 0 (none) to 1.
    pub trail: f32,

    /// Its colour. `None` follows the accent.
    pub color: Option<Color>,
}

impl Default for CaretStyle {
    fn default() -> Self {
        Self {
            shape: CaretShape::Bar,
            blink: true,
            trail: 0.5,
            color: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SURFACES: [GlassSurface; 7] = [
        GlassSurface::Soft,
        GlassSurface::Card,
        GlassSurface::Menu,
        GlassSurface::Panel,
        GlassSurface::Sheet,
        GlassSurface::Held,
        GlassSurface::Inlay,
    ];

    fn glass(kind: GlassKind, tint: f32) -> Glass {
        Glass {
            kind,
            tint,
            ..Glass::default()
        }
    }

    #[test]
    fn surfaces_are_solid_without_glass() {
        for surface in SURFACES {
            assert_eq!(glass(GlassKind::Off, 0.0).opacity(surface), 1.0);
        }

        assert!(!glass(GlassKind::Off, 0.5).blurs());
    }

    #[test]
    fn liquid_glass_is_clearer_and_the_tint_moves_it_all_the_way() {
        for surface in SURFACES {
            let usual = |kind| {
                Glass {
                    kind,
                    ..Glass::default()
                }
                .opacity(surface)
            };

            assert!(usual(GlassKind::Liquid) < usual(GlassKind::Frosted));

            let steps = [0.0, 0.2, 0.4, Glass::DESIGNED_TINT, 0.8, 1.0]
                .map(|tint| glass(GlassKind::Liquid, tint).opacity(surface));

            assert!(steps.is_sorted_by(|less, more| less < more), "{steps:?}");
            assert_eq!((steps[0], steps[5]), (0.0, 1.0));
        }
    }
}
