//! Picking any colour.

use std::hash::Hash;
use std::ops::RangeInclusive;
use std::time::Duration;

use crate::input::Key;
use crate::overlays::{Popup, tooltip};
use crate::style::TextStyle;
use crate::ui::countdown::Countdown;
use crate::ui::{Id, Painter, Response, Sense, Ui, Widget};
use crate::widgets::{ColorSwatch, Separator, TextEdit};
use crate::{Color, Gradient, Rect, Vec2};

const PADDING: f32 = 12.0;

/// The sides of the square, which is smaller in a low window.
const SQUARE: RangeInclusive<f32> = 120.0..=200.0;
const STRIP_GAP: f32 = 14.0;
const SECTION_GAP: f32 = 14.0;

/// The thickness of the hue and opacity strips.
const STRIP: f32 = 12.0;

const ROW_GAP: f32 = 8.0;
const CONTROL_GAP: f32 = 6.0;
const MIN_ROW_HEIGHT: f32 = 28.0;
const ROW_PADDING: f32 = 5.0;
const COMPARISON_WIDTH: f32 = 40.0;
const RADIUS: f32 = 6.0;

const FULL_TURN: f32 = 360.0;

/// The time a check mark or a failed paste shows.
const FEEDBACK: Duration = Duration::from_millis(1200);

/// A swatch that opens a picker for any colour, with its opacity.
///
/// ```
/// use pgui::prelude::*;
///
/// fn highlight_option(ui: &mut Ui<'_>, highlight: &mut Color) {
///     ui.horizontal(|ui| {
///         ui.label("Highlight");
///
///         if ui.add(ColorPicker::new(highlight)).changed() {
///             // Save the colour.
///         }
///     });
/// }
/// ```
#[derive(Debug)]
#[must_use = "add it with `ui.add(...)`"]
pub struct ColorPicker<'a> {
    id_salt: Id,
    color: &'a mut Color,
    is_opaque: bool,
    from_left: bool,
}

impl<'a> ColorPicker<'a> {
    /// The width and height of the swatch that opens the picker.
    pub const SIZE: f32 = ColorSwatch::SIZE;

    /// A button that shows `color` and opens a popup to change it.
    #[track_caller]
    pub fn new(color: &'a mut Color) -> Self {
        Self {
            id_salt: Id::of_caller(),
            color,
            is_opaque: false,
            from_left: false,
        }
    }

    /// Leaves the opacity out, for a colour that nothing should show through. The colour keeps the
    /// opacity it has.
    pub fn opaque(mut self) -> Self {
        self.is_opaque = true;
        self
    }

    /// Opens the picker to the right of the swatch instead of to its left, away from something that
    /// should stay in view.
    pub fn from_left(mut self) -> Self {
        self.from_left = true;
        self
    }
}

impl Widget for ColorPicker<'_> {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        let id = ui.widget_id("color_picker", self.id_salt);
        let popup = id.with("popup");
        let is_open = ui.ctx().is_popup_open(popup);

        let mut response = ui
            .push_id(id, |ui| {
                ui.add(ColorSwatch::new(*self.color).selected(is_open))
            })
            .inner;

        if response.clicked() {
            ui.ctx_mut()
                .memory_mut()
                .insert(id, Picker::new(*self.color));

            ui.ctx_mut().open_popup(popup);
        }

        let Some(mut picker) = ui.ctx_mut().memory_mut().take::<Picker>(id) else {
            return response;
        };

        picker.follow(*self.color);

        let size = PickerSize::fitting(ui, self.is_opaque);
        let mut place = Popup::below(popup, response.rect)
            .padding(PADDING)
            .min_width(size.width + PADDING * 2.0);

        if self.from_left {
            place = place.from_left();
        }

        place.show(ui, |ui| {
            ui.push_id(id, |ui| picker.show(ui, size, self.is_opaque))
        });

        // A pasted colour can have an opacity of its own.
        if self.is_opaque {
            picker.color.a = self.color.a;
        }

        if picker.color != *self.color {
            *self.color = picker.color;
            response.mark_changed();
        }

        ui.ctx_mut().memory_mut().insert(id, picker);

        response
    }
}

