//! A list of commands for the graphics card.

use std::rc::Rc;

use ash::prelude::VkResult;
use ash::vk;

use super::device::Device;
use super::memory::{Buffer, Image};
use crate::render::plan::Scissor;

/// All levels of an image with colours.
pub(super) const WHOLE_IMAGE: vk::ImageSubresourceRange = vk::ImageSubresourceRange {
    aspect_mask: vk::ImageAspectFlags::COLOR,
    base_mip_level: 0,
    level_count: vk::REMAINING_MIP_LEVELS,
    base_array_layer: 0,
    layer_count: vk::REMAINING_ARRAY_LAYERS,
};

/// The largest level of an image with colours.
const LARGEST_LEVEL: vk::ImageSubresourceLayers = level(0);

const fn level(level: u32) -> vk::ImageSubresourceLayers {
    vk::ImageSubresourceLayers {
        aspect_mask: vk::ImageAspectFlags::COLOR,
        mip_level: level,
        base_array_layer: 0,
        layer_count: 1,
    }
}

/// What an image is used for. The card keeps its pixels differently for each use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Use {
    /// Anything, or nothing yet. What the image holds is lost.
    Forgotten,

    /// Shapes are drawn into it.
    Target,

    /// Shaders read it.
    Shader,

    /// It is copied from.
    Source,

    /// It is copied to.
    Destination,

    /// The display shows it.
    Display,
}

impl Use {
    fn layout(self) -> vk::ImageLayout {
        match self {
            Self::Forgotten => vk::ImageLayout::UNDEFINED,
            Self::Target => vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            Self::Shader => vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            Self::Source => vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            Self::Destination => vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            Self::Display => vk::ImageLayout::PRESENT_SRC_KHR,
        }
    }

    /// The part of the card's work that touches the image, and how.
    fn access(self) -> (vk::PipelineStageFlags2, vk::AccessFlags2) {
        match self {
            Self::Forgotten => (
                vk::PipelineStageFlags2::ALL_COMMANDS,
                vk::AccessFlags2::MEMORY_WRITE,
            ),
            Self::Target => (
                vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
                vk::AccessFlags2::COLOR_ATTACHMENT_READ | vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
            ),
            Self::Shader => (
                vk::PipelineStageFlags2::FRAGMENT_SHADER,
                vk::AccessFlags2::SHADER_SAMPLED_READ,
            ),
            Self::Source => (
                vk::PipelineStageFlags2::ALL_TRANSFER,
                vk::AccessFlags2::TRANSFER_READ,
            ),
            Self::Destination => (
                vk::PipelineStageFlags2::ALL_TRANSFER,
                vk::AccessFlags2::TRANSFER_WRITE,
            ),
            // The display waits for a signal of its own.
            Self::Display => (vk::PipelineStageFlags2::NONE, vk::AccessFlags2::NONE),
        }
    }
}

/// What an image holds when drawing into it starts.
#[derive(Debug, Clone, Copy)]
pub(super) enum Start {
    /// This colour everywhere.
    Color([f32; 4]),

    /// What was drawn into it before.
    Kept,

    /// Anything, because all of it is drawn over.
    Anything,
}

/// Commands that are being written down. The card carries them out once they are submitted.
pub(super) struct Commands {
    device: Rc<Device>,
    pub(super) buffer: vk::CommandBuffer,
}

impl Commands {
    /// Starts over with a `buffer` that the card is done with.
    pub(super) fn begin(device: &Rc<Device>, buffer: vk::CommandBuffer) -> VkResult<Self> {
        let once = vk::CommandBufferBeginInfo::default()
            .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);

        // SAFETY: The buffer belongs to the device and is not in use.
        unsafe { device.handle.begin_command_buffer(buffer, &once)? };

