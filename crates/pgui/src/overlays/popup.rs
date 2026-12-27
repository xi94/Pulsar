//! Popups: floating panels that belong to a widget or a point and draw above the rest of the UI.
//!
//! One popup is open at a time, and opening another closes the first. A popup closes when the user
//! presses outside it or hits Escape. The widgets inside close it when they are chosen.

use crate::containers::ScrollArea;
use crate::input::Key;
use crate::ui::{Context, Id, Layer, Layout, Response, Sense, Ui, visuals};
use crate::{Rect, Vec2};

const ANCHOR_GAP: f32 = 6.0;
const WINDOW_MARGIN: f32 = 10.0;
const POINT_MARGIN: f32 = 8.0;
const SLIDE: f32 = 6.0;

/// The opacity a closing popup counts as gone at.
const HIDDEN: f32 = 0.01;

const MENU_MIN_WIDTH: f32 = 180.0;
const MENU_PADDING: f32 = 4.0;

/// The popup that is open, if any. Stored once for the whole window.
#[derive(Debug, Clone, Copy)]
struct OpenPopup {
    id: Id,

    /// The area of the popup in the last frame, to tell presses inside it from presses outside.
    area: Option<Rect>,

    /// Whether a text field in the popup has the focus.
    holds_focus: bool,

    /// The number of frames since the popup was last drawn.
    unseen_frames: u8,
}

/// The state of an open popup.
#[derive(Debug, Clone, Copy, Default)]
struct PopupPlace {
    /// The position at which it was opened, for popups that open at the pointer.
    position: Option<Vec2>,

    /// The size of its contents in the last frame.
    size: Option<Vec2>,
}

fn open_popup_id() -> Id {
    Id::ROOT.with("pgui.open_popup")
}

fn place_id(popup: Id) -> Id {
    popup.with("place")
}

impl Context {
    /// Whether the popup with this id is open.
    pub fn is_popup_open(&self, id: Id) -> bool {
        self.current_popup().is_some_and(|open| open.id == id)
    }

    /// Whether any popup is open.
    pub fn any_popup_open(&self) -> bool {
        self.current_popup().is_some()
    }

    /// Opens the popup `id` and closes any other.
    pub fn open_popup(&mut self, id: Id) {
        self.open_popup_in_place(id, PopupPlace::default());
    }

    /// Opens the popup `id` at `position`, for menus that open at the pointer.
    pub fn open_popup_at(&mut self, id: Id, position: Vec2) {
        let place = PopupPlace {
            position: Some(position),
            size: None,
        };

        self.open_popup_in_place(id, place);
    }

    /// Opens the popup `id`, or closes it if it is open already.
    pub fn toggle_popup(&mut self, id: Id) {
        if self.is_popup_open(id) {
            self.close_popup();
        } else {
            self.open_popup(id);
        }
    }

    /// Closes the popup that is open, if any.
    pub fn close_popup(&mut self) {
        self.memory_mut().remove::<OpenPopup>(open_popup_id());
        self.request_repaint();
    }

    fn current_popup(&self) -> Option<OpenPopup> {
        self.memory().get(open_popup_id())
    }

    fn open_popup_in_place(&mut self, id: Id, place: PopupPlace) {
        let open = OpenPopup {
            id,
            area: None,
            holds_focus: false,
            unseen_frames: 0,
        };

        self.memory_mut().insert(open_popup_id(), open);
        self.memory_mut().insert(place_id(id), place);
        self.request_repaint();
    }
}

/// Closes the open popup on Escape, on a press outside it, and when its owner stopped showing it.
///
/// This runs before any widget sees the frame's input, so Escape closes a menu without also closing
/// the dialog behind it. A text field in the popup takes Escape first, to leave the field.
pub(super) fn dismiss_popup(ctx: &mut Context) {
    /// A popup may be opened after its place in the frame has passed, so it gets one frame's grace.
    const GRACE_FRAMES: u8 = 1;

    let Some(mut open) = ctx.current_popup() else {
        return;
    };

    let pointer = ctx.input().pointer;
    let press = pointer.press.map(|press| press.position);
    let is_outside = |point: Vec2| open.area.is_some_and(|area| !area.contains(point));

    let pressed_outside = press.is_some_and(is_outside);
    let clicked_outside = pointer.secondary_click.is_some_and(is_outside);
    let is_abandoned = open.unseen_frames > GRACE_FRAMES;

    if open.holds_focus && ctx.input_mut().consume_key(Key::Escape) {
        ctx.clear_focus();
        open.holds_focus = false;
    }

    if pressed_outside
        || clicked_outside
        || is_abandoned
        || ctx.input_mut().consume_key(Key::Escape)
    {
        ctx.close_popup();
        return;
    }

    open.unseen_frames += 1;
    ctx.memory_mut().insert(open_popup_id(), open);
}

