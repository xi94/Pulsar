//! Web requests for a desktop app.
//!
//! Every answer has a size limit, long downloads can be cancelled and report how far they are, and
//! nothing is ever sent or read without encryption. The system's own proxy and certificates apply.
//!
//! Requests block, so run them on a thread of their own.
//!
//! ```no_run
//! use http_client::Client;
//!
//! fn latest_news() -> http_client::Result<Vec<u8>> {
//!     let client = Client::new("Reader/1.0");
//!     client.get("https://example.com/news.json").limit(64 * 1024).send()
//! }
//! ```

mod client;
mod error;
mod progress;

pub use client::{Client, Request};
pub use error::{Error, Result};
pub use progress::{Cancel, Progress};
