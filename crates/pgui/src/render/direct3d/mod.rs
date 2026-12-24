//! Drawing with Direct3D 11.
//!
//! Frames are drawn into an image with several samples per pixel. They are averaged for every blur
//! behind glass, and at the end into the window's own image.

#![expect(
    unsafe_code,
    reason = "Direct3D is a C++ API, so every call into it is unsafe"
)]

mod buffers;
mod shaders;
mod surface;
mod targets;

use std::collections::HashMap;

use buffers::{ConstantBuffer, DynamicBuffer};
use shaders::{Program, Shaders};
use surface::Surface;
use targets::{Image, PIXEL_FORMAT, Targets};
use windows::Win32::Foundation::{HMODULE, RECT};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST,
    D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_INDEX_BUFFER, D3D11_BIND_SHADER_RESOURCE, D3D11_BIND_VERTEX_BUFFER,
    D3D11_BLEND_DESC, D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_ONE, D3D11_BLEND_OP_ADD,
    D3D11_BLEND_SRC_ALPHA, D3D11_BOX, D3D11_COLOR_WRITE_ENABLE_ALL,
    D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS, D3D11_CULL_NONE,
    D3D11_FILL_SOLID, D3D11_FILTER_MIN_MAG_MIP_LINEAR, D3D11_FLOAT32_MAX, D3D11_RASTERIZER_DESC,
    D3D11_RENDER_TARGET_BLEND_DESC, D3D11_SAMPLER_DESC, D3D11_SDK_VERSION, D3D11_SUBRESOURCE_DATA,
    D3D11_TEXTURE_ADDRESS_CLAMP, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT, D3D11_VIEWPORT,
    D3D11CreateDevice, ID3D11BlendState, ID3D11Device, ID3D11DeviceContext, ID3D11RasterizerState,
    ID3D11RenderTargetView, ID3D11SamplerState, ID3D11ShaderResourceView, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R32_UINT, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{DXGI_ADAPTER_DESC, IDXGIDevice1, IDXGIFactory2};
use windows::core::{Error as DirectXError, Interface, Result as DirectXResult};

use crate::error::{Error, GraphicsError, Result};
use crate::graphics::draw_list::{DrawCommand, DrawList, ShaderKind, Vertex};
use crate::graphics::texture::{ImageData, TexelRect, TextureId};
use crate::render::backend::{Backend, SurfaceId, SurfaceTarget, TextureSlots};
use crate::render::plan::{
    Blur, BlurImage, BlurShader, EffectUniform, FrameSize, Scissor, Step, ViewportUniform,
    blur_plan, scissor_for, steps,
};
use crate::render::renderer::{Frame, FrameStatus, RendererSettings};
use crate::weather::{Particle, WeatherKind};

/// The largest image side that every GPU with Direct3D 11 can hold.
const MAX_EXTENT: u32 = 16_384;

const BYTES_PER_PIXEL: u32 = 4;

/// The slots the shaders expect their constants in.
const VIEWPORT_SLOT: u32 = 0;
const EFFECT_SLOT: u32 = 1;

/// All samples of a pixel are written.
const ALL_SAMPLES: u32 = u32::MAX;

struct TextureEntry {
    texture: ID3D11Texture2D,
    view: ID3D11ShaderResourceView,
}

/// A Direct3D 11 device and the windows it draws into.
pub(crate) struct Direct3D {
    adapter_name: String,
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    factory: IDXGIFactory2,
    surfaces: HashMap<SurfaceId, Surface>,

    shaders: Shaders,
    blending: ID3D11BlendState,
    rasterizer: ID3D11RasterizerState,
    sampler: ID3D11SamplerState,

    viewport: ConstantBuffer<ViewportUniform>,
    effect: ConstantBuffer<EffectUniform>,
    vertices: DynamicBuffer<Vertex>,
    indices: DynamicBuffer<u32>,
    particles: DynamicBuffer<Particle>,

    textures: TextureSlots<TextureEntry>,
}

