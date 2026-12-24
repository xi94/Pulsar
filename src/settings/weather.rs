//! The weather settings.

use pgui::choices;
use serde::{Deserialize, Serialize};

use super::Settings;

choices! {
    /// The weather in front of the background.
    pub(crate) enum Weather {
        #[default]
        Off = "off", "Off";
        Snow = "snow", "Snow";
        Rain = "rain", "Rain";
    }
}

/// The settings of one kind of weather.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct WeatherLook {
    /// The amount, within [`WEATHER_AMOUNT`](super::WEATHER_AMOUNT).
    pub(crate) amount: f32,

    /// The size, within [`WEATHER_SIZE`](super::WEATHER_SIZE).
    pub(crate) size: f32,

    /// The falling speed, within [`WEATHER_SPEED`](super::WEATHER_SPEED).
    pub(crate) speed: f32,

    /// The angle, within [`WEATHER_ANGLE`](super::WEATHER_ANGLE).
    pub(crate) angle: f32,

    /// The strength of the gusts, from 0 to 1.
    pub(crate) wind: f32,
}

impl WeatherLook {
    pub(crate) const SNOW: Self = Self::leaning(20.0);
    pub(crate) const RAIN: Self = Self::leaning(9.0);

    const fn leaning(angle: f32) -> Self {
        Self {
            amount: 1.0,
            size: 1.0,
            speed: 1.0,
            angle,
            wind: 0.5,
        }
    }
}

impl Default for WeatherLook {
    fn default() -> Self {
        Self::leaning(0.0)
    }
}

impl Settings {
    /// The settings of `weather`, unless the sky is clear.
    pub(crate) fn weather_look(&self, weather: Weather) -> Option<WeatherLook> {
        match weather {
            Weather::Off => None,
            Weather::Snow => Some(self.snow),
            Weather::Rain => Some(self.rain),
        }
    }

    pub(crate) fn weather_look_mut(&mut self, weather: Weather) -> Option<&mut WeatherLook> {
        match weather {
            Weather::Off => None,
            Weather::Snow => Some(&mut self.snow),
            Weather::Rain => Some(&mut self.rain),
        }
    }
}
