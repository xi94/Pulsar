//! Titles with something to say about them: at the top of a dialog and above a field.

use crate::Vec2;
use crate::style::TextStyle;
use crate::ui::{Context, Layout, Response, Ui, Widget};
use crate::widgets::{Label, Notice};

/// A few words about a title, either plain or with the glyph of a [`Notice`].
#[derive(Debug, Clone)]
pub enum Remark {
    /// Plain text.
    Text(Label),

    /// Text after a glyph, for problems and the like.
    Notice(Notice),
}

impl From<Label> for Remark {
    fn from(label: Label) -> Self {
        Self::Text(label.wrap())
    }
}

impl From<Notice> for Remark {
    fn from(notice: Notice) -> Self {
        Self::Notice(notice.wrap())
    }
}

impl Remark {
    fn natural_width(&self, ctx: &Context) -> f32 {
        match self {
            Self::Text(label) => label.natural_width(ctx),
            Self::Notice(notice) => notice.natural_width(ctx),
        }
    }

    fn height_in(&self, ctx: &Context, width: f32) -> f32 {
        match self {
            Self::Text(label) => label.height_in(ctx, width),
            Self::Notice(notice) => notice.height_in(ctx, width),
        }
    }
}

impl Widget for Remark {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        match self {
            Self::Text(label) => ui.add(label),
            Self::Notice(notice) => ui.add(notice),
        }
    }
}

/// The title of a dialog with a line about it below. Long ones take more lines.
///
/// It says how high it gets before it is shown, so that a row can make room for it.
///
/// ```
/// use pgui::prelude::*;
///
/// fn dialog_head(ui: &mut Ui<'_>, logo: Texture) {
///     const LOGO: f32 = 40.0;
///
///     let text = Label::new("It takes about a minute").style(TextStyle::Secondary);
///     let head = TitleBlock::new("Install the update", text.dim());
///
///     let width = ui.available_width() - LOGO - ui.spacing();
///     let height = head.height(ui, width).max(LOGO);
///
///     ui.row(height, |ui| {
///         ui.image(logo, Vec2::new(LOGO, LOGO));
///         head.show(ui, width);
///     });
/// }
/// ```
#[derive(Debug, Clone)]
#[must_use = "show it with `.show(ui, ...)`"]
pub struct TitleBlock {
    title: Label,
    remark: Remark,
}

impl TitleBlock {
    const LINE_GAP: f32 = 2.0;

    /// A `title` with `remark` below it.
    pub fn new(title: impl Into<String>, remark: impl Into<Remark>) -> Self {
        Self {
            title: Label::new(title).style(TextStyle::TitleStrong).wrap(),
            remark: remark.into(),
        }
    }

    /// The height it takes at `width`.
    pub fn height(&self, ui: &Ui<'_>, width: f32) -> f32 {
        let title = self.title.height_in(ui.ctx(), width);
        let remark = self.remark.height_in(ui.ctx(), width);

        title + Self::LINE_GAP + remark
    }

    /// Shows it in a box `width` wide.
    pub fn show(self, ui: &mut Ui<'_>, width: f32) -> Response {
        let size = Vec2::new(width, self.height(ui, width));
        let lines = Layout::top_down().with_spacing(Self::LINE_GAP);

        ui.allocate_ui(size, lines, |ui| {
            ui.add(self.title);
            ui.add(self.remark);
        })
        .response
    }
}

/// The name of a field above it, with room for a remark at the other end. The remark moves below
/// the name when the two don't fit next to each other.
///
/// ```
/// use pgui::prelude::*;
///
/// fn password_field(ui: &mut Ui<'_>, password: &mut String) {
///     let mut name = FieldLabel::new("Password");
///     if ui.input().is_caps_lock_on {
///         name = name.remark(Notice::caps_lock("Caps Lock is on").style(TextStyle::Caption));
///     }
///
///     ui.add(name);
///     TextEdit::new(password).password(true).show(ui);
/// }
/// ```
#[derive(Debug, Clone)]
#[must_use = "add it with `ui.add(...)`"]
pub struct FieldLabel {
    name: Label,
    remark: Option<Remark>,
}

impl FieldLabel {
    /// The name of a field or a group of them.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: Label::new(name).style(TextStyle::Secondary).dim(),
            remark: None,
        }
    }

    /// Adds something about the field, such as why its text can't be used.
    pub fn remark(mut self, remark: impl Into<Remark>) -> Self {
        self.remark = Some(remark.into());
        self
    }
}

impl Widget for FieldLabel {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        const GAP: f32 = 8.0;
        const LINE_GAP: f32 = 2.0;

        let line = self.name.height_in(ui.ctx(), f32::INFINITY);
        let name_width = self.name.natural_width(ui.ctx());

        let Some(remark) = self.remark else {
            return ui.row(line, |ui| ui.add(self.name)).response;
        };

        let needed = name_width + GAP + remark.natural_width(ui.ctx());
        if needed <= ui.available_width() {
            return ui
                .row(line, |ui| {
                    ui.add(self.name);
                    ui.with_layout(Layout::right_to_left(), |ui| ui.add(remark));
                })
                .response;
        }

        let below = Layout::top_down().with_spacing(LINE_GAP);
        ui.with_layout(below, |ui| {
            ui.add(self.name);
            ui.add(remark);
        })
        .response
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::*;
    use crate::text::test_fonts;
    use crate::ui::RawInput;

    const LONG: &str = "Your Riot sign-in, and where it shows up in the library";

    fn in_window(width: f32, show: impl FnOnce(&mut Ui<'_>)) {
        const HEIGHT: f32 = 600.0;

        let mut ctx = Context::new();
        ctx.set_fonts(Rc::new(test_fonts()));

        let input = RawInput {
            screen_size: Vec2::new(width, HEIGHT),
            ..RawInput::default()
        };

        ctx.run(input, show);
    }

    #[test]
    fn a_title_block_makes_room_for_every_line() {
        const NARROW: f32 = 160.0;
        const WIDE: f32 = 800.0;

        for remark in [Remark::from(Label::new(LONG)), Notice::alert(LONG).into()] {
            in_window(WIDE, |ui| {
                let head = TitleBlock::new("New account", remark);
                let height = head.height(ui, NARROW);
                assert!(height > head.height(ui, WIDE));

                let shown = head.show(ui, NARROW);
                assert_eq!(shown.rect.h, height);
            });
        }
    }

    #[test]
    fn a_remark_without_room_moves_below_the_name() {
        let height_at = |width: f32| {
            let mut height = 0.0;
            in_window(width, |ui| {
                let label = FieldLabel::new("Riot ID").remark(Label::new(LONG));
                height = ui.add(label).rect.h;
            });

            height
        };

        in_window(800.0, |ui| {
            let line = ui.ctx().line_height(TextStyle::Secondary);
            assert_eq!(height_at(800.0), line);
            assert!(height_at(200.0) > line * 2.0);
        });
    }
}