/// A colour by hue in degrees, and by saturation and value from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Hsv {
    hue: f32,
    saturation: f32,
    value: f32,
}

impl Hsv {
    /// Differences between channels smaller than this do not make a hue.
    const GREY: f32 = 0.0001;

    fn from_color(color: Color) -> Self {
        let [red, green, blue, _] = color.to_floats();

        let value = red.max(green).max(blue);
        let spread = value - red.min(green).min(blue);

        let sixths = if spread <= Self::GREY {
            0.0
        } else if value == red {
            (green - blue) / spread
        } else if value == green {
            (blue - red) / spread + 2.0
        } else {
            (red - green) / spread + 4.0
        };

        let saturation = if value <= Self::GREY {
            0.0
        } else {
            spread / value
        };

        Self {
            hue: (sixths / 6.0).rem_euclid(1.0) * FULL_TURN,
            saturation,
            value,
        }
    }

    fn to_color(self, alpha: u8) -> Color {
        // Each channel is a wave around the wheel. The three are a third of a turn apart.
        let channel = |shift: f32| {
            let sixths = (self.hue / 60.0 + shift).rem_euclid(6.0);
            let wave = ((sixths - 3.0).abs() - 1.0).clamp(0.0, 1.0);
            let share = 1.0 - self.saturation + self.saturation * wave;

            (self.value * share * 255.0).round() as u8
        };

        Color::rgba(channel(0.0), channel(4.0), channel(2.0), alpha)
    }

    /// Whether the colour shows its hue. Greys and black do not have one.
    fn has_hue(self) -> bool {
        self.saturation > Self::GREY && self.value > Self::GREY
    }
}

/// The fields a colour can be typed into.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Field {
    Hex,
    Red,
    Green,
    Blue,
}

impl Field {
    const CHANNELS: [Self; 3] = [Self::Red, Self::Green, Self::Blue];

    fn label(self) -> &'static str {
        match self {
            Self::Hex => "#",
            Self::Red => "R",
            Self::Green => "G",
            Self::Blue => "B",
        }
    }

    fn max_length(self) -> usize {
        match self {
            // Room for a pasted colour with spaces around it.
            Self::Hex => 24,
            Self::Red | Self::Green | Self::Blue => 3,
        }
    }

    /// Tells the characters that can be typed into the field.
    fn accepts(self) -> fn(char) -> bool {
        match self {
            Self::Hex => |character| character.is_ascii_hexdigit() || character == '#',
            Self::Red | Self::Green | Self::Blue => |character| character.is_ascii_digit(),
        }
    }

    /// The text field for this part of a colour, without its size.
    fn edit(self, text: &mut String) -> TextEdit<'_> {
        const PADDING: f32 = 9.0;

        TextEdit::new(text)
            .id_salt(self)
            .label(self.label(), 0.0)
            .text_style(TextStyle::Secondary)
            .max_length(self.max_length())
            .accepts(self.accepts())
            .padding(PADDING)
    }

    /// The width that shows any value of the field.
    fn natural_width(self, ui: &Ui<'_>, is_opaque: bool) -> f32 {
        // D is the widest hex digit in nearly every font.
        let widest = match self {
            Self::Hex if is_opaque => "DDDDDD",
            Self::Hex => "DDDDDDDD",
            Self::Red | Self::Green | Self::Blue => "255",
        };

        self.edit(&mut String::new()).width_for(ui, widest)
    }

    fn text(self, color: Color) -> String {
        match self {
            Self::Hex => hex_digits(color),
            Self::Red => color.r.to_string(),
            Self::Green => color.g.to_string(),
            Self::Blue => color.b.to_string(),
        }
    }

    /// `color` with what was typed into this field, or nothing while that is not a colour yet.
    fn read(self, text: &str, color: Color) -> Option<Color> {
        let channel = || Some(text.parse::<u16>().ok()?.min(255) as u8);

        Some(match self {
            // Three digits may be the start of six.
            Self::Hex if short_hex(text).is_some() => return None,
            Self::Hex => parse_color(text, color.a)?,

            Self::Red => Color {
                r: channel()?,
                ..color
            },
            Self::Green => Color {
                g: channel()?,
                ..color
            },
            Self::Blue => Color {
                b: channel()?,
                ..color
            },
        })
    }
}

