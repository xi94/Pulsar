//! Round profile pictures.

use crate::graphics::{Texture, UvRect};
use crate::style::{TextStyle, Theme};
use crate::ui::{Align2, Painter, Response, Sense, Ui, Widget};
use crate::{Color, Rect, Vec2};

/// An ornament around an [`Avatar`] and its placement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AvatarOrnament {
    /// The picture to lay around the avatar.
    pub picture: Texture,

    /// The width of the ornament, as a multiple of the avatar's size.
    pub width: f32,

    /// The position of the avatar's centre within the ornament, as a share of the ornament's
    /// height.
    pub center: f32,

    /// The reach of the ornament above the avatar's centre, as a multiple of the avatar's size.
    /// Empty space along the edge of the picture does not count.
    pub above: f32,

    /// The reach of the ornament below the avatar's centre.
    pub below: f32,
}

impl AvatarOrnament {
    /// The ornament while it is spread by `amount`, from 0 to 1.
    fn opened(self, amount: f32) -> Self {
        const GROWTH: f32 = 0.07;

        Self {
            width: self.width * (1.0 + GROWTH * amount),
            ..self
        }
    }
}

/// A round picture of a person, with an optional badge, ring or ornament around it.
///
/// Rings, badges and ornaments reach past the size of the avatar, so leave some room for them.
///
/// ```
/// use pgui::prelude::*;
///
/// fn profile(ui: &mut Ui<'_>, photo: Option<Texture>, is_online: bool, unread: u32) {
///     let mut avatar = Avatar::new(photo, 40.0);
///
///     if is_online {
///         avatar = avatar.ring(ui.theme().success);
///     }
///     if unread > 0 {
///         avatar = avatar.badge(unread.to_string());
///     }
///
///     ui.add(avatar);
/// }
/// ```
#[derive(Debug, Clone)]
#[must_use = "add it with `ui.add(...)`"]
pub struct Avatar {
    picture: Option<Texture>,
    size: f32,
    is_muted: bool,
    ring: Option<Color>,
    ornament: Option<AvatarOrnament>,
    has_ornament_room: bool,
    opened: f32,
    badge: Option<String>,
    is_framed: bool,
}

impl Avatar {
    /// An avatar `size` pixels across. Without a picture, only its outline shows.
    pub fn new(picture: Option<Texture>, size: f32) -> Self {
        Self {
            picture,
            size,
            is_muted: false,
            ring: None,
            ornament: None,
            has_ornament_room: false,
            opened: 0.0,
            badge: None,
            is_framed: false,
        }
    }

    /// Fades the picture, for one that only stands in for a missing picture.
    pub fn muted(mut self, is_muted: bool) -> Self {
        self.is_muted = is_muted;
        self
    }

    /// Draws a ring a little outside the picture.
    pub fn ring(mut self, color: Color) -> Self {
        self.ring = Some(color);
        self
    }

    /// Lays a picture over and around the avatar, such as wings or a wreath. Its glowing parts stay
    /// visible on a light theme.
    pub fn ornament(mut self, ornament: AvatarOrnament) -> Self {
        self.ornament = Some(ornament);
        self
    }

    /// Takes up the ornament's size as well, so that the two are centred as one.
    pub fn with_ornament_room(mut self) -> Self {
        self.has_ornament_room = true;
        self
    }

    /// Spreads the ornament a little, from 0 for its usual size to 1.
    ///
    /// Pass how lit the card around the avatar is, and its wings open under the pointer. The avatar
    /// takes up the same space either way.
    pub fn opened(mut self, amount: f32) -> Self {
        self.opened = amount;
        self
    }

    /// Shows a short text on the lower edge, such as a level or a count.
    pub fn badge(mut self, text: impl Into<String>) -> Self {
        self.badge = Some(text.into());
        self
    }

    /// Puts a quiet ring around the picture and shows its badge as a pill.
    ///
    /// This suits an avatar that is shown large and on its own.
    pub fn framed(mut self) -> Self {
        self.is_framed = true;
        self
    }

    /// The space it takes, for a row that is as tall as its avatar.
    pub fn size(&self) -> Vec2 {
        let (_, room) = self.face_and_room();
        room.size()
    }

