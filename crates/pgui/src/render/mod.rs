//! The GPU renderer.
//!
//! It takes a finished draw list and puts it on screen. On Windows it talks to Direct3D 11 itself,
//! or to Vulkan or OpenGL if it is asked to. That keeps programs small and quick to start.
//! Everywhere else it goes through [wgpu](https://wgpu.rs), which draws with Metal on macOS and
//! with Vulkan or OpenGL on Linux.
//!
//! - Curves are tessellated and smoothed by 4× multisampling.
//! - Colours blend in gamma space on a surface without sRGB conversion, which is what design tools
//!   show.
//! - Frosted glass comes from a half-size blur chain. It is only built in frames that contain
//!   glass.

pub(crate) mod backend;
mod frame;
mod pacing;
pub(crate) mod plan;
pub(crate) mod renderer;

#[cfg(all(test, windows))]
mod comparison;
#[cfg(windows)]
mod direct3d;
#[cfg(windows)]
mod opengl;
#[cfg(windows)]
mod vulkan;
#[cfg(not(windows))]
mod wgpu_backend;

use crate::error::GraphicsError;
use crate::render::backend::Backend;

pub(crate) use backend::{SurfaceId, SurfaceTarget};
pub(crate) use frame::{Frame, FrameStatus};
pub(crate) use plan::{Backdrop, FrameSize};
pub use renderer::GraphicsApi;
pub(crate) use renderer::Renderer;

/// Shapes are smoothed with this many samples per pixel.
const MULTISAMPLES: u32 = 4;

/// The number of finished frames that may wait for the display. More would only add to the time
/// between a click and its effect on the screen.
const QUEUED_FRAMES: u32 = 1;

/// Starts the backend for `api` with `main` as its first window.
#[cfg(windows)]
fn start_backend(
    api: GraphicsApi,
    main: &SurfaceTarget,
) -> Result<Box<dyn Backend>, GraphicsError> {
    Ok(match api {
        GraphicsApi::Native => Box::new(direct3d::Direct3D::start(main)?),
        GraphicsApi::Vulkan => Box::new(vulkan::Vulkan::start(main)?),
        GraphicsApi::OpenGl => Box::new(opengl::OpenGl::start(main)?),
    })
}

/// Starts the backend for `api` with `main` as its first window.
#[cfg(not(windows))]
fn start_backend(
    api: GraphicsApi,
    main: &SurfaceTarget,
) -> Result<Box<dyn Backend>, GraphicsError> {
    Ok(Box::new(wgpu_backend::Wgpu::start(api, main)?))
}
