//! A small window in the corner of the screen that shows what a hidden client looks like.
//!
//! It is a tool for finding out why a login fails. It never takes the keyboard, closes by itself,
//! and nothing ever waits for it.

use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BLACK_BRUSH, BeginPaint, BitBlt, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS,
    CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreateSolidBrush, DEFAULT_CHARSET,
    DT_END_ELLIPSIS, DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, EndPaint,
    FillRect, GetDC, GetStockObject, HALFTONE, HBITMAP, HBRUSH, HDC, HGDIOBJ, InvalidateRect,
    OUT_DEFAULT_PRECIS, PAINTSTRUCT, ReleaseDC, SRCCOPY, SelectObject, SetBkMode, SetBrushOrgEx,
    SetStretchBltMode, SetTextColor, StretchBlt, TRANSPARENT,
};
use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::WindowsAndMessaging::{
    CREATESTRUCTW, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWLP_USERDATA,
    GetClientRect, GetMessageW, GetWindowLongPtrW, IDC_ARROW, IsHungAppWindow, LoadCursorW,
    MA_NOACTIVATE, MSG, PW_RENDERFULLCONTENT, PostQuitMessage, RegisterClassW, SPI_GETWORKAREA,
    SW_SHOWNOACTIVATE, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SetTimer, SetWindowLongPtrW,
    ShowWindow, SystemParametersInfoW, WM_DESTROY, WM_ERASEBKGND, WM_MOUSEACTIVATE, WM_NCCREATE,
    WM_PAINT, WM_TIMER, WNDCLASSW, WS_BORDER, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP,
};
use windows::core::{PCWSTR, w};

use super::window;

const CLASS: PCWSTR = w!("RiotClientLiveView");
const TITLE: PCWSTR = w!("Live view of the hidden Riot Client");
const FONT: PCWSTR = w!("Segoe UI");

const WIDTH: i32 = 660;
const STATUS_HEIGHT: i32 = 48;
const MARGIN: i32 = 16;
const INSET: i32 = 10;

/// How large the client usually is, for while it has no window yet.
const USUAL_CLIENT_SIZE: (i32, i32) = (1552, 872);

const REFRESH_MS: u32 = 100;

/// How long the last picture stays after the login has ended.
const LINGER: Duration = Duration::from_secs(3);

const STATUS_BACKGROUND: COLORREF = rgb(22, 22, 28);
const STATUS_COLOR: COLORREF = rgb(245, 245, 245);
const DETAIL_COLOR: COLORREF = rgb(160, 195, 255);
const WAITING_COLOR: COLORREF = rgb(200, 200, 200);

const NORMAL: i32 = 400;
const SEMIBOLD: i32 = 600;

/// What the live view shows besides the picture. The login fills it in from its own threads.
#[derive(Debug)]
pub(super) struct LiveView {
    opened: Instant,
    status: Mutex<String>,
    closes_at: Mutex<Option<Instant>>,
    times_given_back: AtomicU32,
}

impl LiveView {
    /// Opens the window on a thread of its own.
    pub(super) fn open() -> Arc<Self> {
        let live_view = Arc::new(Self {
            opened: Instant::now(),
            status: Mutex::default(),
            closes_at: Mutex::default(),
            times_given_back: AtomicU32::new(0),
        });

        let shown = Arc::clone(&live_view);
        let thread = thread::Builder::new()
            .name("riot client live view".to_owned())
            .spawn(move || {
                if let Err(error) = run_window(shown) {
                    tracing::warn!(%error, "the live view could not be shown");
                }
            });

        if let Err(error) = thread {
            tracing::warn!(%error, "could not start a thread for the live view");
        }

        live_view
    }

    pub(super) fn set_status(&self, status: &str) {
        status.clone_into(&mut lock(&self.status));
    }

    /// Counts that the client came to the front and was sent back.
    pub(super) fn count_front_given_back(&self) {
        self.times_given_back.fetch_add(1, Ordering::Relaxed);
    }

    /// Closes the window once there was time to read what it says.
    pub(super) fn close_soon(&self) {
        *lock(&self.closes_at) = Some(Instant::now() + LINGER);
    }

    pub(super) fn close_now(&self) {
        *lock(&self.closes_at) = Some(Instant::now());
    }

    fn is_over(&self) -> bool {
        lock(&self.closes_at).is_some_and(|closes_at| Instant::now() >= closes_at)
    }

    fn details(&self) -> String {
        let times = self.times_given_back.load(Ordering::Relaxed);
        let plural = if times == 1 { "" } else { "s" };
        let seconds = self.opened.elapsed().as_secs_f32();

        format!("Focus taken and given back {times} time{plural}   |   {seconds:.1}s")
    }
}

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

// ---- The window -------------------------------------------------------------------------------

/// What belongs to the open window. Only its thread uses it.
struct Mirror {
    live_view: Arc<LiveView>,
    picture: Option<Picture>,
}

