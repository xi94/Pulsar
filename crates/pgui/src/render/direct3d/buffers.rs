//! The memory that vertices and constants go to the GPU through.

use std::marker::PhantomData;

use bytemuck::Pod;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_CONSTANT_BUFFER, D3D11_BIND_FLAG, D3D11_BUFFER_DESC, D3D11_CPU_ACCESS_WRITE,
    D3D11_MAP_WRITE_DISCARD, D3D11_MAPPED_SUBRESOURCE, D3D11_USAGE_DEFAULT, D3D11_USAGE_DYNAMIC,
    ID3D11Buffer,
};
use windows::core::Result as DirectXResult;

use super::device::{Device, created};

/// One value that shaders read, written anew for every draw that needs it.
pub(super) struct ConstantBuffer<T> {
    buffer: ID3D11Buffer,
    value: PhantomData<T>,
}

impl<T: Pod> ConstantBuffer<T> {
    pub(super) fn new(device: &Device) -> DirectXResult<Self> {
        const {
            assert!(
                size_of::<T>().is_multiple_of(16),
                "Direct3D wants constants in blocks of 16 bytes"
            );
        }

        let description = D3D11_BUFFER_DESC {
            ByteWidth: size_of::<T>() as u32,
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
            ..D3D11_BUFFER_DESC::default()
        };

        // SAFETY: The description is copied during the call.
        let buffer = created(|out| unsafe {
            device
                .handle
                .CreateBuffer(&raw const description, None, out)
        })?;

        Ok(Self {
            buffer,
            value: PhantomData,
        })
    }

    pub(super) fn buffer(&self) -> &ID3D11Buffer {
        &self.buffer
    }

    pub(super) fn write(&self, device: &Device, value: &T) {
        // SAFETY: The buffer is as large as the value, which is copied during the call.
        unsafe {
            device.context.UpdateSubresource(
                &self.buffer,
                0,
                None,
                std::ptr::from_ref(value).cast(),
                0,
                0,
            );
        }
    }
}

/// A list that is written anew for every frame and grows when it has to.
pub(super) struct List<T> {
    buffer: Option<ID3D11Buffer>,
    capacity: usize,
    usage: D3D11_BIND_FLAG,
    items: PhantomData<T>,
}

impl<T: Pod> List<T> {
    pub(super) fn new(usage: D3D11_BIND_FLAG) -> Self {
        Self {
            buffer: None,
            capacity: 0,
            usage,
            items: PhantomData,
        }
    }

    /// The buffer once something was written to it.
    pub(super) fn buffer(&self) -> Option<&ID3D11Buffer> {
        self.buffer.as_ref()
    }

    pub(super) fn write(&mut self, device: &Device, items: &[T]) -> DirectXResult<()> {
        if items.is_empty() {
            return Ok(());
        }

        if items.len() > self.capacity {
            self.grow(device, items.len())?;
        }

        let Some(buffer) = &self.buffer else {
            return Ok(());
        };

        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();

        // SAFETY: The mapped memory has room for `capacity` items, which is at least as many as
        // there are, and nothing else can see it until it is unmapped.
        unsafe {
            device
                .context
                .Map(buffer, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&raw mut mapped))?;
            std::ptr::copy_nonoverlapping(items.as_ptr(), mapped.pData.cast(), items.len());
            device.context.Unmap(buffer, 0);
        }

        Ok(())
    }

    fn grow(&mut self, device: &Device, needed: usize) -> DirectXResult<()> {
        /// Room for a simple window, so the first frames don't grow the list over and over.
        const SMALLEST: usize = 1024;

        let capacity = needed.next_power_of_two().max(SMALLEST);
        let description = D3D11_BUFFER_DESC {
            ByteWidth: (capacity * size_of::<T>()) as u32,
            Usage: D3D11_USAGE_DYNAMIC,
            BindFlags: self.usage.0 as u32,
            CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
            ..D3D11_BUFFER_DESC::default()
        };

        // SAFETY: The description is copied during the call.
        let buffer = created(|out| unsafe {
            device
                .handle
                .CreateBuffer(&raw const description, None, out)
        })?;

        self.buffer = Some(buffer);
        self.capacity = capacity;

        Ok(())
    }

    /// Has the next draws read their vertices or instances from here.
    pub(super) fn bind_as_vertices(&self, device: &Device) {
        let stride = size_of::<T>() as u32;
        let offset = 0;

        // SAFETY: All three pointers are to one element each, as the count says.
        unsafe {
            device.context.IASetVertexBuffers(
                0,
                1,
                Some(&raw const self.buffer),
                Some(&raw const stride),
                Some(&raw const offset),
            );
        }
    }
}
