use aura_core::{AppCommand, AuraError, Result};
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

const ID_TOGGLE_ISLAND: &str = "aura.toggle_island";
const ID_CLEAN_TEMP: &str = "aura.clean_temp";
const ID_OPEN_SETTINGS: &str = "aura.open_settings";
const ID_QUIT: &str = "aura.quit";

/// Owns the native Windows system tray icon for the lifetime of the application.
pub struct TrayHandle {
    _tray: TrayIcon,
}

impl TrayHandle {
    pub fn create<F>(dispatch: F) -> Result<Self>
    where
        F: Fn(AppCommand) + Send + Sync + 'static,
    {
        let menu = Menu::new();
        let item_island = MenuItem::with_id(MenuId::new(ID_TOGGLE_ISLAND), "Toggle Dynamic Island", true, None);
        let item_clean = MenuItem::with_id(MenuId::new(ID_CLEAN_TEMP), "Clean Temp Files", true, None);
        let item_settings = MenuItem::with_id(MenuId::new(ID_OPEN_SETTINGS), "Open Settings", true, None);
        let item_quit = MenuItem::with_id(MenuId::new(ID_QUIT), "Quit AURA Desktop", true, None);

        menu.append(&item_island)
            .and_then(|_| menu.append(&item_clean))
            .and_then(|_| menu.append(&item_settings))
            .and_then(|_| menu.append(&PredefinedMenuItem::separator()))
            .and_then(|_| menu.append(&item_quit))
            .map_err(|e| AuraError::Platform(format!("failed to build tray menu: {e}")))?;

        let icon = build_tray_icon()?;
        let tray = TrayIconBuilder::new()
            .with_tooltip("AURA Desktop")
            .with_icon(icon)
            .with_menu(Box::new(menu))
            .build()
            .map_err(|e| AuraError::Platform(format!("failed to create tray icon: {e}")))?;

        let dispatch = std::sync::Arc::new(dispatch);
        let menu_dispatch = dispatch.clone();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event: MenuEvent| {
            let cmd = match event.id.0.as_str() {
                ID_TOGGLE_ISLAND => Some(AppCommand::ToggleIslandExpanded),
                ID_CLEAN_TEMP => Some(AppCommand::CleanSystemTemp),
                ID_OPEN_SETTINGS => Some(AppCommand::OpenSettings),
                ID_QUIT => Some(AppCommand::Quit),
                _ => None,
            };
            if let Some(cmd) = cmd {
                menu_dispatch(cmd);
            }
        })));

        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                dispatch(AppCommand::ToggleIslandExpanded);
            }
        }));

        Ok(Self { _tray: tray })
    }
}

/// Generates a crisp 32x32 RGBA dark-glass + cyan-core tray icon with zero external asset files.
fn build_tray_icon() -> Result<Icon> {
    const SIZE: u32 = 32;
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    let center = (SIZE as f32 - 1.0) / 2.0;

    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let dist = (dx * dx + dy * dy).sqrt();
            let idx = ((y * SIZE + x) * 4) as usize;

            if dist <= 6.5 {
                // Cyan accent core
                rgba[idx] = 0x38;
                rgba[idx + 1] = 0xBD;
                rgba[idx + 2] = 0xF8;
                rgba[idx + 3] = 0xFF;
            } else if dist <= 13.5 {
                // Dark glass body
                rgba[idx] = 0x0B;
                rgba[idx + 1] = 0x0F;
                rgba[idx + 2] = 0x19;
                rgba[idx + 3] = 0xF0;
            } else if dist <= 14.8 {
                // Subtle glass rim
                rgba[idx] = 0x94;
                rgba[idx + 1] = 0xA3;
                rgba[idx + 2] = 0xB8;
                rgba[idx + 3] = 0xCC;
            }
        }
    }

    Icon::from_rgba(rgba, SIZE, SIZE)
        .map_err(|e| AuraError::Platform(format!("failed to construct tray icon: {e}")))
}
