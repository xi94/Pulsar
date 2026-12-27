//! A window as the driver sees it: the images that are shown and those drawn into.

use super::device::Device;
use super::targets::Targets;
use crate::error::GraphicsError;
use crate::render::QUEUED_FRAMES;
use crate::render::backend::SurfaceTarget;
use crate::render::plan::FrameSize;

/// The pixel format for a window.
pub(super) fn format_for(
    window: &wgpu::Surface<'_>,
    device: &Device,
) -> Result<wgpu::TextureFormat, GraphicsError> {
    let offered = window.get_capabilities(&device.adapter).formats;
    best_format(&offered).ok_or_else(|| "the window offers no pixel format".into())
}

/// Colours blend as they are stored, so a format that does not convert them from linear light is
/// best. Any other is drawn into as if it didn't either.
fn best_format(offered: &[wgpu::TextureFormat]) -> Option<wgpu::TextureFormat> {
    offered
        .iter()
        .find(|format| format.remove_srgb_suffix() == **format)
        .or(offered.first())
        .copied()
}

/// An image of the window that is ready to be drawn into.
pub(super) struct WindowImage {
    texture: wgpu::SurfaceTexture,
    pub(super) view: wgpu::TextureView,

    /// Whether the window has changed in a way that its images don't fit any more.
    is_outgrown: bool,
}

/// A window and the images its frames are drawn through.
pub(super) struct Surface {
    pub(super) targets: Targets,
    window: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
}

impl Surface {
    /// Gets a window ready to be drawn into, with images in `format`.
    pub(super) fn open(
        device: &Device,
        layout: &wgpu::BindGroupLayout,
        window: wgpu::Surface<'static>,
        target: &SurfaceTarget,
        format: wgpu::TextureFormat,
    ) -> Result<Self, GraphicsError> {
        let offer = window.get_capabilities(&device.adapter);
        if !offer.formats.contains(&format) {
            return Err("the window does not offer the pixel format of the main one".into());
        }

        let alpha_mode = if target.is_transparent {
            transparent_mode(&offer.alpha_modes)
        } else {
            wgpu::CompositeAlphaMode::Auto
        };

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: target.size.physical_width.max(1),
            height: target.size.physical_height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: QUEUED_FRAMES,
            alpha_mode,
            view_formats: vec![format.remove_srgb_suffix()],
        };

        window.configure(&device.handle, &config);

        Ok(Self {
            targets: Targets::new(device, layout, target.size, format.remove_srgb_suffix()),
            window,
            config,
        })
    }

    pub(super) fn resize(
        &mut self,
        device: &Device,
        layout: &wgpu::BindGroupLayout,
        size: FrameSize,
    ) {
        self.config.width = size.physical_width;
        self.config.height = size.physical_height;
        self.window.configure(&device.handle, &self.config);

        let format = self.config.format.remove_srgb_suffix();
        self.targets = Targets::new(device, layout, size, format);
    }

    /// The image to draw the next frame into, or `None` if the window has none to give.
    pub(super) fn image(&self, device: &Device) -> Option<WindowImage> {
        let (texture, is_outgrown) = match self.window.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture) => (texture, false),
            wgpu::CurrentSurfaceTexture::Suboptimal(texture) => (texture, true),
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.window.configure(&device.handle, &self.config);
                return None;
            }
            other => {
                tracing::debug!(reason = ?other, "the window has no image to draw into");
                return None;
            }
        };

        let view = texture.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(self.config.format.remove_srgb_suffix()),
            ..wgpu::TextureViewDescriptor::default()
        });

        Some(WindowImage {
            texture,
            view,
            is_outgrown,
        })
    }

    /// Hands a finished image to the display.
    pub(super) fn present(&self, device: &Device, image: WindowImage) {
        device.queue.present(image.texture);

        // New images take the place of all the old ones, so this has to wait until now.
        if image.is_outgrown {
            self.window.configure(&device.handle, &self.config);
        }
    }
}

/// How the desktop's compositor treats the alpha of a transparent window. Frames hold colours that
/// are multiplied with it already, which is also what Metal takes under the name of the second
/// choice.
fn transparent_mode(offered: &[wgpu::CompositeAlphaMode]) -> wgpu::CompositeAlphaMode {
    let transparent = [
        wgpu::CompositeAlphaMode::PreMultiplied,
        wgpu::CompositeAlphaMode::PostMultiplied,
    ];

    transparent
        .into_iter()
        .find(|mode| offered.contains(mode))
        .unwrap_or_else(|| {
            tracing::warn!("the driver has no transparent windows, so this one will be opaque");
            wgpu::CompositeAlphaMode::Auto
        })
}

#[cfg(test)]
mod tests {
    use wgpu::TextureFormat;

    use super::*;

    #[test]
    fn colours_are_stored_as_they_are_where_the_window_allows_it() {
        let offered = [TextureFormat::Bgra8UnormSrgb, TextureFormat::Bgra8Unorm];
        assert_eq!(best_format(&offered), Some(TextureFormat::Bgra8Unorm));
    }

    #[test]
    fn only_a_format_that_the_window_offers_is_picked() {
        let offered = [TextureFormat::Bgra8UnormSrgb];

        assert_eq!(best_format(&offered), Some(TextureFormat::Bgra8UnormSrgb));
        assert_eq!(best_format(&[]), None);
    }
}
