//! Large art behind the top of a page.

use std::hash::Hash;

use crate::animation::{MAX_ENTRANCE_STEP, ease_in_out};
use crate::color::to_alpha;
use crate::geometry::lerp;
use crate::graphics::{Gradient, Texture, UvRect};
use crate::input::CursorKind;
use crate::ui::{Id, Painter, Sense, Ui};
use crate::{Color, CornerRadii, Rect, Vec2};

const FADE_SECONDS: f32 = 0.35;

/// Art stands out more on a light window, so less of it shows there, unless all of it should.
const LIGHT_THEME_CURVE: f32 = 1.6;

/// How a fade goes from nothing at the edge to all of the art at its end: steeper up to
/// [`BEND`] than after it.
const BEND: f32 = 0.55;
const BEND_OPACITY: f32 = 0.7;

/// Where a fade is cut into cells, as shares of its length. Every cell blends between the opacities
/// at its corners.
const FADE_STEPS: [f32; 9] = [0.0, 0.1375, 0.275, 0.4125, 0.55, 0.6625, 0.775, 0.8875, 1.0];

/// How strong [`HeroArt`] is, and how it fades into the window.
///
/// A fade is the share of the way across the art that it takes, from 0 for a hard edge to 1 for one
/// that reaches the other side.
///
/// ```
/// use pgui::prelude::*;
///
/// // A picture that is all there is.
/// let wallpaper = ArtLook::solid();
///
/// // The same picture, with a dark strip at the bottom.
/// let look = ArtLook {
///     fade_bottom: 0.3,
///     ..wallpaper
/// };
///
/// assert_eq!(look.strength, 1.0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArtLook {
    /// How much of the art shows where it does not fade, from 0 to 1.
    pub strength: f32,

    pub fade_top: f32,
    pub fade_bottom: f32,
    pub fade_left: f32,
    pub fade_right: f32,

    /// Keeps the window's pattern off the art. It fades in where the last of the art fades out.
    pub hides_pattern: bool,
}

impl Default for ArtLook {
    /// Art at the top of a page: gone at the bottom, and faint on the left where text starts.
    fn default() -> Self {
        Self {
            strength: 0.58,
            fade_top: 0.12,
            fade_bottom: 1.0,
            fade_left: 0.55,
            fade_right: 0.0,
            hides_pattern: false,
        }
    }
}

impl ArtLook {
    /// All of the art, without any fade.
    pub const fn solid() -> Self {
        Self {
            strength: 1.0,
            fade_top: 0.0,
            fade_bottom: 0.0,
            fade_left: 0.0,
            fade_right: 0.0,
            hides_pattern: false,
        }
    }

    /// How opaque the art is where it does not fade.
    fn opacity(self, painter: &Painter<'_>) -> f32 {
        let opacity = if painter.theme().is_light() {
            self.strength.powf(LIGHT_THEME_CURVE)
        } else {
            self.strength
        };

        opacity.clamp(f32::EPSILON, 1.0)
    }

    /// The opacity `x` and `y` of the way across the art.
    fn mask_at(self, x: f32, y: f32) -> f32 {
        faded(x, self.fade_left)
            * faded(1.0 - x, self.fade_right)
            * faded(y, self.fade_top)
            * faded(1.0 - y, self.fade_bottom)
    }

    /// How much of the window's pattern is hidden `x` and `y` of the way across the art.
    ///
    /// Even faint art hides all of it, or the pattern would run across everything that fades.
    fn pattern_cover_at(self, x: f32, y: f32) -> f32 {
        /// The opacity of the art from which none of the pattern is left.
        const CLEAR_FROM: f32 = 0.175;

        (self.mask_at(x, y) / CLEAR_FROM).min(1.0)
    }
}

/// The opacity `distance` away from an edge with a fade as long as `length`.
fn faded(distance: f32, length: f32) -> f32 {
    if distance >= length {
        return 1.0;
    }

    let share = distance / length;
    if share <= BEND {
        lerp(0.0, BEND_OPACITY, share / BEND)
    } else {
        lerp(BEND_OPACITY, 1.0, (share - BEND) / (1.0 - BEND))
    }
}

/// Where to cut art into cells along one direction, for the fades at both of its ends.
fn cuts(near: f32, far: f32) -> Vec<f32> {
    let from_near = FADE_STEPS.iter().map(|step| step * near);
    let from_far = FADE_STEPS.iter().map(|step| 1.0 - step * far);

    let mut cuts: Vec<f32> = from_near.chain(from_far).collect();
    cuts.sort_by(f32::total_cmp);
    cuts.dedup();
    cuts
}

