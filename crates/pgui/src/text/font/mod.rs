//! Fonts: TrueType faces rasterised on demand into a shared glyph atlas.
//!
//! A [`Font`] is one face at one size. Glyphs are rasterised the first time they are drawn, at the
//! window's physical pixel size so text stays crisp at any display scaling, and cached until the atlas
//! is replaced. Characters the face lacks are looked up in fallback faces, which are only parsed the
//! first time they are needed so a large CJK font costs nothing until CJK text appears.
//!
//! [`Fonts`] holds the fixed set of roles the widgets draw with. A size is the line height that the
//! system's own font would have. Every other font gets letters of the same em size, so fonts at one
//! setting read alike.

mod atlas;
mod icons;

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use ab_glyph::{
    Font as _, FontRef, FontVec, Glyph as OutlineGlyph, GlyphId, PxScale, ScaleFont as _, point,
};
use atlas::GlyphAtlas;
use icons::{IconGlyph, IconGlyphs};

use crate::color::to_alpha;
use crate::error::{Error, Result};
use crate::graphics::draw_list::UvRect;
use crate::graphics::texture::{TextureHost, TextureId};
use crate::style::Icon;
use crate::{Rect, Vec2};

/// Settings are in points-like units. Multiplying by this gives the line height in logical pixels.
const SETTING_TO_PIXEL_SCALE: f32 = 1.5;
const CAPTION_SIZE_RATIO: f32 = 0.85;
const TITLE_SIZE_RATIO: f32 = 1.3;
const DISPLAY_SIZE_RATIO: f32 = 1.8;

/// Raising coverage to this power slightly emboldens smoothed edges, which light text on a dark
/// background needs.
const COVERAGE_GAMMA: f32 = 0.8;

/// When a face has no bold file, the strong roles widen every glyph by this fraction of its size.
const THICKENING_RATIO: f32 = 0.035;

const DIGITS: [char; 10] = ['0', '1', '2', '3', '4', '5', '6', '7', '8', '9'];

/// The glyph that a font shows for characters it does not have.
const MISSING: GlyphId = GlyphId(0);

/// The raw font files the toolkit draws with.
#[derive(Clone, Default)]
pub struct FontSources {
    /// The regular face.
    pub regular: Vec<u8>,

    /// The bold face. Without one, the strong roles thicken the regular face.
    pub strong: Option<Vec<u8>>,

    /// Faces tried in order for characters the main face lacks, such as CJK or symbols.
    pub fallbacks: Vec<FallbackFace>,
}

impl fmt::Debug for FontSources {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("FontSources")
            .field("regular", &format_args!("{} bytes", self.regular.len()))
            .field("strong", &self.strong.as_ref().map(Vec::len))
            .field("fallbacks", &self.fallbacks.len())
            .finish()
    }
}

/// Where a fallback face comes from.
///
/// Fallbacks are only read and parsed the first time a character needs them, so listing a large
/// system font here costs nothing until text in its script appears.
#[derive(Debug, Clone)]
pub enum FallbackFace {
    /// Font bytes already in memory, such as a face embedded in the binary.
    Bytes(Rc<[u8]>),

    /// A font file on disk, read on first use.
    File(PathBuf),
}

impl FallbackFace {
    fn load(&self) -> Option<FontVec> {
        let parsed = match self {
            Self::Bytes(bytes) => parse_face(bytes.to_vec()),
            Self::File(path) => match std::fs::read(path) {
                Ok(bytes) => parse_face(bytes),
                Err(error) => {
                    tracing::warn!(path = %path.display(), %error, "skipping a fallback font");
                    return None;
                }
            },
        };

        parsed
            .inspect_err(|error| tracing::warn!(%error, "skipping a fallback font"))
            .ok()
    }
}

/// The user's text size settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontSizes {
    /// Size of body text. Titles and display text scale from it.
    pub body: f32,

    /// Size of secondary text. Captions scale from it.
    pub secondary: f32,
}

impl Default for FontSizes {
    fn default() -> Self {
        Self {
            body: 13.0,
            secondary: 12.0,
        }
    }
}

/// A fallback face that is loaded the first time a character needs it.
struct LazyFace {
    source: FallbackFace,
    parsed: OnceCell<Option<FontVec>>,
}

impl fmt::Debug for LazyFace {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.source.fmt(formatter)
    }
}

impl LazyFace {
    fn get(&self) -> Option<&FontVec> {
        self.parsed.get_or_init(|| self.source.load()).as_ref()
    }
}

/// A face plus the fallbacks shared by every font built from it.
struct FaceStack {
    primary: FontVec,
    fallbacks: Rc<[LazyFace]>,
}