fn run_window(live_view: Arc<LiveView>) -> windows::core::Result<()> {
    let mut mirror = Mirror {
        live_view,
        picture: None,
    };

    let bounds = bounds_in_corner();

    // SAFETY: The texts are constants, and `mirror` stays in place until the window is gone, which
    // is when the messages end.
    unsafe {
        let program = GetModuleHandleW(None)?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(on_message),
            hInstance: program.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: CLASS,
            ..Default::default()
        };

        // Every login after the first finds the class registered already, which is fine.
        RegisterClassW(&raw const class);

        let window = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            CLASS,
            TITLE,
            WS_POPUP | WS_BORDER,
            bounds.left,
            bounds.top,
            bounds.right - bounds.left,
            bounds.bottom - bounds.top,
            None,
            None,
            Some(program.into()),
            Some((&raw mut mirror).cast::<c_void>()),
        )?;

        SetTimer(Some(window), 1, REFRESH_MS, None);
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);

        let mut message = MSG::default();
        while GetMessageW(&raw mut message, None, 0, 0).0 > 0 {
            DispatchMessageW(&raw const message);
        }
    }

    Ok(())
}

unsafe extern "system" fn on_message(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    /// Tells Windows that the message was taken care of.
    const HANDLED: LRESULT = LRESULT(0);
    const BACKGROUND_DRAWN: LRESULT = LRESULT(1);

    // SAFETY: The window was made with a pointer to its mirror, which outlives it. It is null for
    // the few messages before the pointer is stored, and only this thread ever uses it.
    unsafe {
        if message == WM_NCCREATE {
            let created = &*(lparam.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(window, GWLP_USERDATA, created.lpCreateParams as isize);
        }

        let mirror = GetWindowLongPtrW(window, GWLP_USERDATA) as *mut Mirror;

        match message {
            WM_TIMER if !mirror.is_null() => {
                if (*mirror).live_view.is_over() {
                    let _ = DestroyWindow(window);
                } else {
                    if let Some(picture) = Picture::of_client() {
                        (*mirror).picture = Some(picture);
                    }

                    let _ = InvalidateRect(Some(window), None, false);
                }

                HANDLED
            }

            WM_PAINT => {
                let mut painting = PAINTSTRUCT::default();
                let target = BeginPaint(window, &raw mut painting);
                if !mirror.is_null() {
                    (*mirror).paint(window, target);
                }

                let _ = EndPaint(window, &raw const painting);
                HANDLED
            }

            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_ERASEBKGND => BACKGROUND_DRAWN,

            WM_DESTROY => {
                PostQuitMessage(0);
                HANDLED
            }

            _ => DefWindowProcW(window, message, wparam, lparam),
        }
    }
}

/// Where the window goes, in the shape of the client's own.
fn bounds_in_corner() -> RECT {
    let (client_width, client_height) = window::main_of_client()
        .filter(|client| !client.is_minimized())
        .and_then(window::Window::bounds)
        .map(size_of_rect)
        .filter(|&(width, height)| width > 0 && height > 0)
        .unwrap_or(USUAL_CLIENT_SIZE);

    let width = scaled(WIDTH);
    let height = width * client_height / client_width + scaled(STATUS_HEIGHT);
    let margin = scaled(MARGIN);

    let mut free = RECT::default();
    // SAFETY: This asks for the desktop without the taskbar, which is written as a `RECT`.
    let _ = unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some((&raw mut free).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };

    RECT {
        left: free.right - width - margin,
        top: free.bottom - height - margin,
        right: free.right - margin,
        bottom: free.bottom - margin,
    }
}

fn size_of_rect(rect: RECT) -> (i32, i32) {
    (rect.right - rect.left, rect.bottom - rect.top)
}

fn scaled(length: i32) -> i32 {
    const NORMAL_DPI: i32 = 96;

    // SAFETY: Takes nothing and returns a number.
    length * unsafe { GetDpiForSystem() } as i32 / NORMAL_DPI
}

const fn rgb(red: u8, green: u8, blue: u8) -> COLORREF {
    COLORREF(u32::from_le_bytes([red, green, blue, 0]))
}

// ---- Drawing ----------------------------------------------------------------------------------

impl Mirror {
    fn paint(&self, window: HWND, target: HDC) {
        let mut area = RECT::default();
        // SAFETY: `area` is written before the call returns.
        let _ = unsafe { GetClientRect(window, &raw mut area) };

        let status_height = scaled(STATUS_HEIGHT);
        let inset = scaled(INSET);
        let line = |top: i32, bottom: i32| RECT {
            left: inset,
            top,
            right: area.right - inset,
            bottom,
        };

        // Everything is drawn out of sight first, so that nothing flickers.
        let canvas = Canvas::like(target, area.right, area.bottom);
        canvas.fill_black(area);

        let below_status = RECT {
            top: status_height,
            ..area
        };

        match &self.picture {
            Some(picture) => picture.draw(&canvas, below_status),
            None => canvas.text(
                "Waiting for the Riot Client's window...",
                line(status_height, area.bottom),
                13,
                NORMAL,
                WAITING_COLOR,
            ),
        }

        let status_area = RECT {
            bottom: status_height,
            ..area
        };

        canvas.fill(status_area, STATUS_BACKGROUND);
        canvas.text(
            &lock(&self.live_view.status),
            line(scaled(4), scaled(25)),
            15,
            SEMIBOLD,
            STATUS_COLOR,
        );

        canvas.text(
            &self.live_view.details(),
            line(scaled(25), scaled(45)),
            13,
            NORMAL,
            DETAIL_COLOR,
        );

        canvas.copy_to(target);
    }
}

/// Something to draw on that isn't on the screen.
struct Canvas {
    context: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    size: (i32, i32),
}

impl Canvas {
    fn like(target: HDC, width: i32, height: i32) -> Self {
        // SAFETY: Both objects are new, and `drop` deletes them.
        unsafe {
            let context = CreateCompatibleDC(Some(target));
            let bitmap = CreateCompatibleBitmap(target, width, height);
            let previous = SelectObject(context, bitmap.into());
            SetBkMode(context, TRANSPARENT);

            Self {
                context,
                bitmap,
                previous,
                size: (width, height),
            }
        }
    }

    fn fill_black(&self, area: RECT) {
        // SAFETY: The brush belongs to Windows and is never deleted.
        unsafe {
            FillRect(
                self.context,
                &raw const area,
                HBRUSH(GetStockObject(BLACK_BRUSH).0),
            )
        };
    }

    fn fill(&self, area: RECT, color: COLORREF) {
        // SAFETY: The brush is only used here, and deleted right after.
        unsafe {
            let brush = CreateSolidBrush(color);
            FillRect(self.context, &raw const area, brush);
            let _ = DeleteObject(brush.into());
        }
    }

    /// Writes one line, which ends in dots if it is too long.
    fn text(&self, text: &str, mut area: RECT, size: i32, weight: i32, color: COLORREF) {
        let mut text: Vec<u16> = text.encode_utf16().collect();

        // SAFETY: The font is only used here, and deleted once the old one is back.
        unsafe {
            let font = CreateFontW(
                -scaled(size),
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                0,
                FONT,
            );

            let previous = SelectObject(self.context, font.into());

            SetTextColor(self.context, color);
            DrawTextW(
                self.context,
                &mut text,
                &raw mut area,
                DT_SINGLELINE | DT_END_ELLIPSIS | DT_VCENTER,
            );

            SelectObject(self.context, previous);
            let _ = DeleteObject(font.into());
        }
    }

    fn copy_to(&self, target: HDC) {
        let (width, height) = self.size;
        // SAFETY: Both are alive and at least this large.
        let _ = unsafe {
            BitBlt(
                target,
                0,
                0,
                width,
                height,
                Some(self.context),
                0,
                0,
                SRCCOPY,
            )
        };
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: Both were made in `like`, and the bitmap is out of use once the old one is back.
        unsafe {
            SelectObject(self.context, self.previous);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.context);
        }
    }
}

