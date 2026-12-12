# AURA Desktop — Development Roadmap

## Phase 1 — Foundation (Completed)
- [x] Modular Rust workspace (`aura-core`, `aura-settings`, `aura-ui`, `aura-app`)
- [x] Application lifecycle & single-instance Win32 mutex
- [x] Native Windows system tray with event-driven menu
- [x] Dynamic Island basic UI (Idle, Hover, Expanded, Notification states + priority queue)
- [x] Glass Dock basic UI (floating glass shelf, hover magnification, safe app launch, Companion placement)
- [x] Settings window & local-first atomic TOML/JSON persistence

## Phase 2 — Native Windows Integration (Completed)
- [x] `aura-windows` crate with DWM Acrylic/Mica backdrop & corner preference
- [x] Native `SetWindowRgn` click-through outside active pill/dock hit regions + `WS_EX_TOOLWINDOW` (hidden from Alt+Tab/Taskbar)
- [x] Multi-monitor enumeration (`EnumDisplayMonitors`) & cursor-monitor detection
- [x] Mode B Replacement Dock via Windows AppBar API (`SHAppBarMessage`) with RAII cleanup
- [x] Global hotkey registration (`RegisterHotKey`) with conflict detection (6 default shortcuts)
- [x] Frameless Island dragging, edge/corner snapping, multi-monitor restore, and saved position
- [x] Atomic JSON settings with backward-compatible TOML loading
- [x] 50-scenario edge-case audit for applicable desktop/IPC/settings risks
- [x] Office starter catalog: 200 features staged across 20 work domains
- [x] Fullscreen app auto-hide (`SHQueryUserNotificationState`) + Windows Reduced Motion sync
- [x] Local Named Pipe IPC server & `aura-ctl` CLI (`\\.\pipe\AuraDesktop_IPC_v1`)

## Phase 3 — Media & Synchronized Lyrics
- [ ] `aura-media` (Windows GSMTC session detection, playback controls, artwork, timeline)
- [ ] `aura-lyrics` (LRC parser, timestamp sync, offset adjustment, local cache, import)

## Phase 4 — Productivity
- [ ] `aura-clipboard` (independent clipboard history, sensitive-content guard, search, pinning)
- [ ] `aura-notes` (local-first Markdown quick notes)
- [ ] `aura-reminders` (offline reminders, recurrence, Windows Toast notifications)
- [ ] `aura-file-manager` (floating File Drop Zone with safe non-destructive storage)

## Phase 5 — Widgets & AI Quick Access
- [ ] `aura-widgets` (modular quick settings & event-driven system monitors)
- [ ] `aura-ai-launcher` (configurable ChatGPT/Claude/Gemini/local AI launcher)

## Phase 6 — Polish & Optimization
- [ ] Spring physics tuning, accessibility audit, crash recovery watchdog
- [ ] Hardware profiling & memory/CPU benchmark report
- [ ] Windows MSIX / WiX installer & CI automated tests
