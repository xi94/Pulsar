//! The memory that vertices and uniforms go to the GPU through.

use std::marker::PhantomData;

use bytemuck::Pod;

use super::device::Device;
use super::pipelines::Pipelines;
use crate::render::plan::{EffectUniform, ViewportUniform};

/// A list that is written anew for every frame and grows when it has to.
pub(super) struct List<T> {
    buffer: Option<wgpu::Buffer>,
    usage: wgpu::BufferUsages,
    items: PhantomData<T>,
}

impl<T: Pod> List<T> {
    pub(super) fn new(usage: wgpu::BufferUsages) -> Self {
        Self {
            buffer: None,
            usage: usage | wgpu::BufferUsages::COPY_DST,
            items: PhantomData,
        }
    }

    /// The buffer once something was written to it.
    pub(super) fn buffer(&self) -> Option<&wgpu::Buffer> {
        self.buffer.as_ref()
    }

    pub(super) fn write(&mut self, device: &Device, items: &[T]) {
        /// Room for a simple window, so the first frames don't grow the list over and over.
        const SMALLEST: usize = 1024;

        if items.is_empty() {
            return;
        }

        let needed = size_of_val(items) as u64;

        let buffer = match &mut self.buffer {
            Some(buffer) if needed <= buffer.size() => buffer,
            outgrown => {
                let capacity = items.len().next_power_of_two().max(SMALLEST);
                let larger = create_buffer(device, capacity * size_of::<T>(), self.usage);

                outgrown.insert(larger)
            }
        };

        device
            .queue
            .write_buffer(buffer, 0, bytemuck::cast_slice(items));
    }
}

/// The small blocks of values that the shaders of a frame read.
///
/// Everything that is written to a buffer arrives before the first draw, so every draw needs a
/// block of its own. They share one buffer, and each draw says where in it to look.
pub(super) struct Uniforms {
    blocks: Blocks,
    buffer: UniformBuffer,
}

impl Uniforms {
    /// Enough for a few hundred blocks, which is more than most frames have.
    const SMALLEST: usize = 64 * 1024;

    pub(super) fn new(device: &Device, pipelines: &Pipelines) -> Self {
        let alignment = device.handle.limits().min_uniform_buffer_offset_alignment;

        Self {
            blocks: Blocks::new(alignment as usize),
            buffer: UniformBuffer::new(device, pipelines, Self::SMALLEST),
        }
    }

    pub(super) fn clear(&mut self) {
        self.blocks.bytes.clear();
    }

    /// Adds a block and returns where it will be.
    pub(super) fn push<T: Pod>(&mut self, value: &T) -> u32 {
        self.blocks.push(value)
    }

    /// Sends the blocks to the card.
    pub(super) fn upload(&mut self, device: &Device, pipelines: &Pipelines) {
        let bytes = &self.blocks.bytes;

        if bytes.len() as u64 > self.buffer.handle.size() {
            let size = bytes.len().next_power_of_two();
            self.buffer = UniformBuffer::new(device, pipelines, size);
        }

        device.queue.write_buffer(&self.buffer.handle, 0, bytes);
    }

    /// The size of the window and the way images are read.
    pub(super) fn frame(&self) -> &wgpu::BindGroup {
        &self.buffer.frame
    }

    /// The values of a single draw.
    pub(super) fn effect(&self) -> &wgpu::BindGroup {
        &self.buffer.effect
    }
}

/// Blocks one after the other, each in a place that a draw can name.
#[derive(Debug)]
struct Blocks {
    bytes: Vec<u8>,
    alignment: usize,
}

impl Blocks {
    fn new(alignment: usize) -> Self {
        Self {
            bytes: Vec::new(),
            alignment,
        }
    }

    fn push<T: Pod>(&mut self, value: &T) -> u32 {
        let offset = self.bytes.len().next_multiple_of(self.alignment);
        self.bytes.resize(offset, 0);
        self.bytes.extend_from_slice(bytemuck::bytes_of(value));

        offset as u32
    }
}

/// The blocks on the card, and what shaders read them through.
struct UniformBuffer {
    handle: wgpu::Buffer,
    frame: wgpu::BindGroup,
    effect: wgpu::BindGroup,
}

impl UniformBuffer {
    fn new(device: &Device, pipelines: &Pipelines, size: usize) -> Self {
        let usage = wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST;
        let handle = create_buffer(device, size, usage);

        let block = |size: usize| {
            wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &handle,
                offset: 0,
                size: wgpu::BufferSize::new(size as u64),
            })
        };

        let frame = device.handle.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("pgui frame"),
            layout: &pipelines.layouts.frame,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: block(size_of::<ViewportUniform>()),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&pipelines.sampler),
                },
            ],
        });

        let effect = device.handle.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("pgui effect"),
            layout: &pipelines.layouts.effect,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: block(size_of::<EffectUniform>()),
            }],
        });

        Self {
            handle,
            frame,
            effect,
        }
    }
}

fn create_buffer(device: &Device, size: usize, usage: wgpu::BufferUsages) -> wgpu::Buffer {
    device.handle.create_buffer(&wgpu::BufferDescriptor {
        label: Some("pgui buffer"),
        size: size as u64,
        usage,
        mapped_at_creation: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_block_is_where_a_draw_can_name_it() {
        const ALIGNMENT: usize = 256;

        let mut blocks = Blocks::new(ALIGNMENT);

        assert_eq!(blocks.push(&EffectUniform::default()), 0);
        assert_eq!(blocks.push(&EffectUniform::default()), 256);
        assert_eq!(blocks.bytes.len(), ALIGNMENT + size_of::<EffectUniform>());
    }
}
