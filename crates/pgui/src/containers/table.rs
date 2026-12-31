//! Rows with headings and columns that make room for each other.

use std::hash::Hash;

use crate::containers::{Tile, TileList, TileListResponse};
use crate::style::{GlassSurface, TextStyle};
use crate::ui::visuals::HAIR;
use crate::ui::{Align2, Id, Layout, Painter, Pointing, Sense, Ui};
use crate::{Color, Rect, Vec2};

/// The space between the table's edge and its rows.
const PADDING: f32 = 4.0;

const HEADINGS_HEIGHT: f32 = 34.0;
const HEADING_STYLE: TextStyle = TextStyle::CaptionStrong;
const HEADING_TRACKING: f32 = 0.9;

const ROW_PADDING_LEFT: f32 = 12.0;
const ROW_PADDING_RIGHT: f32 = 10.0;
const COLUMN_GAP: f32 = 14.0;

/// One column of a [`Table`]. `S` is what the application sorts by.
#[derive(Debug, Clone)]
pub struct Column<S> {
    width: Width,
    gap: Option<f32>,
    heading: String,
    heading_room: Option<f32>,
    sorts_by: Option<S>,
    is_optional: bool,
}

#[derive(Debug, Clone, Copy)]
enum Width {
    Fixed(f32),

    /// Takes what the others leave.
    Fill {
        min: f32,
        roomy: f32,
    },
}

impl<S> Column<S> {
    fn new(width: Width) -> Self {
        Self {
            width,
            gap: None,
            heading: String::new(),
            heading_room: None,
            sorts_by: None,
            is_optional: false,
        }
    }

    /// A column that is always `width` wide.
    pub fn fixed(width: f32) -> Self {
        Self::new(Width::Fixed(width))
    }

    /// The column that takes the space the others leave. Optional columns go once it would get
    /// narrower than `min`, and whatever it has over `roomy` moves the columns apart instead.
    pub fn fill(min: f32, roomy: f32) -> Self {
        Self::new(Width::Fill { min, roomy })
    }

    /// Sets the text over the column.
    pub fn heading(mut self, heading: impl Into<String>) -> Self {
        self.heading = heading.into();
        self
    }

    /// Centres the heading over the first `width` pixels, such as over a picture that the cells
    /// start with.
    pub fn heading_over(mut self, width: f32) -> Self {
        self.heading_room = Some(width);
        self
    }

    /// Makes the heading a button that sorts by `sort`.
    pub fn sorts_by(mut self, sort: S) -> Self {
        self.sorts_by = Some(sort);
        self
    }

    /// Lets the column go when the table is too narrow. The last optional column goes first.
    pub fn optional(mut self) -> Self {
        self.is_optional = true;
        self
    }

    /// Sets the space before the column. It stays the same however wide the table is.
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = Some(gap);
        self
    }
}

/// A list of rows with a heading above every column.
///
/// The rows are a [`TileList`], so they can be picked, dragged and sorted like any other. Clicking
/// a heading reports what to sort by.
///
/// ```
/// use pgui::prelude::*;
///
/// #[derive(Clone, Copy, PartialEq)]
/// enum Sort {
///     Title,
///     Year,
/// }
///
/// fn albums(ui: &mut Ui<'_>, albums: &[(u32, String, u16)], sort: &mut Sort) {
///     let ids: Vec<u32> = albums.iter().map(|album| album.0).collect();
///     let columns = vec![
///         Column::fill(140.0, 240.0).heading("Title").sorts_by(Sort::Title),
///         Column::fixed(48.0).heading("Year").sorts_by(Sort::Year).optional(),
///     ];
///
///     let table = Table::new(TileList::rows(40.0), columns)
///         .sorted_by(*sort)
///         .show(ui, &ids, |row, tile| {
///             let (_, title, year) = &albums[tile.index];
///             row.cell(|ui| ui.strong(title));
///             row.cell(|ui| ui.weak(year.to_string()));
///         });
///
///     if let Some(clicked) = table.sort_clicked {
///         *sort = clicked;
///     }
/// }
/// ```
#[derive(Debug)]
#[must_use = "show it with `.show(ui, ...)`"]
pub struct Table<'a, T, S> {
    rows: TileList<'a, T>,
    columns: Vec<Column<S>>,
    sorted_by: Option<S>,
}

/// The user's interaction with a [`Table`] this frame.
#[derive(Debug, Clone, PartialEq)]
pub struct TableResponse<T, S> {
    /// The interaction with the rows.
    pub rows: TileListResponse<T>,

    /// The heading that was clicked.
    pub sort_clicked: Option<S>,
}

/// A row being filled, one cell for each column.
#[derive(Debug)]
pub struct TableRow<'r, 'u> {
    ui: &'r mut Ui<'u>,
    cells: &'r [Option<Span>],
    next: usize,
}

/// The horizontal extent of a column, from the left end of the table's rows.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Span {
    x: f32,
    width: f32,
}

impl Span {
    fn in_row(self, row: Rect) -> Rect {
        Rect::new(row.x + self.x, row.y, self.width, row.h)
    }
}

