# AURA Desktop — Architecture (Phase 1)

## 1. Architecture Overview

AURA Desktop uses a clean separation between domain state, local-first persistence, declarative GPU-accelerated UI, and Windows host orchestration:

- `crates/aura-core`: Pure Rust domain models (`IslandState`, `IslandStateMachine`, `NotificationQueue`, `DockItem`, `DockPosition`, `DockMode`, `ThemeId`, `AppCommand`, `AppEvent`, `AuraError`). Zero UI or OS dependencies.
- `crates/aura-settings`: Typed `AppSettings` schema with bounds validation, atomic JSON persistence (`.tmp` + `sync_all` + rename), TOML migration compatibility, and JSON/TOML export/import.
- `crates/aura-ui`: Slint declarative UI (`DynamicIslandWindow`, `GlassDockWindow`, `SettingsWindow`, `AuraTheme`) compiled at build time via `slint-build`.
- `crates/aura-app`: Native Windows binary (`aura-desktop`) managing single-instance mutex, Win32 primary work-area placement, native system tray (`tray-icon`), and the UI-thread `AppController`.

## 2. Dependency Justification

| Crate | Purpose | Justification |
|---|---|---|
| `slint` / `slint-build` | Native GPU-accelerated UI | Lightweight compiled native UI with transparent frameless windows, GPU rendering, and software fallback; no Electron/WebView overhead. |
| `tray-icon` | Native Windows system tray | Uses Win32 `Shell_NotifyIconW` and message callbacks directly with zero polling. |
| `windows-sys` | Win32 API bindings | Minimal zero-cost FFI for `SPI_GETWORKAREA`, `GetLocalTime`, and `CreateMutexW`. |
| `serde` / `toml` / `serde_json` | Config serialization | Strongly typed TOML primary config plus JSON export/import. |
| `directories` | OS config path resolution | Standard `%APPDATA%` resolution without hardcoding paths. |
| `thiserror` | Typed error enums | Zero-overhead error definitions across crates. |
| `tracing` / `tracing-subscriber` | Structured diagnostics | Filterable structured logging with minimal runtime cost. |

Tokio is intentionally omitted in Phase 1 because no async I/O workloads exist yet; it will be introduced behind feature-scoped crates when media/network/background services arrive in Phase 3+.

## 3. Window Lifecycle Design

1. Acquire Win32 named mutex `Local\AuraDesktop_SingleInstance_v1` (exits cleanly if already running).
2. Load `AppSettings` resiliently from `%APPDATA%\AuraDesktop\config\settings.json`, falling back to the existing `settings.toml` on first run after upgrade.
3. Instantiate `DynamicIslandWindow`, `GlassDockWindow`, and `SettingsWindow` on the main UI thread.
4. Restore the Island's saved physical position on its connected monitor, or place it at top-center on first launch. Dragging snaps it to nearby work-area edges or corners; Dock placement uses `SPI_GETWORKAREA` (respecting the Windows Taskbar in Companion mode).
5. Show enabled overlay windows; keep `SettingsWindow` hidden until requested (closing `SettingsWindow` hides rather than terminates).
6. Run `slint::run_event_loop_until_quit()` until `AppCommand::Quit` saves settings, hides windows, and exits cleanly.

## 4. Event Communication Design

- **UI callbacks → `AppController::handle_command(AppCommand)`**: Direct synchronous UI-thread dispatch via `Weak<RefCell<AppController>>`.
- **Tray callbacks → `slint::invoke_from_event_loop`**: OS tray events push `AppCommand` onto the Slint event loop with zero polling.
- **Future Phase 2+ background services**: Will emit typed `AppCommand` / `AppEvent` messages over bounded channels into `slint::invoke_from_event_loop`.

## 5. Memory & CPU Optimization Strategy

- **Zero idle polling**: Event-driven Win32/Slint message loop; clock updates run on a single 15-second `slint::Timer`.
- **Fixed transparent overlay canvas**: Pill expand/collapse animates inside a fixed frameless canvas, avoiding repeated Win32 window resize churn.
- **No external runtime or database server**: Single native binary with LTO (`lto = "thin"`), stripped symbols, and `panic = "abort"` in release mode.
- **Reduced motion support**: Respects user reduced-motion setting (`0ms` animation duration) to save GPU/battery.
