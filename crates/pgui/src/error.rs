//! The error type of the library.

use std::io;
use std::path::PathBuf;

/// The result type of every fallible function in this crate.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// An error reported by a graphics API or its driver. Every API has its own errors.
pub type GraphicsError = Box<dyn std::error::Error + Send + Sync>;

/// An error between an application, its window and the GPU.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The event loop could not start, or stopped early.
    #[error("the event loop failed")]
    EventLoop(#[from] winit::error::EventLoopError),

    /// The system refused to create a window.
    #[error("the window could not be created")]
    CreateWindow(#[from] winit::error::OsError),

    /// There is no display to open a flyout on.
    #[error("there is no display to open a window on")]
    NoDisplay,

    /// The system did not take the icon for the notification area or the menu bar.
    #[error("the system refused the tray icon")]
    TrayIcon(#[source] Box<dyn std::error::Error + Send + Sync>),

    /// The window icon's pixels do not match its size.
    #[error("the window icon is invalid")]
    BadIcon(#[from] winit::window::BadIcon),

    /// None of the interface fonts this system should have is installed.
    #[error("no interface font is installed, looked for {}", wanted.join(", "))]
    NoSystemFont {
        /// The font files that were looked for.
        wanted: &'static [&'static str],
    },

    /// A font is installed but could not be read.
    #[error("could not read the font {}", path.display())]
    ReadFont {
        /// The font's file.
        path: PathBuf,

        /// The underlying system error.
        source: io::Error,
    },

    /// The file is not a font the library can draw with.
    #[error("the font file could not be parsed")]
    BadFont(#[from] ab_glyph::InvalidFont),

    /// The font does not say how tall its lines are, so text cannot be laid out with it.
    #[error("the font has no line metrics")]
    MissingLineMetrics,

    /// The bytes are not an image in a supported format, or the image is damaged.
    #[error("the image could not be read")]
    BadImage(#[from] image::ImageError),

    /// The image has no pixels, or not as many as its size says.
    #[error("the image's pixels do not match its size")]
    TextureSizeMismatch,

    /// The image is larger than the GPU can hold.
    #[error("a {width}x{height} image is larger than the GPU can hold")]
    #[expect(missing_docs, reason = "described with the error")]
    TextureTooLarge { width: u32, height: u32 },

    /// The GPU has no room for the image.
    #[error("the image could not be uploaded to the GPU")]
    CreateTexture(#[source] GraphicsError),

    /// A graphics API cannot draw into the window.
    #[error("{api} could not start")]
    StartGraphics {
        /// The graphics API, such as "Direct3D 11".
        api: &'static str,

        /// The error reported by the system or the driver.
        source: GraphicsError,
    },

    /// The graphics device went away, for example during a driver update.
    #[error("the graphics device was lost")]
    DeviceLost(#[source] GraphicsError),

    /// The graphics device is gone and its replacement has not started yet.
    #[error("there is no graphics device at the moment")]
    NoGraphicsDevice,
}
