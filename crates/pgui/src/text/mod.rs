//! Measuring, drawing, truncating and wrapping single-style text.
//!
//! Text is laid out left to right, one glyph per character. Each glyph is snapped to the physical
//! pixel grid, so text stays sharp however its container is positioned.

pub(crate) mod editor;
pub(crate) mod font;
pub(crate) mod installed;
pub(crate) mod search;

pub(crate) use font::{EmShare, Font, FontSample, Fonts, SampleState};
pub use font::{FallbackFace, FontSizes, FontSources};
pub use installed::{InstalledFont, InstalledFonts};

use crate::graphics::draw_list::DrawList;
use crate::text::font::Glyph;
use crate::{Color, Rect, Vec2};

const ELLIPSIS: &str = "...";

/// Characters that take part in layout: control codes are skipped entirely.
fn is_drawn(character: char) -> bool {
    !character.is_control()
}

/// Walks `text`, yielding each glyph with its byte offset and the pen position it starts at.
fn layout<'a>(
    font: &'a Font,
    text: &'a str,
    tracking: f32,
) -> impl Iterator<Item = (usize, Glyph, f32)> + 'a {
    let mut pen = 0.0;

    text.char_indices()
        .filter(|(_, character)| is_drawn(*character))
        .filter_map(move |(offset, character)| {
            let glyph = font.glyph(character)?;

            let start = pen;
            pen += glyph.advance + tracking;

            Some((offset, glyph, start))
        })
}

/// The width of `text` in logical pixels.
pub(crate) fn measure(font: &Font, text: &str) -> f32 {
    measure_tracked(font, text, 0.0)
}

/// The width of `text` with `tracking` extra logical pixels between letters.
pub(crate) fn measure_tracked(font: &Font, text: &str, tracking: f32) -> f32 {
    layout(font, text, tracking)
        .last()
        .map_or(0.0, |(_, glyph, start)| start + glyph.advance)
}

/// The byte index whose caret position is nearest to `x` logical pixels from the start of `text`.
pub(crate) fn index_at(font: &Font, text: &str, x: f32) -> usize {
    for (offset, glyph, start) in layout(font, text, 0.0) {
        if x < start + glyph.advance * 0.5 {
            return offset;
        }
    }

    text.len()
}

/// Draws `text` with its baseline starting at `baseline`.
pub(crate) fn draw(list: &mut DrawList, font: &Font, baseline: Vec2, text: &str, color: Color) {
    draw_tracked(list, font, baseline, text, 0.0, color);
}

/// Draws `text` with `tracking` extra logical pixels between letters.
pub(crate) fn draw_tracked(
    list: &mut DrawList,
    font: &Font,
    baseline: Vec2,
    text: &str,
    tracking: f32,
    color: Color,
) {
    if color.a == 0 {
        return;
    }

    draw_colored(list, font, baseline, text, tracking, |_| color);
}

/// Draws `text` with a colour for each letter. `color_at` gets the byte offset of the letter.
pub(crate) fn draw_colored(
    list: &mut DrawList,
    font: &Font,
    baseline: Vec2,
    text: &str,
    tracking: f32,
    mut color_at: impl FnMut(usize) -> Color,
) {
    let Some(texture) = font.texture() else {
        return;
    };

    let baseline = Vec2::new(list.snap(baseline.x), list.snap(baseline.y));

    for (offset, glyph, start) in layout(font, text, tracking) {
        if glyph.bounds.is_empty() {
            continue;
        }

        let x = list.snap(baseline.x + start + glyph.bounds.x);
        let y = list.snap(baseline.y + glyph.bounds.y);
        list.add_glyph_quad(
            Rect::new(x, y, glyph.bounds.w, glyph.bounds.h),
            texture,
            glyph.uv,
            color_at(offset),
        );
    }
}

