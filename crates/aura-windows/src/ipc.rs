use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};

use aura_core::{AppCommand, AuraError, IslandNotification, NotificationPriority, Result};
use serde::{Deserialize, Serialize};
use tracing::{info, warn};

pub const PIPE_NAME: &str = r"\\.\pipe\AuraDesktop_IPC_v1";
const MAX_IPC_BYTES: usize = 4096;
static NEXT_NOTIFICATION_ID: AtomicU64 = AtomicU64::new(1);

/// JSON command protocol for `aura-ctl` local Named Pipe IPC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "kebab-case", deny_unknown_fields)]
pub enum IpcCommand {
    Notify {
        title: String,
        body: String,
        #[serde(default)]
        urgent: bool,
    },
    ToggleIsland,
    OpenSettings,
    Ping,
    Quit,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IpcResponse {
    pub ok: bool,
    pub message: String,
}

impl IpcCommand {
    pub fn from_ipc_slice(payload: &[u8]) -> serde_json::Result<Self> {
        let value: serde_json::Value = serde_json::from_slice(payload)?;
        let object = value
            .as_object()
            .ok_or_else(|| serde::de::Error::custom("IPC payload must be a JSON object"))?;
        let cmd = object
            .get("cmd")
            .and_then(|value| value.as_str())
            .ok_or_else(|| serde::de::Error::custom("IPC payload requires string 'cmd'"))?;
        let allowed = match cmd {
            "notify" => &["cmd", "title", "body", "urgent"][..],
            "toggle-island" | "open-settings" | "ping" | "quit" => &["cmd"][..],
            _ => return Err(serde::de::Error::custom("unknown IPC command")),
        };
        if let Some(key) = object.keys().find(|key| !allowed.contains(&key.as_str())) {
            return Err(serde::de::Error::custom(format!(
                "unknown IPC field: {key}"
            )));
        }
        serde_json::from_value(value)
    }

    pub fn to_app_command(self) -> Option<AppCommand> {
        match self {
            IpcCommand::Notify {
                title,
                body,
                urgent,
            } => {
                let sanitize = |text: &str, limit: usize| {
                    text.trim()
                        .chars()
                        .filter(|ch| !ch.is_control())
                        .take(limit)
                        .collect::<String>()
                };
                let safe_title = sanitize(&title, 120);
                let safe_body = sanitize(&body, 300);
                if safe_title.is_empty() && safe_body.is_empty() {
                    return None;
                }
                Some(AppCommand::PushNotification(IslandNotification {
                    id: NEXT_NOTIFICATION_ID.fetch_add(1, Ordering::Relaxed),
                    title: if safe_title.is_empty() {
                        "AURA Notification".into()
                    } else {
                        safe_title
                    },
                    body: safe_body,
                    priority: if urgent {
                        NotificationPriority::Urgent
                    } else {
                        NotificationPriority::Normal
                    },
                    duration_ms: 4000,
                }))
            }
            IpcCommand::ToggleIsland => Some(AppCommand::ToggleIslandExpanded),
            IpcCommand::OpenSettings => Some(AppCommand::OpenSettings),
            IpcCommand::Ping => None,
            IpcCommand::Quit => Some(AppCommand::Quit),
        }
    }
}

/// Local-only Windows Named Pipe server powering `aura-ctl` with zero polling.
pub struct IpcServer {
    running: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl IpcServer {
    #[cfg(windows)]
    pub fn start<F>(dispatch: F) -> Result<Self>
    where
        F: Fn(AppCommand) + Send + Sync + 'static,
    {
        let running = Arc::new(AtomicBool::new(true));
        let flag = running.clone();
        let handle = thread::Builder::new()
            .name("aura-ipc".into())
            .spawn(move || {
                run_pipe_loop(flag, dispatch);
            })
            .map_err(|e| AuraError::Platform(format!("failed to spawn IPC thread: {e}")))?;

        Ok(Self {
            running,
            handle: Some(handle),
        })
    }

    #[cfg(not(windows))]
    pub fn start<F>(_dispatch: F) -> Result<Self>
    where
        F: Fn(AppCommand) + Send + Sync + 'static,
    {
        Ok(Self {
            running: Arc::new(AtomicBool::new(false)),
            handle: None,
        })
    }
}

impl Drop for IpcServer {
    fn drop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        // Send a local Ping to unblock `ConnectNamedPipe` cleanly on shutdown.
        let _ = send_ipc_command(&IpcCommand::Ping);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(windows)]
fn run_pipe_loop<F>(running: Arc<AtomicBool>, dispatch: F)
where
    F: Fn(AppCommand) + Send + Sync + 'static,
{
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_PIPE_CONNECTED, GetLastError, INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        FlushFileBuffers, PIPE_ACCESS_DUPLEX, ReadFile, WriteFile,
    };
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_MESSAGE,
        PIPE_TYPE_MESSAGE, PIPE_WAIT,
    };