impl Direct3D {
    /// Starts a device that draws into `main`.
    ///
    /// # Errors
    ///
    /// Fails when the system has no GPU driver with Direct3D 11 or it cannot draw into the window.
    pub(crate) fn start(
        main: &SurfaceTarget,
        settings: RendererSettings,
    ) -> Result<Self, GraphicsError> {
        let (device, context) = create_device()?;

        let dxgi_device: IDXGIDevice1 = device.cast()?;
        // SAFETY: The device was just created and is alive.
        let adapter = unsafe {
            dxgi_device.SetMaximumFrameLatency(settings.frame_latency)?;
            dxgi_device.GetAdapter()?
        };

        // SAFETY: The adapter is alive, and the call only copies its description.
        let description = unsafe { adapter.GetDesc()? };
        // SAFETY: Every adapter belongs to a factory, which this only looks up.
        let factory: IDXGIFactory2 = unsafe { adapter.GetParent()? };

        let main = Surface::open(&factory, &device, main)?;

        Ok(Self {
            adapter_name: adapter_name(&description),
            shaders: Shaders::new(&device)?,
            blending: create_blending(&device)?,
            rasterizer: create_rasterizer(&device)?,
            sampler: create_sampler(&device)?,

            viewport: ConstantBuffer::new(&device)?,
            effect: ConstantBuffer::new(&device)?,
            vertices: DynamicBuffer::new(D3D11_BIND_VERTEX_BUFFER),
            indices: DynamicBuffer::new(D3D11_BIND_INDEX_BUFFER),
            particles: DynamicBuffer::new(D3D11_BIND_VERTEX_BUFFER),

            textures: TextureSlots::default(),
            surfaces: HashMap::from([(SurfaceId::MAIN, main)]),

            device,
            context,
            factory,
        })
    }

    fn draw(
        &mut self,
        surface: SurfaceId,
        frame: &Frame<'_>,
        size: FrameSize,
        waits_for_display: bool,
    ) -> DirectXResult<FrameStatus> {
        if !frame.only_weather_moved {
            self.upload(frame.draw_list)?;
        }

        if let Some((_, particles)) = frame.weather {
            self.particles
                .write(&self.device, &self.context, particles)?;
        }

        let Some(surface) = self.surfaces.get(&surface) else {
            return Ok(FrameStatus::Skipped);
        };

        let clear = surface.clear_color(frame.clear_color);

        self.viewport
            .write(&self.context, &ViewportUniform::of(size));

        self.bind_frame(&surface.targets, size);

        // SAFETY: The image belongs to this device.
        unsafe {
            self.context
                .ClearRenderTargetView(&surface.targets.multisampled.target, &clear);
        }

        self.draw_commands(&surface.targets, frame, size);
        surface.present(&self.context, clear, waits_for_display)
    }

    fn upload(&mut self, list: &DrawList) -> DirectXResult<()> {
        self.vertices
            .write(&self.device, &self.context, list.vertices())?;

        self.indices
            .write(&self.device, &self.context, list.indices())
    }

    fn draw_commands(&self, targets: &Targets, frame: &Frame<'_>, size: FrameSize) {
        for step in steps(frame.draw_list, size) {
            match step {
                Step::Draw(command) => self.draw_command(targets, command, frame, size),
                Step::Blur(blur) => {
                    self.blur(targets, blur, size);
                    self.bind_frame(targets, size);
                }
                Step::Weather => {
                    if let Some((kind, particles)) = frame.weather {
                        self.draw_weather(kind, particles.len() as u32, size);
                        self.bind_frame(targets, size);
                    }
                }
            }
        }
    }

    /// Makes everything ready for drawing the interface's shapes.
    fn bind_frame(&self, targets: &Targets, size: FrameSize) {
        let context = &self.context;

        self.bind_target(
            &targets.multisampled.target,
            size.physical_width,
            size.physical_height,
        );

        self.shaders.shapes.bind(context);
        self.vertices.bind_as_vertices(context);

        // SAFETY: Everything that is bound belongs to this device, and the context keeps it alive.
        unsafe {
            context.IASetIndexBuffer(self.indices.buffer(), DXGI_FORMAT_R32_UINT, 0);
            context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            context
                .VSSetConstantBuffers(VIEWPORT_SLOT, Some(&[Some(self.viewport.buffer().clone())]));

            context.PSSetConstantBuffers(EFFECT_SLOT, Some(&[Some(self.effect.buffer().clone())]));
            context.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            context.OMSetBlendState(&self.blending, None, ALL_SAMPLES);
            context.RSSetState(&self.rasterizer);
        }
    }

