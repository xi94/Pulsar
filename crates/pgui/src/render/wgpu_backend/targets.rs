//! The offscreen textures a frame renders through, recreated whenever the window changes size.

use super::pipelines::BLUR_FORMAT;
use super::textures::texture_bind_group;
use crate::render::MULTISAMPLES;
use crate::render::plan::{BLUR_LEVEL_COUNT, BlurImage, FrameSize, blur_level_size};

/// A texture that can be both rendered into and sampled.
pub(crate) struct SampledTarget {
    pub(crate) view: wgpu::TextureView,
    pub(crate) bind_group: wgpu::BindGroup,
}

impl SampledTarget {
    fn new(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
        label: &str,
    ) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = texture_bind_group(device, layout, &view, label);

        Self { view, bind_group }
    }
}

/// The images a frame is drawn through.
pub(crate) struct RenderTargets {
    /// What shapes are drawn into, with several samples per pixel.
    pub(crate) multisampled: wgpu::TextureView,

    /// Everything drawn so far. Frames with glass use it in place of the window's own texture, which
    /// can't be read.
    pub(crate) frame: SampledTarget,

    /// Two images for every level of the blur.
    levels: Vec<[SampledTarget; 2]>,
}

impl RenderTargets {
    pub(crate) fn new(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        size: FrameSize,
        format: wgpu::TextureFormat,
    ) -> Self {
        let (width, height) = (size.physical_width.max(1), size.physical_height.max(1));

        let multisampled = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("pgui multisampled frame"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: MULTISAMPLES,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&wgpu::TextureViewDescriptor::default());

        let frame =
            SampledTarget::new(device, layout, width, height, format, "pgui resolved frame");

        let levels = (0..BLUR_LEVEL_COUNT)
            .map(|level| {
                let (level_width, level_height) = blur_level_size(size, level);

                [0, 1].map(|_| {
                    SampledTarget::new(
                        device,
                        layout,
                        level_width,
                        level_height,
                        BLUR_FORMAT,
                        "pgui blur level",
                    )
                })
            })
            .collect();

        Self {
            multisampled,
            frame,
            levels,
        }
    }

    pub(crate) fn image(&self, image: BlurImage) -> &SampledTarget {
        match image {
            BlurImage::Frame => &self.frame,
            BlurImage::Level { level, copy } => &self.levels[level as usize][copy],
        }
    }
}
