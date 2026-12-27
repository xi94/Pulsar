//! Frame-rate independent animation and the redraw scheduling that keeps an idle window at zero
//! CPU.
//!
//! The toolkit only renders when something changes. Every easing function on [`Animator`] reports
//! back whether it is still moving. While anything is moving the event loop renders the next frame
//! straight away, and once everything has settled it sleeps until the next input event or timer.

mod glide;

pub(crate) use glide::Glide;

use std::cell::Cell;
use std::time::Duration;

/// The duration of every change with a set length, such as a page that comes in.
///
/// One pace makes the interface feel like one thing. Only what people are meant to watch may be
/// slower, such as a banner that fades into the next one.
pub(crate) const STANDARD_SECONDS: f32 = 0.15;

/// The pace of [`STANDARD_SECONDS`] for changes that can turn around at any moment, such as a hover
/// fade. After that time, 98 percent of the way is done.
pub(crate) const STANDARD_RATE: f32 = 27.0;

/// The longest step a timed entrance takes. A frame after an idle wait carries the whole wait,
/// which would skip most of the movement.
pub(crate) const MAX_ENTRANCE_STEP: f32 = 1.0 / 30.0;

/// The distance from its target at which an eased amount (a value from 0 to 1) snaps onto it.
pub(crate) const SETTLED_AMOUNT: f32 = 0.002;

/// The distance from its target at which an eased position snaps onto it, in logical pixels.
pub(crate) const SETTLED_PIXELS: f32 = 0.25;

/// The frame time assumed for the first frame after a pause. With the whole pause as its frame
/// time, an animation that starts there would skip most of its way.
pub(crate) const RESUME_FRAME: Duration = Duration::from_micros(16_667);

/// The longest step the spring integrator takes. Larger frame deltas are split into steps this long
/// so a slow frame cannot make a stiff spring explode.
const MAX_SPRING_STEP: f32 = 1.0 / 240.0;

/// Drives every animation in a window and decides how long the event loop may sleep.
///
/// The animator is shared by reference with everything that animates. Requests for another frame
/// are recorded through interior mutability, so drawing code that only holds `&Animator` can still
/// keep an animation running.
#[derive(Debug)]
pub struct Animator {
    enabled: Cell<bool>,
    speed: Cell<f32>,
    frame_requested: Cell<bool>,
    wake_after: Cell<Option<Duration>>,
}

impl Default for Animator {
    fn default() -> Self {
        Self {
            enabled: Cell::new(true),
            speed: Cell::new(1.0),
            frame_requested: Cell::new(false),
            wake_after: Cell::new(None),
        }
    }
}

