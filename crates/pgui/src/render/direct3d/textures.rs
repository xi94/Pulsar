//! Images from the application, copied to the card's memory.

use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_SHADER_RESOURCE, D3D11_BOX, D3D11_SUBRESOURCE_DATA, D3D11_TEXTURE2D_DESC,
    D3D11_USAGE_DEFAULT, ID3D11ShaderResourceView, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;
use windows::core::Result as DirectXResult;

use super::device::{Device, created};
use super::targets::PIXEL_FORMAT;
use crate::graphics::texture::{ImageData, TexelRect};

/// The largest image side that every card with Direct3D 11 can hold.
pub(super) const MAX_EXTENT: u32 = 16_384;

const BYTES_PER_PIXEL: u32 = 4;

/// An image and what shaders read it through.
pub(super) struct Texture {
    image: ID3D11Texture2D,
    pub(super) view: ID3D11ShaderResourceView,
}

impl Texture {
    pub(super) fn upload(device: &Device, image: &ImageData) -> DirectXResult<Self> {
        let description = D3D11_TEXTURE2D_DESC {
            Width: image.width,
            Height: image.height,
            MipLevels: 1 + image.smaller.len() as u32,
            ArraySize: 1,
            Format: PIXEL_FORMAT,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
            ..D3D11_TEXTURE2D_DESC::default()
        };

        let levels: Vec<_> = std::iter::once(&image.pixels)
            .chain(&image.smaller)
            .zip(0..)
            .map(|(pixels, level)| D3D11_SUBRESOURCE_DATA {
                pSysMem: pixels.as_ptr().cast(),
                SysMemPitch: (image.width >> level).max(1) * BYTES_PER_PIXEL,
                SysMemSlicePitch: 0,
            })
            .collect();

        // SAFETY: There is one entry with enough pixels for every level that the description asks
        // for.
        let image = created(|out| unsafe {
            device
                .handle
                .CreateTexture2D(&raw const description, Some(levels.as_ptr()), out)
        })?;

        // SAFETY: The texture was made to be read by shaders.
        let view =
            created(|out| unsafe { device.handle.CreateShaderResourceView(&image, None, out) })?;

        Ok(Self { image, view })
    }

    /// Replaces the pixels in `region`.
    pub(super) fn update(&self, device: &Device, region: TexelRect, pixels: &[u8]) {
        let area = D3D11_BOX {
            left: region.x,
            top: region.y,
            front: 0,
            right: region.x + region.width,
            bottom: region.y + region.height,
            back: 1,
        };

        // SAFETY: The pixels cover the region, which the caller promises, and are copied right
        // away.
        unsafe {
            device.context.UpdateSubresource(
                &self.image,
                0,
                Some(&raw const area),
                pixels.as_ptr().cast(),
                region.width * BYTES_PER_PIXEL,
                0,
            );
        }
    }
}
