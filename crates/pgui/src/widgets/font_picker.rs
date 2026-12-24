//! Picking one of the installed fonts.

use crate::containers::ScrollArea;
use crate::overlays::Popup;
use crate::style::TextStyle;
use crate::style::visuals::HAIR;
use crate::text::{InstalledFont, InstalledFonts, SampleState};
use crate::ui::{Align2, Id, Layout, Response, Sense, Ui, Widget};
use crate::widgets::TextEdit;
use crate::widgets::picker_button::{PICKER_BUTTON, POPUP_MARGIN, picker_button, picker_width};
use crate::{Color, Rect, Vec2};

const MIN_WIDTH: f32 = 320.0;
const SEARCH_HEIGHT: f32 = 38.0;
const VISIBLE_ROWS: usize = 8;
const LIST_PADDING: f32 = 6.0;
const ROW_HEIGHT: f32 = 36.0;

const ROW_PADDING: f32 = 12.0;
const CHECK: f32 = 14.0;

/// The width of the list besides the names in it.
const AROUND_NAMES: f32 = (LIST_PADDING + ROW_PADDING) * 2.0 + CHECK + ROW_PADDING;

/// A button that shows a font and opens a popup with every font on this computer. Each is written
/// in its own face, and a search is above them.
///
/// It is bound to a font's [`file`](InstalledFont::file), which is what
/// [`Style::font`](crate::Style::font) takes. A font that turns out to be unusable cannot be
/// picked.
///
/// ```
/// use pgui::prelude::*;
///
/// fn font_option(ui: &mut Ui<'_>, font: &mut String) {
///     if ui.add(FontPicker::new("font", font)).changed() {
///         ui.ctx_mut().style_mut().font = Some(font.clone());
///     }
/// }
/// ```
#[derive(Debug)]
#[must_use = "add it with `ui.add(...)`"]
pub struct FontPicker<'a> {
    id_salt: Id,
    font: &'a mut String,
    button_size: Vec2,
}

/// The search text of the open popup.
#[derive(Debug, Clone, Default)]
struct Query(String);

impl<'a> FontPicker<'a> {
    /// A button that shows the name of `font` and opens a list to pick another.
    pub fn new(id_salt: impl std::hash::Hash, font: &'a mut String) -> Self {
        Self {
            id_salt: Id::new(id_salt),
            font,
            button_size: PICKER_BUTTON,
        }
    }

    /// Sets the size of the button that opens the list.
    pub fn button_size(mut self, size: Vec2) -> Self {
        self.button_size = size;
        self
    }

    /// The width at which the button shows the whole name of the font, once the fonts are found.
    pub fn natural_width(&self, ui: &mut Ui<'_>) -> f32 {
        let fonts = ui.ctx_mut().installed_fonts();
        let picked = fonts.as_deref().and_then(|fonts| self.picked_in(fonts));

        // The picked font is usually the one that everything is written in.
        let name = picked.map_or(0.0, |font| ui.ctx().text_width(TextStyle::Body, &font.name));
        picker_width(name)
    }

    fn show_button(
        &self,
        ui: &mut Ui<'_>,
        id: Id,
        is_open: bool,
        fonts: Option<&InstalledFonts>,
    ) -> Response {
        let (response, content) = picker_button(ui, id, self.button_size, is_open);
        let ink = ui.theme().text;

        // The file's name stands in until the fonts are found.
        let Some(picked) = fonts.and_then(|fonts| self.picked_in(fonts)) else {
            let style = TextStyle::Secondary;
            ui.painter()
                .text_in(content, Align2::LEFT_CENTER, style, self.font, ink);

            return response;
        };

        let sample = sample_of(ui, picked);
        paint_font(ui, content, picked, &sample, ink);
        response
    }

