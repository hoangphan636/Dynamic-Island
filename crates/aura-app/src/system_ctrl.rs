//! Native Windows System Control (#71-#80): RAM, CPU, Battery, Brightness, Wi-Fi/BT settings, and safe Power actions.

use std::process::Command;
use std::time::Instant;

#[derive(Debug, Clone, Default)]
pub struct SystemTelemetry {
    pub ram_text: String,
    pub ram_pct: u32,
    pub battery_text: String,
    pub cpu_pct: u32,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct CpuTimes {
    idle: u64,
    kernel: u64,
    user: u64,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct NetCounters {
    rx_bytes: u64,
    tx_bytes: u64,
    at: Option<Instant>,
}

/// Formats a byte/sec rate into a compact human-readable speed (`Mbps` or `KB/s`).
pub fn format_net_speed(bytes_per_sec: f64) -> String {
    if !bytes_per_sec.is_finite() || bytes_per_sec <= 0.0 {
        return "0.0 KB/s".into();
    }
    let mbps = (bytes_per_sec * 8.0) / 1_000_000.0;
    if mbps >= 1.0 {
        format!("{mbps:.1} Mbps")
    } else {
        let kbps = bytes_per_sec / 1024.0;
        format!("{kbps:.1} KB/s")
    }
}

/// Queries live Windows network download/upload speeds via Win32 `GetIfTable` (<0.1 ms).
#[cfg(windows)]
pub fn query_network_speed(prev: &mut NetCounters) -> (String, String) {
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        GetIfTable, IF_OPER_STATUS_OPERATIONAL, MIB_IFROW, MIB_IFTABLE, MIB_IF_TYPE_LOOPBACK,
    };

    let mut size: u32 = 0;
    // SAFETY: Probing required buffer size with null pointer is documented Win32 usage.
    unsafe {
        GetIfTable(std::ptr::null_mut(), &mut size, 0);
    }
    if size == 0 || size > 4 * 1024 * 1024 {
        return ("0.0 KB/s".into(), "0.0 KB/s".into());
    }

    let mut buf = vec![0u8; size as usize];
    let table_ptr = buf.as_mut_ptr() as *mut MIB_IFTABLE;
    // SAFETY: `buf` is at least `size` bytes long for `GetIfTable`.
    let rc = unsafe { GetIfTable(table_ptr, &mut size, 0) };
    if rc != 0 {
        return ("0.0 KB/s".into(), "0.0 KB/s".into());
    }

    let (rx, tx) = unsafe {
        let count = (*table_ptr).dwNumEntries as usize;
        let max_rows = (buf.len().saturating_sub(std::mem::size_of::<u32>()))
            / std::mem::size_of::<MIB_IFROW>();
        let rows = std::slice::from_raw_parts((*table_ptr).table.as_ptr(), count.min(max_rows));
        let mut rx_sum = 0u64;
        let mut tx_sum = 0u64;
        for row in rows {
            if row.dwType != MIB_IF_TYPE_LOOPBACK
                && row.dwOperStatus == IF_OPER_STATUS_OPERATIONAL
            {
                rx_sum = rx_sum.saturating_add(u64::from(row.dwInOctets));
                tx_sum = tx_sum.saturating_add(u64::from(row.dwOutOctets));
            }
        }
        (rx_sum, tx_sum)
    };

    let now = Instant::now();
    let result = if let Some(prev_at) = prev.at {
        let dt = now.duration_since(prev_at).as_secs_f64();
        if dt >= 0.1 {
            let down_bps = rx.saturating_sub(prev.rx_bytes) as f64 / dt;
            let up_bps = tx.saturating_sub(prev.tx_bytes) as f64 / dt;
            (format_net_speed(down_bps), format_net_speed(up_bps))
        } else {
            ("0.0 KB/s".into(), "0.0 KB/s".into())
        }
    } else {
        ("0.0 KB/s".into(), "0.0 KB/s".into())
    };
    *prev = NetCounters {
        rx_bytes: rx,
        tx_bytes: tx,
        at: Some(now),
    };
    result
}

#[cfg(not(windows))]
pub fn query_network_speed(_prev: &mut NetCounters) -> (String, String) {
    ("0.0 KB/s".into(), "0.0 KB/s".into())
}

/// Captures real RAM, Battery, and CPU utilization via native Win32 APIs (<0.05 ms).
#[cfg(windows)]
pub fn query_system_telemetry(prev_cpu: &mut CpuTimes) -> SystemTelemetry {
    let (ram_text, ram_pct) = query_memory();
    let battery_text = query_battery();
    let cpu_pct = query_cpu_pct(prev_cpu);
    SystemTelemetry {
        ram_text,
        ram_pct,
        battery_text,
        cpu_pct,
    }
}

#[cfg(not(windows))]
pub fn query_system_telemetry(_prev_cpu: &mut CpuTimes) -> SystemTelemetry {
    SystemTelemetry {
        ram_text: "N/A".into(),
        ram_pct: 0,
        battery_text: "AC Power".into(),
        cpu_pct: 0,
    }
}

#[cfg(windows)]
fn query_memory() -> (String, u32) {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

    let mut st: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    st.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: `st.dwLength` is initialized to the exact struct size.
    if unsafe { GlobalMemoryStatusEx(&mut st) } != 0 && st.ullTotalPhys > 0 {
        let total_gb = st.ullTotalPhys as f64 / (1024.0 * 1024.0 * 1024.0);
        let used_gb =
            st.ullTotalPhys.saturating_sub(st.ullAvailPhys) as f64 / (1024.0 * 1024.0 * 1024.0);
        (
            format!("{used_gb:.1} / {total_gb:.0} GB"),
            st.dwMemoryLoad.min(100),
        )
    } else {
        ("N/A".into(), 0)
    }
}

#[cfg(windows)]
fn query_battery() -> String {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

    let mut st: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    // SAFETY: `st` is a valid stack-allocated SYSTEM_POWER_STATUS.
    if unsafe { GetSystemPowerStatus(&mut st) } == 0 {
        return "AC Power".into();
    }
    if (st.BatteryFlag & 128) != 0 || st.BatteryLifePercent == 255 {
        return "AC Power".into();
    }
    let charging = st.ACLineStatus == 1;
    if charging {
        format!("{}% · Plugged", st.BatteryLifePercent)
    } else {
        format!("{}% · Battery", st.BatteryLifePercent)
    }
}

#[cfg(windows)]
fn query_cpu_pct(prev: &mut CpuTimes) -> u32 {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::GetSystemTimes;

    let to_u64 = |ft: FILETIME| ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64);
    let mut idle = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let mut kernel = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let mut user = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    // SAFETY: All three FILETIME pointers are valid.
    if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } == 0 {
        return 0;
    }
    let cur = CpuTimes {
        idle: to_u64(idle),
        kernel: to_u64(kernel),
        user: to_u64(user),
    };
    let d_idle = cur.idle.saturating_sub(prev.idle);
    let d_total = cur.kernel.saturating_sub(prev.kernel) + cur.user.saturating_sub(prev.user);
    *prev = cur;
    if d_total == 0 {
        return 0;
    }
    (((d_total.saturating_sub(d_idle)) * 100) / d_total).min(100) as u32
}

