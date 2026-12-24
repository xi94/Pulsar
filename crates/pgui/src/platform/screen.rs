//! The displays that windows open on, and where a small window fits on them.

use winit::event_loop::ActiveEventLoop;

use crate::Vec2;

/// A point on the desktop in physical pixels, which all displays share.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenPoint {
    /// Grows to the right. Negative on displays to the left of the main one.
    pub x: i32,

    /// Grows downwards. Negative on displays above the main one.
    pub y: i32,
}

/// An area of the desktop in physical pixels, which all displays share.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[expect(missing_docs, reason = "the edges are called what they are")]
pub struct ScreenRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl ScreenRect {
    pub(crate) fn width(self) -> i32 {
        self.right - self.left
    }

    pub(crate) fn height(self) -> i32 {
        self.bottom - self.top
    }

    pub(crate) fn center(self) -> ScreenPoint {
        ScreenPoint {
            x: self.left + self.width() / 2,
            y: self.top + self.height() / 2,
        }
    }

    #[cfg(any(not(windows), test))]
    fn contains(self, point: ScreenPoint) -> bool {
        (self.left..self.right).contains(&point.x) && (self.top..self.bottom).contains(&point.y)
    }

    /// Whether nothing of `other` is outside of this area.
    #[cfg(any(windows, test))]
    pub(crate) fn covers(self, other: Self) -> bool {
        self.left <= other.left
            && self.top <= other.top
            && self.right >= other.right
            && self.bottom >= other.bottom
    }

    /// The area grown by `amount` on every side.
    pub(crate) fn outset(self, amount: i32) -> Self {
        Self {
            left: self.left - amount,
            top: self.top - amount,
            right: self.right + amount,
            bottom: self.bottom + amount,
        }
    }
}

/// One display.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Screen {
    /// The area not covered by the taskbar and similar bars.
    pub(crate) work_area: ScreenRect,

    /// Physical pixels per logical pixel.
    pub(crate) scale: f32,
}

/// The placement of a small window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Placement {
    pub(crate) area: ScreenRect,

    /// Whether the window grows up from its bottom edge instead of down from its top.
    pub(crate) opens_upwards: bool,
}

impl Screen {
    /// The distance of small windows from the edges and from their anchor.
    const MARGIN: f32 = 12.0;

    /// The display that `point` is on, or the nearest one.
    pub(crate) fn at(event_loop: &ActiveEventLoop, point: ScreenPoint) -> Option<Self> {
        system::screen_at(event_loop, point)
    }

    /// The display with the taskbar or the menu bar.
    pub(crate) fn main(event_loop: &ActiveEventLoop) -> Option<Self> {
        system::main_screen(event_loop)
    }

    pub(crate) fn to_physical(self, length: f32) -> i32 {
        (length * self.scale).round() as i32
    }

    /// The top left corner of a window of `size` logical pixels in the middle of the display. The
    /// title bar stays in sight, even if the window is larger than the display.
    pub(crate) fn centered(self, size: Vec2) -> ScreenPoint {
        let center = self.work_area.center();

        ScreenPoint {
            x: (center.x - self.to_physical(size.x) / 2).max(self.work_area.left),
            y: (center.y - self.to_physical(size.y) / 2).max(self.work_area.top),
        }
    }

    /// Whether a window of `size` logical pixels at `place` has enough of its title bar on this
    /// display to be dragged with it.
    fn shows_title_bar(self, place: ScreenPoint, size: Vec2) -> bool {
        const TITLE_BAR: f32 = 32.0;
        const GRIP: f32 = 96.0;

        let work = self.work_area;
        let right = place.x + self.to_physical(size.x);
        let visible = right.min(work.right) - place.x.max(work.left);
        let middle = place.y + self.to_physical(TITLE_BAR) / 2;

        visible >= self.to_physical(GRIP) && (work.top..work.bottom).contains(&middle)
    }

    /// Places a menu of `size` logical pixels centred above `anchor`, or below it if only that has
    /// the room. It keeps away from the edges and is as high as the room allows.
    pub(crate) fn place_menu(self, anchor: ScreenRect, size: Vec2) -> Placement {
        let work = self.work_area;
        let margin = self.to_physical(Self::MARGIN);
        let (width, height) = (self.to_physical(size.x), self.to_physical(size.y));

        // An icon on the taskbar is outside of the work area.
        let lowest = anchor.top.clamp(work.top, work.bottom) - margin;
        let highest = anchor.bottom.clamp(work.top, work.bottom) + margin;
        let above = (lowest - work.top - margin).max(0);
        let below = (work.bottom - margin - highest).max(0);

        let opens_upwards = above >= height || above >= below;
        let (top, bottom) = if opens_upwards {
            (lowest - height.min(above), lowest)
        } else {
            (highest, highest + height.min(below))
        };

        let left = (anchor.center().x - width / 2)
            .min(work.right - margin - width)
            .max(work.left);

        Placement {
            area: ScreenRect {
                left,
                top,
                right: left + width,
                bottom,
            },
            opens_upwards,
        }
    }

