use std::ptr;

use aura_core::WeatherSnapshot;

#[cfg(windows)]
fn http_get_https(host: &str, path: &str) -> Result<Vec<u8>, String> {
    use windows_sys::Win32::Networking::WinHttp::{
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WinHttpCloseHandle,
        WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpReadData, WinHttpReceiveResponse,
        WinHttpSendRequest, WinHttpSetTimeouts,
    };

    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }

    let agent = wide("AURA-Desktop/1.0");
    let host_w = wide(host);
    let path_w = wide(path);
    let verb = wide("GET");

    // SAFETY: All strings are NUL-terminated for the duration of the WinHTTP calls.
    unsafe {
        let session = WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            ptr::null_mut(),
            ptr::null_mut(),
            0,
        );
        if session.is_null() {
            return Err("WinHTTP: failed to open session".into());
        }

        if WinHttpSetTimeouts(session, 4000, 4000, 4000, 4000) == 0 {
            WinHttpCloseHandle(session);
            return Err("WinHTTP: failed to set timeouts".into());
        }

        let connection = WinHttpConnect(session, host_w.as_ptr(), 443, 0);
        if connection.is_null() {
            WinHttpCloseHandle(session);
            return Err("WinHTTP: failed to connect".into());
        }

        let request = WinHttpOpenRequest(
            connection,
            verb.as_ptr(),
            path_w.as_ptr(),
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            WINHTTP_FLAG_SECURE,
        );
        if request.is_null() {
            WinHttpCloseHandle(connection);
            WinHttpCloseHandle(session);
            return Err("WinHTTP: failed to open request".into());
        }

        let sent = WinHttpSendRequest(request, ptr::null_mut(), 0, ptr::null_mut(), 0, 0, 0);
        if sent == 0 || WinHttpReceiveResponse(request, ptr::null_mut()) == 0 {
            WinHttpCloseHandle(request);
            WinHttpCloseHandle(connection);
            WinHttpCloseHandle(session);
            return Err("WinHTTP: network request failed".into());
        }

        let mut output = Vec::new();
        let mut buffer = [0u8; 4096];
        loop {
            let mut read = 0u32;
            let ok = WinHttpReadData(
                request,
                buffer.as_mut_ptr().cast(),
                buffer.len() as u32,
                &mut read,
            );
            if ok == 0 {
                WinHttpCloseHandle(request);
                WinHttpCloseHandle(connection);
                WinHttpCloseHandle(session);
                return Err("WinHTTP: response read failed".into());
            }
            if read == 0 {
                break;
            }
            if output.len().saturating_add(read as usize) > 256 * 1024 {
                WinHttpCloseHandle(request);
                WinHttpCloseHandle(connection);
                WinHttpCloseHandle(session);
                return Err("WinHTTP: response exceeds 256 KiB".into());
            }
            output.extend_from_slice(&buffer[..read as usize]);
        }

        WinHttpCloseHandle(request);
        WinHttpCloseHandle(connection);
        WinHttpCloseHandle(session);
        Ok(output)
    }
}

#[cfg(not(windows))]
fn http_get_https(_host: &str, _path: &str) -> Result<Vec<u8>, String> {
    Err("Weather HTTP is Windows-only".into())
}

fn resolve_approximate_location() -> Result<(f64, f64, String), String> {
    for (host, path, country_key) in [
        ("ipwho.is", "/", "country"),
        ("ipapi.co", "/json/", "country_name"),
    ] {
        let Ok(ip_json) = http_get_https(host, path) else {
            continue;
        };
        let Ok(ip) = serde_json::from_slice::<serde_json::Value>(&ip_json) else {
            continue;
        };
        let Some(lat) = ip.get("latitude").and_then(|v| v.as_f64()) else {
            continue;
        };
        let Some(lon) = ip.get("longitude").and_then(|v| v.as_f64()) else {
            continue;
        };
        let city = ip.get("city").and_then(|v| v.as_str());
        let country = ip.get(country_key).and_then(|v| v.as_str());
        let name = match (city, country) {
            (Some(c), Some(co)) if !c.is_empty() && !co.is_empty() => format!("{c}, {co}"),
            (Some(c), _) if !c.is_empty() => c.to_string(),
            _ => "Approximate location".to_string(),
        };
        return Ok((lat, lon, name));
    }
    Err("unable to determine approximate location".into())
}