/// Wide art that fades out toward the bottom and the left, so a page can start on top of it.
///
/// Show it before the page. When `key` changes, the new art fades in over the old one as soon as
/// its picture has loaded.
///
/// ```
/// use pgui::prelude::*;
///
/// fn album_page(ui: &mut Ui<'_>, album: &str, cover: Option<Texture>) {
///     let area = ui.max_rect().with_size(ui.max_rect().w, 300.0);
///
///     HeroArt::new(album, cover).focus(Vec2::new(0.5, 0.3)).show(ui, area);
///     ui.heading(album);
/// }
/// ```
#[derive(Debug, Clone, Copy)]
#[must_use = "show it with `.show(ui, ...)`"]
pub struct HeroArt {
    key: Id,
    picture: Option<Texture>,
    focus: Vec2,
    look: ArtLook,
    frame: Option<(Rect, f32)>,
    window_scale: f32,
}

/// A picture, where it is, and the part of it that is shown.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Shown {
    key: Id,
    picture: Texture,
    area: Rect,
    focus: Vec2,
    look: ArtLook,
}

/// The art on screen, with the one before it while they change over.
#[derive(Debug, Clone, Copy, Default)]
struct ArtState {
    current: Option<Shown>,
    leaving: Option<(Shown, f32)>,
    progress: f32,
}

impl HeroArt {
    pub fn new(key: impl Hash, picture: Option<Texture>) -> Self {
        Self {
            key: Id::new(key),
            picture,
            focus: Vec2::new(0.5, 0.5),
            look: ArtLook::default(),
            frame: None,
            window_scale: 1.0,
        }
    }

    /// Picks the part that shows when the picture has another shape than the area, from 0 for its
    /// left and top to 1 for its right and bottom.
    pub fn focus(mut self, focus: Vec2) -> Self {
        self.focus = focus;
        self
    }

    /// Sets how strong the art is and where it fades out.
    pub fn look(mut self, look: ArtLook) -> Self {
        self.look = look;
        self
    }

    /// Rounds the corners that lie in those of `frame`, which are round themselves.
    ///
    /// ```
    /// use pgui::prelude::*;
    ///
    /// fn art_in_a_preview(ui: &mut Ui<'_>, picture: Option<Texture>) {
    ///     Preview::new(Vec2::new(320.0, 200.0)).show(ui, |ui| {
    ///         let frame = ui.max_rect();
    ///         let upper_half = Rect::new(frame.x, frame.y, frame.w, frame.h * 0.5);
    ///         let radius = ui.style().radii.panel;
    ///
    ///         HeroArt::new("art", picture)
    ///             .framed(frame, radius)
    ///             .show(ui, upper_half);
    ///     });
    /// }
    /// ```
    pub fn framed(mut self, frame: Rect, radius: f32) -> Self {
        self.frame = Some((frame, radius));
        self
    }

    /// Fits the art to a [preview](crate::containers::Preview::on_window) that shows the window at another scale.
    pub fn window_scale(mut self, scale: f32) -> Self {
        self.window_scale = scale;
        self
    }

    /// Shows the art in `area`, behind everything that is added later.
    pub fn show(self, ui: &mut Ui<'_>, area: Rect) {
        let id = ui.make_id("hero_art");
        let mut state = ui.ctx().memory().get::<ArtState>(id).unwrap_or_default();

        if let Some(picture) = self.picture {
            state.follow(Shown {
                key: self.key,
                picture,
                area,
                focus: self.focus,
                look: self.look,
            });
        }

        let step = ui.input().delta_seconds.min(MAX_ENTRANCE_STEP);
        if state.current.is_some() {
            let animator = ui.ctx().animator();
            state.progress = animator.step_toward(state.progress, 1.0, FADE_SECONDS, step);
        }

        if state.progress >= 1.0 {
            state.leaving = None;
        }

        ui.ctx_mut().memory_mut().insert(id, state);

        let mut painter = ui.painter();
        let opacity = self.look.opacity(&painter);
        let radii = self.frame.map_or(CornerRadii::SQUARE, |(frame, radius)| {
            corners_in(area, frame, painter.radii(radius))
        });

        let arriving = ease_in_out(state.progress);

        // The pattern has to be gone below both pictures before the first of them is drawn.
        if let Some((leaving, amount)) = state.leaving {
            let cover = amount * (1.0 - arriving);
            hide_pattern(&mut painter, radii, leaving, cover, self.window_scale);
        }

        if let Some(current) = state.current {
            hide_pattern(&mut painter, radii, current, arriving, self.window_scale);
        }

        if let Some((leaving, amount)) = state.leaving {
            let under = amount * amount_under(arriving, opacity);
            let opacity = leaving.look.opacity(&painter);
            paint_art(&mut painter, radii, leaving, opacity * under);
        }

        if let Some(current) = state.current {
            paint_art(&mut painter, radii, current, opacity * arriving);
        }
    }