    /// Places a notice of `size` logical pixels in the bottom right corner.
    pub(crate) fn place_notice(self, size: Vec2) -> Placement {
        let margin = self.to_physical(Self::MARGIN);
        let (right, bottom) = (
            self.work_area.right - margin,
            self.work_area.bottom - margin,
        );

        Placement {
            area: ScreenRect {
                left: right - self.to_physical(size.x),
                top: bottom - self.to_physical(size.y),
                right,
                bottom,
            },
            opens_upwards: true,
        }
    }
}

/// The opening position of a window of `size` logical pixels. This is the `remembered` position, or
/// the middle of the main display if there is none or it is off every display.
pub(crate) fn opening_place(
    event_loop: &ActiveEventLoop,
    remembered: Option<ScreenPoint>,
    size: Vec2,
) -> Option<ScreenPoint> {
    remembered
        .filter(|place| is_in_reach(event_loop, *place, size))
        .or_else(|| Some(Screen::main(event_loop)?.centered(size)))
}

fn is_in_reach(event_loop: &ActiveEventLoop, place: ScreenPoint, size: Vec2) -> bool {
    let Some(nearest) = Screen::at(event_loop, place) else {
        return false;
    };

    // A window across two displays belongs to the one with its middle.
    let middle = ScreenPoint {
        x: place.x + nearest.to_physical(size.x) / 2,
        ..place
    };

    Screen::at(event_loop, middle).is_some_and(|screen| screen.shows_title_bar(place, size))
}

#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "Windows describes its displays through pointers"
)]
mod system {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY, MONITORINFO,
        MonitorFromPoint,
    };
    use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    use winit::event_loop::ActiveEventLoop;

    use super::{Screen, ScreenPoint, ScreenRect};

    /// The dots per inch of a display at 100 %.
    const REFERENCE_DPI: f32 = 96.0;

    pub(super) fn screen_at(_: &ActiveEventLoop, point: ScreenPoint) -> Option<Screen> {
        let point = POINT {
            x: point.x,
            y: point.y,
        };

        // SAFETY: The call takes any point and always finds the nearest display.
        describe(unsafe { MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST) })
    }

    pub(super) fn main_screen(_: &ActiveEventLoop) -> Option<Screen> {
        // SAFETY: The call takes any point and falls back to the main display.
        describe(unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) })
    }

    fn describe(monitor: HMONITOR) -> Option<Screen> {
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..MONITORINFO::default()
        };

        let (mut dpi, mut vertical_dpi) = (0, 0);

        // SAFETY: Both calls only fill in the values they are given.
        unsafe {
            GetMonitorInfoW(monitor, &raw mut info).ok().ok()?;
            GetDpiForMonitor(
                monitor,
                MDT_EFFECTIVE_DPI,
                &raw mut dpi,
                &raw mut vertical_dpi,
            )
            .ok()?;
        }

        Some(Screen {
            work_area: ScreenRect {
                left: info.rcWork.left,
                top: info.rcWork.top,
                right: info.rcWork.right,
                bottom: info.rcWork.bottom,
            },
            scale: dpi as f32 / REFERENCE_DPI,
        })
    }
}

/// Other systems do not tell what their bars leave free, so all of a display counts.
#[cfg(not(windows))]
mod system {
    use winit::event_loop::ActiveEventLoop;
    use winit::monitor::MonitorHandle;

    use super::{Screen, ScreenPoint, ScreenRect};

    pub(super) fn screen_at(event_loop: &ActiveEventLoop, point: ScreenPoint) -> Option<Screen> {
        event_loop
            .available_monitors()
            .map(|monitor| describe(&monitor))
            .find(|screen| screen.work_area.contains(point))
            .or_else(|| main_screen(event_loop))
    }

    pub(super) fn main_screen(event_loop: &ActiveEventLoop) -> Option<Screen> {
        event_loop
            .primary_monitor()
            .or_else(|| event_loop.available_monitors().next())
            .map(|monitor| describe(&monitor))
    }

