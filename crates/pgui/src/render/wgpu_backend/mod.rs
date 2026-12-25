//! Drawing through wgpu, which speaks Metal, Vulkan and OpenGL.

mod arena;
mod pipelines;
mod targets;
mod textures;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use arena::UniformArena;
use pipelines::{Layouts, Pipelines};
use targets::RenderTargets;
use textures::TextureEntry;

use crate::error::{Error, GraphicsError, Result};
use crate::graphics::draw_list::{DrawCommand, DrawList, ShaderKind};
use crate::graphics::texture::{ImageData, TexelRect, TextureId};
use crate::render::backend::{Backend, SurfaceId, SurfaceTarget, TextureSlots};
use crate::render::plan::{
    Blur, BlurPass, BlurShader, EffectUniform, FrameSize, Scissor, Step, ViewportUniform,
    blur_plan, scissor_for, steps,
};
use crate::render::renderer::{Frame, FrameStatus, GraphicsApi, RendererSettings};
use crate::weather::{Particle, WeatherKind};

/// A [`Step`] whose uniforms are in the frame's buffer.
#[derive(Debug, Clone, Copy)]
enum PreparedStep {
    /// Draw the command with its effect uniforms at `effect`.
    Draw {
        command: DrawCommand,
        effect: u32,
    },

    /// Run these passes of the frame's blurs.
    Blur {
        first_pass: usize,
        passes: usize,
    },

    Weather,
}

/// Grow-only GPU buffer.
struct DynamicBuffer {
    buffer: wgpu::Buffer,
    usage: wgpu::BufferUsages,
    label: &'static str,
}

impl DynamicBuffer {
    fn new(
        device: &wgpu::Device,
        usage: wgpu::BufferUsages,
        size: u64,
        label: &'static str,
    ) -> Self {
        let usage = usage | wgpu::BufferUsages::COPY_DST;
        Self {
            buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            }),
            usage,
            label,
        }
    }

    /// Uploads `bytes`, first replacing the buffer with a larger one if needed. Returns whether it
    /// was replaced.
    fn write(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, bytes: &[u8]) -> bool {
        let needed = bytes.len() as u64;
        debug_assert!(
            needed.is_multiple_of(wgpu::COPY_BUFFER_ALIGNMENT),
            "vertices, indices and uniforms are made of 4-byte values"
        );

        let grown = needed > self.buffer.size();

        if grown {
            let size = needed.next_power_of_two();
            self.buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(self.label),
                size,
                usage: self.usage,
                mapped_at_creation: false,
            });
        }

        if !bytes.is_empty() {
            queue.write_buffer(&self.buffer, 0, bytes);
        }

        grown
    }
}

/// The reason the device was lost, once it was. The driver reports it from any thread.
type LossReason = Arc<Mutex<Option<String>>>;

/// A window and the images its frames are drawn through.
struct WindowSurface {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    targets: RenderTargets,
    is_transparent: bool,
}

/// A wgpu device and the windows it draws into.
pub(crate) struct WgpuBackend {
    adapter_name: String,
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    surfaces: HashMap<SurfaceId, WindowSurface>,
    settings: RendererSettings,
    loss: LossReason,

    /// The pixel format of the main window, which every other one has to offer as well.
    format: wgpu::TextureFormat,

    layouts: Layouts,
    pipelines: Pipelines,
    sampler: wgpu::Sampler,
    textures: TextureSlots<TextureEntry>,

    /// A stand-in for shaders that do not read a texture.
    no_texture: wgpu::BindGroup,

    vertices: DynamicBuffer,
    indices: DynamicBuffer,
    uniforms: DynamicBuffer,
    particles: DynamicBuffer,
    frame_bind_group: wgpu::BindGroup,
    effect_bind_group: wgpu::BindGroup,

    arena: UniformArena,
    steps: Vec<PreparedStep>,

    /// The passes of every blur in the frame, each with where its uniforms are.
    blur_passes: Vec<(BlurPass, u32)>,
}

