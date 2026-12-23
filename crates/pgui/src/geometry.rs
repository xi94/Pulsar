//! Points, rectangles and corner radii in logical pixels.
//!
//! Every coordinate in the toolkit is a logical pixel: one unit is one pixel at 100% display scaling.
//! The renderer multiplies by the window's scale factor at the very end, so layout code never needs to
//! know which monitor it is on.

use std::ops::{Add, AddAssign, Mul, Sub};

/// A point or offset in logical pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Vec2 {
    /// Horizontal position, growing to the right.
    pub x: f32,

    /// Vertical position, growing downwards.
    pub y: f32,
}

impl Vec2 {
    /// The origin.
    pub const ZERO: Self = Self::new(0.0, 0.0);

    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn length(self) -> f32 {
        self.x.hypot(self.y)
    }

    pub fn distance(self, other: Self) -> f32 {
        (other - self).length()
    }
}

impl Add for Vec2 {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y)
    }
}

impl AddAssign for Vec2 {
    fn add_assign(&mut self, other: Self) {
        *self = *self + other;
    }
}

impl Sub for Vec2 {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y)
    }
}

impl Mul<f32> for Vec2 {
    type Output = Self;

    fn mul(self, factor: f32) -> Self {
        Self::new(self.x * factor, self.y * factor)
    }
}

/// An axis-aligned rectangle given by its top-left corner and its size.
///
/// A rectangle contains the points on its left and top edges but not those on its right and bottom
/// edges, so rectangles laid side by side never both claim the pixel between them.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,

    /// Width, never negative for rectangles produced by this module.
    pub w: f32,

    /// Height, never negative for rectangles produced by this module.
    pub h: f32,
}

