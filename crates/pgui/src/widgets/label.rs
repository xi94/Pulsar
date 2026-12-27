//! Text.

use std::borrow::Cow;

use crate::style::TextStyle;
use crate::text::{measure_tracked, wrap_evenly, wrap_within};
use crate::ui::{Align, Align2, Context, Response, Sense, Ui, Widget};
use crate::{Color, Rect, Vec2};

/// The offset and the strength of the text shadow.
const SHADOW_DROP: f32 = 1.0;
const SHADOW_SHARE: f32 = 0.6;

/// Which theme colour a label uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TextTone {
    /// The main text colour.
    #[default]
    Normal,

    /// Dimmer, for secondary information.
    Dim,

    /// Faintest, for hints and metadata.
    Faint,

    /// The accent colour.
    Accent,

    /// For what went wrong.
    Error,

    /// For what went well.
    Success,
}

impl TextTone {
    pub(super) fn color(self, ui: &Ui<'_>) -> Color {
        let theme = ui.theme();

        match self {
            Self::Normal => theme.text,
            Self::Dim => theme.text_dim,
            Self::Faint => theme.text_faint,
            Self::Accent => ui.style().accent,
            Self::Error => theme.error,
            Self::Success => theme.success,
        }
    }
}

/// A line of text, which ends in an ellipsis where it has too little room. It becomes a paragraph
/// with [`wrap`](Self::wrap), as the shortcuts such as `ui.label("Text")` do by themselves.
#[derive(Debug, Clone)]
#[must_use = "add it with `ui.add(...)`"]
pub struct Label {
    text: String,
    style: TextStyle,
    smaller: Option<TextStyle>,
    tone: TextTone,
    color: Option<Color>,
    wrap: bool,
    max_lines: usize,
    tracking: f32,
    uppercase: bool,
    align: Align,
    width: Option<f32>,
    cut_start: bool,
    has_shadow: bool,
}

impl Label {
    /// Body text.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            style: TextStyle::Body,
            smaller: None,
            tone: TextTone::Normal,
            color: None,
            wrap: false,
            max_lines: usize::MAX,
            tracking: 0.0,
            uppercase: false,
            align: Align::Start,
            width: None,
            cut_start: false,
            has_shadow: false,
        }
    }

    /// Sets the text style ([`TextStyle::Body`] by default).
    pub fn style(mut self, style: TextStyle) -> Self {
        self.style = style;
        self
    }

    /// Sets which theme colour the text has.
    pub fn tone(mut self, tone: TextTone) -> Self {
        self.tone = tone;
        self
    }

    /// Dim text.
    pub fn dim(self) -> Self {
        self.tone(TextTone::Dim)
    }

    /// Faint text.
    pub fn faint(self) -> Self {
        self.tone(TextTone::Faint)
    }

    /// An explicit colour, overriding the tone.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Uses `style` instead when there is too little room for the text in its own.
    pub fn or_smaller(mut self, style: TextStyle) -> Self {
        self.smaller = Some(style);
        self
    }

    /// Wraps the text to the available width instead of cutting it short.
    pub fn wrap(mut self) -> Self {
        self.wrap = true;
        self
    }

    /// Wraps to at most `lines` lines.
    pub fn max_lines(mut self, lines: usize) -> Self {
        self.wrap = true;
        self.max_lines = lines.max(1);
        self
    }

    /// Small tracked capitals, for section headings.
    pub fn small_caps(mut self, tracking: f32) -> Self {
        self.uppercase = true;
        self.tracking = tracking;
        self
    }

    /// Aligns the text within the width it is given, and every line of it when it wraps. Centred
    /// lines are about the same length.
    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    /// Takes exactly `width`, whatever the text needs, so that what follows lines up in every row.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Cuts the beginning instead of the end when the text is too long. For paths, where the last
    /// part says the most.
    pub fn cut_start(mut self) -> Self {
        self.cut_start = true;
        self
    }

    /// Puts a faint shadow under the text, so it stands out from a picture behind it.
    pub fn over_picture(mut self) -> Self {
        self.has_shadow = true;
        self
    }

    /// The text as it is drawn, before it is cut to fit.
    pub(super) fn shown_text(&self) -> Cow<'_, str> {
        if self.uppercase {
            self.text.to_uppercase().into()
        } else {
            self.text.as_str().into()
        }
    }

    /// The extra space between letters.
    pub(super) fn letter_spacing(&self) -> f32 {
        self.tracking
    }

    /// The width of the text on one line.
    pub fn natural_width(&self, ctx: &Context) -> f32 {
        let text = self.shown_text();

        match ctx.fonts() {
            Some(fonts) if self.tracking > 0.0 => {
                measure_tracked(self.style.font(fonts), &text, self.tracking)
            }
            _ => ctx.text_width(self.style, &text),
        }
    }

    /// The height of the text at `width`.
    pub(super) fn height_in(&self, ctx: &Context, width: f32) -> f32 {
        let line = ctx.line_height(self.style);

        if self.wrap && self.natural_width(ctx) > width {
            line * self.lines_in(ctx, &self.shown_text(), width).len() as f32
        } else {
            line
        }
    }

    /// `text` broken into the lines it has at `width`.
    fn lines_in<'t>(&self, ctx: &Context, text: &'t str, width: f32) -> Vec<&'t str> {
        let Some(fonts) = ctx.fonts() else {
            return vec![text];
        };

        let font = self.style.font(fonts);
        if self.align == Align::Center {
            wrap_evenly(font, text, width, self.max_lines)
        } else {
            wrap_within(font, text, width, self.max_lines)
        }
    }

    pub(super) fn text_style(&self) -> TextStyle {
        self.style
    }

    pub(super) fn resolved_color(&self, ui: &Ui<'_>) -> Color {
        self.color.unwrap_or_else(|| self.tone.color(ui))
    }
}