    /// Lets people drag `handle`, or turn the wheel over it, to choose which part of the picture
    /// shows in `area`. Returns whether it was moved.
    pub fn reposition(
        ui: &mut Ui<'_>,
        picture: Texture,
        area: Rect,
        handle: Rect,
        focus: &mut Vec2,
    ) -> bool {
        const WHEEL_STEP: f32 = 40.0;

        let id = ui.make_id("reposition_art");
        let touch = ui.interact(handle, id, Sense::DRAG.with_cursor(CursorKind::Move));
        let lines = ui.input_mut().take_wheel_in(handle).unwrap_or(0.0);
        let per_pixel = focus_per_pixel(picture, area);

        if touch.pressed {
            ui.ctx_mut().memory_mut().insert(id, *focus);
        }

        // A drag counts from where it started, so the picture stays under the pointer even after it
        // was pulled past its end.
        let dragged = touch.held_at.zip(ui.input().pointer.press_origin);
        let (from, pulled) = if let Some((position, origin)) = dragged {
            let grabbed = ui.ctx().memory().get::<Vec2>(id).unwrap_or(*focus);
            (grabbed, position - origin)
        } else {
            // Only one direction has more to show, so the wheel can turn both.
            let turned = lines * WHEEL_STEP;
            (*focus, Vec2::new(turned, turned))
        };

        let moved = Vec2::new(
            (from.x - pulled.x * per_pixel.x).clamp(0.0, 1.0),
            (from.y - pulled.y * per_pixel.y).clamp(0.0, 1.0),
        );

        let has_moved = moved != *focus;
        *focus = moved;

        has_moved
    }

    /// Outlines the `handle` for [repositioning](Self::reposition), where nothing else shows that
    /// the picture can be moved.
    pub fn outline_handle(ui: &mut Ui<'_>, handle: Rect) {
        const THICKNESS: f32 = 2.0;

        let accent = ui.style().accent;
        ui.painter().outline(handle, 0.0, THICKNESS, accent);
    }
}

impl ArtState {
    fn follow(&mut self, wanted: Shown) {
        let is_other = self.current.is_some_and(|shown| shown.key != wanted.key);

        if is_other {
            let amount = ease_in_out(self.progress);
            self.leaving = self.current.map(|shown| (shown, amount));
            self.progress = 0.0;
        }

        self.current = Some(wanted);
    }
}

/// How much of the leaving art to draw under the `arriving` share of the new one, so the window does
/// not shine through between them.
fn amount_under(arriving: f32, opacity: f32) -> f32 {
    (1.0 - arriving) / (1.0 - opacity * arriving).max(f32::EPSILON)
}

/// How far the focus moves for each pixel the picture is pulled.
fn focus_per_pixel(picture: Texture, area: Rect) -> Vec2 {
    let crop = UvRect::cover(area.w / area.h.max(1.0), picture.aspect());
    let along = |shown: f32, length: f32| {
        if shown >= 1.0 {
            0.0
        } else {
            shown / (length.max(1.0) * (1.0 - shown))
        }
    };

    Vec2::new(
        along(crop.u1 - crop.u0, area.w),
        along(crop.v1 - crop.v0, area.h),
    )
}

/// A piece of the art between two cuts in each direction, small enough for its fades to look smooth.
#[derive(Debug, Clone, Copy)]
struct Cell {
    rect: Rect,
    radii: CornerRadii,

    /// Where it is within the art, from 0 to 1 in both directions.
    left: f32,
    right: f32,
    top: f32,
    bottom: f32,
}

impl Cell {
    /// Blends between the colours that `color` has at the corners, with the `opacity` there.
    fn shade(&self, color: Color, opacity: impl Fn(f32, f32) -> f32) -> Gradient {
        let shade = |x, y| color.with_alpha(to_alpha(opacity(x, y)));

        Gradient {
            top_left: shade(self.left, self.top),
            top_right: shade(self.right, self.top),
            bottom_left: shade(self.left, self.bottom),
            bottom_right: shade(self.right, self.bottom),
        }
    }
}

