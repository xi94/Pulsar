//! The uniform data of a frame.

use bytemuck::Pod;

/// Collects every uniform block of a frame into one buffer, each at an offset the GPU can bind
/// dynamically.
///
/// Uploading a frame's uniforms in one write, instead of one buffer write per draw, matters because
/// all writes land before the command buffer runs: reusing one small buffer would leave every draw
/// reading the last value written.
#[derive(Debug)]
pub(crate) struct UniformArena {
    bytes: Vec<u8>,
    alignment: usize,
}

impl UniformArena {
    pub(crate) fn new(alignment: u32) -> Self {
        Self {
            bytes: Vec::with_capacity(16 * 1024),
            alignment: alignment.max(16) as usize,
        }
    }

    pub(crate) fn clear(&mut self) {
        self.bytes.clear();
    }

    /// Appends `value` and returns the offset to bind it at.
    pub(crate) fn push<T: Pod>(&mut self, value: &T) -> u32 {
        let offset = self.bytes.len().next_multiple_of(self.alignment);
        self.bytes.resize(offset, 0);
        self.bytes.extend_from_slice(bytemuck::bytes_of(value));

        offset as u32
    }

    /// The bytes to upload, padded so the largest block bound at the last offset still fits.
    pub(crate) fn bytes(&mut self) -> &[u8] {
        let padded = self.bytes.len().next_multiple_of(self.alignment) + self.alignment;
        self.bytes.resize(padded, 0);
        &self.bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::plan::EffectUniform;

    #[test]
    fn every_block_is_aligned() {
        let mut arena = UniformArena::new(256);

        assert_eq!(arena.push(&EffectUniform::default()), 0);
        assert_eq!(arena.push(&EffectUniform::default()), 256);
        assert!(arena.bytes().len() >= 256 + 256);
    }
}