impl FaceStack {
    /// The face to draw `character` with and its glyph there.
    ///
    /// Characters that no face has get the main face's glyph for missing ones.
    fn find(&self, character: char) -> (&FontVec, GlyphId) {
        let index = self.primary.glyph_id(character);
        if index != MISSING {
            return (&self.primary, index);
        }

        self.fallbacks
            .iter()
            .filter_map(LazyFace::get)
            .map(|face| (face, face.glyph_id(character)))
            .find(|(_, index)| *index != MISSING)
            .unwrap_or((&self.primary, MISSING))
    }
}

/// How large a font's letters are compared to the lines it is meant for: the em size of a line that
/// is one pixel high.
///
/// All fonts are drawn at the share of the system's font. Going by each font's own line height
/// instead would make fonts with generous line spacing look small.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct EmShare(f32);

impl EmShare {
    /// The share of the font in `bytes`.
    ///
    /// # Errors
    ///
    /// Fails when the bytes are not a font, or it does not say how tall its lines are.
    pub(crate) fn of(bytes: &[u8]) -> Result<Self> {
        let face = FontRef::try_from_slice_and_index(bytes, 0).map_err(Error::BadFont)?;
        let em = face.units_per_em().ok_or(Error::MissingLineMetrics)?;

        Ok(Self(em / face.height_unscaled()))
    }
}

/// The scale that draws `face` with an em of `em_pixels`.
fn scale_for(face: &FontVec, em_pixels: f32) -> PxScale {
    let units_per_em = face.units_per_em().unwrap_or(1.0);
    PxScale::from(em_pixels * face.height_unscaled() / units_per_em)
}

/// The advance that all digits share, in physical pixels, or `None` for fonts without digits.
fn widest_digit(face: &FontVec, scale: PxScale) -> Option<f32> {
    let mut widest: f32 = 0.0;

    for digit in DIGITS {
        let index = face.glyph_id(digit);
        if index == MISSING {
            return None;
        }

        widest = widest.max(face.as_scaled(scale).h_advance(index));
    }

    Some(widest)
}

/// One glyph's placement and atlas position.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glyph {
    /// The quad relative to the pen position on the baseline, in logical pixels. Empty for spaces.
    pub bounds: Rect,

    /// Where the glyph is in the atlas.
    pub uv: UvRect,

    /// How far the pen moves after the glyph, in logical pixels.
    pub advance: f32,
}

#[derive(Debug, Default)]
struct GlyphCache {
    generation: u64,
    glyphs: HashMap<char, Glyph>,
}

/// One face at one size, with fallbacks for the characters it lacks. Glyphs are rasterised the
/// first time they are drawn.
pub struct Font {
    faces: Rc<FaceStack>,
    atlas: Rc<RefCell<GlyphAtlas>>,

    /// The em size in physical pixels.
    em_pixels: f32,
    pixel_scale: f32,

    /// The advance of every digit in physical pixels, so numbers don't jump as they change.
    digit_advance: Option<f32>,

    /// By how many physical pixels glyphs are widened to stand in for a bold face.
    thickening: u32,

    cache: RefCell<GlyphCache>,

    /// Distance from the baseline up to the top of tall letters, in logical pixels.
    pub ascent: f32,

    /// Distance from the baseline down to the bottom of descenders, as a negative number.
    pub descent: f32,

    /// Extra space the face asks for between lines.
    pub line_gap: f32,
}

impl fmt::Debug for Font {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Font")
            .field("em_pixels", &self.em_pixels)
            .field("ascent", &self.ascent)
            .field("descent", &self.descent)
            .finish_non_exhaustive()
    }
}

impl Font {
    fn new(
        faces: Rc<FaceStack>,
        atlas: Rc<RefCell<GlyphAtlas>>,
        em_share: EmShare,
        line_height: f32,
        pixel_scale: f32,
        thicken: bool,
    ) -> Self {
        let raster_height = line_height * pixel_scale;
        let em_pixels = raster_height * em_share.0;

        let scale = scale_for(&faces.primary, em_pixels);
        let digit_advance = widest_digit(&faces.primary, scale);

        let scaled = faces.primary.as_scaled(scale);
        let (ascent, descent) = (scaled.ascent(), scaled.descent());
        let line_gap = scaled.line_gap();

        Self {
            thickening: if thicken {
                (raster_height * THICKENING_RATIO).round().max(1.0) as u32
            } else {
                0
            },
            ascent: ascent / pixel_scale,
            descent: descent / pixel_scale,
            line_gap: line_gap / pixel_scale,
            faces,
            atlas,
            em_pixels,
            pixel_scale,
            digit_advance,
            cache: RefCell::default(),
        }
    }

