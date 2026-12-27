//! Buffers and images, each with memory of its own.

use std::marker::PhantomData;
use std::ptr::NonNull;
use std::rc::Rc;

use ash::prelude::VkResult;
use ash::vk;
use bytemuck::Pod;

use super::commands::WHOLE_IMAGE;
use super::device::Device;

/// Memory that this program writes and the card reads.
pub(super) struct Buffer {
    device: Rc<Device>,
    pub(super) handle: vk::Buffer,
    memory: vk::DeviceMemory,
    bytes: NonNull<u8>,
    size: usize,
}

impl Buffer {
    pub(super) fn new(
        device: &Rc<Device>,
        size: usize,
        usage: vk::BufferUsageFlags,
    ) -> VkResult<Self> {
        let description = vk::BufferCreateInfo::default()
            .size(size as u64)
            .usage(usage);

        // SAFETY: The description is only read during the call.
        let handle = unsafe { device.handle.create_buffer(&description, None)? };

        // The buffer has to go again if the rest fails.
        let mut buffer = Self {
            device: Rc::clone(device),
            handle,
            memory: vk::DeviceMemory::null(),
            bytes: NonNull::dangling(),
            size,
        };

        let kind = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
        let mut owner = vk::MemoryDedicatedAllocateInfo::default().buffer(handle);

        // SAFETY: The memory is made for this buffer and stays mapped until it is freed.
        unsafe {
            let requirements = device.handle.get_buffer_memory_requirements(handle);
            buffer.memory = device.allocate(requirements, kind, &mut owner)?;

            device.handle.bind_buffer_memory(handle, buffer.memory, 0)?;

            let bytes = device.handle.map_memory(
                buffer.memory,
                0,
                vk::WHOLE_SIZE,
                vk::MemoryMapFlags::empty(),
            )?;

            buffer.bytes = NonNull::new(bytes.cast()).ok_or(vk::Result::ERROR_MEMORY_MAP_FAILED)?;
        }

        Ok(buffer)
    }

    /// Writes `items` at `offset` in bytes. The card must not be reading that part.
    pub(super) fn write<T: Pod>(&mut self, offset: usize, items: &[T]) {
        let bytes: &[u8] = bytemuck::cast_slice(items);
        assert!(
            offset + bytes.len() <= self.size,
            "the buffer is too small for what is written to it"
        );

        // SAFETY: The mapped memory has room for the bytes, as was just checked, and nothing else in
        // this program refers to it.
        unsafe {
            self.bytes
                .add(offset)
                .copy_from_nonoverlapping(NonNull::from(bytes).cast(), bytes.len());
        }
    }

    /// Everything in the buffer. The card must not be writing to it.
    #[cfg(test)]
    pub(super) fn bytes(&self) -> &[u8] {
        // SAFETY: The memory stays mapped for as long as the buffer is there.
        unsafe { std::slice::from_raw_parts(self.bytes.as_ptr(), self.size) }
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        // SAFETY: The card is done with the buffer. Freeing memory also unmaps it, and freeing none
        // does nothing.
        unsafe {
            self.device.handle.destroy_buffer(self.handle, None);
            self.device.handle.free_memory(self.memory, None);
        }
    }
}

/// A list that is written anew for every frame and grows when it has to.
pub(super) struct List<T> {
    buffer: Option<Buffer>,
    usage: vk::BufferUsageFlags,
    items: PhantomData<T>,
}

impl<T: Pod> List<T> {
    pub(super) fn new(usage: vk::BufferUsageFlags) -> Self {
        Self {
            buffer: None,
            usage,
            items: PhantomData,
        }
    }

    /// The buffer once something was written to it.
    pub(super) fn buffer(&self) -> Option<vk::Buffer> {
        self.buffer.as_ref().map(|buffer| buffer.handle)
    }

    /// Replaces the list. The card has to be done with the frame before.
    pub(super) fn write(&mut self, device: &Rc<Device>, items: &[T]) -> VkResult<()> {
        /// Room for a simple window, so the first frames don't grow the list over and over.
        const SMALLEST: usize = 1024;

        if items.is_empty() {
            return Ok(());
        }

        let needed = size_of_val(items);
        let buffer = match &mut self.buffer {
            Some(buffer) if needed <= buffer.size => buffer,
            outgrown => {
                let capacity = items.len().next_power_of_two().max(SMALLEST);
                let larger = Buffer::new(device, capacity * size_of::<T>(), self.usage)?;

                outgrown.insert(larger)
            }
        };

        buffer.write(0, items);
        Ok(())
    }
}

