//! Making sense of what the Riot Client shows over time.
//!
//! The client hides its form for a moment, shows errors late and enables buttons before they work.
//! Each watch is told what the client shows, and when, and answers once it is sure what that means.

use std::time::{Duration, Instant};

/// The time the client has to look signed in before it counts as such.
const SIGNED_IN_CONFIRMATION: Duration = Duration::from_secs(3);

/// The time the client may show no reaction to a sign-in.
const UNANSWERED_SIGN_IN: Duration = Duration::from_secs(10);

const SIGN_IN_TIMEOUT: Duration = Duration::from_mins(1);

/// The time a button has to stay the same before it counts.
const BUTTON_SETTLE: Duration = Duration::from_millis(1500);

/// The time Play may stay ready after a press before the press counts as lost.
const PRESS_CONFIRMATION: Duration = Duration::from_secs(5);

const PLAY_TIMEOUT: Duration = Duration::from_secs(30);

const MAX_PLAY_PRESSES: u32 = 2;

/// A snapshot of what the Riot Client shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ClientView {
    pub(crate) window_shown: bool,
    pub(crate) login_form_shown: bool,

    /// The error on the form in Riot's own words, or empty when they could not be read.
    pub(crate) login_error: Option<String>,
    pub(crate) play_shown: bool,
    pub(crate) play_enabled: bool,
    pub(crate) update_shown: bool,
}

/// The result of waiting for the sign-in form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FormWait {
    FormShown,
    AlreadySignedIn,
}

/// Waits for the sign-in form.
#[derive(Debug, Default)]
pub(crate) struct FormWatch {
    signed_in_since: Option<Instant>,
}

impl FormWatch {
    pub(crate) fn observe(&mut self, view: &ClientView, now: Instant) -> Option<FormWait> {
        if view.login_form_shown {
            return Some(FormWait::FormShown);
        }

        if !view.play_shown && !view.update_shown {
            self.signed_in_since = None;
            return None;
        }

        let since = *self.signed_in_since.get_or_insert(now);
        (now - since >= SIGNED_IN_CONFIRMATION).then_some(FormWait::AlreadySignedIn)
    }
}

/// The outcome of a sign-in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SignInAnswer {
    SignedIn,

    /// Refused, in Riot's own words.
    Refused(String),

    /// The client never reacted, so the sign-in most likely never reached it.
    Unanswered,
    TimedOut,
}

/// Waits for the answer to a sign-in.
#[derive(Debug)]
pub(crate) struct SignInWatch {
    /// An error from an earlier try. It says nothing about this one until it changes.
    stale_error: Option<String>,
    submitted: Instant,
    last_sign_of_life: Instant,
    form_gone_since: Option<Instant>,
}

impl SignInWatch {
    /// Starts watching, with what the client showed right before the form was submitted.
    pub(crate) fn new(before: ClientView, submitted: Instant) -> Self {
        Self {
            stale_error: before.login_error,
            submitted,
            last_sign_of_life: submitted,
            form_gone_since: None,
        }
    }

    pub(crate) fn observe(&mut self, view: &ClientView, now: Instant) -> Option<SignInAnswer> {
        if self.stale_error.is_some() && view.login_error != self.stale_error {
            self.stale_error = None;
            self.last_sign_of_life = now;
        }

        if let Some(error) = &view.login_error
            && view.login_form_shown
            && self.stale_error.is_none()
        {
            return Some(SignInAnswer::Refused(error.clone()));
        }

        if view.play_shown {
            return Some(SignInAnswer::SignedIn);
        }

        if !view.window_shown || !view.login_form_shown {
            self.last_sign_of_life = now;
        }

        // The form also goes away while the client talks to Riot, so only a long absence counts.
        if view.window_shown && !view.login_form_shown {
            let since = *self.form_gone_since.get_or_insert(now);
            if now - since >= SIGNED_IN_CONFIRMATION {
                return Some(SignInAnswer::SignedIn);
            }
        } else {
            self.form_gone_since = None;
        }

        if now - self.submitted >= SIGN_IN_TIMEOUT {
            return Some(SignInAnswer::TimedOut);
        }

        (now - self.last_sign_of_life >= UNANSWERED_SIGN_IN).then_some(SignInAnswer::Unanswered)
    }
}

