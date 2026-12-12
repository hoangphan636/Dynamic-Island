use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// All 10 interaction states supported by the Dynamic Island architecture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum IslandState {
    #[default]
    Idle,
    Hover,
    Expanded,
    Notification,
    MusicPlaying,
    MusicPaused,
    ClipboardPreview,
    ReminderNotification,
    FileTransfer,
    AiQuickAccess,
}

/// Priority levels for the Dynamic Island notification queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum NotificationPriority {
    Low = 1,
    Normal = 2,
    High = 3,
    Urgent = 4,
}

/// A queued notification item for the Dynamic Island.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IslandNotification {
    pub id: u64,
    pub title: String,
    pub body: String,
    pub priority: NotificationPriority,
    pub duration_ms: u32,
}

#[derive(Debug, Clone, Eq, PartialEq)]
struct QueuedEntry {
    seq: u64,
    item: IslandNotification,
}

impl Ord for QueuedEntry {
    fn cmp(&self, other: &Self) -> Ordering {
        self.item
            .priority
            .cmp(&other.item.priority)
            .then_with(|| other.seq.cmp(&self.seq))
    }
}

impl PartialOrd for QueuedEntry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Priority-based notification queue preventing lower-priority interruptions.
#[derive(Debug, Default)]
pub struct NotificationQueue {
    max_capacity: usize,
    next_seq: u64,
    active: Option<IslandNotification>,
    pending: BinaryHeap<QueuedEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PomodoroState {
    pub remaining_seconds: u32,
    pub running: bool,
}

impl PomodoroState {
    pub fn new(minutes: u32) -> Self {
        let minutes = minutes.clamp(1, 180);
        Self {
            remaining_seconds: minutes * 60,
            running: true,
        }
    }

    pub fn toggle(&mut self, minutes: u32) {
        if self.running {
            self.running = false;
        } else if self.remaining_seconds == 0 {
            self.remaining_seconds = minutes.clamp(1, 180) * 60;
            self.running = true;
        } else {
            self.running = true;
        }
    }

    pub fn reset(&mut self, minutes: u32) {
        self.remaining_seconds = minutes.clamp(1, 180) * 60;
        self.running = false;
    }

    pub fn tick(&mut self) -> bool {
        if !self.running {
            return false;
        }
        if self.remaining_seconds <= 1 {
            self.remaining_seconds = 0;
            self.running = false;
            true
        } else {
            self.remaining_seconds -= 1;
            false
        }
    }

    pub fn text(&self) -> String {
        let minutes = self.remaining_seconds / 60;
        let seconds = self.remaining_seconds % 60;
        format!("{minutes:02}:{seconds:02}")
    }
}

impl NotificationQueue {
    pub const DEFAULT_CAPACITY: usize = 32;

    pub fn new(max_capacity: usize) -> Self {
        Self {
            max_capacity: max_capacity.max(1),
            next_seq: 0,
            active: None,
            pending: BinaryHeap::new(),
        }
    }

    /// Enqueues a notification. Only preempts the active notification if strictly higher priority.
    /// Returns true if the active notification changed.
    pub fn push(&mut self, notification: IslandNotification) -> bool {
        if let Some(current) = &self.active {
            if notification.priority > current.priority {
                let displaced = self.active.replace(notification).unwrap();
                self.push_pending(displaced);
                return true;
            }
            self.push_pending(notification);
            return false;
        }
        self.active = Some(notification);
        true
    }

    fn push_pending(&mut self, item: IslandNotification) {
        if self.pending.len() >= self.max_capacity {
            // Bounded capacity: drop lowest-priority entry to prevent unbounded memory growth.
            let mut entries: Vec<QueuedEntry> = self.pending.drain().collect();
            entries.sort_by(|a, b| b.cmp(a));
            entries.truncate(self.max_capacity.saturating_sub(1));
            self.pending = entries.into_iter().collect();
        }
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        self.pending.push(QueuedEntry { seq, item });
    }

    /// Dismisses the active notification and promotes the next highest-priority pending item.
    pub fn dismiss_active(&mut self) -> Option<&IslandNotification> {
        self.active = self.pending.pop().map(|entry| entry.item);
        self.active.as_ref()
    }

    pub fn active(&self) -> Option<&IslandNotification> {
        self.active.as_ref()
    }

