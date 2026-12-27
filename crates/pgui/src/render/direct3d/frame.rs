//! Draws a frame.

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D::{
    D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_INDEX_BUFFER, D3D11_BIND_VERTEX_BUFFER, D3D11_VIEWPORT, ID3D11RenderTargetView,
    ID3D11ShaderResourceView,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R32_UINT;
use windows::core::Result as DirectXResult;

use super::buffers::{ConstantBuffer, List};
use super::device::Device;
use super::shaders::{Program, Shaders};
use super::states::{States, stop_blending};
use super::targets::{Image, Targets};
use super::textures::Texture;
use crate::graphics::draw_list::Vertex;
use crate::render::backend::TextureSlots;
use crate::render::frame::Frame;
use crate::render::plan::{
    Blur, BlurImage, BlurShader, Draw, EffectUniform, FrameSize, Picture, Scissor, Step,
    ViewportUniform, steps,
};
use crate::weather::{Particle, WeatherKind};

/// The slots the shaders expect their constants in.
const VIEWPORT_SLOT: u32 = 0;
const EFFECT_SLOT: u32 = 1;

/// What a frame is drawn from, in the card's reach.
pub(super) struct FrameData {
    vertices: List<Vertex>,
    indices: List<u32>,
    particles: List<Particle>,
    viewport: ConstantBuffer<ViewportUniform>,
    effect: ConstantBuffer<EffectUniform>,
}

impl FrameData {
    pub(super) fn new(device: &Device) -> DirectXResult<Self> {
        Ok(Self {
            vertices: List::new(D3D11_BIND_VERTEX_BUFFER),
            indices: List::new(D3D11_BIND_INDEX_BUFFER),
            particles: List::new(D3D11_BIND_VERTEX_BUFFER),
            viewport: ConstantBuffer::new(device)?,
            effect: ConstantBuffer::new(device)?,
        })
    }

    /// Takes over what is new in `frame`.
    pub(super) fn upload(
        &mut self,
        device: &Device,
        frame: &Frame<'_>,
        size: FrameSize,
    ) -> DirectXResult<()> {
        if !frame.only_weather_moved {
            self.vertices.write(device, frame.draw_list.vertices())?;
            self.indices.write(device, frame.draw_list.indices())?;
        }

        if let Some((_, particles)) = frame.weather {
            self.particles.write(device, particles)?;
        }

        self.viewport.write(device, &ViewportUniform::of(size));
        Ok(())
    }
}

/// Everything that drawing a frame takes.
pub(super) struct FramePainter<'a> {
    pub(super) device: &'a Device,
    pub(super) shaders: &'a Shaders,
    pub(super) states: &'a States,
    pub(super) textures: &'a TextureSlots<Texture>,
    pub(super) targets: &'a Targets,
    pub(super) data: &'a FrameData,
    pub(super) size: FrameSize,
}

