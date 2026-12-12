use serde::{Deserialize, Serialize};

use crate::{EffectId, IslandNotification, IslandState, ModeId, SkinId, ThemeId, WeatherSnapshot};

/// Commands sent from UI, tray, or hotkeys into the application controller.
#[derive(Debug, Clone, PartialEq)]
pub enum AppCommand {
    ToggleIslandExpanded,
    SetIslandHover(bool),
    SetIslandVisible(bool),
    PushNotification(IslandNotification),
    DismissNotification,
    OpenSettings,
    CloseSettings,
    SelectTheme(ThemeId),
    SelectSkin(SkinId),
    SetMode(ModeId),
    SetGlassBlur(f32),
    SetAnimatedBorder(bool),
    SetGrainStrength(f32),
    SelectEffect(EffectId),
    SetEffectDensity(f32),
    SetEffectSpeed(f32),
    SetEffectOpacity(f32),
    SetLightningEnabled(bool),
    TogglePomodoro,
    SetFocusTask(String),
    SetWeatherEnabled(bool),
    SetWeatherLocation(String),
    RefreshWeather,
    SetWeather(WeatherSnapshot),
    MediaPlayPause,
    MediaNext,
    MediaPrevious,
    MediaSeek(f32),
    MediaSwitchSource,
    MediaToggleFavorite,
    SetSystemVolume(f32),
    SetSystemBrightness(f32),
    OpenWindowsUri(String),
    SystemPowerLock,
    SystemPowerSleep,
    SystemPowerRestart,
    SystemPowerShutdown,
    SetGlassOpacity(f32),
    SetReducedMotion(bool),
    CleanSystemTemp,
    ResetSettings,
    Quit,
}

/// Domain events broadcast when application state changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppEvent {
    IslandStateChanged { from: IslandState, to: IslandState },
    ThemeChanged { theme: ThemeId },
    SettingsSaved,
    AppShuttingDown,
}
