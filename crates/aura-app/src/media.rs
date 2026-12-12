//! Native Windows GSMTC Media Center + CoreAudio Volume + Local LRC Lyrics loader.

use std::path::PathBuf;

use aura_core::{LrcLyrics, MediaSnapshot, friendly_source_name};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MediaAction {
    PlayPause,
    Next,
    Previous,
    SeekRatio(f32),
}

#[derive(Debug, Clone, Default)]
pub struct DecodedArtwork {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone, Default)]
pub struct MediaPollResult {
    pub snapshot: MediaSnapshot,
    pub artwork: Option<DecodedArtwork>,
    pub volume: Option<f32>,
}

/// Queries the active (or selected) Windows GSMTC session, timeline, thumbnail, and system volume.
#[cfg(windows)]
pub fn query_active_media(selected_index: usize, fetch_artwork: bool) -> MediaPollResult {
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus,
    };

    let volume = get_system_volume();

    let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() else {
        return MediaPollResult { volume, ..Default::default() };
    };
    let Ok(manager) = op.join() else {
        return MediaPollResult { volume, ..Default::default() };
    };

    let sessions = manager.GetSessions().ok();
    let session_count = sessions.as_ref().and_then(|s| s.Size().ok()).unwrap_or(0) as usize;

    let (active_idx, session) = if session_count > 0 {
        let idx = selected_index % session_count;
        match sessions.as_ref().and_then(|s| s.GetAt(idx as u32).ok()) {
            Some(sess) => (idx, sess),
            None => match manager.GetCurrentSession() {
                Ok(s) => (0, s),
                Err(_) => return MediaPollResult { volume, ..Default::default() },
            },
        }
    } else {
        match manager.GetCurrentSession() {
            Ok(s) => (0, s),
            Err(_) => return MediaPollResult { volume, ..Default::default() },
        }
    };

    let source_aumid = session
        .SourceAppUserModelId()
        .map(|s| s.to_string_lossy())
        .unwrap_or_default();
    let source_app = friendly_source_name(&source_aumid);

    let is_playing = session
        .GetPlaybackInfo()
        .and_then(|info| info.PlaybackStatus())
        .is_ok_and(|s| s == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing);

    let (position_secs, duration_secs) = session
        .GetTimelineProperties()
        .ok()
        .map(|tl| {
            let pos = tl
                .Position()
                .map(|d| (d.duration.max(0) / 10_000_000).min(i64::from(u32::MAX)) as u32)
                .unwrap_or(0);
            let raw_end = tl
                .EndTime()
                .map(|d| (d.duration.max(0) / 10_000_000).min(i64::from(u32::MAX)) as u32)
                .unwrap_or(0);
            // Ignore bogus live-stream durations (> 7 days).
            let end = if raw_end > 7 * 86_400 { 0 } else { raw_end };
            (if end > 0 { pos.min(end) } else { pos }, end)
        })
        .unwrap_or((0, 0));

    let props = session
        .TryGetMediaPropertiesAsync()
        .ok()
        .and_then(|op| op.join().ok());

    let (title, artist, album, artwork) = match props {
        Some(p) => {
            let t = p.Title().map(|s| s.to_string_lossy()).unwrap_or_default();
            let a = p.Artist().map(|s| s.to_string_lossy()).unwrap_or_default();
            let al = p.AlbumTitle().map(|s| s.to_string_lossy()).unwrap_or_default();
            let art = if fetch_artwork {
                p.Thumbnail().ok().and_then(read_thumbnail_rgba)
            } else {
                None
            };
            (t, a, al, art)
        }
        None => (String::new(), String::new(), String::new(), None),
    };

    if title.trim().is_empty() && !is_playing {
        return MediaPollResult { volume, ..Default::default() };
    }

    MediaPollResult {
        snapshot: MediaSnapshot {
            title: if title.trim().is_empty() {
                "Playing Media".into()
            } else {
                title
            },
            artist: if artist.trim().is_empty() {
                source_app.clone()
            } else {
                artist
            },
            album,
            source_app,
            is_playing,
            has_session: true,
            position_secs,
            duration_secs,
            session_count: session_count.max(1),
            active_session_index: active_idx,
        },
        artwork,
        volume,
    }
}

#[cfg(not(windows))]
pub fn query_active_media(_selected_index: usize, _fetch_artwork: bool) -> MediaPollResult {
    MediaPollResult::default()
}

