//! Images from the application, copied to the card's memory.

use std::rc::Rc;

use ash::prelude::VkResult;
use ash::vk;

use super::commands::{PixelCopy, Use};
use super::device::Device;
use super::memory::{Buffer, Image, ImageKind};
use super::queue::Queue;
use crate::graphics::texture::{ImageData, TexelRect};
use crate::render::plan::Scissor;

/// Makes a texture of `image`, which shaders can read from the next frame on.
pub(super) fn upload(device: &Rc<Device>, queue: &mut Queue, image: &ImageData) -> VkResult<Image> {
    let kind = ImageKind {
        format: vk::Format::R8G8B8A8_UNORM,
        levels: 1 + image.smaller.len() as u32,
        samples: vk::SampleCountFlags::TYPE_1,
        usage: vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST,
    };

    let texture = Image::new(device, (image.width, image.height), kind)?;

    let levels: Vec<_> = std::iter::once(&image.pixels)
        .chain(&image.smaller)
        .zip(0..)
        .map(|(pixels, level)| {
            let whole = Scissor {
                x: 0,
                y: 0,
                width: (image.width >> level).max(1),
                height: (image.height >> level).max(1),
            };

            (whole, pixels.as_slice())
        })
        .collect();

    copy(device, queue, &texture, Use::Forgotten, &levels)?;
    Ok(texture)
}

/// Replaces the pixels in `region` of a texture.
pub(super) fn update(
    device: &Rc<Device>,
    queue: &mut Queue,
    texture: &Image,
    region: TexelRect,
    pixels: &[u8],
) -> VkResult<()> {
    let area = Scissor {
        x: region.x,
        y: region.y,
        width: region.width,
        height: region.height,
    };

    copy(device, queue, texture, Use::Shader, &[(area, pixels)])
}

/// Copies the pixels of each level into `texture`, together with the area they cover. `before` is
/// what the texture was used for until now.
fn copy(
    device: &Rc<Device>,
    queue: &mut Queue,
    texture: &Image,
    before: Use,
    levels: &[(Scissor, &[u8])],
) -> VkResult<()> {
    let size = levels.iter().map(|(_, pixels)| pixels.len()).sum();
    if size == 0 {
        return Ok(());
    }

    let mut buffer = Buffer::new(device, size, vk::BufferUsageFlags::TRANSFER_SRC)?;

    let commands = queue.begin()?;
    commands.change_use(texture.handle, before, Use::Destination);

    let mut offset = 0;

    for (level, &(area, pixels)) in (0..).zip(levels) {
        buffer.write(offset, pixels);

        let copy = PixelCopy {
            offset: offset as u64,
            level,
            area,
        };

        commands.copy_pixels(&buffer, texture, copy);
        offset += pixels.len();
    }

    commands.change_use(texture.handle, Use::Destination, Use::Shader);

    queue.submit(commands, None)?;
    queue.release(buffer);

    Ok(())
}
