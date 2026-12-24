//! The name of an account, the way every screen writes it.

use std::iter;

use pgui::prelude::*;

/// The parts of a line with the `name`, and the `tag` of its Riot ID fainter after it.
pub(super) fn name_parts(name: Label, tag: Option<&str>, tag_style: TextStyle) -> Vec<Label> {
    let tag = tag.map(|tag| Label::new(format!("#{tag}")).style(tag_style).faint());

    iter::once(name).chain(tag).collect()
}
