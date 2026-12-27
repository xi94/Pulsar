//! Drawing with Direct3D 11.
//!
//! Frames are drawn into an image with several samples per pixel. They are averaged for every blur
//! behind glass, and at the end into the window's own image.

#![expect(
    unsafe_code,
    reason = "Direct3D is a C++ API, so every call into it is unsafe"
)]

mod buffers;
#[cfg(test)]
mod capture;
mod device;
mod frame;
mod shaders;
mod states;
mod surface;
mod targets;
mod textures;

use std::collections::HashMap;

use device::Device;
use frame::{FrameData, FramePainter};
use shaders::Shaders;
use states::States;
use surface::Surface;
use textures::{MAX_EXTENT, Texture};
use windows::core::Result as DirectXResult;

use crate::error::GraphicsError;
use crate::graphics::texture::{ImageData, TexelRect, TextureId};
use crate::render::backend::{Backend, SurfaceId, SurfaceTarget, TextureSlots};
use crate::render::frame::{Frame, FrameStatus};
use crate::render::plan::FrameSize;

/// A Direct3D 11 device and the windows it draws into.
pub(crate) struct Direct3D {
    surfaces: HashMap<SurfaceId, Surface>,
    textures: TextureSlots<Texture>,
    shaders: Shaders,
    states: States,
    data: FrameData,
    device: Device,
}

impl Direct3D {
    /// Starts a device that draws into `main`.
    ///
    /// # Errors
    ///
    /// Fails when the system has no GPU driver with Direct3D 11 or it cannot draw into the window.
    pub(crate) fn start(main: &SurfaceTarget) -> Result<Self, GraphicsError> {
        let device = Device::open()?;
        let main = Surface::open(&device, main)?;

        Ok(Self {
            surfaces: HashMap::from([(SurfaceId::MAIN, main)]),
            textures: TextureSlots::default(),
            shaders: Shaders::new(&device)?,
            states: States::new(&device)?,
            data: FrameData::new(&device)?,
            device,
        })
    }

    fn draw(
        &mut self,
        surface: SurfaceId,
        frame: &Frame<'_>,
        size: FrameSize,
        waits_for_display: bool,
    ) -> DirectXResult<FrameStatus> {
        let Some(surface) = self.surfaces.get(&surface) else {
            return Ok(FrameStatus::Skipped);
        };

        self.data.upload(&self.device, frame, size)?;

        let painter = FramePainter {
            device: &self.device,
            shaders: &self.shaders,
            states: &self.states,
            textures: &self.textures,
            targets: &surface.targets,
            data: &self.data,
            size,
        };

        painter.paint(frame);
        surface.present(&self.device, frame.clear_color, waits_for_display)
    }
}

impl Backend for Direct3D {
    fn adapter_name(&self) -> &str {
        &self.device.name
    }

    fn open_surface(
        &mut self,
        surface: SurfaceId,
        target: &SurfaceTarget,
    ) -> Result<(), GraphicsError> {
        let opened = Surface::open(&self.device, target)?;
        self.surfaces.insert(surface, opened);

        Ok(())
    }

    fn close_surface(&mut self, surface: SurfaceId) {
        self.surfaces.remove(&surface);
        self.device.let_go();
    }

    fn resize(&mut self, surface: SurfaceId, size: FrameSize) -> Result<(), GraphicsError> {
        if let Some(surface) = self.surfaces.get_mut(&surface) {
            surface.resize(&self.device, size)?;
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
        MAX_EXTENT
    }

    fn create_texture(&mut self, image: &ImageData) -> Result<TextureId, GraphicsError> {
        let texture = Texture::upload(&self.device, image)?;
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

    #[cfg(test)]
    fn picture(&mut self, surface: SurfaceId) -> Result<Vec<[u8; 4]>, GraphicsError> {
        self.read_frame(surface)
    }
}