impl<'u> TableRow<'_, 'u> {
    /// The whole row, for something that is not in a column, such as its context menu.
    pub fn ui(&mut self) -> &mut Ui<'u> {
        self.ui
    }

    /// Fills the next column, vertically centred. A column that was dropped skips its contents.
    pub fn cell<R>(&mut self, add: impl FnOnce(&mut Ui<'_>) -> R) -> Option<R> {
        let index = self.next;
        self.next += 1;

        let span = self.cells.get(index).copied().flatten()?;
        let area = span.in_row(self.ui.max_rect());
        let layout = Layout::left_to_right().with_spacing(0.0);

        let mut cell = self.ui.child(area, layout);
        Some(add(&mut cell))
    }
}

impl<'a, T, S> Table<'a, T, S>
where
    T: Copy + Eq + Hash + 'static,
    S: Copy + PartialEq,
{
    /// A table of `rows`, whose cells are lined up under `columns`.
    pub fn new(rows: TileList<'a, T>, columns: Vec<Column<S>>) -> Self {
        Self {
            rows,
            columns,
            sorted_by: None,
        }
    }

    /// Marks the heading the rows are sorted by.
    pub fn sorted_by(mut self, sort: S) -> Self {
        self.sorted_by = Some(sort);
        self
    }

    /// Shows the table in the space left. `add` fills each visible row, one cell after the other.
    pub fn show(
        mut self,
        ui: &mut Ui<'_>,
        keys: &[T],
        mut add: impl FnMut(&mut TableRow<'_, '_>, &Tile<T>),
    ) -> TableResponse<T, S> {
        let face = ui.reserve_background();
        let page = ui.available_rect();
        let margin = self.rows.margin;

        let frame = Rect::new(
            page.x + margin.left,
            page.y,
            page.w - margin.horizontal(),
            page.h,
        );

        let mut inside = frame.inset_xy(PADDING, 0.0);
        inside.split_top(PADDING);
        let headings = inside.split_top(HEADINGS_HEIGHT);

        let cells = arrange(&self.columns, headings.w);
        let sort_clicked = self.show_headings(ui, headings, &cells);

        self.rows.margin.left += PADDING;
        self.rows.margin.right += PADDING;
        self.rows.margin.top = 0.0;
        self.rows.margin.bottom += PADDING;

        let below = Rect::new(
            page.x,
            headings.bottom(),
            page.w,
            page.bottom() - headings.bottom(),
        );

        let mut body = ui.child(below, Layout::top_down());
        let rows = self.rows.show(&mut body, keys, |ui, tile| {
            let mut row = TableRow {
                ui,
                cells: &cells,
                next: 0,
            };

            add(&mut row, tile);
        });

        drop(body);

        let bottom = (rows.tiles_bottom + PADDING).min(rows.viewport.bottom());
        let frame = frame.with_size(frame.w, bottom - frame.y);
        ui.fill_background(face, |painter| {
            let theme = *painter.theme();
            let radius = painter.style().radii.card;
            let radii = painter.radii(radius);

            painter.glass(frame, radii, GlassSurface::Card);
            painter.glass_edge(frame, radii, theme.tint(HAIR), 0.0);
        });

        ui.advance_past(page);

        TableResponse { rows, sort_clicked }
    }

    /// Shows the headings. Returns what a clicked one sorts by.
    fn show_headings(&self, ui: &mut Ui<'_>, line: Rect, cells: &[Option<Span>]) -> Option<S> {
        let id = ui.widget_id("headings", Id::ROOT);
        let mut clicked = None;

        for (index, (column, span)) in self.columns.iter().zip(cells).enumerate() {
            let Some(span) = span else {
                continue;
            };

            if column.heading.is_empty() {
                continue;
            }

            let area = span.in_row(line);
            let theme = *ui.theme();
            let mut ink = theme.text_faint;

            if let Some(sort) = column.sorts_by {
                let id = id.with(index);
                let touch = ui.interact(area, id, Sense::CLICK);
                let hover = ui.ctx_mut().animate_bool(id, touch.hovered);
                ink = ink.mix(theme.text_dim, hover);

                if touch.clicked() {
                    clicked = Some(sort);
                }
            }

            let is_sorted = column.sorts_by.is_some() && column.sorts_by == self.sorted_by;
            if is_sorted {
                ink = theme.text;
            }

            // A heading may be wider than its column and then runs on into the gap.
            let room = Rect::new(area.x, line.y, line.right() - area.x, line.h);
            paint_heading(&mut ui.painter(), room, column, is_sorted, ink);
        }

        clicked
    }
}

