//! Reads finished frames back, for tests that look at them.

use windows::Win32::Graphics::Direct3D11::{
    D3D11_CPU_ACCESS_READ, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE, D3D11_TEXTURE2D_DESC,
    D3D11_USAGE_STAGING,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;

use super::Direct3D;
use super::device::created;
use super::targets::PIXEL_FORMAT;
use crate::error::GraphicsError;
use crate::render::backend::SurfaceId;
use crate::render::plan::BlurImage;

impl Direct3D {
    /// The last frame of a window, from the top left on.
    pub(super) fn read_frame(&self, surface: SurfaceId) -> Result<Vec<[u8; 4]>, GraphicsError> {
        let surface = self.surfaces.get(&surface).ok_or("the window is closed")?;
        let frame = surface.targets.image(BlurImage::Frame);

        let description = D3D11_TEXTURE2D_DESC {
            Width: frame.width,
            Height: frame.height,
            MipLevels: 1,
            ArraySize: 1,
            Format: PIXEL_FORMAT,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_STAGING,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            ..D3D11_TEXTURE2D_DESC::default()
        };

        // SAFETY: All three images belong to the device, are equally large and have one format. The
        // mapped memory holds as many rows as the image, each as long as it says.
        unsafe {
            let copy = created(|out| {
                self.device
                    .handle
                    .CreateTexture2D(&raw const description, None, out)
            })?;

            let drawn = surface.targets.multisampled.view.GetResource()?;
            let resolved = frame.view.GetResource()?;

            self.device
                .context
                .ResolveSubresource(&resolved, 0, &drawn, 0, PIXEL_FORMAT);

            self.device.context.CopyResource(&copy, &resolved);

            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.device
                .context
                .Map(&copy, 0, D3D11_MAP_READ, 0, Some(&raw mut mapped))?;

            let pixels = (0..frame.height as usize)
                .flat_map(|row| {
                    let start = mapped.pData.byte_add(row * mapped.RowPitch as usize);
                    std::slice::from_raw_parts(start.cast::<[u8; 4]>(), frame.width as usize)
                })
                .copied()
                .collect();

            self.device.context.Unmap(&copy, 0);
            Ok(pixels)
        }
    }
}
