//! Everything that draws above the regular UI: popups and menus, dialogs, tooltips and toasts.
//!
//! Overlays live on layers of their own, so they draw over widgets that are added after them and
//! take the pointer before those widgets do.

mod hover_wait;
mod menu;
mod modal;
mod palette;
mod popup;
mod toast;
mod tooltip;
mod truncation_hint;

pub use menu::MenuItem;
pub use modal::{Modal, ModalResponse};
pub use palette::{Palette, PaletteRows, PaletteUi};
pub use popup::Popup;
pub use toast::{Toast, ToastId};
pub use tooltip::{tooltip, tooltip_beside};

use crate::ui::{Context, Id, Layer, Layout, Ui};

/// Runs before the widgets of a frame, while its input is still untouched.
pub(crate) fn begin_frame(ctx: &mut Context) {
    popup::dismiss_popup(ctx);
}

/// Draws the overlays that belong to the window rather than to a widget, at the end of a frame.
pub(crate) fn end_frame(ctx: &mut Context) {
    let window = ctx.screen_rect();
    let id = Id::ROOT.with("pgui.overlays");
    let mut ui = Ui::new(ctx, id, Layer::Tooltip, window, window, Layout::top_down());

    toast::show_toast(&mut ui);

    let hides_hint = tooltip::is_tooltip_requested(&ui) || ui.input().pointer.is_down;
    truncation_hint::show_truncation_hint(&mut ui, hides_hint);
    tooltip::show_tooltip(&mut ui);
}
