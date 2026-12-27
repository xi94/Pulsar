//! The renderer: puts a [`DrawList`](crate::DrawList) on the window through one of the system's graphics
//! APIs.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::time::{Duration, Instant};

use crate::Choice;
use crate::error::{Error, Result};
use crate::graphics::texture::{ImageData, TexelRect, Texture, TextureHost, TextureId};
use crate::render::backend::{Backend, SurfaceId, SurfaceTarget};
use crate::render::frame::{Frame, FrameStatus};
use crate::render::pacing::Pacing;
use crate::render::plan::FrameSize;

/// A device that is lost sooner than this after its start will most likely be lost again.
const RELIABLE_AFTER: Duration = Duration::from_secs(10);

/// The graphics API that draws the window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum GraphicsApi {
    /// The system's own API: Direct3D 11 on Windows, Metal on macOS, Vulkan on Linux.
    #[default]
    Native,

    /// Vulkan, which needs a driver with version 1.3. Only Windows offers it as a choice of its own.
    Vulkan,

    /// OpenGL, for drivers that have trouble with the native one. macOS has no choice but its own.
    OpenGl,
}

impl Choice for GraphicsApi {
    const ALL: &'static [Self] = if cfg!(windows) {
        &[Self::Native, Self::Vulkan, Self::OpenGl]
    } else if cfg!(target_os = "macos") {
        &[Self::Native]
    } else {
        &[Self::Native, Self::OpenGl]
    };

    fn id(self) -> &'static str {
        match self {
            Self::Native => "native",
            Self::Vulkan => "vulkan",
            Self::OpenGl => "opengl",
        }
    }

    fn label(self) -> &'static str {
        self.name()
    }
}

impl GraphicsApi {
    /// The API's name on this system.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Native if cfg!(windows) => "Direct3D 11",
            Self::Native if cfg!(target_os = "macos") => "Metal",
            Self::Native | Self::Vulkan => "Vulkan",
            Self::OpenGl => "OpenGL",
        }
    }

    /// Every API that can take over when this one does not start, in the order to try them.
    fn fallbacks(self) -> impl Iterator<Item = Self> {
        Self::ALL.iter().copied().filter(move |&api| api != self)
    }

    /// Every API in the order to start them in when this one is preferred. The `unreliable` ones
    /// come last.
    fn start_order(self, unreliable: &HashSet<Self>) -> Vec<Self> {
        let mut order: Vec<_> = std::iter::once(self).chain(self.fallbacks()).collect();
        order.sort_by_key(|api| unreliable.contains(api));
        order
    }
}

/// Draws the application's windows. Which graphics API does it is decided when it starts.
///
/// All windows share one device, so a texture that was uploaded once can be drawn in any of them.
pub(crate) struct Renderer {
    /// Empty once the graphics device was lost, until [`restart`](Renderer::restart).
    backend: Option<Box<dyn Backend>>,

    /// The API to try first. The others are tried if it fails.
    preferred_api: GraphicsApi,

    /// The API that is in use.
    api: GraphicsApi,

    started_at: Instant,

    /// The APIs that started, but lost their device right after.
    unreliable: HashSet<GraphicsApi>,

    surfaces: HashMap<SurfaceId, SurfaceTarget>,
    next_surface: u32,

    /// The windows that the backend still has images of the old size for.
    resized: HashSet<SurfaceId>,

    /// The window whose geometry the backend holds. A frame with only new weather draws it again.
    has_geometry_of: Option<SurfaceId>,
    pacing: Pacing,
}

impl fmt::Debug for Renderer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Renderer")
            .field("api", &self.api)
            .field("adapter", &self.adapter_name())
            .field("surfaces", &self.surfaces)
            .finish_non_exhaustive()
    }
}

impl Renderer {
    /// Starts the renderer for `main`, trying `preferred_api` first and the others if it fails.
    ///
    /// # Errors
    ///
    /// Fails when no API can draw into the window.
    pub(crate) fn new(main: SurfaceTarget, preferred_api: GraphicsApi) -> Result<Self> {
        let mut renderer = Self::unstarted(preferred_api);
        renderer.surfaces.insert(SurfaceId::MAIN, main);
        renderer.restart()?;

        Ok(renderer)
    }

    fn unstarted(preferred_api: GraphicsApi) -> Self {
        Self {
            backend: None,
            preferred_api,
            api: preferred_api,
            started_at: Instant::now(),
            unreliable: HashSet::new(),
            surfaces: HashMap::new(),
            next_surface: SurfaceId::MAIN.0 + 1,
            resized: HashSet::new(),
            has_geometry_of: None,
            pacing: Pacing::default(),
        }
    }

