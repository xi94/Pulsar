//! [`Preview`]: a look at something without being able to use it.

use crate::style::Theme;
use crate::style::visuals::HAIR;
use crate::ui::Ui;
use crate::{Rect, Vec2};

/// A window onto widgets that are only looked at, such as a sample of a page beside the options
/// that change it. Nothing in it reacts to the pointer, and nothing reaches past its edges.
///
/// ```
/// use pgui::prelude::*;
///
/// fn button_preview(ui: &mut Ui<'_>) {
///     let size = Vec2::new(ui.available_width(), 120.0);
///
///     Preview::new(size).raised().show(ui, |ui| {
///         ui.button("This is how buttons look");
///     });
/// }
/// ```
#[derive(Debug, Clone, Copy)]
#[must_use = "show it with `.show(ui, ...)`"]
pub struct Preview {
    size: Vec2,
    scale: f32,
    edge: f32,
    is_raised: bool,
    window_scale: Option<f32>,
    has_pattern: bool,
    theme: Option<Theme>,
}

impl Preview {
    /// A preview that takes `size` on the page.
    pub fn new(size: Vec2) -> Self {
        Self {
            size,
            scale: 1.0,
            edge: HAIR,
            is_raised: false,
            window_scale: None,
            has_pattern: true,
            theme: None,
        }
    }

    /// Draws all of it smaller where there is less room than `width`, instead of laying it out
    /// again.
    ///
    /// ```
    /// use pgui::prelude::*;
    ///
    /// fn page_preview(ui: &mut Ui<'_>) {
    ///     let page = Preview::new(Vec2::new(640.0, 400.0)).fit_width(ui.available_width());
    ///
    ///     page.show(ui, |ui| {
    ///         ui.heading("A page that always looks the same");
    ///     });
    /// }
    /// ```
    pub fn fit_width(mut self, width: f32) -> Self {
        self.scale = (width / self.size.x).clamp(0.0, 1.0);
        self
    }

    /// Sets how strong the hairline around it is, as a share of the text colour.
    pub fn edge(mut self, share: f32) -> Self {
        self.edge = share;
        self
    }

    /// Lifts it off the page with a shadow.
    pub fn raised(mut self) -> Self {
        self.is_raised = true;
        self
    }

    /// Shows the upper left part of the window's own background behind the widgets, `scale` times
    /// its size, for something that will lie on it.
    pub fn on_window(mut self, scale: f32) -> Self {
        self.window_scale = Some(scale);
        self
    }

    /// Sets whether the window's background has its pattern here, for pages that go without it.
    pub fn pattern(mut self, has_pattern: bool) -> Self {
        self.has_pattern = has_pattern;
        self
    }

    /// Shows all of it in the colours of another theme, for one that is not in use yet.
    ///
    /// ```
    /// use pgui::prelude::*;
    ///
    /// fn theme_preview(ui: &mut Ui<'_>, theme: Theme) {
    ///     let page = Preview::new(Vec2::new(320.0, 200.0)).theme(theme);
    ///
    ///     page.show(ui, |ui| {
    ///         ui.primary_button("Save");
    ///     });
    /// }
    /// ```
    pub fn theme(mut self, theme: impl Into<Theme>) -> Self {
        self.theme = Some(theme.into());
        self
    }

    /// Shows the preview and returns where it is.
    pub fn show(self, ui: &mut Ui<'_>, add: impl FnOnce(&mut Ui<'_>)) -> Rect {
        match self.theme {
            Some(theme) => ui.with_theme(theme, |ui| self.show_contents(ui, add)),
            None => self.show_contents(ui, add),
        }
    }

    fn show_contents(self, ui: &mut Ui<'_>, add: impl FnOnce(&mut Ui<'_>)) -> Rect {
        let area = ui.allocate_space(self.size * self.scale);
        if area.w <= 0.0 || !ui.is_visible(area) {
            return area;
        }

        let radius = ui.style().radii.panel;
        let window = ui.theme().window;
        let edge = ui.theme().tint(self.edge);

        let mut painter = ui.painter();
        if self.is_raised {
            painter.panel_shadow(area, radius, 1.0);
        }

        match self.window_scale {
            Some(scale) => {
                painter.window_miniature(area, radius, scale * self.scale, self.has_pattern);
            }
            None => painter.rect(area, radius, window),
        }

        ui.scaled_into(area, self.size, |ui| {
            ui.push_id("preview", add);
        });

        ui.painter().outline(area, radius, 1.0, edge);
        area
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{InputEvent, Modifiers};
    use crate::style::ThemeKind;
    use crate::ui::{Context, RawInput};
    use crate::widgets::Button;

    /// The area of a preview of `size` in a space of `width`, and the room for its contents.
    fn shown_in(width: f32, size: Vec2) -> (Rect, Rect) {
        let mut ctx = Context::new();
        let mut area = Rect::ZERO;
        let mut room = Rect::ZERO;

        ctx.run(RawInput::default(), |ui| {
            let preview = Preview::new(size).fit_width(width);
            area = preview.show(ui, |ui| room = ui.max_rect());
        });

        (area, room)
    }

    #[test]
    fn a_preview_shrinks_without_giving_its_contents_less_room() {
        let size = Vec2::new(400.0, 200.0);
        let (area, room) = shown_in(100.0, size);

        assert_eq!((area.w, area.h), (100.0, 50.0));
        assert_eq!((room.w, room.h), (size.x, size.y));
        assert_eq!(room.center(), area.center());
    }

    #[test]
    fn only_the_preview_is_shown_in_its_own_theme() {
        let nord = Theme::from(ThemeKind::Nord);
        let mut ctx = Context::new();
        let usual = (*ctx.theme(), ctx.style().accent);

        ctx.run(RawInput::default(), |ui| {
            let preview = Preview::new(Vec2::new(100.0, 100.0)).theme(nord);

            preview.show(ui, |ui| {
                assert_eq!(*ui.theme(), nord);
                assert_eq!(ui.style().accent, nord.default_accent);
            });

            assert_eq!((*ui.theme(), ui.style().accent), usual);
        });
    }

    #[test]
    fn a_shrunk_preview_leaves_the_widgets_around_it_alone() {
        let position = Vec2::new(20.0, 10.0);
        let mut ctx = Context::new();
        let mut was_clicked = false;

        let events = [
            InputEvent::PointerMove { position },
            InputEvent::PointerDown {
                position,
                modifiers: Modifiers::default(),
            },
            InputEvent::PointerUp { position },
        ];

        for event in events {
            let input = RawInput {
                events: vec![event],
                ..RawInput::default()
            };

            ctx.run(input, |ui| {
                was_clicked |= ui.button("Above the preview").clicked();

                let page = Preview::new(Vec2::new(800.0, 800.0)).fit_width(200.0);
                page.show(ui, |ui| {
                    ui.add(Button::new("In the preview").height(800.0).fill_width());
                });
            });
        }

        assert!(was_clicked);
    }

    #[test]
    fn a_preview_does_not_grow_with_the_room() {
        let (area, _) = shown_in(700.0, Vec2::new(400.0, 200.0));
        assert_eq!((area.w, area.h), (400.0, 200.0));
    }
}
