//! The built-in widgets.
//!
//! Each widget is a builder: configure it, then add it with [`Ui::add`](crate::Ui::add) and check
//! the returned [`Response`](crate::Response). The common ones also have shortcuts on
//! [`Ui`](crate::Ui), such as `ui.button("Save")` and `ui.toggle(&mut enabled)`.
//!
//! A widget that edits something takes it as `&mut`, and is told apart from others by its place in
//! the code. No names or ids are needed, not even in a loop.

mod avatar;
mod banner;
mod button;
mod chip;
mod choice_row;
mod color_picker;
mod dropdown;
mod fact_row;
mod font_picker;
mod gallery;
mod heading;
mod hero_art;
mod icon_button;
mod icon_image;
mod image;
mod intro;
mod keycaps;
mod label;
mod list_arrow;
mod list_box;
mod list_cursor;
mod nav_list;
mod notes;
mod notice;
mod number_field;
mod option_list;
mod picker_button;
mod picture_tile;
mod progress;
mod rail;
mod segmented;
mod separator;
mod skeleton;
mod slider;
mod stepper;
mod task_row;
mod text_edit;
mod text_line;
mod tile;
mod toggle;
mod window;

pub use avatar::{Avatar, AvatarOrnament};
pub use banner::Banner;
pub use button::{Button, ButtonKind, ConfirmButton, Leading, Link};
pub use chip::Chip;
pub use choice_row::ChoiceRow;
pub use color_picker::ColorPicker;
pub use dropdown::Dropdown;
pub use fact_row::FactRow;
pub use font_picker::FontPicker;
pub use gallery::Gallery;
pub use heading::{FieldLabel, Remark, TitleBlock};
pub use hero_art::{ArtLook, HeroArt};
pub use icon_button::{IconButton, UndoButton};
pub use icon_image::IconImage;
pub use image::Image;
pub use intro::{Intro, IntroLogo};
pub use keycaps::{ArrowKeys, KeyHint, Keycaps};
pub use label::{Label, TextTone};
pub use list_box::ListBox;
pub use list_cursor::ListCursor;
pub use nav_list::NavList;
pub use notes::Notes;
pub use notice::{Notice, NoticeKind};
pub use picture_tile::PictureTile;
pub use progress::{Meter, ProgressBar, Spinner};
pub use rail::{Rail, RailButton, RailItem, RailResponse, RailStatus};
pub use segmented::{IconSwitch, Segmented};
pub use separator::Separator;
pub use skeleton::Skeleton;
pub use slider::{Slider, SliderKind};
pub use stepper::Stepper;
pub use task_row::{TaskRow, TaskStatus};
pub use text_edit::{CaretSample, RevealButton, TextEdit, TextEditResponse};
pub use text_line::TextLine;
pub use tile::{ColorSwatch, SelectableTile, ToggleTile};
pub use toggle::{Checkbox, Toggle};
pub use window::{WINDOW_BUTTON, WindowControls};

pub(crate) use button::CONFIRM_LABEL;
pub(crate) use keycaps::{keycaps_size, paint_keycaps};
pub(crate) use progress::{EDGE_BAR, paint_edge_progress};
pub(crate) use slider::SLIDER_HEIGHT;
pub(crate) use stepper::STEPPER_HEIGHT;
