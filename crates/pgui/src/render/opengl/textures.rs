//! Images from the application, copied to the card's memory.

use glow::HasContext;

use crate::error::GraphicsError;
use crate::graphics::texture::{ImageData, TexelRect};

pub(super) fn upload(
    gl: &glow::Context,
    image: &ImageData,
) -> Result<glow::Texture, GraphicsError> {
    let levels = std::iter::once(&image.pixels)
        .chain(&image.smaller)
        .zip(0..);

    // SAFETY: The context is current, and every level has the pixels its size asks for.
    unsafe {
        let texture = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MAX_LEVEL,
            image.smaller.len() as i32,
        );

        for (pixels, level) in levels {
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                level,
                glow::RGBA8 as i32,
                (image.width >> level).max(1) as i32,
                (image.height >> level).max(1) as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(pixels)),
            );
        }

        Ok(texture)
    }
}

/// Replaces the pixels in `region` of a texture.
pub(super) fn update(gl: &glow::Context, texture: glow::Texture, region: TexelRect, pixels: &[u8]) {
    // SAFETY: The context is current, and the caller promises that the pixels cover the region.
    unsafe {
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.tex_sub_image_2d(
            glow::TEXTURE_2D,
            0,
            region.x as i32,
            region.y as i32,
            region.width as i32,
            region.height as i32,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(Some(pixels)),
        );
    }
}

/// Has every texture filtered smoothly, also between its smaller copies.
pub(super) fn bind_sampler(gl: &glow::Context) -> Result<(), GraphicsError> {
    // SAFETY: The context is current.
    unsafe {
        let sampler = gl.create_sampler()?;

        for (setting, value) in [
            (glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR),
            (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.sampler_parameter_i32(sampler, setting, value as i32);
        }

        gl.bind_sampler(0, Some(sampler));
    }

    Ok(())
}
