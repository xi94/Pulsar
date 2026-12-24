//! Picking one of several things by how they look.

use std::hash::Hash;

use crate::containers::{Grid, ScrollArea};
use crate::overlays::Popup;
use crate::style::TextStyle;
use crate::ui::{Align2, Id, Response, Ui, Widget};
use crate::widgets::SelectableTile;
use crate::widgets::picker_button::{PICKER_BUTTON, POPUP_MARGIN, picker_button, picker_width};
use crate::{Rect, Vec2};

const TILE: Vec2 = Vec2::new(168.0, 112.0);
const TILE_GAP: f32 = 12.0;
const ROW_GAP: f32 = 14.0;
const COLUMNS: usize = 4;
const PADDING: f32 = 16.0;

/// Makes the tile of a choice with a picture of a size.
type TileOf<'a, T> = Box<dyn Fn(T, Vec2) -> SelectableTile<'a> + 'a>;

/// A button that names what is picked and opens a popup with a picture of every choice.
///
/// A click on a choice picks it and closes the popup.
///
/// ```
/// use pgui::prelude::*;
///
/// fn pattern_picker(ui: &mut Ui<'_>, pattern: &mut BackgroundStyle) {
///     let gallery = Gallery::new("pattern", pattern, BackgroundStyle::ALL, |pattern, size| {
///         SelectableTile::pattern(pattern.label(), pattern, size)
///     });
///
///     if ui.add(gallery).changed() {
///         // Save the pattern.
///     }
/// }
/// ```
#[must_use = "add it with `ui.add(...)`"]
pub struct Gallery<'v, 'a, T> {
    id_salt: Id,
    selected: &'v mut T,
    choices: &'a [T],
    tile: TileOf<'a, T>,
    tile_size: Vec2,
    columns: usize,
    button_size: Vec2,
}

impl<T: std::fmt::Debug> std::fmt::Debug for Gallery<'_, '_, T> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Gallery")
            .field("selected", &self.selected)
            .field("choices", &self.choices)
            .finish_non_exhaustive()
    }
}

impl<'v, 'a, T: PartialEq + Copy> Gallery<'v, 'a, T> {
    /// A gallery that writes the picked one of `choices` to `selected`. `tile` makes the tile of a
    /// choice with a picture of the given size.
    pub fn new(
        id_salt: impl Hash,
        selected: &'v mut T,
        choices: &'a [T],
        tile: impl Fn(T, Vec2) -> SelectableTile<'a> + 'a,
    ) -> Self {
        Self {
            id_salt: Id::new(id_salt),
            selected,
            choices,
            tile: Box::new(tile),
            tile_size: TILE,
            columns: COLUMNS,
            button_size: PICKER_BUTTON,
        }
    }

    /// Sets how large the pictures in the popup are.
    pub fn tile_size(mut self, size: Vec2) -> Self {
        self.tile_size = size;
        self
    }

    /// Sets how many tiles are side by side, where the window has room for them.
    pub fn columns(mut self, columns: usize) -> Self {
        self.columns = columns.max(1);
        self
    }

    /// Sets the size of the button that opens the popup.
    pub fn button_size(mut self, size: Vec2) -> Self {
        self.button_size = size;
        self
    }

    /// The width at which the button shows the whole name of what is picked.
    pub fn natural_width(&self, ui: &Ui<'_>) -> f32 {
        let tile = (self.tile)(*self.selected, self.tile_size);
        picker_width(ui.ctx().text_width(TextStyle::Secondary, tile.name()))
    }

    fn show_button(&self, ui: &mut Ui<'_>, id: Id, is_open: bool) -> Response {
        let (response, content) = picker_button(ui, id, self.button_size, is_open);
        let tile = (self.tile)(*self.selected, self.tile_size);

        let ink = ui.theme().text;
        ui.painter().text_in(
            content,
            Align2::LEFT_CENTER,
            TextStyle::Secondary,
            tile.name(),
            ink,
        );

        response
    }