impl Animator {
    /// Turns animation on or off. While off, every easing function jumps straight to its target.
    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.set(enabled);
    }

    /// Whether animations play.
    pub fn is_enabled(&self) -> bool {
        self.enabled.get()
    }

    /// Sets the user's speed multiplier, where 1.0 is the default pace.
    pub fn set_speed(&self, speed: f32) {
        self.speed.set(speed.max(0.0));
    }

    /// Runs `animate` at the default pace, whatever speed the user chose.
    ///
    /// It is for what follows the user's hands, such as the caret, where a slow animation would
    /// feel like a slow application. Turning animation off still applies.
    pub(crate) fn at_default_speed<R>(&self, animate: impl FnOnce(&Self) -> R) -> R {
        let chosen = self.speed.replace(1.0);
        let result = animate(self);
        self.speed.set(chosen);

        result
    }

    /// Moves `value` towards `target` exponentially at `rate` per second.
    ///
    /// The value snaps onto the target once it is within `settle_distance`. See [`SETTLED_AMOUNT`]
    /// and [`SETTLED_PIXELS`] for the usual choices. Requests another frame while it is still
    /// moving.
    pub fn ease_toward_within(
        &self,
        value: f32,
        target: f32,
        rate: f32,
        delta_seconds: f32,
        settle_distance: f32,
    ) -> f32 {
        if !self.is_enabled() {
            return target;
        }

        let eased =
            value + (target - value) * (1.0 - (-rate * self.speed.get() * delta_seconds).exp());

        if (target - eased).abs() < settle_distance {
            return target;
        }

        self.request_frame();
        eased
    }

    /// [`Animator::ease_toward_within`] for amounts between 0 and 1.
    pub fn ease_toward(&self, value: f32, target: f32, rate: f32, delta_seconds: f32) -> f32 {
        self.ease_toward_within(value, target, rate, delta_seconds, SETTLED_AMOUNT)
    }

    /// Moves `value` towards `target` as a damped spring, updating `velocity` in place.
    ///
    /// `stiffness` sets how hard the spring pulls and `damping_ratio` how quickly it stops
    /// bouncing: 1.0 is critically damped, below 1.0 overshoots.
    pub fn spring_toward(
        &self,
        value: f32,
        velocity: &mut f32,
        target: f32,
        stiffness: f32,
        damping_ratio: f32,
        delta_seconds: f32,
        settle_distance: f32,
    ) -> f32 {
        if !self.is_enabled() {
            *velocity = 0.0;
            return target;
        }

        let damping = 2.0 * damping_ratio * stiffness.sqrt();
        let mut remaining = delta_seconds * self.speed.get();
        let mut position = value;
        let mut speed = *velocity;

        while remaining > 0.0 {
            let step = remaining.min(MAX_SPRING_STEP);
            let acceleration = stiffness * (target - position) - damping * speed;

            speed += acceleration * step;
            position += speed * step;
            remaining -= step;
        }

        if (target - position).abs() < settle_distance && speed.abs() < settle_distance * 10.0 {
            *velocity = 0.0;
            return target;
        }

        *velocity = speed;
        self.request_frame();
        position
    }

    /// Moves `value` towards `target` at a constant speed that covers 0 to 1 in `duration_seconds`.
    pub fn step_toward(
        &self,
        value: f32,
        target: f32,
        duration_seconds: f32,
        delta_seconds: f32,
    ) -> f32 {
        if !self.is_enabled() || duration_seconds <= 0.0 {
            return target;
        }

        let step = delta_seconds * self.speed.get() / duration_seconds;
        let stepped = if value < target {
            (value + step).min(target)
        } else {
            (value - step).max(target)
        };

        if stepped != target {
            self.request_frame();
        }

        stepped
    }

    /// Asks for another frame as soon as possible.
    pub fn request_frame(&self) {
        self.frame_requested.set(true);
    }

    /// Asks for a frame after `delay`, for timers such as a caret blink or a toast timeout.
    ///
    /// When several delays are requested before the loop next sleeps, the shortest wins.
    pub fn request_frame_after(&self, delay: Duration) {
        let earliest = self
            .wake_after
            .get()
            .map_or(delay, |current| current.min(delay));

        self.wake_after.set(Some(earliest));
    }

    /// Whether anything has asked for an immediate frame since the last
    /// [`Animator::take_idle_wait`].
    pub fn is_frame_requested(&self) -> bool {
        self.frame_requested.get()
    }

    /// Consumes this frame's requests and returns how long the loop may sleep, at most `limit`.
    ///
    /// Zero means render again immediately.
    pub fn take_idle_wait(&self, limit: Duration) -> Duration {
        let wait = if self.frame_requested.get() {
            Duration::ZERO
        } else {
            self.wake_after
                .get()
                .map_or(limit, |after| after.min(limit))
        };

        self.frame_requested.set(false);
        self.wake_after.set(None);

        wait
    }
}

/// The easing curve the toolkit uses for movement: a fast start that settles gently onto its
/// target.
///
/// It is the cubic Bézier `(0.22, 0.9), (0.3, 1.0)`, solved for `progress` by bisection.
pub(crate) fn settle_curve(progress: f32) -> f32 {
    const FIRST: (f32, f32) = (0.22, 0.9);
    const SECOND: (f32, f32) = (0.3, 1.0);
    const SOLVE_STEPS: u32 = 24;

    if progress <= 0.0 {
        return 0.0;
    }

    if progress >= 1.0 {
        return 1.0;
    }

    let bezier = |first: f32, second: f32, along: f32| {
        let rest = 1.0 - along;
        3.0 * rest * rest * along * first
            + 3.0 * rest * along * along * second
            + along * along * along
    };

    let (mut low, mut high) = (0.0_f32, 1.0_f32);
    for _ in 0..SOLVE_STEPS {
        let middle = f32::midpoint(low, high);

        if bezier(FIRST.0, SECOND.0, middle) < progress {
            low = middle;
        } else {
            high = middle;
        }
    }

    bezier(FIRST.1, SECOND.1, f32::midpoint(low, high))
}