#[derive(Debug, Clone, Copy)]
struct PickerSize {
    width: f32,

    /// The height of the area with the saturations and values.
    square: f32,

    /// The height of the fields and buttons.
    row: f32,
}

impl PickerSize {
    /// The largest size that fits in the window. In a low one the square gives way, so that the
    /// fields stay in view. It is wide enough for every field to show its whole value.
    fn fitting(ui: &Ui<'_>, is_opaque: bool) -> Self {
        let line = ui.ctx().line_height(TextStyle::Secondary);
        let row = (line + ROW_PADDING * 2.0).max(MIN_ROW_HEIGHT);

        let below = STRIP_GAP + STRIP + SECTION_GAP + row + ROW_GAP + row;
        let margins = (PADDING + STRIP_GAP) * 2.0;
        let room = ui.ctx().screen_rect().h - below - margins;

        let square = room.clamp(*SQUARE.start(), *SQUARE.end()).floor();

        let hex = Field::Hex.natural_width(ui, is_opaque);
        let hex_row = COMPARISON_WIDTH + hex + (row + CONTROL_GAP) * 2.0 + CONTROL_GAP;

        let count = Field::CHANNELS.len() as f32;
        let channel = Field::CHANNELS
            .map(|channel| channel.natural_width(ui, is_opaque))
            .into_iter()
            .fold(0.0, f32::max);

        let channel_row = channel * count + CONTROL_GAP * (count - 1.0);

        Self {
            width: (square + STRIP_GAP + STRIP).max(hex_row).max(channel_row),
            square,
            row,
        }
    }
}

#[derive(Debug, Clone)]
struct Picker {
    color: Color,

    /// Kept apart from the colour, since greys and black have no hue of their own.
    hsv: Hsv,

    /// The colour before anything was picked.
    original: Color,

    /// The field that is being typed into, with its text. The others show the colour.
    edited: Option<(Field, String)>,
}

impl Picker {
    fn new(color: Color) -> Self {
        Self {
            color,
            hsv: Hsv::from_color(color),
            original: color,
            edited: None,
        }
    }

    /// Takes over a colour that was changed from outside.
    fn follow(&mut self, color: Color) {
        if color != self.color {
            self.set_color(color);
        }
    }

    fn set_color(&mut self, color: Color) {
        let hsv = Hsv::from_color(color);

        self.color = color;
        self.hsv = if hsv.has_hue() {
            hsv
        } else {
            Hsv {
                hue: self.hsv.hue,
                ..hsv
            }
        };
    }

    fn set_hsv(&mut self, hsv: Hsv) {
        self.hsv = hsv;
        self.color = hsv.to_color(self.color.a);
    }

