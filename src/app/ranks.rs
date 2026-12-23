//! Keeping ranks up to date.

use std::time::{Duration, Instant};

use pgui::Waker;
use pgui::prelude::*;

use super::{Pulsar, unix_now};
use crate::VERSION;
use crate::accounts::games::Game;
use crate::ranks::RankService;
use crate::storage::ProfilePictures;

/// How often to look for ranks that have become old.
const CHECK_INTERVAL: Duration = Duration::from_mins(10);

/// The lookups, and when to start new ones.
#[derive(Debug)]
pub(super) struct Ranks {
    service: RankService,
    next_check: Instant,
}

impl Ranks {
    pub(super) fn new(pictures: ProfilePictures, waker: Waker) -> Self {
        let user_agent = format!("Pulsar/{VERSION}");
        let service = RankService::new(&user_agent, pictures, move || {
            waker.wake();
        });

        Self {
            service,
            next_check: Instant::now(),
        }
    }

    pub(super) fn is_busy(&self) -> bool {
        self.service.is_busy()
    }

    /// Checks in the next frame whether anything is missing, such as after an account was added.
    pub(super) fn check_soon(&mut self) {
        self.next_check = Instant::now();
    }

    /// Drops everything about the accounts of a vault that is being locked.
    pub(super) fn forget_pending(&self) {
        self.service.forget_pending();
    }
}

impl Pulsar {
    /// Takes in new ranks, and asks for the ones that are missing or old.
    pub(super) fn follow_ranks(&mut self, ctx: &mut Context) {
        if self.vault.key.is_none() {
            return;
        }

        self.take_ranks();

        if !self.may_look_up_ranks() {
            return;
        }

        let wait = self
            .ranks
            .next_check
            .saturating_duration_since(Instant::now());

        if !wait.is_zero() {
            ctx.request_repaint_after(wait);
            return;
        }

        self.ranks.next_check = Instant::now() + CHECK_INTERVAL;
        for lookup in self.vault.library.stale_lookups(unix_now()) {
            self.ranks.service.request(lookup);
        }
    }

    /// Looks up everyone on the page of `game`, however new their ranks are.
    pub(super) fn refresh_ranks(&mut self, game: Game) {
        if !self.may_look_up_ranks() {
            return;
        }

        for lookup in self.vault.library.lookups_in(game) {
            self.ranks.service.request(lookup);
        }
    }

    /// Made-up accounts are left out, since nobody on OP.GG has their names.
    fn may_look_up_ranks(&self) -> bool {
        self.settings.look_up_ranks && !self.adds_demo_accounts
    }

    fn take_ranks(&mut self) {
        let mut has_news = false;

        for answer in self.ranks.service.take_answers() {
            match answer.finding {
                Ok(finding) => {
                    let library = &mut self.vault.library;
                    has_news |= library.apply_finding(&answer.lookup, &finding, unix_now());
                }
                Err(error) => tracing::warn!(
                    game = ?answer.lookup.game,
                    error = &error as &dyn std::error::Error,
                    "could not look up a rank"
                ),
            }
        }

        if has_news {
            // Pictures that were missing until now may have come with the answers.
            self.art.retry_failed();
            self.request_save();
        }
    }
}
