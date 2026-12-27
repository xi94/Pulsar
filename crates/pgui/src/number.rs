//! The numbers that sliders and steppers change, and the ranges they stay in.

use std::fmt::Debug;
use std::ops::{Range, RangeInclusive};

/// A number that a [`Slider`](crate::widgets::Slider) or a [`Stepper`](crate::widgets::Stepper) can
/// change: any of Rust's integers, `f32` and `f64`.
///
/// Controls calculate in `f64`, so integers beyond 2⁵³ are rounded.
pub trait Number: Debug + Copy + PartialEq + sealed::Sealed {
    /// Whether this is a type of integer.
    const IS_WHOLE: bool;

    /// The number as a fraction.
    fn to_f64(self) -> f64;

    /// The number closest to `value`.
    fn from_f64(value: f64) -> Self;
}

/// A range of numbers, such as `0..120`, `1..=10` or `0.0..=1.0`. Its numbers can be of another type
/// than the one that is changed.
///
/// As everywhere in Rust, `0..120` ends at 119 and `0..=120` at 120. Fractions have no last number
/// before the end, so `0.0..1.0` goes all the way to 1.
pub trait NumberRange: sealed::Sealed {
    /// The first and the last number of the range.
    fn bounds(self) -> Bounds;
}

/// The first and the last number of a [`NumberRange`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    /// The first number.
    pub low: f64,

    /// The last number, which is never below the first.
    pub high: f64,

    /// Whether the range counts in whole numbers.
    pub is_whole: bool,
}

impl Bounds {
    fn new(low: f64, high: f64, is_whole: bool) -> Self {
        Self {
            low,
            high: high.max(low),
            is_whole,
        }
    }

    /// The length of the range, which is never zero.
    pub(crate) fn span(self) -> f64 {
        (self.high - self.low).max(f64::EPSILON)
    }
}

impl<N: Number> NumberRange for RangeInclusive<N> {
    fn bounds(self) -> Bounds {
        Bounds::new(self.start().to_f64(), self.end().to_f64(), N::IS_WHOLE)
    }
}

impl<N: Number> NumberRange for Range<N> {
    fn bounds(self) -> Bounds {
        let end = self.end.to_f64();
        let last = if N::IS_WHOLE { end - 1.0 } else { end };

        Bounds::new(self.start.to_f64(), last, N::IS_WHOLE)
    }
}

mod sealed {
    /// Keeps other crates from adding numbers, so that the traits can still change.
    pub trait Sealed {}

    impl<N: super::Number> Sealed for std::ops::Range<N> {}
    impl<N: super::Number> Sealed for std::ops::RangeInclusive<N> {}
}

macro_rules! impl_number {
    ($is_whole:literal, $adjusted:expr, $($number:ty),+) => {
        $(
            impl sealed::Sealed for $number {}

            #[allow(clippy::cast_lossless, reason = "not all of them fit in f64")]
            impl Number for $number {
                const IS_WHOLE: bool = $is_whole;

                fn to_f64(self) -> f64 {
                    self as f64
                }

                fn from_f64(value: f64) -> Self {
                    $adjusted(value) as Self
                }
            }
        )+
    };
}

impl_number!(
    true,
    f64::round,
    i8,
    i16,
    i32,
    i64,
    isize,
    u8,
    u16,
    u32,
    u64,
    usize
);
impl_number!(false, std::convert::identity, f32, f64);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_range_ends_where_rust_says_it_does() {
        assert_eq!((0..120).bounds(), Bounds::new(0.0, 119.0, true));
        assert_eq!((0..=120).bounds(), Bounds::new(0.0, 120.0, true));
        assert_eq!((0.0..1.5).bounds(), Bounds::new(0.0, 1.5, false));
    }

    #[test]
    fn an_empty_range_has_one_number() {
        let bounds = (3..3).bounds();
        assert_eq!((bounds.low, bounds.high), (3.0, 3.0));
    }

    #[test]
    fn integers_round_and_stay_within_their_type() {
        assert_eq!(u8::from_f64(41.6), 42);
        assert_eq!(u8::from_f64(-5.0), 0);
        assert_eq!(u8::from_f64(1000.0), u8::MAX);
    }
}
