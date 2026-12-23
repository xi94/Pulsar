//! Images on the GPU.

use crate::graphics::texture::{ImageData, TexelRect};

const LABEL: &str = "pgui texture";

const BYTES_PER_PIXEL: u32 = 4;

/// A texture and what shaders read it through.
pub(super) struct TextureEntry {
    texture: wgpu::Texture,
    pub(super) bind_group: wgpu::BindGroup,
}

impl TextureEntry {
    pub(super) fn upload(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        image: &ImageData,
    ) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(LABEL),
            size: wgpu::Extent3d {
                width: image.width,
                height: image.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1 + image.smaller.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            // Colours blend as they are stored, without a conversion to linear light.
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        let entry = Self {
            bind_group: texture_bind_group(device, layout, &view, LABEL),
            texture,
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

            entry.write(queue, level, region, pixels);
        }

        entry
    }

    /// Replaces the pixels in `region` of the copy at `level`, where 0 is the full size.
    pub(super) fn write(&self, queue: &wgpu::Queue, level: u32, region: TexelRect, pixels: &[u8]) {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: level,
                origin: wgpu::Origin3d {
                    x: region.x,
                    y: region.y,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(region.width * BYTES_PER_PIXEL),
                rows_per_image: Some(region.height),
            },
            wgpu::Extent3d {
                width: region.width,
                height: region.height,
                depth_or_array_layers: 1,
            },
        );
    }
}

/// A bind group exposing `view` as group 1.
pub(super) fn texture_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    view: &wgpu::TextureView,
    label: &str,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(view),
        }],
    })
}
