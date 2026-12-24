//! Drawing the update window.

use pgui::prelude::*;

use super::contents::{Action, Content, Download, Message};
use crate::art::{Art, Picture};

/// The space between the edges of the window and what is in it.
const PADDING: f32 = 24.0;

/// What came of showing the window.
#[derive(Debug, PartialEq)]
pub(super) enum WindowEvent {
    None,

    /// It has faded out, or was never open.
    Gone,
    Chosen(Action),
}

/// Shows the window while it is open or fading out. One that `is_blocking` stays until the update
/// is through.
pub(super) fn show_window(
    ui: &mut Ui<'_>,
    is_open: bool,
    is_blocking: bool,
    content: Content<'_>,
    art: &Art,
) -> WindowEvent {
    const WIDTH: f32 = 460.0;

    let dialog = Modal::new("update_window")
        .width(WIDTH)
        .padding(0.0)
        .spacing(0.0)
        .growing()
        .show(ui, is_open, |ui| show_content(ui, content, art));

    let Some(dialog) = dialog else {
        return WindowEvent::Gone;
    };

    match dialog.inner {
        Some(action) => WindowEvent::Chosen(action),
        None if dialog.close_requested && !is_blocking => WindowEvent::Chosen(Action::Close),
        None => WindowEvent::None,
    }
}

/// Returns what the user chose.
fn show_content(ui: &mut Ui<'_>, content: Content<'_>, art: &Art) -> Option<Action> {
    const BODY_MARGIN: Margin = Margin {
        left: PADDING,
        right: PADDING,
        top: 18.0,
        bottom: 0.0,
    };

    const SECTION_GAP: f32 = 18.0;

    show_head(ui, &content.title, &content.detail, content.is_busy, art);

    let has_body =
        content.progress.is_some() || content.message.is_some() || !content.notes.is_empty();

    if has_body {
        ui.add(Separator::default().spacing(1.0));
    }

    show_progress(ui, content.progress, BODY_MARGIN);

    if let Some(message) = content.message {
        Frame::none().margin(BODY_MARGIN).show(ui, |ui| {
            show_message(ui, message);
        });
    }

    if !content.notes.is_empty() {
        // The space below scrolls along, so the text runs right up to the buttons.
        let margin = Margin {
            bottom: SECTION_GAP,
            ..BODY_MARGIN
        };

        show_notes(ui, content.notes, margin);
    } else if has_body {
        ui.add_space(SECTION_GAP);
    }

    show_buttons(ui, content.buttons)
}

fn show_head(ui: &mut Ui<'_>, title: &str, detail: &str, is_busy: bool, art: &Art) {
    const MARGIN: Margin = Margin {
        left: PADDING,
        right: PADDING,
        top: 20.0,
        bottom: 18.0,
    };

    const LOGO: f32 = 40.0;
    const GAP: f32 = 14.0;
    const LINE_GAP: f32 = 2.0;
    const SPINNER: f32 = 16.0;

    Frame::none().margin(MARGIN).show(ui, |ui| {
        ui.row(LOGO, |ui| {
            ui.set_spacing(GAP);

            if is_busy {
                let place = ui.cut(Side::Right, SPINNER);
                let color = ui.theme().text_dim;
                ui.put(place, Spinner::default().size(SPINNER).color(color));
            }

            ui.picture(art.get(&Picture::Logo), Vec2::new(LOGO, LOGO));

            let width = ui.available_width();
            let styles = [TextStyle::TitleStrong, TextStyle::Secondary];
            ui.text_block(width, &styles, LINE_GAP, |ui| {
                ui.fading_in(title, |ui| {
                    ui.add(Label::new(title).style(TextStyle::TitleStrong));
                    ui.add(Label::new(detail).style(TextStyle::Secondary).dim());
                });
            });
        });
    });
}

fn show_message(ui: &mut Ui<'_>, message: Message) {
    const ERROR_SHARE: f32 = 0.7;

    let theme = ui.theme();
    let (text, color) = match message {
        Message::Hint(text) => (text.to_owned(), theme.text_dim),
        Message::Failure(text) => (text, theme.text_dim.mix(theme.error, ERROR_SHARE)),
    };

    ui.add(Label::new(text).color(color).wrap());
}

/// Shows the bar, which makes room for itself when the download starts. It is gone at once when there
/// is nothing left to wait for, so it never mixes with what went wrong.
fn show_progress(ui: &mut Ui<'_>, download: Option<Download>, margin: Margin) {
    const CAPTION_GAP: f32 = 8.0;
    const BAR_HEIGHT: f32 = 4.0;
    const RATE: f32 = 15.0;

    let id = Id::new("update_progress");
    let shown_id = id.with("shown");

    let Some(download) = download else {
        ui.ctx_mut().forget_animation(id);
        ui.ctx_mut().forget_animation(shown_id);
        return;
    };

    let shown = ui.ctx_mut().animate_in(shown_id, true);
    let fraction = ui.ctx_mut().animate_at(id, download.fraction, RATE);
    let caption = |text: String| Label::new(text).style(TextStyle::Secondary).dim();

    ui.partly_shown(shown, |ui| {
        Frame::none().margin(margin).show(ui, |ui| {
            ui.set_spacing(0.0);
            ui.add(ProgressBar::new(fraction).height(BAR_HEIGHT));
            ui.add_space(CAPTION_GAP);

            let line = ui.ctx().line_height(TextStyle::Secondary);
            ui.row(line, |ui| {
                ui.add(caption(download.caption));
                ui.with_layout(Layout::right_to_left(), |ui| {
                    ui.add(caption(download.speed));
                });
            });
        });
    });
}

/// Shows what is new. The text scrolls from edge to edge when there is a lot of it.
fn show_notes(ui: &mut Ui<'_>, notes: &str, margin: Margin) {
    const MAX_HEIGHT: f32 = 320.0;

    ScrollArea::vertical()
        .id_salt("notes")
        .max_height(MAX_HEIGHT)
        .fit_contents()
        .show(ui, |ui| {
            Frame::none()
                .margin(margin)
                .show(ui, |ui| ui.add(Notes::new(notes)));
        });
}

fn show_buttons(ui: &mut Ui<'_>, buttons: Vec<(Button, Action)>) -> Option<Action> {
    let (buttons, mut actions): (Vec<_>, Vec<_>) = buttons.into_iter().unzip();
    let clicked = ui.dialog_buttons(PADDING, buttons);

    clicked.map(|index| actions.swap_remove(index))
}