/// The cubic ease-out curve, `1 - (1 - t)³`.
pub(crate) fn ease_out_cubic(progress: f32) -> f32 {
    1.0 - (1.0 - progress.clamp(0.0, 1.0)).powi(3)
}

/// The smooth-step curve, slow at both ends.
pub(crate) fn ease_in_out(progress: f32) -> f32 {
    let progress = progress.clamp(0.0, 1.0);
    progress * progress * (3.0 - 2.0 * progress)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;

    #[test]
    fn ease_toward_reaches_target_and_stops_requesting_frames() {
        let animator = Animator::default();
        let mut value = 0.0;

        for _ in 0..600 {
            value = animator.ease_toward(value, 1.0, 10.0, FRAME);
        }

        let _ = animator.take_idle_wait(Duration::from_secs(1));
        value = animator.ease_toward(value, 1.0, 10.0, FRAME);

        assert_eq!(value, 1.0);
        assert!(!animator.is_frame_requested());
    }

    #[test]
    fn both_standards_take_about_as_long() {
        let animator = Animator::default();
        let eased = animator.ease_toward(0.0, 1.0, STANDARD_RATE, STANDARD_SECONDS);
        let stepped = animator.step_toward(0.0, 1.0, STANDARD_SECONDS, STANDARD_SECONDS);

        assert!(eased > 0.98);
        assert_eq!(stepped, 1.0);
    }

    #[test]
    fn disabled_animator_jumps_to_targets() {
        let animator = Animator::default();
        animator.set_enabled(false);

        assert_eq!(animator.ease_toward(0.0, 1.0, 1.0, FRAME), 1.0);
        assert_eq!(animator.step_toward(0.0, 1.0, 5.0, FRAME), 1.0);

        let mut velocity = 3.0;
        assert_eq!(
            animator.spring_toward(0.0, &mut velocity, 1.0, 100.0, 1.0, FRAME, 0.01),
            1.0
        );

        assert_eq!(velocity, 0.0);
    }

    #[test]
    fn spring_settles_on_target() {
        let animator = Animator::default();
        let (mut value, mut velocity) = (0.0, 0.0);

        for _ in 0..600 {
            value = animator.spring_toward(
                value,
                &mut velocity,
                100.0,
                300.0,
                0.8,
                FRAME,
                SETTLED_PIXELS,
            );
        }

        assert_eq!(value, 100.0);
        assert_eq!(velocity, 0.0);
    }

    #[test]
    fn step_toward_moves_linearly_and_never_overshoots() {
        let animator = Animator::default();

        let half = animator.step_toward(0.0, 1.0, 1.0, 0.5);
        assert!((half - 0.5).abs() < 1e-5);
        assert_eq!(animator.step_toward(half, 1.0, 1.0, 10.0), 1.0);
    }

    #[test]
    fn idle_wait_prefers_immediate_frames_then_the_earliest_timer() {
        let animator = Animator::default();
        let limit = Duration::from_secs(1);

        animator.request_frame_after(Duration::from_millis(500));
        animator.request_frame_after(Duration::from_millis(200));
        assert_eq!(animator.take_idle_wait(limit), Duration::from_millis(200));

        animator.request_frame_after(Duration::from_millis(200));
        animator.request_frame();
        assert_eq!(animator.take_idle_wait(limit), Duration::ZERO);

        assert_eq!(animator.take_idle_wait(limit), limit);
    }

    #[test]
    fn settle_curve_is_monotonic_from_zero_to_one() {
        let mut previous = settle_curve(0.0);
        assert_eq!(previous, 0.0);

        for step in 1..=100 {
            let next = settle_curve(step as f32 / 100.0);
            assert!(next >= previous);
            previous = next;
        }

        assert_eq!(previous, 1.0);
    }
}