impl WgpuBackend {
    /// Starts a device that draws into `main`.
    ///
    /// # Errors
    ///
    /// Fails when no driver for `api` can draw into the window.
    pub(crate) fn start(
        api: GraphicsApi,
        main: &SurfaceTarget,
        settings: RendererSettings,
    ) -> Result<Self, GraphicsError> {
        let mut descriptor =
            wgpu::InstanceDescriptor::new_with_display_handle(Box::new(main.window.clone()))
                .with_env();

        descriptor.backends = backends(api);
        descriptor.flags = wgpu::InstanceFlags::from_build_config().with_env();

        let instance = wgpu::Instance::new(descriptor);
        let surface = instance.create_surface(main.window.clone())?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            force_fallback_adapter: false,
            compatible_surface: Some(&surface),
            apply_limit_buckets: false,
        }))?;

        let (device, queue) = open_device(&adapter)?;
        let loss = watch_for_loss(&device);

        let format = window_format(&surface, &adapter)?;
        let view_format = format.remove_srgb_suffix();

        let layouts = Layouts::new(&device);
        let pipelines = Pipelines::new(&device, &layouts, view_format);
        let sampler = linear_sampler(&device);

        let no_texture = TextureEntry::upload(
            &device,
            &queue,
            &layouts.texture,
            &ImageData::new(1, 1, vec![u8::MAX; 4]),
        )
        .bind_group;

        let vertices = DynamicBuffer::new(
            &device,
            wgpu::BufferUsages::VERTEX,
            1 << 20,
            "pgui vertices",
        );

        let indices =
            DynamicBuffer::new(&device, wgpu::BufferUsages::INDEX, 1 << 19, "pgui indices");

        let uniforms = DynamicBuffer::new(
            &device,
            wgpu::BufferUsages::UNIFORM,
            1 << 16,
            "pgui uniforms",
        );

        let particles = DynamicBuffer::new(
            &device,
            wgpu::BufferUsages::VERTEX,
            1 << 15,
            "pgui particles",
        );

        let (frame_bind_group, effect_bind_group) =
            uniform_bind_groups(&device, &layouts, &uniforms.buffer, &sampler);

        let arena = UniformArena::new(device.limits().min_uniform_buffer_offset_alignment);

        let mut backend = Self {
            adapter_name: adapter.get_info().name,
            instance,
            adapter,
            device,
            queue,
            surfaces: HashMap::new(),
            settings,
            loss,
            format,
            layouts,
            pipelines,
            sampler,
            textures: TextureSlots::default(),
            no_texture,
            vertices,
            indices,
            uniforms,
            particles,
            frame_bind_group,
            effect_bind_group,
            arena,
            steps: Vec::new(),
            blur_passes: Vec::new(),
        };

        let main = backend.configure(surface, main);
        backend.surfaces.insert(SurfaceId::MAIN, main);

        Ok(backend)
    }

    /// Gets a window ready to be drawn into.
    fn configure(&self, surface: wgpu::Surface<'static>, target: &SurfaceTarget) -> WindowSurface {
        let present_mode = if self.settings.vsync {
            wgpu::PresentMode::AutoVsync
        } else {
            wgpu::PresentMode::AutoNoVsync
        };

        let alpha_mode = if target.is_transparent {
            let offered = surface.get_capabilities(&self.adapter).alpha_modes;
            transparent_mode(&offered)
        } else {
            wgpu::CompositeAlphaMode::Auto
        };

        let view_format = self.view_format();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: self.format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: target.size.physical_width.max(1),
            height: target.size.physical_height.max(1),
            present_mode,
            desired_maximum_frame_latency: self.settings.frame_latency.max(1),
            alpha_mode,
            view_formats: if view_format == self.format {
                vec![]
            } else {
                vec![view_format]
            },
        };

        surface.configure(&self.device, &config);

        WindowSurface {
            surface,
            config,
            targets: self.targets_for(target.size),
            is_transparent: target.is_transparent,
        }
    }

    fn targets_for(&self, size: FrameSize) -> RenderTargets {
        RenderTargets::new(
            &self.device,
            &self.layouts.texture,
            size,
            self.view_format(),
        )
    }

    fn view_format(&self) -> wgpu::TextureFormat {
        self.format.remove_srgb_suffix()
    }

    /// Puts every uniform block that the frame binds in one place, step by step.
    fn prepare_steps(&mut self, frame: &Frame<'_>, size: FrameSize) {
        self.arena.clear();
        self.steps.clear();
        self.blur_passes.clear();

        // The push has to stay outside the assertion, which release builds leave out entirely.
        let viewport_offset = self.arena.push(&ViewportUniform::of(size));
        debug_assert_eq!(
            viewport_offset, 0,
            "the viewport is always bound at offset zero"
        );

        let no_effect = self.arena.push(&EffectUniform::default());

        for step in steps(frame.draw_list, size) {
            let prepared = match step {
                Step::Draw(&command) => PreparedStep::Draw {
                    command,
                    effect: EffectUniform::of(&command, size, frame.backdrop)
                        .map_or(no_effect, |effect| self.arena.push(&effect)),
                },
                Step::Blur(blur) => self.prepare_blur(blur, size),
                Step::Weather => PreparedStep::Weather,
            };

            self.steps.push(prepared);
        }
    }

    fn prepare_blur(&mut self, blur: Blur, size: FrameSize) -> PreparedStep {
        let first_pass = self.blur_passes.len();

        for pass in blur.passes(size) {
            let uniform = self.arena.push(&EffectUniform::blur_pass(pass));
            self.blur_passes.push((pass, uniform));
        }

        PreparedStep::Blur {
            first_pass,
            passes: self.blur_passes.len() - first_pass,
        }
    }

    fn upload(&mut self, list: &DrawList) {
        self.vertices.write(
            &self.device,
            &self.queue,
            bytemuck::cast_slice(list.vertices()),
        );

        self.indices.write(
            &self.device,
            &self.queue,
            bytemuck::cast_slice(list.indices()),
        );

        if self
            .uniforms
            .write(&self.device, &self.queue, self.arena.bytes())
        {
            (self.frame_bind_group, self.effect_bind_group) = uniform_bind_groups(
                &self.device,
                &self.layouts,
                &self.uniforms.buffer,
                &self.sampler,
            );
        }
    }

    fn encode_frame(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        surface: &WindowSurface,
        frame: &Frame<'_>,
        size: FrameSize,
        target: &wgpu::TextureView,
    ) {
        let clear = frame.clear_color;
        let mut load = wgpu::LoadOp::Clear(wgpu::Color {
            r: f64::from(clear.r) / 255.0,
            g: f64::from(clear.g) / 255.0,
            b: f64::from(clear.b) / 255.0,
            a: if surface.is_transparent {
                f64::from(clear.a) / 255.0
            } else {
                1.0
            },
        });

        for segment in self
            .steps
            .split_inclusive(|step| matches!(step, PreparedStep::Blur { .. }))
        {
            let (draws, blur) = match segment.split_last() {
                Some((PreparedStep::Blur { first_pass, passes }, draws)) => {
                    let end = first_pass + passes;
                    (draws, &self.blur_passes[*first_pass..end])
                }
                _ => (segment, &[][..]),
            };

            // Glass at the very start still blurs a cleared frame, so this runs without draws too.
            self.encode_draws(encoder, &surface.targets, frame, size, draws, target, load);
            load = wgpu::LoadOp::Load;

            for (pass, uniform) in blur {
                let pipeline = match pass.shader {
                    BlurShader::Halve => &self.pipelines.downsample,
                    BlurShader::Blur => &self.pipelines.blur,
                };

                let source = &surface.targets.image(pass.source).bind_group;
                let target = &surface.targets.image(pass.target).view;

                self.encode_fullscreen(encoder, pipeline, target, source, *uniform, pass.scissor);
            }
        }
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "all of them are pieces of the one frame that is encoded"
    )]
    fn encode_draws(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        targets: &RenderTargets,
        frame: &Frame<'_>,
        size: FrameSize,
        steps: &[PreparedStep],
        target: &wgpu::TextureView,
        load: wgpu::LoadOp<wgpu::Color>,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("pgui shapes"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &targets.multisampled,
                depth_slice: None,
                resolve_target: Some(target),
                ops: wgpu::Operations {
                    load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..wgpu::RenderPassDescriptor::default()
        });

        if steps.is_empty() {
            return;
        }

        pass.set_vertex_buffer(0, self.vertices.buffer.slice(..));
        pass.set_index_buffer(self.indices.buffer.slice(..), wgpu::IndexFormat::Uint32);
        pass.set_bind_group(0, &self.frame_bind_group, &[0]);

        for step in steps {
            let (command, effect) = match step {
                PreparedStep::Draw { command, effect } => (command, *effect),
                PreparedStep::Weather => {
                    self.draw_weather(&mut pass, frame.weather, size);
                    continue;
                }
                PreparedStep::Blur { .. } => continue,
            };

            let scissor = scissor_for(size, command.clip);
            if scissor.width == 0 || scissor.height == 0 {
                continue;
            }

            let texture = match command.shader {
                ShaderKind::Textured => {
                    let Some(entry) = command.texture.and_then(|id| self.textures.get(id)) else {
                        continue;
                    };
                    &entry.bind_group
                }
                ShaderKind::BackdropBlur => {
                    let plan = blur_plan(size, command.rounded_box.edge_width);
                    &targets.image(plan.result()).bind_group
                }
                _ => &self.no_texture,
            };

            pass.set_pipeline(self.pipelines.shape(command.shader));
            pass.set_bind_group(1, texture, &[]);
            pass.set_bind_group(2, &self.effect_bind_group, &[effect]);
            pass.set_scissor_rect(scissor.x, scissor.y, scissor.width, scissor.height);
            pass.draw_indexed(
                command.index_offset..command.index_offset + command.index_count,
                0,
                0..1,
            );
        }
    }

    fn draw_weather(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        weather: Option<(WeatherKind, &[Particle])>,
        size: FrameSize,
    ) {
        let Some((kind, particles)) = weather.filter(|(_, particles)| !particles.is_empty()) else {
            return;
        };

        // The bind groups of the background before it stay in place.
        pass.set_pipeline(self.pipelines.weather(kind));
        pass.set_scissor_rect(0, 0, size.physical_width, size.physical_height);
        pass.set_vertex_buffer(0, self.particles.buffer.slice(..));
        pass.draw(0..4, 0..particles.len() as u32);

        pass.set_vertex_buffer(0, self.vertices.buffer.slice(..));
    }

    fn encode_fullscreen(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        pipeline: &wgpu::RenderPipeline,
        target: &wgpu::TextureView,
        source: &wgpu::BindGroup,
        effect: u32,
        scissor: Scissor,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("pgui fullscreen"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..wgpu::RenderPassDescriptor::default()
        });

        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.frame_bind_group, &[0]);
        pass.set_bind_group(1, source, &[]);
        pass.set_bind_group(2, &self.effect_bind_group, &[effect]);
        pass.set_scissor_rect(scissor.x, scissor.y, scissor.width, scissor.height);
        pass.draw(0..3, 0..1);
    }
}

