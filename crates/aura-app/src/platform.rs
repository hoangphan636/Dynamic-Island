use aura_core::{AuraError, Result};
use aura_settings::{IslandPosition, IslandSettings};
use aura_ui::DynamicIslandWindow;
use aura_windows::{
    constrain_to_monitors, enumerate_monitors, monitor_for_cursor, primary_monitor, snap_position,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use slint::{ComponentHandle, PhysicalPosition, SharedString};
use std::cell::RefCell;
use std::rc::Rc;
use tracing::warn;

pub const ISLAND_CANVAS_W: f32 = 828.0;

pub fn safe_scale(raw: f32) -> f32 {
    if raw.is_finite() {
        raw.clamp(1.0, 4.0)
    } else {
        1.0
    }
}

pub fn position_island(window: &DynamicIslandWindow, settings: &IslandSettings) {
    let scale = safe_scale(window.window().scale_factor());
    let width = (ISLAND_CANVAS_W * scale) as i32;
    let height = (340.0 * scale) as i32;
    let (x, y) = if let Some(position) = settings.position {
        constrain_to_monitors(position.x, position.y, width, height, &enumerate_monitors())
    } else {
        let area = primary_monitor().work_area;
        (
            area.left + (area.width() - width) / 2,
            area.top + settings.top_margin_px.clamp(0, 64),
        )
    };
    window.window().set_position(PhysicalPosition::new(x, y));
}

pub fn refresh_clock(window: &DynamicIslandWindow) {
    let (short, long) = local_date_labels();
    window.set_clock_text(SharedString::from(local_time_hhmm()));
    window.set_date_short(SharedString::from(short));
    window.set_date_long(SharedString::from(long));

    let (vn_t, vn_d, sg_t, sg_d) = dual_world_clocks();
    window.set_vn_time(SharedString::from(vn_t));
    window.set_vn_date(SharedString::from(vn_d));
    window.set_sg_time(SharedString::from(sg_t));
    window.set_sg_date(SharedString::from(sg_d));
}

/// Computes live Vietnam (ICT, UTC+7) and Singapore (SGT, UTC+8) clocks from Win32 UTC time.
#[cfg(windows)]
pub fn dual_world_clocks() -> (String, String, String, String) {
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    use windows_sys::Win32::System::SystemInformation::GetSystemTime;

    const EN_DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const EN_MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];

    let mut utc = SYSTEMTIME {
        wYear: 2026,
        wMonth: 1,
        wDayOfWeek: 0,
        wDay: 1,
        wHour: 0,
        wMinute: 0,
        wSecond: 0,
        wMilliseconds: 0,
    };
    // SAFETY: `utc` is a valid stack-allocated SYSTEMTIME.
    unsafe { GetSystemTime(&mut utc) };

    let (vh, vm, vdow, vd, vmon, _vy) = shift_utc_to_offset(
        utc.wYear,
        utc.wMonth,
        utc.wDay,
        utc.wDayOfWeek,
        utc.wHour,
        utc.wMinute,
        7,
    );
    let (sh, sm, sdow, sd, smon, _sy) = shift_utc_to_offset(
        utc.wYear,
        utc.wMonth,
        utc.wDay,
        utc.wDayOfWeek,
        utc.wHour,
        utc.wMinute,
        8,
    );
    let vmon_idx = (vmon.saturating_sub(1) as usize).min(11);
    let smon_idx = (smon.saturating_sub(1) as usize).min(11);

    (
        format!("{vh:02}:{vm:02}"),
        format!("{}, {:02} {}", EN_DAYS[vdow % 7], vd, EN_MONTHS[vmon_idx]),
        format!("{sh:02}:{sm:02}"),
        format!("{}, {:02} {}", EN_DAYS[sdow % 7], sd, EN_MONTHS[smon_idx]),
    )
}

/// Shifts a UTC date/time forward by `offset_h` hours with exact month, leap-year, and year rollover.
pub(crate) fn shift_utc_to_offset(
    year: u16,
    month: u16,
    day: u16,
    dow: u16,
    hour: u16,
    minute: u16,
    offset_h: u16,
) -> (u16, u16, usize, u16, u16, u16) {
    let total_h = hour.saturating_add(offset_h);
    let carry = total_h / 24;
    let h = total_h % 24;
    let next_dow = ((dow.saturating_add(carry)) % 7) as usize;

    let mut y = year;
    let mut m = month.clamp(1, 12);
    let mut d = day.saturating_add(carry);
    let days_in_month = |yr: u16, mo: u16| -> u16 {
        match mo {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 => {
                if (yr % 4 == 0 && yr % 100 != 0) || (yr % 400 == 0) {
                    29
                } else {
                    28
                }
            }
            _ => 31,
        }
    };
    while d > days_in_month(y, m) {
        d -= days_in_month(y, m);
        m += 1;
        if m > 12 {
            m = 1;
            y = y.saturating_add(1);
        }
    }
    (h, minute.min(59), next_dow, d, m, y)
}

#[cfg(not(windows))]
pub fn dual_world_clocks() -> (String, String, String, String) {
    (
        "14:47".into(),
        "Thứ Bảy, 12/12/2026".into(),
        "15:47".into(),
        "Sat, 12 Dec 2026".into(),
    )
}

