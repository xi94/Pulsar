//! A window as the driver sees it: the images that are shown and those drawn into.

use std::rc::Rc;

use ash::prelude::VkResult;
use ash::vk;

use super::commands::{Commands, Use};
use super::device::{Device, WindowSurface};
use super::queue::Queue;
use super::targets::Targets;
use crate::Color;
use crate::error::GraphicsError;
use crate::render::plan::{FrameSize, Scissor};
use crate::render::renderer::{FrameStatus, RendererSettings};

/// The longest wait for the display in nanoseconds. A window that nobody can see may not get an
/// image back at all.
const LONGEST_WAIT: u64 = 100_000_000;

/// Colours blend as they are stored, so nothing converts between sRGB and linear light.
const FORMATS: [vk::Format; 2] = [vk::Format::R8G8B8A8_UNORM, vk::Format::B8G8R8A8_UNORM];

/// The pixel format for a window, which its frames are drawn in as well.
pub(super) fn format_for(
    window: &WindowSurface,
    device: &Device,
) -> Result<vk::Format, GraphicsError> {
    let offered = offered_formats(window, device)?;

    FORMATS
        .into_iter()
        .find(|format| offered.contains(format))
        .ok_or_else(|| "the window offers no pixel format that frames can be drawn in".into())
}

fn offered_formats(window: &WindowSurface, device: &Device) -> VkResult<Vec<vk::Format>> {
    // SAFETY: The card can draw into the window, which is alive.
    let offered = unsafe {
        window
            .instance
            .surfaces
            .get_physical_device_surface_formats(device.card, window.handle)?
    };

    Ok(offered
        .iter()
        .filter(|offer| offer.color_space == vk::ColorSpaceKHR::SRGB_NONLINEAR)
        .map(|offer| offer.format)
        .collect())
}

/// An image of the window that is ready to be drawn into.
#[derive(Debug, Clone, Copy)]
pub(super) struct WindowImage {
    index: u32,
    handle: vk::Image,
    width: u32,
    height: u32,

    /// Tells the display that the image is finished.
    pub(super) finished: vk::Semaphore,
}

/// A window and the images its frames are drawn through.
pub(super) struct Surface {
    pub(super) targets: Targets,

    /// Empty while the window has no area. The images have to go before the window itself.
    swapchain: Option<Swapchain>,

    /// The images that the window shows until there is a frame in the new ones.
    outgrown: Option<Swapchain>,

    /// The image for the next frame, if the display has handed one out already.
    next_image: Option<u32>,

    window: WindowSurface,
    device: Rc<Device>,
    format: vk::Format,
    settings: RendererSettings,
    is_transparent: bool,
}

impl Surface {
    /// Gets a window ready to be drawn into, with images in `format`.
    pub(super) fn open(
        device: &Rc<Device>,
        window: WindowSurface,
        size: FrameSize,
        format: vk::Format,
        settings: RendererSettings,
        is_transparent: bool,
    ) -> Result<Self, GraphicsError> {
        if !offered_formats(&window, device)?.contains(&format) {
            return Err("the window does not offer the pixel format of the main one".into());
        }

        let mut surface = Self {
            targets: Targets::new(device, size, format)?,
            swapchain: None,
            outgrown: None,
            next_image: None,
            window,
            device: Rc::clone(device),
            format,
            settings,
            is_transparent,
        };

        surface.swapchain = surface.new_swapchain()?;
        Ok(surface)
    }

    /// The colour the window is cleared to. Only a transparent one lets something through.
    pub(super) fn clear_color(&self, color: Color) -> [f32; 4] {
        let alpha = if self.is_transparent {
            color.a
        } else {
            u8::MAX
        };

        [color.r, color.g, color.b, alpha].map(|channel| f32::from(channel) / 255.0)
    }

    pub(super) fn resize(&mut self, queue: &mut Queue, size: FrameSize) -> VkResult<()> {
        queue.finish()?;

        self.targets = Targets::new(&self.device, size, self.format)?;
        self.replace_swapchain()
    }

