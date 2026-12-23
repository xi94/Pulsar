//! The Riot Client as it is installed on this computer, and signing in to it.
//!
//! A [`Login`] uses the client's own window the way a person would, through the interface that the
//! system offers to screen readers. It never talks to the local servers of the client.
//!
//! ```no_run
//! use std::path::Path;
//!
//! let picked = Path::new(r"D:\Games\Riot Client\RiotClientServices.exe");
//!
//! match riot_client::executable_near(picked) {
//!     Some(client) => println!("the client is {}", client.display()),
//!     None => println!("that is not the Riot Client"),
//! }
//! ```

#[cfg(any(windows, test))]
mod arrow;
mod attempt;
mod client;
mod error;
#[cfg(any(target_os = "macos", test))]
mod form;
mod location;
mod login;
mod product;
mod stored_sign_in;
mod timeline;
mod watch;

#[cfg(windows)]
#[path = "windows/mod.rs"]
mod system;

#[cfg(target_os = "macos")]
#[path = "macos/mod.rs"]
mod system;

#[cfg(not(any(windows, target_os = "macos")))]
#[path = "unsupported.rs"]
mod system;

pub use error::{Error, Result};
pub use location::{DEFAULT_FOLDER, EXECUTABLE_EXTENSION, EXECUTABLE_NAME, executable_near};
pub use login::{Credentials, LeftToUser, Login, Options, Outcome};
pub use product::Product;
pub use system::{open_permission_settings, show_forgotten_client, supports};
pub use timeline::{Step, StepState, TimedStep, Timeline};