/// The placement of a [`Popup`].
#[derive(Debug, Clone, Copy, PartialEq)]
enum Anchor {
    Below(Rect),
    Beside(Rect),
    At(Vec2),
}

impl Anchor {
    /// The top left corner of a popup of `size`, kept inside `window`.
    fn place(self, size: Vec2, gap: f32, window: Rect) -> Vec2 {
        let (position, margin) = match self {
            Self::Below(widget) => {
                let room = window.inset(WINDOW_MARGIN);
                let below = widget.bottom() + gap;
                let above = widget.y - gap - size.y;

                let room_below = room.bottom() - below;
                let room_above = widget.y - gap - room.y;
                let drops = room_below >= size.y || room_below >= room_above;

                let y = if drops { below } else { above };
                (Vec2::new(widget.right() - size.x, y), WINDOW_MARGIN)
            }
            Self::Beside(widget) => (Vec2::new(widget.right() + gap, widget.y), WINDOW_MARGIN),
            Self::At(point) => (point, POINT_MARGIN),
        };

        let room = window.inset(margin);
        let last_x = (room.right() - size.x).max(room.x);
        let last_y = (room.bottom() - size.y).max(room.y);

        Vec2::new(
            position.x.clamp(room.x, last_x),
            position.y.clamp(room.y, last_y),
        )
    }

    /// The initial offset of a popup at `position` from its resting place. It always comes out from
    /// its anchor.
    fn slide(self, position: Vec2) -> f32 {
        match self {
            Self::Below(widget) if position.y < widget.y => SLIDE,
            Self::Below(_) | Self::Beside(_) => -SLIDE,
            Self::At(_) => 0.0,
        }
    }
}

/// A floating panel for a menu, a list or a small editor.
///
/// Show it in every frame, right after the widget it belongs to. Nothing is drawn while it is
/// closed. Open it with [`Context::open_popup`] or [`Context::toggle_popup`] under the same id.
///
/// ```
/// use pgui::prelude::*;
///
/// fn sort_button(ui: &mut Ui<'_>) {
///     let button = ui.button("Sort");
///     let id = button.id.with("menu");
///
///     if button.clicked() {
///         ui.ctx_mut().open_popup(id);
///     }
///
///     Popup::below(id, button.rect).show(ui, |ui| {
///         if ui.menu_item("By name").clicked() {
///             // Sort the list.
///         }
///     });
/// }
/// ```
#[derive(Debug, Clone, Copy)]
#[must_use = "show it with `.show(ui, ...)`"]
pub struct Popup {
    id: Id,
    anchor: Anchor,
    min_width: f32,
    padding: f32,
    gap: f32,
    radius: Option<f32>,
    starts_with_widget: bool,
}

impl Popup {
    /// A popup below `widget`, with their right edges in line. It opens above when there is more
    /// room there.
    pub fn below(id: Id, widget: Rect) -> Self {
        Self::new(id, Anchor::Below(widget))
    }

    /// A popup to the right of `widget`, with their top edges in line.
    pub fn beside(id: Id, widget: Rect) -> Self {
        Self::new(id, Anchor::Beside(widget))
    }

    /// A popup with its top left corner at `point`. It appears at once, without a fade.
    pub fn at(id: Id, point: Vec2) -> Self {
        Self::new(id, Anchor::At(point))
    }

    fn new(id: Id, anchor: Anchor) -> Self {
        Self {
            id,
            anchor,
            min_width: MENU_MIN_WIDTH,
            padding: MENU_PADDING,
            gap: ANCHOR_GAP,
            radius: None,
            starts_with_widget: false,
        }
    }

