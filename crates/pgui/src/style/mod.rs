//! Design tokens: the numbers and preferences every widget reads instead of hard-coding.
//!
//! Colours live in the [`Theme`]. Everything else that shapes the look lives in
//! [`Style`]: the accent, corner roundness, glass, motion, spacing, corner radii and text sizes.
//! Changing a field restyles every widget from the next frame on.

mod icons;
pub mod theme;

pub use icons::Icon;
pub use theme::{Theme, ThemeColor, ThemeFamily, ThemeKind};

use crate::graphics::BackgroundStyle;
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

    /// Frosted glass.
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

/// The look of frosted glass, by the user's preferences.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glass {
    /// Draws every surface solid while it is off.
    pub enabled: bool,

    /// The opacity of surfaces, from 0 (clear) to 1 (solid).
    pub tint: f32,

    /// The strength of the blur behind surfaces, from 0 to 1.
    pub blur: f32,
}

impl Default for Glass {
    fn default() -> Self {
        Self {
            enabled: true,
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
        self.enabled && self.blur > FAINTEST_BLUR
    }

    /// The scale for each surface's own blur, which is designed for a setting of one half.
    pub(crate) fn blur_scale(&self) -> f32 {
        const DESIGNED_FOR: f32 = 0.5;
        self.blur.max(0.0) / DESIGNED_FOR
    }
}

/// A kind of glass surface.
///
/// Each blurs and tints by its own amount, and the glass settings move them all together. Small
/// surfaces over text stay light, and cards let the most of the background through. Menus cover
/// controls that must not shine through, sheets are nearly opaque so long lists stay readable, and
/// the window behind a modal blurs most.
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

    /// The window behind a modal.
    Backdrop,
}

impl GlassSurface {
    /// Blur as a Gaussian sigma in logical pixels, at the reference blur setting.
    pub(crate) fn spread(self) -> f32 {
        match self {
            Self::Soft => 4.0,
            Self::Menu => 6.0,
            Self::Card | Self::Panel | Self::Sheet => 9.0,
            Self::Backdrop => 14.0,
        }
    }

    /// The tint's opacity at the default tint setting.
    pub(crate) fn tint(self) -> f32 {
        match self {
            Self::Soft | Self::Panel => 0.64,
            Self::Card => 0.5,
            Self::Menu => 0.94,
            Self::Sheet => 0.9,
            Self::Backdrop => 0.0,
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
