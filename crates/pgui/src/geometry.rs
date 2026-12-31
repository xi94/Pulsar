//! Points, rectangles, margins and corner radii in logical pixels.
//!
//! Every coordinate in the toolkit is a logical pixel: one unit is one pixel at 100% display
//! scaling. The renderer multiplies by the window's scale factor at the very end, so layout code
//! never needs to know which monitor it is on.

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

    /// A point or a size.
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    /// The distance from the origin.
    pub fn length(self) -> f32 {
        self.x.hypot(self.y)
    }

    /// The distance to `other`.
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
    /// The left edge.
    pub x: f32,

    /// The top edge.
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

    /// The right edge, the first position that is no longer inside.
    pub fn right(self) -> f32 {
        self.x + self.w
    }

    /// The bottom edge, the first position that is no longer inside.
    pub fn bottom(self) -> f32 {
        self.y + self.h
    }

    /// The top-left corner.
    pub fn origin(self) -> Vec2 {
        Vec2::new(self.x, self.y)
    }

    /// The width and height as a vector.
    pub fn size(self) -> Vec2 {
        Vec2::new(self.w, self.h)
    }

    /// The point in the middle.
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

    /// Shrinks the rectangle by `horizontal` on the left and right and `vertical` on the top and
    /// bottom.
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

    /// The smallest rectangle covering both. An empty rectangle (zero width and height) adds
    /// nothing.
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

    /// The rectangle made `scale` times as large, with its middle where it was.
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

/// Space around the four sides of something.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[expect(
    missing_docs,
    reason = "each is the space on the side it is named after"
)]
pub struct Margin {
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
}

impl Margin {
    /// The same margin on every side.
    pub const fn same(amount: f32) -> Self {
        Self {
            left: amount,
            right: amount,
            top: amount,
            bottom: amount,
        }
    }

    /// `x` on the left and right, `y` on the top and bottom.
    pub const fn symmetric(x: f32, y: f32) -> Self {
        Self {
            left: x,
            right: x,
            top: y,
            bottom: y,
        }
    }

    /// The left and the right margin together.
    pub fn horizontal(self) -> f32 {
        self.left + self.right
    }

    /// The top and the bottom margin together.
    pub fn vertical(self) -> f32 {
        self.top + self.bottom
    }

    /// `rect` shrunk by the margin.
    pub fn shrink(self, rect: Rect) -> Rect {
        Rect::new(
            rect.x + self.left,
            rect.y + self.top,
            (rect.w - self.horizontal()).max(0.0),
            (rect.h - self.vertical()).max(0.0),
        )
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
    /// No rounding at all.
    pub const SQUARE: Self = Self::all(0.0);

    /// The same radius for every corner.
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

    /// The radii for `part` of something that has these radii and fills `whole`. Only the corners
    /// they share stay round.
    ///
    /// ```
    /// use pgui::{CornerRadii, Rect};
    ///
    /// let card = Rect::new(0.0, 0.0, 200.0, 100.0);
    /// let heading = Rect::new(0.0, 0.0, 200.0, 30.0);
    ///
    /// let radii = CornerRadii::all(8.0).for_part(heading, card);
    /// assert_eq!(radii, CornerRadii::new(8.0, 8.0, 0.0, 0.0));
    /// ```
    #[must_use]
    pub fn for_part(self, part: Rect, whole: Rect) -> Self {
        const TOLERANCE: f32 = 0.5;

        let meets = |own: f32, edge: f32| (own - edge).abs() <= TOLERANCE;
        let (left, right) = (meets(part.x, whole.x), meets(part.right(), whole.right()));
        let (top, bottom) = (meets(part.y, whole.y), meets(part.bottom(), whole.bottom()));
        let kept = |is_shared: bool, radius: f32| if is_shared { radius } else { 0.0 };

        Self {
            top_left: kept(top && left, self.top_left),
            top_right: kept(top && right, self.top_right),
            bottom_right: kept(bottom && right, self.bottom_right),
            bottom_left: kept(bottom && left, self.bottom_left),
        }
    }

    /// The radii of a line this far around something that has these. Sharp corners stay sharp.
    #[must_use]
    pub fn outset(self, distance: f32) -> Self {
        let around = |radius: f32| {
            if radius > 0.0 { radius + distance } else { 0.0 }
        };

        Self {
            top_left: around(self.top_left),
            top_right: around(self.top_right),
            bottom_right: around(self.bottom_right),
            bottom_left: around(self.bottom_left),
        }
    }

    /// Whether no corner is rounded.
    pub fn is_square(self) -> bool {
        self.top_left <= 0.0
            && self.top_right <= 0.0
            && self.bottom_right <= 0.0
            && self.bottom_left <= 0.0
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

/// Splits `room` among parts that need these widths. The shares are equal, unless that is too little
/// for one of them. Then every part gets what it needs and an equal share of the rest.
pub(crate) fn fair_shares(needs: &[f32], room: f32) -> Vec<f32> {
    let count = needs.len().max(1) as f32;
    let widest = needs.iter().copied().fold(0.0, f32::max);

    if widest * count <= room {
        return vec![room / count; needs.len()];
    }

    let rest = room - needs.iter().sum::<f32>();
    needs.iter().map(|need| need + rest / count).collect()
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
    fn only_the_corners_a_part_shares_stay_round() {
        let whole = Rect::new(10.0, 10.0, 100.0, 60.0);
        let radii = CornerRadii::new(1.0, 2.0, 3.0, 4.0);

        let right_half = Rect::new(60.0, 10.0, 50.0, 60.0);
        let middle = Rect::new(10.0, 30.0, 100.0, 20.0);

        assert_eq!(radii.for_part(whole, whole), radii);
        assert_eq!(
            radii.for_part(right_half, whole),
            CornerRadii::new(0.0, 2.0, 3.0, 0.0)
        );

        assert!(radii.for_part(middle, whole).is_square());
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

    #[test]
    fn a_part_gets_more_than_an_equal_share_when_it_needs_that() {
        const ROOM: f32 = 290.0;

        assert_eq!(fair_shares(&[90.0, 120.0], ROOM), [145.0, 145.0]);
        assert_eq!(fair_shares(&[70.0, 180.0], ROOM), [90.0, 200.0]);
        assert_eq!(fair_shares(&[250.0, 240.0], ROOM), [150.0, 140.0]);
    }
}