    /// Shows the choices while the popup is open. Returns the one that was clicked.
    fn show_choices(&self, ui: &mut Ui<'_>, popup: Id, button: &Response) -> Option<T> {
        let &first = self.choices.first()?;
        let window = ui.ctx().screen_rect();

        let columns = self.columns.min(self.choices.len());
        let gaps = TILE_GAP * columns.saturating_sub(1) as f32;
        let wanted_width = self.tile_size.x * columns as f32 + gaps;
        let width = wanted_width.min(window.w - (POPUP_MARGIN + PADDING) * 2.0);

        let caption = (self.tile)(first, self.tile_size).caption_height(ui);
        let grid = Grid::new("choices", self.tile_size.x, self.tile_size.y + caption)
            .gap(TILE_GAP)
            .row_gap(ROW_GAP)
            .max_columns(columns);

        let height = grid.layout_for(width).height(self.choices.len());
        let room = window.h - (POPUP_MARGIN + PADDING) * 2.0;

        Popup::below(popup, button.rect)
            .min_width(width + PADDING * 2.0)
            .padding(PADDING)
            .show(ui, |ui| {
                let mut clicked = None;

                // The scroll bar goes in the space beside the tiles, not over them.
                let shown = height.min(room);
                let tiles = ui.available_rect();
                let bar_width = ui.style().spacing.scrollbar_width;
                let bar_left = tiles.right() + (PADDING - bar_width) * 0.5;
                let bar = Rect::new(bar_left, tiles.y, bar_width, shown);

                ScrollArea::vertical()
                    .id_salt("choices")
                    .max_height(shown)
                    .bleed(PADDING)
                    .bar(bar)
                    .content_height(height)
                    .show(ui, |ui| {
                        grid.show(ui, self.choices.len(), |ui, index| {
                            let choice = self.choices[index];
                            let size = Vec2::new(ui.available_width(), self.tile_size.y);
                            let tile = (self.tile)(choice, size).selected(choice == *self.selected);

                            if ui.add(tile).clicked() {
                                clicked = Some(choice);
                            }
                        });
                    });

                clicked
            })
            .flatten()
    }
}

impl<T: PartialEq + Copy> Widget for Gallery<'_, '_, T> {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        let id = ui.make_id(("gallery", self.id_salt));
        let popup = id.with("popup");
        let is_open = ui.ctx().is_popup_open(popup);

        let mut response = self.show_button(ui, id, is_open);
        if response.clicked() {
            ui.ctx_mut().open_popup(popup);
        }

        if let Some(picked) = self.show_choices(ui, popup, &response) {
            ui.ctx_mut().close_popup();

            if picked != *self.selected {
                *self.selected = picked;
                response.mark_changed();
            }
        }

        response
    }
}

#[cfg(test)]
mod tests {
    use crate::prelude::*;
    use crate::{InputEvent, RawInput};

    const CHOICES: [BackgroundStyle; 2] = [BackgroundStyle::None, BackgroundStyle::Dots];

    fn frame(ctx: &mut Context, picked: &mut BackgroundStyle, events: Vec<InputEvent>) {
        let input = RawInput {
            events,
            ..RawInput::default()
        };

        ctx.run(input, |ui| {
            ui.add(Gallery::new(
                "pattern",
                picked,
                &CHOICES,
                |pattern, size| SelectableTile::pattern(pattern.label(), pattern, size),
            ));
        });
    }

    fn click(ctx: &mut Context, picked: &mut BackgroundStyle, position: Vec2) {
        let press = InputEvent::PointerDown {
            position,
            modifiers: Modifiers::default(),
        };

        frame(ctx, picked, vec![InputEvent::PointerMove { position }]);
        frame(ctx, picked, vec![press]);
        frame(ctx, picked, vec![InputEvent::PointerUp { position }]);

        // The popup needs a frame to be measured.
        for _ in 0..3 {
            frame(ctx, picked, Vec::new());
        }
    }

    #[test]
    fn picking_a_tile_closes_the_popup() {
        let mut ctx = Context::new();
        let mut picked = BackgroundStyle::None;

        click(&mut ctx, &mut picked, Vec2::new(20.0, 16.0));
        assert!(ctx.any_popup_open());

        // The popup is against the left edge of the window, with the second tile after the first.
        let second = super::TILE.x + super::TILE_GAP + super::TILE.x * 0.5;
        click(&mut ctx, &mut picked, Vec2::new(second + 26.0, 80.0));

        assert_eq!(picked, BackgroundStyle::Dots);
        assert!(!ctx.any_popup_open());
    }
}
