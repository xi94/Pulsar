//! Drawing with Vulkan, in the way that came with version 1.3: without render passes, and with the
//! shaders' data written straight into the commands.
//!
//! It goes the same way as the Direct3D renderer. One frame is drawn at a time, so everything that
//! frames are drawn with only exists once.

#![expect(
    unsafe_code,
    reason = "Vulkan is a C API, so every call into it is unsafe"
)]

#[cfg(test)]
mod capture;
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
use device::{Device, Instance};
use frame::{FrameData, FramePainter};
use memory::Image;
use pipelines::Pipelines;
use queue::Queue;
use surface::{Surface, format_for};

use crate::error::GraphicsError;
use crate::graphics::texture::{ImageData, TexelRect, TextureId};
use crate::render::backend::{Backend, SurfaceId, SurfaceTarget, TextureSlots};
use crate::render::frame::{Frame, FrameStatus};
use crate::render::plan::FrameSize;

/// A Vulkan device and the windows it draws into.
pub(crate) struct Vulkan {
    /// Waits for the card before anything else goes.
    queue: Queue,

    surfaces: HashMap<SurfaceId, Surface>,
    textures: TextureSlots<Image>,
    pipelines: Pipelines,
    data: FrameData,

    /// The pixel format of the main window, which every other one has to offer as well.
    format: vk::Format,

    device: Rc<Device>,
    instance: Rc<Instance>,
}

impl Vulkan {
    /// Starts a device that draws into `main`.
    ///
    /// # Errors
    ///
    /// Fails when no graphics card has a driver with Vulkan 1.3 or it cannot draw into the window.
    pub(crate) fn start(main: &SurfaceTarget) -> Result<Self, GraphicsError> {
        let instance = Instance::load()?;
        let window = instance.window_surface(&main.window)?;
        let device = Device::open(&window)?;
        let format = format_for(&window, &device)?;

        let main = Surface::open(&device, window, main, format)?;

        Ok(Self {
            queue: Queue::new(&device)?,
            surfaces: HashMap::from([(SurfaceId::MAIN, main)]),
            textures: TextureSlots::default(),
            pipelines: Pipelines::new(&device, format)?,
            data: FrameData::new(),
            format,
            device,
            instance,
        })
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

        self.data.upload(&self.device, frame)?;

        let commands = self.queue.begin()?;

        let mut painter = FramePainter {
            device: &self.device,
            commands: &commands,
            pipelines: &self.pipelines,
            textures: &self.textures,
            targets: &surface.targets,
            data: &mut self.data,
            size,
        };

        painter.paint(frame)?;
        surface.copy_frame_to(image, &commands, frame.clear_color);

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
        let opened = Surface::open(&self.device, window, target, self.format)?;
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

    fn max_texture_extent(&self) -> u32 {
        self.device.limits.max_image_dimension2_d
    }

    fn create_texture(&mut self, image: &ImageData) -> Result<TextureId, GraphicsError> {
        let texture = textures::upload(&self.device, &mut self.queue, image)?;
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

    #[cfg(test)]
    fn picture(&mut self, surface: SurfaceId) -> Result<Vec<[u8; 4]>, GraphicsError> {
        self.read_frame(surface)
    }
}
