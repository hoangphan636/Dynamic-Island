/// Physical pixel rectangle matching Win32 `RECT`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn width(self) -> i32 {
        self.right.saturating_sub(self.left).max(1)
    }

    pub fn height(self) -> i32 {
        self.bottom.saturating_sub(self.top).max(1)
    }
}

/// Physical monitor descriptor returned by `EnumDisplayMonitors`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorInfo {
    pub index: usize,
    pub bounds: Rect,
    pub work_area: Rect,
    pub is_primary: bool,
}

#[cfg(windows)]
pub fn enumerate_monitors() -> Vec<MonitorInfo> {
    use windows_sys::Win32::Foundation::{LPARAM, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
    };
    use windows_sys::core::BOOL;

    const MONITORINFOF_PRIMARY: u32 = 1;

    unsafe extern "system" fn callback(
        hmon: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        // SAFETY: `data` points to a valid `Vec<MonitorInfo>` alive for the duration of `EnumDisplayMonitors`.
        let list = unsafe { &mut *(data as *mut Vec<MonitorInfo>) };
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            rcMonitor: RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            },
            rcWork: RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            },
            dwFlags: 0,
        };
        // SAFETY: `hmon` is valid from Win32 callback and `info.cbSize` is initialized.
        if unsafe { GetMonitorInfoW(hmon, &mut info) } != 0 {
            let idx = list.len();
            list.push(MonitorInfo {
                index: idx,
                bounds: Rect {
                    left: info.rcMonitor.left,
                    top: info.rcMonitor.top,
                    right: info.rcMonitor.right,
                    bottom: info.rcMonitor.bottom,
                },
                work_area: Rect {
                    left: info.rcWork.left,
                    top: info.rcWork.top,
                    right: info.rcWork.right,
                    bottom: info.rcWork.bottom,
                },
                is_primary: (info.dwFlags & MONITORINFOF_PRIMARY) != 0,
            });
        }
        1
    }

    let mut monitors: Vec<MonitorInfo> = Vec::new();
    // SAFETY: `callback` only pushes into `monitors` on the current thread before returning.
    unsafe {
        EnumDisplayMonitors(
            std::ptr::null_mut(),
            std::ptr::null(),
            Some(callback),
            (&mut monitors as *mut Vec<MonitorInfo>) as LPARAM,
        );
    }

    if monitors.is_empty() {
        monitors.push(fallback_monitor());
    }
    monitors
}

#[cfg(not(windows))]
pub fn enumerate_monitors() -> Vec<MonitorInfo> {
    vec![fallback_monitor()]
}

pub fn primary_monitor() -> MonitorInfo {
    let monitors = enumerate_monitors();
    monitors
        .iter()
        .find(|m| m.is_primary)
        .cloned()
        .unwrap_or_else(|| monitors.into_iter().next().unwrap_or_else(fallback_monitor))
}

pub fn snap_position(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    work_area: Rect,
    threshold: i32,
) -> (i32, i32) {
    (
        snap_axis(x, width, work_area.left, work_area.right, threshold),
        snap_axis(y, height, work_area.top, work_area.bottom, threshold),
    )
}

pub fn constrain_to_monitors(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    monitors: &[MonitorInfo],
) -> (i32, i32) {
    let center_x = i64::from(x) + i64::from(width.max(1)) / 2;
    let center_y = i64::from(y) + i64::from(height.max(1)) / 2;
    let monitor = monitors
        .iter()
        .find(|monitor| {
            center_x >= i64::from(monitor.bounds.left)
                && center_x < i64::from(monitor.bounds.right)
                && center_y >= i64::from(monitor.bounds.top)
                && center_y < i64::from(monitor.bounds.bottom)
        })
        .or_else(|| monitors.iter().find(|monitor| monitor.is_primary))
        .or_else(|| monitors.first());

    let Some(monitor) = monitor else {
        return (x, y);
    };
    let area = monitor.work_area;
    let max_x = area.right.saturating_sub(width.max(1)).max(area.left);
    let max_y = area.bottom.saturating_sub(height.max(1)).max(area.top);
    (x.clamp(area.left, max_x), y.clamp(area.top, max_y))
}

fn snap_axis(position: i32, extent: i32, start: i32, end: i32, threshold: i32) -> i32 {
    let far_edge = end.saturating_sub(extent.max(1)).max(start);
    if position.abs_diff(start) <= threshold.max(0) as u32 {
        start
    } else if position.abs_diff(far_edge) <= threshold.max(0) as u32 {
        far_edge
    } else {
        position
    }
}

#[cfg(windows)]
pub fn monitor_for_cursor() -> MonitorInfo {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;

    let mut pt = POINT { x: 0, y: 0 };
    // SAFETY: `pt` is a valid stack-allocated POINT.
    if unsafe { GetCursorPos(&mut pt) } != 0 {
        let monitors = enumerate_monitors();
        if let Some(found) = monitors.into_iter().find(|m| {
            pt.x >= m.bounds.left
                && pt.x < m.bounds.right
                && pt.y >= m.bounds.top
                && pt.y < m.bounds.bottom
        }) {
            return found;
        }
    }
    primary_monitor()
}

#[cfg(not(windows))]
pub fn monitor_for_cursor() -> MonitorInfo {
    primary_monitor()
}

fn fallback_monitor() -> MonitorInfo {
    MonitorInfo {
        index: 0,
        bounds: Rect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        },
        work_area: Rect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        },
        is_primary: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enumerates_at_least_one_valid_monitor() {
        let list = enumerate_monitors();
        assert!(!list.is_empty());
        let primary = primary_monitor();
        assert!(primary.work_area.width() > 0);
        assert!(primary.work_area.height() > 0);
    }

    #[test]
    fn snaps_nearby_edges_and_corners_but_keeps_free_positions() {
        let area = Rect {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1080,
        };
        assert_eq!(snap_position(-1900, 10, 460, 212, area, 24), (-1920, 0));
        assert_eq!(snap_position(-480, 860, 460, 212, area, 24), (-460, 868));
        assert_eq!(snap_position(-500, 300, 460, 212, area, 24), (-500, 300));
    }

    #[test]
    fn restores_saved_position_on_connected_secondary_monitor() {
        let primary = MonitorInfo {
            index: 0,
            bounds: Rect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
            work_area: Rect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1040,
            },
            is_primary: true,
        };
        let secondary = MonitorInfo {
            index: 1,
            bounds: Rect {
                left: -1920,
                top: 0,
                right: 0,
                bottom: 1080,
            },
            work_area: Rect {
                left: -1920,
                top: 0,
                right: 0,
                bottom: 1040,
            },
            is_primary: false,
        };
        assert_eq!(
            constrain_to_monitors(-1600, 200, 460, 212, &[primary.clone(), secondary.clone()]),
            (-1600, 200)
        );
        assert_eq!(
            constrain_to_monitors(4000, 4000, 460, 212, &[primary, secondary]),
            (1460, 828)
        );
    }
}