/// The small blocks of values that the shaders of a frame read.
pub(super) struct Uniforms {
    chunks: Vec<Buffer>,
    current: usize,
    used: usize,
}

/// A block in the memory of [`Uniforms`].
#[derive(Debug, Clone, Copy)]
pub(super) struct Uniform {
    pub(super) buffer: vk::Buffer,
    pub(super) offset: u64,
    pub(super) size: u64,
}

impl Uniforms {
    /// Enough for a few hundred blocks, which is more than most frames have.
    const CHUNK_SIZE: usize = 64 * 1024;

    pub(super) fn new() -> Self {
        Self {
            chunks: Vec::new(),
            current: 0,
            used: 0,
        }
    }

    /// Starts over. The card has to be done with the frame before.
    pub(super) fn clear(&mut self) {
        self.current = 0;
        self.used = 0;
    }

    pub(super) fn push<T: Pod>(&mut self, device: &Rc<Device>, value: &T) -> VkResult<Uniform> {
        let size = size_of::<T>();
        let alignment = device.limits.min_uniform_buffer_offset_alignment as usize;
        let mut offset = self.used.next_multiple_of(alignment.max(1));

        if offset + size > Self::CHUNK_SIZE {
            self.current += 1;
            offset = 0;
        }

        if self.current == self.chunks.len() {
            let usage = vk::BufferUsageFlags::UNIFORM_BUFFER;
            self.chunks
                .push(Buffer::new(device, Self::CHUNK_SIZE, usage)?);
        }

        let chunk = &mut self.chunks[self.current];
        chunk.write(offset, std::slice::from_ref(value));
        self.used = offset + size;

        Ok(Uniform {
            buffer: chunk.handle,
            offset: offset as u64,
            size: size as u64,
        })
    }
}

/// What an [`Image`] is made for.
#[derive(Clone, Copy)]
pub(super) struct ImageKind {
    pub(super) format: vk::Format,
    pub(super) levels: u32,
    pub(super) samples: vk::SampleCountFlags,
    pub(super) usage: vk::ImageUsageFlags,
}

/// An image in the card's own memory.
pub(super) struct Image {
    device: Rc<Device>,
    pub(super) handle: vk::Image,
    pub(super) view: vk::ImageView,
    memory: vk::DeviceMemory,
    pub(super) width: u32,
    pub(super) height: u32,
}

impl Image {
    pub(super) fn new(
        device: &Rc<Device>,
        (width, height): (u32, u32),
        kind: ImageKind,
    ) -> VkResult<Self> {
        let description = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(kind.format)
            .extent(vk::Extent3D {
                width,
                height,
                depth: 1,
            })
            .mip_levels(kind.levels)
            .array_layers(1)
            .samples(kind.samples)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(kind.usage);

        // SAFETY: The description is only read during the call.
        let handle = unsafe { device.handle.create_image(&description, None)? };

        // The image has to go again if the rest fails.
        let mut image = Self {
            device: Rc::clone(device),
            handle,
            view: vk::ImageView::null(),
            memory: vk::DeviceMemory::null(),
            width,
            height,
        };

        let mut owner = vk::MemoryDedicatedAllocateInfo::default().image(handle);
        let view = vk::ImageViewCreateInfo::default()
            .image(handle)
            .view_type(vk::ImageViewType::TYPE_2D)
            .format(kind.format)
            .subresource_range(WHOLE_IMAGE);

        // SAFETY: The memory is made for this image.
        unsafe {
            let requirements = device.handle.get_image_memory_requirements(handle);
            let place = vk::MemoryPropertyFlags::DEVICE_LOCAL;

            image.memory = device.allocate(requirements, place, &mut owner)?;
            device.handle.bind_image_memory(handle, image.memory, 0)?;
            image.view = device.handle.create_image_view(&view, None)?;
        }

        Ok(image)
    }
}

impl Drop for Image {
    fn drop(&mut self) {
        // SAFETY: The card is done with the image. Letting go of what was never made does nothing.
        unsafe {
            self.device.handle.destroy_image_view(self.view, None);
            self.device.handle.destroy_image(self.handle, None);
            self.device.handle.free_memory(self.memory, None);
        }
    }
}
