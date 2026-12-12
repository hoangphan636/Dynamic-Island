#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cleaner;
mod controller;
mod media;
mod platform;
mod system_ctrl;
mod tray;
mod weather;

use std::cell::RefCell;
use std::rc::Rc;

use aura_core::{AppCommand, IslandNotification, NotificationPriority, Result};
use aura_settings::SettingsStore;
use aura_windows::{HotkeyManager, IpcServer, default_hotkeys, enumerate_monitors};
use tracing::{error, info, warn};
use tracing_subscriber::EnvFilter;

use crate::controller::AppController;
use crate::platform::SingleInstanceGuard;
use crate::tray::TrayHandle;

thread_local! {
    static ACTIVE_CONTROLLER: RefCell<Option<Rc<RefCell<AppController>>>> = const { RefCell::new(None) };
}

fn main() {
    init_logging();

    let smoke_test = std::env::args().any(|arg| arg == "--smoke-test");

    if let Err(err) = run(smoke_test) {
        error!(error = %err, "AURA Desktop terminated with error");
        std::process::exit(1);
    }
}

pub(crate) fn dispatch_to_ui(cmd: AppCommand) {
    let _ = slint::invoke_from_event_loop(move || {
        ACTIVE_CONTROLLER.with(|slot| {
            if let Some(ctrl) = slot.borrow().as_ref()
                && let Ok(mut c) = ctrl.try_borrow_mut()
            {
                c.handle_command(cmd);
            }
        });
    });
}

fn run(smoke_test: bool) -> Result<()> {
    let _instance_guard = match SingleInstanceGuard::acquire()? {
        Some(guard) => guard,
        None => {
            warn!("AURA Desktop is already running; exiting duplicate instance");
            return Ok(());
        }
    };

    let monitors = enumerate_monitors();
    info!(monitor_count = monitors.len(), "detected displays");

    let store = SettingsStore::default_location()?;
    let controller = AppController::create(store)?;

    ACTIVE_CONTROLLER.with(|slot| {
        *slot.borrow_mut() = Some(controller.clone());
    });

    if smoke_test {
        info!("smoke-test: Phase 2 monitors, controller, windows, and settings initialized cleanly");
        ACTIVE_CONTROLLER.with(|slot| {
            *slot.borrow_mut() = None;
        });
        return Ok(());
    }

    let _tray = TrayHandle::create(dispatch_to_ui)?;
    let hotkeys = HotkeyManager::start(default_hotkeys(), dispatch_to_ui)?;
    let _ipc = IpcServer::start(dispatch_to_ui)?;

    controller.borrow_mut().show_initial_windows();

    if !hotkeys.conflicts().is_empty() {
        let names: Vec<&str> = hotkeys.conflicts().iter().map(|c| c.label.as_str()).collect();
        controller
            .borrow_mut()
            .handle_command(AppCommand::PushNotification(IslandNotification {
                id: 2,
                title: "Hotkey Conflict".into(),
                body: names.join(", "),
                priority: NotificationPriority::Normal,
                duration_ms: 5000,
            }));
    }

    info!("AURA Desktop Phase 2 started (DWM + Click-Through + Hotkeys + IPC active)");

    slint::run_event_loop_until_quit()
        .map_err(|e| aura_core::AuraError::Platform(format!("event loop error: {e}")))?;

    ACTIVE_CONTROLLER.with(|slot| {
        *slot.borrow_mut() = None;
    });
    Ok(())
}

fn init_logging() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt().with_env_filter(filter).try_init();
}
