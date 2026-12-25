//! The head of the dialogs about Pulsar itself.

use pgui::prelude::*;

use crate::art::{Art, Picture};

/// The space between the edges of such a dialog and what is in it.
pub(super) const PADDING: f32 = 24.0;

/// Shows Pulsar's logo with `title` and `detail` beside it, and a spinner while something goes on.
pub(super) fn show(ui: &mut Ui<'_>, title: &str, detail: &str, is_busy: bool, art: &Art) {
    const MARGIN: Margin = Margin {
        left: PADDING,
        right: PADDING,
        top: 20.0,
        bottom: 18.0,
    };

    const LOGO: f32 = 40.0;
    const GAP: f32 = 14.0;
    const SPINNER: f32 = 16.0;

    let text = TitleBlock::new(title, Label::new(detail).style(TextStyle::Secondary).dim());
    let spinner_width = if is_busy { SPINNER + GAP } else { 0.0 };

    Frame::none().margin(MARGIN).show(ui, |ui| {
        let width = ui.available_width() - LOGO - GAP - spinner_width;
        let height = text.height(ui, width).max(LOGO);

        ui.row(height, |ui| {
            ui.set_spacing(GAP);

            if is_busy {
                let place = ui.cut(Side::Right, SPINNER);
                let color = ui.theme().text_dim;
                ui.put(place, Spinner::default().size(SPINNER).color(color));
            }

            ui.picture(art.get(&Picture::Logo), Vec2::new(LOGO, LOGO));

            ui.fading_in(title, |ui| text.show(ui, width));
        });
    });
}
