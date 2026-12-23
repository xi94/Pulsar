//! Short messages: the notice with a small glyph and the message of an empty page.

use crate::style::TextStyle;
use crate::ui::{Align, Align2, Layout, Response, Sense, Ui, Widget};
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

/// One line of text after a small glyph, for problems next to the field they are about.
#[derive(Debug, Clone)]
#[must_use = "add it with `ui.add(...)`"]
pub struct Notice {
    kind: NoticeKind,
    text: String,
    style: TextStyle,
    color: Option<Color>,
}

impl Notice {
    /// A problem, in the error colour.
    pub fn alert(text: impl Into<String>) -> Self {
        Self {
            kind: NoticeKind::Alert,
            text: text.into(),
            style: TextStyle::Secondary,
            color: None,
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

    pub fn style(mut self, style: TextStyle) -> Self {
        self.style = style;
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

impl Widget for Notice {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        const GLYPH_SHARE: f32 = 0.9;
        const GLYPH_GAP: f32 = 6.0;
        const ALERT_INSET: f32 = 0.06;

        let line = ui.ctx().line_height(self.style);
        let glyph = (line * GLYPH_SHARE).round();
        let text_width = ui.ctx().text_width(self.style, &self.text);
        let width = (glyph + GLYPH_GAP + text_width).min(ui.available_width());

        let response = ui.allocate(Vec2::new(width, line), Sense::DISPLAY);

        let theme = *ui.theme();
        let color = self.color.unwrap_or(match self.kind {
            NoticeKind::Alert => theme.error,
            NoticeKind::CapsLock => theme.caution(),
            NoticeKind::Success => theme.success,
        });

        let mut text_area = response.rect;
        let glyph_area = text_area.split_left(glyph).centered(glyph, glyph);
        text_area.split_left(GLYPH_GAP);

        let mut painter = ui.painter();
        match self.kind {
            NoticeKind::Alert => painter.alert(glyph_area.inset(glyph * ALERT_INSET), color),
            NoticeKind::CapsLock => painter.caps_lock(glyph_area, color),
            NoticeKind::Success => painter.check(glyph_area, color),
        }

        painter.text_in(
            text_area,
            Align2::LEFT_CENTER,
            self.style,
            &self.text,
            color,
        );

        response
    }
}

impl Ui<'_> {
    /// A title and a hint in the middle of the space left, for pages with nothing on them.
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
