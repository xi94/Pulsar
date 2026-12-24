//! Release manifests, and checks that a downloaded build can be trusted.

use base64ct::{Base64, Encoding as _};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use crate::error::{Error, Result};

/// A release version. Newer ones compare as greater.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Version {
    major: u32,
    minor: u32,
    patch: u32,
}

impl Version {
    /// The version `major.minor.patch`.
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    /// Reads `major.minor.patch`, where the last two may be left out.
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.trim().split('.');
        let major = parts.next()?.parse().ok()?;
        let mut optional = || parts.next().map_or(Some(0), |part| part.parse().ok());

        let version = Self {
            major,
            minor: optional()?,
            patch: optional()?,
        };

        parts.next().is_none().then_some(version)
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// The description of a release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    /// The release's version.
    pub version: String,

    /// The address of the build.
    pub url: String,

    /// The SHA-256 of the build, in hex.
    pub sha256: String,

    /// The signature over that hash, in base64.
    pub signature: String,

    /// The oldest version that can update itself to this one.
    #[serde(default = "no_minimum")]
    pub min_upgrade_version: String,

    /// The release notes.
    #[serde(default)]
    pub notes: String,
}

fn no_minimum() -> String {
    Version::default().to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offer {
    /// This is the newest version.
    UpToDate,

    /// The program can update itself.
    Available,

    /// There is a newer version, but the user has to install it.
    ManualUpgrade,
}

impl Manifest {
    /// Reads a manifest.
    ///
    /// # Errors
    ///
    /// Fails when it is not JSON or lacks a required part.
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        serde_json::from_slice(bytes).map_err(Error::DamagedManifest)
    }

    /// Writes the manifest the way [`Self::parse`] reads it.
    pub fn to_json(&self) -> String {
        // It has nothing but text in it, which always has a JSON form.
        serde_json::to_string_pretty(self).expect("text can be written as JSON")
    }

    /// The offer for someone who runs `current`.
    ///
    /// # Errors
    ///
    /// Fails when the manifest's versions are not versions.
    pub fn offer(&self, current: Version, can_update_itself: bool) -> Result<Offer> {
        let latest = Version::parse(&self.version).ok_or(Error::UnreadableVersion)?;
        let minimum = Version::parse(&self.min_upgrade_version).ok_or(Error::UnreadableVersion)?;

        Ok(if latest <= current {
            Offer::UpToDate
        } else if current < minimum || !can_update_itself {
            Offer::ManualUpgrade
        } else {
            Offer::Available
        })
    }

    /// Checks that `build` is what this manifest describes and that the holder of `key` signed
    /// it. Never install a build that did not pass.
    ///
    /// # Errors
    ///
    /// Fails when the hash or the signature does not match.
    pub fn verify(&self, build: &[u8], key: &[u8; 32]) -> Result<()> {
        let digest = Sha256::digest(build);
        if !base16ct::lower::encode_string(&digest).eq_ignore_ascii_case(&self.sha256) {
            return Err(Error::HashMismatch);
        }

        let mut buffer = [0; Signature::BYTE_SIZE];
        let signature = Base64::decode(&self.signature, &mut buffer)
            .ok()
            .and_then(|bytes| Signature::from_slice(bytes).ok())
            .ok_or(Error::MalformedSignature)?;

        VerifyingKey::from_bytes(key)
            .and_then(|key| key.verify_strict(&digest, &signature))
            .map_err(Error::SignatureRejected)
    }
}

#[cfg(test)]
mod tests {
    use ed25519_dalek::{Signer as _, SigningKey};

    use super::*;

    const BUILD: &[u8] = b"pretend this is a program";

    fn signer(seed: u8) -> SigningKey {
        SigningKey::from_bytes(&[seed; 32])
    }

    /// Signs the way the release tool does: the signature covers the build's hash, not the build.
    fn signed_manifest(build: &[u8], signer: &SigningKey) -> Manifest {
        let digest = Sha256::digest(build);
        Manifest {
            version: "0.8.0".to_owned(),
            url: "https://example.com/Program.exe".to_owned(),
            sha256: base16ct::lower::encode_string(&digest),
            signature: Base64::encode_string(&signer.sign(&digest).to_bytes()),
            min_upgrade_version: "0.6.0".to_owned(),
            notes: String::new(),
        }
    }

