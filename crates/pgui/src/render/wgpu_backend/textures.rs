//! Images from the application, copied to the card's memory.

use super::device::Device;
use crate::graphics::texture::{ImageData, TexelRect};

const BYTES_PER_PIXEL: u32 = 4;

/// An image that shaders read through its bind group.
pub(super) struct Texture {
    handle: wgpu::Texture,
    pub(super) bind_group: wgpu::BindGroup,
}

impl Texture {
    pub(super) fn upload(
        device: &Device,
        layout: &wgpu::BindGroupLayout,
        image: &ImageData,
    ) -> Self {
        let handle = device.handle.create_texture(&wgpu::TextureDescriptor {
            label: Some("pgui texture"),
            size: extent(image.width, image.height),
            mip_level_count: 1 + image.smaller.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            // Colours blend as they are stored, without a conversion to linear light.
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });

        let view = handle.create_view(&wgpu::TextureViewDescriptor::default());

        let texture = Self {
            bind_group: bind_group_of(device, layout, &view),
            handle,
        };

        let levels = std::iter::once(&image.pixels)
            .chain(&image.smaller)
            .zip(0..);

        for (pixels, level) in levels {
            let region = TexelRect {
                x: 0,
                y: 0,
                width: (image.width >> level).max(1),
                height: (image.height >> level).max(1),
            };

            texture.write(device, level, region, pixels);
        }

        texture
    }

    /// Replaces the pixels in `region`.
    pub(super) fn update(&self, device: &Device, region: TexelRect, pixels: &[u8]) {
        self.write(device, 0, region, pixels);
    }

    /// Replaces the pixels in `region` of the copy at `level`, where 0 is the full size.
    fn write(&self, device: &Device, level: u32, region: TexelRect, pixels: &[u8]) {
        let place = wgpu::TexelCopyTextureInfo {
            texture: &self.handle,
            mip_level: level,
            origin: wgpu::Origin3d {
                x: region.x,
                y: region.y,
                z: 0,
            },
            aspect: wgpu::TextureAspect::All,
        };

        let layout = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(region.width * BYTES_PER_PIXEL),
            rows_per_image: Some(region.height),
        };

        device
            .queue
            .write_texture(place, pixels, layout, extent(region.width, region.height));
    }
}

/// The size of a flat image.
pub(super) fn extent(width: u32, height: u32) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}

/// What shaders read `view` through.
pub(super) fn bind_group_of(
    device: &Device,
    layout: &wgpu::BindGroupLayout,
    view: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.handle.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("pgui image"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(view),
        }],
    })
}
