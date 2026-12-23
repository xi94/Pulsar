//! [`FlyoutPanel`]: the surface that fills a flyout.

use crate::animation::{Animator, STANDARD_SECONDS, ease_out_cubic};
use crate::style::visuals;
use crate::ui::{FlyoutSide, Id, Layout, Side, Ui};
use crate::{Color, CornerRadii, Rect, Vec2};

/// The surface of a [`Flyout`](crate::Flyout): a rounded panel with a shadow, as wide as the flyout
/// and as high as its contents want it to be. It grows away from where the flyout opened, fades in,
/// and fades out again once it is told to leave.
///
/// ```
/// use pgui::prelude::*;
///
/// fn upload_done(ui: &mut Ui<'_>, is_leaving: &mut bool) -> bool {
///     let shown = FlyoutPanel::new().leaving(*is_leaving).show(ui, |ui| {
///         ui.strong("Upload finished");
///         *is_leaving |= ui.button("Close").clicked();
///
///         ui.min_rect().h
///     });
///
///     shown.is_gone
/// }
/// # Context::new().run(Default::default(), |ui| { upload_done(ui, &mut false); });
/// ```
#[derive(Debug, Clone, Copy)]
#[must_use = "show it with `.show(ui, ...)`"]
pub struct FlyoutPanel {
    slide: f32,
    is_leaving: bool,
    min_height: f32,
    progress: Option<Progress>,
}

/// How far something is, for the bar along the panel's lower edge.
#[derive(Debug, Clone, Copy)]
struct Progress {
    fraction: f32,
    outcome: Option<Color>,
}

/// What a [`FlyoutPanel`] tells about itself.
#[derive(Debug, Clone, Copy)]
pub struct FlyoutPanelResponse {
    /// The panel as it was drawn.
    pub rect: Rect,

    /// Whether it finished leaving, so the flyout can be closed.
    pub is_gone: bool,

    /// Whether the pointer is on it.
    pub contains_pointer: bool,
}

#[derive(Debug, Clone, Copy, Default)]
struct PanelState {
    wanted_height: Option<f32>,
    presence: f32,
}

impl Default for FlyoutPanel {
    fn default() -> Self {
        Self::new()
    }
}

impl FlyoutPanel {
    pub fn new() -> Self {
        Self {
            slide: 0.0,
            is_leaving: false,
            min_height: 0.0,
            progress: None,
        }
    }

    /// Comes in from `distance` below its place.
    pub fn sliding(mut self, distance: f32) -> Self {
        self.slide = distance;
        self
    }

    /// Whether the panel should go. It stays until it has faded out.
    pub fn leaving(mut self, is_leaving: bool) -> Self {
        self.is_leaving = is_leaving;
        self
    }

    /// Keeps the panel at least this high, however little is in it.
    pub fn min_height(mut self, height: f32) -> Self {
        self.min_height = height;
        self
    }

    /// Shows how far something is along the lower edge, from 0 to 1. The bar turns into the colour of
    /// the `outcome` once there is one.
    pub fn progress(mut self, fraction: f32, outcome: Option<Color>) -> Self {
        self.progress = Some(Progress { fraction, outcome });
        self
    }