fn url_encode_query(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.trim().as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char);
            }
            b' ' => out.push_str("%20"),
            other => {
                out.push('%');
                out.push_str(&format!("{other:02X}"));
            }
        }
    }
    out
}

/// Resolves a user-entered city or locality name via Open-Meteo Geocoding API.
pub fn geocode_location(query: &str) -> Result<(f64, f64, String), String> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return resolve_approximate_location();
    }
    let encoded = url_encode_query(trimmed);
    let path = format!("/v1/search?name={encoded}&count=1&format=json");
    let body = http_get_https("geocoding-api.open-meteo.com", &path)?;
    let parsed: serde_json::Value = serde_json::from_slice(&body)
        .map_err(|e| format!("geocoding response invalid: {e}"))?;
    let first = parsed
        .get("results")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .ok_or_else(|| format!("location '{trimmed}' not found"))?;

    let lat = first
        .get("latitude")
        .and_then(|v| v.as_f64())
        .ok_or_else(|| "geocoding missing latitude".to_string())?;
    let lon = first
        .get("longitude")
        .and_then(|v| v.as_f64())
        .ok_or_else(|| "geocoding missing longitude".to_string())?;
    let name = first.get("name").and_then(|v| v.as_str()).unwrap_or(trimmed);
    let country = first.get("country").and_then(|v| v.as_str());
    let label = match country {
        Some(c) if !c.is_empty() => format!("{name}, {c}"),
        _ => name.to_string(),
    };
    Ok((lat, lon, label))
}

pub fn fetch_current_location_weather(
    saved_lat: Option<f64>,
    saved_lon: Option<f64>,
    saved_name: Option<&str>,
) -> Result<(f64, f64, WeatherSnapshot), String> {
    let (lat, lon, location_name) = match (saved_lat, saved_lon) {
        (Some(lat), Some(lon)) => {
            let label = saved_name
                .map(str::trim)
                .filter(|s| !s.is_empty() && *s != "Location not enabled" && *s != "Auto-detecting...")
                .unwrap_or("Saved location")
                .to_string();
            (lat, lon, label)
        }
        _ => resolve_approximate_location()?,
    };

    let path = format!(
        "/v1/forecast?latitude={lat}&longitude={lon}&current=temperature_2m,relative_humidity_2m,apparent_temperature,precipitation,weather_code,wind_speed_10m&daily=weather_code,temperature_2m_max,temperature_2m_min,uv_index_max,sunrise,sunset,precipitation_probability_max&forecast_days=7&timezone=auto"
    );
    let forecast_json = http_get_https("api.open-meteo.com", &path)?;
    let forecast: serde_json::Value = serde_json::from_slice(&forecast_json)
        .map_err(|error| format!("weather response invalid: {error}"))?;
    let current = forecast
        .get("current")
        .ok_or_else(|| "weather missing current data".to_string())?;
    let temperature_c = current
        .get("temperature_2m")
        .and_then(|value| value.as_f64())
        .ok_or_else(|| "weather missing temperature".to_string())? as f32;
    let apparent_temp_c = current
        .get("apparent_temperature")
        .and_then(|value| value.as_f64())
        .unwrap_or(f64::from(temperature_c)) as f32;
    let humidity_pct = current
        .get("relative_humidity_2m")
        .and_then(|value| value.as_u64())
        .unwrap_or(0)
        .min(100) as u8;
    let precipitation_mm = current
        .get("precipitation")
        .and_then(|value| value.as_f64())
        .unwrap_or(0.0) as f32;
    let weather_code = current
        .get("weather_code")
        .and_then(|value| value.as_i64())
        .ok_or_else(|| "weather missing code".to_string())? as i32;
    let wind_kmh = current
        .get("wind_speed_10m")
        .and_then(|value| value.as_f64())
        .unwrap_or(0.0) as f32;

    let daily = forecast.get("daily");
    let arr_f32 = |key: &str, idx: usize, fallback: f32| -> f32 {
        daily
            .and_then(|d| d.get(key))
            .and_then(|v| v.as_array())
            .and_then(|a| a.get(idx))
            .and_then(|v| v.as_f64())
            .map(|v| v as f32)
            .unwrap_or(fallback)
    };
    let arr_i32 = |key: &str, idx: usize, fallback: i32| -> i32 {
        daily
            .and_then(|d| d.get(key))
            .and_then(|v| v.as_array())
            .and_then(|a| a.get(idx))
            .and_then(|v| v.as_i64())
            .map(|v| v as i32)
            .unwrap_or(fallback)
    };
    let arr_str = |key: &str, idx: usize| -> Option<String> {
        daily
            .and_then(|d| d.get(key))
            .and_then(|v| v.as_array())
            .and_then(|a| a.get(idx))
            .and_then(|v| v.as_str())
            .map(ToString::to_string)
    };

    let temp_max_c = arr_f32("temperature_2m_max", 0, temperature_c);
    let temp_min_c = arr_f32("temperature_2m_min", 0, temperature_c);
    let uv_index = arr_f32("uv_index_max", 0, 0.0);
    let rain_probability_pct = arr_i32("precipitation_probability_max", 0, 0).clamp(0, 100) as u8;

    let sunrise_raw = arr_str("sunrise", 0).unwrap_or_default();
    let sunset_raw = arr_str("sunset", 0).unwrap_or_default();
    let (sunrise, sunset, daylight_duration) = format_sun_times(&sunrise_raw, &sunset_raw);

    let mut daily_days = Vec::with_capacity(7);
    for idx in 0..7 {
        let Some(date_str) = arr_str("time", idx) else {
            break;
        };
        let label = if idx == 0 {
            "Today".to_string()
        } else {
            weekday_short_from_iso(&date_str)
        };
        daily_days.push(aura_core::DailyForecast {
            day_label: label,
            weather_code: arr_i32("weather_code", idx, weather_code),
            temp_max_c: arr_f32("temperature_2m_max", idx, temperature_c),
            temp_min_c: arr_f32("temperature_2m_min", idx, temperature_c),
        });
    }

    Ok((
        lat,
        lon,
        WeatherSnapshot {
            location_name,
            temperature_c,
            apparent_temp_c,
            humidity_pct,
            precipitation_mm,
            rain_probability_pct,
            uv_index,
            temp_max_c,
            temp_min_c,
            sunrise,
            sunset,
            daylight_duration,
            daily: daily_days,
            wind_kmh,
            weather_code,
            is_approximate_location: saved_lat.is_none() || saved_lon.is_none(),
        },
    ))
}