#[cfg(windows)]
fn read_thumbnail_rgba(
    thumb_ref: windows::Storage::Streams::IRandomAccessStreamReference,
) -> Option<DecodedArtwork> {
    use windows::Storage::Streams::DataReader;

    let stream = thumb_ref.OpenReadAsync().ok()?.join().ok()?;
    let size = stream.Size().ok()?;
    if size == 0 || size > 4 * 1024 * 1024 {
        return None;
    }
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    let loaded = reader.LoadAsync(size as u32).ok()?.join().ok()?;
    if loaded == 0 {
        return None;
    }
    let mut bytes = vec![0u8; loaded as usize];
    reader.ReadBytes(&mut bytes).ok()?;

    let img = image::load_from_memory(&bytes).ok()?;
    let thumb = img.thumbnail(96, 96).to_rgba8();
    let (width, height) = thumb.dimensions();
    Some(DecodedArtwork {
        width,
        height,
        rgba: thumb.into_raw(),
    })
}

#[cfg(windows)]
pub fn send_media_action(selected_index: usize, action: MediaAction) {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager;

    let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() else {
        return;
    };
    let Ok(manager) = op.join() else {
        return;
    };
    let session = manager
        .GetSessions()
        .ok()
        .and_then(|list| {
            let count = list.Size().ok()? as usize;
            if count == 0 {
                return None;
            }
            list.GetAt((selected_index % count) as u32).ok()
        })
        .or_else(|| manager.GetCurrentSession().ok());

    let Some(session) = session else {
        return;
    };

    match action {
        MediaAction::PlayPause => {
            let _ = session.TryTogglePlayPauseAsync().and_then(|o| o.join());
        }
        MediaAction::Next => {
            let _ = session.TrySkipNextAsync().and_then(|o| o.join());
        }
        MediaAction::Previous => {
            let _ = session.TrySkipPreviousAsync().and_then(|o| o.join());
        }
        MediaAction::SeekRatio(ratio) => {
            if let Ok(tl) = session.GetTimelineProperties()
                && let Ok(end) = tl.EndTime()
                && end.duration > 0
            {
                let target_ticks = ((end.duration as f64) * f64::from(ratio.clamp(0.0, 1.0))) as i64;
                let _ = session
                    .TryChangePlaybackPositionAsync(target_ticks)
                    .and_then(|o| o.join());
            }
        }
    }
}

#[cfg(not(windows))]
pub fn send_media_action(_selected_index: usize, _action: MediaAction) {}

/// Reads the Windows master audio endpoint volume (`0.0..=1.0`).
#[cfg(windows)]
pub fn get_system_volume() -> Option<f32> {
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender};
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
    };

    // SAFETY: Standard CoreAudio COM lookup on the current thread.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?;
        let endpoint: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).ok()?;
        endpoint.GetMasterVolumeLevelScalar().ok()
    }
}

#[cfg(not(windows))]
pub fn get_system_volume() -> Option<f32> {
    None
}

/// Sets the Windows master audio endpoint volume (`0.0..=1.0`).
#[cfg(windows)]
pub fn set_system_volume(level: f32) {
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender};
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
    };

    let clamped = if level.is_finite() {
        level.clamp(0.0, 1.0)
    } else {
        return;
    };

    // SAFETY: Standard CoreAudio COM volume mutation.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        if let Ok(enumerator) =
            CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
            && let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)
            && let Ok(endpoint) = device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
        {
            let _ = endpoint.SetMasterVolumeLevelScalar(clamped, std::ptr::null());
        }
    }
}

#[cfg(not(windows))]
pub fn set_system_volume(_level: f32) {}

/// Loads a local `.lrc` file from `%APPDATA%\AuraDesktop\lyrics\` if one matches the track.
pub fn load_local_lyrics(artist: &str, title: &str) -> LrcLyrics {
    let Ok(appdata) = std::env::var("APPDATA") else {
        return LrcLyrics::default();
    };
    let dir = PathBuf::from(appdata).join("AuraDesktop").join("lyrics");
    if !dir.is_dir() {
        return LrcLyrics::default();
    }
    let clean = |s: &str| -> String {
        s.chars()
            .filter(|c| !matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
            .collect::<String>()
            .trim()
            .to_string()
    };
    let candidates = [
        dir.join(format!("{} - {}.lrc", clean(artist), clean(title))),
        dir.join(format!("{}.lrc", clean(title))),
    ];
    for path in candidates {
        if let Ok(meta) = std::fs::metadata(&path)
            && meta.len() <= 512 * 1024
            && let Ok(raw) = std::fs::read_to_string(&path)
        {
            let parsed = LrcLyrics::parse(&raw);
            if !parsed.is_empty() {
                return parsed;
            }
        }
    }
    LrcLyrics::default()
}