    /// Shows the panel. `add` fills it and returns how high it would like to be. Until that is
    /// known, its [`Ui`] has all the room there is.
    pub fn show(
        self,
        ui: &mut Ui<'_>,
        add: impl FnOnce(&mut Ui<'_>) -> f32,
    ) -> FlyoutPanelResponse {
        let id = Id::ROOT.with("pgui.flyout_panel");
        let room = ui.max_rect();

        let state = *ui.ctx_mut().memory_mut().data_mut::<PanelState>(id);
        let height = match state.wanted_height {
            Some(wanted) => {
                let height = ui.ctx_mut().animate(id.with("height"), wanted);
                ui.ctx().snap(height)
            }
            None => room.h,
        };

        let presence = self.step(ui.ctx().animator(), ui, state.presence);
        let shown = ease_out_cubic(presence);

        let top = match ui.ctx().flyout_side() {
            Some(FlyoutSide::Above) => room.bottom() - height,
            Some(FlyoutSide::Below) | None => room.y,
        };

        let slide = ui.ctx().snap(self.slide * (1.0 - shown));
        let rect = Rect::new(room.x, top, room.w, height).translate(Vec2::new(0.0, slide));

        let wanted = ui
            .scope(|ui| {
                ui.multiply_opacity(shown);
                ui.set_inert(self.is_leaving);
                visuals::flyout_surface(&mut ui.painter(), rect);

                let mut inside = ui.child(rect, Layout::top_down().with_spacing(0.0));
                inside.set_clip_rect(rect);
                let wanted = add(&mut inside);
                drop(inside);

                if let Some(progress) = self.progress {
                    progress.show(ui, id.with("progress"), rect);
                }

                visuals::flyout_edge(&mut ui.painter(), rect);
                wanted
            })
            .inner;

        let wanted = wanted.max(self.min_height).min(room.h).ceil();
        if state.wanted_height != Some(wanted) {
            ui.ctx().request_repaint();
        }

        *ui.ctx_mut().memory_mut().data_mut::<PanelState>(id) = PanelState {
            wanted_height: Some(wanted),
            presence,
        };

        FlyoutPanelResponse {
            rect,
            is_gone: self.is_leaving && presence <= 0.0,
            contains_pointer: ui.rect_contains_pointer(rect),
        }
    }

    fn step(&self, animator: &Animator, ui: &Ui<'_>, presence: f32) -> f32 {
        let target = if self.is_leaving { 0.0 } else { 1.0 };
        let delta = ui.input().delta_seconds;

        animator.step_toward(presence, target, STANDARD_SECONDS, delta)
    }
}

impl Ui<'_> {
    /// The band along the bottom of a [`FlyoutPanel`] where buttons go, laid out from right to left.
    /// It takes the room for that away from this `Ui`, so call it before showing the rest.
    ///
    /// `padding` is the space at both ends of the band.
    ///
    /// ```
    /// use pgui::prelude::*;
    ///
    /// fn rename_page(ui: &mut Ui<'_>, name: &mut String) -> bool {
    ///     const FOOTER: f32 = 46.0;
    ///
    ///     let is_done = ui.flyout_footer(FOOTER, 14.0, |ui| ui.primary_button("Rename").clicked());
    ///     ui.text_edit(name);
    ///
    ///     is_done
    /// }
    /// # Context::new().run(Default::default(), |ui| { rename_page(ui, &mut String::new()); });
    /// ```
    pub fn flyout_footer<R>(
        &mut self,
        height: f32,
        padding: f32,
        add: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> R {
        let panel = self.clip_rect();
        let band = self.cut(Side::Bottom, height);

        // It only has round corners where the panel has them.
        let radius = |reaches_corner: bool| {
            if reaches_corner {
                visuals::FLYOUT_RADIUS
            } else {
                0.0
            }
        };

        let radii = CornerRadii {
            bottom_left: radius(band.x <= panel.x),
            bottom_right: radius(band.right() >= panel.right()),
            ..CornerRadii::SQUARE
        };

        visuals::footer(&mut self.painter(), band, radii);
        add(&mut self.child(band.inset_xy(padding, 0.0), Layout::right_to_left()))
    }
}

impl Progress {
    fn show(self, ui: &mut Ui<'_>, id: Id, panel: Rect) {
        const SHEEN_SECONDS: f32 = 1.6;

        let is_over = self.outcome.is_some();
        let over = ui.ctx_mut().animate_bool(id, is_over);
        let run = (ui.ctx().seconds() / SHEEN_SECONDS).fract();

        let accent = ui.style().accent;
        let color = accent.mix(self.outcome.unwrap_or(accent), over);
        let sheen = if ui.ctx().animator().is_enabled() {
            1.0 - over
        } else {
            0.0
        };

        visuals::flyout_progress(&mut ui.painter(), panel, self.fraction, color, sheen, run);

        if sheen > 0.0 {
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{Context, RawInput};

    const ROOM: Vec2 = Vec2::new(200.0, 300.0);

    fn run(ctx: &mut Context, height: f32, is_leaving: bool) -> FlyoutPanelResponse {
        let raw = RawInput {
            screen_size: ROOM,
            ..RawInput::default()
        };

        let mut shown = None;

        ctx.run(raw, |ui| {
            let panel = FlyoutPanel::new().leaving(is_leaving);
            shown = Some(panel.show(ui, |_| height));
        });

        shown.expect("the panel was shown")
    }

    #[test]
    fn a_panel_is_as_high_as_its_contents_and_stays_where_it_opened() {
        let mut above = Context::for_flyout_of(&Context::new(), FlyoutSide::Above);
        run(&mut above, 120.0, false);
        assert_eq!(
            run(&mut above, 120.0, false).rect,
            Rect::new(0.0, 180.0, 200.0, 120.0)
        );

        let mut below = Context::for_flyout_of(&Context::new(), FlyoutSide::Below);
        run(&mut below, 120.0, false);
        assert_eq!(run(&mut below, 120.0, false).rect.y, 0.0);
    }

    #[test]
    fn a_panel_never_outgrows_its_flyout() {
        let mut ctx = Context::for_flyout_of(&Context::new(), FlyoutSide::Above);
        run(&mut ctx, 900.0, false);

        assert_eq!(run(&mut ctx, 900.0, false).rect.h, ROOM.y);
    }

    #[test]
    fn a_panel_is_gone_once_it_has_faded_out() {
        let mut ctx = Context::for_flyout_of(&Context::new(), FlyoutSide::Below);
        ctx.style_mut().motion.enabled = false;

        assert!(!run(&mut ctx, 50.0, false).is_gone);
        assert!(run(&mut ctx, 50.0, true).is_gone);
    }
}
