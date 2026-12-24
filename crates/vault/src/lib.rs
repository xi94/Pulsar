//! Encrypts data under a master password.
//!
//! A random [`DataKey`] encrypts the data. The master password, stretched with Argon2id, wraps that
//! key, so nothing is ever encrypted with the password itself, and a new password does not need
//! everything to be encrypted again. Both steps use XChaCha20-Poly1305. The results are the same as
//! libsodium's.
//!
//! Two things are worth keeping, and both can be saved with serde: the [`KeyParams`], which turn the
//! password back into the key, and the [`Sealed`] data. Neither holds a secret that is readable
//! without the password.
//!
//! ```
//! use vault::{DataKey, Error};
//!
//! # fn main() -> vault::Result<()> {
//! let (key, params) = DataKey::create("correct horse battery staple")?;
//! let sealed = key.seal(b"a secret")?;
//!
//! // Later, with what was saved:
//! let key = DataKey::unlock("correct horse battery staple", &params)?;
//! assert_eq!(key.open(&sealed)?.as_slice(), b"a secret");
//!
//! let refused = DataKey::unlock("a guess", &params);
//! assert!(matches!(refused, Err(Error::WrongPassword)));
//! # Ok(())
//! # }
//! ```

mod base64;
mod error;
mod hex;
mod key;
mod sealed;

pub use error::{Error, Result};
pub use key::{DataKey, KeyParams};
pub use sealed::Sealed;