    fn bind_target(&self, target: &ID3D11RenderTargetView, width: u32, height: u32) {
        let viewport = D3D11_VIEWPORT {
            Width: width as f32,
            Height: height as f32,
            MaxDepth: 1.0,
            ..D3D11_VIEWPORT::default()
        };

        // SAFETY: The image belongs to this device, and the context keeps it alive.
        unsafe {
            // An image can't be read while it is drawn into.
            self.context.PSSetShaderResources(0, Some(&[None]));
            self.context
                .OMSetRenderTargets(Some(&[Some(target.clone())]), None);

            self.context.RSSetViewports(Some(&[viewport]));
        }
    }

    fn draw_command(
        &self,
        targets: &Targets,
        command: &DrawCommand,
        frame: &Frame<'_>,
        size: FrameSize,
    ) {
        let image = match command.shader {
            ShaderKind::Textured => {
                let Some(entry) = command.texture.and_then(|id| self.textures.get(id)) else {
                    return;
                };

                Some(entry.view.clone())
            }
            ShaderKind::BackdropBlur => {
                let plan = blur_plan(size, command.rounded_box.edge_width);
                Some(targets.image(plan.result()).view.clone())
            }
            _ => None,
        };

        let scissor = scissor_for(size, command.clip);
        if scissor.width == 0 || scissor.height == 0 {
            return;
        }

        if let Some(effect) = EffectUniform::of(command, size, frame.backdrop) {
            self.effect.write(&self.context, &effect);
        }

        self.scissor_to(scissor);

        // SAFETY: Everything that is bound belongs to this device, and the indices were uploaded
        // with the draw list this command is from.
        unsafe {
            self.context
                .PSSetShader(self.shaders.of(command.shader), None);

            self.context.PSSetShaderResources(0, Some(&[image]));
            self.context
                .DrawIndexed(command.index_count, command.index_offset, 0);
        }
    }

    fn draw_weather(&self, kind: WeatherKind, count: u32, size: FrameSize) {
        const CORNERS: u32 = 4;

        if count == 0 {
            return;
        }

        self.shaders.weather(kind).bind(&self.context);
        self.particles.bind_as_vertices(&self.context);
        self.scissor_to(scissor_for(size, None));

        // SAFETY: The particles that are drawn were just uploaded.
        unsafe {
            self.context
                .IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);

            self.context.DrawInstanced(CORNERS, count, 0, 0);
        }
    }

    fn scissor_to(&self, scissor: Scissor) {
        let area = RECT {
            left: scissor.x as i32,
            top: scissor.y as i32,
            right: (scissor.x + scissor.width) as i32,
            bottom: (scissor.y + scissor.height) as i32,
        };

        // SAFETY: The rectangle is copied during the call.
        unsafe { self.context.RSSetScissorRects(Some(&[area])) };
    }

    /// Blurs what is drawn so far. The next piece of glass reads the result.
    fn blur(&self, targets: &Targets, blur: Blur, size: FrameSize) {
        // SAFETY: Blending is only switched off, and the topology is one that exists.
        unsafe {
            self.context
                .IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);

            self.context.OMSetBlendState(None, None, ALL_SAMPLES);
        }

        self.fill(
            targets.image(BlurImage::Frame),
            blur.frame_scissor(size),
            &self.shaders.resolve,
            &targets.multisampled.view,
        );

        for pass in blur.passes(size) {
            let program = match pass.shader {
                BlurShader::Halve => &self.shaders.halve,
                BlurShader::Blur => &self.shaders.blur,
            };

            self.effect
                .write(&self.context, &EffectUniform::blur_pass(pass));

            self.fill(
                targets.image(pass.target),
                pass.scissor,
                program,
                &targets.image(pass.source).view,
            );
        }
    }

    /// Fills a part of `target` with what `program` makes of another image.
    fn fill(
        &self,
        target: &Image,
        scissor: Scissor,
        program: &Program,
        source: &ID3D11ShaderResourceView,
    ) {
        /// One triangle covers the whole image.
        const CORNERS: u32 = 3;

        program.bind(&self.context);
        self.bind_target(&target.target, target.width, target.height);
        self.scissor_to(scissor);

        // SAFETY: The source belongs to this device and is not the image that is drawn into.
        unsafe {
            self.context
                .PSSetShaderResources(0, Some(&[Some(source.clone())]));

            self.context.Draw(CORNERS, 0);
        }
    }

    fn upload_texture(&self, image: &ImageData) -> DirectXResult<TextureEntry> {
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
        let texture = created(|out| unsafe {
            self.device
                .CreateTexture2D(&raw const description, Some(levels.as_ptr()), out)
        })?;

        // SAFETY: The texture was made to be read by shaders.
        let view =
            created(|out| unsafe { self.device.CreateShaderResourceView(&texture, None, out) })?;

        Ok(TextureEntry { texture, view })
    }
}

