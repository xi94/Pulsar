//! The section about the vault, and what others can see of Pulsar.

use pgui::prelude::*;

use super::Options;
use crate::command::Command;
use crate::settings::Settings;

/// The times the vault can lock after, in minutes. 0 is never.
const AUTO_LOCK: [(u32, &str); 8] = [
    (1, "1 minute"),
    (2, "2 minutes"),
    (5, "5 minutes"),
    (10, "10 minutes"),
    (15, "15 minutes"),
    (30, "30 minutes"),
    (60, "1 hour"),
    (NEVER, "Never"),
];

const NEVER: u32 = 0;

impl Options<'_, '_> {
    pub(super) fn show_security(&mut self, page: &mut OptionsUi<'_>) {
        page.group("Vault");
        show_auto_lock(page, self.settings, &self.defaults);

        let password = OptionRow::new("Master password")
            .description("Encrypts saved passwords.")
            .keywords("change reset vault encryption");

        if page.button(password, "Change password", Icon::Key) {
            self.commands.push(Command::ChangePassword);
        }

        let (settings, defaults) = (&mut *self.settings, &self.defaults);

        page.group("Protection");
        let hide = OptionRow::new("Hide from screen capture")
            .description("Hide Pulsar from screenshares, recordings and screenshots.")
            .keywords("stream record share obs discord privacy");

        page.toggle(
            hide,
            &mut settings.hide_from_capture,
            defaults.hide_from_capture,
        );

        let block = OptionRow::new("Block overlay injection")
            .description("Block overlays and keyloggers. Restart to apply.")
            .keywords("inject dll keylogger");

        page.toggle(
            block,
            &mut settings.block_overlay_injection,
            defaults.block_overlay_injection,
        );
    }
}

fn show_auto_lock(page: &mut OptionsUi<'_>, settings: &mut Settings, defaults: &Settings) {
    let row = OptionRow::new("Auto-lock")
        .description("Lock the vault after being idle.")
        .keywords("timeout idle inactive away minutes");

    let shown = closest_auto_lock(settings.auto_lock_minutes);
    let mut picked = shown;
    page.pick(row, &mut picked, defaults.auto_lock_minutes, AUTO_LOCK);

    if picked != shown {
        settings.auto_lock_minutes = picked;
    }
}

/// The choice that stands for a saved time, which may be one that is not offered.
fn closest_auto_lock(minutes: u32) -> u32 {
    if minutes == NEVER {
        return NEVER;
    }

    AUTO_LOCK
        .iter()
        .map(|&(choice, _)| choice)
        .filter(|&choice| choice != NEVER)
        .min_by_key(|choice| choice.abs_diff(minutes))
        .unwrap_or(NEVER)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_that_is_not_offered_shows_as_the_closest_one() {
        assert_eq!(closest_auto_lock(7), 5);
        assert_eq!(closest_auto_lock(50), 60);
        assert_eq!(closest_auto_lock(600), 60);
        assert_eq!(closest_auto_lock(NEVER), NEVER);
    }
}
