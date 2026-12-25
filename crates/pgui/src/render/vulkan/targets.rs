//! The images a frame is drawn through. All of them follow the size of the window.

use std::rc::Rc;

use ash::prelude::VkResult;
use ash::vk;

use super::device::Device;
use super::memory::{Image, ImageKind};
use crate::render::plan::{BLUR_LEVEL_COUNT, BlurImage, FrameSize, blur_level_size};

/// As many samples per pixel as [`MULTISAMPLES`](crate::render::MULTISAMPLES) says.
pub(super) const SAMPLES: vk::SampleCountFlags = vk::SampleCountFlags::TYPE_4;

pub(super) struct Targets {
    /// The image that shapes are drawn into, with several samples per pixel.
    pub(super) multisampled: Image,

    /// Everything drawn so far, for the blur to start from.
    frame: Image,

    /// Two images for every level of the blur.
    levels: Vec<[Image; 2]>,
}

impl Targets {
    pub(super) fn new(device: &Rc<Device>, size: FrameSize, format: vk::Format) -> VkResult<Self> {
        let whole = (size.physical_width.max(1), size.physical_height.max(1));

        let multisampled = ImageKind {
            format,
            levels: 1,
            samples: SAMPLES,
            usage: vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC,
        };

        let frame = ImageKind {
            samples: vk::SampleCountFlags::TYPE_1,
            usage: vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::SAMPLED,
            ..multisampled
        };

        let blurred = ImageKind {
            usage: vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED,
            ..frame
        };

        let levels = (0..BLUR_LEVEL_COUNT)
            .map(|level| {
                let size = blur_level_size(size, level);

                Ok([
                    Image::new(device, size, blurred)?,
                    Image::new(device, size, blurred)?,
                ])
            })
            .collect::<VkResult<_>>()?;

        Ok(Self {
            multisampled: Image::new(device, whole, multisampled)?,
            frame: Image::new(device, whole, frame)?,
            levels,
        })
    }

    pub(super) fn image(&self, image: BlurImage) -> &Image {
        match image {
            BlurImage::Frame => &self.frame,
            BlurImage::Level { level, copy } => &self.levels[level as usize][copy],
        }
    }
}
