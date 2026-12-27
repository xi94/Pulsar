//! Dialogs: a sheet in the middle of the window that blocks everything behind it.

use crate::containers::{Frame, ScrollArea};
use crate::geometry::{fair_shares, lerp};
use crate::input::{CursorKind, Key};
use crate::style::GlassSurface;
use crate::ui::{Id, Layer, Layout, Sense, Ui, visuals};
use crate::widgets::Button;
use crate::{CornerRadii, Margin, Rect, Vec2};

/// The opacity a closing dialog counts as gone at.
const HIDDEN: f32 = 0.01;
const RISE: f32 = 8.0;

/// The size a growing dialog starts at.
const START_SCALE: f32 = 0.96;
const AREA_MARGIN: f32 = 24.0;

/// The id under which the open dialog keeps the space it may fill.
fn room_id() -> Id {
    Id::ROOT.with("pgui.dialog_room")
}

/// The result of showing a [`Modal`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModalResponse<R> {
    /// The value returned by the contents.
    pub inner: R,

    /// The user pressed Escape, or clicked beside it if that [closes](Modal::closes_beside) it, so
    /// the dialog should close.
    pub close_requested: bool,
}

/// A dialog over a dimmed and blurred window.
///
/// Show it in every frame and say whether it is open. It fades in and out by itself, so the
/// application only keeps the flag. What does not fit in the window scrolls.
///
/// ```
/// use pgui::prelude::*;
///
/// fn rename_dialog(ui: &mut Ui<'_>, is_open: &mut bool, name: &mut String) {
///     let dialog = Modal::new().width(360.0).show(ui, *is_open, |ui| {
///         ui.heading("Rename");
///         ui.text_edit(name);
///         ui.primary_button("Save").clicked()
///     });
///
///     if let Some(dialog) = dialog
///         && (dialog.inner || dialog.close_requested)
///     {
///         *is_open = false;
///     }
/// }
/// ```
#[derive(Debug, Clone, Copy)]
#[must_use = "show it with `.show(ui, ...)`"]
pub struct Modal {
    id: Id,
    width: f32,
    padding: f32,
    spacing: f32,
    area: Option<Rect>,
    dimmed: Option<Rect>,
    grows: bool,
    closes_beside: bool,
}

