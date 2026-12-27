//! Drawing through wgpu, which speaks Metal, Vulkan and OpenGL.
//!
//! It goes the same way as the Direct3D renderer. wgpu takes the values for all draws of a frame at
//! once, so they are collected before the first one.

mod buffers;
mod device;
mod frame;
mod pipelines;
mod surface;
mod targets;
mod textures;

use std::collections::HashMap;

use device::Device;
use frame::{FrameData, FramePainter};
use pipelines::Pipelines;
use surface::Surface;
use textures::Texture;

use crate::error::GraphicsError;
use crate::graphics::texture::{ImageData, TexelRect, TextureId};
use crate::render::backend::{Backend, SurfaceId, SurfaceTarget, TextureSlots};
use crate::render::frame::{Frame, FrameStatus};
use crate::render::plan::FrameSize;
use crate::render::renderer::GraphicsApi;

/// A wgpu device and the windows it draws into.
pub(crate) struct Wgpu {
    surfaces: HashMap<SurfaceId, Surface>,
    textures: TextureSlots<Texture>,

    /// Stands in where a shader reads no image.
    no_image: Texture,

    pipelines: Pipelines,
    data: FrameData,

    /// The pixel format of the main window, which every other one has to offer as well.
    format: wgpu::TextureFormat,

    device: Device,
}

impl Wgpu {
    /// Starts a device that draws into `main`.
    ///
    /// # Errors
    ///
    /// Fails when no driver for `api` can draw into the window.
    pub(crate) fn start(api: GraphicsApi, main: &SurfaceTarget) -> Result<Self, GraphicsError> {
        let (device, window) = Device::open(api, &main.window)?;

        let format = surface::format_for(&window, &device)?;
        let pipelines = Pipelines::new(&device, format.remove_srgb_suffix());
        let layout = &pipelines.layouts.texture;

        let white = ImageData::new(1, 1, vec![u8::MAX; 4]);
        let main = Surface::open(&device, layout, window, main, format)?;

        let wgpu = Self {
            surfaces: HashMap::from([(SurfaceId::MAIN, main)]),
            textures: TextureSlots::default(),
            no_image: Texture::upload(&device, layout, &white),
            data: FrameData::new(&device, &pipelines),
            pipelines,
            format,
            device,
        };

        wgpu.device.check()?;
        Ok(wgpu)
    }
}

impl Backend for Wgpu {
    fn adapter_name(&self) -> &str {
        &self.device.name
    }

    fn open_surface(
        &mut self,
        surface: SurfaceId,
        target: &SurfaceTarget,
    ) -> Result<(), GraphicsError> {
        let window = self.device.window_surface(&target.window)?;
        let layout = &self.pipelines.layouts.texture;

        let opened = Surface::open(&self.device, layout, window, target, self.format)?;
        self.surfaces.insert(surface, opened);

        self.device.check()
    }

    fn close_surface(&mut self, surface: SurfaceId) {
        self.surfaces.remove(&surface);
    }

    fn resize(&mut self, surface: SurfaceId, size: FrameSize) -> Result<(), GraphicsError> {
        if let Some(surface) = self.surfaces.get_mut(&surface) {
            surface.resize(&self.device, &self.pipelines.layouts.texture, size);
        }

        self.device.check()
    }

    fn render(
        &mut self,
        surface: SurfaceId,
        frame: &Frame<'_>,
        size: FrameSize,
        // Every window waits with wgpu, which decides that when a window opens.
        _waits_for_display: bool,
    ) -> Result<FrameStatus, GraphicsError> {
        self.device.check()?;

        let Some(surface) = self.surfaces.get(&surface) else {
            return Ok(FrameStatus::Skipped);
        };

        self.data.upload(&self.device, &self.pipelines, frame, size);

        let Some(image) = surface.image(&self.device) else {
            return Ok(FrameStatus::Skipped);
        };

        let painter = FramePainter {
            pipelines: &self.pipelines,
            textures: &self.textures,
            no_image: &self.no_image,
            targets: &surface.targets,
            data: &self.data,
            size,
        };

        let mut commands = self
            .device
            .handle
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());

        painter.paint(&mut commands, frame, &image.view);

        self.device.queue.submit([commands.finish()]);
        surface.present(&self.device, image);

        self.device.check()?;
        Ok(FrameStatus::Presented)
    }

    fn max_texture_extent(&self) -> u32 {
        self.device.handle.limits().max_texture_dimension_2d
    }

    fn create_texture(&mut self, image: &ImageData) -> Result<TextureId, GraphicsError> {
        let texture = Texture::upload(&self.device, &self.pipelines.layouts.texture, image);
        self.device.check()?;

        Ok(self.textures.insert(texture))
    }

    fn update_texture(&mut self, id: TextureId, region: TexelRect, pixels: &[u8]) {
        if let Some(texture) = self.textures.get(id) {
            texture.update(&self.device, region, pixels);
        }
    }

    fn destroy_texture(&mut self, id: TextureId) {
        self.textures.remove(id);
    }
}
