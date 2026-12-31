//! pgui: an immediate-mode, GPU-rendered UI library for desktop applications.
//!
//! An application is a struct and a function that shows it. The function runs every frame and
//! describes the whole interface with plain code, and widgets report what happened to them on the
//! spot:
//!
//! ```no_run
//! use pgui::prelude::*;
//!
//! #[derive(Default)]
//! struct Hello {
//!     name: String,
//!     age: u32,
//! }
//!
//! impl App for Hello {
//!     fn ui(&mut self, ui: &mut Ui<'_>, _app: &mut AppContext<'_>) {
//!         CentralPanel::default().show(ui, |ui| {
//!             ui.heading("My application");
//!
//!             ui.horizontal(|ui| {
//!                 ui.label("Your name:");
//!                 ui.text_edit(&mut self.name);
//!             });
//!
//!             ui.add(Slider::new(&mut self.age, 0..=120).kind(SliderKind::Number).label("Age"));
//!
//!             if ui.button("Increment").clicked() {
//!                 self.age += 1;
//!             }
//!
//!             ui.label(format!("Hello {}, age {}", self.name, self.age));
//!         });
//!     }
//! }
//!
//! fn main() -> pgui::Result<()> {
//!     pgui::run(AppOptions::new("Hello"), |_app| Hello::default())
//! }
//! ```
//!
//! The window has a title bar with its name and buttons, and the panel scrolls once there is more
//! in it than fits.
//!
//! There is no widget tree to build or keep in sync. What a widget needs between frames, such as a
//! hover fade or a scroll offset, is kept by the [`Context`] under the widget's [`Id`]. What the
//! application cares about, such as the text and the selection, stays in the application.
//!
//! # Finding your way
//!
//! - [`run`] starts an [`App`]. [`AppContext`] is its link to the window and the GPU.
//! - [`Ui`] places widgets in a region by its [`Layout`] and hands out smaller regions.
//! - [`Response`] reports clicks, hover, drags, focus and changes.
//! - [`widgets`], [`containers`] and [`overlays`] are the building blocks.
//! - [`Theme`] holds the colours and [`Style`] every other design token.
//! - [`choices!`] defines a set of choices, such as [`ThemeKind`], for lists to show and files to
//!   keep.
//! - [`Painter`] and [`visuals`] draw custom widgets that match the built-in ones.

mod animation;
mod app;
mod choice;
mod color;
pub mod containers;
mod error;
mod geometry;
mod graphics;
mod input;
mod number;
pub mod overlays;
mod platform;
pub mod prelude;
mod render;
mod style;
mod text;
mod ui;
mod weather;
pub mod widgets;

pub use app::{
    App, AppContext, AppOptions, FilePicker, Flyout, ImageResult, ImageSource, ImageStore,
    OpenFilePicker, PickedFile, run,
};
pub use choice::{Choice, SelectOption};
pub use color::Color;
pub use error::{Error, GraphicsError, Result};
pub use geometry::{CornerRadii, Lerp, Margin, Rect, Vec2};
pub use graphics::{
    BackgroundStyle, DrawList, DrawSlot, Gradient, ImageData, Lens, MovingImage, ShaderKind,
    Texture, TextureId, UvRect,
};
pub use input::{
    CursorKind, InputEvent, InputState, Key, Modifiers, PointerPress, PointerState, WheelInput,
    shortcut_label,
};
pub use number::{Bounds, Number, NumberRange};
pub use platform::{
    AppIdentity, Claim, RunningCopy, ScreenPoint, ScreenRect, SingleInstance, Waker, Window, tray,
};
pub use render::GraphicsApi;
pub use style::{
    Backdrop, CaretShape, CaretStyle, Glass, GlassKind, GlassSurface, Icon, Motion, Radii, Spacing,
    Style, TextStyle, Theme, ThemeColor, ThemeFamily, ThemeKind, theme,
};
pub use text::{FontSizes, InstalledFont, InstalledFonts};
pub use ui::{
    Align, Align2, Context, Direction, FrameOutput, HitSlot, Id, InnerResponse, Layer, Layout,
    Memory, Painter, Pointing, RawInput, Response, Sense, Side, Ui, ViewportCommand, Widget,
    WindowState, visuals,
};
pub use weather::{Weather, WeatherKind};
