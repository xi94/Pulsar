//! The compact notation OP.GG's API answers in.
//!
//! It names each kind of object and its fields once, then writes objects as calls:
//!
//! ```text
//! class Rank: tier,lp
//!
//! Rank("GOLD",41)
//! ```

use std::collections::HashMap;

use serde_json::{Map, Value};

/// Objects deeper than this are refused, so a hostile answer cannot overflow the stack.
const MAX_DEPTH: usize = 64;

/// Reads an answer into plain JSON. Answers that already are JSON are fine too.
pub(super) fn read(text: &str) -> Option<Value> {
    if text.starts_with(['{', '['])
        && let Ok(value) = serde_json::from_str(text)
    {
        return Some(value);
    }

    let (classes, body) = read_classes(text);
    let mut reader = Reader {
        rest: body,
        classes,
        depth: 0,
    };

    let value = reader.value()?;
    reader.rest.trim_start().is_empty().then_some(value)
}

type Classes<'a> = HashMap<&'a str, Vec<&'a str>>;

/// Reads the `class` lines at the top and returns them with the text after them.
fn read_classes(text: &str) -> (Classes<'_>, &str) {
    let mut classes = Classes::new();
    let mut rest = text;

    while let Some(after) = rest.strip_prefix("class ") {
        let (line, following) = after.split_once('\n').unwrap_or((after, ""));
        if let Some((name, fields)) = line.split_once(':') {
            classes.insert(name.trim(), fields.split(',').map(str::trim).collect());
        }

        rest = following;
    }

    (classes, rest)
}

struct Reader<'a> {
    rest: &'a str,
    classes: Classes<'a>,
    depth: usize,
}

impl<'a> Reader<'a> {
    fn value(&mut self) -> Option<Value> {
        self.rest = self.rest.trim_start();

        match self.rest.chars().next()? {
            '"' => self.text(),
            '-' | '0'..='9' => self.number(),
            '[' => {
                self.rest = &self.rest[1..];
                self.list(']').map(Value::Array)
            }
            first if first.is_ascii_alphabetic() || first == '_' => self.word(),
            _ => None,
        }
    }

    /// Text is written the way JSON writes it.
    fn text(&mut self) -> Option<Value> {
        let mut values = serde_json::Deserializer::from_str(self.rest).into_iter::<Value>();
        let value = values.next()?.ok()?;
        self.rest = &self.rest[values.byte_offset()..];
        Some(value)
    }

    fn number(&mut self) -> Option<Value> {
        let end = self
            .rest
            .find(|character: char| !character.is_ascii_digit() && !"+-.eE".contains(character))
            .unwrap_or(self.rest.len());

        let (number, rest) = self.rest.split_at(end);
        self.rest = rest;
        serde_json::from_str(number).ok()
    }

    /// Reads values up to `close`, the opening bracket being behind already.
    fn list(&mut self, close: char) -> Option<Vec<Value>> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return None;
        }

        let mut items = Vec::new();
        self.rest = self.rest.trim_start();
        if !self.skip(close) {
            loop {
                items.push(self.value()?);
                self.rest = self.rest.trim_start();
                if self.skip(close) {
                    break;
                }

                if !self.skip(',') {
                    return None;
                }
            }
        }

        self.depth -= 1;
        Some(items)
    }

    /// Reads a constant or an object.
    fn word(&mut self) -> Option<Value> {
        let end = self
            .rest
            .find(|character: char| !character.is_ascii_alphanumeric() && character != '_')
            .unwrap_or(self.rest.len());

        let (word, rest): (&'a str, &'a str) = self.rest.split_at(end);
        self.rest = rest.trim_start();

        match word {
            "null" | "None" => return Some(Value::Null),
            "true" | "True" => return Some(Value::Bool(true)),
            "false" | "False" => return Some(Value::Bool(false)),
            _ => {}
        }

        if !self.skip('(') {
            return Some(Value::from(word));
        }

        let values = self.list(')')?;
        let fields = self.classes.get(word).map_or(&[][..], Vec::as_slice);
        let object: Map<String, Value> = values
            .into_iter()
            .enumerate()
            .map(|(index, value)| {
                let name = fields
                    .get(index)
                    .map_or_else(|| format!("_{index}"), ToString::to_string);

                (name, value)
            })
            .collect();

        Some(Value::Object(object))
    }

    fn skip(&mut self, character: char) -> bool {
        self.rest
            .strip_prefix(character)
            .map(|rest| self.rest = rest)
            .is_some()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn objects_take_their_field_names_from_the_classes() {
        let text = "class Rank: tier, lp\n\nRank(\"GOLD\", 41)";
        assert_eq!(read(text), Some(json!({"tier": "GOLD", "lp": 41})));
        assert_eq!(
            read("Other([1, None], True)"),
            Some(json!({"_0": [1, null], "_1": true}))
        );

        assert_eq!(read("[]"), Some(json!([])));
    }

    #[test]
    fn unfinished_or_endless_text_is_refused() {
        for text in [
            "", "Rank(", "Rank(1,", "Rank(1))", "[1 2]", "\"open", "Rank(,)",
        ] {
            assert_eq!(read(text), None, "{text}");
        }

        assert_eq!(read(&"A(".repeat(100_000)), None);
    }
}
