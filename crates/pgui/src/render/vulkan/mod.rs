//! Drawing with Vulkan, in the way that came with version 1.3: without render passes, and with the
//! shaders' data written straight into the commands.
//!
//! It goes the same way as the Direct3D renderer. One frame is drawn at a time, so everything that
//! frames are drawn with only exists once.

#![expect(
    unsafe_code,
    reason = "Vulkan is a C API, so every call into it is unsafe"
)]

mod commands;
mod device;
mod frame;
mod memory;
mod pipelines;
mod queue;
mod surface;
mod targets;
mod textures;

use std::collections::HashMap;
use std::rc::Rc;

use ash::prelude::VkResult;
use ash::vk;
use device::{Device, Instance, WindowSurface};
use frame::{FramePainter, Geometry};
use memory::{Image, List, Uniforms};
use pipelines::Pipelines;
use queue::Queue;
use surface::{Surface, format_for};

use crate::error::{Error, GraphicsError, Result};
use crate::graphics::draw_list::Vertex;
use crate::graphics::texture::{ImageData, TexelRect, TextureId};
use crate::render::backend::{Backend, SurfaceId, SurfaceTarget, TextureSlots};
use crate::render::plan::FrameSize;
use crate::render::renderer::{Frame, FrameStatus, RendererSettings};
use crate::weather::Particle;

/// A Vulkan device and the windows it draws into.
pub(crate) struct Vulkan {
    /// Waits for the card before anything else goes.
    queue: Queue,

    surfaces: HashMap<SurfaceId, Surface>,
    textures: TextureSlots<Image>,
    pipelines: Pipelines,

    vertices: List<Vertex>,
    indices: List<u32>,
    particles: List<Particle>,
    uniforms: Uniforms,

    /// The pixel format of the main window, which every other one has to offer as well.
    format: vk::Format,

    settings: RendererSettings,
    device: Rc<Device>,
    instance: Rc<Instance>,
}

impl Vulkan {
    /// Starts a device that draws into `main`.
    ///
    /// # Errors
    ///
    /// Fails when no graphics card has a driver with Vulkan 1.3 or it cannot draw into the window.
    pub(crate) fn start(
        main: &SurfaceTarget,
        settings: RendererSettings,
    ) -> Result<Self, GraphicsError> {
        let instance = Instance::load()?;
        let window = instance.window_surface(&main.window)?;
        let device = Device::open(&window)?;
        let format = format_for(&window, &device)?;

        let mut vulkan = Self {
            queue: Queue::new(&device)?,
            surfaces: HashMap::new(),
            textures: TextureSlots::default(),
            pipelines: Pipelines::new(&device, format)?,

            vertices: List::new(vk::BufferUsageFlags::VERTEX_BUFFER),
            indices: List::new(vk::BufferUsageFlags::INDEX_BUFFER),
            particles: List::new(vk::BufferUsageFlags::VERTEX_BUFFER),
            uniforms: Uniforms::new(),

            format,
            settings,
            device,
            instance,
        };

        let main = vulkan.surface_of(window, main)?;
        vulkan.surfaces.insert(SurfaceId::MAIN, main);

        Ok(vulkan)
    }

    fn surface_of(
        &self,
        window: WindowSurface,
        target: &SurfaceTarget,
    ) -> Result<Surface, GraphicsError> {
        Surface::open(
            &self.device,
            window,
            target.size,
            self.format,
            self.settings,
            target.is_transparent,
        )
    }

    fn draw(
        &mut self,
        surface: SurfaceId,
        frame: &Frame<'_>,
        size: FrameSize,
        waits_for_display: bool,
    ) -> VkResult<FrameStatus> {
        // The card may still read the lists of the frame before.
        self.queue.finish()?;

        let Some(surface) = self.surfaces.get_mut(&surface) else {
            return Ok(FrameStatus::Skipped);
        };

        let Some(image) = surface.image()? else {
            return Ok(FrameStatus::Skipped);
        };

        if !frame.only_weather_moved {
            self.vertices
                .write(&self.device, frame.draw_list.vertices())?;

            self.indices
                .write(&self.device, frame.draw_list.indices())?;
        }

        if let Some((_, particles)) = frame.weather {
            self.particles.write(&self.device, particles)?;
        }

        self.uniforms.clear();

        let behind = surface.clear_color(frame.clear_color);
        let commands = self.queue.begin()?;

        let mut painter = FramePainter {
            device: &self.device,
            commands: &commands,
            pipelines: &self.pipelines,
            textures: &self.textures,
            targets: &surface.targets,
            uniforms: &mut self.uniforms,
            geometry: Geometry {
                vertices: self.vertices.buffer(),
                indices: self.indices.buffer(),
                particles: self.particles.buffer(),
            },
            size,
        };

        painter.paint(frame, behind)?;
        surface.copy_frame_to(image, &commands, behind);

        self.queue.submit(commands, Some(image.finished))?;
        surface.present(image, waits_for_display)
    }
}

impl Backend for Vulkan {
    fn adapter_name(&self) -> &str {
        &self.device.name
    }

    fn open_surface(
        &mut self,
        surface: SurfaceId,
        target: &SurfaceTarget,
    ) -> Result<(), GraphicsError> {
        let window = self.instance.window_surface(&target.window)?;
        let opened = self.surface_of(window, target)?;
        self.surfaces.insert(surface, opened);

        Ok(())
    }

    fn close_surface(&mut self, surface: SurfaceId) {
        self.device.wait_until_idle();
        self.surfaces.remove(&surface);
    }

    fn resize(&mut self, surface: SurfaceId, size: FrameSize) -> Result<(), GraphicsError> {
        if let Some(surface) = self.surfaces.get_mut(&surface) {
            surface.resize(&mut self.queue, size)?;
        }

        Ok(())
    }

    fn render(
        &mut self,
        surface: SurfaceId,
        frame: &Frame<'_>,
        size: FrameSize,
        waits_for_display: bool,
    ) -> Result<FrameStatus, GraphicsError> {
        Ok(self.draw(surface, frame, size, waits_for_display)?)
    }

    fn create_texture(&mut self, image: &ImageData) -> Result<TextureId> {
        let max_extent = self.device.limits.max_image_dimension2_d;
        if image.width > max_extent || image.height > max_extent {
            return Err(Error::TextureTooLarge {
                width: image.width,
                height: image.height,
            });
        }

        let texture = textures::upload(&self.device, &mut self.queue, image)
            .map_err(|error| Error::CreateTexture(error.into()))?;

        Ok(self.textures.insert(texture))
    }

    fn update_texture(&mut self, id: TextureId, region: TexelRect, pixels: &[u8]) {
        let Some(texture) = self.textures.get(id) else {
            return;
        };

        let updated = textures::update(&self.device, &mut self.queue, texture, region, pixels);
        if let Err(error) = updated {
            tracing::warn!(%error, "a texture could not be updated");
        }
    }

    fn destroy_texture(&mut self, id: TextureId) {
        if let Some(texture) = self.textures.remove(id) {
            self.queue.release(texture);
        }
    }
}
