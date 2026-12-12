use std::sync::mpsc;
use std::thread::{self, JoinHandle};

use aura_core::{AppCommand, AuraError, Result};
use serde::{Deserialize, Serialize};
use tracing::{info, warn};

/// Modifier bitflags matching Win32 `RegisterHotKey` (`MOD_*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct HotkeyModifiers {
    pub alt: bool,
    pub ctrl: bool,
    pub shift: bool,
    pub win: bool,
}

impl HotkeyModifiers {
    pub fn to_win32_flags(self) -> u32 {
        let mut flags = 0x4000u32; // MOD_NOREPEAT
        if self.alt {
            flags |= 0x0001;
        }
        if self.ctrl {
            flags |= 0x0002;
        }
        if self.shift {
            flags |= 0x0004;
        }
        if self.win {
            flags |= 0x0008;
        }
        flags
    }
}

/// Declarative global hotkey binding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotkeyBinding {
    pub id: i32,
    pub label: String,
    pub modifiers: HotkeyModifiers,
    pub vk_code: u32,
    pub action: HotkeyAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HotkeyAction {
    ToggleIsland,
    ClipboardManager,
    QuickNote,
    MusicControls,
    AiLauncher,
}

impl HotkeyAction {
    pub fn into_command(self) -> AppCommand {
        match self {
            HotkeyAction::ToggleIsland
            | HotkeyAction::ClipboardManager
            | HotkeyAction::QuickNote
            | HotkeyAction::MusicControls
            | HotkeyAction::AiLauncher => AppCommand::ToggleIslandExpanded,
        }
    }
}

/// Reported when another application already owns a requested global hotkey.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotkeyConflict {
    pub id: i32,
    pub label: String,
}

/// Default global hotkeys defined in the AURA Desktop specification.
pub fn default_hotkeys() -> Vec<HotkeyBinding> {
    vec![
        HotkeyBinding {
            id: 1,
            label: "Alt + Space (Dynamic Island)".into(),
            modifiers: HotkeyModifiers { alt: true, ..Default::default() },
            vk_code: 0x20, // VK_SPACE
            action: HotkeyAction::ToggleIsland,
        },
        HotkeyBinding {
            id: 2,
            label: "Ctrl + Shift + V (Clipboard)".into(),
            modifiers: HotkeyModifiers { ctrl: true, shift: true, ..Default::default() },
            vk_code: 0x56, // 'V'
            action: HotkeyAction::ClipboardManager,
        },
        HotkeyBinding {
            id: 3,
            label: "Ctrl + Shift + N (Quick Note)".into(),
            modifiers: HotkeyModifiers { ctrl: true, shift: true, ..Default::default() },
            vk_code: 0x4E, // 'N'
            action: HotkeyAction::QuickNote,
        },
        HotkeyBinding {
            id: 4,
            label: "Ctrl + Shift + M (Music)".into(),
            modifiers: HotkeyModifiers { ctrl: true, shift: true, ..Default::default() },
            vk_code: 0x4D, // 'M'
            action: HotkeyAction::MusicControls,
        },
        HotkeyBinding {
            id: 5,
            label: "Ctrl + Shift + A (AI Launcher)".into(),
            modifiers: HotkeyModifiers { ctrl: true, shift: true, ..Default::default() },
            vk_code: 0x41, // 'A'
            action: HotkeyAction::AiLauncher,
        },
    ]
}

/// Event-driven Win32 global hotkey listener running on a single blocking `GetMessageW` thread (0% idle CPU).
pub struct HotkeyManager {
    #[cfg(windows)]
    thread_id: u32,
    handle: Option<JoinHandle<()>>,
    conflicts: Vec<HotkeyConflict>,
}

impl HotkeyManager {
    pub fn conflicts(&self) -> &[HotkeyConflict] {
        &self.conflicts
    }

    #[cfg(windows)]
    pub fn start<F>(bindings: Vec<HotkeyBinding>, dispatch: F) -> Result<Self>
    where
        F: Fn(AppCommand) + Send + 'static,
    {
        use windows_sys::Win32::System::Threading::GetCurrentThreadId;
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey};
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY, WM_QUIT};

        let (ready_tx, ready_rx) = mpsc::channel::<(u32, Vec<HotkeyConflict>)>();

        let handle = thread::Builder::new()
            .name("aura-hotkeys".into())
            .spawn(move || {
                // SAFETY: `GetCurrentThreadId` has no preconditions.
                let tid = unsafe { GetCurrentThreadId() };
                let mut registered_ids = Vec::new();
                let mut conflicts = Vec::new();

                for binding in &bindings {
                    if binding.vk_code == 0 {
                        conflicts.push(HotkeyConflict {
                            id: binding.id,
                            label: binding.label.clone(),
                        });
                        continue;
                    }
                    // SAFETY: Null HWND associates hotkey with this thread's message queue.
                    let ok = unsafe {
                        RegisterHotKey(
                            std::ptr::null_mut(),
                            binding.id,
                            binding.modifiers.to_win32_flags(),
                            binding.vk_code,
                        )
                    };
                    if ok != 0 {
                        registered_ids.push(binding.id);
                    } else {
                        warn!(hotkey = %binding.label, "global hotkey conflict detected");
                        conflicts.push(HotkeyConflict {
                            id: binding.id,
                            label: binding.label.clone(),
                        });
                    }
                }

                info!(registered = registered_ids.len(), conflicts = conflicts.len(), "hotkey manager ready");
                let _ = ready_tx.send((tid, conflicts));

                let mut msg: MSG = unsafe { std::mem::zeroed() };
                // SAFETY: `GetMessageW` blocks until a WM_HOTKEY or WM_QUIT arrives (0% idle CPU).
                while unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) } > 0 {
                    if msg.message == WM_HOTKEY {
                        let id = msg.wParam as i32;
                        if let Some(binding) = bindings.iter().find(|b| b.id == id) {
                            dispatch(binding.action.into_command());
                        }
                    } else if msg.message == WM_QUIT {
                        break;
                    }
                }

                for id in registered_ids {
                    // SAFETY: Unregisters every hotkey owned by this thread before exit.
                    unsafe { UnregisterHotKey(std::ptr::null_mut(), id) };
                }
            })
            .map_err(|e| AuraError::Platform(format!("failed to spawn hotkey thread: {e}")))?;

        let (thread_id, conflicts) = ready_rx
            .recv()
            .map_err(|_| AuraError::Platform("hotkey thread exited before ready".into()))?;

        Ok(Self {
            thread_id,
            handle: Some(handle),
            conflicts,
        })
    }

    #[cfg(not(windows))]
    pub fn start<F>(_bindings: Vec<HotkeyBinding>, _dispatch: F) -> Result<Self>
    where
        F: Fn(AppCommand) + Send + 'static,
    {
        Ok(Self {
            handle: None,
            conflicts: Vec::new(),
        })
    }
}

impl Drop for HotkeyManager {
    fn drop(&mut self) {
        #[cfg(windows)]
        {
            use windows_sys::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_QUIT};
            if self.thread_id != 0 {
                // SAFETY: Posts WM_QUIT to unblock `GetMessageW` cleanly.
                unsafe {
                    PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0);
                }
            }
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_hotkeys_have_unique_ids() {
        let keys = default_hotkeys();
        assert_eq!(keys.len(), 5);
        let mut ids: Vec<i32> = keys.iter().map(|k| k.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 5);
    }
}