    /// Starts again after the graphics device was lost. Every texture has to be uploaded anew, and
    /// every window except the main one has to be closed first. An API that keeps losing its device
    /// makes way for another one.
    ///
    /// # Errors
    ///
    /// Fails when no API can draw into the window. It can be tried again later.
    pub(crate) fn restart(&mut self) -> Result<()> {
        // A window can only have one device at a time, so the old one has to go first.
        self.backend = None;
        self.has_geometry_of = None;

        let mut started = Err(Error::NoGraphicsDevice);
        for api in self.preferred_api.start_order(&self.unreliable) {
            started = self.start(api);

            let Err(error) = &started else {
                break;
            };

            tracing::warn!(
                error = error as &dyn std::error::Error,
                "a graphics system could not start"
            );
        }

        started
    }

    fn start(&mut self, api: GraphicsApi) -> Result<()> {
        let main = &self.surfaces[&SurfaceId::MAIN];
        let backend = super::start_backend(api, main).map_err(|source| Error::StartGraphics {
            api: api.name(),
            source,
        })?;

        tracing::info!(
            api = api.name(),
            adapter = backend.adapter_name(),
            "graphics started"
        );

        self.backend = Some(backend);
        self.api = api;
        self.started_at = Instant::now();
        self.resized.clear();

        Ok(())
    }

    fn adapter_name(&self) -> &str {
        self.backend
            .as_ref()
            .map_or("no device", |backend| backend.adapter_name())
    }

    /// The API that is in use, which is not the preferred one if that did not start.
    pub(crate) fn api(&self) -> GraphicsApi {
        self.api
    }

    /// A short description of the GPU and API, for diagnostics.
    pub(crate) fn description(&self) -> String {
        format!("{} via {}", self.adapter_name(), self.api.name())
    }

    /// Whether the graphics device has been lost and the renderer must be restarted.
    pub(crate) fn is_device_lost(&self) -> bool {
        self.backend.is_none()
    }

    /// Whether transparent windows are handed straight to the system's compositor, and have to be
    /// created for that.
    pub(crate) fn composites_transparent_windows(&self) -> bool {
        cfg!(windows) && self.api == GraphicsApi::Native
    }

    /// Draws into another window from now on.
    ///
    /// # Errors
    ///
    /// Fails when the graphics API cannot draw into the window, or there is no device right now.
    pub(crate) fn open_surface(&mut self, target: SurfaceTarget) -> Result<SurfaceId> {
        let backend = self.backend.as_mut().ok_or(Error::NoGraphicsDevice)?;
        let surface = SurfaceId(self.next_surface);

        backend
            .open_surface(surface, &target)
            .map_err(|source| Error::StartGraphics {
                api: self.api.name(),
                source,
            })?;

        self.next_surface += 1;
        self.surfaces.insert(surface, target);
        Ok(surface)
    }

    /// Stops drawing into a window, before it closes.
    pub(crate) fn close_surface(&mut self, surface: SurfaceId) {
        self.surfaces.remove(&surface);
        self.resized.remove(&surface);
        self.pacing.forget(surface);

        if let Some(backend) = &mut self.backend {
            backend.close_surface(surface);
        }
    }

    /// Adapts to a new window size or display scale with the next frame.
    ///
    /// New images start out black, so the window keeps its old picture until there is a new one to
    /// show. That can take a while when the size changes faster than frames are drawn.
    pub(crate) fn resize(&mut self, surface: SurfaceId, size: FrameSize) {
        let Some(target) = self.surfaces.get_mut(&surface) else {
            return;
        };

        let has_new_pixels = (size.physical_width, size.physical_height)
            != (target.size.physical_width, target.size.physical_height);

        target.size = size;

        if has_new_pixels {
            self.resized.insert(surface);
        }
    }

    /// Draws a frame into a window and presents it.
    ///
    /// A frame that cannot be drawn right now, because the window is minimised, covered or being
    /// resized, is skipped without an error.
    ///
    /// # Errors
    ///
    /// Fails with [`Error::DeviceLost`] when the graphics device went away. The renderer has to be
    /// restarted then.
    pub(crate) fn render(&mut self, surface: SurfaceId, frame: &Frame<'_>) -> Result<FrameStatus> {
        let (Some(backend), Some(target)) = (&mut self.backend, self.surfaces.get(&surface)) else {
            return Ok(FrameStatus::Skipped);
        };

        let has_nothing_to_show = frame.draw_list.commands().is_empty() && !target.is_transparent;
        if target.size.is_empty() || has_nothing_to_show {
            return Ok(FrameStatus::Skipped);
        }

        let has_geometry = self.has_geometry_of == Some(surface);
        let frame = Frame {
            only_weather_moved: frame.only_weather_moved && has_geometry,
            ..frame.for_window(target.is_transparent)
        };

        let is_resized = self.resized.remove(&surface);
        let ready = if is_resized {
            backend.resize(surface, target.size)
        } else {
            Ok(())
        };

        // The next size may be there already, and a window that waits falls behind the mouse.
        let waits = !is_resized && self.pacing.has_to_wait(surface);
        let result = ready.and_then(|()| backend.render(surface, &frame, target.size, waits));

        // A skipped frame may not have got as far as uploading its geometry.
        let was_presented = matches!(result, Ok(FrameStatus::Presented));
        self.has_geometry_of = (was_presented || frame.only_weather_moved).then_some(surface);

        if was_presented {
            let open = self.surfaces.keys().copied();
            self.pacing.presented(surface, waits, open);
        }

        if result.is_err() {
            self.backend = None;

            if self.started_at.elapsed() < RELIABLE_AFTER {
                self.unreliable.insert(self.api);
            }
        }

        result.map_err(Error::DeviceLost)
    }

