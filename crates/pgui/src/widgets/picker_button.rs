//! The button that opens a picker and shows what is picked.

use crate::style::visuals;
use crate::ui::{Id, Response, Sense, Ui};
use crate::widgets::list_arrow::{ListArrow, paint_list_arrow};
use crate::{Rect, Vec2};

/// The size of the button, unless the picker is given another.
pub(super) const PICKER_BUTTON: Vec2 = Vec2::new(184.0, 32.0);

/// The room the popup of a picker leaves between itself and the window's edge.
pub(super) const POPUP_MARGIN: f32 = 32.0;

const PADDING_LEFT: f32 = 11.0;
const PADDING_RIGHT: f32 = 10.0;
const ARROW: ListArrow = ListArrow {
    size: Vec2::new(8.0, 4.0),
    gap: 8.0,
};

/// The width of a button with something `content` wide in it.
pub(super) fn picker_width(content: f32) -> f32 {
    (PADDING_LEFT + content + ARROW.width() + PADDING_RIGHT).ceil()
}

/// Shows the button without a label. Returns its response and the space for what is picked.
pub(super) fn picker_button(
    ui: &mut Ui<'_>,
    id: Id,
    size: Vec2,
    is_open: bool,
) -> (Response, Rect) {
    let response = ui.allocate_with_id(id, size, Sense::CLICK);
    let hover = ui.ctx_mut().animate_bool(id, response.hovered);
    let lit = if is_open { 1.0 } else { hover };

    let theme = *ui.theme();
    let radius = ui.style().radii.control;

    let mut content = response.rect;
    content.split_left(PADDING_LEFT);
    content.split_right(PADDING_RIGHT);
    let arrow = ARROW.split_from(&mut content);

    let mut painter = ui.painter();
    visuals::quiet_surface(&mut painter, response.rect, radius, lit);

    let arrow_ink = theme.text_faint.mix(theme.text, lit);
    paint_list_arrow(&mut painter, arrow, is_open, arrow_ink);

    (response, content)
}
