//! The settings that shapes are drawn with.

use windows::Win32::Graphics::Direct3D11::{
    D3D11_BLEND_DESC, D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_ONE, D3D11_BLEND_OP_ADD,
    D3D11_BLEND_SRC_ALPHA, D3D11_COLOR_WRITE_ENABLE_ALL, D3D11_CULL_NONE, D3D11_FILL_SOLID,
    D3D11_FILTER_MIN_MAG_MIP_LINEAR, D3D11_FLOAT32_MAX, D3D11_RASTERIZER_DESC,
    D3D11_RENDER_TARGET_BLEND_DESC, D3D11_SAMPLER_DESC, D3D11_TEXTURE_ADDRESS_CLAMP,
    ID3D11BlendState, ID3D11RasterizerState, ID3D11SamplerState,
};
use windows::core::Result as DirectXResult;

use super::device::{Device, created};

/// All samples of a pixel are written.
const ALL_SAMPLES: u32 = u32::MAX;

pub(super) struct States {
    blending: ID3D11BlendState,
    rasterizer: ID3D11RasterizerState,
    sampler: ID3D11SamplerState,
}

impl States {
    pub(super) fn new(device: &Device) -> DirectXResult<Self> {
        Ok(Self {
            blending: create_blending(device)?,
            rasterizer: create_rasterizer(device)?,
            sampler: create_sampler(device)?,
        })
    }

    pub(super) fn bind(&self, device: &Device) {
        // SAFETY: All three belong to the device, and the context keeps them alive.
        unsafe {
            let context = &device.context;
            context.OMSetBlendState(&self.blending, None, ALL_SAMPLES);
            context.RSSetState(&self.rasterizer);
            context.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
        }
    }
}

/// Has the next draws replace what is there, until the states are bound again.
pub(super) fn stop_blending(device: &Device) {
    // SAFETY: Without a state, the context goes back to how it was at first.
    unsafe { device.context.OMSetBlendState(None, None, ALL_SAMPLES) };
}

/// Straight alpha blending. The alpha of what is drawn into adds up, so a frame stays opaque.
fn create_blending(device: &Device) -> DirectXResult<ID3D11BlendState> {
    let mut description = D3D11_BLEND_DESC::default();
    description.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
        BlendEnable: true.into(),
        SrcBlend: D3D11_BLEND_SRC_ALPHA,
        DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
        BlendOp: D3D11_BLEND_OP_ADD,
        SrcBlendAlpha: D3D11_BLEND_ONE,
        DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
        BlendOpAlpha: D3D11_BLEND_OP_ADD,
        RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
    };

    // SAFETY: The description is copied during the call.
    created(|out| unsafe { device.handle.CreateBlendState(&raw const description, out) })
}

fn create_rasterizer(device: &Device) -> DirectXResult<ID3D11RasterizerState> {
    let description = D3D11_RASTERIZER_DESC {
        FillMode: D3D11_FILL_SOLID,
        CullMode: D3D11_CULL_NONE,
        ScissorEnable: true.into(),
        ..D3D11_RASTERIZER_DESC::default()
    };

    // SAFETY: The description is copied during the call.
    created(|out| unsafe {
        device
            .handle
            .CreateRasterizerState(&raw const description, out)
    })
}

fn create_sampler(device: &Device) -> DirectXResult<ID3D11SamplerState> {
    let description = D3D11_SAMPLER_DESC {
        Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
        AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
        AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
        AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
        MaxAnisotropy: 1,
        MaxLOD: D3D11_FLOAT32_MAX,
        ..D3D11_SAMPLER_DESC::default()
    };

    // SAFETY: The description is copied during the call.
    created(|out| unsafe {
        device
            .handle
            .CreateSamplerState(&raw const description, out)
    })
}