    /// The picture in the origin, and the space around it.
    fn face_and_room(&self) -> (Rect, Rect) {
        let face = Rect::new(0.0, 0.0, self.size, self.size);
        let ornament = self.ornament.filter(|_| self.has_ornament_room);
        let room = ornament.map_or(face, |ornament| ornament_room(face, ornament));

        (face, room)
    }
}

impl Widget for Avatar {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        const MUTED_OPACITY: f32 = 0.55;
        const RING_GAP: f32 = 3.0;
        const RING_WIDTH: f32 = 1.5;
        const RING_OPACITY: f32 = 0.9;

        // Where everything is around a face in the origin, which only the room around it moves.
        let (face, room) = self.face_and_room();

        let response = ui.allocate(room.size(), Sense::DISPLAY);
        let face = ui
            .painter()
            .snapped(face.translate(response.rect.origin() - room.origin()));

        let ornament = self.ornament.map(|ornament| ornament.opened(self.opened));

        let mut painter = ui.painter();
        if let Some(ornament) = ornament {
            let area = ornament_area(face, ornament);
            painter.glow_backing(area, ornament.picture.id, 1.0, UvRect::FULL);
        }

        painter.with_roundness(1.0, |painter| {
            if self.is_framed {
                paint_frame(painter, face);
            }

            let radius = face.w * 0.5;
            let (line, edge) = edge_line(painter.theme(), face, self.ornament.is_some());

            if let Some(picture) = self.picture {
                let opacity = if self.is_muted { MUTED_OPACITY } else { 1.0 };
                let uv = UvRect::cover(1.0, picture.aspect());

                painter.image(face, picture.id, Color::WHITE.faded_by(opacity), radius, uv);
            }

            painter.outline(line, line.w * 0.5, 1.0, edge);

            if let Some(color) = self.ring {
                let ring = face.outset(RING_GAP);
                painter.outline(ring, ring.w * 0.5, RING_WIDTH, color.faded_by(RING_OPACITY));
            }
        });

        if let Some(ornament) = ornament {
            paint_ornament(&mut painter, face, ornament);
        }

        if let Some(badge) = &self.badge {
            let look = if self.is_framed { PILL } else { TAG };
            paint_badge(&mut painter, face, badge, look);
        }

        response
    }
}

/// The path of the line around the picture, and its colour. A light line would cut a jagged edge
/// into the picture on a light theme, and shine through the inner rim of an ornament.
fn edge_line(theme: &Theme, face: Rect, has_ornament: bool) -> (Rect, Color) {
    const STRENGTH_ON_LIGHT: f32 = 0.35;

    /// Half of the line lies outside the picture, where it softens the step to a light background.
    const REACH_ON_LIGHT: f32 = 0.5;

    if has_ornament {
        (face, Color::BLACK)
    } else if theme.is_light() {
        (face.outset(REACH_ON_LIGHT), theme.tint(STRENGTH_ON_LIGHT))
    } else {
        (face, theme.separator)
    }
}

/// The space taken by the avatar and the visible part of its ornament.
fn ornament_room(face: Rect, ornament: AvatarOrnament) -> Rect {
    let middle = face.center().y;
    let top = middle - ornament.above.max(0.5) * face.h;
    let bottom = middle + ornament.below.max(0.5) * face.h;
    let width = ornament.width.max(1.0) * face.w;

    Rect::new(face.center().x - width * 0.5, top, width, bottom - top)
}

fn ornament_area(face: Rect, ornament: AvatarOrnament) -> Rect {
    let width = face.w * ornament.width;
    let height = width / ornament.picture.aspect();
    let middle = face.center();

    Rect::new(
        middle.x - width * 0.5,
        middle.y - height * ornament.center,
        width,
        height,
    )
}

fn paint_ornament(painter: &mut Painter<'_>, face: Rect, ornament: AvatarOrnament) {
    let area = ornament_area(face, ornament);
    painter.image(area, ornament.picture.id, Color::WHITE, 0.0, UvRect::FULL);
}

/// A ring of the window's colours, a little outside the picture.
fn paint_frame(painter: &mut Painter<'_>, face: Rect) {
    const GAP: f32 = 3.0;
    const WIDTH: f32 = 1.5;

    let ring = face.outset(GAP + WIDTH);
    let radius = ring.w * 0.5;
    let theme = *painter.theme();

    painter.rect(ring, radius, theme.popup);
    painter.outline(ring, radius, WIDTH, theme.border);
}