    /// Shows the search and the fonts. Returns whether one was picked.
    fn show_fonts(
        &mut self,
        ui: &mut Ui<'_>,
        id: Id,
        has_just_opened: bool,
        fonts: Option<&InstalledFonts>,
    ) -> bool {
        const SEARCH_LENGTH: usize = 48;

        let mut query = ui
            .ctx_mut()
            .memory_mut()
            .take::<Query>(id)
            .unwrap_or_default();

        let search = TextEdit::new(&mut query.0)
            .hint("Search fonts")
            .id_salt(id)
            .text_style(TextStyle::Secondary)
            .max_length(SEARCH_LENGTH)
            .height(SEARCH_HEIGHT)
            .search()
            .frameless()
            .focus_when(has_just_opened)
            .leaves_on_keys();

        let search = ui.add(search);
        let hair = ui.theme().tint(HAIR);
        ui.painter().hline(
            search.rect.x,
            search.rect.right(),
            search.rect.bottom(),
            hair,
        );

        // The popup keeps its size while the search narrows the list down.
        let window = ui.ctx().screen_rect().h;
        let room = window - SEARCH_HEIGHT - (POPUP_MARGIN + LIST_PADDING) * 2.0;
        let height = (VISIBLE_ROWS as f32 * ROW_HEIGHT).min(room);
        let list = ui.allocate_space(Vec2::new(list_width(ui), height + LIST_PADDING * 2.0));
        let list = list.inset(LIST_PADDING);

        let found = matching(fonts, &query.0);
        ui.ctx_mut().memory_mut().insert(id, query);

        if found.is_empty() {
            let text = match fonts {
                None => "Finding fonts\u{2026}",
                Some(fonts) if fonts.as_slice().is_empty() => "No fonts found",
                Some(_) => "No matching fonts",
            };

            let ink = ui.theme().text_faint;
            ui.painter()
                .text_in(list, Align2::CENTER, TextStyle::Secondary, text, ink);

            return false;
        }

        self.show_list(ui, list, &found, has_just_opened, search.changed())
    }

    fn show_list(
        &mut self,
        ui: &mut Ui<'_>,
        area: Rect,
        found: &[&InstalledFont],
        reveals_picked: bool,
        rewinds: bool,
    ) -> bool {
        let bar_width = ui.style().spacing.scrollbar_width;
        let is_scrolling = found.len() as f32 * ROW_HEIGHT > area.h;
        let mut width = area.w;
        if is_scrolling {
            width -= bar_width + LIST_PADDING;
        }

        let mut scroll = ScrollArea::vertical()
            .id_salt("fonts")
            .bleed(LIST_PADDING)
            .content_height(found.len() as f32 * ROW_HEIGHT);

        if rewinds {
            scroll = scroll.jump_to(0.0);
        } else if reveals_picked
            && let Some(index) = found.iter().position(|font| self.is_picked(font))
        {
            let above = (area.h - ROW_HEIGHT) * 0.5;
            scroll = scroll.jump_to(index as f32 * ROW_HEIGHT - above);
        }

        let mut has_changed = false;
        let mut list = ui.child(area, Layout::top_down());

        scroll.show(&mut list, |ui| {
            ui.set_spacing(0.0);

            for font in found {
                let row = ui
                    .allocate_space(Vec2::new(width, ROW_HEIGHT))
                    .with_size(width, ROW_HEIGHT);

                if ui.is_visible(row) && self.show_row(ui, row, font) {
                    self.font.clone_from(&font.file);
                    has_changed = true;
                }
            }
        });

        has_changed
    }

    /// Shows one font. Returns whether it was picked.
    fn show_row(&self, ui: &mut Ui<'_>, row: Rect, font: &InstalledFont) -> bool {
        const HOVER_SHARE: f32 = 0.04;
        const PICKED_SHARE: f32 = 0.08;

        let is_picked = self.is_picked(font);
        let mut line = row.inset_xy(ROW_PADDING, 0.0);
        let check = line.split_right(CHECK).centered(CHECK, CHECK);
        line.split_right(ROW_PADDING);

        let sample = sample_of(ui, font);
        let is_usable = !matches!(sample, SampleState::Unusable);

        let id = ui.make_id(&font.file);
        let sense = if is_usable {
            Sense::CLICK
        } else {
            Sense::HOVER
        };

        let response = ui.interact(row, id, sense);
        let hover = ui.ctx_mut().animate_bool(id, is_usable && response.hovered);

        let theme = *ui.theme();
        let (lit, share) = if is_picked {
            (1.0, PICKED_SHARE)
        } else {
            (hover, HOVER_SHARE)
        };

        let ink = if is_usable {
            theme.text_dim.mix(theme.text, lit)
        } else {
            theme.text_faint
        };

        let radius = ui.style().radii.control;
        let mut painter = ui.painter();
        painter.rect(row, radius, theme.tint(share * lit));
        if is_picked {
            painter.check(check, theme.text);
        }

        paint_font(ui, line, font, &sample, ink);
        response.clicked()
    }