    /// The image to draw the next frame into, or `None` if the window has none to give.
    pub(super) fn image(&mut self) -> VkResult<Option<WindowImage>> {
        if self.swapchain.is_none() {
            self.swapchain = self.new_swapchain()?;
        }

        if self.next_image.is_none() {
            match self.wait_for_image() {
                // The window has changed in a way that its images don't fit any more.
                Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => {
                    self.replace_swapchain()?;
                    self.wait_for_image()?;
                }
                other => other?,
            }
        }

        let (Some(index), Some(swapchain)) = (self.next_image.take(), &self.swapchain) else {
            return Ok(None);
        };

        let (handle, finished) = swapchain.images[index as usize];

        Ok(Some(WindowImage {
            index,
            handle,
            width: swapchain.width,
            height: swapchain.height,
            finished,
        }))
    }

    /// Asks the display for an image and waits until it has let go of it.
    fn wait_for_image(&mut self) -> VkResult<()> {
        let Some(swapchain) = &self.swapchain else {
            return Ok(());
        };

        let device = &self.device;
        let fences = [swapchain.is_free];

        // SAFETY: The fence is not in use, because every image that was asked for is waited for.
        let index = unsafe {
            device.handle.reset_fences(&fences)?;

            device.swapchains.acquire_next_image(
                swapchain.handle,
                LONGEST_WAIT,
                vk::Semaphore::null(),
                swapchain.is_free,
            )
        };

        let index = match index {
            Ok((index, _)) => index,
            Err(vk::Result::TIMEOUT | vk::Result::NOT_READY) => return Ok(()),
            Err(error) => return Err(error),
        };

        // SAFETY: The fence is about to be signalled, now that there is an image.
        unsafe { device.handle.wait_for_fences(&fences, true, u64::MAX)? };

        self.next_image = Some(index);
        Ok(())
    }

    /// Copies the finished frame to the window's image, with the samples of every pixel averaged.
    /// Where the window has already grown past the picture, `behind` shows.
    pub(super) fn copy_frame_to(&self, image: WindowImage, commands: &Commands, behind: [f32; 4]) {
        let frame = &self.targets.multisampled;

        let shared = Scissor {
            x: 0,
            y: 0,
            width: frame.width.min(image.width),
            height: frame.height.min(image.height),
        };

        commands.change_use(frame.handle, Use::Target, Use::Source);
        commands.change_use(image.handle, Use::Forgotten, Use::Destination);

        if (shared.width, shared.height) != (image.width, image.height) {
            commands.clear(image.handle, behind);
            commands.change_use(image.handle, Use::Destination, Use::Destination);
        }

        commands.resolve(frame, image.handle, shared);
        commands.change_use(image.handle, Use::Destination, Use::Display);
    }

    /// Hands a finished image to the display. With `waits_for_display`, it returns once there is
    /// room for another frame, so the next one starts as late as it can.
    pub(super) fn present(
        &mut self,
        image: WindowImage,
        waits_for_display: bool,
    ) -> VkResult<FrameStatus> {
        let Some(swapchain) = &self.swapchain else {
            return Ok(FrameStatus::Skipped);
        };

        let finished = [image.finished];
        let swapchains = [swapchain.handle];
        let indices = [image.index];

        let description = vk::PresentInfoKHR::default()
            .wait_semaphores(&finished)
            .swapchains(&swapchains)
            .image_indices(&indices);

        // SAFETY: The image is from this swapchain, and the work that signals its semaphore has been
        // submitted.
        let presented = unsafe {
            self.device
                .swapchains
                .queue_present(self.device.queue, &description)
        };

        if presented == Err(vk::Result::ERROR_OUT_OF_DATE_KHR) {
            self.replace_swapchain()?;
            return Ok(FrameStatus::Skipped);
        }

        presented?;
        self.outgrown = None;

        // The frame is on its way, so images that don't fit any more only matter to the next one.
        if waits_for_display && self.wait_for_image() == Err(vk::Result::ERROR_OUT_OF_DATE_KHR) {
            self.replace_swapchain()?;
        }

        Ok(FrameStatus::Presented)
    }

    /// Gets new images that fit the window as it is now.
    fn replace_swapchain(&mut self) -> VkResult<()> {
        self.device.wait_until_idle();

        let new = self.new_swapchain()?;
        self.outgrown = std::mem::replace(&mut self.swapchain, new);
        self.next_image = None;

        Ok(())
    }