/// The corners of `area` that are also corners of `frame` get its `radii`, and the others are square.
fn corners_in(area: Rect, frame: Rect, radii: CornerRadii) -> CornerRadii {
    const TOLERANCE: f32 = 0.5;

    let meets = |own: f32, edge: f32| (own - edge).abs() <= TOLERANCE;
    let (left, right) = (meets(area.x, frame.x), meets(area.right(), frame.right()));
    let (top, bottom) = (meets(area.y, frame.y), meets(area.bottom(), frame.bottom()));

    let at = |x: bool, y: bool, radius: f32| if x && y { radius } else { 0.0 };
    CornerRadii::new(
        at(left, top, radii.top_left),
        at(right, top, radii.top_right),
        at(right, bottom, radii.bottom_right),
        at(left, bottom, radii.bottom_left),
    )
}

fn cells(shown: Shown, corners: CornerRadii) -> Vec<Cell> {
    let (look, area) = (shown.look, shown.area);
    let columns = cuts(look.fade_left, look.fade_right);
    let rows = cuts(look.fade_top, look.fade_bottom);

    let mut cells = Vec::with_capacity(columns.len() * rows.len());
    for row in rows.windows(2) {
        for column in columns.windows(2) {
            let (left, right) = (column[0], column[1]);
            let (top, bottom) = (row[0], row[1]);

            // Only the cells in the corners of the art have a round one.
            let at = |x: bool, y: bool, radius: f32| if x && y { radius } else { 0.0 };
            let (is_first, is_last) = (left <= 0.0, right >= 1.0);
            let (is_top, is_bottom) = (top <= 0.0, bottom >= 1.0);

            cells.push(Cell {
                rect: Rect::new(
                    area.x + area.w * left,
                    area.y + area.h * top,
                    area.w * (right - left),
                    area.h * (bottom - top),
                ),
                radii: CornerRadii {
                    top_left: at(is_first, is_top, corners.top_left),
                    top_right: at(is_last, is_top, corners.top_right),
                    bottom_left: at(is_first, is_bottom, corners.bottom_left),
                    bottom_right: at(is_last, is_bottom, corners.bottom_right),
                },
                left,
                right,
                top,
                bottom,
            });
        }
    }

    cells
}

/// Takes the window's pattern away below the art, up to where the art is almost gone.
fn hide_pattern(
    painter: &mut Painter<'_>,
    corners: CornerRadii,
    shown: Shown,
    amount: f32,
    window_scale: f32,
) {
    if !shown.look.hides_pattern || amount <= 0.0 {
        return;
    }

    let window = painter.theme().window;
    let start = Vec2::new(shown.area.x, shown.area.y);

    painter.clipped(shown.area, |painter| {
        for cell in cells(shown, corners) {
            let cover = cell.shade(window, |x, y| amount * shown.look.pattern_cover_at(x, y));
            painter.cover_pattern(cell.rect, cell.radii, cover, start, window_scale);
        }
    });
}

