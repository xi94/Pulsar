//! The system clipboard.

use std::fmt;
use std::hash::{BuildHasher as _, RandomState};

use zeroize::Zeroizing;

use crate::text::editor::Clipboard;

/// The operating system's clipboard, for text.
///
/// The connection is opened the first time it is used and kept, because on Linux copied text only
/// stays available while the process that copied it holds the clipboard open.
#[derive(Default)]
pub(crate) struct SystemClipboard {
    connection: Option<arboard::Clipboard>,
    secret: Option<Fingerprint>,
}

/// Recognises a text later on without keeping the text itself.
struct Fingerprint {
    hash: u64,
    hasher: RandomState,
}

impl Fingerprint {
    fn of(text: &str) -> Self {
        let hasher = RandomState::new();

        Self {
            hash: hasher.hash_one(text),
            hasher,
        }
    }

    fn matches(&self, text: &str) -> bool {
        self.hasher.hash_one(text) == self.hash
    }
}

impl SystemClipboard {
    /// A clipboard that connects on first use.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    fn connection(&mut self) -> Option<&mut arboard::Clipboard> {
        if self.connection.is_none() {
            match arboard::Clipboard::new() {
                Ok(connection) => self.connection = Some(connection),
                Err(error) => tracing::warn!(%error, "the system clipboard is unavailable"),
            }
        }

        self.connection.as_mut()
    }
}

impl fmt::Debug for SystemClipboard {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SystemClipboard")
            .field("connected", &self.connection.is_some())
            .finish_non_exhaustive()
    }
}

impl Clipboard for SystemClipboard {
    fn text(&mut self) -> Option<String> {
        self.connection()?.get_text().ok()
    }

    fn set_text(&mut self, text: &str) {
        let Some(connection) = self.connection() else {
            return;
        };

        if let Err(error) = connection.set_text(text) {
            tracing::warn!(%error, "could not copy to the clipboard");
        }
    }

    fn set_secret(&mut self, text: &str) {
        let Some(connection) = self.connection() else {
            return;
        };

        match hidden_from_history(connection.set()).text(text) {
            Ok(()) => self.secret = Some(Fingerprint::of(text)),
            Err(error) => tracing::warn!(%error, "could not copy a secret to the clipboard"),
        }
    }

    fn clear_secret(&mut self) {
        let Some(secret) = self.secret.take() else {
            return;
        };

        let is_still_there = self
            .text()
            .map(Zeroizing::new)
            .is_some_and(|text| secret.matches(&text));

        if is_still_there
            && let Some(connection) = self.connection()
            && let Err(error) = connection.clear()
        {
            tracing::warn!(%error, "could not clear a secret from the clipboard");
        }
    }
}

#[cfg(target_os = "windows")]
fn hidden_from_history(copy: arboard::Set<'_>) -> arboard::Set<'_> {
    use arboard::SetExtWindows as _;

    copy.exclude_from_monitoring()
        .exclude_from_cloud()
        .exclude_from_history()
}

#[cfg(target_os = "macos")]
fn hidden_from_history(copy: arboard::Set<'_>) -> arboard::Set<'_> {
    use arboard::SetExtApple as _;
    copy.exclude_from_history()
}

#[cfg(all(unix, not(target_os = "macos")))]
fn hidden_from_history(copy: arboard::Set<'_>) -> arboard::Set<'_> {
    use arboard::SetExtLinux as _;
    copy.exclude_from_history()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fingerprint_only_matches_its_own_text() {
        let fingerprint = Fingerprint::of("hunter2");

        assert!(fingerprint.matches("hunter2"));
        assert!(!fingerprint.matches("hunter3"));
    }
}
