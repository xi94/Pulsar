//! The key that encrypts the data, and how a password wraps it.

use std::fmt;

use argon2::{Algorithm, Argon2, Params, Version};
use blake2::Blake2bMac;
use blake2::digest::consts::U32;
use blake2::digest::{KeyInit as _, Mac as _};
use chacha20poly1305::aead::Aead as _;
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::sealed::{NONCE_SIZE, Sealed, TAG_SIZE};
use crate::{Error, Result, hex};

const KEY_SIZE: usize = 32;
const SALT_SIZE: usize = 16;

/// Argon2id passes for new keys, libsodium's "moderate" setting.
const NEW_PASSES: u32 = 3;

/// Argon2id memory for new keys in bytes, libsodium's "moderate" setting.
const NEW_MEMORY: u64 = 256 * 1024 * 1024;

/// libsodium's "sensitive" setting. Saved limits are capped here, so a changed file cannot
/// exhaust the computer's memory.
const MAX_PASSES: u32 = 4;
const MAX_MEMORY: u64 = 1024 * 1024 * 1024;
const BYTES_PER_KIB: u64 = 1024;

/// The parameters that wrap a [`DataKey`]. Keep it next to the encrypted data, since the password
/// alone does not bring the key back. It holds no secret by itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyParams {
    #[serde(rename = "salt_hex", with = "hex")]
    salt: [u8; SALT_SIZE],
    #[serde(rename = "ops_limit")]
    passes: u32,
    #[serde(rename = "mem_limit")]
    memory: u64,
    #[serde(rename = "wrap_nonce_hex", with = "hex")]
    wrap_nonce: [u8; NONCE_SIZE],
    #[serde(rename = "wrapped_dek_hex", with = "hex")]
    wrapped_key: [u8; KEY_SIZE + TAG_SIZE],
}

/// The key that everything is encrypted with. Holding one means the vault is unlocked.
///
/// It stays at one place in memory. Handing it on would otherwise leave copies on the stack, which
/// is a part of every crash report.
#[derive(Clone)]
pub struct DataKey(Box<Zeroizing<[u8; KEY_SIZE]>>);

impl fmt::Debug for DataKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("DataKey(..)")
    }
}

impl DataKey {
    /// Makes a new random key and wraps it with `password`. This takes about a second on purpose,
    /// so run it off the UI thread.
    ///
    /// # Errors
    ///
    /// Fails when there is not enough memory for Argon2, or when the system has no random numbers.
    pub fn create(password: &str) -> Result<(Self, KeyParams)> {
        Self::create_with(password, NEW_PASSES, NEW_MEMORY)
    }

    fn create_with(password: &str, passes: u32, memory: u64) -> Result<(Self, KeyParams)> {
        let mut key = Self::empty();
        getrandom::fill(key.0.as_mut_slice()).map_err(Error::Randomness)?;

        let params = key.wrap(password, passes, memory)?;
        Ok((key, params))
    }

    /// Wraps the same key with a new password. What it encrypted stays as it is and opens with
    /// either password, so forget the old [`KeyParams`]. As slow as [`DataKey::create`].
    ///
    /// ```
    /// use vault::DataKey;
    ///
    /// # fn main() -> vault::Result<()> {
    /// let (key, _) = DataKey::create("old password")?;
    /// let sealed = key.seal(b"a secret")?;
    ///
    /// let params = key.rewrap("new password")?;
    /// let key = DataKey::unlock("new password", &params)?;
    /// assert_eq!(key.open(&sealed)?.as_slice(), b"a secret");
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// Fails when there is not enough memory for Argon2, or when the system has no random numbers.
    pub fn rewrap(&self, password: &str) -> Result<KeyParams> {
        self.wrap(password, NEW_PASSES, NEW_MEMORY)
    }

    fn wrap(&self, password: &str, passes: u32, memory: u64) -> Result<KeyParams> {
        let (mut salt, mut wrap_nonce) = ([0; SALT_SIZE], [0; NONCE_SIZE]);
        getrandom::fill(&mut salt).map_err(Error::Randomness)?;
        getrandom::fill(&mut wrap_nonce).map_err(Error::Randomness)?;

        let wrapping_key = stretch(password, &salt, passes, memory)?;
        let wrapped_key = cipher(&wrapping_key)
            .encrypt(&XNonce::from(wrap_nonce), self.0.as_slice())
            .ok()
            .and_then(|sealed| sealed.try_into().ok())
            .ok_or(Error::Encryption)?;

        Ok(KeyParams {
            salt,
            passes,
            memory,
            wrap_nonce,
            wrapped_key,
        })
    }