    fn show(&mut self, ui: &mut Ui<'_>, size: PickerSize, is_opaque: bool) {
        let PickerSize { width, square, row } = size;

        ui.set_spacing(0.0);
        let mut area = ui.allocate_space(Vec2::new(width, square));

        // Without the strip for the opacity there is more room for the others.
        let width = if is_opaque {
            width
        } else {
            width - STRIP_GAP - STRIP
        };

        self.show_square(ui, area.split_left(width));

        if !is_opaque {
            self.show_alpha(ui, area.split_right(STRIP));
        }

        ui.add_space(STRIP_GAP);
        let hue = ui.allocate_space(Vec2::new(width, STRIP));
        self.show_hue(ui, hue.with_size(width, STRIP));
        ui.add(Separator::default().spacing(SECTION_GAP));

        ui.row(row, |ui| {
            ui.set_spacing(CONTROL_GAP);
            self.show_comparison(ui, row);

            let hex_width = ui.available_width() - (row + CONTROL_GAP) * 2.0;
            self.show_field(ui, Field::Hex, Vec2::new(hex_width, row));
            self.show_clipboard(ui, row);
        });

        ui.add_space(ROW_GAP);
        ui.columns(Field::CHANNELS.len(), CONTROL_GAP, |index, ui| {
            let size = Vec2::new(ui.available_width(), row);
            self.show_field(ui, Field::CHANNELS[index], size);
        });
    }

    // ---- Dragging -------------------------------------------------------------------------------

    /// The square of saturations and values of the current hue.
    fn show_square(&mut self, ui: &mut Ui<'_>, area: Rect) {
        let drag = drag_in(ui, "square", area, area);

        if let Some(picked) = drag.place {
            self.set_hsv(Hsv {
                saturation: picked.x,
                value: 1.0 - picked.y,
                ..self.hsv
            });
        }

        let handle = Vec2::new(
            area.x + self.hsv.saturation * area.w,
            area.y + (1.0 - self.hsv.value) * area.h,
        );

        let solid = self.color.with_alpha(u8::MAX);
        let mut painter = ui.painter();
        painter.color_square(area, RADIUS, self.hsv.hue);
        paint_handle(&mut painter, handle, solid, drag.grip);
    }

    fn show_hue(&mut self, ui: &mut Ui<'_>, area: Rect) {
        /// A full turn would be the same red as the start, and the handle would jump there.
        const LAST: f32 = 359.9;
        const STOPS: usize = 6;

        let track = area.inset_xy(STRIP * 0.5, 0.0);
        let drag = drag_in(ui, "hue", area, track);

        if let Some(picked) = drag.place {
            self.set_hsv(Hsv {
                hue: picked.x * LAST,
                ..self.hsv
            });
        }

        let pure = |hue: f32| {
            let color = Hsv {
                hue,
                saturation: 1.0,
                value: 1.0,
            };

            color.to_color(u8::MAX)
        };

        let stop = |index: usize| pure(index as f32 / STOPS as f32 * FULL_TURN);
        let width = track.w / STOPS as f32;

        // The wheel starts and ends with the same red, which fills the round ends.
        let mut painter = ui.painter();
        painter.rect(area, STRIP * 0.5, stop(0));

        for index in 0..STOPS {
            let part = Rect::new(track.x + index as f32 * width, area.y, width, area.h);
            painter.gradient(part, Gradient::horizontal(stop(index), stop(index + 1)));
        }

        let handle = Vec2::new(
            track.x + self.hsv.hue / FULL_TURN * track.w,
            area.center().y,
        );

        paint_handle(&mut painter, handle, pure(self.hsv.hue), drag.grip);
    }

    fn show_alpha(&mut self, ui: &mut Ui<'_>, area: Rect) {
        let track = area.inset_xy(0.0, STRIP * 0.5);
        let drag = drag_in(ui, "alpha", area, track);

        if let Some(picked) = drag.place {
            self.color.a = ((1.0 - picked.y) * f32::from(u8::MAX)).round() as u8;
        }

        let solid = self.color.with_alpha(u8::MAX);
        let share = f32::from(self.color.a) / f32::from(u8::MAX);
        let handle = Vec2::new(area.center().x, track.y + (1.0 - share) * track.h);

        let mut painter = ui.painter();
        paint_checkers(&mut painter, area);

        let fade = Gradient::vertical(solid, solid.with_alpha(0));
        painter.rounded_gradient(area, STRIP * 0.5, fade);
        paint_handle(&mut painter, handle, solid, drag.grip);
    }