    /// Makes the panel at least `width` wide. It grows to fit wider contents.
    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width;
        self
    }

    /// Sets the distance between the panel and the widget it belongs to.
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /// Puts the left edges of the panel and its widget in line, instead of the right ones.
    pub fn from_left(mut self) -> Self {
        self.starts_with_widget = true;
        self
    }

    /// Sets the radius of the panel's corners.
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = Some(radius);
        self
    }

    /// Sets the space between the panel's edge and its contents.
    pub fn padding(mut self, padding: f32) -> Self {
        self.padding = padding;
        self
    }

    /// Shows the popup while it is open or fading out, and returns what `add` returned.
    ///
    /// The contents are laid out top to bottom and stretch across the panel.
    pub fn show<R>(self, ui: &mut Ui<'_>, add: impl FnOnce(&mut Ui<'_>) -> R) -> Option<R> {
        let is_open = ui.ctx().is_popup_open(self.id);
        let shown = self.advance_fade(ui, is_open)?;

        let place = ui
            .ctx()
            .memory()
            .get::<PopupPlace>(place_id(self.id))
            .unwrap_or_default();

        let anchor = match place.position {
            Some(point) => Anchor::At(point),
            None => self.anchor,
        };

        let window = ui.ctx().screen_rect();
        let size = place.size.unwrap_or(Vec2::new(self.min_width, 0.0));
        let mut resting = anchor.place(size, self.gap, window);
        if let Anchor::Below(widget) = anchor
            && self.starts_with_widget
        {
            let last = window.right() - WINDOW_MARGIN - size.x;
            resting.x = widget.x.min(last).max(window.x + WINDOW_MARGIN);
        }

        let slide = anchor.slide(resting) * (1.0 - shown);
        let region = Rect::new(
            ui.ctx().snap(resting.x),
            ui.ctx().snap(resting.y + slide),
            size.x.max(self.min_width),
            window.h,
        );

        // Until the contents have been measured once, the popup has no proper place yet.
        let opacity = if place.size.is_some() { shown } else { 0.0 };

        let (inner, panel) = ui.on_layer(Layer::Popup, self.id, window, |ui| {
            ui.multiply_opacity(opacity);
            ui.set_inert(!is_open);

            // A popup that belongs to a widget covers the window, so the press that closes it does
            // not also land on whatever is underneath.
            if is_open && !matches!(anchor, Anchor::At(_)) {
                let _ = ui.interact(window, self.id.with("cover"), Sense::HOVER);
            }

            self.show_panel(ui, region, add)
        });

        self.remember(ui.ctx_mut(), place, panel);
        Some(inner)
    }

    /// Whether the popup is open or still fading out.
    pub(crate) fn is_visible(&self, ui: &Ui<'_>) -> bool {
        let shown = ui.ctx().animated_value(self.id.with("fade"));
        ui.ctx().is_popup_open(self.id) || shown.is_some_and(|shown| shown > HIDDEN)
    }

    /// Eases the popup in or out. Returns nothing once it is gone.
    fn advance_fade(&self, ui: &mut Ui<'_>, is_open: bool) -> Option<f32> {
        if matches!(self.anchor, Anchor::At(_)) {
            return is_open.then_some(1.0);
        }

        let id = self.id.with("fade");
        let was_shown = ui.ctx().animated_value(id).unwrap_or(0.0);
        if !is_open && was_shown <= HIDDEN {
            return None;
        }

        Some(ui.ctx_mut().animate_in(id, is_open))
    }

    /// Lays out the contents and draws the panel behind them. Returns the panel's area.
    fn show_panel<R>(
        &self,
        ui: &mut Ui<'_>,
        region: Rect,
        add: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> (R, Rect) {
        let blocker = ui.reserve_interaction();
        let background = ui.reserve_background();

        let layout = Layout::top_down()
            .with_cross_justify(true)
            .with_spacing(0.0);

        // Items start on whole pixels, so the contents have to as well. Otherwise the rounding would
        // count as extra width, and the popup would grow a little in every frame.
        let mut contents = region.inset(self.padding);
        contents.x = ui.ctx().snap(contents.x);

        let around = self.padding * 2.0;
        let room = ui.ctx().screen_rect().h - WINDOW_MARGIN * 2.0 - around;

        let mut column = ui.child(contents, layout);
        let shown = ScrollArea::vertical()
            .id_salt(self.id)
            .layout(layout)
            .max_height(room)
            .fit_contents()
            .bleed(self.padding)
            .unclipped_when_fitting()
            .show(&mut column, |ui| (add(ui), ui.min_rect()));

        drop(column);

        let (inner, used) = shown.inner;
        let width = region.w.max(used.right() - contents.x + around);
        let panel = region.with_size(width, shown.viewport.h + around);

        let radius = self.radius.unwrap_or(ui.style().radii.popup);
        ui.fill_background(background, |painter| {
            visuals::popup_surface(painter, panel, radius, 1.0);
        });

        let _ = ui.fill_interaction(
            blocker,
            panel,
            self.id.with("panel"),
            Sense::CLICK.keeping_focus(),
        );

        (inner, panel)
    }

    /// Stores where the popup is, for next frame's layout and for telling presses outside it.
    fn remember(&self, ctx: &mut Context, place: PopupPlace, panel: Rect) {
        // The contents may have closed the popup or opened another one.
        if !ctx.is_popup_open(self.id) {
            return;
        }

        if place.size != Some(panel.size()) {
            ctx.request_repaint();
        }

        let place = PopupPlace {
            size: Some(panel.size()),
            ..place
        };

        let open = OpenPopup {
            id: self.id,
            area: Some(panel),
            holds_focus: ctx.interaction.is_focused_in(Layer::Popup),
            unseen_frames: 0,
        };

        ctx.memory_mut().insert(place_id(self.id), place);
        ctx.memory_mut().insert(open_popup_id(), open);
    }
}