impl Rect {
    /// The empty rectangle at the origin.
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0, 0.0);

    /// Creates a rectangle from its top-left corner and size.
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    /// Creates a rectangle covering `size` from the origin.
    pub const fn from_size(size: Vec2) -> Self {
        Self::new(0.0, 0.0, size.x, size.y)
    }

    /// Creates the rectangle spanning two opposite corners.
    pub fn from_corners(top_left: Vec2, bottom_right: Vec2) -> Self {
        Self::new(
            top_left.x,
            top_left.y,
            (bottom_right.x - top_left.x).max(0.0),
            (bottom_right.y - top_left.y).max(0.0),
        )
    }

    pub fn right(self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(self) -> f32 {
        self.y + self.h
    }

    pub fn origin(self) -> Vec2 {
        Vec2::new(self.x, self.y)
    }

    /// The width and height as a vector.
    pub fn size(self) -> Vec2 {
        Vec2::new(self.w, self.h)
    }

    pub fn center(self) -> Vec2 {
        Vec2::new(self.x + self.w * 0.5, self.y + self.h * 0.5)
    }

    /// Whether the rectangle covers no area.
    pub fn is_empty(self) -> bool {
        self.w <= 0.0 || self.h <= 0.0
    }

    /// Whether `point` lies inside, counting the top and left edges but not the bottom and right.
    pub fn contains(self, point: Vec2) -> bool {
        point.x >= self.x && point.x < self.right() && point.y >= self.y && point.y < self.bottom()
    }

    /// Whether the two rectangles share some vertical span.
    pub fn overlaps_vertically(self, other: Self) -> bool {
        self.bottom() > other.y && self.y < other.bottom()
    }

    /// Whether the two rectangles share some area.
    pub fn overlaps(self, other: Self) -> bool {
        self.overlaps_vertically(other) && self.right() > other.x && self.x < other.right()
    }

    /// Shrinks the rectangle by `horizontal` on the left and right and `vertical` on the top and bottom.
    ///
    /// Negative amounts grow it. The size never goes below zero.
    pub fn inset_xy(self, horizontal: f32, vertical: f32) -> Self {
        Self::new(
            self.x + horizontal,
            self.y + vertical,
            (self.w - horizontal * 2.0).max(0.0),
            (self.h - vertical * 2.0).max(0.0),
        )
    }

    /// Shrinks the rectangle by `amount` on every side.
    pub fn inset(self, amount: f32) -> Self {
        self.inset_xy(amount, amount)
    }

    /// Grows the rectangle by `amount` on every side.
    pub fn outset(self, amount: f32) -> Self {
        self.inset(-amount)
    }

    /// The area both rectangles cover, empty when they do not overlap.
    pub fn intersect(self, other: Self) -> Self {
        let left = self.x.max(other.x);
        let top = self.y.max(other.y);

        Self::new(
            left,
            top,
            (self.right().min(other.right()) - left).max(0.0),
            (self.bottom().min(other.bottom()) - top).max(0.0),
        )
    }

    /// The smallest rectangle covering both. An empty rectangle (zero width and height) adds nothing.
    pub fn union(self, other: Self) -> Self {
        if self.w <= 0.0 && self.h <= 0.0 {
            return other;
        }

        if other.w <= 0.0 && other.h <= 0.0 {
            return self;
        }

        Self::from_corners(
            Vec2::new(self.x.min(other.x), self.y.min(other.y)),
            Vec2::new(
                self.right().max(other.right()),
                self.bottom().max(other.bottom()),
            ),
        )
    }

    /// A rectangle with the same top-left corner and a new size.
    pub fn with_size(self, width: f32, height: f32) -> Self {
        Self::new(self.x, self.y, width, height)
    }

    /// The rectangle moved by `offset`.
    #[must_use]
    pub fn translate(self, offset: Vec2) -> Self {
        Self::new(self.x + offset.x, self.y + offset.y, self.w, self.h)
    }

    pub fn scale_from_center(self, scale: f32) -> Self {
        self.inset_xy(self.w * (1.0 - scale) * 0.5, self.h * (1.0 - scale) * 0.5)
    }

    /// A rectangle of the given size centred inside this one.
    pub fn centered(self, width: f32, height: f32) -> Self {
        Self::new(
            self.x + (self.w - width) * 0.5,
            self.y + (self.h - height) * 0.5,
            width,
            height,
        )
    }

    /// Cuts a strip of up to `amount` off the top and returns it, leaving the rest in `self`.
    pub fn split_top(&mut self, amount: f32) -> Self {
        let taken = amount.min(self.h);
        let strip = Self::new(self.x, self.y, self.w, taken);
        self.y += taken;
        self.h -= taken;

        strip
    }

    /// Cuts a strip of up to `amount` off the bottom and returns it, leaving the rest in `self`.
    pub fn split_bottom(&mut self, amount: f32) -> Self {
        let taken = amount.min(self.h);
        self.h -= taken;

        Self::new(self.x, self.y + self.h, self.w, taken)
    }

    /// Cuts a strip of up to `amount` off the left and returns it, leaving the rest in `self`.
    pub fn split_left(&mut self, amount: f32) -> Self {
        let taken = amount.min(self.w);
        let strip = Self::new(self.x, self.y, taken, self.h);
        self.x += taken;
        self.w -= taken;

        strip
    }

    /// Cuts a strip of up to `amount` off the right and returns it, leaving the rest in `self`.
    pub fn split_right(&mut self, amount: f32) -> Self {
        let taken = amount.min(self.w);
        self.w -= taken;

        Self::new(self.x + self.w, self.y, taken, self.h)
    }
}

/// The radius of each corner of a rounded rectangle, clockwise from the top left.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CornerRadii {
    /// Radius of the top-left corner.
    pub top_left: f32,

    /// Radius of the top-right corner.
    pub top_right: f32,

    /// Radius of the bottom-right corner.
    pub bottom_right: f32,

    /// Radius of the bottom-left corner.
    pub bottom_left: f32,
}

impl CornerRadii {
    pub const SQUARE: Self = Self::all(0.0);

    pub const fn all(radius: f32) -> Self {
        Self {
            top_left: radius,
            top_right: radius,
            bottom_right: radius,
            bottom_left: radius,
        }
    }

    /// Each corner's radius, clockwise from the top left.
    pub const fn new(top_left: f32, top_right: f32, bottom_right: f32, bottom_left: f32) -> Self {
        Self {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        }
    }

    pub fn is_square(self) -> bool {
        self.top_left <= 0.0
            && self.top_right <= 0.0
            && self.bottom_right <= 0.0
            && self.bottom_left <= 0.0
    }

    /// Every radius multiplied by `factor`.
    pub fn scaled(self, factor: f32) -> Self {
        Self::new(
            self.top_left * factor,
            self.top_right * factor,
            self.bottom_right * factor,
            self.bottom_left * factor,
        )
    }

