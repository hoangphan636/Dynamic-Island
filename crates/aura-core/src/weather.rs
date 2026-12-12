use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DailyForecast {
    pub day_label: String,
    pub weather_code: i32,
    pub temp_max_c: f32,
    pub temp_min_c: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeatherSnapshot {
    pub location_name: String,
    pub temperature_c: f32,
    #[serde(default)]
    pub apparent_temp_c: f32,
    #[serde(default)]
    pub humidity_pct: u8,
    #[serde(default)]
    pub precipitation_mm: f32,
    #[serde(default)]
    pub rain_probability_pct: u8,
    #[serde(default)]
    pub uv_index: f32,
    #[serde(default)]
    pub temp_max_c: f32,
    #[serde(default)]
    pub temp_min_c: f32,
    #[serde(default)]
    pub sunrise: String,
    #[serde(default)]
    pub sunset: String,
    #[serde(default)]
    pub daylight_duration: String,
    #[serde(default)]
    pub daily: Vec<DailyForecast>,
    pub wind_kmh: f32,
    pub weather_code: i32,
    pub is_approximate_location: bool,
}

impl WeatherSnapshot {
    pub fn condition_label(&self) -> &'static str {
        weather_condition(self.weather_code)
    }

    pub fn summary(&self) -> String {
        let condition = weather_condition(self.weather_code);
        format!(
            "{} · {}°C · {}",
            self.location_name,
            self.temperature_c.round() as i32,
            condition
        )
    }
}

/// Maps WMO weather code to a visual icon category:
/// 0=Sun/Clear, 1=PartlyCloudy, 2=Cloudy/Fog, 3=Rain/Drizzle, 4=Thunderstorm.
pub fn weather_icon_kind(code: i32) -> i32 {
    match code {
        0 => 0,
        1 | 2 => 1,
        3 | 45 | 48 => 2,
        51..=86 => 3,
        95..=99 => 4,
        _ => 1,
    }
}

pub fn weather_condition(code: i32) -> &'static str {
    match code {
        0 => "Clear",
        1..=3 => "Cloudy",
        45 | 48 => "Fog",
        51..=57 => "Drizzle",
        61..=67 => "Rain",
        71..=77 => "Snow",
        80..=82 => "Rain showers",
        85 | 86 => "Snow showers",
        95..=99 => "Thunderstorm",
        _ => "Unknown",
    }
}
