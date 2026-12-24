//! The timings of the steps of a login.

use std::time::{Duration, Instant};

/// The steps of a login, in their order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Step {
    /// Opening the Riot Client until its form can be filled in.
    StartClient,

    /// Sending the form until Riot answers.
    SignIn,

    /// Pressing Play until the game runs.
    StartGame,
}

impl Step {
    /// Every step, in order.
    pub const ALL: [Self; 3] = [Self::StartClient, Self::SignIn, Self::StartGame];

    /// The label of the step while it is in `state`.
    ///
    /// ```
    /// use riot_client::{Step, StepState};
    ///
    /// assert_eq!(Step::SignIn.label(StepState::Running), "Signing in");
    /// assert_eq!(Step::SignIn.label(StepState::Done), "Signed in");
    /// ```
    pub const fn label(self, state: StepState) -> &'static str {
        let (underway, done, not_done) = match self {
            Self::StartClient => (
                "Starting Riot Client",
                "Riot Client started",
                "Riot Client not started",
            ),
            Self::SignIn => ("Signing in", "Signed in", "Not signed in"),
            Self::StartGame => ("Starting game", "Game started", "Game not started"),
        };

        match state {
            StepState::Waiting | StepState::Running => underway,
            StepState::Done => done,
            StepState::Failed | StepState::LeftToUser => not_done,
        }
    }
}

/// The state of a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StepState {
    /// It has not started yet.
    Waiting,

    /// It is going on right now.
    Running,

    /// It worked.
    Done,

    /// It did not work, and the login ended with it.
    Failed,

    /// The login worked, but this last step is for the user to do in the client.
    LeftToUser,
}

/// A step, how far it is and how long it has taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimedStep {
    /// Which step it is.
    pub step: Step,

    /// Its state.
    pub state: StepState,

    /// Zero while the step is waiting.
    pub time: Duration,
}

/// The steps of one login with their times.
///
/// A [`Login`](crate::Login) keeps one of itself. One of your own can show what a login looks like
/// without logging in.
///
/// ```
/// use std::time::{Duration, Instant};
///
/// use riot_client::{Step, StepState, Timeline};
///
/// let start = Instant::now();
/// let mut timeline = Timeline::new(true);
/// timeline.begin(Step::StartClient, start);
/// timeline.begin(Step::SignIn, start + Duration::from_secs(4));
///
/// let steps: Vec<_> = timeline.steps(start + Duration::from_secs(5)).collect();
/// assert_eq!(steps[0].time, Duration::from_secs(4));
/// assert_eq!(steps[1].state, StepState::Running);
/// assert_eq!(steps[2].state, StepState::Waiting);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Timeline {
    starts_game: bool,
    began: [Option<Instant>; Step::ALL.len()],
    running: Option<Step>,
    finished: Option<(StepState, Instant)>,
}

impl Timeline {
    /// A login that has not started yet, with or without a step for starting the game.
    pub const fn new(starts_game: bool) -> Self {
        Self {
            starts_game,
            began: [None; Step::ALL.len()],
            running: None,
            finished: None,
        }
    }

    /// Every step in its order, as it is at `now`.
    pub fn steps(&self, now: Instant) -> impl Iterator<Item = TimedStep> {
        Step::ALL
            .into_iter()
            .filter(|&step| step != Step::StartGame || self.starts_game)
            .map(move |step| self.timed(step, now))
    }

    /// The step that the login is at, or the one it ended with. Before it starts, that is the
    /// first.
    ///
    /// ```
    /// use std::time::Instant;
    ///
    /// use riot_client::{Step, StepState, Timeline};
    ///
    /// let mut timeline = Timeline::new(true);
    /// timeline.begin(Step::SignIn, Instant::now());
    ///
    /// let current = timeline.current(Instant::now());
    /// assert_eq!(current.step.label(current.state), "Signing in");
    /// ```
    pub fn current(&self, now: Instant) -> TimedStep {
        self.timed(self.running.unwrap_or(Step::ALL[0]), now)
    }

    /// Goes on to `step`. Going on to the running one changes nothing, so a retry keeps counting.
    pub fn begin(&mut self, step: Step, now: Instant) {
        if self.running == Some(step) || self.finished.is_some() {
            return;
        }

        self.began[step as usize].get_or_insert(now);
        self.running = Some(step);
    }

