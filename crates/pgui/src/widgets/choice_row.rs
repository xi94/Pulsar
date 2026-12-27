//! A big row that leads somewhere.

use crate::style::{Icon, TextStyle};
use crate::ui::visuals::{LIFT, LIFT_STRONG};
use crate::ui::{Align2, Id, Pointing, Response, Sense, Ui, Widget};
use crate::{Rect, Vec2};

/// One of a few big choices, such as those on the first page of an assistant.
///
/// It shows an icon, a title, a line about it and an arrow, across the available width.
///
/// ```
/// use pgui::prelude::*;
///
/// fn start(ui: &mut Ui<'_>) {
///     let blank = ChoiceRow::new(Icon::File, "Blank page").note("Starts from nothing");
///     if ui.add(blank).clicked() {
///         // Go on to the next page.
///     }
/// }
/// ```
#[derive(Debug, Clone)]
#[must_use = "add it with `ui.add(...)`"]
pub struct ChoiceRow {
    id_salt: Id,
    icon: Icon,
    title: String,
    note: String,
}

impl ChoiceRow {
    /// A choice called `title`.
    #[track_caller]
    pub fn new(icon: Icon, title: impl Into<String>) -> Self {
        Self {
            id_salt: Id::of_caller(),
            icon,
            title: title.into(),
            note: String::new(),
        }
    }

    /// Adds a smaller line under the title.
    pub fn note(mut self, note: impl Into<String>) -> Self {
        self.note = note.into();
        self
    }
}

impl Widget for ChoiceRow {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        const HEIGHT: f32 = 60.0;
        const RADIUS: f32 = 10.0;
        const PADDING: f32 = 13.0;
        const LINE_GAP: f32 = 2.0;

        const TILE: f32 = 34.0;
        const TILE_RADIUS: f32 = 9.0;
        const ICON: f32 = 18.0;

        const CHEVRON: Vec2 = Vec2::new(5.0, 9.0);
        const CHEVRON_STROKE: f32 = 1.5;
        const CHEVRON_NUDGE: f32 = 2.0;

        /// The share of the accent in the edge under the pointer.
        const EDGE_ACCENT: f32 = 0.55;

        let id = ui.widget_id("choice", self.id_salt);
        let size = Vec2::new(ui.available_width(), HEIGHT);
        let response = ui.allocate_with_id(id, size, Sense::CLICK);
        let hover = ui.ctx_mut().animate_bool(id, response.hovered);

        let theme = *ui.theme();
        let row = response.rect;
        let mut painter = ui.painter();

        let lit_edge = theme.border.mix(painter.accent(), EDGE_ACCENT);
        painter.rect(row, RADIUS, theme.surface);
        painter.rect(row, RADIUS, theme.tint(LIFT * hover));
        painter.outline(row, RADIUS, 1.0, theme.separator.mix(lit_edge, hover));

        let mut rest = row.inset_xy(PADDING, 0.0);
        let tile = rest.split_left(TILE).centered(TILE, TILE);
        let tile = painter.snapped(tile);
        painter.rect(tile, TILE_RADIUS, theme.control);
        painter.rect(tile, TILE_RADIUS, theme.tint(LIFT_STRONG * hover));
        painter.icon(
            tile.centered(ICON, ICON),
            self.icon,
            theme.text_dim.mix(theme.text, hover),
        );

        // The arrow comes a little closer to the edge, as if it was about to go.
        let arrow = rest
            .split_right(CHEVRON.x)
            .centered(CHEVRON.x, CHEVRON.y)
            .translate(Vec2::new(-CHEVRON_NUDGE * (1.0 - hover), 0.0));

        painter.chevron(
            arrow,
            Pointing::Right,
            CHEVRON_STROKE,
            theme.text_faint.mix(theme.text_dim, hover),
        );

        rest.split_left(PADDING);
        let title_height = painter.line_height(TextStyle::Body);
        let note_height = painter.line_height(TextStyle::Secondary);
        let text_height = title_height + LINE_GAP + note_height;
        let mut text = Rect::new(
            rest.x,
            row.center().y - text_height * 0.5,
            rest.w,
            text_height,
        );

        painter.text_in(
            text.split_top(title_height),
            Align2::LEFT_CENTER,
            TextStyle::Body,
            &self.title,
            theme.text,
        );

        painter.text_in(
            text.split_bottom(note_height),
            Align2::LEFT_CENTER,
            TextStyle::Secondary,
            &self.note,
            theme.text_faint,
        );

        response
    }
}