impl Widget for Label {
    fn ui(mut self, ui: &mut Ui<'_>) -> Response {
        let color = self.resolved_color(ui);
        let room = self
            .width
            .unwrap_or(f32::INFINITY)
            .min(ui.available_width());

        if let Some(smaller) = self.smaller
            && self.natural_width(ui.ctx()) > room
        {
            self.style = smaller;
        }

        let text = if self.cut_start {
            without_start(ui, self.style, &self.text, room).into()
        } else {
            self.shown_text()
        };

        let line = ui.ctx().line_height(self.style);
        let natural = self.natural_width(ui.ctx());

        let align = Align2 {
            x: self.align,
            y: Align::Center,
        };

        if self.wrap && natural > room {
            let lines = self.lines_in(ui.ctx(), &text, room);
            let size = Vec2::new(room, line * lines.len() as f32);
            let response = ui.allocate(size, Sense::DISPLAY);

            let mut painter = ui.painter();
            let mut row = Rect::new(response.rect.x, response.rect.y, room, line);
            for text in lines {
                painter.text_in(row, align, self.style, text, color);
                row.y += line;
            }

            return response;
        }

        let is_justified = ui.layout().cross_justify && !ui.layout().direction.is_horizontal();
        let width = if is_justified || self.width.is_some() {
            room
        } else {
            natural.min(room)
        };

        let response = ui.allocate(Vec2::new(width, line), Sense::DISPLAY);

        let mut painter = ui.painter();
        if self.has_shadow {
            let shadow = painter.theme().surface.faded_by(SHADOW_SHARE);
            let below = response.rect.translate(Vec2::new(0.0, SHADOW_DROP));
            painter.text_tracked_in(below, align, self.style, &text, self.tracking, shadow);
        }

        painter.text_tracked_in(
            response.rect,
            align,
            self.style,
            &text,
            self.tracking,
            color,
        );

        response
    }
}

/// The end of `text` that fits in `room`, after an ellipsis if anything had to go.
fn without_start(ui: &Ui<'_>, style: TextStyle, text: &str, room: f32) -> String {
    const ELLIPSIS: &str = "\u{2026}";

    if ui.ctx().text_width(style, text) <= room {
        return text.to_owned();
    }

    let room = room - ui.ctx().text_width(style, ELLIPSIS);
    let rest = text
        .char_indices()
        .map(|(start, _)| &text[start..])
        .find(|rest| ui.ctx().text_width(style, rest) <= room)
        .unwrap_or_default();

    format!("{ELLIPSIS}{rest}")
}

impl Ui<'_> {
    /// Body text, over as many lines as it takes.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # struct Form { clicks: u32 }
    /// # impl Form { fn show(&mut self, ui: &mut Ui<'_>) {
    /// ui.label("Hello");
    /// ui.label(format!("Clicked {} times", self.clicks));
    /// # }}
    /// ```
    pub fn label(&mut self, text: impl Into<String>) -> Response {
        self.add(Label::new(text).wrap())
    }

    /// Dim secondary text.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # fn show(ui: &mut Ui<'_>) {
    /// ui.weak("Last saved yesterday");
    /// # }
    /// ```
    pub fn weak(&mut self, text: impl Into<String>) -> Response {
        self.add(Label::new(text).style(TextStyle::Secondary).dim().wrap())
    }

    /// Bold body text.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # fn show(ui: &mut Ui<'_>) {
    /// ui.strong("Total");
    /// # }
    /// ```
    pub fn strong(&mut self, text: impl Into<String>) -> Response {
        self.add(Label::new(text).style(TextStyle::BodyStrong).wrap())
    }

    /// A section title.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # fn show(ui: &mut Ui<'_>) {
    /// ui.heading("Settings");
    /// # }
    /// ```
    pub fn heading(&mut self, text: impl Into<String>) -> Response {
        self.add(Label::new(text).style(TextStyle::TitleStrong).wrap())
    }

    /// A page title.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # fn show(ui: &mut Ui<'_>) {
    /// ui.display("Welcome");
    /// # }
    /// ```
    pub fn display(&mut self, text: impl Into<String>) -> Response {
        self.add(Label::new(text).style(TextStyle::Display).wrap())
    }

    /// A small-capitals heading for a group of settings or a table column.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # fn show(ui: &mut Ui<'_>) {
    /// ui.small_caps("Account");
    /// # }
    /// ```
    pub fn small_caps(&mut self, text: impl Into<String>) -> Response {
        self.add(
            Label::new(text)
                .style(TextStyle::CaptionStrong)
                .faint()
                .small_caps(1.1),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RawInput;

    #[test]
    fn a_title_without_room_uses_its_smaller_style() {
        let mut ctx = Context::new();
        let title = || {
            Label::new("League of Legends")
                .style(TextStyle::Display)
                .or_smaller(TextStyle::TitleStrong)
        };

        let full = ctx.text_width(TextStyle::Display, "League of Legends");
        let smaller = ctx.text_width(TextStyle::TitleStrong, "League of Legends");

        ctx.run(RawInput::default(), |ui| {
            assert_eq!(ui.add(title().width(full)).rect.w, full);
            assert_eq!(ui.row(40.0, |ui| ui.add(title())).inner.rect.w, full);

            let tight = ui.add(title().width(full - 1.0)).rect;
            assert_eq!(tight.h, ui.ctx().line_height(TextStyle::TitleStrong));
            assert!(smaller <= tight.w);
        });
    }
}
