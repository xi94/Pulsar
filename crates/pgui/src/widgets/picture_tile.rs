//! Pictures that can be exchanged.

use crate::geometry::lerp;
use crate::graphics::{Gradient, Texture, UvRect};
use crate::style::TextStyle;
use crate::ui::visuals::HAIR_STRONG;
use crate::ui::{Align2, Id, Painter, Sense, Ui};
use crate::{Color, Rect, Vec2};

/// The labels of what can be done with a picture.
const PILL_STYLE: TextStyle = TextStyle::CaptionStrong;
const PILL_PADDING: Vec2 = Vec2::new(9.0, 5.0);

const NAME_STYLE: TextStyle = TextStyle::CaptionStrong;
const NAME_LINES: usize = 2;
const NAME_INSET: Vec2 = Vec2::new(9.0, 7.0);
const ICON: f32 = 14.0;
const ICON_GAP: f32 = 6.0;

/// A picture with its name on it. Pointing at it shows what can be done with it.
///
/// ```
/// use pgui::prelude::*;
///
/// fn cover(ui: &mut Ui<'_>, album: &str, cover: Option<Texture>) {
///     let tile = PictureTile::new(album, cover)
///         .badge("NEW")
///         .action("Replace")
///         .action("Remove");
///
///     match tile.show(ui, Vec2::new(140.0, 90.0)) {
///         Some("Replace") => { /* Ask for a picture. */ }
///         Some("Remove") => { /* Go back to the usual one. */ }
///         _ => {}
///     }
/// }
/// ```
#[derive(Debug, Clone)]
#[must_use = "show it with `.show(ui, ...)`"]
pub struct PictureTile<'a> {
    id_salt: Id,
    title: &'a str,
    picture: Option<Texture>,
    focus: Vec2,
    icon: Option<Texture>,
    badge: Option<&'a str>,
    actions: Vec<&'a str>,
}

impl<'a> PictureTile<'a> {
    /// A tile called `title`. Without a picture it is plain.
    #[track_caller]
    pub fn new(title: &'a str, picture: Option<Texture>) -> Self {
        Self {
            id_salt: Id::of_caller(),
            title,
            picture,
            focus: Vec2::new(0.5, 0.5),
            icon: None,
            badge: None,
            actions: Vec::new(),
        }
    }

    /// Picks the part of the picture that shows when it has another shape than the tile.
    ///
    /// 0 is the left or the top, and 1 is the right or the bottom.
    pub fn focus(mut self, focus: Vec2) -> Self {
        self.focus = focus;
        self
    }

    /// Shows a small picture before the name.
    pub fn icon(mut self, icon: Option<Texture>) -> Self {
        self.icon = icon;
        self
    }

    /// Shows a short word in the upper corner.
    pub fn badge(mut self, badge: &'a str) -> Self {
        self.badge = Some(badge);
        self
    }

    /// Adds something to do with the picture. A click beside the buttons does the first one.
    pub fn action(mut self, label: &'a str) -> Self {
        self.actions.push(label);
        self
    }

    /// The width that shows the whole name, on two lines where that is narrower.
    pub fn natural_width(&self, ui: &Ui<'_>) -> f32 {
        let width_of = |text| ui.ctx().text_width(NAME_STYLE, text);

        let name = self
            .title
            .match_indices(' ')
            .map(|(space, _)| self.title.split_at(space))
            .map(|(first, second)| width_of(first).max(width_of(second.trim_start())))
            .fold(width_of(self.title), f32::min);

        let icon = if self.icon.is_some() {
            ICON + ICON_GAP
        } else {
            0.0
        };

        (NAME_INSET.x * 2.0 + icon + name).ceil()
    }