    // ---- Fields and buttons ---------------------------------------------------------------------

    /// The original colour next to the current one. Clicking the original goes back to it.
    fn show_comparison(&mut self, ui: &mut Ui<'_>, height: f32) {
        let mut after = ui.allocate_space(Vec2::new(COMPARISON_WIDTH, height));
        let whole = after;
        let before = after.split_left(COMPARISON_WIDTH * 0.5);

        let id = ui.make_id("original");
        let response = ui.interact(before, id, Sense::CLICK);
        if response.clicked() {
            self.edited = None;
            self.set_color(self.original);
        }

        let edge = ui.theme().border;
        let mut painter = ui.painter();
        let radii = painter.radii(RADIUS);

        for (half, color) in [(before, self.original), (after, self.color)] {
            painter.rect_with_radii(half, radii.for_part(half, whole), color.with_alpha(u8::MAX));
        }

        painter.outline_with_radii(whole, radii, 1.0, edge);

        tooltip(ui, &response, "Back to the original color");
    }

    fn show_field(&mut self, ui: &mut Ui<'_>, field: Field, size: Vec2) {
        let mut text = match &self.edited {
            Some((edited, text)) if *edited == field => text.clone(),
            _ => field.text(self.color),
        };

        let edit = field.edit(&mut text).width(size.x).height(size.y).show(ui);

        if edit.submitted {
            ui.input_mut().consume_key(Key::Enter);
            ui.ctx_mut().clear_focus();
        }

        if edit.response.changed() {
            if let Some(color) = field.read(&text, self.color) {
                self.set_color(color);
            }

            self.edited = Some((field, text));
        } else if !edit.response.has_focus()
            && let Some((_, text)) = self.edited.take_if(|(edited, _)| *edited == field)
            && field == Field::Hex
            && let Some(color) = short_hex(&text)
        {
            self.set_color(color.with_alpha(self.color.a));
        }
    }

    fn show_clipboard(&mut self, ui: &mut Ui<'_>, size: f32) {
        let copied = ui.make_id("copied");
        let refused = ui.make_id("refused");
        let takes_shortcuts = ui.ctx().focused().is_none();

        let glyph = if Countdown::remaining(ui, copied, FEEDBACK).is_some() {
            Glyph::Done
        } else {
            Glyph::Copy
        };

        let copy = ui.add(ClipboardButton { glyph, size });
        tooltip(ui, &copy, "Copy hex code");

        let copies = takes_shortcuts && ui.input_mut().consume_shortcut(Key::Letter('c'));
        if copy.clicked() || copies {
            let text = format!("#{}", hex_digits(self.color));
            ui.ctx_mut().clipboard().set_text(&text);
            Countdown::start(ui, copied);
            Countdown::stop(ui, refused);
        }

        let glyph = if Countdown::remaining(ui, refused, FEEDBACK).is_some() {
            Glyph::Refused
        } else {
            Glyph::Paste
        };

        let paste = ui.add(ClipboardButton { glyph, size });
        tooltip(ui, &paste, "Paste a color");

        let pastes = takes_shortcuts && ui.input_mut().consume_shortcut(Key::Letter('v'));
        if paste.clicked() || pastes {
            let text = ui.ctx_mut().clipboard().text().unwrap_or_default();

            if let Some(color) = parse_color(&text, self.color.a) {
                self.edited = None;
                self.set_color(color);
            } else {
                Countdown::start(ui, refused);
                Countdown::stop(ui, copied);
            }
        }
    }
}

/// The pointer's interaction with one of the draggable areas.
struct Drag {
    /// The position of the pointer on the track while it drags, from 0 to 1 on both axes.
    place: Option<Vec2>,

    /// The growth of the handle under the pointer, from 0 to 1.
    grip: f32,
}