    fn public(signer: &SigningKey) -> [u8; 32] {
        signer.verifying_key().to_bytes()
    }

    #[test]
    fn a_signed_build_passes_verification() {
        let signer = signer(1);
        assert!(
            signed_manifest(BUILD, &signer)
                .verify(BUILD, &public(&signer))
                .is_ok()
        );
    }

    #[test]
    fn a_build_changed_after_signing_is_refused() {
        let signer = signer(1);
        let mut build = BUILD.to_vec();
        build[0] ^= 1;

        let refused = signed_manifest(BUILD, &signer).verify(&build, &public(&signer));
        assert!(matches!(refused, Err(Error::HashMismatch)));
    }

    #[test]
    fn a_swapped_build_with_a_matching_hash_but_the_old_signature_is_refused() {
        let signer = signer(1);
        let swapped = b"someone else's build";
        let mut manifest = signed_manifest(BUILD, &signer);
        manifest.sha256 = signed_manifest(swapped, &signer).sha256;

        let refused = manifest.verify(swapped, &public(&signer));
        assert!(matches!(refused, Err(Error::SignatureRejected(_))));
    }

    #[test]
    fn a_build_signed_with_another_key_is_refused() {
        let refused = signed_manifest(BUILD, &signer(2)).verify(BUILD, &public(&signer(1)));
        assert!(matches!(refused, Err(Error::SignatureRejected(_))));
    }

    #[test]
    fn a_malformed_signature_is_refused() {
        let signer = signer(1);
        for signature in ["not base64 at all!", "", "YWJj"] {
            let mut manifest = signed_manifest(BUILD, &signer);
            manifest.signature = signature.to_owned();
            let refused = manifest.verify(BUILD, &public(&signer));
            assert!(matches!(refused, Err(Error::MalformedSignature)));
        }
    }

    #[test]
    fn a_complete_manifest_parses() {
        let manifest = Manifest::parse(
            br#"{"version": "0.8.0", "url": "https://example.com/Program.exe", "sha256": "ab",
                 "signature": "cd", "min_upgrade_version": "0.6.0", "notes": "Fixes"}"#,
        )
        .expect("complete");
        assert_eq!(manifest.version, "0.8.0");
        assert_eq!(manifest.url, "https://example.com/Program.exe");
        assert_eq!(manifest.min_upgrade_version, "0.6.0");
        assert_eq!(manifest.notes, "Fixes");
    }

    #[test]
    fn a_manifest_without_optional_fields_gets_their_defaults() {
        let manifest = Manifest::parse(
            br#"{"version": "0.8.0", "url": "u", "sha256": "ab", "signature": "cd"}"#,
        )
        .expect("complete enough");
        assert_eq!(manifest.min_upgrade_version, "0.0.0");
        assert_eq!(manifest.notes, "");
    }

    #[test]
    fn a_manifest_missing_a_signature_or_not_json_at_all_is_refused() {
        for text in [
            r#"{"version": "0.8.0", "url": "u", "sha256": "ab"}"#,
            "<html>404</html>",
            r#"["version", "0.8.0"]"#,
        ] {
            assert!(Manifest::parse(text.as_bytes()).is_err(), "{text}");
        }
    }

    #[test]
    fn only_newer_versions_are_offered_and_very_old_ones_upgrade_by_hand() {
        let manifest = signed_manifest(BUILD, &signer(1));
        let offer = |current: &str, can_update_itself| {
            let current = Version::parse(current).expect("a version");
            manifest
                .offer(current, can_update_itself)
                .expect("readable versions")
        };

        assert_eq!(offer("0.8.0", true), Offer::UpToDate);
        assert_eq!(offer("0.10.0", true), Offer::UpToDate);
        assert_eq!(offer("0.7.9", true), Offer::Available);
        assert_eq!(offer("0.7.9", false), Offer::ManualUpgrade);
        assert_eq!(offer("0.5", true), Offer::ManualUpgrade);
    }

    #[test]
    fn versions_have_up_to_three_numbers() {
        assert_eq!(
            Version::parse("1.2").map(|version| version.to_string()),
            Some("1.2.0".into())
        );

        for text in ["", "v1", "1..2", "1.2.3.4", "1.x"] {
            assert_eq!(Version::parse(text), None, "{text}");
        }
    }
}