/// Draws the name of a column, with a chevron after it when the rows are sorted by it.
fn paint_heading<S>(
    painter: &mut Painter<'_>,
    mut room: Rect,
    column: &Column<S>,
    is_sorted: bool,
    ink: Color,
) {
    const CHEVRON: Vec2 = Vec2::new(7.0, 4.0);
    const CHEVRON_GAP: f32 = 5.0;
    const CHEVRON_STROKE: f32 = 1.5;

    let title = column.heading.to_uppercase();
    let width = painter.tracked_text_width(HEADING_STYLE, &title, HEADING_TRACKING);

    if let Some(wanted) = column.heading_room {
        room.split_left(((wanted - width) * 0.5).round());
    }

    painter.text_tracked_in(
        room,
        Align2::LEFT_CENTER,
        HEADING_STYLE,
        &title,
        HEADING_TRACKING,
        ink,
    );

    if is_sorted {
        let chevron = Rect::new(
            room.x + width + CHEVRON_GAP,
            room.center().y - CHEVRON.y * 0.5,
            CHEVRON.x,
            CHEVRON.y,
        );

        painter.chevron(chevron, Pointing::Down, CHEVRON_STROKE, ink);
    }
}

/// Places the columns in a row `width` wide. Those without room get nothing.
fn arrange<S>(columns: &[Column<S>], width: f32) -> Vec<Option<Span>> {
    let mut shown: Vec<usize> = (0..columns.len()).collect();

    let fill = columns
        .iter()
        .position(|column| matches!(column.width, Width::Fill { .. }));

    let (min, roomy) = match fill.map(|index| columns[index].width) {
        Some(Width::Fill { min, roomy }) => (min, roomy),
        _ => (0.0, f32::INFINITY),
    };

    let mut fill_width = room_for_fill(columns, &shown, width);
    while fill_width < min {
        let Some(last) = shown.iter().rposition(|&index| columns[index].is_optional) else {
            break;
        };

        shown.remove(last);
        fill_width = room_for_fill(columns, &shown, width);
    }

    // Room to spare goes between the columns after the wide one, unless a gap was set by hand.
    let stretches = |index: usize| columns[index].gap.is_none() && Some(index) > fill;
    let gap_count = shown.iter().filter(|&&index| stretches(index)).count();
    let has_optional = shown.iter().any(|&index| columns[index].is_optional);
    let spread = if has_optional && fill_width > roomy {
        (fill_width - roomy) / gap_count.max(1) as f32
    } else {
        0.0
    };

    fill_width = (fill_width - spread * gap_count as f32).max(0.0);

    let mut spans = vec![None; columns.len()];
    let mut x = ROW_PADDING_LEFT;

    for (place, &index) in shown.iter().enumerate() {
        let column = &columns[index];
        let width = match column.width {
            Width::Fixed(width) => width,
            Width::Fill { .. } => fill_width,
        };

        if place > 0 {
            x += column.gap.unwrap_or(COLUMN_GAP);
        }

        if stretches(index) {
            x += spread;
        }

        spans[index] = Some(Span { x, width });
        x += width;
    }

    spans
}

/// The width that the `shown` columns leave for the one that fills the row.
fn room_for_fill<S>(columns: &[Column<S>], shown: &[usize], width: f32) -> f32 {
    let widths: f32 = shown
        .iter()
        .map(|&index| match columns[index].width {
            Width::Fixed(width) => width,
            Width::Fill { .. } => 0.0,
        })
        .sum();

    let gaps: f32 = shown
        .iter()
        .skip(1)
        .map(|&index| columns[index].gap.unwrap_or(COLUMN_GAP))
        .sum();

    width - ROW_PADDING_LEFT - ROW_PADDING_RIGHT - widths - gaps
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture, a name, two facts and two buttons.
    fn columns() -> Vec<Column<()>> {
        vec![
            Column::fixed(46.0),
            Column::fill(140.0, 240.0),
            Column::fixed(100.0).optional(),
            Column::fixed(60.0).optional(),
            Column::fixed(26.0),
            Column::fixed(80.0).gap(4.0),
        ]
    }

    fn shown(width: f32) -> Vec<bool> {
        arrange(&columns(), width)
            .iter()
            .map(Option::is_some)
            .collect()
    }

    #[test]
    fn the_wide_column_takes_what_is_left() {
        let spans = arrange(&columns(), 550.0);
        let name = spans[1].expect("shown");
        let last = spans[5].expect("shown");

        assert_eq!(
            name,
            Span {
                x: 72.0,
                width: 156.0
            }
        );

        assert_eq!(last.x + last.width, 550.0 - ROW_PADDING_RIGHT);
    }

    #[test]
    fn optional_columns_go_from_the_right() {
        assert_eq!(shown(550.0), [true; 6]);
        assert_eq!(shown(500.0), [true, true, true, false, true, true]);
        assert_eq!(shown(360.0), [true, true, false, false, true, true]);
    }

    #[test]
    fn room_to_spare_moves_the_columns_apart() {
        let spans = arrange(&columns(), 934.0);
        let name = spans[1].expect("shown");
        let fact = spans[2].expect("shown");
        let last = spans[5].expect("shown");

        assert_eq!(name.width, 240.0);
        assert_eq!(fact.x, name.x + name.width + COLUMN_GAP + 100.0);
        assert_eq!(last.x + last.width, 934.0 - ROW_PADDING_RIGHT);
    }
}