/// Lets the pointer drag in `area`. The handle moves along `track`, which leaves room at the ends.
fn drag_in(ui: &mut Ui<'_>, name: &str, area: Rect, track: Rect) -> Drag {
    let id = ui.make_id(name);
    let response = ui.interact(area, id, Sense::DRAG);
    let is_held = response.held_at.is_some();
    let grip = ui.ctx_mut().animate_bool(id.with("grip"), is_held);

    let place = response.held_at.map(|pointer| {
        Vec2::new(
            ((pointer.x - track.x) / track.w).clamp(0.0, 1.0),
            ((pointer.y - track.y) / track.h).clamp(0.0, 1.0),
        )
    });

    Drag { place, grip }
}

/// The round handle that marks what is picked, filled with that colour.
fn paint_handle(painter: &mut Painter<'_>, center: Vec2, color: Color, grip: f32) {
    const RADIUS: f32 = 8.0;
    const GROWTH: f32 = 1.5;
    const RIM: f32 = 2.0;

    const SHADOW: Color = Color::rgba(0, 0, 0, 110);
    const SHADOW_DROP: f32 = 1.0;
    const SHADOW_SPREAD: f32 = 4.0;

    /// The line that keeps the white rim visible on a white colour.
    const EDGE: Color = Color::rgba(0, 0, 0, 60);
    const EDGE_WIDTH: f32 = 1.0;

    let radius = RADIUS + GROWTH * grip;
    let place = Rect::new(center.x, center.y + SHADOW_DROP, 0.0, 0.0).outset(radius);

    painter.with_roundness(1.0, |painter| {
        painter.shadow(place, radius, SHADOW_SPREAD, SHADOW);
    });

    painter.circle(center, radius + EDGE_WIDTH, EDGE);
    painter.circle(center, radius, Color::WHITE);
    painter.circle(center, radius - RIM, color);
}

/// The checkered ground that shows through a colour which is not opaque.
fn paint_checkers(painter: &mut Painter<'_>, area: Rect) {
    const LIGHT: Color = Color::rgb(236, 236, 240);
    const DARK: Color = Color::rgb(190, 190, 198);
    const COLUMNS: usize = 2;

    let width = area.w / COLUMNS as f32;
    let rows = (area.h / width).round().max(2.0) as usize;
    let height = area.h / rows as f32;
    let radii = painter.radii(STRIP * 0.5);

    painter.rect_with_radii(area, radii, LIGHT);

    for row in 0..rows {
        let column = row % COLUMNS;
        let square = Rect::new(
            area.x + column as f32 * width,
            area.y + row as f32 * height,
            width,
            height,
        );

        painter.rect_with_radii(square, radii.for_part(square, area), DARK);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Glyph {
    Copy,
    Paste,
    Done,
    Refused,
}

/// A small button without a background until it is pointed at.
struct ClipboardButton {
    glyph: Glyph,
    size: f32,
}

impl Widget for ClipboardButton {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        const GLYPH: f32 = 14.0;

        let sense = Sense::CLICK.keeping_focus();
        let id = ui.next_auto_id();
        let response = ui.allocate_with_id(id, Vec2::new(self.size, self.size), sense);
        let hover = ui.ctx_mut().animate_bool(id, response.hovered);

        let theme = *ui.theme();
        let ink = theme.text_dim.mix(theme.text, hover);
        let behind = theme.popup.mix(theme.control_hover, hover);
        let area = response.rect.centered(GLYPH, GLYPH);

        let mut painter = ui.painter();
        painter.rect(response.rect, RADIUS, theme.control_hover.faded_by(hover));
        match self.glyph {
            Glyph::Copy => paint_sheets(&mut painter, area, behind, ink),
            Glyph::Paste => paint_clipboard(&mut painter, area, behind, ink),
            Glyph::Refused => paint_clipboard(&mut painter, area, behind, theme.error),
            Glyph::Done => painter.check(area, theme.success),
        }

        response
    }
}

const GLYPH_LINE: f32 = 1.5;
const GLYPH_RADIUS: f32 = 2.5;

fn paint_sheets(painter: &mut Painter<'_>, area: Rect, behind: Color, ink: Color) {
    const SHARE: f32 = 0.68;

    let size = area.w * SHARE;
    let back = area.with_size(size, size);
    let front = back.translate(Vec2::new(area.w - size, area.h - size));

    for sheet in [back, front] {
        painter.rect(sheet, GLYPH_RADIUS, behind);
        painter.outline(sheet, GLYPH_RADIUS, GLYPH_LINE, ink);
    }
}

fn paint_clipboard(painter: &mut Painter<'_>, area: Rect, behind: Color, ink: Color) {
    const BOARD: Rect = Rect::new(0.12, 0.12, 0.76, 0.88);
    const CLIP: Rect = Rect::new(0.3, 0.0, 0.4, 0.26);

    let part = |share: Rect| {
        Rect::new(
            area.x + area.w * share.x,
            area.y + area.h * share.y,
            area.w * share.w,
            area.h * share.h,
        )
    };

    painter.rect(part(BOARD), GLYPH_RADIUS, behind);
    painter.outline(part(BOARD), GLYPH_RADIUS, GLYPH_LINE, ink);
    painter.rect(part(CLIP), GLYPH_LINE, ink);
}

// ---- Colours as text ----------------------------------------------------------------------------

/// The colour as six hex digits, or eight when it is not opaque.
fn hex_digits(color: Color) -> String {
    let Color { r, g, b, a } = color;

    if a == u8::MAX {
        format!("{r:02X}{g:02X}{b:02X}")
    } else {
        format!("{r:02X}{g:02X}{b:02X}{a:02X}")
    }
}

/// A colour from three hex digits, each standing for two of the same.
fn short_hex(text: &str) -> Option<Color> {
    let text = text.trim();
    let digits = text.strip_prefix('#').unwrap_or(text);

    if digits.len() != 3 || !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
        return None;
    }

    let doubled: String = digits.chars().flat_map(|digit| [digit, digit]).collect();
    Color::from_hex(&doubled)
}