#[derive(Debug, Clone, Copy)]
struct BadgeLook {
    padding: f32,

    /// The overhang below the picture.
    drop: f32,
    radius: f32,

    /// At least one line of text high.
    min_height: f32,
    edge: fn(&Theme) -> Color,
}

const TAG: BadgeLook = BadgeLook {
    padding: 4.0,
    drop: 5.0,
    radius: 5.0,
    min_height: 0.0,
    edge: |theme| theme.separator,
};

const PILL: BadgeLook = BadgeLook {
    padding: 8.0,
    drop: 9.0,
    radius: f32::INFINITY,
    min_height: 19.0,
    edge: |theme| theme.border,
};

fn paint_badge(painter: &mut Painter<'_>, face: Rect, text: &str, look: BadgeLook) {
    const STYLE: TextStyle = TextStyle::Caption;

    let width = (painter.text_width(STYLE, text) + look.padding * 2.0).ceil();
    let height = painter.line_height(STYLE).ceil().max(look.min_height);
    let radius = look.radius.min(height * 0.5);
    let badge = painter.snapped(Rect::new(
        face.center().x - width * 0.5,
        face.bottom() + look.drop - height,
        width,
        height,
    ));

    let theme = *painter.theme();
    painter.with_roundness(1.0, |painter| {
        painter.rect(badge, radius, theme.popup);
        painter.outline(badge, radius, 1.0, (look.edge)(&theme));
    });

    painter.text_in(badge, Align2::CENTER, STYLE, text, theme.text_dim);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Choice;
    use crate::graphics::TextureId;
    use crate::{Context, RawInput, ThemeKind};

    #[test]
    fn no_light_line_cuts_into_a_picture() {
        let face = Rect::new(0.0, 0.0, 40.0, 40.0);

        for kind in ThemeKind::ALL.iter().copied() {
            let theme = Theme::from(kind);
            let (_, in_ornament) = edge_line(&theme, face, true);
            let (_, alone) = edge_line(&theme, face, false);

            assert_eq!(in_ornament, Color::BLACK);

            if theme.is_light() {
                assert!(alone.luminance() < theme.window.luminance(), "{kind:?}");
            }
        }
    }

    #[test]
    fn an_opened_ornament_spreads_without_taking_more_room() {
        let ornament = AvatarOrnament {
            picture: Texture {
                id: TextureId::from_raw(0),
                width: 200,
                height: 100,
            },
            width: 2.0,
            center: 0.5,
            above: 0.5,
            below: 0.5,
        };

        let avatar = Avatar::new(None, 40.0)
            .ornament(ornament)
            .with_ornament_room();

        let opened = avatar.clone().opened(1.0);
        assert_eq!(opened.size(), avatar.size());

        let right_edge = |avatar: Avatar| {
            let mut ctx = Context::new();
            ctx.run(RawInput::default(), |ui| {
                ui.add(avatar);
            });

            // The ornament is the last thing it draws.
            let vertices = ctx.draw_list().vertices();
            let ornament = &vertices[vertices.len() - 4..];
            ornament
                .iter()
                .fold(0.0, |right: f32, vertex| right.max(vertex.position[0]))
        };

        assert!(right_edge(opened) > right_edge(avatar) + 1.0);
    }

    #[test]
    fn an_ornament_gets_a_backing_on_a_light_theme_only() {
        let picture = Texture {
            id: TextureId::from_raw(0),
            width: 200,
            height: 100,
        };

        let ornament = AvatarOrnament {
            picture,
            width: 2.0,
            center: 0.5,
            above: 0.5,
            below: 0.5,
        };

        // How much more is drawn for the avatar with its ornament than without.
        let added = |theme: ThemeKind| {
            let drawn = |avatar: Avatar| {
                let mut ctx = Context::new();
                ctx.set_theme(theme);
                ctx.run(RawInput::default(), |ui| {
                    ui.add(avatar);
                });

                ctx.draw_list().vertices().len()
            };

            let plain = Avatar::new(None, 40.0);
            drawn(plain.clone().ornament(ornament)) - drawn(plain)
        };

        let picture_alone = added(ThemeKind::Dark);

        assert!(picture_alone > 0);
        assert!(added(ThemeKind::Light) > picture_alone);
    }
}
