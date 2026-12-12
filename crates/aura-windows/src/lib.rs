pub mod dwm;
pub mod hotkeys;
pub mod ipc;
pub mod monitors;

pub use dwm::{
    BackdropKind, apply_overlay_styles, apply_window_chrome, is_fullscreen_app_active,
    set_rounded_hit_region, system_prefers_reduced_motion,
};
pub use hotkeys::{HotkeyBinding, HotkeyConflict, HotkeyManager, HotkeyModifiers, default_hotkeys};
pub use ipc::{IpcCommand, IpcResponse, IpcServer, send_ipc_command};
pub use monitors::{
    MonitorInfo, Rect, constrain_to_monitors, enumerate_monitors, monitor_for_cursor,
    primary_monitor, snap_position,
};


#[cfg(test)]
mod full_coverage_tests {
    use super::*;

    #[test]
    fn ut09_monitor_rect_clamps_degenerate_zero_or_negative_dimensions() {
        let r = Rect { left: 100, top: 50, right: 100, bottom: 10 };
        assert_eq!(r.width(), 1);
        assert_eq!(r.height(), 1);
    }

    #[test]
    fn ut10_dwm_null_hwnd_and_inverted_hit_region_are_safe_noops() {
        apply_overlay_styles(0);
        apply_window_chrome(0, true, true, BackdropKind::Mica);
        set_rounded_hit_region(0, 10, 10, 5, 5, 20);
    }

    #[test]
    fn ut11_hotkey_modifiers_encode_exact_win32_bitflags() {
        let mods = HotkeyModifiers { alt: true, ctrl: true, shift: true, win: false };
        assert_eq!(mods.to_win32_flags(), 0x4000 | 0x0001 | 0x0002 | 0x0004);
    }

    #[test]
    fn ut12_ipc_from_slice_rejects_unknown_fields_and_unknown_commands() {
        assert!(IpcCommand::from_ipc_slice(br#"{"cmd":"ping","extra":1}"#).is_err());
        assert!(IpcCommand::from_ipc_slice(br#"{"cmd":"unknown-op"}"#).is_err());
        assert_eq!(IpcCommand::from_ipc_slice(br#"{"cmd":"ping"}"#).unwrap(), IpcCommand::Ping);
    }
}
