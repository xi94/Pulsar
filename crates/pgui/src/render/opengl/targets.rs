//! The images a frame is drawn through. All of them follow the size of the window.

use glow::HasContext;

use crate::error::GraphicsError;
use crate::render::MULTISAMPLES;
use crate::render::plan::{BLUR_LEVEL_COUNT, BlurImage, FrameSize, blur_level_size};

/// An image that is drawn into and then read.
pub(super) struct Image {
    pub(super) framebuffer: glow::Framebuffer,
    pub(super) texture: glow::Texture,
    pub(super) width: i32,
    pub(super) height: i32,
}

/// The images a frame is drawn through.
pub(super) struct Targets {
    /// What shapes are drawn into, with several samples per pixel.
    pub(super) multisampled: glow::Framebuffer,
    samples: glow::Renderbuffer,

    /// Everything drawn so far, for the blur to start from.
    frame: Image,

    /// Two images for every level of the blur.
    levels: Vec<[Image; 2]>,
}

impl Targets {
    pub(super) fn new(gl: &glow::Context, size: FrameSize) -> Result<Self, GraphicsError> {
        let (width, height) = (
            size.physical_width.max(1) as i32,
            size.physical_height.max(1) as i32,
        );

        let levels = (0..BLUR_LEVEL_COUNT)
            .map(|level| {
                let (width, height) = blur_level_size(size, level);
                let (width, height) = (width as i32, height as i32);
                Ok([
                    Image::new(gl, width, height)?,
                    Image::new(gl, width, height)?,
                ])
            })
            .collect::<Result<_, GraphicsError>>()?;

        let frame = Image::new(gl, width, height)?;

        // SAFETY: The context is current, and every object that is bound was just created in it.
        unsafe {
            let samples = gl.create_renderbuffer()?;
            gl.bind_renderbuffer(glow::RENDERBUFFER, Some(samples));
            gl.renderbuffer_storage_multisample(
                glow::RENDERBUFFER,
                MULTISAMPLES as i32,
                glow::RGBA8,
                width,
                height,
            );

            let multisampled = gl.create_framebuffer()?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(multisampled));
            gl.framebuffer_renderbuffer(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::RENDERBUFFER,
                Some(samples),
            );

            check_framebuffer(gl)?;

            Ok(Self {
                multisampled,
                samples,
                frame,
                levels,
            })
        }
    }

    pub(super) fn image(&self, image: BlurImage) -> &Image {
        match image {
            BlurImage::Frame => &self.frame,
            BlurImage::Level { level, copy } => &self.levels[level as usize][copy],
        }
    }

    /// Frees everything. Dropping can't do it, because that needs the context.
    pub(super) fn delete(self, gl: &glow::Context) {
        let images = self.levels.into_iter().flatten().chain([self.frame]);

        // SAFETY: The context is current, and nothing uses the objects any more.
        unsafe {
            for image in images {
                gl.delete_framebuffer(image.framebuffer);
                gl.delete_texture(image.texture);
            }

            gl.delete_framebuffer(self.multisampled);
            gl.delete_renderbuffer(self.samples);
        }
    }
}

impl Image {
    fn new(gl: &glow::Context, width: i32, height: i32) -> Result<Self, GraphicsError> {
        // SAFETY: The context is current, and every object that is bound was just created in it.
        unsafe {
            let texture = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAX_LEVEL, 0);
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                width,
                height,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );

            let framebuffer = gl.create_framebuffer()?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(texture),
                0,
            );

            check_framebuffer(gl)?;

            Ok(Self {
                framebuffer,
                texture,
                width,
                height,
            })
        }
    }
}

fn check_framebuffer(gl: &glow::Context) -> Result<(), GraphicsError> {
    // SAFETY: The context is current.
    let status = unsafe { gl.check_framebuffer_status(glow::FRAMEBUFFER) };

    if status == glow::FRAMEBUFFER_COMPLETE {
        Ok(())
    } else {
        Err(format!("the driver can't draw into an image, status {status:#x}").into())
    }
}
