use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

/// Snapshot of the currently active Windows GSMTC media session.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MediaSnapshot {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub source_app: String,
    pub is_playing: bool,
    pub has_session: bool,
    pub position_secs: u32,
    pub duration_secs: u32,
    pub session_count: usize,
    pub active_session_index: usize,
}

impl MediaSnapshot {
    pub fn compact_label(&self) -> String {
        let cleaned: String = self
            .title
            .chars()
            .filter(|c| !c.is_control())
            .collect();
        let t = cleaned.trim();
        if t.is_empty() {
            return "Media".into();
        }
        let truncated: String = t.chars().take(18).collect();
        if t.chars().count() > 18 {
            format!("{truncated}…")
        } else {
            truncated
        }
    }

    pub fn progress_ratio(&self) -> f32 {
        if self.duration_secs == 0 {
            return 0.0;
        }
        (self.position_secs as f32 / self.duration_secs as f32).clamp(0.0, 1.0)
    }

    pub fn track_key(&self) -> String {
        format!(
            "{}::{}",
            self.artist.trim().to_ascii_lowercase(),
            self.title.trim().to_ascii_lowercase()
        )
    }
}

pub fn format_mmss(secs: u32) -> String {
    let mins = secs / 60;
    let rem = secs % 60;
    format!("{mins:02}:{rem:02}")
}

/// Converts a raw Windows AUMID (e.g. `Chrome.exe`, `SpotifyAB.SpotifyMusic_...`) to a clean label.
pub fn friendly_source_name(aumid: &str) -> String {
    let lower = aumid.to_ascii_lowercase();
    if lower.contains("spotify") {
        "Spotify".into()
    } else if lower.contains("chrome") {
        "Chrome".into()
    } else if lower.contains("msedge") || lower.contains("edge") {
        "Edge".into()
    } else if lower.contains("firefox") {
        "Firefox".into()
    } else if lower.contains("vlc") {
        "VLC".into()
    } else if lower.contains("brave") {
        "Brave".into()
    } else if lower.contains("music") || lower.contains("zune") {
        "Media Player".into()
    } else {
        aumid
            .split(['\\', '!', '.'])
            .find(|s| !s.is_empty())
            .unwrap_or("Media")
            .chars()
            .take(14)
            .collect()
    }
}

/// Single timestamped LRC lyric line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyricLine {
    pub time_ms: u32,
    pub text: String,
}

/// Parsed LRC lyrics with offset support and binary-search timestamp lookup.
#[derive(Debug, Default, Clone)]
pub struct LrcLyrics {
    lines: Vec<LyricLine>,
    offset_ms: i32,
}

impl LrcLyrics {
    pub fn parse(raw: &str) -> Self {
        let mut lines = Vec::new();
        for line in raw.lines() {
            let mut rest = line.trim();
            let mut stamps = Vec::new();
            while let Some(after_open) = rest.strip_prefix('[') {
                let Some((stamp, after_close)) = after_open.split_once(']') else {
                    break;
                };
                if let Some(time_ms) = parse_lrc_timestamp(stamp) {
                    stamps.push(time_ms);
                    rest = after_close.trim_start();
                } else {
                    break;
                }
            }
            let clean = rest.trim().to_string();
            if !clean.is_empty() {
                for time_ms in stamps {
                    lines.push(LyricLine {
                        time_ms,
                        text: clean.clone(),
                    });
                }
            }
        }
        lines.sort_by_key(|l| l.time_ms);
        Self { lines, offset_ms: 0 }
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    pub fn current_line(&self, position_secs: u32) -> Option<&str> {
        if self.lines.is_empty() {
            return None;
        }
        let target = (position_secs as i64 * 1000 + i64::from(self.offset_ms)).max(0) as u32;
        let idx = self.lines.partition_point(|l| l.time_ms <= target);
        idx.checked_sub(1).map(|i| self.lines[i].text.as_str())
    }
}

fn parse_lrc_timestamp(stamp: &str) -> Option<u32> {
    let (m_str, s_part) = stamp.split_once(':')?;
    let mins: u32 = m_str.trim().parse().ok()?;
    let (s_str, frac_str) = s_part.split_once('.').unwrap_or((s_part, "0"));
    let secs: u32 = s_str.trim().parse().ok()?;
    let frac: u32 = match frac_str.len() {
        0 => 0,
        1 => frac_str.parse::<u32>().ok()? * 100,
        2 => frac_str.parse::<u32>().ok()? * 10,
        _ => frac_str[..3].parse::<u32>().ok()?,
    };
    Some(mins.saturating_mul(60_000).saturating_add(secs.saturating_mul(1000)).saturating_add(frac))
}

/// Bounded recent media history (max 25 tracks).
#[derive(Debug, Default, Clone)]
pub struct MediaHistory {
    entries: VecDeque<String>,
    max_len: usize,
}

impl MediaHistory {
    pub fn new(max_len: usize) -> Self {
        Self {
            entries: VecDeque::with_capacity(max_len.max(1)),
            max_len: max_len.max(1),
        }
    }

    pub fn record(&mut self, title: &str, artist: &str) {
        let label = format!("{} · {}", title.trim(), artist.trim());
        if label.len() <= 3 || self.entries.front().is_some_and(|f| f == &label) {
            return;
        }
        if self.entries.len() >= self.max_len {
            self.entries.pop_back();
        }
        self.entries.push_front(label);
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn latest(&self) -> Option<&str> {
        self.entries.front().map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_label_truncates_long_titles_safely_on_utf8() {
        let m = MediaSnapshot {
            title: "Nhạc Chill Buổi Sáng Rất Dài Để Test".into(),
            artist: "Artist".into(),
            has_session: true,
            ..Default::default()
        };
        assert_eq!(m.compact_label().chars().count(), 19);
    }

    #[test]
    fn lrc_parser_syncs_timestamps_accurately() {
        let lrc = LrcLyrics::parse("[00:05.00] First line\n[00:12.50] Second line\n[01:00.00] Chorus");
        assert_eq!(lrc.current_line(2), None);
        assert_eq!(lrc.current_line(5), Some("First line"));
        assert_eq!(lrc.current_line(15), Some("Second line"));
        assert_eq!(lrc.current_line(65), Some("Chorus"));
    }

    #[test]
    fn friendly_source_name_and_history_dedup_work() {
        assert_eq!(friendly_source_name("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"), "Spotify");
        assert_eq!(friendly_source_name("Chrome"), "Chrome");
        let mut hist = MediaHistory::new(2);
        hist.record("Song A", "Artist 1");
        hist.record("Song A", "Artist 1");
        hist.record("Song B", "Artist 2");
        hist.record("Song C", "Artist 3");
        assert_eq!(hist.len(), 2);
        assert_eq!(hist.latest(), Some("Song C · Artist 3"));
    }
}