fn parse_hhmm(iso: &str) -> Option<(u32, u32)> {
    let time_part = iso.split('T').nth(1)?;
    let mut parts = time_part.split(':');
    let h: u32 = parts.next()?.parse().ok()?;
    let m: u32 = parts.next()?.parse().ok()?;
    Some((h, m))
}

fn format_12h(h: u32, m: u32) -> String {
    let suffix = if h >= 12 { "pm" } else { "am" };
    let h12 = match h % 12 {
        0 => 12,
        other => other,
    };
    format!("{h12}:{m:02} {suffix}")
}

fn format_sun_times(sunrise_iso: &str, sunset_iso: &str) -> (String, String, String) {
    match (parse_hhmm(sunrise_iso), parse_hhmm(sunset_iso)) {
        (Some((rh, rm)), Some((sh, sm))) => {
            let total_mins = (sh * 60 + sm).saturating_sub(rh * 60 + rm);
            (
                format_12h(rh, rm),
                format_12h(sh, sm),
                format!("{} h {} m", total_mins / 60, total_mins % 60),
            )
        }
        _ => ("--:--".into(), "--:--".into(), "-- h -- m".into()),
    }
}

/// Sakamoto's algorithm for ISO `YYYY-MM-DD` -> `"Mon"`, `"Tue"`, etc. (zero extra deps).
fn weekday_short_from_iso(iso: &str) -> String {
    const NAMES: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let mut parts = iso.split('-');
    let (Some(y), Some(m), Some(d)) = (
        parts.next().and_then(|s| s.parse::<i32>().ok()),
        parts.next().and_then(|s| s.parse::<i32>().ok()),
        parts.next().and_then(|s| s.parse::<i32>().ok()),
    ) else {
        return iso.chars().take(3).collect();
    };
    if !(1..=12).contains(&m) {
        return iso.chars().take(3).collect();
    }
    let y = if m < 3 { y - 1 } else { y };
    let dow = (y + y / 4 - y / 100 + y / 400 + T[(m - 1) as usize] + d).rem_euclid(7) as usize;
    NAMES[dow].to_string()
}
