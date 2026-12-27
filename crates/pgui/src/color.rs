//! 8-bit RGBA colours and the blending helpers the widgets use to derive hover, fade and contrast
//! shades.
//!
//! Colours are stored and blended in gamma (sRGB-encoded) space, the way design tools do
//! it. So a colour that is mixed or faded here looks the way it does there.

use crate::geometry::Lerp;

/// A colour with 8-bit red, green, blue and alpha channels, not premultiplied.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[expect(missing_docs, reason = "the channels are called what they are")]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,

    /// Alpha channel. 0 is fully transparent and 255 fully opaque.
    pub a: u8,
}

impl Color {
    /// Fully transparent black.
    pub const TRANSPARENT: Self = Self::rgba(0, 0, 0, 0);

    /// Opaque black.
    pub const BLACK: Self = Self::rgb(0, 0, 0);

    /// Opaque white.
    pub const WHITE: Self = Self::rgb(255, 255, 255);

    /// An opaque colour.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// A colour with explicit alpha.
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// The same colour with another alpha.
    pub const fn with_alpha(self, alpha: u8) -> Self {
        Self::rgba(self.r, self.g, self.b, alpha)
    }

    /// The colour with its alpha multiplied by `alpha / 255`, used to fade a whole widget in or
    /// out.
    pub fn faded(self, alpha: u8) -> Self {
        self.with_alpha((u16::from(self.a) * u16::from(alpha) / 255) as u8)
    }

    /// The colour with its alpha multiplied by `amount`, clamped to `0..=1`.
    pub fn faded_by(self, amount: f32) -> Self {
        self.faded(to_alpha(amount))
    }

    /// Every colour channel raised by `amount`, saturating at white.
    pub fn lightened(self, amount: u8) -> Self {
        Self::rgba(
            self.r.saturating_add(amount),
            self.g.saturating_add(amount),
            self.b.saturating_add(amount),
            self.a,
        )
    }

    /// The colour channels blended towards `to` by `amount`. The result is always opaque.
    pub fn mix(self, to: Self, amount: f32) -> Self {
        let blend =
            |from: u8, to: u8| (f32::from(from) + (f32::from(to) - f32::from(from)) * amount) as u8;

        Self::rgb(
            blend(self.r, to.r),
            blend(self.g, to.g),
            blend(self.b, to.b),
        )
    }

    /// Like [`Color::mix`], but blends alpha as well instead of making the result opaque.
    pub fn mix_with_alpha(self, to: Self, amount: f32) -> Self {
        let alpha = f32::from(self.a).lerp(f32::from(to.a), amount) + 0.5;
        self.mix(to, amount).with_alpha(alpha as u8)
    }

    /// Approximate perceived brightness from 0 (black) to 1 (white).
    pub fn luminance(self) -> f32 {
        let channel = |value: u8| {
            let linear = f32::from(value) / 255.0;
            linear * linear
        };

        0.2126 * channel(self.r) + 0.7152 * channel(self.g) + 0.0722 * channel(self.b)
    }

    /// The contrast ratio between `self` and `other`, from 1 for the same colour to 21 for black on
    /// white. Text gets hard to read below 3.
    ///
    /// ```
    /// use pgui::Color;
    ///
    /// assert!(Color::BLACK.contrast_with(Color::WHITE) > 20.0);
    /// assert!(Color::rgb(60, 60, 60).contrast_with(Color::BLACK) < 3.0);
    /// ```
    pub fn contrast_with(self, other: Self) -> f32 {
        const GLARE: f32 = 0.05;

        let (own, other) = (self.luminance() + GLARE, other.luminance() + GLARE);
        own.max(other) / own.min(other)
    }

    /// Near-black or near-white, whichever reads better on top of `self`.
    pub fn contrasting_text(self) -> Self {
        const DARK_TEXT: Color = Color::rgb(18, 18, 20);
        const LIGHT_TEXT: Color = Color::rgb(245, 245, 248);

        // White still reads well on a strong blue, where black looks heavy.
        const LIGHT_BACKGROUND_THRESHOLD: f32 = 0.35;

        if self.luminance() > LIGHT_BACKGROUND_THRESHOLD {
            DARK_TEXT
        } else {
            LIGHT_TEXT
        }
    }

    /// The colour packed as `0xAABBGGRR`, the byte order GPU vertex formats read as RGBA.
    pub const fn to_packed(self) -> u32 {
        (self.r as u32) | ((self.g as u32) << 8) | ((self.b as u32) << 16) | ((self.a as u32) << 24)
    }

    /// The red, green, blue and alpha channels from 0 to 1.
    pub(crate) fn to_floats(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a].map(|channel| f32::from(channel) / 255.0)
    }

    /// Parses `#RRGGBB` or `#RRGGBBAA`, with or without the leading `#`.
    pub fn from_hex(text: &str) -> Option<Self> {
        let digits = text.strip_prefix('#').unwrap_or(text);
        let channel = |index: usize| u8::from_str_radix(digits.get(index..index + 2)?, 16).ok();

        match digits.len() {
            6 => Some(Self::rgb(channel(0)?, channel(2)?, channel(4)?)),
            8 => Some(Self::rgba(
                channel(0)?,
                channel(2)?,
                channel(4)?,
                channel(6)?,
            )),
            _ => None,
        }
    }
}

/// Converts an amount from 0 to 1 into an alpha byte, rounding to nearest.
pub(crate) fn to_alpha(amount: f32) -> u8 {
    (amount.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faded_multiplies_alpha() {
        let color = Color::rgba(10, 20, 30, 200);

        assert_eq!(color.faded(255), color);
        assert_eq!(color.faded(0).a, 0);
        assert_eq!(color.faded(128).a, 100);
    }

    #[test]
    fn mix_is_opaque_and_mix_with_alpha_is_not() {
        let from = Color::rgba(0, 0, 0, 0);
        let to = Color::rgba(200, 100, 50, 200);

        assert_eq!(from.mix(to, 0.5), Color::rgb(100, 50, 25));
        assert_eq!(from.mix_with_alpha(to, 0.5), Color::rgba(100, 50, 25, 100));
    }

    #[test]
    fn contrasting_text_picks_the_readable_shade() {
        assert_eq!(Color::WHITE.contrasting_text(), Color::rgb(18, 18, 20));
        assert_eq!(Color::BLACK.contrasting_text(), Color::rgb(245, 245, 248));
    }

    #[test]
    fn packs_in_rgba_byte_order() {
        assert_eq!(Color::rgba(0x11, 0x22, 0x33, 0x44).to_packed(), 0x4433_2211);
    }

    #[test]
    fn parses_hex() {
        assert_eq!(Color::from_hex("#b0b2f8"), Some(Color::rgb(176, 178, 248)));
        assert_eq!(Color::from_hex("00000080"), Some(Color::rgba(0, 0, 0, 128)));
        assert_eq!(Color::from_hex("#12345"), None);
        assert_eq!(Color::from_hex("#zz0000"), None);
    }

    #[test]
    fn to_alpha_rounds_and_clamps() {
        assert_eq!(to_alpha(-1.0), 0);
        assert_eq!(to_alpha(0.5), 128);
        assert_eq!(to_alpha(2.0), 255);
    }
}
