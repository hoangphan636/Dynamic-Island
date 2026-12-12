/// Requested Windows 11 DWM backdrop material.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackdropKind {
    None,
    Mica,
    Acrylic,
}

/// Applies Win32 popup + tool-window styles so overlay windows have zero non-client
/// titlebar chrome (fixes Win10 GDI caption flash), stay out of Alt+Tab/Taskbar, and
/// avoid stealing focus.
#[cfg(windows)]
pub fn apply_overlay_styles(hwnd: isize) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GWL_STYLE, GetWindowLongPtrW, HWND_TOPMOST, SWP_FRAMECHANGED,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowLongPtrW, SetWindowPos, SetWindowTextW,
        WS_BORDER, WS_CAPTION, WS_DLGFRAME, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_THICKFRAME,
    };

    let hwnd = hwnd as HWND;
    if hwnd.is_null() {
        return;
    }
    let empty_title: [u16; 1] = [0];
    // SAFETY: `hwnd` is a non-null native window handle owned by this process.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let strip_mask = (WS_CAPTION
            | WS_THICKFRAME
            | WS_MINIMIZEBOX
            | WS_MAXIMIZEBOX
            | WS_SYSMENU
            | WS_BORDER
            | WS_DLGFRAME) as isize;
        let new_style = (style & !strip_mask) | (WS_POPUP as isize);
        SetWindowLongPtrW(hwnd, GWL_STYLE, new_style);

        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let updated = (ex | (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) as isize)
            & !(WS_EX_APPWINDOW as isize);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, updated);

        SetWindowTextW(hwnd, empty_title.as_ptr());
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

#[cfg(not(windows))]
pub fn apply_overlay_styles(_hwnd: isize) {}

/// Applies Windows 11 DWM rounded corners, dark titlebar, and optional Mica/Acrylic backdrop.
/// Gracefully ignores unsupported attributes on older Windows builds.
#[cfg(windows)]
pub fn apply_window_chrome(hwnd: isize, dark_mode: bool, rounded: bool, backdrop: BackdropKind) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Graphics::Dwm::{
        DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
        DwmSetWindowAttribute,
    };

    let hwnd = hwnd as HWND;
    if hwnd.is_null() {
        return;
    }

    let dark_val: i32 = i32::from(dark_mode);
    let corner_val: i32 = if rounded { 2 } else { 1 }; // DWMWCP_ROUND = 2, DWMWCP_DONOTROUND = 1
    let backdrop_val: i32 = match backdrop {
        BackdropKind::None => 1,    // DWMSBT_NONE
        BackdropKind::Mica => 2,    // DWMSBT_MAINWINDOW
        BackdropKind::Acrylic => 3, // DWMSBT_TRANSIENTWINDOW
    };

    // SAFETY: Stack-allocated i32 values match the exact size expected by DwmSetWindowAttribute.
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&dark_val as *const i32).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&corner_val as *const i32).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        if backdrop != BackdropKind::None {
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE as u32,
                (&backdrop_val as *const i32).cast(),
                std::mem::size_of::<i32>() as u32,
            );
        }
    }
}

#[cfg(not(windows))]
pub fn apply_window_chrome(_hwnd: isize, _dark_mode: bool, _rounded: bool, _backdrop: BackdropKind) {}

/// No-op on Windows: calling `SetWindowRgn` disables DWM composition on Windows 10 and
/// triggers the legacy Windows Classic titlebar (`[_] [□]`) frame painter.
/// Slint's transparent layered window handles anti-aliased rounded corners natively on GPU.
pub fn set_rounded_hit_region(
    _hwnd: isize,
    _left: i32,
    _top: i32,
    _right: i32,
    _bottom: i32,
    _radius_px: i32,
) {
}

/// Returns true only when an exclusive D3D fullscreen game is active (`QUNS_RUNNING_D3D_FULL_SCREEN`).
/// Intentionally ignores `QUNS_BUSY` so normal desktop/browser windows never hide Dynamic Island.
#[cfg(windows)]
pub fn is_fullscreen_app_active() -> bool {
    use windows_sys::Win32::UI::Shell::{
        QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
    };

    let mut state = 0i32;
    // SAFETY: `state` is a valid out-pointer for QUERY_USER_NOTIFICATION_STATE.
    let hr = unsafe { SHQueryUserNotificationState(&mut state) };
    hr == 0 && state == QUNS_RUNNING_D3D_FULL_SCREEN
}

#[cfg(not(windows))]
pub fn is_fullscreen_app_active() -> bool {
    false
}

/// Checks Windows accessibility setting `SPI_GETCLIENTAREAANIMATION` to honor Reduced Motion.
#[cfg(windows)]
pub fn system_prefers_reduced_motion() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };

    let mut animations_enabled: i32 = 1;
    // SAFETY: `animations_enabled` is a valid BOOL out-pointer.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut animations_enabled as *mut i32).cast(),
            0,
        )
    };
    ok != 0 && animations_enabled == 0
}

#[cfg(not(windows))]
pub fn system_prefers_reduced_motion() -> bool {
    false
}