/// Draws the letters of a sample that fit in `max_width`, with its baseline starting at `baseline`.
pub(crate) fn draw_sample(
    list: &mut DrawList,
    fonts: &Fonts,
    baseline: Vec2,
    sample: &FontSample,
    max_width: f32,
    color: Color,
) {
    // Samples share the atlas of the interface's own fonts.
    let Some(texture) = fonts.body.texture() else {
        return;
    };

    let baseline_y = list.snap(baseline.y);

    let fitting = sample
        .glyphs
        .iter()
        .take_while(|(bounds, _)| bounds.right() <= max_width);

    for (bounds, uv) in fitting {
        let x = list.snap(baseline.x + bounds.x);
        let y = list.snap(baseline_y + bounds.y);

        list.add_glyph_quad(Rect::new(x, y, bounds.w, bounds.h), texture, *uv, color);
    }
}

/// The longest prefix of `text` that fits in `max_width` with an ellipsis after it, or all of
/// `text` if it fits.
///
/// Returns the prefix and whether it was cut short.
pub(crate) fn truncate<'a>(font: &Font, text: &'a str, max_width: f32) -> (&'a str, bool) {
    /// Room that was measured for exactly this text can lose a fraction of a pixel in layout.
    const ROUNDING: f32 = 0.5;

    if measure(font, text) <= max_width + ROUNDING {
        return (text, false);
    }

    let room = max_width - measure(font, ELLIPSIS);
    let mut end = 0;

    for (offset, glyph, start) in layout(font, text, 0.0) {
        if start + glyph.advance > room {
            break;
        }

        end = offset + text[offset..].chars().next().map_or(0, char::len_utf8);
    }

    (text[..end].trim_end(), true)
}

/// Draws `text`, ending it with an ellipsis if it is wider than `max_width`.
///
/// Cut-short text is reported to the draw list's truncation probe, so a tooltip can show all of it.
pub(crate) fn draw_truncated(
    list: &mut DrawList,
    font: &Font,
    baseline: Vec2,
    text: &str,
    max_width: f32,
    color: Color,
) {
    let (shown, truncated) = truncate(font, text, max_width);
    if !truncated {
        draw(list, font, baseline, text, color);
        return;
    }

    draw(list, font, baseline, shown, color);
    let ellipsis_x = baseline.x + measure(font, shown);
    draw(
        list,
        font,
        Vec2::new(ellipsis_x, baseline.y),
        ELLIPSIS,
        color,
    );

    let bounds = Rect::new(
        baseline.x,
        baseline.y - font.ascent,
        max_width.max(0.0),
        font.ascent - font.descent,
    );

    list.note_truncated_text(bounds, text);
}

/// Breaks `text` into lines no wider than `max_width`, at spaces where possible and anywhere
/// otherwise.
///
/// Explicit newlines always start a new line.
pub(crate) fn wrap<'a>(font: &Font, text: &'a str, max_width: f32) -> Vec<&'a str> {
    let mut lines = Vec::new();

    for paragraph in text.split('\n') {
        wrap_paragraph(font, paragraph, max_width, &mut lines);
    }

    lines
}

/// Like [`wrap`], for a place with room for `max_lines`. The last line holds everything that is
/// left, so it is wider than `max_width` when the text does not fit.
pub(crate) fn wrap_within<'a>(
    font: &Font,
    text: &'a str,
    max_width: f32,
    max_lines: usize,
) -> Vec<&'a str> {
    let mut lines = wrap(font, text, max_width);

    if lines.len() > max_lines {
        lines.truncate(max_lines);

        if let Some(last) = lines.last_mut() {
            let start = last.as_ptr() as usize - text.as_ptr() as usize;
            *last = &text[start..];
        }
    }

    lines
}