    /// Unwraps the key with `password`. As slow as [`DataKey::create`].
    ///
    /// # Errors
    ///
    /// Fails with [`Error::WrongPassword`] when the password is wrong, and with
    /// [`Error::KeyDerivation`] when the saved limits are unusable.
    pub fn unlock(password: &str, params: &KeyParams) -> Result<Self> {
        let wrapping_key = stretch(password, &params.salt, params.passes, params.memory)?;
        let plain = cipher(&wrapping_key)
            .decrypt(
                &XNonce::from(params.wrap_nonce),
                params.wrapped_key.as_slice(),
            )
            .map(Zeroizing::new)
            .map_err(|_| Error::WrongPassword)?;

        let mut key = Self::empty();
        key.0.copy_from_slice(&plain);
        Ok(key)
    }

    /// Room for a key, which is written right where it stays.
    fn empty() -> Self {
        Self(Box::new(Zeroizing::new([0; KEY_SIZE])))
    }

    /// Encrypts `plain`. The result is another one every time, even for the same data.
    ///
    /// # Errors
    ///
    /// Fails when the system has no random numbers.
    pub fn seal(&self, plain: &[u8]) -> Result<Sealed> {
        let mut nonce = [0; NONCE_SIZE];
        getrandom::fill(&mut nonce).map_err(Error::Randomness)?;

        let mut ciphertext = cipher(&self.0)
            .encrypt(&XNonce::from(nonce), plain)
            .map_err(|_| Error::Encryption)?;

        let mut tag = [0; TAG_SIZE];
        tag.copy_from_slice(&ciphertext.split_off(ciphertext.len() - TAG_SIZE));

        Ok(Sealed {
            nonce,
            tag,
            ciphertext,
        })
    }

    /// Decrypts what [`DataKey::seal`] made. The result is wiped from memory when it is dropped.
    ///
    /// # Errors
    ///
    /// Fails with [`Error::Decryption`] when the data was changed or belongs to another key.
    pub fn open(&self, sealed: &Sealed) -> Result<Zeroizing<Vec<u8>>> {
        let mut whole = Vec::with_capacity(sealed.ciphertext.len() + TAG_SIZE);
        whole.extend_from_slice(&sealed.ciphertext);
        whole.extend_from_slice(&sealed.tag);

        cipher(&self.0)
            .decrypt(&XNonce::from(sealed.nonce), whole.as_slice())
            .map(Zeroizing::new)
            .map_err(|_| Error::Decryption)
    }

    /// A fingerprint of `plain` that only this key can make, for noticing unchanged data without
    /// keeping a copy of it.
    pub fn fingerprint(&self, plain: &[u8]) -> [u8; 32] {
        let mut hash =
            <Blake2bMac<U32> as blake2::digest::KeyInit>::new_from_slice(self.0.as_slice())
                .expect("BLAKE2b takes keys of up to 64 bytes");

        hash.update(plain);
        hash.finalize().into_bytes().into()
    }

    #[cfg(test)]
    fn bytes(&self) -> &[u8; KEY_SIZE] {
        &self.0
    }
}

fn cipher(key: &[u8; KEY_SIZE]) -> XChaCha20Poly1305 {
    XChaCha20Poly1305::new(key.into())
}