    /// The distance between two baselines.
    pub fn line_height(&self) -> f32 {
        self.ascent - self.descent + self.line_gap
    }

    /// The baseline that centres a line of text vertically in `bounds`.
    pub fn centered_baseline(&self, bounds: Rect) -> f32 {
        bounds.y + bounds.h * 0.5 + f32::midpoint(self.ascent, self.descent)
    }

    /// The atlas texture glyphs are drawn from, once the atlas has been synced.
    pub fn texture(&self) -> Option<TextureId> {
        self.atlas.borrow().texture().map(|texture| texture.id)
    }

    /// The number of physical pixels per logical pixel this font was rasterised for.
    pub fn pixel_scale(&self) -> f32 {
        self.pixel_scale
    }

    /// The glyph for `character`, rasterising it into the atlas on first use.
    ///
    /// Returns `None` when the atlas is full, until the next sync.
    pub fn glyph(&self, character: char) -> Option<Glyph> {
        let generation = self.atlas.borrow().generation();
        let mut cache = self.cache.borrow_mut();

        if cache.generation != generation {
            cache.glyphs.clear();
            cache.generation = generation;
        }

        if let Some(glyph) = cache.glyphs.get(&character) {
            return Some(*glyph);
        }

        let glyph = self.rasterize(character)?;
        cache.glyphs.insert(character, glyph);
        Some(glyph)
    }

    fn rasterize(&self, character: char) -> Option<Glyph> {
        let (face, index) = self.faces.find(character);
        let scale = scale_for(face, self.em_pixels);
        let natural_advance = face.as_scaled(scale).h_advance(index);

        // Narrow digits are centred in the room that every digit gets. The shift is a whole pixel,
        // since a glyph between two pixels is a blurry one.
        let shared_advance = self.digit_advance.filter(|_| character.is_ascii_digit());
        let shift = shared_advance.map_or(0.0, |shared| ((shared - natural_advance) * 0.5).round());

        let advance = shared_advance.unwrap_or(natural_advance) + self.thickening as f32;
        let advance = advance / self.pixel_scale;

        let outline = face.outline_glyph(OutlineGlyph {
            id: index,
            scale,
            position: point(0.0, 0.0),
        });

        let Some(outline) = outline else {
            return Some(Glyph {
                bounds: Rect::ZERO,
                uv: UvRect::FULL,
                advance,
            });
        };

        let bounds = outline.px_bounds();
        let (width, height) = (bounds.width() as u32, bounds.height() as u32);
        let mut coverage = vec![0; width as usize * height as usize];
        outline.draw(|x, y, amount| {
            coverage[(y * width + x) as usize] = to_alpha(amount);
        });

        let (width, height, coverage) = shape_coverage(&coverage, width, height, self.thickening);

        let mut atlas = self.atlas.borrow_mut();
        let slot = atlas.allocate(width, height)?;
        atlas.write(slot, width, height, &coverage);

        let scale = self.pixel_scale;

        Some(Glyph {
            bounds: Rect::new(
                (bounds.min.x + shift) / scale,
                bounds.min.y / scale,
                width as f32 / scale,
                height as f32 / scale,
            ),
            uv: atlas.uv_of(slot, width, height),
            advance,
        })
    }
}

/// Applies the coverage gamma and, for faux bold, widens the glyph by `thickening` texels.
fn shape_coverage(
    coverage: &[u8],
    width: u32,
    height: u32,
    thickening: u32,
) -> (u32, u32, Vec<u8>) {
    let gamma: [u8; 256] = std::array::from_fn(|value| {
        ((value as f32 / 255.0).powf(COVERAGE_GAMMA) * 255.0 + 0.5) as u8
    });

    if thickening == 0 {
        return (
            width,
            height,
            coverage
                .iter()
                .map(|&value| gamma[usize::from(value)])
                .collect(),
        );
    }

    let widened = width + thickening;
    let mut shaped = vec![0; widened as usize * height as usize];

    for row in 0..height as usize {
        let source = &coverage[row * width as usize..(row + 1) * width as usize];
        let target = &mut shaped[row * widened as usize..(row + 1) * widened as usize];

        for (x, texel) in target.iter_mut().enumerate() {
            let first = x.saturating_sub(thickening as usize);
            let last = x.min(width as usize - 1);
            let strongest = if first <= last {
                source[first..=last].iter().copied().max().unwrap_or(0)
            } else {
                0
            };

            *texel = gamma[usize::from(strongest)];
        }
    }

    (widened, height, shaped)
}