    /// The pixels of the last frame in a window, from the top left on.
    #[cfg(all(test, windows))]
    pub(super) fn picture(&mut self, surface: SurfaceId) -> Result<Vec<[u8; 4]>> {
        let backend = self.backend.as_mut().ok_or(Error::NoGraphicsDevice)?;
        backend.picture(surface).map_err(Error::DeviceLost)
    }
}

impl TextureHost for Renderer {
    fn create_texture(&mut self, image: &ImageData) -> Result<Texture> {
        let (width, height) = (image.width, image.height);
        let expected_bytes = width as usize * height as usize * 4;
        if expected_bytes == 0 || image.pixels.len() != expected_bytes {
            return Err(Error::TextureSizeMismatch);
        }

        let backend = self.backend.as_mut().ok_or(Error::NoGraphicsDevice)?;
        if width.max(height) > backend.max_texture_extent() {
            return Err(Error::TextureTooLarge { width, height });
        }

        let id = backend
            .create_texture(image)
            .map_err(Error::CreateTexture)?;

        Ok(Texture { id, width, height })
    }

    fn update_texture(&mut self, id: TextureId, region: TexelRect, pixels: &[u8]) {
        debug_assert_eq!(
            pixels.len(),
            region.width as usize * region.height as usize * 4,
            "pixel data must match the region"
        );

        if let Some(backend) = &mut self.backend {
            backend.update_texture(id, region, pixels);
        }
    }

    fn destroy_texture(&mut self, id: TextureId) {
        if let Some(backend) = &mut self.backend {
            backend.destroy_texture(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::GraphicsError;

    /// The largest image that a [`SmallCard`] takes.
    const EXTENT: u32 = 8;

    /// A graphics card with next to no memory, which can't draw at all.
    struct SmallCard;

    impl Backend for SmallCard {
        fn adapter_name(&self) -> &'static str {
            "a small card"
        }

        fn open_surface(&mut self, _: SurfaceId, _: &SurfaceTarget) -> Result<(), GraphicsError> {
            Ok(())
        }

        fn close_surface(&mut self, _: SurfaceId) {}

        fn resize(&mut self, _: SurfaceId, _: FrameSize) -> Result<(), GraphicsError> {
            Ok(())
        }

        fn render(
            &mut self,
            _: SurfaceId,
            _: &Frame<'_>,
            _: FrameSize,
            _: bool,
        ) -> Result<FrameStatus, GraphicsError> {
            Ok(FrameStatus::Skipped)
        }

        fn max_texture_extent(&self) -> u32 {
            EXTENT
        }

        fn create_texture(&mut self, _: &ImageData) -> Result<TextureId, GraphicsError> {
            Ok(TextureId::from_raw(0))
        }

        fn update_texture(&mut self, _: TextureId, _: TexelRect, _: &[u8]) {}

        fn destroy_texture(&mut self, _: TextureId) {}

        #[cfg(windows)]
        fn picture(&mut self, _: SurfaceId) -> Result<Vec<[u8; 4]>, GraphicsError> {
            Ok(Vec::new())
        }
    }

    #[test]
    fn images_that_the_card_can_not_hold_are_refused() {
        let mut renderer = Renderer::unstarted(GraphicsApi::Native);
        renderer.backend = Some(Box::new(SmallCard));

        let mut upload = |width: u32, height: u32| {
            let pixels = vec![0; (width * height) as usize * 4];
            renderer.create_texture(&ImageData::new(width, height, pixels))
        };

        assert!(upload(EXTENT, EXTENT).is_ok());

        for (width, height) in [(EXTENT + 1, 1), (1, EXTENT + 1)] {
            let refused = upload(width, height);
            assert!(matches!(refused, Err(Error::TextureTooLarge { .. })));
        }
    }

    #[test]
    fn only_macos_leaves_no_choice() {
        let has_choice = GraphicsApi::ALL.len() > 1;
        assert_eq!(has_choice, !cfg!(target_os = "macos"));
    }

    #[test]
    fn an_api_that_keeps_failing_makes_way_for_the_others() {
        let preferred = *GraphicsApi::ALL.last().expect("every system has an API");
        let order = preferred.start_order(&HashSet::new());
        assert_eq!(order.first(), Some(&preferred));
        assert_eq!(order.len(), GraphicsApi::ALL.len());

        let order = preferred.start_order(&HashSet::from([preferred]));
        assert_eq!(order.first(), Some(&GraphicsApi::Native));
        assert_eq!(order.last(), Some(&preferred));
    }
}
