//! Finding text by the beginnings of its words.

use std::ops::Range;

/// What someone typed into a search field, split into words.
///
/// Every word has to start a word somewhere in the text, in any order and any case. "aut lo" finds
/// "Auto-lock" but not "Clock".
#[derive(Debug, Clone, Default)]
pub(crate) struct WordSearch {
    words: Vec<String>,
}

impl WordSearch {
    pub(crate) fn new(query: &str) -> Self {
        Self {
            words: query.split_whitespace().map(str::to_lowercase).collect(),
        }
    }

    /// Whether nothing was typed. Everything matches then.
    pub(crate) fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// Whether every word is found in at least one of `fields`.
    pub(crate) fn matches(&self, fields: &[&str]) -> bool {
        self.words.iter().all(|word| {
            fields
                .iter()
                .any(|field| next_match(field, word, 0).is_some())
        })
    }

    /// Where the words are in `text`, as byte ranges.
    pub(crate) fn matches_in(&self, text: &str) -> Vec<Range<usize>> {
        let mut found = Vec::new();

        for word in &self.words {
            let mut from = 0;
            while let Some(range) = next_match(text, word, from) {
                from = range.end;
                found.push(range);
            }
        }

        found
    }
}

/// The first place at or after `from` where a word of `text` starts with `word`.
fn next_match(text: &str, word: &str, from: usize) -> Option<Range<usize>> {
    let mut previous = text[..from].chars().next_back();

    for (offset, character) in text[from..].char_indices() {
        let starts_word = !previous.is_some_and(char::is_alphanumeric);
        previous = Some(character);

        let start = from + offset;
        if starts_word && let Some(length) = matched_length(&text[start..], word) {
            return Some(start..start + length);
        }
    }

    None
}

/// How many bytes of `text` the lowercase `word` covers when `text` starts with it in any case.
fn matched_length(text: &str, word: &str) -> Option<usize> {
    let mut wanted = word.chars().peekable();

    for (offset, character) in text.char_indices() {
        if wanted.peek().is_none() {
            return Some(offset);
        }

        for lowered in character.to_lowercase() {
            if wanted.next() != Some(lowered) {
                return None;
            }
        }
    }

    wanted.peek().is_none().then_some(text.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_has_to_start_a_word() {
        let search = WordSearch::new("aut  LO");

        assert!(search.matches(&["Auto-lock"]));
        assert!(search.matches(&["Automatic", "Long idle time"]));
        assert!(!search.matches(&["Auto clock"]));
    }

    #[test]
    fn an_empty_search_matches_everything() {
        assert!(WordSearch::new("  ").matches(&["anything"]));
        assert_eq!(WordSearch::new("").matches_in("anything"), []);
    }

    #[test]
    fn matches_are_found_beyond_ascii() {
        let search = WordSearch::new("ä");
        let text = "Ändra, sedan ändra igen";

        let found: Vec<_> = search
            .matches_in(text)
            .into_iter()
            .map(|range| &text[range])
            .collect();

        assert_eq!(found, ["Ä", "ä"]);
    }

    #[test]
    fn a_word_that_repeats_itself_is_found_each_time() {
        assert_eq!(WordSearch::new("a").matches_in("a ab ba"), [0..1, 2..3]);
    }
}