/// Turns a password into a key with Argon2id.
fn stretch(
    password: &str,
    salt: &[u8; SALT_SIZE],
    passes: u32,
    memory: u64,
) -> Result<Zeroizing<[u8; KEY_SIZE]>> {
    let memory_kib = (memory.min(MAX_MEMORY) / BYTES_PER_KIB) as u32;
    let params = Params::new(memory_kib, passes.min(MAX_PASSES), 1, Some(KEY_SIZE))
        .map_err(Error::KeyDerivation)?;

    let mut key = Zeroizing::new([0; KEY_SIZE]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), salt, key.as_mut())
        .map_err(Error::KeyDerivation)?;

    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &[u8] = b"hunter2 and a much longer secret";

    fn quick_key(password: &str) -> (DataKey, KeyParams) {
        DataKey::create_with(password, 1, 64 * BYTES_PER_KIB).expect("usable limits")
    }

    #[test]
    fn encrypted_data_decrypts_to_the_original() {
        let (key, _) = quick_key("pw");
        let sealed = key.seal(SECRET).expect("seal");
        assert_eq!(key.open(&sealed).expect("open").as_slice(), SECRET);
    }

    #[test]
    fn a_changed_ciphertext_tag_nonce_or_key_does_not_decrypt() {
        let (key, _) = quick_key("pw");
        let (other_key, _) = quick_key("pw");
        let sealed = key.seal(SECRET).expect("seal");

        let mut ciphertext = sealed.clone();
        ciphertext.ciphertext[3] ^= 1;
        let mut tag = sealed.clone();
        tag.tag[0] ^= 1;
        let mut nonce = sealed.clone();
        nonce.nonce[5] ^= 1;

        for changed in [ciphertext, tag, nonce] {
            assert!(matches!(key.open(&changed), Err(Error::Decryption)));
        }

        assert!(matches!(other_key.open(&sealed), Err(Error::Decryption)));
    }

    #[test]
    fn the_master_password_unlocks_the_vault_key_it_created() {
        let (created, params) = quick_key("correct horse battery staple");
        let unlocked = DataKey::unlock("correct horse battery staple", &params).expect("unlock");
        assert_eq!(created.bytes(), unlocked.bytes());
    }

    #[test]
    fn a_wrong_master_password_does_not_unlock_the_vault() {
        let (_, params) = quick_key("correct horse battery staple");
        let refused = DataKey::unlock("correct horse battery stapler", &params);
        assert!(matches!(refused, Err(Error::WrongPassword)));
    }

    #[test]
    fn a_new_password_opens_the_same_vault_and_the_old_one_no_longer_does() {
        let (key, _) = quick_key("old");
        let params = key.wrap("new", 1, 64 * BYTES_PER_KIB).expect("wrap");

        let unlocked = DataKey::unlock("new", &params).expect("unlock");
        assert_eq!(unlocked.bytes(), key.bytes());
        assert!(matches!(
            DataKey::unlock("old", &params),
            Err(Error::WrongPassword)
        ));
    }

    #[test]
    fn a_key_that_libsodium_wrapped_is_unwrapped_the_same_way() {
        const PASSWORD: &str = "correct horse battery staple";
        const WRAPPING_KEY: &str =
            "590d7ddd37a1ed86417a3614be47c9f782828a38902390018d39bb6556fee029";
        const DATA_KEY: &str = "c8c9cacbcccdcecfd0d1d2d3d4d5d6d7d8d9dadbdcdddedfe0e1e2e3e4e5e6e7";
        const SAVED: &str = r#"{
            "salt_hex": "000102030405060708090a0b0c0d0e0f",
            "ops_limit": 3,
            "mem_limit": 1048576,
            "wrap_nonce_hex": "6465666768696a6b6c6d6e6f707172737475767778797a7b",
            "wrapped_dek_hex": "6d17455069cc665f652ada322571c84a0da93304e9b730c8e41355c15358634b0116d198be7aa60cb393d7d2659ab1e2"
        }"#;

        let params: KeyParams = serde_json::from_str(SAVED).expect("readable");

        let wrapping_key =
            stretch(PASSWORD, &params.salt, params.passes, params.memory).expect("usable limits");

        assert_eq!(hex::encode(&*wrapping_key), WRAPPING_KEY);

        let key = DataKey::unlock(PASSWORD, &params).expect("unlock");
        assert_eq!(hex::encode(key.bytes()), DATA_KEY);
    }

    #[test]
    fn a_fingerprint_depends_on_the_key_and_the_data() {
        let (key, _) = quick_key("pw");
        let (other_key, _) = quick_key("pw");
        assert_eq!(key.fingerprint(SECRET), key.fingerprint(SECRET));
        assert_ne!(key.fingerprint(SECRET), key.fingerprint(b"something else"));
        assert_ne!(key.fingerprint(SECRET), other_key.fingerprint(SECRET));
    }
}