impl Modal {
    /// A dialog 420 pixels wide.
    #[allow(
        clippy::new_without_default,
        reason = "it is told apart by where it is made"
    )]
    #[track_caller]
    pub fn new() -> Self {
        Self {
            id: Id::ROOT.with(("modal", Id::of_caller())),
            width: 420.0,
            padding: 20.0,
            spacing: 10.0,
            area: None,
            dimmed: None,
            grows: false,
            closes_beside: true,
        }
    }

    /// Sets the sheet's width. Large text makes it wider, and a narrow window makes it smaller.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Sets the space between the sheet's edge and its contents. Without any, the contents can draw
    /// bands from edge to edge, such as a footer.
    pub fn padding(mut self, padding: f32) -> Self {
        self.padding = padding.max(0.0);
        self
    }

    /// Sets the space between the widgets in the dialog.
    pub fn spacing(mut self, spacing: f32) -> Self {
        self.spacing = spacing;
        self
    }

    /// Covers and centres the dialog in `area` instead of the whole window, so what is around it
    /// stays usable.
    pub fn within(mut self, area: Rect) -> Self {
        self.area = Some(area);
        self
    }

    /// Dims and blocks `area` behind the dialog, when that is more than what it is centred in.
    pub fn dim(mut self, area: Rect) -> Self {
        self.dimmed = Some(area);
        self
    }

    /// Lets the dialog grow into place instead of rising into it.
    pub fn growing(mut self) -> Self {
        self.grows = true;
        self
    }

    /// Sets whether a click beside the dialog asks to close it. Turn it off for one that should not
    /// go away by accident, such as work that is still going on.
    pub fn closes_beside(mut self, closes: bool) -> Self {
        self.closes_beside = closes;
        self
    }

    /// Shows the dialog while it is open or fading out, with its contents laid out top to bottom.
    /// Returns nothing once it is gone.
    pub fn show<R>(
        self,
        ui: &mut Ui<'_>,
        is_open: bool,
        add: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> Option<ModalResponse<R>> {
        let fade_id = self.id.with("fade");
        let was_shown = ui.ctx().animated_value(fade_id).unwrap_or(0.0);
        if !is_open && was_shown <= HIDDEN {
            return None;
        }

        let shown = ui.ctx_mut().animate_in(fade_id, is_open);
        let area = self.area.unwrap_or_else(|| ui.ctx().screen_rect());
        let region = self.sheet_region(ui, area, shown);

        // Escape goes to the dialog before a field inside it can take the key.
        let escaped = is_open && ui.input_mut().consume_key(Key::Escape);
        if is_open {
            ui.ctx_mut().hold_keyboard();
        }

        let covered = self.dimmed.unwrap_or(area);

        let (inner, natural_height, clicked_outside) =
            ui.on_layer(Layer::Foreground, self.id, covered, |ui| {
                ui.multiply_opacity(shown);
                ui.set_inert(!is_open);

                let sense = Sense {
                    passes_window_drag: true,
                    ..Sense::CLICK.with_cursor(CursorKind::Arrow)
                };

                let backdrop = ui.interact(covered, self.id.with("backdrop"), sense);
                ui.painter().dialog_backdrop(covered, 1.0);

                // It grows around its middle, which the height it had last frame gives away.
                let height = self.last_height(ui).unwrap_or(region.h).min(region.h);
                let scale = if self.grows {
                    lerp(START_SCALE, 1.0, shown)
                } else {
                    1.0
                };

                let place = region.with_size(region.w, height);
                let (inner, natural_height) = ui
                    .child(place, Layout::top_down())
                    .zoomed(scale, |ui| self.show_sheet(ui, region, add));

                (inner, natural_height, backdrop.clicked())
            });

        self.remember_height(ui, natural_height);

        Some(ModalResponse {
            inner,
            close_requested: escaped || (clicked_outside && self.closes_beside),
        })
    }

    /// The area of the sheet, centred by its height in the last frame.
    fn sheet_region(&self, ui: &mut Ui<'_>, area: Rect, shown: f32) -> Rect {
        let room = area.inset(AREA_MARGIN);
        ui.ctx_mut().memory_mut().insert(room_id(), room);
        let width = (self.width * ui.ctx().text_scale()).round().min(room.w);

        // The first frame gets all the room there is, so that it measures the full height.
        let height = self.last_height(ui).unwrap_or(room.h);

        let rise = if self.grows {
            0.0
        } else {
            RISE * (1.0 - shown)
        };

        let centered = area.centered(width, height);
        let top = ui.ctx().snap(centered.y.max(room.y) + rise);

        Rect::new(centered.x, top, width, room.bottom() - top)
    }

    /// Lays out the contents and draws the sheet behind them. Returns the height that the sheet needs
    /// for all of them.
    fn show_sheet<R>(
        &self,
        ui: &mut Ui<'_>,
        region: Rect,
        add: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> (R, f32) {
        // The first frame only measures, since the sheet cannot be centred yet.
        if self.last_height(ui).is_none() {
            ui.multiply_opacity(0.0);
        }

        let blocker = ui.reserve_interaction();
        let background = ui.reserve_background();

        let layout = Layout::top_down()
            .with_cross_justify(true)
            .with_spacing(self.spacing);

        let mut column = ui.child(region.inset(self.padding), layout);
        let contents = ScrollArea::vertical()
            .id_salt(self.id)
            .layout(layout)
            .fit_contents()
            .bleed(self.padding)
            .unclipped_when_fitting()
            .show(&mut column, add);

        drop(column);

        let around = self.padding * 2.0;
        let sheet = region.with_size(region.w, contents.viewport.h + around);

        let radius = ui.style().radii.panel;
        ui.fill_background(background, |painter| {
            painter.panel_shadow(sheet, radius, 1.0);
            painter.framed_glass(sheet, radius, GlassSurface::Sheet);
        });

        let _ = ui.fill_interaction(blocker, sheet, self.id.with("sheet"), Sense::HOVER);

        (contents.inner, contents.content_height + around)
    }

    fn last_height(&self, ui: &Ui<'_>) -> Option<f32> {
        ui.ctx().memory().get(self.id.with("height"))
    }

    fn remember_height(&self, ui: &mut Ui<'_>, height: f32) {
        /// A dialog that changes by more than this shows something else, rather than unfolding.
        const JUMP: f32 = 32.0;

        match self.last_height(ui) {
            // It was centred for the old height, which would show for a moment.
            Some(last) if (last - height).abs() > JUMP => ui.ctx_mut().hold_back_frame(),
            Some(last) if last == height => {}
            _ => ui.ctx().request_repaint(),
        }

        ui.ctx_mut()
            .memory_mut()
            .insert(self.id.with("height"), height);
    }
}

impl Ui<'_> {
    /// The part of a dialog between its heading and its [footer](Ui::dialog_footer), which scrolls
    /// when the window is too low for all of it. `footer` is the footer's height.
    #[track_caller]
    pub fn dialog_body<R>(
        &mut self,
        footer: f32,
        margin: Margin,
        add: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> R {
        let above = self.cursor().y - self.max_rect().y;
        let room = self
            .ctx()
            .memory()
            .get::<Rect>(room_id())
            .unwrap_or_else(|| self.ctx().screen_rect());

        ScrollArea::vertical()
            .id_salt("dialog_body")
            .max_height((room.h - above - footer - self.spacing()).max(0.0))
            .fit_contents()
            .show(self, |ui| Frame::none().margin(margin).show(ui, add).inner)
            .inner
    }

    /// The band at the bottom of a dialog where its buttons go, laid out from right to left.
    ///
    /// It reaches from edge to edge, so the dialog needs a [`Modal::padding`] of zero. `padding` is
    /// the space at both ends of the band.
    ///
    /// ```
    /// use pgui::prelude::*;
    ///
    /// fn delete_dialog(ui: &mut Ui<'_>, is_open: bool) {
    ///     Modal::new().padding(0.0).show(ui, is_open, |ui| {
    ///         Frame::none().margin(Margin::same(20.0)).show(ui, |ui| {
    ///             ui.label("Delete this file?");
    ///         });
    ///
    ///         ui.dialog_footer(56.0, 20.0, |ui| {
    ///             ui.primary_button("Delete");
    ///             ui.button("Cancel");
    ///         });
    ///     });
    /// }
    /// ```
    pub fn dialog_footer<R>(
        &mut self,
        height: f32,
        padding: f32,
        add: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> R {
        let band = self.allocate_space(Vec2::new(self.available_width(), height));

        let mut painter = self.painter();
        let radius = painter.style().radii.panel;
        let radii = CornerRadii {
            top_left: 0.0,
            top_right: 0.0,
            ..painter.radii(radius)
        };

        visuals::footer(&mut painter, band, radii);

        let layout = Layout::right_to_left();
        add(&mut self.child(band.inset_xy(padding, 0.0), layout))
    }

    /// A [footer](Ui::dialog_footer) whose buttons share its whole width, for a dialog that asks
    /// for one clear answer. The main button belongs at the end. Returns the index of the one that
    /// was clicked.
    ///
    /// ```
    /// use pgui::prelude::*;
    ///
    /// fn restart_dialog(ui: &mut Ui<'_>, is_open: &mut bool) {
    ///     Modal::new().padding(0.0).show(ui, *is_open, |ui| {
    ///         Frame::none().margin(Margin::same(20.0)).show(ui, |ui| ui.label("Restart now?"));
    ///
    ///         let buttons = vec![Button::neutral("Later"), Button::primary("Restart")];
    ///         match ui.dialog_buttons(20.0, buttons) {
    ///             Some(0) => *is_open = false,
    ///             Some(_) => println!("restarting"),
    ///             None => {}
    ///         }
    ///     });
    /// }
    /// ```
    pub fn dialog_buttons(&mut self, padding: f32, buttons: Vec<Button>) -> Option<usize> {
        const HEIGHT: f32 = 36.0;
        const ROOM: f32 = 14.0;

        self.dialog_footer(HEIGHT + 2.0 * ROOM, padding, |ui| {
            ui.button_row(HEIGHT, buttons)
        })
    }

    /// Buttons that share the width that is left. They are equally wide, unless a long label needs
    /// more than that. Returns the index of the one that was clicked. A dialog with something else
    /// in its footer shows them after it.
    ///
    /// ```
    /// use pgui::prelude::*;
    ///
    /// fn footer(ui: &mut Ui<'_>) -> Option<usize> {
    ///     ui.dialog_footer(56.0, 20.0, |ui| {
    ///         ui.with_layout(Layout::left_to_right(), |ui| {
    ///             ui.add(ConfirmButton::subtle("Delete", Icon::Trash));
    ///             ui.button_row(32.0, vec![Button::neutral("Cancel"), Button::primary("Save")])
    ///         })
    ///         .inner
    ///     })
    /// }
    /// ```
    pub fn button_row(&mut self, height: f32, buttons: Vec<Button>) -> Option<usize> {
        const GAP: f32 = 10.0;

        let natural: Vec<f32> = buttons
            .iter()
            .map(|button| button.natural_width(self))
            .collect();

        let row = Vec2::new(self.available_width(), height);
        let gaps = GAP * buttons.len().saturating_sub(1) as f32;
        let widths = fair_shares(&natural, row.x - gaps);
        let across = Layout::left_to_right().with_spacing(GAP);
        let mut clicked = None;

        self.allocate_ui(row, across, |ui| {
            for (index, (button, width)) in buttons.into_iter().zip(widths).enumerate() {
                let size = Vec2::new(width, height);
                let button = button.fill_width().height(height);

                let shown = ui.allocate_ui(size, Layout::top_down(), |ui| ui.add(button));
                if shown.inner.clicked() {
                    clicked = Some(index);
                }
            }
        });

        clicked
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::AREA_MARGIN;
    use crate::prelude::*;
    use crate::{InputEvent, RawInput};

    const WINDOW: Vec2 = Vec2::new(800.0, 600.0);
    const BESIDE: Vec2 = Vec2::new(10.0, 10.0);

    /// Shows a dialog for one frame. Returns whether it asks to be closed.
    fn show(ctx: &mut Context, dialog: Modal, events: Vec<InputEvent>) -> bool {
        let input = RawInput {
            events,
            screen_size: WINDOW,
            ..RawInput::default()
        };

        let mut close_requested = false;
        ctx.run(input, |ui| {
            let shown = dialog.show(ui, true, |ui| ui.label("Really?"));
            close_requested = shown.is_some_and(|dialog| dialog.close_requested);
        });

        close_requested
    }

    /// Clicks next to a dialog that has been open for a moment.
    fn click_beside(dialog: Modal) -> bool {
        let mut ctx = Context::new();
        for _ in 0..3 {
            show(&mut ctx, dialog, Vec::new());
        }

        let press = InputEvent::PointerDown {
            position: BESIDE,
            modifiers: Modifiers::default(),
        };

        let release = InputEvent::PointerUp { position: BESIDE };

        let moved = InputEvent::PointerMove { position: BESIDE };
        show(&mut ctx, dialog, vec![moved]);
        show(&mut ctx, dialog, vec![press]) | show(&mut ctx, dialog, vec![release])
    }

    #[test]
    fn the_window_can_be_moved_while_a_dialog_is_open() {
        const TITLE_BAR: Rect = Rect::new(0.0, 0.0, WINDOW.x, 32.0);

        let mut ctx = Context::new();
        for _ in 0..3 {
            let input = RawInput {
                screen_size: WINDOW,
                ..RawInput::default()
            };

            ctx.run(input, |ui| {
                ui.window_drag_area(TITLE_BAR);
                ui.put(Rect::new(0.0, 0.0, 60.0, 32.0), Button::new("Covered"));
                Modal::new().show(ui, true, |ui| ui.label("Really?"));
            });
        }

        assert!(ctx.is_window_drag_area(TITLE_BAR.center()));
        assert!(ctx.is_window_drag_area(BESIDE));
        assert!(!ctx.is_window_drag_area(Vec2::new(10.0, 100.0)));
    }

    #[test]
    fn a_click_beside_a_dialog_closes_it_unless_it_should_stay() {
        assert!(click_beside(Modal::new()));
        assert!(!click_beside(Modal::new().closes_beside(false)));
    }

    #[test]
    fn a_dialog_gets_wider_with_larger_text() {
        const WIDTH: f32 = 300.0;

        let width_at = |scale: f32| {
            let mut ctx = Context::new();
            ctx.style_mut().font_sizes.body *= scale;

            let input = RawInput {
                screen_size: WINDOW,
                ..RawInput::default()
            };

            let mut width = 0.0;
            ctx.run(input, |ui| {
                Modal::new()
                    .width(WIDTH)
                    .padding(0.0)
                    .show(ui, true, |ui| width = ui.available_width());
            });

            width
        };

        assert_eq!(width_at(0.5), WIDTH);
        assert_eq!(width_at(1.0), WIDTH);
        assert_eq!(width_at(2.0), WIDTH * 2.0);
        assert_eq!(width_at(4.0), WINDOW.x - AREA_MARGIN * 2.0);
    }

    #[test]
    fn a_dialog_that_changes_its_height_never_shows_off_centre() {
        let mut ctx = Context::new();
        let mut show = |height: f32| {
            let input = RawInput {
                screen_size: WINDOW,
                ..RawInput::default()
            };

            let mut middle = 0.0;
            let output = ctx.run(input, |ui| {
                Modal::new().padding(0.0).growing().show(ui, true, |ui| {
                    middle = ui.allocate_space(Vec2::new(100.0, height)).center().y;
                });
            });

            (output.is_provisional, middle)
        };

        for _ in 0..3 {
            show(300.0);
        }

        assert_eq!(show(300.0), (false, WINDOW.y * 0.5));

        let (is_held_back, _) = show(100.0);
        assert!(is_held_back);
        assert_eq!(show(100.0), (false, WINDOW.y * 0.5));
    }

    #[test]
    fn a_long_body_leaves_room_for_the_footer() {
        const FOOTER: f32 = 56.0;
        const FRAME: Duration = Duration::from_millis(16);
        const FRAMES_UNTIL_OPEN: u32 = 120;

        let mut ctx = Context::new();
        let mut footer = Rect::ZERO;
        let start = Instant::now();

        for frame in 0..FRAMES_UNTIL_OPEN {
            let input = RawInput {
                screen_size: WINDOW,
                time: start + FRAME * frame,
                ..RawInput::default()
            };

            ctx.run(input, |ui| {
                Modal::new().padding(0.0).show(ui, true, |ui| {
                    ui.dialog_body(FOOTER, Margin::same(10.0), |ui| {
                        for line in 0..200 {
                            ui.label(format!("Line {line}"));
                        }
                    });

                    footer = ui.dialog_footer(FOOTER, 10.0, |ui| ui.max_rect());
                });
            });
        }

        assert_eq!(footer.bottom(), WINDOW.y - AREA_MARGIN);
    }
}
