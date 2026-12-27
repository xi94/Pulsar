//! Reads finished frames back, for tests that look at them.

use ash::vk;

use super::Vulkan;
use super::commands::Use;
use super::memory::{Buffer, Image, ImageKind};
use crate::error::GraphicsError;
use crate::render::backend::SurfaceId;
use crate::render::plan::Scissor;

impl Vulkan {
    /// The last frame of a window, from the top left on.
    pub(super) fn read_frame(&mut self, surface: SurfaceId) -> Result<Vec<[u8; 4]>, GraphicsError> {
        let surface = self.surfaces.get(&surface).ok_or("the window is closed")?;
        let drawn = &surface.targets.multisampled;

        let whole = Scissor {
            x: 0,
            y: 0,
            width: drawn.width,
            height: drawn.height,
        };

        let kind = ImageKind {
            format: self.format,
            levels: 1,
            samples: vk::SampleCountFlags::TYPE_1,
            usage: vk::ImageUsageFlags::TRANSFER_DST
                | vk::ImageUsageFlags::TRANSFER_SRC
                | vk::ImageUsageFlags::SAMPLED,
        };

        let resolved = Image::new(&self.device, (whole.width, whole.height), kind)?;

        let size = (whole.width * whole.height) as usize * size_of::<[u8; 4]>();
        let buffer = Buffer::new(&self.device, size, vk::BufferUsageFlags::TRANSFER_DST)?;

        // The finished frame was copied to the window last.
        let commands = self.queue.begin()?;
        commands.change_use(resolved.handle, Use::Forgotten, Use::Destination);
        commands.resolve(drawn, resolved.handle, whole);
        commands.change_use(resolved.handle, Use::Destination, Use::Source);
        commands.read_pixels(&resolved, &buffer);

        self.queue.submit(commands, None)?;
        self.queue.finish()?;

        let mut pixels: Vec<[u8; 4]> = bytemuck::cast_slice(buffer.bytes()).to_vec();
        if self.format == vk::Format::B8G8R8A8_UNORM {
            for [blue, _, red, _] in &mut pixels {
                std::mem::swap(blue, red);
            }
        }

        Ok(pixels)
    }
}
