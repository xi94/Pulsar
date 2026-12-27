//! Things picked by how they look: picture tiles and colour swatches.

use crate::geometry::lerp;
use crate::graphics::{BackgroundStyle, Texture, UvRect};
use crate::style::TextStyle;
use crate::ui::visuals::{self, ACCENT_TINT, FieldLook, FieldState, HAIR_STRONG, LIFT};
use crate::ui::{Align2, Id, Layout, Response, Sense, Ui, Widget};
use crate::{Color, Vec2};

/// The space between a tile's picture and its name.
const NAME_GAP: f32 = 7.0;

/// The space between a tile's name and its note.
const NOTE_GAP: f32 = 2.0;

const RING: f32 = 2.0;

/// Fills the picture of a [`SelectableTile`].
type AddPicture<'f> = Box<dyn FnOnce(&mut Ui<'_>) + 'f>;

/// A picture with a name, chosen or not, for picking how something looks. The picture is made of
/// widgets, and there are ready ones for [patterns](Self::pattern).
///
/// ```
/// use pgui::prelude::*;
///
/// fn pattern_options(ui: &mut Ui<'_>, pattern: &mut BackgroundStyle) {
///     Grid::new(92.0, 100.0).show(ui, BackgroundStyle::ALL.len(), |ui, index| {
///         let choice = BackgroundStyle::ALL[index];
///         let size = Vec2::new(ui.available_width(), 70.0);
///         let tile = SelectableTile::pattern(choice.label(), choice, size);
///
///         if ui.add(tile.selected(choice == *pattern)).clicked() {
///             *pattern = choice;
///         }
///     });
/// }
/// ```
#[must_use = "add it with `ui.add(...)`"]
pub struct SelectableTile<'f> {
    id_salt: Id,
    name: String,
    note: String,
    size: Vec2,
    selected: bool,
    add: AddPicture<'f>,
}

impl std::fmt::Debug for SelectableTile<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SelectableTile")
            .field("name", &self.name)
            .field("selected", &self.selected)
            .finish_non_exhaustive()
    }
}

impl<'f> SelectableTile<'f> {
    /// A tile with `name` under a picture of `size`, which `add` fills with widgets. They are only
    /// looked at, and a click on them picks the tile.
    #[track_caller]
    pub fn new(name: impl Into<String>, size: Vec2, add: impl FnOnce(&mut Ui<'_>) + 'f) -> Self {
        Self {
            id_salt: Id::of_caller(),
            name: name.into(),
            note: String::new(),
            size,
            selected: false,
            add: Box::new(add),
        }
    }

    /// A tile with a piece of the window's background that has another pattern.
    #[track_caller]
    pub fn pattern(name: impl Into<String>, pattern: BackgroundStyle, size: Vec2) -> Self {
        Self::new(name, size, move |ui| {
            /// Keeps the pattern off the outline, whose corners smooth both.
            const INSET: f32 = 1.0;

            let area = ui.max_rect().inset(INSET);
            let radius = ui.style().radii.card - INSET;
            ui.painter().pattern_swatch(area, radius, pattern);
        })
    }

    /// Adds a smaller line under the name.
    pub fn note(mut self, note: impl Into<String>) -> Self {
        self.note = note.into();
        self
    }

    /// Marks the tile as chosen.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// The height of the tile below its picture.
    pub fn caption_height(&self, ui: &Ui<'_>) -> f32 {
        let has_note = !self.note.is_empty();
        let name = NAME_GAP + ui.ctx().line_height(TextStyle::Secondary);
        let note = NOTE_GAP + ui.ctx().line_height(TextStyle::Caption);

        if has_note { name + note } else { name }
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }
}

impl Widget for SelectableTile<'_> {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        const HAIR_HOVERED: f32 = 0.3;

        let name_height = ui.ctx().line_height(TextStyle::Secondary);
        let height = self.size.y + self.caption_height(ui);

        let id = ui.widget_id("tile", self.id_salt);
        let mut rest = ui.allocate_space(Vec2::new(self.size.x, height));
        let picture = rest.split_top(self.size.y);

        let mut content = ui.child(picture, Layout::top_down());
        content.set_clip_rect(picture);
        content.set_inert(true);
        content.push_id(id, self.add);
        drop(content);

        // It comes after the contents, so that a click on them picks the tile.
        let response = ui.interact(picture, id, Sense::CLICK);

        let hover = ui.ctx_mut().animate_bool(id, response.hovered);
        let selected = ui
            .ctx_mut()
            .animate_bool(id.with("selected"), self.selected);

        let theme = *ui.theme();
        let accent = ui.style().accent;
        let radius = ui.style().radii.card;

        // The ring of the chosen tile takes the place of its edge.
        let edge = theme.tint(lerp(HAIR_STRONG, HAIR_HOVERED, hover));
        let mut painter = ui.painter();
        painter.outline(picture, radius, 1.0, edge.faded_by(1.0 - selected));
        painter.outline(picture, radius, RING, accent.faded_by(selected));

