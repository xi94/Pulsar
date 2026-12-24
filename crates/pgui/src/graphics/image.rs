//! Decoding images and shrinking them for the GPU.

use image::imageops::{self, FilterType};
use image::{ImageBuffer, Rgba};

use crate::error::Result;
use crate::graphics::texture::ImageData;

impl ImageData {
    /// Decodes a PNG, JPEG, WebP or GIF file and prepares the smaller copies the GPU draws it from.
    ///
    /// This takes a while for large pictures. It needs neither the window nor the GPU, so it can
    /// run on any thread. [`ImageStore`](crate::ImageStore) does that for you.
    ///
    /// # Errors
    ///
    /// Fails when the bytes are not an image in one of those formats, or when it is damaged.
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        let pixels = image::load_from_memory(bytes)?.into_rgba8();
        let (width, height) = pixels.dimensions();

        Ok(Self::new(width, height, pixels.into_raw()).with_mipmaps())
    }

    /// Prepares copies of half the size, a quarter and so on. Without them a large picture shown
    /// small looks jagged, since the GPU would skip most of its pixels.
    pub fn with_mipmaps(mut self) -> Self {
        self.smaller.clear();

        let mut width = self.width;
        let mut height = self.height;

        while width > 1 || height > 1 {
            let source = self.smaller.last().unwrap_or(&self.pixels);
            let half = halved(source, width, height);

            width = (width / 2).max(1);
            height = (height / 2).max(1);
            self.smaller.push(half);
        }

        self
    }

    /// Takes the colour out, so the picture can be tinted like an icon.
    pub fn greyscale(mut self) -> Self {
        const RED: f32 = 0.2126;
        const GREEN: f32 = 0.7152;
        const BLUE: f32 = 0.0722;

        for pixels in std::iter::once(&mut self.pixels).chain(&mut self.smaller) {
            for pixel in pixels.as_chunks_mut::<4>().0 {
                let [red, green, blue] = [pixel[0], pixel[1], pixel[2]].map(f32::from);
                let grey = (red * RED + green * GREEN + blue * BLUE) as u8;

                pixel[..3].fill(grey);
            }
        }

        self
    }

    /// Scales a picture that is wider than `max_width` down to it. A photo straight from a camera
    /// takes far more memory than a window can show.
    pub fn limited_to_width(self, max_width: u32) -> Self {
        if self.width <= max_width {
            return self;
        }

        let scale = f64::from(max_width) / f64::from(self.width);
        let height = ((f64::from(self.height) * scale).round() as u32).max(1);

        let Some(picture) = self.view() else {
            return self;
        };

        let small = imageops::resize(&picture, max_width, height, FilterType::Triangle);

        Self::new(max_width, height, small.into_raw()).with_mipmaps()
    }

    /// Crops the middle to a square and scales it to `size` pixels, for icons made from pictures.
    pub fn square_thumbnail(&self, size: u32) -> Option<Self> {
        let picture = self.view()?;

        let side = self.width.min(self.height);
        let left = (self.width - side) / 2;
        let top = (self.height - side) / 2;

        let square = imageops::crop_imm(&picture, left, top, side, side);
        let small = imageops::resize(&*square, size, size, FilterType::CatmullRom);
        Some(Self::new(size, size, small.into_raw()))
    }

    /// The pixels as the image library reads them, without a copy of them.
    fn view(&self) -> Option<ImageBuffer<Rgba<u8>, &[u8]>> {
        ImageBuffer::from_raw(self.width, self.height, self.pixels.as_slice())
    }
}

/// `pixels` at half the width and height, each new pixel the average of the four it replaces.
///
/// Colours count by how opaque they are. Otherwise the colour hidden in clear pixels would bleed
/// into the edges as a dark fringe.
pub(super) fn halved(pixels: &[u8], width: u32, height: u32) -> Vec<u8> {
    let new_width = (width / 2).max(1);
    let new_height = (height / 2).max(1);
    let mut half = Vec::with_capacity(new_width as usize * new_height as usize * 4);

    let pixel_at = |x: u32, y: u32| {
        let column = x.min(width - 1) as usize;
        let row = y.min(height - 1) as usize;
        let start = (row * width as usize + column) * 4;

        &pixels[start..start + 4]
    };

    for y in 0..new_height {
        for x in 0..new_width {
            let block = [
                pixel_at(x * 2, y * 2),
                pixel_at(x * 2 + 1, y * 2),
                pixel_at(x * 2, y * 2 + 1),
                pixel_at(x * 2 + 1, y * 2 + 1),
            ];

            half.extend(averaged(block));
        }
    }

    half
}

fn averaged(block: [&[u8]; 4]) -> [u8; 4] {
    let opacity: u32 = block.iter().map(|pixel| u32::from(pixel[3])).sum();
    if opacity == 0 {
        return [0; 4];
    }

    let channel = |index: usize| {
        let sum: u32 = block
            .iter()
            .map(|pixel| u32::from(pixel[index]) * u32::from(pixel[3]))
            .sum();

        ((sum + opacity / 2) / opacity) as u8
    };

    [
        channel(0),
        channel(1),
        channel(2),
        ((opacity + 2) / 4) as u8,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(width: u32, height: u32, pixels: &[[u8; 4]]) -> ImageData {
        ImageData::new(width, height, pixels.concat())
    }

    #[test]
    fn mipmaps_go_down_to_a_single_pixel() {
        let image = picture(8, 2, &[[10, 20, 30, 255]; 16]).with_mipmaps();
        let sizes: Vec<usize> = image.smaller.iter().map(|level| level.len() / 4).collect();

        assert_eq!(sizes, [4, 2, 1]);
        assert_eq!(image.smaller[2], [10, 20, 30, 255]);
    }

    #[test]
    fn clear_pixels_do_not_darken_their_neighbours() {
        let red = [200, 0, 0, 255];
        let clear = [0, 0, 0, 0];
        let image = picture(2, 2, &[red, clear, clear, clear]).with_mipmaps();

        assert_eq!(image.smaller[0], [200, 0, 0, 64]);
    }

    #[test]
    fn grey_is_as_bright_as_the_colour_it_replaces() {
        let image = picture(3, 1, &[[255, 0, 0, 255], [0, 255, 0, 128], [255; 4]]).greyscale();

        let [red, green, white] = [&image.pixels[..4], &image.pixels[4..8], &image.pixels[8..]];
        assert!(red[0] < green[0] && green[0] < white[0]);
        assert!(red[0] == red[1] && red[1] == red[2]);

        // How clear a pixel is stays as it was.
        assert_eq!(green[3], 128);
    }

    #[test]
    fn a_wide_picture_shrinks_and_keeps_its_shape() {
        let wide = picture(8, 4, &[[50; 4]; 32]).limited_to_width(4);
        assert_eq!((wide.width, wide.height), (4, 2));

        let small = picture(2, 1, &[[50; 4]; 2]).limited_to_width(4);
        assert_eq!((small.width, small.height), (2, 1));
    }

    #[test]
    fn a_picture_that_is_not_one_is_refused() {
        assert!(ImageData::decode(b"certainly not a picture").is_err());
    }

    #[test]
    fn a_thumbnail_is_cut_from_the_middle() {
        let edge = [0, 0, 255, 255];
        let middle = [255, 0, 0, 255];
        let image = picture(
            4,
            2,
            &[edge, middle, middle, edge, edge, middle, middle, edge],
        );

        let thumbnail = image.square_thumbnail(2).expect("a valid picture");

        assert_eq!(thumbnail.pixels, [middle; 4].concat());
    }
}
