//! What can go wrong with keys and encrypted data.

/// What every fallible function in this crate returns.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Why something could not be encrypted or decrypted. No message ever contains a password, a key or
/// decrypted data.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The master password is wrong, or its wrapped key was changed.
    #[error("the master password is wrong")]
    WrongPassword,

    /// Argon2 could not run, because of unusable limits or too little memory.
    #[error("could not derive a key from the master password")]
    KeyDerivation(#[source] argon2::Error),

    /// The system could not give random numbers, which every key is made of.
    #[error("the system has no random numbers")]
    Randomness(#[source] getrandom::Error),

    /// The data could not be encrypted.
    #[error("could not encrypt the data")]
    Encryption,

    /// The data was changed, or was encrypted with another key.
    #[error("the vault was changed or belongs to another key")]
    Decryption,
}