impl Backend for WgpuBackend {
    fn adapter_name(&self) -> &str {
        &self.adapter_name
    }

    fn open_surface(
        &mut self,
        surface: SurfaceId,
        target: &SurfaceTarget,
    ) -> Result<(), GraphicsError> {
        let opened = self.instance.create_surface(target.window.clone())?;
        let formats = opened.get_capabilities(&self.adapter).formats;
        if !formats.contains(&self.format) {
            return Err("the window does not offer the pixel format of the main one".into());
        }

        let opened = self.configure(opened, target);
        self.surfaces.insert(surface, opened);

        Ok(())
    }

    fn close_surface(&mut self, surface: SurfaceId) {
        self.surfaces.remove(&surface);
    }

    fn resize(&mut self, surface: SurfaceId, size: FrameSize) -> Result<(), GraphicsError> {
        let targets = self.targets_for(size);

        if let Some(surface) = self.surfaces.get_mut(&surface) {
            surface.config.width = size.physical_width;
            surface.config.height = size.physical_height;
            surface.surface.configure(&self.device, &surface.config);
            surface.targets = targets;
        }

        Ok(())
    }

    fn render(
        &mut self,
        surface: SurfaceId,
        frame: &Frame<'_>,
        size: FrameSize,
        // Whether a window waits is decided here when it opens.
        _waits_for_display: bool,
    ) -> Result<FrameStatus, GraphicsError> {
        let loss = self
            .loss
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();

        if let Some(reason) = loss {
            return Err(reason.into());
        }

        if !frame.only_weather_moved {
            self.prepare_steps(frame, size);
            self.upload(frame.draw_list);
        }

        if let Some((_, particles)) = frame.weather {
            let bytes = bytemuck::cast_slice(particles);
            self.particles.write(&self.device, &self.queue, bytes);
        }

        let Some(surface) = self.surfaces.get(&surface) else {
            return Ok(FrameStatus::Skipped);
        };

        let surface_texture = match surface.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture) => texture,
            wgpu::CurrentSurfaceTexture::Suboptimal(texture) => {
                // Draw this one, then reconfigure so the next frame matches the window again.
                surface.surface.configure(&self.device, &surface.config);
                texture
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                surface.surface.configure(&self.device, &surface.config);
                return Ok(FrameStatus::Skipped);
            }
            other => {
                tracing::debug!(reason = ?other, "skipping a frame");
                return Ok(FrameStatus::Skipped);
            }
        };

        let surface_view = surface_texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor {
                format: Some(self.view_format()),
                ..wgpu::TextureViewDescriptor::default()
            });

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("pgui frame"),
            });

        let uses_glass = self
            .steps
            .iter()
            .any(|step| matches!(step, PreparedStep::Blur { .. }));

        // Glass samples what is already drawn, which a window's own texture cannot provide, so
        // frames with glass resolve into an offscreen texture and copy it to the window at the end.
        let target = if uses_glass {
            &surface.targets.frame.view
        } else {
            &surface_view
        };

        self.encode_frame(&mut encoder, surface, frame, size, target);

        if uses_glass {
            self.encode_fullscreen(
                &mut encoder,
                &self.pipelines.blit,
                &surface_view,
                &surface.targets.frame.bind_group,
                0,
                scissor_for(size, None),
            );
        }

        self.queue.submit([encoder.finish()]);
        self.queue.present(surface_texture);

        Ok(FrameStatus::Presented)
    }

    fn create_texture(&mut self, image: &ImageData) -> Result<TextureId> {
        let max_extent = self.device.limits().max_texture_dimension_2d;
        if image.width > max_extent || image.height > max_extent {
            return Err(Error::TextureTooLarge {
                width: image.width,
                height: image.height,
            });
        }

        let layout = &self.layouts.texture;
        let entry = TextureEntry::upload(&self.device, &self.queue, layout, image);
        Ok(self.textures.insert(entry))
    }

    fn update_texture(&mut self, id: TextureId, region: TexelRect, pixels: &[u8]) {
        if let Some(entry) = self.textures.get(id) {
            entry.write(&self.queue, 0, region, pixels);
        }
    }

    fn destroy_texture(&mut self, id: TextureId) {
        self.textures.remove(id);
    }
}

