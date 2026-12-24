//! The operating system's interface fonts.
//!
//! The toolkit draws text with the same typeface as the rest of the system. This module finds that
//! face, its bold weight, and fallback faces that cover scripts and symbols the interface face
//! lacks. Fallbacks are returned as paths and only read when a character needs them.

use std::fmt;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

/// The interface font files found on this system.
#[derive(Clone, Default)]
pub(crate) struct SystemFonts {
    /// The regular interface face.
    pub regular: Vec<u8>,

    /// The semibold or bold interface face, if the system has one.
    pub strong: Option<Vec<u8>>,

    /// Faces for scripts and symbols the interface face lacks, in the order to try them.
    pub fallbacks: Vec<PathBuf>,
}

impl fmt::Debug for SystemFonts {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SystemFonts")
            .field("regular", &format_args!("{} bytes", self.regular.len()))
            .field("strong", &self.strong.as_ref().map(Vec::len))
            .field("fallbacks", &self.fallbacks)
            .finish()
    }
}

/// The folder of the fonts that come with the system.
pub(crate) fn system_font_folder() -> PathBuf {
    let mut folders = candidates().folders;
    folders.swap_remove(0)
}

/// Candidate files for one platform, each list in order of preference.
struct Candidates {
    /// The system's own font folder comes first.
    folders: Vec<PathBuf>,
    regular: &'static [&'static str],
    strong: &'static [&'static str],
    fallbacks: &'static [&'static str],
}

/// Loads the system's interface fonts.
///
/// # Errors
///
/// Fails when none of the expected interface faces exists, for example on a minimal Linux install
/// without any fonts.
pub(crate) fn system_fonts() -> Result<SystemFonts> {
    let candidates = candidates();

    let regular_path =
        first_existing(&candidates.folders, candidates.regular).ok_or(Error::NoSystemFont {
            wanted: candidates.regular,
        })?;

    let regular = std::fs::read(&regular_path).map_err(|source| Error::ReadFont {
        path: regular_path.clone(),
        source,
    })?;

    let strong = first_existing(&candidates.folders, candidates.strong)
        .and_then(|path| std::fs::read(path).ok());

    let fallbacks = candidates
        .fallbacks
        .iter()
        .filter_map(|file| find(&candidates.folders, file))
        .collect();

    tracing::debug!(path = %regular_path.display(), "loaded the interface font");

    Ok(SystemFonts {
        regular,
        strong,
        fallbacks,
    })
}

fn first_existing(folders: &[PathBuf], files: &[&str]) -> Option<PathBuf> {
    files.iter().find_map(|file| find(folders, file))
}

fn find(folders: &[PathBuf], file: &str) -> Option<PathBuf> {
    folders
        .iter()
        .map(|folder| folder.join(file))
        .find(|path| Path::is_file(path))
}

#[cfg(target_os = "windows")]
fn candidates() -> Candidates {
    let windows =
        std::env::var_os("WINDIR").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);

    Candidates {
        folders: vec![windows.join("Fonts")],
        regular: &["segoeui.ttf"],
        // Bold is too heavy for labels in a dense interface, so it is only the fallback.
        strong: &["seguisb.ttf", "segoeuib.ttf"],
        fallbacks: &[
            "LeelawUI.ttf",
            "YuGothM.ttc",
            "meiryo.ttc",
            "malgun.ttf",
            "msjh.ttc",
            "msyh.ttc",
            "seguisym.ttf",
            "seguiemj.ttf",
        ],
    }
}

#[cfg(target_os = "macos")]
fn candidates() -> Candidates {
    // San Francisco ships as one variable font. Its default instance is the regular weight.
    Candidates {
        folders: vec![
            PathBuf::from("/System/Library/Fonts"),
            PathBuf::from("/System/Library/Fonts/Supplemental"),
            PathBuf::from("/Library/Fonts"),
        ],
        regular: &["SFNS.ttf", "SFNSText.ttf", "Helvetica.ttc"],
        strong: &[],
        fallbacks: &[
            "Thonburi.ttc",
            "Hiragino Sans GB.ttc",
            "AppleSDGothicNeo.ttc",
            "STHeiti Medium.ttc",
            "Apple Symbols.ttf",
        ],
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn candidates() -> Candidates {
    let mut folders = vec![
        PathBuf::from("/usr/share/fonts/truetype/dejavu"),
        PathBuf::from("/usr/share/fonts/TTF"),
        PathBuf::from("/usr/share/fonts/dejavu"),
        PathBuf::from("/usr/share/fonts/truetype/noto"),
        PathBuf::from("/usr/share/fonts/noto"),
        PathBuf::from("/usr/share/fonts/opentype/noto"),
        PathBuf::from("/usr/share/fonts/noto-cjk"),
    ];

    if let Some(home) = std::env::var_os("HOME") {
        folders.push(PathBuf::from(home).join(".local/share/fonts"));
    }

    Candidates {
        folders,
        regular: &["NotoSans-Regular.ttf", "DejaVuSans.ttf"],
        strong: &[
            "NotoSans-SemiBold.ttf",
            "NotoSans-Bold.ttf",
            "DejaVuSans-Bold.ttf",
        ],
        fallbacks: &[
            "NotoSansCJK-Regular.ttc",
            "NotoSansThai-Regular.ttf",
            "DejaVuSans.ttf",
            "NotoSansSymbols2-Regular.ttf",
        ],
    }
}
