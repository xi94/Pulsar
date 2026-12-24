//! How single values are written to the settings file and read from it.

use serde::{Deserialize, Deserializer};
use serde_json::Value;

use super::{Rgba, Settings};
use crate::storage::crypto::KeyParams;

/// Saves a choice under its id. One that this version does not know reads as the default.
pub(super) mod choice {
    use pgui::Choice;
    use serde::{Deserialize, Deserializer, Serializer};

    #[allow(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde decides how this is called"
    )]
    pub(in crate::settings) fn serialize<T: Choice, S: Serializer>(
        choice: &T,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(choice.id())
    }

    pub(in crate::settings) fn deserialize<'de, T: Choice + Default, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<T, D::Error> {
        let id = String::deserialize(deserializer)?;
        Ok(T::from_id(&id).unwrap_or_default())
    }
}

/// Reads the accent, or gives the usual one when the value is not a colour.
pub(super) fn accent<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Rgba, D::Error> {
    let color = optional_color(deserializer)?;
    Ok(color.unwrap_or_else(|| Settings::default().accent))
}

/// Reads a colour, or gives none when the value is not one.
pub(super) fn optional_color<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Rgba>, D::Error> {
    let value = Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).ok())
}

/// The key parameters behind the `enabled` switch that Pulsar's settings have always had.
pub(super) mod master_password {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use super::{KeyParams, Value};

    #[derive(Serialize)]
    struct Block<'a> {
        enabled: bool,
        #[serde(flatten)]
        key: Option<&'a KeyParams>,
    }

    #[allow(clippy::ref_option, reason = "serde decides how this is called")]
    pub(in crate::settings) fn serialize<S: Serializer>(
        key: &Option<KeyParams>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        Block {
            enabled: key.is_some(),
            key: key.as_ref(),
        }
        .serialize(serializer)
    }

    pub(in crate::settings) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<KeyParams>, D::Error> {
        let block = Value::deserialize(deserializer)?;
        if block.get("enabled") != Some(&Value::Bool(true)) {
            return Ok(None);
        }

        KeyParams::deserialize(block)
            .map(Some)
            .map_err(serde::de::Error::custom)
    }
}
