//! The text caret's motion.
//!
//! The caret glides to its new spot like a spring that never swings past it. It keeps its speed
//! from one letter to the next, so fast typing moves it in one flow. Its tail follows behind, and
//! the stretch between them is drawn as a fading ribbon. When the focus goes straight from one field to another, the caret
//! flies over from the old one. In every other case it starts where it belongs.
//!
//! All of it keeps its own pace at every animation speed, so that typing always feels the same.

use crate::animation::SETTLED_PIXELS;
use crate::ui::{Context, Id, Layer};
use crate::{Color, Rect, Vec2};

/// The pull on the caret. It is there after about a tenth of a second.
const HEAD_PULL: f32 = 66.0;

/// The pull on the tail with the shortest trail and with the longest one.
const TAIL_PULL_SHORT: f32 = 34.1;
const TAIL_PULL_LONG: f32 = 8.58;

/// A frame after an idle wait carries the whole wait, which would finish a glide in one jump.
const MAX_STEP: f32 = 0.1;

/// The motion of the caret towards its target. Positions are relative to the field's text area, so
/// moving the field does not animate the caret.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct CaretMotion {
    pub head: Vec2,
    head_speed: Vec2,

    tail: Vec2,
    tail_speed: Vec2,

    pub target: Vec2,
}

/// The last position of the caret in the focused field, in window coordinates.
#[derive(Debug, Clone, Copy)]
struct LastCaret {
    position: Vec2,
    layer: Layer,
    frame: u64,
}

fn last_caret_id() -> Id {
    Id::ROOT.with("pgui.last_caret")
}

impl CaretMotion {
    /// A caret that rests at `target`.
    pub(super) fn at(target: Vec2) -> Self {
        Self {
            head: target,
            head_speed: Vec2::ZERO,
            tail: target,
            tail_speed: Vec2::ZERO,
            target,
        }
    }

    /// The caret of a field that just took the focus. `origin` is the top left of its text area.
    ///
    /// It comes from the field that had the focus until now, if that one is in the same `layer`. A
    /// caret that crossed over into a popup would seem to come from nowhere.
    pub(super) fn entering(ctx: &Context, target: Vec2, origin: Vec2, layer: Layer) -> Self {
        let trails = ctx.style().caret.trail > 0.0;
        let frame = ctx.memory().frame();

        let start = ctx
            .memory()
            .get::<LastCaret>(last_caret_id())
            .filter(|last| trails && last.layer == layer && last.frame + 1 >= frame)
            .map_or(target, |last| last.position - origin);

        Self {
            target,
            ..Self::at(start)
        }
    }

    /// Remembers where the caret is, for the field that takes the focus next.
    pub(super) fn remember(&self, ctx: &mut Context, origin: Vec2, layer: Layer) {
        let last = LastCaret {
            position: origin + self.head,
            layer,
            frame: ctx.memory().frame(),
        };

        ctx.memory_mut().insert(last_caret_id(), last);
    }

    /// Moves the caret one frame closer to `target`.
    pub(super) fn advance(&mut self, ctx: &Context, target: Vec2) {
        self.target = target;
        self.head = follow(ctx, self.head, &mut self.head_speed, target, HEAD_PULL);

        let trail = ctx.style().caret.trail.clamp(0.0, 1.0);
        if trail > 0.0 {
            let pull = TAIL_PULL_SHORT * (TAIL_PULL_LONG / TAIL_PULL_SHORT).powf(trail);
            self.tail = follow(ctx, self.tail, &mut self.tail_speed, target, pull);
        } else {
            self.tail = self.head;
            self.tail_speed = self.head_speed;
        }
    }