    /// Stops every clock, and leaves the running step in `state`.
    pub fn finish(&mut self, state: StepState, now: Instant) {
        self.finished.get_or_insert((state, now));
    }

    fn timed(&self, step: Step, now: Instant) -> TimedStep {
        let Some(began) = self.began[step as usize] else {
            return TimedStep {
                step,
                state: StepState::Waiting,
                time: Duration::ZERO,
            };
        };

        let state = if self.running == Some(step) {
            self.finished.map_or(StepState::Running, |(state, _)| state)
        } else {
            StepState::Done
        };

        TimedStep {
            step,
            state,
            time: self.end_of(step, now).saturating_duration_since(began),
        }
    }

    /// When the step after this one began, or when everything ended.
    fn end_of(&self, step: Step, now: Instant) -> Instant {
        let later = self.began[step as usize + 1..].iter().flatten().next();
        let finished = self.finished.map(|(_, finished)| finished);

        later.copied().or(finished).unwrap_or(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The state and the seconds of every step.
    fn steps(timeline: &Timeline, now: Instant) -> Vec<(StepState, f32)> {
        timeline
            .steps(now)
            .map(|step| (step.state, step.time.as_secs_f32()))
            .collect()
    }

    fn seconds(seconds: f32) -> Duration {
        Duration::from_secs_f32(seconds)
    }

    #[test]
    fn a_finished_step_keeps_its_time_while_the_running_one_counts() {
        let start = Instant::now();
        let mut timeline = Timeline::new(true);
        timeline.begin(Step::StartClient, start);
        timeline.begin(Step::SignIn, start + seconds(6.5));

        assert_eq!(
            steps(&timeline, start + seconds(9.0)),
            [
                (StepState::Done, 6.5),
                (StepState::Running, 2.5),
                (StepState::Waiting, 0.0),
            ]
        );
    }

    #[test]
    fn a_retry_keeps_counting_from_the_first_try() {
        let start = Instant::now();
        let mut timeline = Timeline::new(true);
        timeline.begin(Step::SignIn, start + seconds(1.0));
        timeline.begin(Step::SignIn, start + seconds(4.0));

        let steps = steps(&timeline, start + seconds(5.0));
        assert_eq!(steps[1], (StepState::Running, 4.0));
    }

    #[test]
    fn the_end_stops_every_clock() {
        let start = Instant::now();
        let mut timeline = Timeline::new(true);
        timeline.begin(Step::StartClient, start);
        timeline.begin(Step::SignIn, start + seconds(2.0));
        timeline.finish(StepState::Failed, start + seconds(3.0));

        // Too late to change anything.
        timeline.finish(StepState::Done, start + seconds(5.0));
        timeline.begin(Step::StartGame, start + seconds(5.0));

        assert_eq!(
            steps(&timeline, start + seconds(60.0)),
            [
                (StepState::Done, 2.0),
                (StepState::Failed, 1.0),
                (StepState::Waiting, 0.0),
            ]
        );
    }

    #[test]
    fn the_current_step_is_the_one_a_login_ended_with() {
        let start = Instant::now();
        let current = |timeline: &Timeline| {
            let current = timeline.current(start + seconds(9.0));
            (current.step, current.state)
        };

        let mut timeline = Timeline::new(true);
        assert_eq!(current(&timeline), (Step::StartClient, StepState::Waiting));

        timeline.begin(Step::StartClient, start);
        timeline.begin(Step::SignIn, start + seconds(2.0));
        assert_eq!(current(&timeline), (Step::SignIn, StepState::Running));

        timeline.finish(StepState::Failed, start + seconds(3.0));
        assert_eq!(current(&timeline), (Step::SignIn, StepState::Failed));
    }

    #[test]
    fn a_login_that_only_signs_in_has_two_steps() {
        let now = Instant::now();

        assert_eq!(Timeline::new(false).steps(now).count(), 2);
        assert_eq!(Timeline::new(true).steps(now).count(), 3);
    }

    #[test]
    fn a_step_says_how_it_went() {
        assert_eq!(Step::SignIn.label(StepState::Running), "Signing in");
        assert_eq!(Step::SignIn.label(StepState::Done), "Signed in");
        assert_eq!(Step::SignIn.label(StepState::Failed), "Not signed in");
        assert_eq!(
            Step::StartGame.label(StepState::LeftToUser),
            "Game not started"
        );
    }
}
