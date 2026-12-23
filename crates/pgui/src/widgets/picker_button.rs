//! The button that opens a picker and shows what is picked.

use crate::style::visuals;
use crate::ui::{Id, Pointing, Response, Sense, Ui};
use crate::{Rect, Vec2};

const PADDING_LEFT: f32 = 11.0;
const PADDING_RIGHT: f32 = 10.0;
const CHEVRON: Vec2 = Vec2::new(8.0, 4.0);
const CHEVRON_GAP: f32 = 8.0;

/// Shows the button without a label. Returns its response and the space for what is picked.
pub(super) fn picker_button(
    ui: &mut Ui<'_>,
    id: Id,
    size: Vec2,
    is_open: bool,
) -> (Response, Rect) {
    const CHEVRON_STROKE: f32 = 1.5;

    let response = ui.allocate_with_id(id, size, Sense::CLICK);
    let hover = ui.ctx_mut().animate_bool(id, response.hovered);
    let lit = if is_open { 1.0 } else { hover };

    let theme = *ui.theme();
    let radius = ui.style().radii.control;

    let mut content = response.rect;
    content.split_left(PADDING_LEFT);
    content.split_right(PADDING_RIGHT);
    let chevron = content
        .split_right(CHEVRON.x)
        .centered(CHEVRON.x, CHEVRON.y);

    content.split_right(CHEVRON_GAP);

    let pointing = if is_open {
        Pointing::Up
    } else {
        Pointing::Down
    };

    let mut painter = ui.painter();
    visuals::quiet_surface(&mut painter, response.rect, radius, lit);
    painter.chevron(
        chevron,
        pointing,
        CHEVRON_STROKE,
        theme.text_faint.mix(theme.text, lit),
    );

    (response, content)
}