        rest.split_top(NAME_GAP);
        painter.text_in(
            rest.split_top(name_height),
            Align2::CENTER,
            TextStyle::Secondary,
            &self.name,
            theme.text_dim.mix(theme.text, selected.max(hover)),
        );

        rest.split_top(NOTE_GAP);
        painter.text_in(
            rest,
            Align2::CENTER,
            TextStyle::Caption,
            &self.note,
            theme.text_faint,
        );

        response
    }
}

/// A picture over a short name that is switched on and off, for picking several of a few things.
///
/// ```
/// use pgui::prelude::*;
///
/// fn sports(ui: &mut Ui<'_>, sports: &mut [(String, Option<Texture>, bool)]) {
///     let count = sports.len();
///
///     ui.columns(count, 6.0, |index, ui| {
///         let (name, picture, is_on) = &mut sports[index];
///         let tile = ToggleTile::new(name.as_str(), *picture, *is_on);
///
///         if ui.add(tile).clicked() {
///             *is_on = !*is_on;
///         }
///     });
/// }
/// ```
#[derive(Debug, Clone)]
#[must_use = "add it with `ui.add(...)`"]
pub struct ToggleTile {
    id_salt: Id,
    name: String,
    picture: Option<Texture>,
    off_picture: Option<Texture>,
    is_on: bool,
    enabled: bool,
    is_low: bool,
}

impl ToggleTile {
    /// A tile called `name`. Its picture is faded while it is off.
    #[track_caller]
    pub fn new(name: impl Into<String>, picture: Option<Texture>, is_on: bool) -> Self {
        Self {
            id_salt: Id::of_caller(),
            name: name.into(),
            picture,
            off_picture: None,
            is_on,
            enabled: true,
            is_low: false,
        }
    }

    /// Shows the picture beside the name instead of over it, for places with little height.
    pub fn low(mut self) -> Self {
        self.is_low = true;
        self
    }

    /// Shows another picture while the tile is off, in the colour of text. A
    /// [greyscale](crate::ImageData::greyscale) copy of the picture works well.
    pub fn off_picture(mut self, picture: Option<Texture>) -> Self {
        self.off_picture = picture;
        self
    }

    /// Keeps the tile as it is, without dimming it, such as the last one that has to stay on.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// The width that shows the whole name.
    pub fn natural_width(&self, ui: &Ui<'_>) -> f32 {
        let look = self.look();
        let name = ui.ctx().text_width(look.text, &self.name);

        if self.is_low {
            look.padding.x * 2.0 + look.picture + look.gap + name
        } else {
            look.padding.x * 2.0 + name.max(look.picture)
        }
    }