pub fn hwnd_from_window(window: &slint::Window) -> Option<isize> {
    let win_handle = window.window_handle();
    let handle = win_handle.window_handle().ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(win32) => Some(win32.hwnd.get()),
        _ => None,
    }
}

#[cfg(windows)]
pub fn cursor_position() -> Option<(i32, i32)> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;

    let mut point = POINT { x: 0, y: 0 };
    // SAFETY: `point` is a valid, writable POINT.
    (unsafe { GetCursorPos(&mut point) } != 0).then_some((point.x, point.y))
}

#[cfg(not(windows))]
pub fn cursor_position() -> Option<(i32, i32)> {
    None
}

#[cfg(windows)]
pub fn window_position(hwnd: isize) -> Option<(i32, i32, i32, i32)> {
    use windows_sys::Win32::Foundation::{HWND, RECT};
    use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect;

    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: `rect` is writable and `hwnd` is obtained from the owned Slint window.
    (unsafe { GetWindowRect(hwnd as HWND, &mut rect) } != 0).then_some((
        rect.left,
        rect.top,
        rect.right,
        rect.bottom,
    ))
}

#[cfg(not(windows))]
pub fn window_position(_hwnd: isize) -> Option<(i32, i32, i32, i32)> {
    None
}

#[cfg(windows)]
pub fn set_window_position(hwnd: isize, x: i32, y: i32) -> bool {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SWP_NOACTIVATE, SWP_NOCOPYBITS, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos,
    };

    // SAFETY: `hwnd` is obtained from the owned Slint window; SWP_NOCOPYBITS prevents
    // Windows from blitting stale transparent framebuffer pixels while dragging.
    unsafe {
        SetWindowPos(
            hwnd as HWND,
            std::ptr::null_mut(),
            x,
            y,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOCOPYBITS | SWP_NOSIZE | SWP_NOZORDER,
        ) != 0
    }
}

#[cfg(not(windows))]
pub fn set_window_position(_hwnd: isize, _x: i32, _y: i32) -> bool {
    false
}

#[derive(Default)]
struct IslandDrag {
    pointer_offset: Option<(i32, i32)>,
    last_pos: Option<(i32, i32)>,
}

impl IslandDrag {
    fn start(&mut self, window: &slint::Window) {
        let Some(hwnd) = hwnd_from_window(window) else {
            warn!("failed to access Dynamic Island window for dragging");
            return;
        };
        let Some((cursor_x, cursor_y)) = cursor_position() else {
            return;
        };
        let Some((left, top, _, _)) = window_position(hwnd) else {
            warn!("failed to read Dynamic Island window position");
            return;
        };
        self.pointer_offset = Some((cursor_x - left, cursor_y - top));
        self.last_pos = Some((left, top));
    }

    fn update(&mut self, window: &slint::Window) {
        let (Some((offset_x, offset_y)), Some(hwnd), Some((cursor_x, cursor_y))) = (
            self.pointer_offset,
            hwnd_from_window(window),
            cursor_position(),
        ) else {
            return;
        };
        let next = (cursor_x - offset_x, cursor_y - offset_y);
        if self.last_pos == Some(next) {
            return;
        }
        if set_window_position(hwnd, next.0, next.1) {
            self.last_pos = Some(next);
        } else {
            warn!("failed to move Dynamic Island window");
        }
    }

    fn finish(&mut self, window: &slint::Window) -> Option<IslandPosition> {
        self.update(window);
        self.pointer_offset = None;
        self.last_pos = None;
        let Some(hwnd) = hwnd_from_window(window) else {
            warn!("failed to access Dynamic Island window after dragging");
            return None;
        };
        let Some((left, top, right, bottom)) = window_position(hwnd) else {
            warn!("failed to read Dynamic Island window after dragging");
            return None;
        };
        let monitor = monitor_for_cursor();
        let (x, y) = snap_position(left, top, right - left, bottom - top, monitor.work_area, 24);
        if !set_window_position(hwnd, x, y) {
            warn!("failed to snap Dynamic Island window");
            return None;
        }
        Some(IslandPosition { x, y })
    }
}

pub fn wire_island_drag<F>(window: &DynamicIslandWindow, on_finish: F)
where
    F: Fn(IslandPosition) + 'static,
{
    let drag = Rc::new(RefCell::new(IslandDrag::default()));
    let weak_window = window.as_weak();
    let drag_state = Rc::clone(&drag);
    window.on_drag_started(move || {
        if let Some(window) = weak_window.upgrade() {
            drag_state.borrow_mut().start(window.window());
        }
    });

    let weak_window = window.as_weak();
    let drag_state = Rc::clone(&drag);
    window.on_drag_moved(move || {
        if let Some(window) = weak_window.upgrade()
            && let Ok(mut state) = drag_state.try_borrow_mut()
        {
            state.update(window.window());
        }
    });

    let weak_window = window.as_weak();
    window.on_drag_ended(move || {
        if let Some(window) = weak_window.upgrade()
            && let Some(position) = drag.borrow_mut().finish(window.window())
        {
            on_finish(position);
        }
    });
}