fn parse_face(bytes: Vec<u8>) -> Result<FontVec> {
    // A collection holds several faces. The first is its regular one.
    FontVec::try_from_vec_and_index(bytes, 0).map_err(Error::BadFont)
}

/// The fixed set of text styles the widgets use, all sharing one glyph atlas.
#[derive(Debug)]
pub struct Fonts {
    /// Panel and dialog titles.
    pub title: Font,

    /// Body text: labels, fields and buttons.
    pub body: Font,

    /// Secondary text: descriptions and details.
    pub secondary: Font,

    /// The smallest text: hints and badges.
    pub caption: Font,

    /// Large bold headings.
    pub display_strong: Font,

    /// Bold titles.
    pub title_strong: Font,

    /// Bold body text.
    pub body_strong: Font,

    /// Bold secondary text.
    pub secondary_strong: Font,

    /// Bold captions.
    pub caption_strong: Font,

    atlas: Rc<RefCell<GlyphAtlas>>,
    em_share: EmShare,
    fallbacks: Rc<[LazyFace]>,
    samples: RefCell<Samples>,
    icons: RefCell<IconGlyphs>,
}

/// A few words drawn in a font that is not one of the interface's own.
#[derive(Debug)]
pub(crate) struct FontSample {
    /// Each glyph's quad relative to the start of the baseline, with its place in the atlas.
    pub(crate) glyphs: Vec<(Rect, UvRect)>,

    /// The font at the size the sample was drawn in, for its line metrics.
    ascent: f32,
    descent: f32,

    generation: u64,
}

impl FontSample {
    /// The baseline that centres the sample vertically in `bounds`.
    pub(crate) fn centered_baseline(&self, bounds: Rect) -> f32 {
        bounds.y + bounds.h * 0.5 + f32::midpoint(self.ascent, self.descent)
    }
}

/// How far the sample of a font is.
#[derive(Debug, Clone)]
pub(crate) enum SampleState {
    /// Not drawn yet. Asking again in a later frame gets it.
    Pending,
    Ready(Rc<FontSample>),

    /// The font cannot be read, or not be used for text.
    Unusable,
}

/// The samples drawn so far.
#[derive(Debug, Default)]
struct Samples {
    drawn: HashMap<PathBuf, SampleState>,

    /// How many fonts were read since the last sync.
    recently_read: usize,
}

impl Fonts {
    /// Parses the font files and builds every role for the given sizes and display scale.
    ///
    /// `em_share` is the share of the font that the sizes are meant for.
    ///
    /// # Errors
    ///
    /// Fails when the regular or bold face cannot be parsed.
    pub(crate) fn load(
        sources: &FontSources,
        em_share: EmShare,
        sizes: FontSizes,
        pixel_scale: f32,
    ) -> Result<Self> {
        let fallbacks: Rc<[LazyFace]> = sources
            .fallbacks
            .iter()
            .map(|source| LazyFace {
                source: source.clone(),
                parsed: OnceCell::new(),
            })
            .collect();

        let regular = Rc::new(FaceStack {
            primary: parse_face(sources.regular.clone())?,
            fallbacks: Rc::clone(&fallbacks),
        });

        let (strong, thicken) = match &sources.strong {
            Some(bytes) => (
                Rc::new(FaceStack {
                    primary: parse_face(bytes.clone())?,
                    fallbacks: Rc::clone(&fallbacks),
                }),
                false,
            ),
            None => (Rc::clone(&regular), true),
        };

        let atlas = Rc::new(RefCell::new(GlyphAtlas::new()));
        let line_height = |setting: f32| setting * SETTING_TO_PIXEL_SCALE;
        let regular_font = |setting: f32| {
            Font::new(
                Rc::clone(&regular),
                Rc::clone(&atlas),
                em_share,
                line_height(setting),
                pixel_scale,
                false,
            )
        };

        let strong_font = |setting: f32| {
            Font::new(
                Rc::clone(&strong),
                Rc::clone(&atlas),
                em_share,
                line_height(setting),
                pixel_scale,
                thicken,
            )
        };

        let title_size = sizes.body * TITLE_SIZE_RATIO;
        let caption_size = sizes.secondary * CAPTION_SIZE_RATIO;

        Ok(Self {
            title: regular_font(title_size),
            body: regular_font(sizes.body),
            secondary: regular_font(sizes.secondary),
            caption: regular_font(caption_size),
            display_strong: strong_font(sizes.body * DISPLAY_SIZE_RATIO),
            title_strong: strong_font(title_size),
            body_strong: strong_font(sizes.body),
            secondary_strong: strong_font(sizes.secondary),
            caption_strong: strong_font(caption_size),
            atlas,
            em_share,
            fallbacks,
            samples: RefCell::default(),
            icons: RefCell::default(),
        })
    }