    fn picked_in<'f>(&self, fonts: &'f InstalledFonts) -> Option<&'f InstalledFont> {
        fonts.as_slice().iter().find(|font| self.is_picked(font))
    }

    fn is_picked(&self, font: &InstalledFont) -> bool {
        font.file.eq_ignore_ascii_case(self.font)
    }
}

impl Widget for FontPicker<'_> {
    fn ui(mut self, ui: &mut Ui<'_>) -> Response {
        let id = ui.make_id(("font_picker", self.id_salt));
        let popup = id.with("popup");
        let is_open = ui.ctx().is_popup_open(popup);

        let fonts = ui.ctx_mut().installed_fonts();
        let fonts = fonts.as_deref();
        let mut response = self.show_button(ui, id, is_open, fonts);

        let has_just_opened = response.clicked();
        if has_just_opened {
            ui.ctx_mut().memory_mut().insert(id, Query::default());
            ui.ctx_mut().open_popup(popup);
        }

        let is_picked = Popup::below(popup, response.rect)
            .min_width(list_width(ui))
            .padding(0.0)
            .show(ui, |ui| self.show_fonts(ui, id, has_just_opened, fonts))
            .unwrap_or_default();

        if is_picked {
            ui.ctx_mut().close_popup();
            response.mark_changed();
        }

        response
    }
}

/// The width of the list, which has room for the names of most fonts at any text size.
fn list_width(ui: &Ui<'_>) -> f32 {
    const LETTER: &str = "0";
    const LETTERS: f32 = 32.0;

    let names = ui.ctx().text_width(TextStyle::Body, LETTER) * LETTERS;
    let widest = ui.ctx().screen_rect().w - POPUP_MARGIN * 2.0;

    (names + AROUND_NAMES).min(widest).max(MIN_WIDTH).floor()
}

/// The name of a font in its own face, once that is drawn.
fn sample_of(ui: &Ui<'_>, font: &InstalledFont) -> SampleState {
    let sample = ui.ctx().fonts().map_or(SampleState::Pending, |fonts| {
        fonts.sample(font.path(), &font.name)
    });

    if matches!(sample, SampleState::Pending) {
        ui.ctx().request_repaint();
    }

    sample
}

/// Writes the name of a font in its own face, or in the usual one until that is ready.
fn paint_font(ui: &mut Ui<'_>, area: Rect, font: &InstalledFont, sample: &SampleState, ink: Color) {
    let mut painter = ui.painter();

    if let SampleState::Ready(sample) = sample {
        painter.font_sample(area, sample, ink);
    } else {
        painter.text_in(area, Align2::LEFT_CENTER, TextStyle::Body, &font.name, ink);
    }
}

fn matching<'f>(fonts: Option<&'f InstalledFonts>, query: &str) -> Vec<&'f InstalledFont> {
    let Some(fonts) = fonts else {
        return Vec::new();
    };

    let wanted = query.trim().to_lowercase();
    fonts
        .as_slice()
        .iter()
        .filter(|font| font.name.to_lowercase().contains(&wanted))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::event::{InputEvent, Modifiers};
    use crate::ui::RawInput;

    #[test]
    fn the_search_keeps_what_is_typed() {
        let mut font = String::from("segoeui.ttf");
        let mut ctx = crate::Context::new();
        let mut place = Vec2::new(1.0, 1.0);
        let mut query_id = Id::ROOT;

        let mut show = |ctx: &mut crate::Context, events: Vec<InputEvent>| {
            let input = RawInput {
                screen_size: Vec2::new(600.0, 600.0),
                events,
                ..RawInput::default()
            };

            ctx.run(input, |ui| {
                let picker = FontPicker::new("font", &mut font);
                query_id = ui.make_id(("font_picker", picker.id_salt));
                place = ui.add(picker).rect.center();
            });

            (place, query_id)
        };

        let (position, id) = show(&mut ctx, Vec::new());
        show(&mut ctx, vec![InputEvent::PointerMove { position }]);
        show(
            &mut ctx,
            vec![InputEvent::PointerDown {
                position,
                modifiers: Modifiers::default(),
            }],
        );

        show(&mut ctx, vec![InputEvent::PointerUp { position }]);
        assert!(ctx.any_popup_open());

        // The frames in between are what used to lose the text.
        for letter in ['a', 'r', 'i'] {
            show(&mut ctx, vec![InputEvent::Character(letter)]);
            show(&mut ctx, Vec::new());
        }

        let query = ctx.memory().get::<Query>(id).unwrap_or_default();
        assert_eq!(query.0, "ari");
    }
}
