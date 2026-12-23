//! Signing a release, so that the programs of the users accept it.

use std::fmt;

use base64ct::{Base64, Encoding as _};
use ed25519_dalek::{KEYPAIR_LENGTH, Signer as _};
use sha2::{Digest as _, Sha256};
use zeroize::Zeroizing;

use crate::error::{Error, Result};
use crate::install::version_of;
use crate::release::{Manifest, Version};

/// What the manifest's address calls the version, until the build says which one it is.
const VERSION_PLACEHOLDER: &str = "{version}";

/// The key that releases are signed with. Whoever has it can put any program on the computers of
/// the users, so keep it out of repositories, logs and build servers.
pub struct SigningKey(ed25519_dalek::SigningKey);

impl SigningKey {
    /// Reads a key from hex: 32 secret bytes, followed by the 32 bytes of its public half.
    ///
    /// # Errors
    ///
    /// Fails when the text has another length, is not hex, or has halves that do not belong
    /// together.
    pub fn from_hex(text: &str) -> Result<Self> {
        let bytes = Zeroizing::new(decode_hex(text.trim()).ok_or(Error::MalformedKey)?);

        ed25519_dalek::SigningKey::from_keypair_bytes(&bytes)
            .map(Self)
            .map_err(|_| Error::MalformedKey)
    }

    /// The public half, which programs check their updates with. It is not a secret.
    pub fn public(&self) -> [u8; 32] {
        self.0.verifying_key().to_bytes()
    }
}

impl fmt::Debug for SigningKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("SigningKey").finish_non_exhaustive()
    }
}

impl Manifest {
    /// Describes and signs `build`, a Windows program. The version comes from its resources.
    ///
    /// The build will be at `url`, where `{version}` stands for the version. Every older version
    /// may update itself to this one.
    ///
    /// ```no_run
    /// use updater::{Manifest, SigningKey};
    ///
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// let key = SigningKey::from_hex(&std::env::var("SIGNING_KEY")?)?;
    /// let build = std::fs::read("Program.exe")?;
    ///
    /// let url = "https://example.com/v{version}/Program.exe";
    /// let manifest = Manifest::sign(&build, url, "It starts faster.", &key)?;
    /// std::fs::write("update.json", manifest.to_json())?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// Fails when `build` is not a program with a version.
    pub fn sign(build: &[u8], url: &str, notes: &str, key: &SigningKey) -> Result<Self> {
        let version = version_of(build).ok_or(Error::NotAProgram)?.to_string();
        let digest = Sha256::digest(build);

        Ok(Self {
            url: url.replace(VERSION_PLACEHOLDER, &version),
            version,
            sha256: format!("{digest:x}"),
            signature: Base64::encode_string(&key.0.sign(&digest).to_bytes()),
            min_upgrade_version: Version::default().to_string(),
            notes: notes.trim().replace('\r', ""),
        })
    }
}

fn decode_hex(text: &str) -> Option<[u8; KEYPAIR_LENGTH]> {
    if text.len() != KEYPAIR_LENGTH * 2 || !text.is_ascii() {
        return None;
    }

    let mut bytes = [0; KEYPAIR_LENGTH];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[index * 2..index * 2 + 2], 16).ok()?;
    }

    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes
            .iter()
            .fold(String::new(), |text, byte| text + &format!("{byte:02x}"))
    }

    fn keypair() -> [u8; KEYPAIR_LENGTH] {
        ed25519_dalek::SigningKey::from_bytes(&[3; 32]).to_keypair_bytes()
    }

    #[test]
    fn a_key_is_read_from_hex() {
        let key = SigningKey::from_hex(&format!("{}\n", hex(&keypair()))).expect("a key");
        assert_eq!(key.public(), keypair()[32..]);
    }

    #[test]
    fn a_damaged_key_is_refused() {
        let mut mixed_up = keypair();
        mixed_up[40] ^= 1;

        for text in [
            String::new(),
            "zz".repeat(KEYPAIR_LENGTH),
            hex(&[3; 32]),
            hex(&mixed_up),
        ] {
            assert!(matches!(
                SigningKey::from_hex(&text),
                Err(Error::MalformedKey)
            ));
        }
    }

    #[test]
    fn printing_a_key_does_not_give_it_away() {
        let key = SigningKey::from_hex(&hex(&keypair())).expect("a key");
        assert_eq!(format!("{key:?}"), "SigningKey { .. }");
    }

    #[cfg(windows)]
    #[test]
    fn a_signed_program_passes_the_check_of_the_users() {
        let system = std::env::var("SystemRoot").expect("Windows sets it");
        let build = std::fs::read(format!("{system}\\System32\\notepad.exe")).expect("a program");
        let key = SigningKey::from_hex(&hex(&keypair())).expect("a key");

        let signed = Manifest::sign(&build, "https://example.com/{version}", " New\r\n", &key)
            .expect("notepad has a version");

        let read = Manifest::parse(signed.to_json().as_bytes()).expect("it is complete");

        assert_eq!(read, signed);
        assert_eq!(read.url, format!("https://example.com/{}", read.version));
        assert_eq!(read.notes, "New");
        assert!(read.verify(&build, &key.public()).is_ok());
    }
}
