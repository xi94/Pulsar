//! The images a frame is drawn through. All of them follow the size of the window.

use super::device::Device;
use super::textures::{bind_group_of, extent};
use crate::render::MULTISAMPLES;
use crate::render::plan::{BLUR_LEVEL_COUNT, BlurImage, FrameSize, blur_level_size};

/// The format of the images that glass is blurred in, whatever format the window has.
pub(super) const BLUR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// An image that is drawn into and then read.
pub(super) struct Image {
    pub(super) view: wgpu::TextureView,
    pub(super) bind_group: wgpu::BindGroup,
}

impl Image {
    fn new(
        device: &Device,
        layout: &wgpu::BindGroupLayout,
        (width, height): (u32, u32),
        format: wgpu::TextureFormat,
    ) -> Self {
        let texture = device.handle.create_texture(&wgpu::TextureDescriptor {
            label: Some("pgui image"),
            size: extent(width, height),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = bind_group_of(device, layout, &view);

        Self { view, bind_group }
    }
}

pub(super) struct Targets {
    /// The image that shapes are drawn into, with several samples per pixel.
    pub(super) multisampled: wgpu::TextureView,

    /// Everything drawn so far, for the blur to start from. Frames with glass go through it, since
    /// the window's own image can't be read.
    frame: Image,

    /// Two images for every level of the blur.
    levels: Vec<[Image; 2]>,
}

impl Targets {
    /// Makes the images for a window of `size`, whose own images are drawn into in `format`.
    pub(super) fn new(
        device: &Device,
        layout: &wgpu::BindGroupLayout,
        size: FrameSize,
        format: wgpu::TextureFormat,
    ) -> Self {
        let (width, height) = (size.physical_width.max(1), size.physical_height.max(1));

        let multisampled = device.handle.create_texture(&wgpu::TextureDescriptor {
            label: Some("pgui multisampled image"),
            size: extent(width, height),
            mip_level_count: 1,
            sample_count: MULTISAMPLES,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });

        let levels = (0..BLUR_LEVEL_COUNT)
            .map(|level| {
                let size = blur_level_size(size, level);
                [0, 1].map(|_| Image::new(device, layout, size, BLUR_FORMAT))
            })
            .collect();

        Self {
            multisampled: multisampled.create_view(&wgpu::TextureViewDescriptor::default()),
            frame: Image::new(device, layout, (width, height), format),
            levels,
        }
    }

    pub(super) fn image(&self, image: BlurImage) -> &Image {
        match image {
            BlurImage::Frame => &self.frame,
            BlurImage::Level { level, copy } => &self.levels[level as usize][copy],
        }
    }
}