/// Adjusts internal laptop display brightness (`0..=100`) via Windows WMI (safe no-op on desktops).
#[cfg(windows)]
pub fn set_display_brightness(pct: u32) {
    let clamped = pct.min(100);
    let script = format!(
        "(Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightnessMethods -ErrorAction SilentlyContinue) | Invoke-CimMethod -MethodName WmiSetBrightness -Arguments @{{Timeout=1;Brightness={clamped}}} | Out-Null"
    );
    let _ = Command::new("powershell.exe")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
        .spawn();
}

#[cfg(not(windows))]
pub fn set_display_brightness(_pct: u32) {}

/// Opens an allowlisted `ms-settings:` URI safely without shell injection (SEC-01).
pub fn open_windows_settings_uri(uri: &str) -> bool {
    let allowed = matches!(
        uri,
        "ms-settings:network-wifi"
            | "ms-settings:bluetooth"
            | "ms-settings:display"
            | "ms-screenclip:"
    );
    if !allowed {
        return false;
    }
    Command::new("explorer.exe").arg(uri).spawn().is_ok()
}

#[cfg(windows)]
pub fn lock_workstation() {
    use windows_sys::Win32::System::Shutdown::LockWorkStation;
    // SAFETY: Standard Win32 LockWorkStation call.
    unsafe {
        LockWorkStation();
    }
}

#[cfg(not(windows))]
pub fn lock_workstation() {}

pub fn sleep_system() {
    let _ = Command::new("rundll32.exe")
        .args(["powrprof.dll,SetSuspendState", "0,1,0"])
        .spawn();
}

pub fn restart_system() {
    let _ = Command::new("shutdown.exe").args(["/r", "/t", "0"]).spawn();
}

pub fn shutdown_system() {
    let _ = Command::new("shutdown.exe").args(["/s", "/t", "0"]).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_uri_rejects_unlisted_targets() {
        assert!(!open_windows_settings_uri("cmd.exe /c calc"));
        assert!(!open_windows_settings_uri("http://example.com"));
    }

    #[test]
    fn telemetry_query_returns_bounded_values() {
        let mut prev = CpuTimes::default();
        let snap = query_system_telemetry(&mut prev);
        assert!(snap.ram_pct <= 100);
        assert!(snap.cpu_pct <= 100);
        assert!(!snap.battery_text.is_empty());
    }

    #[test]
    fn net_speed_formatter_handles_kbps_mbps_and_invalid() {
        assert_eq!(format_net_speed(0.0), "0.0 KB/s");
        assert_eq!(format_net_speed(-5.0), "0.0 KB/s");
        assert_eq!(format_net_speed(f64::NAN), "0.0 KB/s");
        assert_eq!(format_net_speed(51_200.0), "50.0 KB/s");
        assert_eq!(format_net_speed(15_700_000.0), "125.6 Mbps");
    }
}
