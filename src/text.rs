//! Small rules about text: searching, trimming, and saying how long ago something was.

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

struct TimeUnit {
    seconds: i64,
    name: &'static str,
    short_name: &'static str,
}

const TIME_UNITS: [TimeUnit; 6] = [
    TimeUnit {
        seconds: 365 * DAY,
        name: "year",
        short_name: "y",
    },
    TimeUnit {
        seconds: 30 * DAY,
        name: "month",
        short_name: "mo",
    },
    TimeUnit {
        seconds: 7 * DAY,
        name: "week",
        short_name: "w",
    },
    TimeUnit {
        seconds: DAY,
        name: "day",
        short_name: "d",
    },
    TimeUnit {
        seconds: HOUR,
        name: "hour",
        short_name: "h",
    },
    TimeUnit {
        seconds: MINUTE,
        name: "minute",
        short_name: "m",
    },
];

/// Where `query` first appears in `text` ignoring case, as a byte offset into `text`.
pub(crate) fn find_ignoring_case(text: &str, query: &str) -> Option<usize> {
    let wanted: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();

    text.char_indices()
        .map(|(start, _)| start)
        .chain([text.len()])
        .find(|&start| {
            let mut found = text[start..].chars().flat_map(char::to_lowercase);
            wanted.iter().all(|&letter| found.next() == Some(letter))
        })
}

/// Whether `query` appears in `text`, ignoring case.
pub(crate) fn contains_ignoring_case(text: &str, query: &str) -> bool {
    find_ignoring_case(text, query).is_some()
}

/// How long before `now` something happened, such as "2 hours ago". Both are Unix seconds.
pub(crate) fn relative_time(then: i64, now: i64) -> String {
    let elapsed = now.saturating_sub(then).max(0);

    for unit in &TIME_UNITS {
        let count = elapsed / unit.seconds;
        if count == 0 {
            continue;
        }

        if unit.seconds == DAY && count == 1 {
            return "yesterday".to_owned();
        }

        let plural = if count == 1 { "" } else { "s" };
        return format!("{count} {}{plural} ago", unit.name);
    }

    "just now".to_owned()
}

/// [`relative_time`] with one or two letter units, such as "2h ago".
pub(crate) fn short_relative_time(then: i64, now: i64) -> String {
    let elapsed = now.saturating_sub(then).max(0);

    TIME_UNITS
        .iter()
        .find(|unit| elapsed >= unit.seconds)
        .map_or_else(
            || "just now".to_owned(),
            |unit| format!("{}{} ago", elapsed / unit.seconds, unit.short_name),
        )
}

/// The longest text [`relative_time`] gives for each unit, for a column that has to fit them all.
pub(crate) fn longest_relative_times() -> Vec<String> {
    TIME_UNITS
        .windows(2)
        .map(|units| relative_time(0, units[0].seconds - 1))
        .collect()
}

/// How finely [`elapsed_time`] counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ElapsedStyle {
    /// "6s".
    WholeSeconds,

    /// "6.7s".
    Tenths,
}

/// A running time, such as "6.7s" or "1m 05s".
pub(crate) fn elapsed_time(seconds: f32, style: ElapsedStyle) -> String {
    let tenths = (seconds.max(0.0) * 10.0) as i64;
    let whole = tenths / 10;

    if whole >= MINUTE {
        format!("{}m {:02}s", whole / MINUTE, whole % MINUTE)
    } else if style == ElapsedStyle::WholeSeconds {
        format!("{whole}s")
    } else {
        format!("{whole}.{}s", tenths % 10)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_ignores_case_and_reports_byte_offsets() {
        assert_eq!(find_ignoring_case("League of Legends", "LEGENDS"), Some(10));
        assert_eq!(find_ignoring_case("League of Legends", ""), Some(0));
        assert_eq!(find_ignoring_case("League", "Valorant"), None);
        assert_eq!(find_ignoring_case("", ""), Some(0));
    }

    #[test]
    fn search_ignores_case_beyond_ascii_the_same_way_on_every_os() {
        assert_eq!(find_ignoring_case("Ünïcode ÉCOLE", "école"), Some(10));
        assert_eq!(find_ignoring_case("Привет МИР", "мир"), Some(13));
        assert_eq!(find_ignoring_case("Ünïcode", "école"), None);
    }

    #[test]
    fn relative_times_use_the_largest_whole_unit() {
        assert_eq!(relative_time(1000, 1000), "just now");
        assert_eq!(relative_time(1000, 1059), "just now");
        assert_eq!(relative_time(1000, 500), "just now");
        assert_eq!(relative_time(0, 60), "1 minute ago");
        assert_eq!(relative_time(0, 2 * HOUR + 5), "2 hours ago");
        assert_eq!(relative_time(0, DAY + HOUR), "yesterday");
        assert_eq!(relative_time(0, 3 * DAY), "3 days ago");
        assert_eq!(relative_time(0, 365 * DAY), "1 year ago");
    }

    #[test]
    fn short_relative_times_use_one_or_two_letter_units() {
        assert_eq!(short_relative_time(1000, 1059), "just now");
        assert_eq!(short_relative_time(0, 4 * 60 + 30), "4m ago");
        assert_eq!(short_relative_time(0, 2 * HOUR), "2h ago");
        assert_eq!(short_relative_time(0, DAY + HOUR), "1d ago");
        assert_eq!(short_relative_time(0, 60 * DAY), "2mo ago");
    }

    #[test]
    fn elapsed_time_reads_in_seconds_then_in_minutes_and_seconds() {
        assert_eq!(elapsed_time(0.0, ElapsedStyle::WholeSeconds), "0s");
        assert_eq!(elapsed_time(8.9, ElapsedStyle::WholeSeconds), "8s");
        assert_eq!(elapsed_time(6.75, ElapsedStyle::Tenths), "6.7s");
        assert_eq!(elapsed_time(59.99, ElapsedStyle::Tenths), "59.9s");
        assert_eq!(elapsed_time(65.2, ElapsedStyle::Tenths), "1m 05s");
        assert_eq!(elapsed_time(-3.0, ElapsedStyle::WholeSeconds), "0s");
    }
}