    fn look(&self) -> ToggleTileLook {
        if self.is_low {
            ToggleTileLook {
                text: TextStyle::Body,
                picture: 18.0,
                gap: 8.0,
                padding: Vec2::new(10.0, 0.0),
                min_height: 38.0,
            }
        } else {
            ToggleTileLook {
                text: TextStyle::Caption,
                picture: 24.0,
                gap: 6.0,
                padding: Vec2::new(6.0, 10.0),
                min_height: 64.0,
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct ToggleTileLook {
    text: TextStyle,
    picture: f32,

    /// The space between the picture and the name.
    gap: f32,

    padding: Vec2,
    min_height: f32,
}

impl Widget for ToggleTile {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        const OFF_OPACITY: f32 = 0.75;
        const OFF_OPACITY_HOVERED: f32 = 0.9;

        let look = self.look();
        let line = ui.ctx().line_height(look.text);
        let contents = if self.is_low {
            line.max(look.picture)
        } else {
            look.picture + look.gap + line
        };

        let height = (contents + look.padding.y * 2.0)
            .ceil()
            .max(look.min_height);

        let natural_width = self.natural_width(ui);

        let id = ui.widget_id("toggle_tile", self.id_salt);
        let sense = if self.enabled {
            Sense::CLICK
        } else {
            Sense::HOVER
        };

        let size = Vec2::new(ui.available_width(), height);
        let response = ui.allocate_with_id(id, size, sense);

        let is_lit = self.enabled && response.hovered;
        let hover = ui.ctx_mut().animate_bool(id, is_lit);
        let on = ui.ctx_mut().animate_bool(id.with("on"), self.is_on);

        let theme = *ui.theme();
        let accent = ui.style().accent;
        let radius = ui.style().radii.field;
        let ink = theme.text_dim.mix(theme.text, on.max(hover));

        let tile = response.rect;
        let room = tile.w - look.padding.x * 2.0;
        let (content, picture_strip) = if self.is_low {
            let used = (natural_width - look.padding.x * 2.0).min(room);
            let mut content = tile.centered(used, contents);
            let strip = content.split_left(look.picture);

            content.split_left(look.gap);
            (content, strip)
        } else {
            let mut content = tile.centered(room, contents);
            let strip = content.split_top(look.picture);

            content.split_top(look.gap);
            (content, strip)
        };

        let picture_area = picture_strip.centered(look.picture, look.picture);

        let mut painter = ui.painter();
        let state = FieldState {
            hover,
            focus: on,
            failed: false,
        };

        // It lights up the way a text field does when it takes the focus.
        visuals::field_surface(&mut painter, tile, radius, FieldLook::Quiet, state);
        painter.rect(tile, radius, accent.faded_by(ACCENT_TINT * on));
        painter.rect(tile, radius, theme.tint(LIFT * hover));
        painter.text_in(content, Align2::CENTER, look.text, &self.name, ink);

        let picture_area = painter.snapped(picture_area);
        let mut paint_picture = |picture: Option<Texture>, tint: Color| {
            if let Some(picture) = picture
                && tint.a > 0
            {
                painter.image(picture_area, picture.id, tint, radius, UvRect::FULL);
            }
        };

        // The two pictures fade into each other.
        let off_opacity = lerp(OFF_OPACITY, OFF_OPACITY_HOVERED, hover);
        if self.off_picture.is_some() {
            let off_tint = theme.text.faded_by(off_opacity * (1.0 - on));
            paint_picture(self.off_picture, off_tint);
            paint_picture(self.picture, Color::WHITE.faded_by(on));
        } else {
            let opacity = lerp(off_opacity, 1.0, on);
            paint_picture(self.picture, Color::WHITE.faded_by(opacity));
        }

        response
    }
}

/// A round colour swatch, chosen or not: accent pickers.
#[derive(Debug, Clone, Copy)]
#[must_use = "add it with `ui.add(...)`"]
pub struct ColorSwatch {
    id_salt: Id,
    color: Color,
    selected: bool,
    size: f32,
}

impl ColorSwatch {
    /// The usual width and height.
    pub const SIZE: f32 = 24.0;

    /// A swatch of `color` that is not chosen.
    #[track_caller]
    pub fn new(color: Color) -> Self {
        Self {
            id_salt: Id::of_caller(),
            color,
            selected: false,
            size: Self::SIZE,
        }
    }

    /// Marks the swatch as chosen.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Sets the diameter.
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }
}

impl Widget for ColorSwatch {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        const RING_GAP: f32 = 2.0;

        let id = ui.widget_id("swatch", self.id_salt);
        let response = ui.allocate_with_id(id, Vec2::new(self.size, self.size), Sense::CLICK);

        let hover = ui.ctx_mut().animate_bool(id, response.hovered);
        let selected = ui
            .ctx_mut()
            .animate_bool(id.with("selected"), self.selected);

        let theme = *ui.theme();
        let swatch = response.rect;

        // The ring of the chosen swatch is bright. Under the pointer any swatch shows a faint one.
        let resting_ring = theme.text_faint.mix(theme.text, selected);
        let ring_color = theme.text.mix(resting_ring, hover);
        let ring_share = lerp(selected, 1.0, hover);

        let mut painter = ui.painter();
        painter.circle(swatch.center(), self.size * 0.5, self.color);
        painter.ring(
            swatch.center(),
            self.size * 0.5 - 0.5,
            1.0,
            theme.tint(HAIR_STRONG),
        );

        painter.ring(
            swatch.center(),
            self.size * 0.5 + RING_GAP + RING * 0.5,
            RING,
            ring_color.faded_by(ring_share),
        );

        response
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use crate::prelude::*;
    use crate::{InputEvent, RawInput};

    #[test]
    fn a_click_on_what_is_in_a_tile_picks_the_tile() {
        const SIZE: Vec2 = Vec2::new(120.0, 80.0);
        const MIDDLE: Vec2 = Vec2::new(60.0, 40.0);

        let mut ctx = Context::new();
        let mut run = |events: Vec<InputEvent>| {
            let input = RawInput {
                events,
                ..RawInput::default()
            };

            let mut is_picked = false;
            ctx.run(input, |ui| {
                let tile = SelectableTile::new("Wings", SIZE, |ui| {
                    ui.add(Avatar::new(None, SIZE.y));
                });

                is_picked = ui.add(tile).clicked();
            });

            is_picked
        };

        run(Vec::new());
        run(vec![InputEvent::PointerMove { position: MIDDLE }]);
        let pressed = run(vec![InputEvent::PointerDown {
            position: MIDDLE,
            modifiers: Modifiers::default(),
        }]);

        let released = run(vec![InputEvent::PointerUp { position: MIDDLE }]);

        assert!(pressed || released);
    }

    #[test]
    fn a_toggle_tile_fades_on_and_off() {
        const FRAME: Duration = Duration::from_millis(16);

        let mut ctx = Context::new();
        let mut now = Instant::now();

        // How far the tile is lit in the first frame of each state.
        let mut lit = |is_on| {
            now += FRAME;
            let input = RawInput {
                time: now,
                ..RawInput::default()
            };

            let mut tile = None;
            ctx.run(input, |ui| {
                tile = Some(ui.add(ToggleTile::new("Chess", None, is_on)).id);
            });

            tile.and_then(|id| ctx.animated_value(id.with("on")))
                .expect("the tile should remember how far it is lit")
        };

        assert_eq!(lit(false), 0.0);

        let switched_on = lit(true);
        assert!(switched_on > 0.0 && switched_on < 1.0);

        let switched_off = lit(false);
        assert!(switched_off > 0.0 && switched_off < switched_on);
    }
}
