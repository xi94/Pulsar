//! Containers: regions that hold other widgets.
//!
//! - [`SidePanel`] and [`CentralPanel`] divide a region into edges and a middle.
//! - [`TitleBar`] is the strip at the top of a window with its title and buttons.
//! - [`FlyoutPanel`] is the surface of a [`Flyout`](crate::Flyout), as high as what is in it.
//! - [`Frame`] puts padding and a background around a group.
//! - [`ScrollArea`] scrolls its contents vertically.
//! - [`Grid`] lays out same-sized items in as many columns as fit, drawing only visible ones.
//! - [`OptionsPage`] is a settings page that people can search and reset.
//! - [`Pages`] slides from one page of an assistant to the next.
//! - [`TileList`] is a list of cards or rows that people can pick, drag and sort.
//! - [`Table`] puts headings and columns on a list of rows.

mod flyout_panel;
mod frame;
mod grid;
mod options_page;
mod pages;
mod panel;
mod preview;
mod scroll_area;
mod table;
mod tiles;
mod title_bar;

pub use flyout_panel::{FlyoutPanel, FlyoutPanelResponse};
pub use frame::{Frame, FrameFill};
pub use grid::{Grid, GridLayout};
pub use options_page::{OptionRow, OptionSpace, OptionsPage, OptionsUi};
pub use pages::Pages;
pub use panel::{CentralPanel, SidePanel};
pub use preview::Preview;
pub use scroll_area::{ScrollArea, ScrollAreaOutput};
pub use table::{Column, Table, TableResponse, TableRow};
pub use tiles::{Tile, TileList, TileListResponse};
pub use title_bar::TitleBar;