    /// Shows the tile and returns the action that was chosen.
    pub fn show(self, ui: &mut Ui<'_>, size: Vec2) -> Option<&'a str> {
        const PILL_GAP: f32 = 6.0;
        const HAIR_HOVERED: f32 = 0.3;
        const VEIL: f32 = 0.45;

        let area = ui.allocate_space(size);
        let id = ui.widget_id("picture_tile", self.id_salt);
        let mut chosen = None;

        let tile = ui.interact(area, id, Sense::CLICK);
        if tile.clicked() {
            chosen = self.actions.first().copied();
        }

        let pill_size = |label: &str| {
            let text = ui.ctx().text_width(PILL_STYLE, label).ceil();
            let line = ui.ctx().line_height(PILL_STYLE);
            Vec2::new(text, line) + PILL_PADDING * 2.0
        };

        let sizes: Vec<Vec2> = self.actions.iter().map(|label| pill_size(label)).collect();
        let gaps = PILL_GAP * sizes.len().saturating_sub(1) as f32;
        let total = sizes.iter().map(|size| size.x).sum::<f32>() + gaps;
        let height = sizes.first().map_or(0.0, |size| size.y);
        let mut row = area.centered(total, height);
        row.x = ui.ctx().snap(row.x);
        row.y = ui.ctx().snap(row.y);

        let mut is_hovered = tile.hovered;
        let mut pills = Vec::with_capacity(sizes.len());
        for (label, size) in self.actions.iter().zip(sizes) {
            let pill = row.split_left(size.x);
            row.split_left(PILL_GAP);

            let touch = ui.interact(pill, id.with(label), Sense::CLICK);
            is_hovered |= touch.hovered;
            if touch.clicked() {
                chosen = Some(label);
            }

            pills.push((pill, *label));
        }

        let hover = ui.ctx_mut().animate_bool(id, is_hovered);
        let radius = ui.style().radii.card;
        let edge = ui.theme().tint(lerp(HAIR_STRONG, HAIR_HOVERED, hover));

        let mut painter = ui.painter();
        self.paint_picture(&mut painter, area, radius);
        self.paint_name(&mut painter, area);
        if let Some(badge) = self.badge {
            paint_badge(&mut painter, area, badge);
        }

        painter.outline(area, radius, 1.0, edge);

        painter.faded(hover, |painter| {
            painter.rect(area, radius, Color::BLACK.faded_by(VEIL));
            for (pill, label) in pills {
                paint_pill(painter, pill, radius, label);
            }
        });

        chosen
    }

    fn paint_picture(&self, painter: &mut Painter<'_>, area: Rect, radius: f32) {
        const SHADE_START: f32 = 0.3;
        const SHADE: f32 = 0.72;

        if let Some(picture) = self.picture {
            let part = UvRect::cover_focused(area.w / area.h, picture.aspect(), self.focus);
            painter.image(area, picture.id, Color::WHITE, radius, part);
        } else {
            let empty = painter.theme().control;
            painter.rect(area, radius, empty);
        }

        // Darker toward the bottom, where the name is.
        let mut shade = area;
        shade.split_top(area.h * SHADE_START);
        let dark = Color::BLACK.faded_by(SHADE);
        painter.gradient(shade, Gradient::vertical(dark.with_alpha(0), dark));
    }

    /// Writes the name at the bottom, with the icon beside the middle of its lines.
    fn paint_name(&self, painter: &mut Painter<'_>, area: Rect) {
        const ICON_RADIUS: f32 = 2.0;

        let mut inside = area.inset_xy(NAME_INSET.x, NAME_INSET.y);
        let icon = self.icon.map(|icon| {
            let column = inside.split_left(ICON);
            inside.split_left(ICON_GAP);

            (icon, column)
        });

        let height = painter
            .wrapped_text_size(NAME_STYLE, self.title, inside.w, NAME_LINES)
            .y
            .max(ICON);

        let name = inside.split_bottom(height);
        painter.text_wrapped(
            name.origin(),
            name.w,
            NAME_STYLE,
            self.title,
            Color::WHITE,
            NAME_LINES,
        );

        if let Some((icon, column)) = icon {
            let place = Rect::new(column.x, name.y, ICON, name.h).centered(ICON, ICON);
            painter.image(place, icon.id, Color::WHITE, ICON_RADIUS, UvRect::FULL);
        }
    }
}

fn paint_pill(painter: &mut Painter<'_>, pill: Rect, radius: f32, label: &str) {
    const SHARE: f32 = 0.14;

    painter.rect(pill, radius, Color::WHITE.faded_by(SHARE));
    painter.text_in(pill, Align2::CENTER, PILL_STYLE, label, Color::WHITE);
}

fn paint_badge(painter: &mut Painter<'_>, area: Rect, badge: &str) {
    const STYLE: TextStyle = TextStyle::CaptionStrong;
    const INSET: f32 = 7.0;
    const PADDING: Vec2 = Vec2::new(5.0, 2.0);
    const TRACKING: f32 = 0.95;
    const RADIUS: f32 = 2.0;

    let accent = painter.accent();
    let text = painter.tracked_text_width(STYLE, badge, TRACKING).ceil();
    let line = painter.line_height(STYLE);
    let plate = Rect::new(
        area.x + INSET,
        area.y + INSET,
        text + PADDING.x * 2.0,
        line + PADDING.y * 2.0,
    );

    painter.rect(plate, RADIUS, accent);
    painter.text_tracked_in(
        plate.inset_xy(PADDING.x, 0.0),
        Align2::LEFT_CENTER,
        STYLE,
        badge,
        TRACKING,
        accent.contrasting_text(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{Context, RawInput};

    #[test]
    fn a_long_name_takes_two_lines() {
        let mut ctx = Context::new();

        ctx.run(RawInput::default(), |ui| {
            let room_for = |title| PictureTile::new(title, None).natural_width(ui);
            let width_of = |text| ui.ctx().text_width(NAME_STYLE, text);
            let insets = NAME_INSET.x * 2.0;

            assert_eq!(room_for("Valorant"), (width_of("Valorant") + insets).ceil());
            assert_eq!(
                room_for("Legends of Runeterra"),
                (width_of("Legends of") + insets).ceil()
            );
        });
    }
}