    pub fn pending_len(&self) -> usize {
        self.pending.len()
    }
}

/// Context-aware state machine governing Dynamic Island transitions.
#[derive(Debug)]
pub struct IslandStateMachine {
    state: IslandState,
    previous_ambient: IslandState,
    notifications: NotificationQueue,
}

impl Default for IslandStateMachine {
    fn default() -> Self {
        Self::new()
    }
}

impl IslandStateMachine {
    pub fn new() -> Self {
        Self {
            state: IslandState::Idle,
            previous_ambient: IslandState::Idle,
            notifications: NotificationQueue::new(NotificationQueue::DEFAULT_CAPACITY),
        }
    }

    pub fn state(&self) -> IslandState {
        self.state
    }

    pub fn active_notification(&self) -> Option<&IslandNotification> {
        self.notifications.active()
    }

    pub fn pending_notifications(&self) -> usize {
        self.notifications.pending_len()
    }

    pub fn set_hover(&mut self, hovered: bool) -> IslandState {
        match (self.state, hovered) {
            (IslandState::Idle, true) => self.state = IslandState::Hover,
            (IslandState::Hover, false) => self.state = self.previous_ambient,
            _ => {}
        }
        self.state
    }

    pub fn toggle_expanded(&mut self) -> IslandState {
        if self.state == IslandState::Expanded {
            self.state = if self.notifications.active().is_some() {
                IslandState::Notification
            } else {
                self.previous_ambient
            };
        } else {
            self.state = IslandState::Expanded;
        }
        self.state
    }

    pub fn push_notification(&mut self, notification: IslandNotification) -> IslandState {
        let changed = self.notifications.push(notification);
        if changed && self.state != IslandState::Expanded {
            self.state = IslandState::Notification;
        }
        self.state
    }

    pub fn dismiss_notification(&mut self) -> IslandState {
        if self.notifications.dismiss_active().is_none() && self.state == IslandState::Notification
        {
            self.state = self.previous_ambient;
        }
        self.state
    }

    pub fn transition_to(&mut self, next: IslandState) -> IslandState {
        if matches!(
            next,
            IslandState::Idle | IslandState::MusicPlaying | IslandState::MusicPaused
        ) {
            self.previous_ambient = next;
        }
        self.state = next;
        self.state
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_notif(id: u64, priority: NotificationPriority) -> IslandNotification {
        IslandNotification {
            id,
            title: format!("Title {id}"),
            body: format!("Body {id}"),
            priority,
            duration_ms: 3000,
        }
    }

    #[test]
    fn queue_does_not_interrupt_equal_or_lower_priority() {
        let mut q = NotificationQueue::new(8);
        assert!(q.push(sample_notif(1, NotificationPriority::Normal)));
        assert!(!q.push(sample_notif(2, NotificationPriority::Normal)));
        assert!(!q.push(sample_notif(3, NotificationPriority::Low)));
        assert_eq!(q.active().unwrap().id, 1);
        assert_eq!(q.pending_len(), 2);
    }

    #[test]
    fn queue_preempts_for_strictly_higher_priority_and_restores_displaced() {
        let mut q = NotificationQueue::new(8);
        assert!(q.push(sample_notif(1, NotificationPriority::Normal)));
        assert!(q.push(sample_notif(2, NotificationPriority::Urgent)));
        assert_eq!(q.active().unwrap().id, 2);

        let next = q.dismiss_active().unwrap();
        assert_eq!(next.id, 1);
        assert!(q.dismiss_active().is_none());
    }

    #[test]
    fn state_machine_hover_expand_and_notification_lifecycle() {
        let mut sm = IslandStateMachine::new();
        assert_eq!(sm.state(), IslandState::Idle);
        assert_eq!(sm.set_hover(true), IslandState::Hover);
        assert_eq!(sm.set_hover(false), IslandState::Idle);
        assert_eq!(sm.toggle_expanded(), IslandState::Expanded);
        assert_eq!(sm.toggle_expanded(), IslandState::Idle);

        assert_eq!(
            sm.push_notification(sample_notif(10, NotificationPriority::High)),
            IslandState::Notification
        );
        assert_eq!(sm.dismiss_notification(), IslandState::Idle);
    }

    #[test]
    fn pomodoro_starts_at_requested_minutes_and_ticks_down() {
        let mut pomodoro = PomodoroState::new(25);
        assert!(pomodoro.running);
        assert_eq!(pomodoro.remaining_seconds, 25 * 60);
        assert_eq!(pomodoro.tick(), false);
        pomodoro.remaining_seconds = 1;
        assert_eq!(pomodoro.tick(), true);
        assert!(!pomodoro.running);
    }
}