    let pipe_w: Vec<u16> = format!("{PIPE_NAME}\0").encode_utf16().collect();
    info!(pipe = PIPE_NAME, "local IPC pipe server listening");

    while running.load(Ordering::SeqCst) {
        // SAFETY: Valid NUL-terminated UTF-16 pipe name; bounded buffer sizes.
        let pipe = unsafe {
            CreateNamedPipeW(
                pipe_w.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_WAIT,
                4,
                MAX_IPC_BYTES as u32,
                MAX_IPC_BYTES as u32,
                0,
                std::ptr::null(),
            )
        };
        if pipe == INVALID_HANDLE_VALUE {
            warn!("CreateNamedPipeW failed; stopping IPC server");
            break;
        }

        // SAFETY: Blocks until a local client connects (0% idle CPU).
        let connected = unsafe { ConnectNamedPipe(pipe, std::ptr::null_mut()) } != 0
            || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;

        if connected && running.load(Ordering::SeqCst) {
            let mut buf = vec![0u8; MAX_IPC_BYTES];
            let mut read = 0usize;
            let mut read_ok = true;
            while read < buf.len() {
                let mut chunk = 0u32;
                // SAFETY: remaining bytes are valid and writable for the duration of ReadFile.
                let ok = unsafe {
                    ReadFile(
                        pipe,
                        buf.as_mut_ptr().add(read),
                        (buf.len() - read) as u32,
                        &mut chunk,
                        std::ptr::null_mut(),
                    )
                };
                if ok == 0 || chunk == 0 {
                    read_ok = read > 0;
                    break;
                }
                read = read.saturating_add(chunk as usize);
                if chunk < 4096 {
                    break;
                }
            }
            let response = if read_ok && read > 0 {
                match IpcCommand::from_ipc_slice(&buf[..read as usize]) {
                    Ok(cmd) => {
                        let msg = if matches!(cmd, IpcCommand::Ping) {
                            "pong".to_string()
                        } else {
                            if let Some(app_cmd) = cmd.to_app_command() {
                                dispatch(app_cmd);
                            }
                            "dispatched".to_string()
                        };
                        IpcResponse {
                            ok: true,
                            message: msg,
                        }
                    }
                    Err(e) => IpcResponse {
                        ok: false,
                        message: format!("invalid ipc payload: {e}"),
                    },
                }
            } else {
                IpcResponse {
                    ok: false,
                    message: "empty request".into(),
                }
            };

            if let Ok(bytes) = serde_json::to_vec(&response) {
                let mut written = 0u32;
                // SAFETY: `bytes` is a valid slice; FlushFileBuffers waits for client to read before disconnect.
                unsafe {
                    WriteFile(
                        pipe,
                        bytes.as_ptr(),
                        bytes.len() as u32,
                        &mut written,
                        std::ptr::null_mut(),
                    );
                    FlushFileBuffers(pipe);
                }
            }
        }

        // SAFETY: Always disconnect and close the pipe handle before looping.
        unsafe {
            DisconnectNamedPipe(pipe);
            CloseHandle(pipe);
        }
    }
}

