//! The graphics card and the context that draws with it.

use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS, D3D11_SDK_VERSION,
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext,
};
use windows::Win32::Graphics::Dxgi::{DXGI_ADAPTER_DESC, IDXGIDevice1, IDXGIFactory2};
use windows::core::{Error as DirectXError, Interface, Result as DirectXResult};

use crate::render::QUEUED_FRAMES;

/// An open graphics card.
pub(super) struct Device {
    pub(super) handle: ID3D11Device,
    pub(super) context: ID3D11DeviceContext,
    pub(super) factory: IDXGIFactory2,
    pub(super) name: String,
}

impl Device {
    /// Opens the card that Windows prefers for this program.
    pub(super) fn open() -> DirectXResult<Self> {
        let (handle, context) = create_device()?;
        let dxgi_device: IDXGIDevice1 = handle.cast()?;

        // SAFETY: The device was just created, and every adapter belongs to a factory. The other
        // calls only copy numbers and the description.
        unsafe {
            dxgi_device.SetMaximumFrameLatency(QUEUED_FRAMES)?;
            let adapter = dxgi_device.GetAdapter()?;

            Ok(Self {
                name: name_of(&adapter.GetDesc()?),
                factory: adapter.GetParent()?,
                handle,
                context,
            })
        }
    }

    /// Has the card let go of everything that it was drawing with. Until then, a window's images
    /// can neither be resized nor freed. The next frame binds what it needs again.
    pub(super) fn let_go(&self) {
        // SAFETY: Neither call takes anything.
        unsafe {
            self.context.ClearState();
            self.context.Flush();
        }
    }
}

/// Runs a call that hands out an object through a pointer.
pub(super) fn created<T>(
    create: impl FnOnce(Option<*mut Option<T>>) -> DirectXResult<()>,
) -> DirectXResult<T> {
    let mut object = None;
    create(Some(&raw mut object))?;

    object.ok_or_else(DirectXError::empty)
}

fn create_device() -> DirectXResult<(ID3D11Device, ID3D11DeviceContext)> {
    let mut context = None;

    // SAFETY: Every pointer is valid for the call, and no software driver is asked for.
    let device = created(|device| unsafe {
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            // Handing frames this small to threads of the driver costs more than it saves.
            D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS,
            Some(&[D3D_FEATURE_LEVEL_11_0]),
            D3D11_SDK_VERSION,
            device,
            None,
            Some(&raw mut context),
        )
    })?;

    Ok((device, context.ok_or_else(DirectXError::empty)?))
}

fn name_of(description: &DXGI_ADAPTER_DESC) -> String {
    let name = description.Description.split(|&unit| unit == 0).next();
    String::from_utf16_lossy(name.unwrap_or_default())
}