    /// Every radius reduced by `amount`, stopping at zero. Used for the inside of a border.
    pub fn shrunk(self, amount: f32) -> Self {
        Self::new(
            (self.top_left - amount).max(0.0),
            (self.top_right - amount).max(0.0),
            (self.bottom_right - amount).max(0.0),
            (self.bottom_left - amount).max(0.0),
        )
    }

    /// The radii as an array, clockwise from the top left.
    pub fn to_array(self) -> [f32; 4] {
        [
            self.top_left,
            self.top_right,
            self.bottom_right,
            self.bottom_left,
        ]
    }
}

/// Values that can be blended linearly between two endpoints.
pub trait Lerp: Copy {
    /// The value `amount` of the way from `self` to `to`. 0 gives `self` and 1 gives `to`.
    #[must_use]
    fn lerp(self, to: Self, amount: f32) -> Self;
}

impl Lerp for f32 {
    fn lerp(self, to: Self, amount: f32) -> Self {
        self + (to - self) * amount
    }
}

impl Lerp for Vec2 {
    fn lerp(self, to: Self, amount: f32) -> Self {
        Self::new(self.x.lerp(to.x, amount), self.y.lerp(to.y, amount))
    }
}

impl Lerp for Rect {
    fn lerp(self, to: Self, amount: f32) -> Self {
        Self::new(
            self.x.lerp(to.x, amount),
            self.y.lerp(to.y, amount),
            self.w.lerp(to.w, amount),
            self.h.lerp(to.h, amount),
        )
    }
}

/// The value `amount` of the way from `from` to `to`.
pub(crate) fn lerp<T: Lerp>(from: T, to: T, amount: f32) -> T {
    from.lerp(to, amount)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contains_includes_top_left_edges_only() {
        let rect = Rect::new(10.0, 10.0, 20.0, 20.0);

        assert!(rect.contains(Vec2::new(10.0, 10.0)));
        assert!(rect.contains(Vec2::new(29.9, 29.9)));
        assert!(!rect.contains(Vec2::new(30.0, 15.0)));
        assert!(!rect.contains(Vec2::new(15.0, 30.0)));
    }

    #[test]
    fn inset_never_produces_negative_size() {
        let rect = Rect::new(0.0, 0.0, 10.0, 4.0).inset(3.0);
        assert_eq!(rect, Rect::new(3.0, 3.0, 4.0, 0.0));
    }

    #[test]
    fn intersect_of_disjoint_rectangles_is_empty() {
        let a = Rect::new(0.0, 0.0, 10.0, 10.0);
        let b = Rect::new(20.0, 20.0, 5.0, 5.0);

        assert!(a.intersect(b).is_empty());
        assert_eq!(
            a.intersect(Rect::new(5.0, 5.0, 10.0, 10.0)),
            Rect::new(5.0, 5.0, 5.0, 5.0)
        );
    }

    #[test]
    fn splits_take_strips_and_keep_the_rest() {
        let mut rect = Rect::new(0.0, 0.0, 100.0, 50.0);

        assert_eq!(rect.split_top(10.0), Rect::new(0.0, 0.0, 100.0, 10.0));
        assert_eq!(rect.split_left(30.0), Rect::new(0.0, 10.0, 30.0, 40.0));
        assert_eq!(rect.split_right(20.0), Rect::new(80.0, 10.0, 20.0, 40.0));
        assert_eq!(rect.split_bottom(100.0), Rect::new(30.0, 10.0, 50.0, 40.0));
        assert!(rect.is_empty());
    }

    #[test]
    fn scale_from_center_keeps_the_center() {
        let rect = Rect::new(0.0, 0.0, 100.0, 40.0);
        let scaled = rect.scale_from_center(0.5);

        assert_eq!(scaled.center(), rect.center());
        assert_eq!(scaled.size(), Vec2::new(50.0, 20.0));
    }

    #[test]
    fn lerp_blends_every_component() {
        let from = Rect::new(0.0, 0.0, 10.0, 10.0);
        let to = Rect::new(10.0, 20.0, 30.0, 40.0);

        assert_eq!(lerp(from, to, 0.5), Rect::new(5.0, 10.0, 20.0, 25.0));
    }
}