        Ok(Self {
            device: Rc::clone(device),
            buffer,
        })
    }

    pub(super) fn end(self) -> VkResult<vk::CommandBuffer> {
        // SAFETY: The commands were begun, and no drawing is under way any more.
        unsafe { self.device.handle.end_command_buffer(self.buffer)? };
        Ok(self.buffer)
    }

    /// Changes what `image` is used for, once everything that came before is done with it.
    pub(super) fn change_use(&self, image: vk::Image, from: Use, to: Use) {
        let (from_stage, from_access) = from.access();
        let (to_stage, to_access) = to.access();

        let barriers = [vk::ImageMemoryBarrier2::default()
            .image(image)
            .subresource_range(WHOLE_IMAGE)
            .old_layout(from.layout())
            .new_layout(to.layout())
            .src_stage_mask(from_stage)
            .src_access_mask(from_access)
            .dst_stage_mask(to_stage)
            .dst_access_mask(to_access)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)];

        let dependency = vk::DependencyInfo::default().image_memory_barriers(&barriers);

        // SAFETY: The image belongs to the device and was last used like the caller says.
        unsafe {
            self.device
                .handle
                .cmd_pipeline_barrier2(self.buffer, &dependency);
        }
    }

    /// Starts drawing into `area` of an image.
    pub(super) fn begin_drawing(&self, image: &Image, area: Scissor, start: Start) {
        let (load, clear) = match start {
            Start::Color(color) => (vk::AttachmentLoadOp::CLEAR, color),
            Start::Kept => (vk::AttachmentLoadOp::LOAD, [0.0; 4]),
            Start::Anything => (vk::AttachmentLoadOp::DONT_CARE, [0.0; 4]),
        };

        let targets = [vk::RenderingAttachmentInfo::default()
            .image_view(image.view)
            .image_layout(Use::Target.layout())
            .load_op(load)
            .store_op(vk::AttachmentStoreOp::STORE)
            .clear_value(vk::ClearValue {
                color: vk::ClearColorValue { float32: clear },
            })];

        let description = vk::RenderingInfo::default()
            .render_area(rectangle(area))
            .layer_count(1)
            .color_attachments(&targets);

        let viewport = vk::Viewport {
            x: 0.0,
            y: 0.0,
            width: image.width as f32,
            height: image.height as f32,
            min_depth: 0.0,
            max_depth: 1.0,
        };

        // SAFETY: The image belongs to the device and is ready to be drawn into.
        unsafe {
            let device = &self.device.handle;

            device.cmd_begin_rendering(self.buffer, &description);
            device.cmd_set_viewport(self.buffer, 0, &[viewport]);
        }
    }

    pub(super) fn end_drawing(&self) {
        // SAFETY: Drawing has begun.
        unsafe { self.device.handle.cmd_end_rendering(self.buffer) };
    }

    /// Limits drawing to a part of the image.
    pub(super) fn scissor_to(&self, area: Scissor) {
        // SAFETY: The rectangle is copied during the call.
        unsafe {
            self.device
                .handle
                .cmd_set_scissor(self.buffer, 0, &[rectangle(area)]);
        }
    }

    /// Fills `image`, which is ready to be copied to.
    pub(super) fn clear(&self, image: vk::Image, color: [f32; 4]) {
        // SAFETY: The image belongs to the device, and the colour is copied during the call.
        unsafe {
            self.device.handle.cmd_clear_color_image(
                self.buffer,
                image,
                Use::Destination.layout(),
                &vk::ClearColorValue { float32: color },
                &[WHOLE_IMAGE],
            );
        }
    }

    /// Copies `area` of an image with several samples per pixel to the same place in `target`, with
    /// the samples averaged.
    pub(super) fn resolve(&self, source: &Image, target: vk::Image, area: Scissor) {
        let place = vk::Offset3D {
            x: area.x as i32,
            y: area.y as i32,
            z: 0,
        };

        let regions = [vk::ImageResolve2::default()
            .src_subresource(LARGEST_LEVEL)
            .dst_subresource(LARGEST_LEVEL)
            .src_offset(place)
            .dst_offset(place)
            .extent(vk::Extent3D {
                width: area.width,
                height: area.height,
                depth: 1,
            })];

        let description = vk::ResolveImageInfo2::default()
            .src_image(source.handle)
            .src_image_layout(Use::Source.layout())
            .dst_image(target)
            .dst_image_layout(Use::Destination.layout())
            .regions(&regions);

        // SAFETY: Both images belong to the device, have the same format and are large enough.
        unsafe {
            self.device
                .handle
                .cmd_resolve_image2(self.buffer, &description);
        }
    }

    /// Copies the pixels at the start of `source` to `area` of a level of `target`. Returns once
    /// they are written down as a command, not once they are copied.
    pub(super) fn copy_pixels(&self, source: &Buffer, target: &Image, copy: PixelCopy) {
        let regions = [vk::BufferImageCopy2::default()
            .buffer_offset(copy.offset)
            .image_subresource(level(copy.level))
            .image_offset(vk::Offset3D {
                x: copy.area.x as i32,
                y: copy.area.y as i32,
                z: 0,
            })
            .image_extent(vk::Extent3D {
                width: copy.area.width,
                height: copy.area.height,
                depth: 1,
            })];

        let description = vk::CopyBufferToImageInfo2::default()
            .src_buffer(source.handle)
            .dst_image(target.handle)
            .dst_image_layout(Use::Destination.layout())
            .regions(&regions);

        // SAFETY: Both belong to the device, and the buffer has enough pixels for the area.
        unsafe {
            self.device
                .handle
                .cmd_copy_buffer_to_image2(self.buffer, &description);
        }
    }

    /// Copies the whole of `source` to `target`, where the program can read it.
    #[cfg(test)]
    pub(super) fn read_pixels(&self, source: &Image, target: &Buffer) {
        let regions = [vk::BufferImageCopy2::default()
            .image_subresource(LARGEST_LEVEL)
            .image_extent(vk::Extent3D {
                width: source.width,
                height: source.height,
                depth: 1,
            })];

        let copy = vk::CopyImageToBufferInfo2::default()
            .src_image(source.handle)
            .src_image_layout(Use::Source.layout())
            .dst_buffer(target.handle)
            .regions(&regions);

        let barriers = [vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::ALL_TRANSFER)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::HOST)
            .dst_access_mask(vk::AccessFlags2::HOST_READ)];

        let dependency = vk::DependencyInfo::default().memory_barriers(&barriers);

        // SAFETY: Both belong to the device, and the buffer has room for every pixel.
        unsafe {
            let device = &self.device.handle;

            device.cmd_copy_image_to_buffer2(self.buffer, &copy);
            device.cmd_pipeline_barrier2(self.buffer, &dependency);
        }
    }
}

/// Where pixels come from in a buffer, and where they go in an image.
#[derive(Debug, Clone, Copy)]
pub(super) struct PixelCopy {
    pub(super) offset: u64,
    pub(super) level: u32,
    pub(super) area: Scissor,
}

fn rectangle(area: Scissor) -> vk::Rect2D {
    vk::Rect2D {
        offset: vk::Offset2D {
            x: area.x as i32,
            y: area.y as i32,
        },
        extent: vk::Extent2D {
            width: area.width,
            height: area.height,
        },
    }
}
