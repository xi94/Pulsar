//! The fonts that the application's windows share.

use std::rc::Rc;

use crate::graphics::TextureHost;
use crate::style::Style;
use crate::text::{
    EmShare, FallbackFace, FontSizes, FontSources, Fonts, InstalledFont, InstalledFonts,
};
use crate::ui::Context;
use crate::{Error, Result};

/// The fonts in use, one set for every display scale that a window is shown at.
///
/// Windows on displays with the same scale share a set, and with it the texture of its letters.
pub(super) struct FontShelf {
    standard: StandardFont,
    choice: FontChoice,
    sets: Vec<Rc<Fonts>>,

    /// Fonts of an earlier choice, until no window draws with them any more.
    outdated: Vec<Rc<Fonts>>,
}

impl FontShelf {
    /// Starts with the font of `style`. `sources` replaces the system's own font.
    pub(super) fn new(sources: Option<&FontSources>, style: &Style) -> Result<Self> {
        Ok(Self {
            standard: StandardFont::new(match sources {
                Some(sources) => sources.clone(),
                None => system_font_sources()?,
            })?,
            choice: FontChoice::of(style),
            sets: Vec::new(),
            outdated: Vec::new(),
        })
    }

    /// Whether `style` asks for other fonts than the ones on the shelf.
    pub(super) fn is_outdated(&self, style: &Style) -> bool {
        self.choice != FontChoice::of(style)
    }

    /// Goes over to the font of `style`. Every window has to get its fonts again after this.
    pub(super) fn follow(&mut self, style: &Style) {
        self.choice = FontChoice::of(style);
        self.outdated.append(&mut self.sets);
    }

    /// The fonts for a window at `pixel_scale`, which are loaded if no other window has them yet.
    /// `ctx` knows the fonts that are installed.
    pub(super) fn get(&mut self, ctx: &mut Context, pixel_scale: f32) -> Result<Rc<Fonts>> {
        let on_shelf = self
            .sets
            .iter()
            .find(|fonts| fonts.body.pixel_scale() == pixel_scale);

        if let Some(fonts) = on_shelf {
            return Ok(Rc::clone(fonts));
        }

        let fonts = Rc::new(self.load(ctx, pixel_scale)?);
        self.sets.push(Rc::clone(&fonts));
        Ok(fonts)
    }

    /// Loads the chosen font, or the standard one when none is chosen or it cannot be used.
    fn load(&self, ctx: &mut Context, pixel_scale: f32) -> Result<Fonts> {
        let StandardFont { sources, em_share } = &self.standard;

        if let Some(file) = &self.choice.file {
            let installed = ctx.wait_for_installed_fonts();
            let chosen = chosen_font_sources(&installed, file, sources)
                .and_then(|chosen| Fonts::load(&chosen, *em_share, self.choice.sizes, pixel_scale));

            match chosen {
                Ok(fonts) => return Ok(fonts),
                Err(error) => tracing::warn!(
                    font = %file,
                    error = &error as &dyn std::error::Error,
                    "the chosen font cannot be used"
                ),
            }
        }

        Fonts::load(sources, *em_share, self.choice.sizes, pixel_scale)
    }

    /// Lets go of the fonts that no window uses any more.
    pub(super) fn drop_unused(&mut self, host: &mut dyn TextureHost) {
        for sets in [&mut self.sets, &mut self.outdated] {
            sets.retain(|fonts| {
                let is_used = Rc::strong_count(fonts) > 1;
                if !is_used {
                    fonts.release(host);
                }

                is_used
            });
        }
    }

    /// Has every letter uploaded again, after the graphics device was lost.
    pub(super) fn forget_textures(&self) {
        for fonts in self.sets.iter().chain(&self.outdated) {
            fonts.forget_textures();
        }
    }
}

/// The parts of the style that the fonts are built from.
#[derive(Debug, Clone, PartialEq)]
struct FontChoice {
    file: Option<String>,
    sizes: FontSizes,
}

impl FontChoice {
    fn of(style: &Style) -> Self {
        Self {
            file: style.font.clone(),
            sizes: style.font_sizes,
        }
    }
}

/// The font that is used until the user chooses another. Sizes are meant for this one.
struct StandardFont {
    sources: FontSources,
    em_share: EmShare,
}

impl StandardFont {
    fn new(sources: FontSources) -> Result<Self> {
        let em_share = EmShare::of(&sources.regular)?;
        Ok(Self { sources, em_share })
    }
}

fn chosen_font_sources(
    installed: &InstalledFonts,
    file: &str,
    standard: &FontSources,
) -> Result<FontSources> {
    let path = InstalledFont::locate(file);
    let regular = std::fs::read(&path).map_err(|source| Error::ReadFont { path, source })?;

    let strong = installed
        .find(file)
        .and_then(|font| installed.strong_partner(font))
        .and_then(|font| std::fs::read(font.path()).ok());

    // The standard font fills in for characters that the chosen one lacks.
    let mut fallbacks = vec![FallbackFace::Bytes(standard.regular.as_slice().into())];
    fallbacks.extend(standard.fallbacks.iter().cloned());

    Ok(FontSources {
        regular,
        strong,
        fallbacks,
    })
}

fn system_font_sources() -> Result<FontSources> {
    let fonts = crate::platform::system_fonts()?;

    Ok(FontSources {
        regular: fonts.regular,
        strong: fonts.strong,
        fallbacks: fonts
            .fallbacks
            .into_iter()
            .map(FallbackFace::File)
            .collect(),
    })
}