/// What the client looked like a moment ago.
struct Picture(Canvas);

impl Picture {
    /// Takes a picture of the client, unless it has no window or is too busy for it.
    fn of_client() -> Option<Self> {
        let client = window::main_of_client().filter(|client| !client.is_minimized())?;
        // SAFETY: Works with windows that are gone, too.
        if unsafe { IsHungAppWindow(client.handle()) }.as_bool() {
            return None;
        }

        let (width, height) = size_of_rect(client.bounds()?);
        if width <= 0 || height <= 0 {
            return None;
        }

        // SAFETY: The screen's context is given back once the canvas is made after it.
        let canvas = unsafe {
            let screen = GetDC(None);
            let canvas = Canvas::like(screen, width, height);
            ReleaseDC(None, screen);
            canvas
        };

        // SAFETY: The canvas is as large as the window.
        let is_printed = unsafe {
            PrintWindow(
                client.handle(),
                canvas.context,
                PRINT_WINDOW_FLAGS(PW_RENDERFULLCONTENT),
            )
        };

        is_printed.as_bool().then_some(Self(canvas))
    }

    fn draw(&self, canvas: &Canvas, area: RECT) {
        let (width, height) = self.0.size;

        // SAFETY: Both are alive, and the areas lie within them.
        unsafe {
            SetStretchBltMode(canvas.context, HALFTONE);
            // The mode for smooth pictures asks for this.
            let _ = SetBrushOrgEx(canvas.context, 0, 0, None);
            let _ = StretchBlt(
                canvas.context,
                area.left,
                area.top,
                area.right - area.left,
                area.bottom - area.top,
                Some(self.0.context),
                0,
                0,
                width,
                height,
                SRCCOPY,
            );
        }
    }
}
