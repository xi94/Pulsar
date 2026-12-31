//! The user's accounts, the games they belong to, and how lists of them are arranged.

mod account;
mod collection;
pub(crate) mod decay;
pub(crate) mod draft;
pub(crate) mod games;
pub(crate) mod region;
pub(crate) mod stats;
pub(crate) mod view;

pub(crate) use account::*;
pub(crate) use collection::*;
