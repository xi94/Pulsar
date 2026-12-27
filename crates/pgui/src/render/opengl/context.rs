//! An OpenGL context and the windows it draws into, made with the functions Windows has for it.

use std::ffi::{CStr, c_int, c_void};

use windows::Win32::Foundation::{HMODULE, HWND, PROC};
use windows::Win32::Graphics::Gdi::{GetDC, HDC, ReleaseDC};
use windows::Win32::Graphics::OpenGL::{
    ChoosePixelFormat, GetPixelFormat, HGLRC, PFD_DOUBLEBUFFER, PFD_DRAW_TO_WINDOW, PFD_MAIN_PLANE,
    PFD_SUPPORT_OPENGL, PFD_TYPE_RGBA, PIXELFORMATDESCRIPTOR, SetPixelFormat, SwapBuffers,
    wglCreateContext, wglDeleteContext, wglGetProcAddress, wglMakeCurrent,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::core::{BOOL, Error as WindowsError, PCSTR, Result as WindowsResult, w};

use crate::error::GraphicsError;
use crate::platform::NativeHandle;

/// The version every function the renderer calls is part of.
const VERSION: (c_int, c_int) = (3, 3);

const CONTEXT_MAJOR_VERSION: c_int = 0x2091;
const CONTEXT_MINOR_VERSION: c_int = 0x2092;
const CONTEXT_PROFILE_MASK: c_int = 0x9126;
const CONTEXT_CORE_PROFILE: c_int = 0x0001;

type CreateContextAttribs = unsafe extern "system" fn(HDC, HGLRC, *const c_int) -> HGLRC;
type SwapInterval = unsafe extern "system" fn(c_int) -> BOOL;

/// The drawing surface of a window, released on drop.
pub(super) struct WindowSurface {
    window: HWND,
    handle: HDC,
}

impl WindowSurface {
    /// Gets `window` ready for OpenGL.
    pub(super) fn of(window: &NativeHandle) -> Result<Self, GraphicsError> {
        let window = window.win32().ok_or("the window has no handle")?;

        // SAFETY: The window is alive. An invalid one gives an empty handle.
        let handle = unsafe { GetDC(Some(window)) };
        if handle.is_invalid() {
            return Err(WindowsError::from_thread().into());
        }

        let surface = Self { window, handle };
        choose_pixel_format(surface.handle)?;

        Ok(surface)
    }

    /// Shows what was drawn.
    pub(super) fn present(&self) -> WindowsResult<()> {
        // SAFETY: The surface belongs to a living window.
        unsafe { SwapBuffers(self.handle) }
    }
}

impl Drop for WindowSurface {
    fn drop(&mut self) {
        // SAFETY: The handle is from this window and is not used after this.
        unsafe { ReleaseDC(Some(self.window), self.handle) };
    }
}

/// A context that is deleted together with everything that was created in it.
struct ContextHandle(HGLRC);

impl Drop for ContextHandle {
    fn drop(&mut self) {
        // SAFETY: The context belongs to this thread and is not used after this. If it is the
        // current one, it stops being that first.
        if let Err(error) = unsafe { wglDeleteContext(self.0) } {
            tracing::debug!(
                error = &error as &dyn std::error::Error,
                "an OpenGL context could not be deleted"
            );
        }
    }
}

/// The current OpenGL context of the thread that draws.
pub(super) struct GlContext {
    context: ContextHandle,
    library: HMODULE,

    /// Sets how many refreshes of the display the current window waits for. Not every driver has
    /// it.
    swap_interval: Option<SwapInterval>,
}

impl GlContext {
    /// Makes a context that draws on `surface` and makes it the current one.
    ///
    /// It has to be dropped before the surfaces it draws on.
    pub(super) fn new(surface: &WindowSurface) -> Result<Self, GraphicsError> {
        // SAFETY: The surface has a pixel format, and the attributes end with a zero.
        let context = unsafe {
            // Only a context of the old kind knows how to make one of a certain version.
            let old_context = ContextHandle(wglCreateContext(surface.handle)?);
            wglMakeCurrent(surface.handle, old_context.0)?;

            let create = driver_function(c"wglCreateContextAttribsARB")
                .ok_or("the driver only has an old version of OpenGL")?;

            let create = std::mem::transmute::<*const c_void, CreateContextAttribs>(create);

            let attributes = [
                CONTEXT_MAJOR_VERSION,
                VERSION.0,
                CONTEXT_MINOR_VERSION,
                VERSION.1,
                CONTEXT_PROFILE_MASK,
                CONTEXT_CORE_PROFILE,
                0,
            ];

            let context = create(surface.handle, HGLRC::default(), attributes.as_ptr());
            if context.is_invalid() {
                return Err(WindowsError::from_thread().into());
            }

            ContextHandle(context)
        };

        let mut context = Self {
            context,
            // SAFETY: The library is loaded for as long as the program runs, because it is linked
            // to it.
            library: unsafe { GetModuleHandleW(w!("opengl32.dll"))? },
            swap_interval: None,
        };

        context.draw_on(surface)?;

        context.swap_interval = driver_function(c"wglSwapIntervalEXT").map(|function| {
            // SAFETY: The function has this signature in every driver.
            unsafe { std::mem::transmute::<*const c_void, SwapInterval>(function) }
        });

        Ok(context)
    }

    /// Draws on `surface` from now on.
    pub(super) fn draw_on(&self, surface: &WindowSurface) -> WindowsResult<()> {
        // SAFETY: Every surface has the pixel format that the context was made for.
        unsafe { wglMakeCurrent(surface.handle, self.context.0) }
    }

    /// Sets whether the current window waits for the display with its next frame.
    pub(super) fn set_waits_for_display(&self, waits: bool) {
        if let Some(swap_interval) = self.swap_interval {
            // SAFETY: This context is current whenever the renderer draws.
            let _ = unsafe { swap_interval(c_int::from(waits)) };
        }
    }

    /// The address of an OpenGL function, or null if the driver does not have it.
    pub(super) fn function(&self, name: &CStr) -> *const c_void {
        // SAFETY: The library stays loaded, and the name ends with a zero.
        let from_library = || unsafe {
            GetProcAddress(self.library, PCSTR(name.as_ptr().cast()))
                .map_or(std::ptr::null(), |function| function as *const c_void)
        };

        driver_function(name).unwrap_or_else(from_library)
    }
}

/// Finds a function of the driver. The ones from OpenGL 1.1 are in the system's library instead.
fn driver_function(name: &CStr) -> Option<*const c_void> {
    // SAFETY: The name ends with a zero.
    let function: PROC = unsafe { wglGetProcAddress(PCSTR(name.as_ptr().cast())) };
    let address = function? as *const c_void;

    // Some drivers say no with a small number or -1 instead of null.
    let is_real = !matches!(address as isize, -1..=3);
    is_real.then_some(address)
}

fn choose_pixel_format(surface: HDC) -> WindowsResult<()> {
    let format = PIXELFORMATDESCRIPTOR {
        nSize: size_of::<PIXELFORMATDESCRIPTOR>() as u16,
        nVersion: 1,
        dwFlags: PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER,
        iPixelType: PFD_TYPE_RGBA,
        cColorBits: 32,
        cAlphaBits: 8,
        iLayerType: PFD_MAIN_PLANE.0 as u8,
        ..PIXELFORMATDESCRIPTOR::default()
    };

    // SAFETY: The surface is alive, and the format is only read during the calls.
    unsafe {
        // A window keeps its first pixel format for life.
        if GetPixelFormat(surface) != 0 {
            return Ok(());
        }

        let index = ChoosePixelFormat(surface, &raw const format);
        if index == 0 {
            return Err(WindowsError::from_thread());
        }

        SetPixelFormat(surface, index, &raw const format)
    }
}