/// Sends a single JSON command to a running AURA Desktop instance via the local Named Pipe.
#[cfg(windows)]
pub fn send_ipc_command(cmd: &IpcCommand) -> Result<IpcResponse> {
    use std::fs::OpenOptions;
    use std::io::{Read, Write};
    use windows_sys::Win32::System::Pipes::WaitNamedPipeW;

    let payload = serde_json::to_vec(cmd).map_err(|e| AuraError::Serialization(e.to_string()))?;
    if payload.len() > MAX_IPC_BYTES {
        return Err(AuraError::Config("IPC command exceeds 4 KiB limit".into()));
    }

    let pipe_w: Vec<u16> = format!("{PIPE_NAME}\0").encode_utf16().collect();
    // SAFETY: `pipe_w` is NUL-terminated for the duration of the bounded pipe wait.
    if unsafe { WaitNamedPipeW(pipe_w.as_ptr(), 750) } == 0 {
        return Err(AuraError::Platform(format!(
            "AURA Desktop IPC timed out after 750 ms ({PIPE_NAME})"
        )));
    }

    let mut pipe = OpenOptions::new()
        .read(true)
        .write(true)
        .open(PIPE_NAME)
        .map_err(|e| {
            AuraError::Platform(format!("cannot connect to AURA Desktop ({PIPE_NAME}): {e}"))
        })?;

    pipe.write_all(&payload)?;
    pipe.flush()?;

    let mut reply = vec![0u8; MAX_IPC_BYTES];
    let n = pipe.read(&mut reply)?;
    serde_json::from_slice(&reply[..n]).map_err(|e| AuraError::Serialization(e.to_string()))
}

#[cfg(not(windows))]
pub fn send_ipc_command(_cmd: &IpcCommand) -> Result<IpcResponse> {
    Err(AuraError::Platform("Named Pipe IPC is Windows-only".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn ipc_command_serializes_and_maps_to_app_command() {
        let cmd = IpcCommand::Notify {
            title: "Build OK".into(),
            body: "0 warnings".into(),
            urgent: true,
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let parsed: IpcCommand = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, cmd);
        assert!(matches!(
            parsed.to_app_command(),
            Some(AppCommand::PushNotification(_))
        ));

        // EC-27: Empty notifications are ignored; oversized text is truncated safely on UTF-8 boundaries.
        let empty = IpcCommand::Notify {
            title: "   ".into(),
            body: "".into(),
            urgent: false,
        };
        assert!(empty.to_app_command().is_none());

        let huge = IpcCommand::Notify {
            title: "ế".repeat(200),
            body: "b".repeat(500),
            urgent: false,
        };
        if let Some(AppCommand::PushNotification(n)) = huge.to_app_command() {
            assert_eq!(n.title.chars().count(), 120);
            assert_eq!(n.body.chars().count(), 300);
        } else {
            panic!("expected PushNotification");
        }
    }

    #[test]
    fn ipc_notifications_are_sanitized_and_have_unique_ids() {
        let first = IpcCommand::Notify {
            title: "Build\u{0000}\nOK".into(),
            body: " line\u{0007} one ".into(),
            urgent: false,
        }
        .to_app_command();
        let second = IpcCommand::Notify {
            title: "Build 2".into(),
            body: "line two".into(),
            urgent: true,
        }
        .to_app_command();

        let ids: BTreeSet<_> = [first, second]
            .into_iter()
            .flatten()
            .filter_map(|command| match command {
                AppCommand::PushNotification(notification) => Some(notification.id),
                _ => None,
            })
            .collect();
        assert_eq!(ids.len(), 2);

        if let Some(AppCommand::PushNotification(notification)) = (IpcCommand::Notify {
            title: "Build\u{0000}\nOK".into(),
            body: " line\u{0007} one ".into(),
            urgent: false,
        }
        .to_app_command())
        {
            assert!(!notification.title.contains('\0'));
            assert!(!notification.title.contains('\n'));
            assert!(!notification.body.contains('\u{0007}'));
        } else {
            panic!("expected PushNotification");
        }
    }

    #[test]
    fn rejects_unknown_json_fields() {
        let json = r#"{"cmd":"ping","unexpected":true}"#;
        assert!(IpcCommand::from_ipc_slice(json.as_bytes()).is_err());
        assert!(
            IpcCommand::from_ipc_slice(
                br#"{"cmd":"notify","title":"A","body":"B","urgent":false}"#
            )
            .is_ok()
        );
    }
}
