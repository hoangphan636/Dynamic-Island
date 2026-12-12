pub mod error;
pub mod event;
pub mod island;
pub mod media;
pub mod theme;
pub mod weather;

pub use error::{AuraError, Result};
pub use event::{AppCommand, AppEvent};
pub use island::{
    IslandNotification, IslandState, IslandStateMachine, NotificationPriority, NotificationQueue,
    PomodoroState,
};
pub use media::{LrcLyrics, MediaHistory, MediaSnapshot, format_mmss, friendly_source_name};
pub use theme::{EffectId, ModeId, SkinId, ThemeId, ThemePalette};
pub use weather::{DailyForecast, WeatherSnapshot, weather_condition, weather_icon_kind};


#[cfg(test)]
mod full_coverage_tests {
    use super::*;

    fn notif(id: u64, priority: NotificationPriority) -> IslandNotification {
        IslandNotification {
            id,
            title: format!("T{id}"),
            body: format!("B{id}"),
            priority,
            duration_ms: 3000,
        }
    }

    #[test]
    fn ut01_island_expanded_queues_notification_without_collapsing() {
        let mut sm = IslandStateMachine::new();
        assert_eq!(sm.toggle_expanded(), IslandState::Expanded);
        assert_eq!(
            sm.push_notification(notif(1, NotificationPriority::Urgent)),
            IslandState::Expanded
        );
        assert_eq!(sm.active_notification().unwrap().id, 1);
        assert_eq!(sm.toggle_expanded(), IslandState::Notification);
    }

    #[test]
    fn ut02_island_dismiss_empty_queue_and_hover_idle_are_safe_noops() {
        let mut sm = IslandStateMachine::new();
        assert_eq!(sm.set_hover(false), IslandState::Idle);
        assert_eq!(sm.dismiss_notification(), IslandState::Idle);
    }

    #[test]
    fn ut03_notification_queue_capacity_one_evicts_lowest_priority() {
        let mut q = NotificationQueue::new(0);
        assert!(q.push(notif(1, NotificationPriority::High)));
        assert!(!q.push(notif(2, NotificationPriority::Low)));
        assert!(!q.push(notif(3, NotificationPriority::Normal)));
        assert_eq!(q.pending_len(), 1);
        assert_eq!(q.dismiss_active().unwrap().id, 3);
    }

    #[test]
    fn ut04_theme_with_glass_opacity_ignores_nan_inf_and_clamps_bounds() {
        let base = ThemeId::MidnightGlass.palette();
        assert_eq!(base.with_glass_opacity(f32::NAN), base);
        assert_eq!(base.with_glass_opacity(f32::INFINITY), base);
        assert_eq!(base.with_glass_opacity(-1.0).surface_glass >> 24, 51);
        assert_eq!(base.with_glass_opacity(5.0).surface_glass >> 24, 255);
    }
}