/// The alpha mode that lets the compositor show what is behind a window. Frames hold premultiplied
/// colours, which is also what Metal takes under the name of the second choice.
fn transparent_mode(offered: &[wgpu::CompositeAlphaMode]) -> wgpu::CompositeAlphaMode {
    [
        wgpu::CompositeAlphaMode::PreMultiplied,
        wgpu::CompositeAlphaMode::PostMultiplied,
    ]
    .into_iter()
    .find(|mode| offered.contains(mode))
    .unwrap_or(wgpu::CompositeAlphaMode::Auto)
}

fn backends(api: GraphicsApi) -> wgpu::Backends {
    match api {
        GraphicsApi::Native if cfg!(target_os = "macos") => wgpu::Backends::METAL,
        GraphicsApi::Native | GraphicsApi::Vulkan => wgpu::Backends::VULKAN,
        GraphicsApi::OpenGl => wgpu::Backends::GL,
    }
}

fn uniform_bind_groups(
    device: &wgpu::Device,
    layouts: &Layouts,
    buffer: &wgpu::Buffer,
    sampler: &wgpu::Sampler,
) -> (wgpu::BindGroup, wgpu::BindGroup) {
    let block = |size: usize| {
        wgpu::BindingResource::Buffer(wgpu::BufferBinding {
            buffer,
            offset: 0,
            size: wgpu::BufferSize::new(size as u64),
        })
    };

    let frame = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("pgui frame bind group"),
        layout: &layouts.frame,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: block(size_of::<ViewportUniform>()),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    });

    let effect = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("pgui effect bind group"),
        layout: &layouts.effect,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: block(size_of::<EffectUniform>()),
        }],
    });

    (frame, effect)
}