    /// The outline of the ribbon between the caret and its tail, or nothing while they are
    /// together.
    ///
    /// It is the hull around the caret and a shrunken copy of it at the tail. The caret is the
    /// hull's front edge, so nothing pokes out of it whichever way the caret moves.
    pub(super) fn trail(&self, origin: Vec2, size: Vec2, color: Color, strength: f32) -> Trail {
        const MIN_LENGTH: f32 = 0.5;
        const TAIL_SCALE: f32 = 0.45;
        const FAINT_ALPHA: (f32, f32) = (30.0, 80.0);

        let head = rect_at(origin + self.head, size);
        let tail = rect_at(origin + self.tail, size).scale_from_center(TAIL_SCALE);

        if head.center().distance(tail.center()) <= MIN_LENGTH {
            return Trail::default();
        }

        let (weakest, strongest) = FAINT_ALPHA;
        let alpha = weakest + (strongest - weakest) * strength.clamp(0.0, 1.0);
        let faint = color.faded(alpha as u8);

        let mut corners = Vec::with_capacity(8);
        corners.extend(corners_of(head).map(|corner| (corner, color)));
        corners.extend(corners_of(tail).map(|corner| (corner, faint)));

        let (points, colors) = convex_hull(corners).into_iter().unzip();
        Trail { points, colors }
    }
}

/// A convex shape with a colour per corner.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Trail {
    pub points: Vec<Vec2>,
    pub colors: Vec<Color>,
}

/// Moves a point one frame closer to `to`, and its `speed` along with it.
fn follow(ctx: &Context, from: Vec2, speed: &mut Vec2, to: Vec2, pull: f32) -> Vec2 {
    /// Stops at the target without swinging past it.
    const DAMPING: f32 = 1.0;

    let delta = ctx.input().delta_seconds.min(MAX_STEP);

    ctx.animator().at_default_speed(|animator| {
        let axis = |from, speed: &mut f32, to| {
            animator.spring_toward(from, speed, to, pull * pull, DAMPING, delta, SETTLED_PIXELS)
        };

        Vec2::new(
            axis(from.x, &mut speed.x, to.x),
            axis(from.y, &mut speed.y, to.y),
        )
    })
}

fn rect_at(position: Vec2, size: Vec2) -> Rect {
    Rect::new(position.x, position.y, size.x, size.y)
}

fn corners_of(rect: Rect) -> [Vec2; 4] {
    [
        rect.origin(),
        Vec2::new(rect.right(), rect.y),
        Vec2::new(rect.right(), rect.bottom()),
        Vec2::new(rect.x, rect.bottom()),
    ]
}

/// The outline around a set of coloured points, by Andrew's monotone chain.
fn convex_hull(mut points: Vec<(Vec2, Color)>) -> Vec<(Vec2, Color)> {
    points.sort_by(|(a, _), (b, _)| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));

    let mut hull = half_hull(points.iter().copied());
    let upper = half_hull(points.iter().rev().copied());

    hull.extend(upper);
    hull
}

/// One side of the hull, without its last point, which starts the other side.
fn half_hull(points: impl Iterator<Item = (Vec2, Color)>) -> Vec<(Vec2, Color)> {
    let mut side: Vec<(Vec2, Color)> = Vec::new();

    for point in points {
        while let [.., (a, _), (b, _)] = side.as_slice()
            && turn(*a, *b, point.0) <= 0.0
        {
            side.pop();
        }

        side.push(point);
    }

    side.pop();
    side
}

/// Positive when going from `a` over `b` to `c` turns one way, negative for the other.
fn turn(a: Vec2, b: Vec2, c: Vec2) -> f32 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn colored(points: &[(f32, f32)]) -> Vec<(Vec2, Color)> {
        points
            .iter()
            .map(|&(x, y)| (Vec2::new(x, y), Color::WHITE))
            .collect()
    }

    #[test]
    fn the_hull_drops_points_inside_it() {
        let square = colored(&[(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0), (2.0, 2.0)]);
        let hull = convex_hull(square);

        assert_eq!(hull.len(), 4);
        assert!(!hull.iter().any(|(point, _)| *point == Vec2::new(2.0, 2.0)));
    }

    #[test]
    fn a_resting_caret_has_no_trail() {
        let place = Vec2::new(10.0, 0.0);
        let resting = CaretMotion::at(place);
        let moving = CaretMotion {
            tail: Vec2::new(60.0, 0.0),
            ..resting
        };

        let size = Vec2::new(1.5, 18.0);

        assert_eq!(
            resting
                .trail(Vec2::ZERO, size, Color::WHITE, 0.5)
                .points
                .len(),
            0
        );

        assert!(
            moving
                .trail(Vec2::ZERO, size, Color::WHITE, 0.5)
                .points
                .len()
                >= 4
        );
    }
}
