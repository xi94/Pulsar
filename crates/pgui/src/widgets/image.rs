//! Pictures.

use crate::geometry::lerp;
use crate::graphics::{Texture, UvRect};
use crate::ui::{Painter, Response, Sense, Ui, Widget};
use crate::{Color, Rect, Vec2};

/// An image from a texture the application loaded.
#[derive(Debug, Clone, Copy)]
#[must_use = "add it with `ui.add(...)`"]
pub struct Image {
    texture: Texture,
    size: Vec2,
    radius: f32,
    tint: Color,
    fit: Fit,
    room: Option<Vec2>,
    is_glowing: bool,
    has_failed: bool,
}

/// The fit of a picture in a box of another shape.
#[derive(Debug, Clone, Copy)]
enum Fit {
    Stretch,
    Cover,
    Contain,
}

impl Image {
    /// The texture at `size`, stretched.
    pub fn new(texture: Texture, size: Vec2) -> Self {
        Self {
            texture,
            size,
            radius: 0.0,
            tint: Color::WHITE,
            fit: Fit::Stretch,
            room: None,
            is_glowing: false,
            has_failed: false,
        }
    }

    /// Rounds the corners.
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    /// Multiplies the image by `tint`. White leaves it unchanged.
    pub fn tint(mut self, tint: Color) -> Self {
        self.tint = tint;
        self
    }

    /// Crops the image to fill its box without distortion.
    pub fn cover(mut self) -> Self {
        self.fit = Fit::Cover;
        self
    }

    /// Shrinks the image to show all of it in its box without distortion.
    pub fn contain(mut self) -> Self {
        self.fit = Fit::Contain;
        self
    }

    /// Takes only `room` in the layout and draws the image centred over it. For pictures with empty
    /// space around them, which would otherwise look too far from their neighbours.
    pub fn room(mut self, room: Vec2) -> Self {
        self.room = Some(room);
        self
    }

    /// Keeps the light parts of art with glowing edges visible on a light theme.
    ///
    /// It puts something dark in the shape of the art behind it.
    ///
    /// ```
    /// use pgui::prelude::*;
    ///
    /// fn medal(ui: &mut Ui<'_>, medal: Texture) {
    ///     ui.add(Image::new(medal, Vec2::new(48.0, 48.0)).contain().glowing());
    /// }
    /// ```
    pub fn glowing(mut self) -> Self {
        self.is_glowing = true;
        self
    }

    /// Puts a cross in the corner, for the picture of something that did not work.
    pub fn failed(mut self, has_failed: bool) -> Self {
        self.has_failed = has_failed;
        self
    }
}

impl Widget for Image {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        let response = ui.allocate(self.room.unwrap_or(self.size), Sense::DISPLAY);
        let area = response.rect.centered(self.size.x, self.size.y);

        let aspect = self.texture.aspect();
        let area_aspect = area.w / area.h.max(1.0);

        let (area, uv) = match self.fit {
            Fit::Stretch => (area, UvRect::FULL),
            Fit::Cover => (area, UvRect::cover(area_aspect, aspect)),
            Fit::Contain if aspect > area_aspect => {
                (area.centered(area.w, area.w / aspect), UvRect::FULL)
            }
            Fit::Contain => (area.centered(area.h * aspect, area.h), UvRect::FULL),
        };

        let mut painter = ui.painter();
        if self.is_glowing {
            let opacity = f32::from(self.tint.a) / 255.0;
            painter.glow_backing(area, self.texture.id, opacity, uv);
        }

        painter.image(area, self.texture.id, self.tint, self.radius, uv);

        if self.has_failed {
            let id = response.id.with("failed");
            let shown = ui.ctx_mut().animate_in(id, true);
            paint_failure(&mut ui.painter(), area, shown);
        }

        response
    }
}

/// Pops a cross up in the lower right corner of a picture.
fn paint_failure(painter: &mut Painter<'_>, picture: Rect, shown: f32) {
    const SIZE: f32 = 20.0;
    const INSET: f32 = 4.0;
    const START_SCALE: f32 = 0.6;

    /// The gap that sets it off from the picture.
    const RING: f32 = 2.0;

    const CROSS_INSET: f32 = 0.3;
    const CROSS_STROKE: f32 = 1.5;

    let radius = SIZE * 0.5 * lerp(START_SCALE, 1.0, shown);
    let center = Vec2::new(picture.right() - INSET, picture.bottom() - INSET);
    let circle = Rect::new(
        center.x - radius,
        center.y - radius,
        radius * 2.0,
        radius * 2.0,
    );

    let theme = *painter.theme();

    painter.faded(shown, |painter| {
        painter.circle(center, radius + RING, theme.window);
        painter.circle(center, radius, theme.error);
        painter.cross(
            circle.inset(circle.w * CROSS_INSET),
            CROSS_STROKE,
            theme.error.contrasting_text(),
        );
    });
}

impl Ui<'_> {
    /// A picture, stretched to `size`.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # struct Form { photo: Texture }
    /// # impl Form { fn show(&mut self, ui: &mut Ui<'_>) {
    /// ui.image(self.photo, Vec2::new(64.0, 64.0));
    /// # }}
    /// ```
    pub fn image(&mut self, texture: Texture, size: Vec2) -> Response {
        self.add(Image::new(texture, size))
    }

    /// An image that may still be loading. Its space stays empty until then, so nothing moves when
    /// it arrives.
    ///
    /// ```
    /// use pgui::prelude::*;
    ///
    /// fn profile(ui: &mut Ui<'_>, photo: Option<Texture>, name: &str) {
    ///     ui.picture(photo, Vec2::new(64.0, 64.0));
    ///     ui.heading(name);
    /// }
    /// ```
    pub fn picture(&mut self, texture: Option<Texture>, size: Vec2) -> Response {
        match texture {
            Some(texture) => self.image(texture, size),
            None => self.allocate(size, Sense::DISPLAY),
        }
    }
}