/// The next action for the Play button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PlayStep {
    Wait,

    /// Press it now.
    Press,

    /// A press was taken.
    Pressed,
    NotFound,
    UpdateNeeded,

    /// The client went back to the form with an error, in Riot's own words.
    LoginError(String),
}

/// Waits for Play to be ready, and for a press on it to be taken.
#[derive(Debug)]
pub(crate) struct PlayWatch {
    started: Instant,
    ready_since: Option<Instant>,
    update_shown_since: Option<Instant>,
    last_press: Option<Instant>,
    presses: u32,
}

impl PlayWatch {
    pub(crate) fn new(started: Instant) -> Self {
        Self {
            started,
            ready_since: None,
            update_shown_since: None,
            last_press: None,
            presses: 0,
        }
    }

    pub(crate) fn presses(&self) -> u32 {
        self.presses
    }

    pub(crate) fn observe(&mut self, view: &ClientView, now: Instant) -> PlayStep {
        if let Some(error) = &view.login_error
            && view.login_form_shown
        {
            return PlayStep::LoginError(error.clone());
        }

        let is_ready = view.play_shown && view.play_enabled;

        if view.update_shown {
            let since = *self.update_shown_since.get_or_insert(now);
            if !is_ready && now - since >= BUTTON_SETTLE {
                return PlayStep::UpdateNeeded;
            }
        } else {
            self.update_shown_since = None;
        }

        match self.last_press {
            Some(last_press) => self.follow_press(is_ready, last_press, now),
            None => self.wait_until_ready(is_ready, now),
        }
    }

    fn follow_press(&mut self, is_ready: bool, last_press: Instant, now: Instant) -> PlayStep {
        if !is_ready {
            return PlayStep::Pressed;
        }

        if now - last_press < PRESS_CONFIRMATION {
            return PlayStep::Wait;
        }

        if self.presses >= MAX_PLAY_PRESSES {
            return PlayStep::Pressed;
        }

        self.press(now)
    }

    fn wait_until_ready(&mut self, is_ready: bool, now: Instant) -> PlayStep {
        if !is_ready {
            self.ready_since = None;

            return if now - self.started >= PLAY_TIMEOUT {
                PlayStep::NotFound
            } else {
                PlayStep::Wait
            };
        }

        let since = *self.ready_since.get_or_insert(now);
        if now - since < BUTTON_SETTLE {
            return PlayStep::Wait;
        }

        self.press(now)
    }