/// Reads hex digits, or red, green and blue as numbers such as `rgb(120, 80, 200)`. A colour that
/// does not say how opaque it is gets `alpha`.
fn parse_color(text: &str, alpha: u8) -> Option<Color> {
    let text = text.trim();
    let digits = text.strip_prefix('#').unwrap_or(text);

    let is_hex = digits.bytes().all(|digit| digit.is_ascii_hexdigit());
    match digits.len() {
        3 | 6 if is_hex => {
            let color = short_hex(digits).or_else(|| Color::from_hex(digits))?;
            return Some(color.with_alpha(alpha));
        }
        8 if is_hex => return Color::from_hex(digits),
        _ => {}
    }

    let channels: Vec<u8> = digits
        .split(|character: char| !character.is_ascii_digit())
        .filter(|number| !number.is_empty())
        .take(4)
        .map(|number| number.parse().ok())
        .collect::<Option<_>>()?;

    match channels[..] {
        [red, green, blue] => Some(Color::rgba(red, green, blue, alpha)),
        [red, green, blue, alpha] => Some(Color::rgba(red, green, blue, alpha)),
        _ => None,
    }
}

impl Ui<'_> {
    /// A button that shows `color` and opens a popup to change it.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # struct Form { highlight: Color }
    /// # impl Form { fn show(&mut self, ui: &mut Ui<'_>) {
    /// ui.color_picker(&mut self.highlight);
    /// # }}
    /// ```
    #[track_caller]
    pub fn color_picker(&mut self, color: &mut Color) -> Response {
        self.add(ColorPicker::new(color))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::event::{InputEvent, Modifiers};
    use crate::ui::RawInput;

    #[test]
    fn colors_survive_the_way_through_hue_and_back() {
        for color in [
            Color::rgb(255, 0, 0),
            Color::rgb(12, 200, 90),
            Color::rgb(250, 128, 114),
            Color::rgb(1, 2, 3),
            Color::rgb(128, 128, 128),
            Color::BLACK,
            Color::WHITE,
        ] {
            assert_eq!(Hsv::from_color(color).to_color(255), color);
        }
    }

    #[test]
    fn a_grey_keeps_the_hue_that_was_picked() {
        let mut picker = Picker::new(Color::rgb(0, 0, 255));
        picker.set_color(Color::rgb(90, 90, 90));

        assert!((picker.hsv.hue - 240.0).abs() < 0.01);
    }

    #[test]
    fn a_picker_without_opacity_leaves_the_opacity_alone() {
        let seen_through = Color::rgba(120, 80, 200, 90);
        let mut color = seen_through;
        let mut ctx = crate::Context::new();
        let mut swatch = None;

        // The pointer comes in, presses the swatch, lets go and leaves the picker open.
        for step in 0..5 {
            let place = swatch.map_or(Vec2::new(1.0, 1.0), |rect: Rect| rect.center());
            let event = match step {
                2 => InputEvent::PointerDown {
                    position: place,
                    modifiers: Modifiers::default(),
                },
                3 => InputEvent::PointerUp { position: place },
                _ => InputEvent::PointerMove { position: place },
            };

            let input = RawInput {
                screen_size: Vec2::new(600.0, 600.0),
                events: vec![event],
                ..RawInput::default()
            };

            ctx.run(input, |ui| {
                let picker = ColorPicker::new(&mut color).opaque();
                swatch = Some(ui.add(picker).rect);
            });
        }

        assert!(ctx.any_popup_open());
        assert_eq!(color, seen_through);
    }

    #[test]
    fn every_field_shows_its_whole_value() {
        let mut ctx = crate::Context::new();
        ctx.style_mut().font_sizes.secondary = 18.0;

        ctx.run(RawInput::default(), |ui| {
            let size = PickerSize::fitting(ui, false);
            let room_for =
                |field: Field, value| field.edit(&mut String::new()).width_for(ui, value);

            let beside_hex = COMPARISON_WIDTH + (size.row + CONTROL_GAP) * 2.0 + CONTROL_GAP;
            assert!(size.width - beside_hex >= room_for(Field::Hex, "DDDDDDDD"));

            let channel = (size.width - CONTROL_GAP * 2.0) / 3.0;
            assert!(channel >= room_for(Field::Green, "255"));
        });
    }

    #[test]
    fn colors_are_read_in_several_notations() {
        let violet = Color::rgb(120, 80, 200);

        assert_eq!(parse_color("#7850C8", 255), Some(violet));
        assert_eq!(parse_color(" 7850c8 ", 255), Some(violet));
        assert_eq!(parse_color("rgb(120, 80, 200)", 255), Some(violet));
        assert_eq!(
            parse_color("120 80 200 10", 255),
            Some(violet.with_alpha(10))
        );

        assert_eq!(parse_color("#abc", 9), Some(Color::rgba(170, 187, 204, 9)));
    }

    #[test]
    fn what_is_not_a_color_is_refused() {
        for text in [
            "",
            "hello",
            "12, 80",
            "300, 0, 0",
            "#12345",
            "\u{e5}\u{e4}\u{f6}",
        ] {
            assert_eq!(parse_color(text, 255), None, "{text}");
        }
    }

    #[test]
    fn three_digits_wait_until_the_field_is_left() {
        assert_eq!(Field::Hex.read("abc", Color::WHITE), None);
        assert_eq!(
            Field::Hex.read("abcdef", Color::WHITE),
            Some(Color::rgb(0xAB, 0xCD, 0xEF))
        );
    }

    #[test]
    fn channels_stop_at_their_highest_value() {
        let color = Field::Green.read("999", Color::BLACK);
        assert_eq!(color, Some(Color::rgb(0, 255, 0)));
    }
}
