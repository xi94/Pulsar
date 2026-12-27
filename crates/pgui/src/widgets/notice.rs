//! Short messages: the notice with a small glyph and the message of an empty page.

use crate::style::TextStyle;
use crate::ui::{Align, Align2, Context, Layout, Response, Sense, Ui, Widget};
use crate::widgets::Label;
use crate::{Color, Vec2};

/// The glyph in front of a [`Notice`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NoticeKind {
    /// An exclamation mark in a ring.
    Alert,

    /// The arrow of a Caps Lock key.
    CapsLock,

    /// A check mark.
    Success,
}

/// The size of the glyph, as a share of the line's height.
const GLYPH_SHARE: f32 = 0.9;
const GLYPH_GAP: f32 = 6.0;

/// A short text after a small glyph, for problems next to the field they are about.
#[derive(Debug, Clone)]
#[must_use = "add it with `ui.add(...)`"]
pub struct Notice {
    kind: NoticeKind,
    text: String,
    style: TextStyle,
    color: Option<Color>,
    wrap: bool,
}

impl Notice {
    /// A problem, in the error colour.
    pub fn alert(text: impl Into<String>) -> Self {
        Self {
            kind: NoticeKind::Alert,
            text: text.into(),
            style: TextStyle::Secondary,
            color: None,
            wrap: false,
        }
    }

    /// A reminder that Caps Lock is on, in the caution colour.
    pub fn caps_lock(text: impl Into<String>) -> Self {
        Self {
            kind: NoticeKind::CapsLock,
            ..Self::alert(text)
        }
    }

    /// Good news, in the success colour.
    pub fn success(text: impl Into<String>) -> Self {
        Self {
            kind: NoticeKind::Success,
            ..Self::alert(text)
        }
    }

    /// Sets the text style ([`TextStyle::Secondary`] by default).
    pub fn style(mut self, style: TextStyle) -> Self {
        self.style = style;
        self
    }

    /// Sets another colour than the kind's own.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Wraps the text to the available width instead of cutting it short.
    pub fn wrap(mut self) -> Self {
        self.wrap = true;
        self
    }

    /// The width of the notice on one line.
    pub(super) fn natural_width(&self, ctx: &Context) -> f32 {
        self.text_start(ctx) + ctx.text_width(self.style, &self.text)
    }

    /// The height of the notice at `width`.
    pub(super) fn height_in(&self, ctx: &Context, width: f32) -> f32 {
        ctx.line_height(self.style) * self.lines_in(ctx, width).len() as f32
    }

    /// The width of the glyph, which is as high as it is wide.
    fn glyph(&self, ctx: &Context) -> f32 {
        (ctx.line_height(self.style) * GLYPH_SHARE).round()
    }

    /// The distance from the notice's left edge to its text.
    fn text_start(&self, ctx: &Context) -> f32 {
        self.glyph(ctx) + GLYPH_GAP
    }

    /// The lines of the text when the notice is `width` wide.
    fn lines_in(&self, ctx: &Context, width: f32) -> Vec<String> {
        if self.wrap && self.natural_width(ctx) > width {
            ctx.wrapped_lines(self.style, &self.text, width - self.text_start(ctx))
        } else {
            vec![self.text.clone()]
        }
    }
}

impl Widget for Notice {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        const ALERT_INSET: f32 = 0.06;

        let line = ui.ctx().line_height(self.style);
        let glyph = self.glyph(ui.ctx());
        let width = self.natural_width(ui.ctx()).min(ui.available_width());
        let lines = self.lines_in(ui.ctx(), width);

        let size = Vec2::new(width, line * lines.len() as f32);
        let response = ui.allocate(size, Sense::DISPLAY);

        let theme = *ui.theme();
        let color = self.color.unwrap_or(match self.kind {
            NoticeKind::Alert => theme.error,
            NoticeKind::CapsLock => theme.caution(),
            NoticeKind::Success => theme.success,
        });

        let mut text_area = response.rect;
        let glyph_strip = text_area.split_left(glyph).split_top(line);
        let glyph_area = glyph_strip.centered(glyph, glyph);
        text_area.split_left(GLYPH_GAP);

        let mut painter = ui.painter();
        match self.kind {
            NoticeKind::Alert => painter.alert(glyph_area.inset(glyph * ALERT_INSET), color),
            NoticeKind::CapsLock => painter.caps_lock(glyph_area, color),
            NoticeKind::Success => painter.check(glyph_area, color),
        }

        for text in &lines {
            let row = text_area.split_top(line);
            painter.text_in(row, Align2::LEFT_CENTER, self.style, text, color);
        }

        response
    }
}

impl Ui<'_> {
    /// A title and a hint in the middle of the space left, for pages with nothing on them.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # fn show(ui: &mut Ui<'_>) {
    /// ui.empty_message("No photos yet", "Drop some here to add them.");
    /// # }
    /// ```
    pub fn empty_message(&mut self, title: &str, hint: &str) {
        self.empty_message_with(title, hint, |_| {});
    }

    /// An [`Ui::empty_message`] with more widgets under it, such as a button that helps.
    pub fn empty_message_with<R>(
        &mut self,
        title: &str,
        hint: &str,
        add: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> R {
        const LINE_GAP: f32 = 4.0;
        const MARGIN: f32 = 16.0;

        let layout = Layout::top_down()
            .with_cross_align(Align::Center)
            .with_spacing(LINE_GAP);

        self.centered_block("empty_message", MARGIN, layout, |ui| {
            ui.add(Label::new(title).dim());

            if !hint.is_empty() {
                ui.add(Label::new(hint).style(TextStyle::Secondary).faint());
            }

            add(ui)
        })
    }
}
