use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SkinId {
    #[default]
    LiquidGlass,
    FrostedGlass,
    Neumorphic,
    BrushedMetal,
    Minimal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum EffectId {
    #[default]
    Off,
    Bubbles,
    Storm,
    AutumnLeaves,
}

impl EffectId {
    pub const ALL: [EffectId; 4] = [
        EffectId::Off,
        EffectId::Bubbles,
        EffectId::Storm,
        EffectId::AutumnLeaves,
    ];

    pub fn as_index(self) -> i32 {
        match self {
            EffectId::Off => 0,
            EffectId::Bubbles => 1,
            EffectId::Storm => 2,
            EffectId::AutumnLeaves => 3,
        }
    }

    pub fn from_index(index: i32) -> Self {
        match index {
            1 => EffectId::Bubbles,
            2 => EffectId::Storm,
            3 => EffectId::AutumnLeaves,
            _ => EffectId::Off,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            EffectId::Off => "Off",
            EffectId::Bubbles => "Bubbles",
            EffectId::Storm => "Thunderstorm",
            EffectId::AutumnLeaves => "Autumn Leaves",
        }
    }
}

impl SkinId {
    pub const ALL: [SkinId; 5] = [
        SkinId::LiquidGlass,
        SkinId::FrostedGlass,
        SkinId::Neumorphic,
        SkinId::BrushedMetal,
        SkinId::Minimal,
    ];

    pub fn as_index(self) -> i32 {
        match self {
            SkinId::LiquidGlass => 0,
            SkinId::FrostedGlass => 1,
            SkinId::Neumorphic => 2,
            SkinId::BrushedMetal => 3,
            SkinId::Minimal => 4,
        }
    }
    pub fn from_index(index: i32) -> Self {
        match index {
            1 => SkinId::FrostedGlass,
            2 => SkinId::Neumorphic,
            3 => SkinId::BrushedMetal,
            4 => SkinId::Minimal,
            _ => SkinId::LiquidGlass,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            SkinId::LiquidGlass => "Liquid Glass",
            SkinId::FrostedGlass => "Frosted Glass",
            SkinId::Neumorphic => "Neumorphic",
            SkinId::BrushedMetal => "Brushed Metal",
            SkinId::Minimal => "Minimal",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ModeId {
    #[default]
    Focus,
    Meeting,
    Gaming,
    Presentation,
    Sleep,
    Study,
    Coding,
    Creative,
    Reading,
    Commute,
    Cooking,
    Workout,
    Party,
    Zen,
    Streaming,
    NightOwl,
    BatterySaver,
    Privacy,
    Kid,
    Guest,
    Rain,
    DeepWork,
    Review,
    Planning,
    Weekend,
    Travel,
    Recovery,
    Admin,
    Brainstorm,
    ModeBuilder,
}

impl ModeId {
    pub const QUICK_MODES: [ModeId; 4] =
        [ModeId::Focus, ModeId::Meeting, ModeId::Coding, ModeId::Zen];

    pub fn quick_index(self) -> i32 {
        match self {
            ModeId::Focus => 0,
            ModeId::Meeting => 1,
            ModeId::Coding => 2,
            ModeId::Zen => 3,
            _ => -1,
        }
    }

    pub fn as_index(self) -> i32 {
        match self {
            ModeId::Focus => 0,
            ModeId::Meeting => 1,
            ModeId::Gaming => 2,
            ModeId::Presentation => 3,
            ModeId::Sleep => 4,
            ModeId::Study => 5,
            ModeId::Coding => 6,
            ModeId::Creative => 7,
            ModeId::Reading => 8,
            ModeId::Commute => 9,
            ModeId::Cooking => 10,
            ModeId::Workout => 11,
            ModeId::Party => 12,
            ModeId::Zen => 13,
            ModeId::Streaming => 14,
            ModeId::NightOwl => 15,
            ModeId::BatterySaver => 16,
            ModeId::Privacy => 17,
            ModeId::Kid => 18,
            ModeId::Guest => 19,
            ModeId::Rain => 20,
            ModeId::DeepWork => 21,
            ModeId::Review => 22,
            ModeId::Planning => 23,
            ModeId::Weekend => 24,
            ModeId::Travel => 25,
            ModeId::Recovery => 26,
            ModeId::Admin => 27,
            ModeId::Brainstorm => 28,
            ModeId::ModeBuilder => 29,
        }
    }

    pub fn from_index(index: i32) -> Self {
        match index {
            0 => ModeId::Focus,
            1 => ModeId::Meeting,
            2 => ModeId::Coding,
            3 => ModeId::Zen,
            _ => ModeId::Focus,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            ModeId::Focus => "Focus",
            ModeId::Meeting => "Meeting",
            ModeId::Gaming => "Gaming",
            ModeId::Presentation => "Presentation",
            ModeId::Sleep => "Sleep",
            ModeId::Study => "Study",
            ModeId::Coding => "Coding",
            ModeId::Creative => "Creative",
            ModeId::Reading => "Reading",
            ModeId::Commute => "Commute",
            ModeId::Cooking => "Cooking",
            ModeId::Workout => "Workout",
            ModeId::Party => "Party",
            ModeId::Zen => "Zen",
            ModeId::Streaming => "Streaming",
            ModeId::NightOwl => "Night Owl",
            ModeId::BatterySaver => "Battery Saver",
            ModeId::Privacy => "Privacy",
            ModeId::Kid => "Kid",
            ModeId::Guest => "Guest",
            ModeId::Rain => "Rain",
            ModeId::DeepWork => "Deep Work",
            ModeId::Review => "Review",
            ModeId::Planning => "Planning",
            ModeId::Weekend => "Weekend",
            ModeId::Travel => "Travel",
            ModeId::Recovery => "Recovery",
            ModeId::Admin => "Admin",
            ModeId::Brainstorm => "Brainstorm",
            ModeId::ModeBuilder => "Mode Builder",
        }
    }
}

/// Complete set of 6 built-in visual themes for AURA Desktop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemeId {
    #[default]
    MidnightGlass,
    ArcticFrost,
    Aurora,
    #[serde(alias = "MinimalBlack")]
    PureBlack,
    LightGlass,
    Custom,
}

impl ThemeId {
    pub const ALL: [ThemeId; 6] = [
        ThemeId::MidnightGlass,
        ThemeId::ArcticFrost,
        ThemeId::Aurora,
        ThemeId::PureBlack,
        ThemeId::LightGlass,
        ThemeId::Custom,
    ];

    pub fn as_index(self) -> i32 {
        match self {
            ThemeId::MidnightGlass => 0,
            ThemeId::ArcticFrost => 1,
            ThemeId::Aurora => 2,
            ThemeId::PureBlack => 3,
            ThemeId::LightGlass => 4,
            ThemeId::Custom => 5,
        }
    }

    pub fn from_index(index: i32) -> Self {
        match index {
            1 => ThemeId::ArcticFrost,
            2 => ThemeId::Aurora,
            3 => ThemeId::PureBlack,
            4 => ThemeId::LightGlass,
            5 => ThemeId::Custom,
            _ => ThemeId::MidnightGlass,
        }
    }

    pub fn next(self) -> Self {
        Self::from_index((self.as_index() + 1) % (Self::ALL.len() as i32))
    }

    pub fn display_name(self) -> &'static str {
        match self {
            ThemeId::MidnightGlass => "Midnight Glass",
            ThemeId::ArcticFrost => "Arctic Frost",
            ThemeId::Aurora => "Aurora",
            ThemeId::PureBlack => "Pure Black",
            ThemeId::LightGlass => "Light Glass",
            ThemeId::Custom => "Custom Theme",
        }
    }
}

/// Complete semantic ARGB (`0xAARRGGBB`) token palette for a theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemePalette {
    pub background_primary: u32,
    pub background_secondary: u32,
    pub background_tertiary: u32,
    pub surface_primary: u32,
    pub surface_secondary: u32,
    pub surface_elevated: u32,
    pub surface_glass: u32,
    pub text_primary: u32,
    pub text_secondary: u32,
    pub text_tertiary: u32,
    pub border_subtle: u32,
    pub border_default: u32,
    pub accent_primary: u32,
    pub accent_secondary: u32,
    pub accent_foreground: u32,
    pub status_success: u32,
    pub status_warning: u32,
    pub status_error: u32,
    pub status_info: u32,
    pub is_light: bool,
}

impl ThemePalette {
    /// Applies user-configured glass opacity (`0.2..=1.0`) to `surface_glass`.
    /// Ignores NaN/Inf inputs safely (EC-62).
    pub fn with_glass_opacity(mut self, opacity: f32) -> Self {
        if !opacity.is_finite() {
            return self;
        }
        let clamped = opacity.clamp(0.2, 1.0);
        let alpha = ((clamped * 255.0).round() as u32) << 24;
        self.surface_glass = (self.surface_glass & 0x00FF_FFFF) | alpha;
        self
    }
}

impl ThemeId {
    pub fn palette(self) -> ThemePalette {
        match self {
            ThemeId::MidnightGlass => ThemePalette {
                background_primary: 0xFF0E_1015,
                background_secondary: 0xFF14_1720,
                background_tertiary: 0xFF1B_1F2B,
                surface_primary: 0xFF17_1A23,
                surface_secondary: 0xFF1F_2330,
                surface_elevated: 0xFA22_2736,
                surface_glass: 0xEB08_0A10,
                text_primary: 0xFFF5_F7FA,
                text_secondary: 0xFF9C_A3B4,
                text_tertiary: 0xFF6B_7385,
                border_subtle: 0x16FF_FFFF,
                border_default: 0x28FF_FFFF,
                accent_primary: 0xFF3B_82F6,
                accent_secondary: 0xFF60_A5FA,
                accent_foreground: 0xFFFF_FFFF,
                status_success: 0xFF22_C55E,
                status_warning: 0xFFF5_9E0B,
                status_error: 0xFFEF_4444,
                status_info: 0xFF38_BDF8,
                is_light: false,
            },
            ThemeId::ArcticFrost => ThemePalette {
                background_primary: 0xFFF1_F5F9,
                background_secondary: 0xFFE8_EEF5,
                background_tertiary: 0xFFDE_E6F0,
                surface_primary: 0xFFFF_FFFF,
                surface_secondary: 0xFFF8_FAFC,
                surface_elevated: 0xFFFF_FFFF,
                surface_glass: 0xEBF4_F7FB,
                text_primary: 0xFF0F_172A,
                text_secondary: 0xFF47_5569,
                text_tertiary: 0xFF64_748B,
                border_subtle: 0x140F_172A,
                border_default: 0x240F_172A,
                accent_primary: 0xFF02_84C7,
                accent_secondary: 0xFF0E_A5E9,
                accent_foreground: 0xFFFF_FFFF,
                status_success: 0xFF16_A34A,
                status_warning: 0xFFD9_7706,
                status_error: 0xFFDC_2626,
                status_info: 0xFF02_84C7,
                is_light: true,
            },
            ThemeId::Aurora => ThemePalette {
                background_primary: 0xFF09_121E,
                background_secondary: 0xFF0E_1A2B,
                background_tertiary: 0xFF15_243A,
                surface_primary: 0xFF11_1E30,
                surface_secondary: 0xFF17_2840,
                surface_elevated: 0xFA1A_2D47,
                surface_glass: 0xEB08_121F,
                text_primary: 0xFFF0_FDFA,
                text_secondary: 0xFF94_B8B8,
                text_tertiary: 0xFF64_888E,
                border_subtle: 0x1A2D_D4BF,
                border_default: 0x332D_D4BF,
                accent_primary: 0xFF14_B8A6,
                accent_secondary: 0xFF38_BDF8,
                accent_foreground: 0xFF04_2F2E,
                status_success: 0xFF10_B981,
                status_warning: 0xFFF5_9E0B,
                status_error: 0xFFF4_3F5E,
                status_info: 0xFF38_BDF8,
                is_light: false,
            },
            ThemeId::PureBlack => ThemePalette {
                background_primary: 0xFF00_0000,
                background_secondary: 0xFF0A_0A0B,
                background_tertiary: 0xFF14_1416,
                surface_primary: 0xFF0D_0D0F,
                surface_secondary: 0xFF16_1618,
                surface_elevated: 0xFA1A_1A1D,
                surface_glass: 0xF700_0000,
                text_primary: 0xFFFA_FAFA,
                text_secondary: 0xFFA1_A1AA,
                text_tertiary: 0xFF71_717A,
                border_subtle: 0x18FF_FFFF,
                border_default: 0x2CFF_FFFF,
                accent_primary: 0xFFF4_F4F5,
                accent_secondary: 0xFFD4_D4D8,
                accent_foreground: 0xFF09_090B,
                status_success: 0xFF22_C55E,
                status_warning: 0xFFEAB3_08,
                status_error: 0xFFEF_4444,
                status_info: 0xFF60_A5FA,
                is_light: false,
            },
            ThemeId::LightGlass => ThemePalette {
                background_primary: 0xFFF7_F7F9,
                background_secondary: 0xFFEF_EFF4,
                background_tertiary: 0xFFE5_E5EC,
                surface_primary: 0xFFFF_FFFF,
                surface_secondary: 0xFFF4_F4F8,
                surface_elevated: 0xFFFF_FFFF,
                surface_glass: 0xE6FA_FAFC,
                text_primary: 0xFF18_181B,
                text_secondary: 0xFF52_525B,
                text_tertiary: 0xFF71_717A,
                border_subtle: 0x1218_181B,
                border_default: 0x2218_181B,
                accent_primary: 0xFF4F_46E5,
                accent_secondary: 0xFF63_66F1,
                accent_foreground: 0xFFFF_FFFF,
                status_success: 0xFF16_A34A,
                status_warning: 0xFFD9_7706,
                status_error: 0xFFDC_2626,
                status_info: 0xFF25_63EB,
                is_light: true,
            },
            ThemeId::Custom => ThemePalette {
                background_primary: 0xFF11_0E1B,
                background_secondary: 0xFF18_1326,
                background_tertiary: 0xFF21_1B34,
                surface_primary: 0xFF1A_1529,
                surface_secondary: 0xFF23_1D38,
                surface_elevated: 0xFA28_2140,
                surface_glass: 0xEB0E_0B18,
                text_primary: 0xFFFA_F5FF,
                text_secondary: 0xFFB8_AED2,
                text_tertiary: 0xFF7E_749C,
                border_subtle: 0x1AA7_8BFA,
                border_default: 0x33A7_8BFA,
                accent_primary: 0xFFA7_8BFA,
                accent_secondary: 0xFFC4_B5FD,
                accent_foreground: 0xFF17_0F2E,
                status_success: 0xFF34_D399,
                status_warning: 0xFFFBBF_24,
                status_error: 0xFFFB_7185,
                status_info: 0xFF81_8CF8,
                is_light: false,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_six_themes_roundtrip_index_and_legacy_alias() {
        for (idx, theme) in ThemeId::ALL.iter().copied().enumerate() {
            assert_eq!(theme.as_index(), idx as i32);
            assert_eq!(ThemeId::from_index(idx as i32), theme);
        }
        let legacy: ThemeId = serde_json::from_str("\"MinimalBlack\"").unwrap();
        assert_eq!(legacy, ThemeId::PureBlack);
    }

    #[test]
    fn glass_opacity_modulates_alpha_channel_only() {
        let p = ThemeId::MidnightGlass.palette().with_glass_opacity(0.5);
        assert_eq!(p.surface_glass & 0x00FF_FFFF, 0x0008_0A10);
        assert_eq!(p.surface_glass >> 24, 128);
    }

    #[test]
    fn skin_indices_roundtrip() {
        for skin in SkinId::ALL {
            assert_eq!(SkinId::from_index(skin.as_index()), skin);
        }
    }

    #[test]
    fn quick_modes_roundtrip_to_panel_positions() {
        for (index, mode) in ModeId::QUICK_MODES.iter().enumerate() {
            assert_eq!(mode.quick_index(), index as i32);
            assert_eq!(ModeId::from_index(index as i32), *mode);
        }
    }

    #[test]
    fn background_effect_indices_roundtrip() {
        for effect in EffectId::ALL {
            assert_eq!(EffectId::from_index(effect.as_index()), effect);
        }
    }
}