    /// A built-in icon about `pixels` physical pixels across, from the same texture as the letters.
    pub(crate) fn icon(&self, icon: Icon, pixels: u32) -> Option<IconGlyph> {
        IconGlyphs::get(&self.icons, &self.atlas, icon, pixels)
    }

    /// `text` in the font at `path`, at the size of body text and cut off at `max_width`.
    ///
    /// Only a few fonts are read per frame, so a long list of samples stays smooth.
    pub(crate) fn sample(&self, path: &Path, text: &str, max_width: f32) -> SampleState {
        const READS_PER_FRAME: usize = 3;

        let generation = self.atlas.borrow().generation();
        let mut samples = self.samples.borrow_mut();

        match samples.drawn.get(path) {
            Some(SampleState::Ready(sample)) if sample.generation != generation => {}
            Some(state) => return state.clone(),
            None => {}
        }

        if samples.recently_read == READS_PER_FRAME {
            return SampleState::Pending;
        }

        samples.recently_read += 1;

        let state = match self.draw_sample(path, text, max_width) {
            Ok(sample) => SampleState::Ready(Rc::new(sample)),
            Err(error) => {
                tracing::debug!(
                    path = %path.display(),
                    error = &error as &dyn std::error::Error,
                    "a font has no sample"
                );

                SampleState::Unusable
            }
        };

        // An atlas that ran out of room grows before the next frame, and the sample is drawn again.
        if !self.needs_redraw() {
            samples.drawn.insert(path.to_owned(), state.clone());
        }

        state
    }

    fn draw_sample(&self, path: &Path, text: &str, max_width: f32) -> Result<FontSample> {
        let bytes = std::fs::read(path).map_err(|source| Error::ReadFont {
            path: path.to_owned(),
            source,
        })?;

        let faces = FaceStack {
            primary: parse_face(bytes)?,
            fallbacks: Rc::clone(&self.fallbacks),
        };

        let line_height = self.body.em_pixels / self.em_share.0 / self.body.pixel_scale;
        let font = Font::new(
            Rc::new(faces),
            Rc::clone(&self.atlas),
            self.em_share,
            line_height,
            self.body.pixel_scale,
            false,
        );

        let glyphs = super::layout(&font, text, 0.0)
            .take_while(|(_, glyph, start)| start + glyph.advance <= max_width)
            .filter(|(_, glyph, _)| !glyph.bounds.is_empty())
            .map(|(_, glyph, start)| (glyph.bounds.translate(Vec2::new(start, 0.0)), glyph.uv))
            .collect();

        Ok(FontSample {
            glyphs,
            ascent: font.ascent,
            descent: font.descent,
            generation: self.atlas.borrow().generation(),
        })
    }

    /// Creates or grows the atlas texture and uploads newly rasterised glyphs.
    ///
    /// Call once before drawing a frame, so a full atlas can grow before glyphs are needed, and once
    /// after drawing, so the glyphs the frame rasterised reach the GPU before it renders.
    ///
    /// # Errors
    ///
    /// Fails when the renderer cannot create the atlas texture.
    pub fn sync(&self, host: &mut dyn TextureHost) -> Result<()> {
        self.samples.borrow_mut().recently_read = 0;
        self.atlas.borrow_mut().sync(host)
    }

    /// Whether some glyph was skipped because the atlas was full. The frame should be drawn again after a sync.
    pub fn needs_redraw(&self) -> bool {
        self.atlas.borrow().has_overflowed()
    }

    /// Drops the atlas texture handle after the GPU device was lost, so the next sync uploads it again.
    pub fn forget_textures(&self) {
        self.atlas.borrow_mut().forget_texture();
    }

    /// Frees the atlas texture.
    pub fn release(&self, host: &mut dyn TextureHost) {
        self.atlas.borrow_mut().release(host);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thickening_widens_and_spreads_coverage() {
        let (width, height, shaped) = shape_coverage(&[0, 255, 0], 3, 1, 1);

        assert_eq!((width, height), (4, 1));
        assert_eq!(shaped, vec![0, 255, 255, 0]);
    }

    #[test]
    fn gamma_brightens_partial_coverage() {
        let (_, _, shaped) = shape_coverage(&[0, 128, 255], 3, 1, 0);

        assert_eq!(shaped[0], 0);
        assert!(shaped[1] > 128);
        assert_eq!(shaped[2], 255);
    }
}
