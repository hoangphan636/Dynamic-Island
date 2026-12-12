<div align="center">

<img src="crates/aura-ui/assets/aura-logo.png" alt="AURA Desktop Logo" width="88" />

# ✨ AURA Desktop

**A native Windows Dynamic Island & macOS-inspired Glass Dock — crafted in Rust and Slint.**

[![Rust](https://img.shields.io/badge/Rust-2024%20Edition-000000?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Slint](https://img.shields.io/badge/UI-Slint%201.19-2379F4?style=for-the-badge)](https://slint.dev/)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%2F11-0078D6?style=for-the-badge&logo=windows&logoColor=white)](#download)
[![License: MIT](https://img.shields.io/badge/License-MIT-22C55E?style=for-the-badge)](LICENSE)

<br />

### ⬇️ [Download `aura-desktop.exe` (Windows x64 Release — ~16 MB)](./target/release/aura-desktop.exe)

*Zero installer required · Single portable native executable · Built with LTO & stripped symbols*

<br />

<img src="docs/assets/aura-showcase.jpg" alt="AURA Desktop Showcase" width="100%" />

</div>

---

## Live Demo

<div align="center">

<img src="docs/assets/aura-demo.gif" alt="AURA Desktop Dynamic Island Live Demo" width="828" />

*Hovering and interacting with the native Rust + Slint Dynamic Island overlay on Windows*

</div>

---

## Why AURA Desktop?

AURA Desktop brings fluid, glanceable ambient controls and a translucent floating dock to Windows without Electron overhead. Built directly on **Rust**, **Slint**, and native **Win32 APIs**, it stays lightweight, responsive, and local-first.

### Key Highlights

| Feature | What It Does |
| :--- | :--- |
| **Dynamic Island** | Floating top-center translucent glass pill with **Idle**, **Hover**, **Expanded**, and **Notification** states, priority notification queueing, smooth transitions, and reduced-motion support. |
| **Movable & Edge-Snapping** | Drag the frameless overlay across single or multi-monitor setups; automatically snaps to work-area edges and restores its last saved position. |
| **Glass Dock** | macOS-inspired floating dock with hover magnification, tooltips, separators, and shell-free native app launching positioned cleanly above the Windows Taskbar (Mode A Companion). |
| **Native Windows Integration** | Direct Win32 integration for media controls, audio endpoints, power/system telemetry, system tray menu, single-instance mutex guard, and graceful shutdown. |
| **Local-First Atomic Settings** | Validated JSON persistence at `%APPDATA%\AuraDesktop\config\settings.json` with atomic write-and-swap, TOML migration compatibility, JSON/TOML import & export, and corrupt-file resilience. |
| **Companion CLI (`aura-ctl`)** | Scriptable control binary alongside `aura-desktop` for automation and diagnostics. |

---

## Download

Get the pre-built Windows release executable directly from this repository:

- **Direct Download:** [`target/release/aura-desktop.exe`](./target/release/aura-desktop.exe)

### Quick Run
1. Download [`aura-desktop.exe`](./target/release/aura-desktop.exe).
2. Double-click to launch (or run `.\target\release\aura-desktop.exe` in PowerShell).
3. Access quick actions and exit controls from the **Windows System Tray** icon.

---

## Workspace Architecture

AURA Desktop is organized as a modular 5-crate Rust workspace:

```text
crates/
├── aura-core       # Core domain models, state machines, notification queue
├── aura-settings   # Atomic JSON/TOML configuration, validation & migration
├── aura-windows    # Native Win32/WinRT bindings (media, audio, DWM, shell, tray)
├── aura-ui         # Slint glassmorphic UI components (Dynamic Island & Dock)
└── aura-app        # Application runtime, lifecycle & binaries (aura-desktop, aura-ctl)
```

---

## Build from Source

### Prerequisites
- **Windows 10 / 11** (x64)
- **Rust toolchain** (Edition 2024 compatible)

### Commands

```powershell
# Type-check the entire workspace
cargo check --workspace

# Run unit & integration tests
cargo test --workspace

# Run in development mode
cargo run -p aura-app

# Run headless initialization smoke test
cargo run -p aura-app -- --smoke-test

# Build optimized release binary -> target\release\aura-desktop.exe
cargo build --release -p aura-app
```

---

## Documentation

- [Architecture & Design](docs/ARCHITECTURE.md)
- [Design System](docs/DESIGN_SYSTEM.md)
- [Development Roadmap](docs/ROADMAP.md)
- [Edge-Case Audit](docs/EDGE_CASE_AUDIT.md)

---

## License

Released under the **MIT License**.