fn paint_art(painter: &mut Painter<'_>, corners: CornerRadii, shown: Shown, opacity: f32) {
    if opacity <= 0.0 {
        return;
    }

    let (picture, area) = (shown.picture, shown.area);
    let crop = UvRect::cover_focused(area.w / area.h.max(1.0), picture.aspect(), shown.focus);

    painter.clipped(area, |painter| {
        for cell in cells(shown, corners) {
            let shade = cell.shade(Color::WHITE, |x, y| opacity * shown.look.mask_at(x, y));
            let uv = UvRect {
                u0: lerp(crop.u0, crop.u1, cell.left),
                v0: lerp(crop.v0, crop.v1, cell.top),
                u1: lerp(crop.u0, crop.u1, cell.right),
                v1: lerp(crop.v0, crop.v1, cell.bottom),
            };

            painter.shaded_image(cell.rect, picture.id, cell.radii, uv, shade);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prelude::*;
    use crate::{InputEvent, RawInput, TextureId};

    #[test]
    fn the_art_fades_toward_the_bottom_and_the_left() {
        let look = ArtLook::default();

        assert_eq!(look.mask_at(1.0, 1.0), 0.0);
        assert_eq!(look.mask_at(0.0, 0.5), 0.0);
        assert!(look.mask_at(1.0, 0.2) > look.mask_at(1.0, 0.6));
        assert!(look.mask_at(1.0, 0.2) > look.mask_at(0.2, 0.2));
    }

    #[test]
    fn solid_art_is_one_piece_without_a_fade() {
        let look = ArtLook::solid();

        for (x, y) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0), (0.5, 0.5)] {
            assert_eq!(look.mask_at(x, y), 1.0);
        }

        assert_eq!(cuts(look.fade_left, look.fade_right), [0.0, 1.0]);
    }

    #[test]
    fn only_corners_in_the_corners_of_the_frame_are_round() {
        let frame = Rect::new(10.0, 10.0, 200.0, 100.0);
        let upper_half = Rect::new(10.0, 10.0, 200.0, 50.0);
        let radii = CornerRadii::all(8.0);

        assert_eq!(corners_in(frame, frame, radii), radii);
        assert_eq!(
            corners_in(upper_half, frame, radii),
            CornerRadii::new(8.0, 8.0, 0.0, 0.0)
        );
    }

    #[test]
    fn every_edge_fades_on_its_own() {
        let look = ArtLook {
            fade_right: 0.4,
            ..ArtLook::solid()
        };

        assert_eq!(look.mask_at(1.0, 0.5), 0.0);
        assert!((look.mask_at(1.0 - 0.4 * BEND, 0.5) - BEND_OPACITY).abs() < 1e-5);
        assert_eq!(look.mask_at(0.5, 0.0), 1.0);
        assert_eq!(look.mask_at(0.0, 1.0), 1.0);
    }

    #[test]
    fn the_pattern_only_shows_where_the_art_is_almost_gone() {
        const RIGHT: f32 = 1.0;
        const FAINT: f32 = 0.8;
        const NEARLY_GONE: f32 = 0.95;

        let look = ArtLook::default();

        assert!(look.mask_at(RIGHT, FAINT) < 0.5);
        assert_eq!(look.pattern_cover_at(RIGHT, FAINT), 1.0);
        assert_eq!(look.pattern_cover_at(RIGHT, 1.0), 0.0);

        let on_the_way = look.pattern_cover_at(RIGHT, NEARLY_GONE);
        assert!(on_the_way > 0.0 && on_the_way < 1.0);
    }

    /// How much two pictures on top of each other cover, as a share of one at full opacity.
    fn combined(under: f32, over: f32, opacity: f32) -> f32 {
        (1.0 - (1.0 - opacity * under) * (1.0 - opacity * over)) / opacity
    }

    #[test]
    fn two_pictures_cover_as_much_as_one_while_they_change_over() {
        let opacity = ArtLook::default().strength;

        for step in 0..=10 {
            let arriving = step as f32 / 10.0;
            let under = amount_under(arriving, opacity);

            assert!((combined(under, arriving, opacity) - 1.0).abs() < 1e-5);
        }
    }

    #[test]
    fn a_picture_that_fits_cannot_be_moved() {
        let picture = |width, height| Texture {
            id: TextureId::from_raw(0),
            width,
            height,
        };

        let area = Rect::new(0.0, 0.0, 400.0, 200.0);

        let is_fitting = focus_per_pixel(picture(400, 200), area);
        let is_tall = focus_per_pixel(picture(400, 400), area);
        let is_wide = focus_per_pixel(picture(800, 200), area);

        assert_eq!(is_fitting, Vec2::ZERO);
        assert_eq!(is_tall, Vec2::new(0.0, 1.0 / 200.0));
        assert_eq!(is_wide, Vec2::new(1.0 / 400.0, 0.0));
    }

    #[test]
    fn dragging_down_shows_more_of_the_top() {
        let picture = Texture {
            id: TextureId::from_raw(0),
            width: 400,
            height: 400,
        };

        let mut ctx = Context::new();
        let mut focus = Vec2::new(0.5, 0.5);
        let mut frame = |event| {
            let input = RawInput {
                events: vec![event],
                screen_size: Vec2::new(600.0, 400.0),
                ..RawInput::default()
            };

            let mut has_moved = false;
            ctx.run(input, |ui| {
                Modal::new("editor").show(ui, true, |ui| {
                    let area = ui.allocate_space(Vec2::new(ui.available_width(), 100.0));
                    has_moved = HeroArt::reposition(ui, picture, area, area, &mut focus);
                });
            });

            (has_moved, focus)
        };

        // The dialog has to know its height before it can stand in the middle.
        let start = Vec2::new(300.0, 200.0);
        frame(InputEvent::PointerMove { position: start });
        frame(InputEvent::PointerMove { position: start });

        frame(InputEvent::PointerDown {
            position: start,
            modifiers: Modifiers::default(),
        });

        let end = start + Vec2::new(0.0, 20.0);
        let (has_moved, moved) = frame(InputEvent::PointerMove { position: end });
        assert!(has_moved);
        assert!(moved.y < 0.5);
        assert_eq!(moved.x, 0.5);

        frame(InputEvent::PointerUp { position: end });

        let (has_moved, left_at) = frame(InputEvent::PointerMove { position: start });
        assert!(!has_moved);
        assert_eq!(left_at, moved);
    }
}
