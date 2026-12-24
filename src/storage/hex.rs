//! Fixed-size byte arrays as lower-case hex, for use with `#[serde(with = "hex")]`.

use serde::de::Error as _;
use serde::{Deserialize as _, Deserializer, Serializer};

pub(crate) fn encode(bytes: &[u8]) -> String {
    base16ct::lower::encode_string(bytes)
}

/// Reads exactly `N` bytes, or nothing if the text is anything else.
pub(crate) fn decode<const N: usize>(text: &str) -> Option<[u8; N]> {
    let mut bytes = [0; N];
    let length = base16ct::mixed::decode(text, &mut bytes).ok()?.len();

    (length == N).then_some(bytes)
}

pub(crate) fn serialize<S: Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&encode(bytes))
}

pub(crate) fn deserialize<'de, D: Deserializer<'de>, const N: usize>(
    deserializer: D,
) -> Result<[u8; N], D::Error> {
    let text = String::deserialize(deserializer)?;
    decode(&text).ok_or_else(|| D::Error::custom(format!("expected {N} bytes in hex")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_reads_back_and_anything_else_is_refused() {
        assert_eq!(encode(&[0x00, 0x1f, 0xff]), "001fff");
        assert_eq!(decode("001FFf"), Some([0x00, 0x1f, 0xff]));
        assert_eq!(decode::<3>("001f"), None);
        assert_eq!(decode::<1>("+f"), None);
        assert_eq!(decode::<1>("é"), None);
    }
}
