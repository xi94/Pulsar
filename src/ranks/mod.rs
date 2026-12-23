//! Looks up ranks, levels and profile pictures on OP.GG.
//!
//! A [`RankService`] takes [`Lookup`](lookup::Lookup)s and answers them on a few threads of its
//! own. The app calls [`RankService::take_answers`] in every frame. Only the Riot ID and the region
//! ever leave the computer.

mod error;
pub(crate) mod lookup;
mod opgg;
pub(crate) mod pages;
mod pictures;
mod service;

pub(crate) use service::RankService;

#[cfg(test)]
mod live_tests;
