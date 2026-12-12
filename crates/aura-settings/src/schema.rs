use aura_core::{AuraError, EffectId, ModeId, Result, SkinId, ThemeId};
use serde::{Deserialize, Serialize};

pub const SETTINGS_SCHEMA_VERSION: u32 = 3;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub schema_version: u32,
    pub general: GeneralSettings,
    pub island: IslandSettings,
    pub appearance: AppearanceSettings,
    pub weather: WeatherSettings,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            schema_version: SETTINGS_SCHEMA_VERSION,
            general: GeneralSettings::default(),
            island: IslandSettings::default(),
            appearance: AppearanceSettings::default(),
            weather: WeatherSettings::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherSettings {
    pub enabled: bool,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub location_name: String,
    pub unit_celsius: bool,
}

impl Default for WeatherSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            latitude: None,
            longitude: None,
            location_name: "Auto-detecting...".into(),
            unit_celsius: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralSettings {
    pub start_with_windows: bool,
    pub minimize_to_tray: bool,
    pub telemetry_enabled: bool,
    pub active_mode: ModeId,
    pub pomodoro_minutes: u32,
    pub focus_task: String,
}

impl Default for GeneralSettings {
    fn default() -> Self {
        Self {
            start_with_windows: false,
            minimize_to_tray: true,
            telemetry_enabled: false,
            active_mode: ModeId::Focus,
            pomodoro_minutes: 25,
            focus_task: "Today's main task".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IslandSettings {
    pub enabled: bool,
    pub always_on_top: bool,
    pub top_margin_px: i32,
    pub position: Option<IslandPosition>,
    pub compact_width_px: u32,
    pub compact_height_px: u32,
    pub expanded_width_px: u32,
    pub expanded_height_px: u32,
}

impl Default for IslandSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            always_on_top: true,
            top_margin_px: 10,
            position: None,
            compact_width_px: 204,
            compact_height_px: 36,
            expanded_width_px: 412,
            expanded_height_px: 192,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct IslandPosition {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearanceSettings {
    pub theme: ThemeId,
    pub skin: SkinId,
    pub reduced_motion: bool,
    pub glass_opacity: f32,
    pub glass_blur_px: f32,
    pub animated_border: bool,
    pub grain_strength: f32,
    pub effect: EffectId,
    pub effect_density: f32,
    pub effect_speed: f32,
    pub effect_opacity: f32,
    pub lightning_enabled: bool,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            theme: ThemeId::MidnightGlass,
            skin: SkinId::LiquidGlass,
            reduced_motion: false,
            glass_opacity: 0.90,
            glass_blur_px: 16.0,
            animated_border: true,
            grain_strength: 0.08,
            effect: EffectId::Off,
            effect_density: 0.55,
            effect_speed: 0.55,
            effect_opacity: 0.65,
            lightning_enabled: false,
        }
    }
}

impl AppSettings {
    /// Validates all numeric bounds and domain invariants before persisting or applying.
    pub fn validate(&self) -> Result<()> {
        if self.schema_version == 0 || self.schema_version > SETTINGS_SCHEMA_VERSION {
            return Err(AuraError::Config(format!(
                "unsupported schema_version: {}",
                self.schema_version
            )));
        }
        if !(1..=180).contains(&self.general.pomodoro_minutes) {
            return Err(AuraError::Config(
                "general.pomodoro_minutes out of range 1..=180".into(),
            ));
        }
        if self.general.focus_task.chars().count() > 160 {
            return Err(AuraError::Config(
                "general.focus_task exceeds 160 characters".into(),
            ));
        }
        if !(120..=640).contains(&self.island.compact_width_px) {
            return Err(AuraError::Config(
                "island.compact_width_px out of range 120..=640".into(),
            ));
        }
        if !(28..=80).contains(&self.island.compact_height_px) {
            return Err(AuraError::Config(
                "island.compact_height_px out of range 28..=80".into(),
            ));
        }
        if !(260..=900).contains(&self.island.expanded_width_px) {
            return Err(AuraError::Config(
                "island.expanded_width_px out of range 260..=900".into(),
            ));
        }
        if !(0..=200).contains(&self.island.top_margin_px) {
            return Err(AuraError::Config(
                "island.top_margin_px out of range 0..=200".into(),
            ));
        }
        if !(100..=520).contains(&self.island.expanded_height_px) {
            return Err(AuraError::Config(
                "island.expanded_height_px out of range 100..=520".into(),
            ));
        }
        if self.island.compact_width_px > self.island.expanded_width_px
            || self.island.compact_height_px > self.island.expanded_height_px
        {
            return Err(AuraError::Config(
                "compact island dimensions cannot exceed expanded dimensions".into(),
            ));
        }
        if self.island.position.is_some_and(|position| {
            !(-100_000..=100_000).contains(&position.x)
                || !(-100_000..=100_000).contains(&position.y)
        }) {
            return Err(AuraError::Config(
                "island.position out of range -100000..=100000".into(),
            ));
        }
        if !self.appearance.glass_opacity.is_finite()
            || !(0.2..=1.0).contains(&self.appearance.glass_opacity)
        {
            return Err(AuraError::Config(
                "appearance.glass_opacity out of range 0.2..=1.0".into(),
            ));
        }
        if !self.appearance.glass_blur_px.is_finite()
            || !(0.0..=32.0).contains(&self.appearance.glass_blur_px)
        {
            return Err(AuraError::Config(
                "appearance.glass_blur_px out of range 0.0..=32.0".into(),
            ));
        }
        if !self.appearance.grain_strength.is_finite()
            || !(0.0..=0.25).contains(&self.appearance.grain_strength)
        {
            return Err(AuraError::Config(
                "appearance.grain_strength out of range 0.0..=0.25".into(),
            ));
        }
        if !self.appearance.effect_density.is_finite()
            || !(0.0..=1.0).contains(&self.appearance.effect_density)
        {
            return Err(AuraError::Config(
                "appearance.effect_density out of range 0.0..=1.0".into(),
            ));
        }
        if !self.appearance.effect_speed.is_finite()
            || !(0.0..=1.0).contains(&self.appearance.effect_speed)
        {
            return Err(AuraError::Config(
                "appearance.effect_speed out of range 0.0..=1.0".into(),
            ));
        }
        if !self.appearance.effect_opacity.is_finite()
            || !(0.0..=1.0).contains(&self.appearance.effect_opacity)
        {
            return Err(AuraError::Config(
                "appearance.effect_opacity out of range 0.0..=1.0".into(),
            ));
        }
        if let (Some(lat), Some(lon)) = (self.weather.latitude, self.weather.longitude) {
            if !lat.is_finite()
                || !lon.is_finite()
                || !(-90.0..=90.0).contains(&lat)
                || !(-180.0..=180.0).contains(&lon)
            {
                return Err(AuraError::Config("weather coordinates out of range".into()));
            }
        } else if self.weather.latitude.is_some() ^ self.weather.longitude.is_some() {
            return Err(AuraError::Config(
                "weather latitude and longitude must be set together".into(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_positions_outside_supported_virtual_desktop_bounds() {
        let mut settings = AppSettings::default();
        settings.island.position = Some(IslandPosition { x: i32::MIN, y: 0 });
        assert!(settings.validate().is_err());
    }

    #[test]
    fn rejects_invalid_material_settings() {
        let mut settings = AppSettings::default();
        settings.appearance.glass_blur_px = 33.0;
        assert!(settings.validate().is_err());

        settings = AppSettings::default();
        settings.appearance.grain_strength = f32::NAN;
        assert!(settings.validate().is_err());
    }

    #[test]
    fn rejects_invalid_background_effect_settings() {
        let mut settings = AppSettings::default();
        settings.appearance.effect_density = 1.5;
        assert!(settings.validate().is_err());

        settings = AppSettings::default();
        settings.appearance.effect_speed = f32::NEG_INFINITY;
        assert!(settings.validate().is_err());
    }

    #[test]
    fn rejects_invalid_top_margin_and_inverted_island_dimensions() {
        let mut settings = AppSettings::default();
        settings.island.top_margin_px = -10;
        assert!(settings.validate().is_err());

        settings = AppSettings::default();
        settings.island.compact_width_px = 500;
        settings.island.expanded_width_px = 300;
        assert!(settings.validate().is_err());
    }

    #[test]
    fn default_background_effect_is_off() {
        assert_eq!(
            AppSettings::default().appearance.effect,
            aura_core::EffectId::Off
        );
    }

    #[test]
    fn ut05_settings_rejects_partial_or_out_of_range_weather_coords() {
        let mut s = AppSettings::default();
        s.weather.latitude = Some(10.0);
        s.weather.longitude = None;
        assert!(s.validate().is_err());

        s.weather.latitude = Some(95.0);
        s.weather.longitude = Some(106.0);
        assert!(s.validate().is_err());
    }

    #[test]
    fn ut06_settings_rejects_invalid_pomodoro_and_long_focus_task() {
        let mut s = AppSettings::default();
        s.general.pomodoro_minutes = 0;
        assert!(s.validate().is_err());

        s = AppSettings::default();
        s.general.focus_task = "x".repeat(161);
        assert!(s.validate().is_err());
    }
}