impl FramePainter<'_> {
    /// Draws `frame` into the image with several samples per pixel.
    pub(super) fn paint(&self, frame: &Frame<'_>) {
        self.bind_shapes();

        // SAFETY: The image belongs to this device.
        unsafe {
            self.device.context.ClearRenderTargetView(
                &self.targets.multisampled.target,
                &frame.clear_color.to_floats(),
            );
        }

        for step in steps(frame.draw_list, self.size, frame.backdrop) {
            match step {
                Step::Draw(draw) => self.draw(draw),
                Step::Blur(blur) => {
                    self.blur(blur);
                    self.bind_shapes();
                }
                Step::Weather => {
                    if let Some((kind, particles)) = frame.weather {
                        self.draw_weather(kind, particles.len() as u32);
                        self.bind_shapes();
                    }
                }
            }
        }
    }

    /// Makes everything ready for drawing the interface's shapes.
    fn bind_shapes(&self) {
        let context = &self.device.context;

        self.draw_into(
            &self.targets.multisampled.target,
            self.size.physical_width,
            self.size.physical_height,
        );

        self.states.bind(self.device);
        self.shaders.shapes.bind(self.device);
        self.data.vertices.bind_as_vertices(self.device);

        let viewport = self.data.viewport.buffer().clone();
        let effect = self.data.effect.buffer().clone();

        // SAFETY: Everything that is bound belongs to this device, and the context keeps it alive.
        unsafe {
            context.IASetIndexBuffer(self.data.indices.buffer(), DXGI_FORMAT_R32_UINT, 0);
            context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            context.VSSetConstantBuffers(VIEWPORT_SLOT, Some(&[Some(viewport)]));
            context.PSSetConstantBuffers(EFFECT_SLOT, Some(&[Some(effect)]));
        }
    }

    /// Has the next draws go into an image of this size.
    fn draw_into(&self, target: &ID3D11RenderTargetView, width: u32, height: u32) {
        let context = &self.device.context;

        let viewport = D3D11_VIEWPORT {
            Width: width as f32,
            Height: height as f32,
            MaxDepth: 1.0,
            ..D3D11_VIEWPORT::default()
        };

        // SAFETY: The image belongs to this device, and the context keeps it alive.
        unsafe {
            // An image can't be read while it is drawn into.
            context.PSSetShaderResources(0, Some(&[None]));
            context.OMSetRenderTargets(Some(&[Some(target.clone())]), None);
            context.RSSetViewports(Some(&[viewport]));
        }
    }

    fn draw(&self, draw: Draw) {
        let picture = match draw.picture {
            Picture::None => None,
            Picture::Blurred(image) => Some(self.targets.image(image).view.clone()),
            Picture::Texture(id) => {
                let Some(texture) = self.textures.get(id) else {
                    return;
                };

                Some(texture.view.clone())
            }
        };

        if let Some(effect) = &draw.effect {
            self.data.effect.write(self.device, effect);
        }

        self.scissor_to(draw.scissor);

        // SAFETY: Everything that is bound belongs to this device, and the indices were uploaded
        // with the list that this is a part of.
        unsafe {
            let context = &self.device.context;
            context.PSSetShader(self.shaders.of(draw.shader), None);
            context.PSSetShaderResources(0, Some(&[picture]));
            context.DrawIndexed(draw.index_count, draw.first_index, 0);
        }
    }

    fn draw_weather(&self, kind: WeatherKind, count: u32) {
        const CORNERS: u32 = 4;

        self.shaders.weather(kind).bind(self.device);
        self.data.particles.bind_as_vertices(self.device);
        self.scissor_to(Scissor::whole(self.size));

        // SAFETY: The particles that are drawn were just uploaded.
        unsafe {
            let context = &self.device.context;
            context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
            context.DrawInstanced(CORNERS, count, 0, 0);
        }
    }

    /// Blurs what is drawn so far. The next piece of glass reads the result.
    fn blur(&self, blur: Blur) {
        stop_blending(self.device);

        self.fill(
            self.targets.image(BlurImage::Frame),
            blur.frame_scissor(self.size),
            &self.shaders.resolve,
            &self.targets.multisampled.view,
        );

        for pass in blur.passes(self.size) {
            let program = match pass.shader {
                BlurShader::Halve => &self.shaders.halve,
                BlurShader::Blur => &self.shaders.blur,
            };

            self.data.effect.write(self.device, &pass.effect);
            self.fill(
                self.targets.image(pass.target),
                pass.scissor,
                program,
                &self.targets.image(pass.source).view,
            );
        }
    }

    /// Fills a part of `target` with what `program` makes of another image.
    fn fill(
        &self,
        target: &Image,
        area: Scissor,
        program: &Program,
        source: &ID3D11ShaderResourceView,
    ) {
        /// One triangle covers the whole image.
        const CORNERS: u32 = 3;

        program.bind(self.device);
        self.draw_into(&target.target, target.width, target.height);
        self.scissor_to(area);

        // SAFETY: The source belongs to this device and is not the image that is drawn into.
        unsafe {
            let context = &self.device.context;
            context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            context.PSSetShaderResources(0, Some(&[Some(source.clone())]));
            context.Draw(CORNERS, 0);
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
        unsafe { self.device.context.RSSetScissorRects(Some(&[area])) };
    }
}
