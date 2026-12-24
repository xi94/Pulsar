//! A window as the Direct3D device sees it: the images that are shown and those drawn into.

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::{DXGI_STATUS_OCCLUDED, HWND};
use windows::Win32::Graphics::Direct3D11::{ID3D11Device, ID3D11DeviceContext};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_IGNORE, DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    DXGI_MWA_NO_ALT_ENTER, DXGI_PRESENT, DXGI_RGBA, DXGI_SCALING_NONE, DXGI_SCALING_STRETCH,
    DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_FLIP_DISCARD,
    DXGI_USAGE_RENDER_TARGET_OUTPUT, IDXGIDevice, IDXGIFactory2, IDXGISwapChain1,
};
use windows::core::{Interface, Result as DirectXResult};

use super::targets::{PIXEL_FORMAT, Targets};
use crate::Color;
use crate::error::GraphicsError;
use crate::render::backend::SurfaceTarget;
use crate::render::plan::FrameSize;
use crate::render::renderer::FrameStatus;

/// Windows has the compositor show one image while the next is drawn.
const IMAGES_IN_FLIGHT: u32 = 2;

/// A window and the images its frames are drawn through.
pub(super) struct Surface {
    pub(super) targets: Targets,
    swap_chain: IDXGISwapChain1,

    /// What puts the images of a transparent window on screen. Other windows show them directly.
    composition: Option<Composition>,
}

impl Surface {
    /// Gets a window ready to be drawn into.
    pub(super) fn open(
        factory: &IDXGIFactory2,
        device: &ID3D11Device,
        target: &SurfaceTarget,
    ) -> Result<Self, GraphicsError> {
        let RawWindowHandle::Win32(handle) = target.window.window_handle()?.as_raw() else {
            return Err("the window is not a Win32 window".into());
        };

        let window = HWND(handle.hwnd.get() as *mut _);

        let description = swap_chain_description(target);
        let targets = Targets::new(device, target.size)?;

        if target.is_transparent {
            // SAFETY: The device is alive, and the description is copied.
            let swap_chain = unsafe {
                factory.CreateSwapChainForComposition(device, &raw const description, None)?
            };

            return Ok(Self {
                targets,
                composition: Some(Composition::new(device, window, &swap_chain)?),
                swap_chain,
            });
        }

        // SAFETY: The window and the device are alive, and the description is copied.
        let swap_chain = unsafe {
            let swap_chain = factory.CreateSwapChainForHwnd(
                device,
                window,
                &raw const description,
                None,
                None,
            )?;

            // The app decides what Alt and Enter do.
            factory.MakeWindowAssociation(window, DXGI_MWA_NO_ALT_ENTER)?;

            swap_chain
        };

        Ok(Self {
            targets,
            swap_chain,
            composition: None,
        })
    }

    /// What the window is cleared to. Only a transparent one lets something through.
    pub(super) fn clear_color(&self, color: Color) -> [f32; 4] {
        let alpha = if self.composition.is_some() {
            color.a
        } else {
            u8::MAX
        };

        [color.r, color.g, color.b, alpha].map(|channel| f32::from(channel) / 255.0)
    }

    pub(super) fn resize(
        &mut self,
        device: &ID3D11Device,
        context: &ID3D11DeviceContext,
        size: FrameSize,
    ) -> DirectXResult<()> {
        // SAFETY: Nothing holds on to the window's images any more, which resizing them requires.
        unsafe {
            context.ClearState();
            context.Flush();
            self.swap_chain.ResizeBuffers(
                IMAGES_IN_FLIGHT,
                size.physical_width,
                size.physical_height,
                PIXEL_FORMAT,
                DXGI_SWAP_CHAIN_FLAG(0),
            )?;
        }

        self.targets = Targets::new(device, size)?;
        Ok(())
    }

    /// Shows what was drawn into the window's targets. Where the window has already grown past the
    /// picture, `behind` shows.
    pub(super) fn present(
        &self,
        context: &ID3D11DeviceContext,
        behind: [f32; 4],
        waits_for_display: bool,
    ) -> DirectXResult<FrameStatus> {
        self.targets.resolve_to_window(context, &self.swap_chain)?;

        if self.composition.is_none() {
            let [r, g, b, a] = behind;

            // SAFETY: The colour is copied.
            unsafe {
                self.swap_chain
                    .SetBackgroundColor(&DXGI_RGBA { r, g, b, a })?;
            }
        }

        let interval = u32::from(waits_for_display);
        // SAFETY: Nothing has to stay valid after the call.
        let result = unsafe { self.swap_chain.Present(interval, DXGI_PRESENT(0)) };
        if result == DXGI_STATUS_OCCLUDED {
            return Ok(FrameStatus::Skipped);
        }

        result.ok()?;
        Ok(FrameStatus::Presented)
    }
}

fn swap_chain_description(target: &SurfaceTarget) -> DXGI_SWAP_CHAIN_DESC1 {
    // A picture that is a pixel too small shows at its own size instead of being stretched, which
    // would blur all of it. The compositor's own images only come with stretching.
    let (scaling, alpha) = if target.is_transparent {
        (DXGI_SCALING_STRETCH, DXGI_ALPHA_MODE_PREMULTIPLIED)
    } else {
        (DXGI_SCALING_NONE, DXGI_ALPHA_MODE_IGNORE)
    };

    DXGI_SWAP_CHAIN_DESC1 {
        Width: target.size.physical_width.max(1),
        Height: target.size.physical_height.max(1),
        Format: PIXEL_FORMAT,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
        BufferCount: IMAGES_IN_FLIGHT,
        Scaling: scaling,
        SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
        AlphaMode: alpha,
        ..DXGI_SWAP_CHAIN_DESC1::default()
    }
}

/// Has the desktop's compositor show a swap chain in a window, with what is behind it shining
/// through. A window shows it for as long as this is alive.
struct Composition {
    _device: IDCompositionDevice,
    _target: IDCompositionTarget,
    _picture: IDCompositionVisual,
}

impl Composition {
    fn new(
        device: &ID3D11Device,
        window: HWND,
        swap_chain: &IDXGISwapChain1,
    ) -> DirectXResult<Self> {
        let dxgi_device: IDXGIDevice = device.cast()?;

        // SAFETY: The window, the device and the swap chain are alive, and the compositor keeps
        // what it needs of them.
        unsafe {
            let device: IDCompositionDevice = DCompositionCreateDevice(&dxgi_device)?;
            let target = device.CreateTargetForHwnd(window, true)?;
            let picture = device.CreateVisual()?;

            picture.SetContent(swap_chain)?;
            target.SetRoot(&picture)?;
            device.Commit()?;

            Ok(Self {
                _device: device,
                _target: target,
                _picture: picture,
            })
        }
    }
}