/// Formats the current local time as `HH:MM` using the native Win32 clock (zero extra crate deps).
#[cfg(windows)]
pub fn local_time_hhmm() -> String {
    let st = win32_local_time();
    format!("{:02}:{:02}", st.wHour, st.wMinute)
}

#[cfg(not(windows))]
pub fn local_time_hhmm() -> String {
    "00:00".to_string()
}

/// Returns `(short_date, long_date)`, e.g. `("Fri · Dec 11", "Friday, December 11")`.
#[cfg(windows)]
pub fn local_date_labels() -> (String, String) {
    const DAYS_SHORT: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const DAYS_LONG: [&str; 7] = [
        "Sunday",
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
    ];
    const MONTHS_SHORT: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    const MONTHS_LONG: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];

    let st = win32_local_time();
    let dow = (st.wDayOfWeek as usize).min(6);
    let mon = (st.wMonth.saturating_sub(1) as usize).min(11);
    let day = st.wDay;

    (
        format!("{} · {} {}", DAYS_SHORT[dow], MONTHS_SHORT[mon], day),
        format!("{}, {} {}", DAYS_LONG[dow], MONTHS_LONG[mon], day),
    )
}

#[cfg(not(windows))]
pub fn local_date_labels() -> (String, String) {
    ("Mon · Jan 1".into(), "Monday, January 1".into())
}

#[cfg(windows)]
fn win32_local_time() -> windows_sys::Win32::Foundation::SYSTEMTIME {
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;

    let mut st = SYSTEMTIME {
        wYear: 0,
        wMonth: 1,
        wDayOfWeek: 0,
        wDay: 1,
        wHour: 0,
        wMinute: 0,
        wSecond: 0,
        wMilliseconds: 0,
    };
    // SAFETY: `st` is a valid, initialized SYSTEMTIME pointer.
    unsafe { GetLocalTime(&mut st) };
    st
}

/// Process-wide single-instance guard backed by a Win32 named mutex.
pub struct SingleInstanceGuard {
    #[cfg(windows)]
    handle: windows_sys::Win32::Foundation::HANDLE,
}

impl SingleInstanceGuard {
    #[cfg(windows)]
    pub fn acquire() -> Result<Option<Self>> {
        use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError};
        use windows_sys::Win32::System::Threading::CreateMutexW;

        let name: Vec<u16> = "Local\\AuraDesktop_SingleInstance_v1\0"
            .encode_utf16()
            .collect();
        // SAFETY: `name` is NUL-terminated UTF-16; return handle is checked for null.
        let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        if handle.is_null() {
            return Err(AuraError::Platform(
                "failed to create single-instance mutex".into(),
            ));
        }
        // SAFETY: `GetLastError` reads thread-local Win32 error immediately after `CreateMutexW`.
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            // SAFETY: `handle` is valid and non-null.
            unsafe { CloseHandle(handle) };
            return Ok(None);
        }
        Ok(Some(Self { handle }))
    }

    #[cfg(not(windows))]
    pub fn acquire() -> Result<Option<Self>> {
        Ok(Some(Self {}))
    }
}

#[cfg(windows)]
impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        use windows_sys::Win32::Foundation::CloseHandle;
        if !self.handle.is_null() {
            // SAFETY: `self.handle` was created by `CreateMutexW` and is owned exclusively by `self`.
            unsafe { CloseHandle(self.handle) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_time_and_date_formats_are_valid() {
        let t = local_time_hhmm();
        assert_eq!(t.len(), 5);
        assert_eq!(&t[2..3], ":");

        let (short, long) = local_date_labels();
        assert!(short.contains('·'));
        assert!(long.contains(','));
    }
}


#[cfg(test)]
mod full_coverage_tests {
    use super::*;

    #[test]
    fn ut19_safe_scale_clamps_nan_inf_and_extreme_dpi_values() {
        assert_eq!(safe_scale(f32::NAN), 1.0);
        assert_eq!(safe_scale(f32::INFINITY), 1.0);
        assert_eq!(safe_scale(0.25), 1.0);
        assert_eq!(safe_scale(8.0), 4.0);
        assert_eq!(safe_scale(1.5), 1.5);
    }

    #[test]
    fn utc_offset_rolls_over_month_leap_year_and_new_year_correctly() {
        // Dec 31 2026 18:30 UTC +7h -> Jan 01 2027 01:30
        assert_eq!(shift_utc_to_offset(2026, 12, 31, 4, 18, 30, 7), (1, 30, 5, 1, 1, 2027));
        // Feb 28 2026 (non-leap) 20:00 UTC +7h -> Mar 01 2026 03:00
        assert_eq!(shift_utc_to_offset(2026, 2, 28, 6, 20, 0, 7), (3, 0, 0, 1, 3, 2026));
        // Feb 28 2028 (leap) 20:00 UTC +7h -> Feb 29 2028 03:00
        assert_eq!(shift_utc_to_offset(2028, 2, 28, 1, 20, 0, 7), (3, 0, 2, 29, 2, 2028));
    }
}
