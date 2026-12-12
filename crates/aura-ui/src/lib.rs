slint::include_modules!();

use aura_core::ThemeId;
use slint::{Color, Image, Rgba8Pixel, SharedPixelBuffer, SharedString};

/// Builds a Slint `Image` from a straight RGBA8 pixel buffer (used for GSMTC album artwork).
pub fn image_from_rgba(width: u32, height: u32, rgba: &[u8]) -> Option<Image> {
    if width == 0 || height == 0 || rgba.len() != (width * height * 4) as usize {
        return None;
    }
    let buf = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(rgba, width, height);
    Some(Image::from_rgba8(buf))
}

/// Applies all 18 semantic color tokens, glass opacity, and motion preferences to a Slint window.
pub fn apply_theme_to_window<W>(
    window: &W,
    theme: ThemeId,
    glass_opacity: f32,
    reduced_motion: bool,
) where
    W: slint::ComponentHandle,
    for<'a> AuraTheme<'a>: slint::Global<'a, W>,
{
    let p = theme.palette().with_glass_opacity(glass_opacity);
    let g = window.global::<AuraTheme>();
    g.set_background_primary(Color::from_argb_encoded(p.background_primary));
    g.set_background_secondary(Color::from_argb_encoded(p.background_secondary));
    g.set_background_tertiary(Color::from_argb_encoded(p.background_tertiary));
    g.set_surface_primary(Color::from_argb_encoded(p.surface_primary));
    g.set_surface_secondary(Color::from_argb_encoded(p.surface_secondary));
    g.set_surface_elevated(Color::from_argb_encoded(p.surface_elevated));
    g.set_surface_glass(Color::from_argb_encoded(p.surface_glass));
    g.set_text_primary(Color::from_argb_encoded(p.text_primary));
    g.set_text_secondary(Color::from_argb_encoded(p.text_secondary));
    g.set_text_tertiary(Color::from_argb_encoded(p.text_tertiary));
    g.set_border_subtle(Color::from_argb_encoded(p.border_subtle));
    g.set_border_default(Color::from_argb_encoded(p.border_default));
    g.set_accent_primary(Color::from_argb_encoded(p.accent_primary));
    g.set_accent_secondary(Color::from_argb_encoded(p.accent_secondary));
    g.set_accent_foreground(Color::from_argb_encoded(p.accent_foreground));
    g.set_status_success(Color::from_argb_encoded(p.status_success));
    g.set_status_warning(Color::from_argb_encoded(p.status_warning));
    g.set_status_error(Color::from_argb_encoded(p.status_error));
    g.set_status_info(Color::from_argb_encoded(p.status_info));
    g.set_is_light(p.is_light);
    g.set_theme_index(theme.as_index());
    g.set_theme_name(SharedString::from(theme.display_name()));
    g.set_reduced_motion(reduced_motion);
}


#[cfg(test)]
mod full_coverage_tests {
    use aura_core::ThemeId;
    use std::collections::HashSet;

    #[test]
    fn ut13_theme_palette_all_six_themes_have_distinct_names_and_valid_indices() {
        let names: HashSet<&str> = ThemeId::ALL.iter().map(|t| t.display_name()).collect();
        assert_eq!(names.len(), 6);
        for (i, t) in ThemeId::ALL.iter().enumerate() {
            assert_eq!(t.as_index(), i as i32);
        }
    }

    #[test]
    fn ut14_theme_next_cycles_cleanly_across_all_six_themes() {
        let mut cur = ThemeId::MidnightGlass;
        for _ in 0..ThemeId::ALL.len() {
            cur = cur.next();
        }
        assert_eq!(cur, ThemeId::MidnightGlass);
    }

    #[test]
    fn ut15_light_and_dark_themes_set_expected_is_light_flag() {
        assert!(ThemeId::ArcticFrost.palette().is_light);
        assert!(ThemeId::LightGlass.palette().is_light);
        assert!(!ThemeId::MidnightGlass.palette().is_light);
        assert!(!ThemeId::PureBlack.palette().is_light);
    }

    #[test]
    fn ut16_glass_opacity_preserves_rgb_channels_across_all_themes() {
        for theme in ThemeId::ALL {
            let base = theme.palette();
            let mod_p = base.with_glass_opacity(0.75);
            assert_eq!(base.surface_glass & 0x00FF_FFFF, mod_p.surface_glass & 0x00FF_FFFF);
        }
    }
}
