//! The memory that vertices and constants go to the GPU through.

use std::marker::PhantomData;
use std::mem::offset_of;

use bytemuck::Pod;
use glow::HasContext;

use crate::error::GraphicsError;
use crate::graphics::DrawList;
use crate::graphics::draw_list::Vertex;
use crate::weather::Particle;

/// One value that shaders read, written anew for every draw that needs it.
pub(super) struct UniformBuffer<T> {
    buffer: glow::Buffer,
    value: PhantomData<T>,
}

impl<T: Pod> UniformBuffer<T> {
    /// Makes room for a value that the uniform blocks of `binding` read.
    pub(super) fn new(gl: &glow::Context, binding: u32) -> Result<Self, GraphicsError> {
        // SAFETY: The context is current.
        unsafe {
            let buffer = gl.create_buffer()?;
            gl.bind_buffer(glow::UNIFORM_BUFFER, Some(buffer));
            gl.buffer_data_size(
                glow::UNIFORM_BUFFER,
                size_of::<T>() as i32,
                glow::STREAM_DRAW,
            );

            gl.bind_buffer_base(glow::UNIFORM_BUFFER, binding, Some(buffer));

            Ok(Self {
                buffer,
                value: PhantomData,
            })
        }
    }

    pub(super) fn write(&self, gl: &glow::Context, value: &T) {
        // SAFETY: The context is current, and the buffer was made for a value of this type.
        unsafe {
            gl.bind_buffer(glow::UNIFORM_BUFFER, Some(self.buffer));
            gl.buffer_sub_data_u8_slice(glow::UNIFORM_BUFFER, 0, bytemuck::bytes_of(value));
        }
    }
}

/// The geometry of the interface.
pub(super) struct Shapes {
    array: glow::VertexArray,
    vertices: glow::Buffer,
}

impl Shapes {
    pub(super) fn new(gl: &glow::Context) -> Result<Self, GraphicsError> {
        const STRIDE: i32 = size_of::<Vertex>() as i32;

        // SAFETY: The context is current, and the attributes describe the vertex as it is in
        // memory.
        unsafe {
            let array = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(array));

            let vertices = gl.create_buffer()?;
            let indices = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vertices));
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(indices));

            float_attribute(gl, 0, 2, STRIDE, offset_of!(Vertex, position));
            float_attribute(gl, 1, 2, STRIDE, offset_of!(Vertex, uv));
            color_attribute(gl, 2, STRIDE, offset_of!(Vertex, color));
            float_attribute(gl, 3, 2, STRIDE, offset_of!(Vertex, cover));

            Ok(Self { array, vertices })
        }
    }

    pub(super) fn write(&self, gl: &glow::Context, list: &DrawList) {
        // SAFETY: The context is current. Binding the vertex array also binds its index buffer.
        unsafe {
            gl.bind_vertex_array(Some(self.array));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vertices));
            gl.buffer_data_u8_slice(
                glow::ARRAY_BUFFER,
                bytemuck::cast_slice(list.vertices()),
                glow::STREAM_DRAW,
            );

            gl.buffer_data_u8_slice(
                glow::ELEMENT_ARRAY_BUFFER,
                bytemuck::cast_slice(list.indices()),
                glow::STREAM_DRAW,
            );
        }
    }

    pub(super) fn bind(&self, gl: &glow::Context) {
        // SAFETY: The context is current.
        unsafe { gl.bind_vertex_array(Some(self.array)) };
    }
}

/// The weather, with one instance per particle.
pub(super) struct Particles {
    array: glow::VertexArray,
    instances: glow::Buffer,
}

impl Particles {
    pub(super) fn new(gl: &glow::Context) -> Result<Self, GraphicsError> {
        const STRIDE: i32 = size_of::<Particle>() as i32;
        const ATTRIBUTES: u32 = 5;

        // SAFETY: The context is current, and the attributes describe the particle as it is in
        // memory.
        unsafe {
            let array = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(array));

            let instances = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(instances));

            float_attribute(gl, 0, 2, STRIDE, offset_of!(Particle, center));
            float_attribute(gl, 1, 2, STRIDE, offset_of!(Particle, axis));
            float_attribute(gl, 2, 1, STRIDE, offset_of!(Particle, half_width));
            float_attribute(gl, 3, 2, STRIDE, offset_of!(Particle, shape));
            color_attribute(gl, 4, STRIDE, offset_of!(Particle, color));

            for attribute in 0..ATTRIBUTES {
                gl.vertex_attrib_divisor(attribute, 1);
            }

            Ok(Self { array, instances })
        }
    }

    pub(super) fn write(&self, gl: &glow::Context, particles: &[Particle]) {
        // SAFETY: The context is current.
        unsafe {
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.instances));
            gl.buffer_data_u8_slice(
                glow::ARRAY_BUFFER,
                bytemuck::cast_slice(particles),
                glow::STREAM_DRAW,
            );
        }
    }

    pub(super) fn bind(&self, gl: &glow::Context) {
        // SAFETY: The context is current.
        unsafe { gl.bind_vertex_array(Some(self.array)) };
    }
}

/// Describes `count` numbers at `offset` bytes into every vertex.
unsafe fn float_attribute(gl: &glow::Context, index: u32, count: i32, stride: i32, offset: usize) {
    // SAFETY: The caller has the vertex array and its buffer bound.
    unsafe {
        gl.enable_vertex_attrib_array(index);
        gl.vertex_attrib_pointer_f32(index, count, glow::FLOAT, false, stride, offset as i32);
    }
}

/// Describes a packed colour at `offset` bytes into every vertex. Shaders see it from 0 to 1.
unsafe fn color_attribute(gl: &glow::Context, index: u32, stride: i32, offset: usize) {
    const CHANNELS: i32 = 4;

    // SAFETY: The caller has the vertex array and its buffer bound.
    unsafe {
        gl.enable_vertex_attrib_array(index);
        gl.vertex_attrib_pointer_f32(
            index,
            CHANNELS,
            glow::UNSIGNED_BYTE,
            true,
            stride,
            offset as i32,
        );
    }
}