impl Backend for Direct3D {
    fn adapter_name(&self) -> &str {
        &self.adapter_name
    }

    fn open_surface(
        &mut self,
        surface: SurfaceId,
        target: &SurfaceTarget,
    ) -> Result<(), GraphicsError> {
        let opened = Surface::open(&self.factory, &self.device, target)?;
        self.surfaces.insert(surface, opened);

        Ok(())
    }

    fn close_surface(&mut self, surface: SurfaceId) {
        self.surfaces.remove(&surface);

        // The device lets go of the window's images only once it has nothing left to do with them.
        // SAFETY: The next frame binds everything it needs again.
        unsafe {
            self.context.ClearState();
            self.context.Flush();
        }
    }

    fn resize(&mut self, surface: SurfaceId, size: FrameSize) -> Result<(), GraphicsError> {
        if let Some(surface) = self.surfaces.get_mut(&surface) {
            surface.resize(&self.device, &self.context, size)?;
        }

        Ok(())
    }

    fn render(
        &mut self,
        surface: SurfaceId,
        frame: &Frame<'_>,
        size: FrameSize,
        waits_for_display: bool,
    ) -> Result<FrameStatus, GraphicsError> {
        Ok(self.draw(surface, frame, size, waits_for_display)?)
    }

    fn create_texture(&mut self, image: &ImageData) -> Result<TextureId> {
        if image.width > MAX_EXTENT || image.height > MAX_EXTENT {
            return Err(Error::TextureTooLarge {
                width: image.width,
                height: image.height,
            });
        }

        let entry = self
            .upload_texture(image)
            .map_err(|error| Error::CreateTexture(error.into()))?;

        Ok(self.textures.insert(entry))
    }

    fn update_texture(&mut self, id: TextureId, region: TexelRect, pixels: &[u8]) {
        let Some(entry) = self.textures.get(id) else {
            return;
        };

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
            self.context.UpdateSubresource(
                &entry.texture,
                0,
                Some(&raw const area),
                pixels.as_ptr().cast(),
                region.width * BYTES_PER_PIXEL,
                0,
            );
        }
    }

    fn destroy_texture(&mut self, id: TextureId) {
        self.textures.remove(id);
    }
}

/// Runs a call that hands out an object through a pointer.
fn created<T>(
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

/// Straight alpha blending. The alpha of what is drawn into adds up, so a frame stays opaque.
fn create_blending(device: &ID3D11Device) -> DirectXResult<ID3D11BlendState> {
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
    created(|out| unsafe { device.CreateBlendState(&raw const description, out) })
}

fn create_rasterizer(device: &ID3D11Device) -> DirectXResult<ID3D11RasterizerState> {
    let description = D3D11_RASTERIZER_DESC {
        FillMode: D3D11_FILL_SOLID,
        CullMode: D3D11_CULL_NONE,
        ScissorEnable: true.into(),
        ..D3D11_RASTERIZER_DESC::default()
    };

    // SAFETY: The description is copied during the call.
    created(|out| unsafe { device.CreateRasterizerState(&raw const description, out) })
}

fn create_sampler(device: &ID3D11Device) -> DirectXResult<ID3D11SamplerState> {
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
    created(|out| unsafe { device.CreateSamplerState(&raw const description, out) })
}

fn adapter_name(description: &DXGI_ADAPTER_DESC) -> String {
    let name = description.Description.split(|&unit| unit == 0).next();
    String::from_utf16_lossy(name.unwrap_or_default())
}