    fn press(&mut self, now: Instant) -> PlayStep {
        self.last_press = Some(now);
        self.presses += 1;

        PlayStep::Press
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A clock that starts with the test, so moments read as seconds.
    struct Start(Instant);

    impl Start {
        fn new() -> Self {
            Self(Instant::now())
        }

        fn at(&self, seconds: f64) -> Instant {
            self.0 + Duration::from_secs_f64(seconds)
        }
    }

    fn login_form() -> ClientView {
        ClientView {
            window_shown: true,
            login_form_shown: true,
            ..ClientView::default()
        }
    }

    fn form_with_error(error: &str) -> ClientView {
        ClientView {
            login_error: Some(error.to_owned()),
            ..login_form()
        }
    }

    fn between_screens() -> ClientView {
        ClientView {
            window_shown: true,
            ..ClientView::default()
        }
    }

    fn game_page(play_enabled: bool) -> ClientView {
        ClientView {
            play_shown: true,
            play_enabled,
            ..between_screens()
        }
    }

    fn update_page() -> ClientView {
        ClientView {
            update_shown: true,
            ..between_screens()
        }
    }

    // ---- Waiting for the form -------------------------------------------------------------------

    #[test]
    fn the_form_ends_the_wait_for_it() {
        let start = Start::new();
        let mut watch = FormWatch::default();

        assert_eq!(watch.observe(&between_screens(), start.at(0.0)), None);
        assert_eq!(
            watch.observe(&login_form(), start.at(0.5)),
            Some(FormWait::FormShown)
        );
    }

    #[test]
    fn a_client_that_is_signed_in_is_noticed_after_a_few_seconds() {
        for signed_in in [game_page(true), update_page()] {
            let start = Start::new();
            let mut watch = FormWatch::default();

            assert_eq!(watch.observe(&signed_in, start.at(0.0)), None);
            assert_eq!(watch.observe(&signed_in, start.at(2.0)), None);
            assert_eq!(
                watch.observe(&signed_in, start.at(3.0)),
                Some(FormWait::AlreadySignedIn)
            );
        }
    }

    #[test]
    fn a_glimpse_of_play_is_not_a_signed_in_client() {
        let start = Start::new();
        let mut watch = FormWatch::default();

        assert_eq!(watch.observe(&game_page(true), start.at(0.0)), None);
        assert_eq!(watch.observe(&between_screens(), start.at(2.0)), None);
        assert_eq!(watch.observe(&game_page(true), start.at(3.0)), None);
    }

    // ---- Waiting for the answer -----------------------------------------------------------------

    #[test]
    fn a_new_error_refuses_the_sign_in_in_riots_words() {
        let start = Start::new();
        let mut watch = SignInWatch::new(login_form(), start.at(0.0));

        assert_eq!(watch.observe(&login_form(), start.at(0.5)), None);
        assert_eq!(
            watch.observe(&form_with_error("Bad password"), start.at(1.0)),
            Some(SignInAnswer::Refused("Bad password".to_owned()))
        );
    }

    #[test]
    fn an_old_error_counts_once_it_goes_away_and_comes_back() {
        let start = Start::new();
        let busy = form_with_error("Busy");
        let mut watch = SignInWatch::new(busy.clone(), start.at(0.0));

        assert_eq!(watch.observe(&busy, start.at(1.0)), None);
        assert_eq!(watch.observe(&login_form(), start.at(2.0)), None);
        assert_eq!(
            watch.observe(&busy, start.at(3.0)),
            Some(SignInAnswer::Refused("Busy".to_owned()))
        );
    }

    #[test]
    fn another_error_replaces_an_old_one_at_once() {
        let start = Start::new();
        let mut watch = SignInWatch::new(form_with_error("Busy"), start.at(0.0));

        assert_eq!(
            watch.observe(&form_with_error("Locked"), start.at(1.0)),
            Some(SignInAnswer::Refused("Locked".to_owned()))
        );
    }

    #[test]
    fn a_tooltip_away_from_the_form_is_not_a_login_error() {
        let start = Start::new();
        let mut watch = SignInWatch::new(login_form(), start.at(0.0));
        let stray = ClientView {
            login_error: Some(String::new()),
            ..between_screens()
        };

        assert_eq!(watch.observe(&stray, start.at(1.0)), None);
        assert_eq!(
            watch.observe(&stray, start.at(4.0)),
            Some(SignInAnswer::SignedIn)
        );
    }

    #[test]
    fn a_form_that_stays_away_means_signed_in() {
        let start = Start::new();
        let mut watch = SignInWatch::new(login_form(), start.at(0.0));

        assert_eq!(watch.observe(&between_screens(), start.at(0.5)), None);
        assert_eq!(watch.observe(&between_screens(), start.at(3.0)), None);
        assert_eq!(
            watch.observe(&between_screens(), start.at(3.5)),
            Some(SignInAnswer::SignedIn)
        );
    }

    #[test]
    fn a_form_that_flickers_does_not() {
        let start = Start::new();
        let mut watch = SignInWatch::new(login_form(), start.at(0.0));

        assert_eq!(watch.observe(&between_screens(), start.at(1.0)), None);
        assert_eq!(watch.observe(&login_form(), start.at(2.0)), None);
        assert_eq!(watch.observe(&between_screens(), start.at(3.0)), None);
        assert_eq!(watch.observe(&between_screens(), start.at(5.0)), None);
    }

    #[test]
    fn play_means_signed_in() {
        let start = Start::new();
        let mut watch = SignInWatch::new(login_form(), start.at(0.0));

        assert_eq!(
            watch.observe(&game_page(false), start.at(0.5)),
            Some(SignInAnswer::SignedIn)
        );
    }

    #[test]
    fn a_sign_in_without_any_reaction_is_noticed() {
        let start = Start::new();
        let mut watch = SignInWatch::new(login_form(), start.at(0.0));

        assert_eq!(watch.observe(&login_form(), start.at(9.0)), None);
        assert_eq!(
            watch.observe(&login_form(), start.at(10.0)),
            Some(SignInAnswer::Unanswered)
        );
    }

    #[test]
    fn a_sign_in_that_never_settles_times_out() {
        let start = Start::new();
        let mut watch = SignInWatch::new(login_form(), start.at(0.0));

        for second in 1..60 {
            let view = if second % 2 == 0 {
                login_form()
            } else {
                between_screens()
            };

            assert_eq!(watch.observe(&view, start.at(f64::from(second))), None);
        }

        assert_eq!(
            watch.observe(&login_form(), start.at(60.0)),
            Some(SignInAnswer::TimedOut)
        );
    }

    // ---- Pressing Play --------------------------------------------------------------------------

    #[test]
    fn play_is_pressed_once_it_has_stayed_ready() {
        let start = Start::new();
        let mut watch = PlayWatch::new(start.at(0.0));

        assert_eq!(
            watch.observe(&game_page(false), start.at(0.5)),
            PlayStep::Wait
        );

        assert_eq!(
            watch.observe(&game_page(true), start.at(1.0)),
            PlayStep::Wait
        );

        assert_eq!(
            watch.observe(&game_page(true), start.at(2.0)),
            PlayStep::Wait
        );

        assert_eq!(
            watch.observe(&game_page(true), start.at(2.5)),
            PlayStep::Press
        );
    }

    #[test]
    fn play_going_unready_starts_the_wait_over() {
        let start = Start::new();
        let mut watch = PlayWatch::new(start.at(0.0));

        for (is_ready, seconds) in [(true, 0.0), (false, 1.0), (true, 1.2), (true, 2.5)] {
            let step = watch.observe(&game_page(is_ready), start.at(seconds));
            assert_eq!(step, PlayStep::Wait);
        }

        assert_eq!(
            watch.observe(&game_page(true), start.at(2.7)),
            PlayStep::Press
        );
    }

    #[test]
    fn a_press_that_is_taken_is_told() {
        let start = Start::new();
        let mut watch = PlayWatch::new(start.at(0.0));

        assert_eq!(
            watch.observe(&game_page(true), start.at(0.0)),
            PlayStep::Wait
        );

        assert_eq!(
            watch.observe(&game_page(true), start.at(1.5)),
            PlayStep::Press
        );

        assert_eq!(
            watch.observe(&game_page(false), start.at(2.0)),
            PlayStep::Pressed
        );
    }

    #[test]
    fn a_press_that_is_not_taken_is_repeated_once() {
        let start = Start::new();
        let mut watch = PlayWatch::new(start.at(0.0));
        let ready = game_page(true);

        assert_eq!(watch.observe(&ready, start.at(0.0)), PlayStep::Wait);
        assert_eq!(watch.observe(&ready, start.at(1.5)), PlayStep::Press);
        assert_eq!(watch.observe(&ready, start.at(6.0)), PlayStep::Wait);
        assert_eq!(watch.observe(&ready, start.at(6.5)), PlayStep::Press);
        assert_eq!(watch.presses(), 2);
        assert_eq!(watch.observe(&ready, start.at(11.5)), PlayStep::Pressed);
    }

    #[test]
    fn play_that_never_gets_ready_is_given_up_on() {
        let start = Start::new();
        let mut watch = PlayWatch::new(start.at(0.0));

        assert_eq!(
            watch.observe(&between_screens(), start.at(29.0)),
            PlayStep::Wait
        );

        assert_eq!(
            watch.observe(&game_page(false), start.at(30.0)),
            PlayStep::NotFound
        );
    }

    #[test]
    fn an_error_on_the_form_ends_the_wait_for_play() {
        let start = Start::new();
        let mut watch = PlayWatch::new(start.at(0.0));

        assert_eq!(
            watch.observe(&form_with_error("Session expired"), start.at(1.0)),
            PlayStep::LoginError("Session expired".to_owned())
        );
    }

    #[test]
    fn an_update_in_the_place_of_play_ends_the_wait_once_it_has_settled() {
        let start = Start::new();
        let mut watch = PlayWatch::new(start.at(0.0));

        assert_eq!(watch.observe(&update_page(), start.at(1.0)), PlayStep::Wait);
        assert_eq!(
            watch.observe(&update_page(), start.at(2.5)),
            PlayStep::UpdateNeeded
        );
    }
}