/// Opens the graphics card that `adapter` stands for.
fn open_device(adapter: &wgpu::Adapter) -> Result<(wgpu::Device, wgpu::Queue), GraphicsError> {
    let limits = wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits());

    let device = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("pgui device"),
        required_limits: limits,
        // The default reserves blocks that are made for games, hundreds of megabytes large.
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        ..wgpu::DeviceDescriptor::default()
    }))?;

    Ok(device)
}

/// Returns where the reason will be, should the device ever be lost.
fn watch_for_loss(device: &wgpu::Device) -> LossReason {
    let loss = LossReason::default();
    let reported_loss = Arc::clone(&loss);

    device.set_device_lost_callback(move |reason, message| {
        let mut loss = reported_loss.lock().unwrap_or_else(PoisonError::into_inner);
        *loss = Some(format!("{reason:?}: {message}"));
    });

    loss
}

/// The pixel format for the window. Colours blend as they are stored, so one that does not convert
/// them from linear light is best.
fn window_format(
    surface: &wgpu::Surface<'_>,
    adapter: &wgpu::Adapter,
) -> Result<wgpu::TextureFormat, GraphicsError> {
    let formats = surface.get_capabilities(adapter).formats;
    let unconverted = formats
        .iter()
        .find(|format| format.remove_srgb_suffix() == **format);

    let format = match unconverted {
        Some(&format) => format,
        None => formats
            .first()
            .ok_or("the window offers no pixel format")?
            .remove_srgb_suffix(),
    };

    Ok(format)
}

fn linear_sampler(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("pgui linear sampler"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..wgpu::SamplerDescriptor::default()
    })
}
