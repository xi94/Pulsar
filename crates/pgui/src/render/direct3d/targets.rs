//! The images a frame is drawn through. All of them follow the size of the window.

use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_FLAG, D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_TEXTURE2D_DESC,
    D3D11_USAGE_DEFAULT, ID3D11Device, ID3D11DeviceContext, ID3D11RenderTargetView,
    ID3D11ShaderResourceView, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::IDXGISwapChain1;
use windows::core::Result as DirectXResult;

use super::created;
use crate::render::MULTISAMPLES;
use crate::render::plan::{BLUR_LEVEL_COUNT, BlurImage, FrameSize, blur_level_size};

/// Colours blend as they are stored, so nothing converts between sRGB and linear light.
pub(super) const PIXEL_FORMAT: DXGI_FORMAT = DXGI_FORMAT_R8G8B8A8_UNORM;

/// The image that shapes are drawn into, with several samples per pixel.
pub(super) struct Multisampled {
    texture: ID3D11Texture2D,
    pub(super) target: ID3D11RenderTargetView,
}

/// An image that is drawn into and then read.
pub(super) struct Image {
    texture: ID3D11Texture2D,
    pub(super) target: ID3D11RenderTargetView,
    pub(super) view: ID3D11ShaderResourceView,
    pub(super) width: u32,
    pub(super) height: u32,
}

/// The images a frame is drawn through.
pub(super) struct Targets {
    pub(super) multisampled: Multisampled,

    /// Everything drawn so far, for the blur to start from.
    frame: Image,

    /// Two images for every level of the blur.
    levels: Vec<[Image; 2]>,
}

impl Targets {
    pub(super) fn new(device: &ID3D11Device, size: FrameSize) -> DirectXResult<Self> {
        let (width, height) = (size.physical_width.max(1), size.physical_height.max(1));

        let levels = (0..BLUR_LEVEL_COUNT)
            .map(|level| {
                let (width, height) = blur_level_size(size, level);
                Ok([
                    Image::new(device, width, height)?,
                    Image::new(device, width, height)?,
                ])
            })
            .collect::<DirectXResult<_>>()?;

        Ok(Self {
            multisampled: Multisampled::new(device, width, height)?,
            frame: Image::new(device, width, height)?,
            levels,
        })
    }

    pub(super) fn image(&self, image: BlurImage) -> &Image {
        match image {
            BlurImage::Frame => &self.frame,
            BlurImage::Level { level, copy } => &self.levels[level as usize][copy],
        }
    }

    /// Copies everything drawn so far to where the blur starts.
    pub(super) fn resolve_to_frame(&self, context: &ID3D11DeviceContext) {
        self.multisampled.resolve_to(context, &self.frame.texture);
    }

    /// Copies the finished frame to the window.
    pub(super) fn resolve_to_window(
        &self,
        context: &ID3D11DeviceContext,
        swap_chain: &IDXGISwapChain1,
    ) -> DirectXResult<()> {
        // SAFETY: The first image of a swap chain is always the one to draw into, and it is a texture.
        let window: ID3D11Texture2D = unsafe { swap_chain.GetBuffer(0)? };
        self.multisampled.resolve_to(context, &window);

        Ok(())
    }
}

impl Multisampled {
    fn new(device: &ID3D11Device, width: u32, height: u32) -> DirectXResult<Self> {
        let texture = create_texture(
            device,
            width,
            height,
            MULTISAMPLES,
            D3D11_BIND_RENDER_TARGET,
        )?;

        Ok(Self {
            target: render_target(device, &texture)?,
            texture,
        })
    }

    /// Averages the samples of every pixel into `target`, which has the same size.
    fn resolve_to(&self, context: &ID3D11DeviceContext, target: &ID3D11Texture2D) {
        // SAFETY: Both belong to the device of the context and have the same size and format.
        unsafe {
            context.ResolveSubresource(target, 0, &self.texture, 0, PIXEL_FORMAT);
        }
    }
}

impl Image {
    fn new(device: &ID3D11Device, width: u32, height: u32) -> DirectXResult<Self> {
        let usage = D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE;
        let texture = create_texture(device, width, height, 1, usage)?;

        // SAFETY: The texture was made to be read by shaders.
        let view = created(|out| unsafe { device.CreateShaderResourceView(&texture, None, out) })?;

        Ok(Self {
            target: render_target(device, &texture)?,
            view,
            texture,
            width,
            height,
        })
    }
}

fn create_texture(
    device: &ID3D11Device,
    width: u32,
    height: u32,
    samples: u32,
    usage: D3D11_BIND_FLAG,
) -> DirectXResult<ID3D11Texture2D> {
    let description = D3D11_TEXTURE2D_DESC {
        Width: width,
        Height: height,
        MipLevels: 1,
        ArraySize: 1,
        Format: PIXEL_FORMAT,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: samples,
            Quality: 0,
        },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: usage.0 as u32,
        ..D3D11_TEXTURE2D_DESC::default()
    };

    // SAFETY: The description is copied during the call.
    created(|out| unsafe { device.CreateTexture2D(&raw const description, None, out) })
}

fn render_target(
    device: &ID3D11Device,
    texture: &ID3D11Texture2D,
) -> DirectXResult<ID3D11RenderTargetView> {
    // SAFETY: The texture was made to be drawn into.
    created(|out| unsafe { device.CreateRenderTargetView(texture, None, out) })
}
