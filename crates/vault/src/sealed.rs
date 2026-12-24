//! Encrypted data.

use serde::{Deserialize, Serialize};

use crate::{base64, hex};

pub(crate) const NONCE_SIZE: usize = 24;
pub(crate) const TAG_SIZE: usize = 16;

/// Encrypted bytes, with what it takes besides the key to decrypt them.
///
/// [`DataKey::seal`](crate::DataKey::seal) makes them and [`DataKey::open`](crate::DataKey::open)
/// decrypts them. They are saved as text, so they can stand among the fields of a file:
///
/// ```
/// use serde::{Deserialize, Serialize};
/// use vault::Sealed;
///
/// #[derive(Serialize, Deserialize)]
/// struct NotesFile {
///     version: u32,
///     #[serde(flatten)]
///     notes: Sealed,
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sealed {
    #[serde(rename = "nonce_hex", with = "hex")]
    pub(crate) nonce: [u8; NONCE_SIZE],
    #[serde(rename = "tag_hex", with = "hex")]
    pub(crate) tag: [u8; TAG_SIZE],
    #[serde(rename = "ciphertext_b64", with = "base64")]
    pub(crate) ciphertext: Vec<u8>,
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAVED: &str = r#"{"nonce_hex":"000102030405060708090a0b0c0d0e0f1011121314151617","tag_hex":"f0f1f2f3f4f5f6f7f8f9fafbfcfdfeff","ciphertext_b64":"aGVsbG8="}"#;

    #[test]
    fn sealed_data_keeps_its_place_in_older_files() {
        let sealed: Sealed = serde_json::from_str(SAVED).expect("readable");

        assert_eq!((sealed.nonce[23], sealed.tag[0]), (0x17, 0xf0));
        assert_eq!(sealed.ciphertext, b"hello");
        assert_eq!(serde_json::to_string(&sealed).expect("text"), SAVED);
    }

    #[test]
    fn sealed_data_that_is_cut_short_is_refused() {
        let short = SAVED.replace("f0f1", "");
        assert!(serde_json::from_str::<Sealed>(&short).is_err());
    }
}