    fn describe(monitor: &MonitorHandle) -> Screen {
        let (position, size) = (monitor.position(), monitor.size());

        Screen {
            work_area: ScreenRect {
                left: position.x,
                top: position.y,
                right: position.x + size.width as i32,
                bottom: position.y + size.height as i32,
            },
            scale: monitor.scale_factor() as f32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Screen = Screen {
        work_area: ScreenRect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        },
        scale: 1.0,
    };

    const MENU: Vec2 = Vec2::new(400.0, 500.0);

    /// An icon with its upper left corner at `left` and `top`.
    fn icon(left: i32, top: i32) -> ScreenRect {
        const SIZE: i32 = 24;

        ScreenRect {
            left,
            top,
            right: left + SIZE,
            bottom: top + SIZE,
        }
    }

    #[test]
    fn an_area_covers_what_lies_inside_of_it() {
        let area = SCREEN.work_area;

        assert!(area.covers(area));
        assert!(area.covers(icon(100, 100)));
        assert!(!area.covers(icon(1910, 100)), "partly past the right edge");
        assert!(!icon(100, 100).covers(area));
    }

    #[test]
    fn a_window_opens_in_the_middle_of_a_scaled_display() {
        let screen = Screen {
            scale: 1.5,
            ..SCREEN
        };

        let place = screen.centered(Vec2::new(480.0, 380.0));
        assert_eq!(place, ScreenPoint { x: 600, y: 235 });

        let place = screen.centered(Vec2::new(4000.0, 4000.0));
        assert_eq!(place, ScreenPoint { x: 0, y: 0 });
    }

    #[test]
    fn a_window_is_in_reach_while_its_title_bar_can_be_grabbed() {
        const SIZE: Vec2 = Vec2::new(1000.0, 700.0);
        let is_in_reach = |x, y| SCREEN.shows_title_bar(ScreenPoint { x, y }, SIZE);

        assert!(is_in_reach(0, 0));
        assert!(is_in_reach(-800, 300), "partly past the left edge");
        assert!(is_in_reach(1800, 300), "partly past the right edge");

        assert!(!is_in_reach(2500, 300), "on a display that is gone");
        assert!(!is_in_reach(200, -400), "above the display");
        assert!(!is_in_reach(200, 1040), "behind the taskbar");
    }

    #[test]
    fn a_menu_is_centred_above_an_icon_on_the_taskbar() {
        let placed = SCREEN.place_menu(icon(1000, 1050), MENU);

        assert!(placed.opens_upwards);
        assert_eq!(placed.area.bottom, 1040 - 12);
        assert_eq!(placed.area.height(), 500);
        assert_eq!(placed.area.center().x, 1012);
    }

    #[test]
    fn a_menu_keeps_away_from_the_corner() {
        let placed = SCREEN.place_menu(icon(1880, 1050), MENU);
        assert_eq!(placed.area.right, 1920 - 12);
    }

    #[test]
    fn a_menu_stays_clear_of_an_icon_above_the_taskbar() {
        let placed = SCREEN.place_menu(icon(1000, 900), MENU);
        assert_eq!(placed.area.bottom, 900 - 12);
    }

    #[test]
    fn a_menu_by_a_taskbar_at_the_top_opens_down() {
        let below_the_bar = Screen {
            work_area: ScreenRect {
                top: 40,
                ..SCREEN.work_area
            },
            ..SCREEN
        };

        let placed = below_the_bar.place_menu(icon(1000, 8), MENU);

        assert!(!placed.opens_upwards);
        assert_eq!(placed.area.top, 40 + 12);
    }

    #[test]
    fn a_menu_takes_the_larger_side_when_it_fits_on_neither() {
        let tall = Vec2::new(400.0, 900.0);
        let placed = SCREEN.place_menu(icon(300, 600), tall);

        assert!(placed.opens_upwards);
        assert_eq!(placed.area.top, 12);
        assert_eq!(placed.area.bottom, 600 - 12);
    }

    #[test]
    fn a_menu_never_leaves_the_display() {
        let narrow = Screen {
            work_area: ScreenRect {
                right: 300,
                ..SCREEN.work_area
            },
            ..SCREEN
        };

        let placed = narrow.place_menu(icon(250, 1000), MENU);

        assert_eq!(placed.area.left, 0);
        assert!(!SCREEN.work_area.contains(ScreenPoint { x: -1, y: 5 }));
    }

    #[test]
    fn a_notice_keeps_its_margin_at_every_scale() {
        let sharp = Screen {
            scale: 1.5,
            ..SCREEN
        };

        let placed = sharp.place_notice(Vec2::new(300.0, 70.0));

        assert_eq!(placed.area.right, 1920 - 18);
        assert_eq!(placed.area.bottom, 1040 - 18);
        assert_eq!(placed.area.width(), 450);
        assert_eq!(placed.area.height(), 105);
    }
}
