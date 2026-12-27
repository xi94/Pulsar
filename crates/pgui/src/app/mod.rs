//! The [`App`] trait and the runtime that drives it.

mod context;
mod file_picker;
mod flyout;
mod font_shelf;
mod image_store;
mod input_method;
mod options;
mod playhead;
mod runtime;
mod schedule;
mod view;

pub use context::AppContext;
pub use file_picker::{FilePicker, OpenFilePicker, PickedFile};
pub use flyout::Flyout;
pub use image_store::{ImageResult, ImageSource, ImageStore};
pub use options::AppOptions;
pub use runtime::run;

use crate::platform::tray::TrayEvent;
use crate::ui::{Context, Ui};

/// An application: state plus a function that shows it, called once per frame.
///
/// ```no_run
/// use pgui::prelude::*;
///
/// #[derive(Default)]
/// struct Counter {
///     count: u32,
/// }
///
/// impl App for Counter {
///     fn ui(&mut self, ui: &mut Ui<'_>, _app: &mut AppContext<'_>) {
///         CentralPanel::default().show(ui, |ui| {
///             ui.heading(format!("Clicked {} times", self.count));
///
///             if ui.button("Click me").clicked() {
///                 self.count += 1;
///             }
///         });
///     }
/// }
///
/// fn main() -> pgui::Result<()> {
///     pgui::run(AppOptions::new("Counter"), |_app| Counter::default())
/// }
/// ```
pub trait App {
    /// Shows the interface of the application's window.
    fn ui(&mut self, ui: &mut Ui<'_>, app: &mut AppContext<'_>);

    /// Does the work that has to go on whether or not the window can be seen, such as saving
    /// something after a while. It runs before every frame, and on its own while the window is
    /// hidden or minimized.
    ///
    /// Something that has to happen at a certain time asks for it with
    /// [`Context::request_repaint_after`].
    fn update(&mut self, ctx: &mut Context, app: &mut AppContext<'_>) {
        let _ = (ctx, app);
    }

    /// Shows what is in the [`Flyout`] with this name while it is open. The application's own
    /// window is [updated](App::update) after every click and key press in it.
    fn flyout_ui(&mut self, name: &'static str, ui: &mut Ui<'_>, app: &mut AppContext<'_>) {
        let _ = (name, ui, app);
    }

    /// The [`Flyout`] with this name closed, whether the user or the application did it.
    fn on_flyout_closed(
        &mut self,
        name: &'static str,
        ctx: &mut Context,
        app: &mut AppContext<'_>,
    ) {
        let _ = (name, ctx, app);
    }

    /// The user did something with the [tray icon](AppContext::tray).
    fn on_tray(&mut self, event: TrayEvent, ctx: &mut Context, app: &mut AppContext<'_>) {
        let _ = (event, ctx, app);
    }

    /// The user asked to close the window. Return `false` to keep it open (to ask about unsaved
    /// work, say). Closes by default.
    fn on_close_requested(&mut self, ctx: &mut Context, app: &mut AppContext<'_>) -> bool {
        let _ = (ctx, app);
        true
    }

    /// The application may end any moment, because it was told to or because the user signs out of
    /// the computer. This is the last chance to save something.
    ///
    /// The application still goes on when something else keeps the user from signing out, so this
    /// can be called more than once.
    fn on_ending(&mut self, ctx: &mut Context, app: &mut AppContext<'_>) {
        let _ = (ctx, app);
    }

    /// Another thread woke the event loop with a [`Waker`](crate::Waker). A frame follows.
    fn on_wake(&mut self, app: &mut AppContext<'_>) {
        let _ = app;
    }

    /// The GPU device was lost and recreated: every texture the application created is gone and
    /// must be loaded again.
    fn on_graphics_restored(&mut self, app: &mut AppContext<'_>) {
        let _ = app;
    }
}