/// Like [`wrap_within`], with lines of about the same length. No word is left alone on the last
/// one, which stands out in centred text.
pub(crate) fn wrap_evenly<'a>(
    font: &Font,
    text: &'a str,
    max_width: f32,
    max_lines: usize,
) -> Vec<&'a str> {
    const PRECISION: f32 = 1.0;

    let count = wrap(font, text, max_width).len();
    if count < 2 || count > max_lines {
        return wrap_within(font, text, max_width, max_lines);
    }

    // The narrowest width with as many lines makes them the most alike. No word is broken for it.
    let mut too_narrow = text
        .split_whitespace()
        .map(|word| measure(font, word))
        .fold(0.0, f32::max);

    let mut wide_enough = max_width;

    while wide_enough - too_narrow > PRECISION {
        let width = too_narrow.midpoint(wide_enough);

        if wrap(font, text, width).len() > count {
            too_narrow = width;
        } else {
            wide_enough = width;
        }
    }

    wrap(font, text, wide_enough)
}

fn wrap_paragraph<'a>(font: &Font, paragraph: &'a str, max_width: f32, lines: &mut Vec<&'a str>) {
    let mut rest = paragraph;

    loop {
        if measure(font, rest) <= max_width || rest.is_empty() {
            lines.push(rest);
            return;
        }

        // The longest prefix that fits, then back off to the last space inside it.
        let fitting = longest_fitting_prefix(font, rest, max_width);
        let break_at = rest[..fitting]
            .rfind(' ')
            .filter(|&space| space > 0)
            .unwrap_or(fitting);

        lines.push(rest[..break_at].trim_end());
        rest = rest[break_at..].trim_start();
    }
}

/// The length in bytes of the longest prefix of `text` that fits in `max_width`, at least one
/// character.
fn longest_fitting_prefix(font: &Font, text: &str, max_width: f32) -> usize {
    let mut end = 0;

    for (offset, glyph, start) in layout(font, text, 0.0) {
        let next = offset + text[offset..].chars().next().map_or(0, char::len_utf8);
        if start + glyph.advance > max_width && end > 0 {
            break;
        }

        end = next;
    }

    end.max(text.chars().next().map_or(0, char::len_utf8))
}

/// Draws wrapped text, at most `max_lines` lines, truncating the last one. Returns the height used.
pub(crate) fn draw_wrapped(
    list: &mut DrawList,
    font: &Font,
    first_baseline: Vec2,
    max_width: f32,
    text: &str,
    color: Color,
    max_lines: usize,
) -> f32 {
    let lines = wrap_within(font, text, max_width, max_lines);

    for (index, line) in lines.iter().enumerate() {
        let baseline = Vec2::new(
            first_baseline.x,
            first_baseline.y + font.line_height() * index as f32,
        );

        draw_truncated(list, font, baseline, line, max_width, color);
    }

    font.line_height() * lines.len() as f32
}

/// The system's own font at the usual sizes, for tests that depend on real letters.
#[cfg(test)]
pub(crate) fn test_fonts() -> Fonts {
    let sources = FontSources {
        regular: crate::platform::system_fonts()
            .expect("the system has a font")
            .regular,
        strong: None,
        fallbacks: Vec::new(),
    };

    let em_share = EmShare::of(&sources.regular).expect("it can be read");

    Fonts::load(&sources, em_share, FontSizes::default(), 1.0).expect("it can be used")
}

#[cfg(test)]
mod tests {
    use super::*;

    const MESSAGE: &str = "The disk is used by another program. Close it there first.";

    #[test]
    fn even_lines_leave_no_word_alone() {
        let fonts = test_fonts();
        let font = &fonts.body;

        // Only the last word does not fit on the first line.
        let width = measure(font, MESSAGE) - 1.0;
        assert_eq!(wrap(font, MESSAGE, width).last(), Some(&"first."));

        let lines = wrap_evenly(font, MESSAGE, width, 3);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines.join(" "), MESSAGE);
        assert!(measure(font, lines[1]) > width * 0.4, "{lines:?}");
    }

    #[test]
    fn a_text_that_fits_on_one_line_stays_there() {
        let fonts = test_fonts();
        let width = measure(&fonts.body, MESSAGE);

        assert_eq!(wrap_evenly(&fonts.body, MESSAGE, width, 3), [MESSAGE]);
    }
}