impl Ui<'_> {
    /// Opens a menu at the pointer when `response` is right-clicked, and shows it while it is open.
    ///
    /// ```
    /// use pgui::prelude::*;
    ///
    /// fn file_row(ui: &mut Ui<'_>, name: &str) {
    ///     let row = ui.button(name);
    ///
    ///     ui.context_menu(&row, |ui| {
    ///         if ui.menu_item("Rename").clicked() {
    ///             // Start renaming.
    ///         }
    ///         if ui.add(MenuItem::new("Delete").destructive()).clicked() {
    ///             // The user has confirmed, so delete the file.
    ///         }
    ///     });
    /// }
    /// ```
    pub fn context_menu<R>(
        &mut self,
        response: &Response,
        add: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> Option<R> {
        let id = response.id.with("context_menu");

        if response.secondary_clicked
            && let Some(position) = self.input().pointer.secondary_click
        {
            self.ctx_mut().open_popup_at(id, position);
        }

        Popup::at(id, response.rect.center()).show(self, add)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RawInput;

    const WINDOW: Rect = Rect::new(0.0, 0.0, 400.0, 300.0);

    #[test]
    fn a_popup_drops_below_its_widget() {
        let widget = Rect::new(200.0, 20.0, 100.0, 30.0);
        let place = Anchor::Below(widget).place(Vec2::new(180.0, 100.0), ANCHOR_GAP, WINDOW);

        assert_eq!(place, Vec2::new(120.0, 56.0));
    }

    #[test]
    fn a_popup_opens_above_when_there_is_more_room() {
        let widget = Rect::new(200.0, 250.0, 100.0, 30.0);
        let anchor = Anchor::Below(widget);
        let place = anchor.place(Vec2::new(180.0, 100.0), ANCHOR_GAP, WINDOW);

        assert_eq!(place.y, 144.0);
        assert_eq!(anchor.slide(place), SLIDE);
    }

    #[test]
    fn a_menu_at_the_edge_stays_in_the_window() {
        let place =
            Anchor::At(Vec2::new(395.0, 295.0)).place(Vec2::new(180.0, 100.0), ANCHOR_GAP, WINDOW);

        assert_eq!(place, Vec2::new(212.0, 192.0));
    }

    #[test]
    fn a_popup_keeps_its_width_at_every_display_scale() {
        const SCALES: [f32; 8] = [1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.25, 3.0];
        const LEFT_EDGES: [f32; 4] = [50.0, 50.3, 51.7, 63.9];
        const FRAMES: usize = 100;
        const WIDTH: f32 = 256.0;
        const TOLERANCE: f32 = 0.01;

        for scale in SCALES {
            for left in LEFT_EDGES {
                let mut ctx = Context::new();
                let id = Id::new("popup");
                ctx.open_popup(id);

                for _ in 0..FRAMES {
                    let input = RawInput {
                        screen_size: Vec2::new(1000.0, 800.0),
                        pixel_scale: scale,
                        ..RawInput::default()
                    };

                    ctx.run(input, |ui| {
                        let widget = Rect::new(left, 10.0, 40.0, 40.0);
                        Popup::beside(id, widget).min_width(WIDTH).show(ui, |ui| {
                            ui.menu_item("Copy");
                            ui.menu_separator();
                            ui.menu_item("Paste");
                        });
                    });
                }

                let area = ctx.current_popup().and_then(|open| open.area);
                let width = area.map_or(0.0, |area| area.w);
                assert!(
                    (width - WIDTH).abs() < TOLERANCE,
                    "{width} wide at {left} with a scale of {scale}"
                );
            }
        }
    }

    #[test]
    fn what_is_in_a_popup_keeps_the_corners_of_the_user() {
        const RADIUS: f32 = 8.0;

        let mut ctx = Context::new();
        let id = Id::new("popup");
        ctx.open_popup(id);

        let mut radii = None;
        ctx.run(RawInput::default(), |ui| {
            radii = Popup::at(id, Vec2::ZERO).show(ui, |ui| ui.painter().radii(RADIUS));
        });

        assert_eq!(radii, Some(crate::CornerRadii::all(RADIUS)));
    }
}