    /// Images that fit the window, or `None` if it has no area.
    fn new_swapchain(&self) -> VkResult<Option<Swapchain>> {
        let surfaces = &self.window.instance.surfaces;
        let (card, window) = (self.device.card, self.window.handle);

        // SAFETY: The card can draw into the window, which is alive.
        let (offer, modes) = unsafe {
            (
                surfaces.get_physical_device_surface_capabilities(card, window)?,
                surfaces.get_physical_device_surface_present_modes(card, window)?,
            )
        };

        let extent = offer.current_extent;
        if extent.width == 0 || extent.height == 0 {
            return Ok(None);
        }

        let most_images = match offer.max_image_count {
            0 => u32::MAX,
            limit => limit,
        };

        // One image is shown while the others are drawn.
        let images = (self.settings.frame_latency + 1)
            .max(offer.min_image_count)
            .min(most_images);

        let old = self.swapchain.as_ref().map(|swapchain| swapchain.handle);

        let description = vk::SwapchainCreateInfoKHR::default()
            .surface(window)
            .min_image_count(images)
            .image_format(self.format)
            .image_color_space(vk::ColorSpaceKHR::SRGB_NONLINEAR)
            .image_extent(extent)
            .image_array_layers(1)
            .image_usage(vk::ImageUsageFlags::TRANSFER_DST)
            .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
            .pre_transform(offer.current_transform)
            .composite_alpha(self.alpha_mode(offer.supported_composite_alpha))
            .present_mode(self.present_mode(&modes))
            .clipped(true)
            .old_swapchain(old.unwrap_or_default());

        Swapchain::new(&self.device, &description).map(Some)
    }

    /// How the desktop's compositor treats the alpha of the window. Frames hold colours that are
    /// multiplied with it already.
    fn alpha_mode(&self, offered: vk::CompositeAlphaFlagsKHR) -> vk::CompositeAlphaFlagsKHR {
        let transparent = [
            vk::CompositeAlphaFlagsKHR::PRE_MULTIPLIED,
            vk::CompositeAlphaFlagsKHR::INHERIT,
        ];

        transparent
            .into_iter()
            .find(|&mode| self.is_transparent && offered.contains(mode))
            .unwrap_or(vk::CompositeAlphaFlagsKHR::OPAQUE)
    }

    /// How frames wait for the display. Every driver can show them one after the other.
    fn present_mode(&self, offered: &[vk::PresentModeKHR]) -> vk::PresentModeKHR {
        let without_waiting = [vk::PresentModeKHR::IMMEDIATE, vk::PresentModeKHR::MAILBOX];

        without_waiting
            .into_iter()
            .find(|mode| !self.settings.vsync && offered.contains(mode))
            .unwrap_or(vk::PresentModeKHR::FIFO)
    }
}

/// The images that a window shows in turn.
struct Swapchain {
    device: Rc<Device>,
    handle: vk::SwapchainKHR,
    width: u32,
    height: u32,

    /// Every image, with the signal that a frame in it is finished.
    images: Vec<(vk::Image, vk::Semaphore)>,

    /// Signalled when the display has let go of an image.
    is_free: vk::Fence,
}

impl Swapchain {
    fn new(device: &Rc<Device>, description: &vk::SwapchainCreateInfoKHR<'_>) -> VkResult<Self> {
        // SAFETY: The window is alive, and it offers everything that is asked for.
        let handle = unsafe { device.swapchains.create_swapchain(description, None)? };

        // The images have to go again if the rest fails.
        let mut swapchain = Self {
            device: Rc::clone(device),
            handle,
            width: description.image_extent.width,
            height: description.image_extent.height,
            images: Vec::new(),
            is_free: vk::Fence::null(),
        };

        // SAFETY: Everything is made with the same device.
        unsafe {
            swapchain.is_free = device
                .handle
                .create_fence(&vk::FenceCreateInfo::default(), None)?;

            for image in device.swapchains.get_swapchain_images(handle)? {
                let finished = device
                    .handle
                    .create_semaphore(&vk::SemaphoreCreateInfo::default(), None)?;

                swapchain.images.push((image, finished));
            }
        }

        Ok(swapchain)
    }
}

impl Drop for Swapchain {
    fn drop(&mut self) {
        self.device.wait_until_idle();

        // SAFETY: Neither the card nor the display uses the images any more.
        unsafe {
            for &(_, finished) in &self.images {
                self.device.handle.destroy_semaphore(finished, None);
            }

            self.device.handle.destroy_fence(self.is_free, None);
            self.device.swapchains.destroy_swapchain(self.handle, None);
        }
    }
}
