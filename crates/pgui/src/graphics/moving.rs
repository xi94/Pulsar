//! Pictures that move.

use std::io::Cursor;
use std::time::Duration;

use image::codecs::gif::GifDecoder;
use image::{AnimationDecoder, Delay, ImageFormat};

use crate::error::Result;
use crate::graphics::image::halved;
use crate::graphics::texture::ImageData;

/// The memory limit for the pictures of one animation. A longer or larger one gets smaller pictures
/// instead of losing its end.
const MAX_BYTES: usize = 128 * 1024 * 1024;

/// A picture that moves, such as an animated GIF. It starts over at its end.
///
/// An [`ImageStore`](crate::ImageStore) plays it when its read function returns one.
///
/// ```
/// use pgui::{ImageData, ImageResult, MovingImage};
///
/// const MAX_WIDTH: u32 = 1920;
///
/// fn read_wallpaper(path: &std::path::Path) -> ImageResult {
///     let bytes = std::fs::read(path)?;
///
///     if let Some(moving) = MovingImage::decode(&bytes, MAX_WIDTH)? {
///         return Ok(moving.into());
///     }
///     Ok(ImageData::decode(&bytes)?.into())
/// }
/// ```
#[derive(Debug, Clone)]
pub struct MovingImage {
    /// At least two, all of the same size.
    frames: Vec<MovingFrame>,
}

/// One picture of a [`MovingImage`].
#[derive(Debug, Clone)]
pub(crate) struct MovingFrame {
    pub(crate) image: ImageData,
    pub(crate) shown_for: Duration,
}

impl MovingImage {
    /// Decodes an animated GIF, at half its size or less if it is wider than `max_width`. Returns
    /// nothing for files with a single picture, which [`ImageData::decode`] reads.
    ///
    /// This takes a while, so it belongs on a background thread. Where a file is damaged, the
    /// animation ends early.
    ///
    /// # Errors
    ///
    /// Fails when the bytes are not an image, or are damaged from the start.
    pub fn decode(bytes: &[u8], max_width: u32) -> Result<Option<Self>> {
        Self::decode_within(bytes, max_width, MAX_BYTES)
    }

    fn decode_within(bytes: &[u8], max_width: u32, max_bytes: usize) -> Result<Option<Self>> {
        if image::guess_format(bytes)? != ImageFormat::Gif {
            return Ok(None);
        }

        let decoder = GifDecoder::new(Cursor::new(bytes))?;
        let mut frames: Vec<MovingFrame> = Vec::new();
        let mut halvings = 0;

        for frame in decoder.into_frames() {
            let frame = match frame {
                Ok(frame) => frame,
                Err(error) if frames.is_empty() => return Err(error.into()),
                Err(_) => break,
            };

            let shown_for = frame_time(frame.delay());
            let picture = frame.into_buffer();
            let (width, height) = picture.dimensions();

            let mut image = ImageData::new(width, height, picture.into_raw());
            for _ in 0..halvings {
                image = half_size(&image);
            }

            frames.push(MovingFrame { image, shown_for });

            while is_too_large(&frames, max_width, max_bytes) {
                for frame in &mut frames {
                    frame.image = half_size(&frame.image);
                }

                halvings += 1;
            }
        }

        let moves = frames.len() > 1;
        Ok(moves.then_some(Self { frames }))
    }

    #[cfg(test)]
    pub(crate) fn from_frames(frames: Vec<MovingFrame>) -> Self {
        Self { frames }
    }

    pub(crate) fn frames(&self) -> &[MovingFrame] {
        &self.frames
    }
}

/// The time a picture stays on screen. Browsers show pictures that ask for next to no time for this
/// long, and many files rely on that.
fn frame_time(delay: Delay) -> Duration {
    const SHORTEST: Duration = Duration::from_millis(20);
    const USUAL: Duration = Duration::from_millis(100);

    let asked_for = Duration::from(delay);
    if asked_for < SHORTEST {
        USUAL
    } else {
        asked_for
    }
}

fn is_too_large(frames: &[MovingFrame], max_width: u32, max_bytes: usize) -> bool {
    let Some(first) = frames.first() else {
        return false;
    };

    let width = first.image.width;
    let bytes = first.image.pixels.len() * frames.len();
    width > 1 && (width > max_width || bytes > max_bytes)
}

fn half_size(image: &ImageData) -> ImageData {
    let pixels = halved(&image.pixels, image.width, image.height);
    ImageData::new((image.width / 2).max(1), (image.height / 2).max(1), pixels)
}

#[cfg(test)]
mod tests {
    use image::codecs::gif::GifEncoder;
    use image::{Frame, Rgba, RgbaImage};

    use super::*;

    const RED: [u8; 4] = [255, 0, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];
    const WIDTH: u32 = 8;
    const HEIGHT: u32 = 4;

    /// A GIF with a picture for each colour, each with its delay in milliseconds.
    fn gif(pictures: &[([u8; 4], u32)]) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut encoder = GifEncoder::new(&mut bytes);

        for &(color, delay) in pictures {
            let picture = RgbaImage::from_pixel(WIDTH, HEIGHT, Rgba(color));
            let delay = Delay::from_numer_denom_ms(delay, 1);
            encoder
                .encode_frame(Frame::from_parts(picture, 0, 0, delay))
                .expect("a small picture can be encoded");
        }

        drop(encoder);
        bytes
    }

    fn decode(bytes: &[u8], max_width: u32, max_bytes: usize) -> Option<MovingImage> {
        MovingImage::decode_within(bytes, max_width, max_bytes).expect("a valid file")
    }

    #[test]
    fn every_picture_keeps_its_colour_and_its_time() {
        let bytes = gif(&[(RED, 40), (BLUE, 0)]);
        let moving = decode(&bytes, WIDTH, MAX_BYTES).expect("two pictures");

        let [first, second] = moving.frames() else {
            panic!("there should be two pictures");
        };

        assert_eq!(first.image.pixels[..4], RED);
        assert_eq!(first.shown_for, Duration::from_millis(40));
        assert_eq!(second.image.pixels[..4], BLUE);
        assert_eq!(second.shown_for, Duration::from_millis(100));
    }

    #[test]
    fn a_single_picture_does_not_move() {
        assert!(decode(&gif(&[(RED, 40)]), WIDTH, MAX_BYTES).is_none());
    }

    #[test]
    fn large_animations_get_smaller_and_stay_complete() {
        const SMALL: usize = (WIDTH / 2 * HEIGHT / 2 * 4) as usize;
        let bytes = gif(&[(RED, 40), (BLUE, 40), (RED, 40)]);

        for limits in [(WIDTH / 2, MAX_BYTES), (WIDTH, SMALL * 3)] {
            let moving = decode(&bytes, limits.0, limits.1).expect("three pictures");

            assert_eq!(moving.frames().len(), 3);
            for frame in moving.frames() {
                assert_eq!((frame.image.width, frame.image.height), (4, 2));
            }
        }
    }
}
