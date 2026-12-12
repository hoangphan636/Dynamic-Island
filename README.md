<div align="center">

<img src="crates/aura-ui/assets/aura-logo.png" alt="AURA Desktop Logo" width="96" />

# ✨ AURA Desktop

### Native Windows Dynamic Island & Glass Dock — Built with Rust & Slint

*Fluid, glanceable ambient controls and a macOS-inspired floating dock for Windows 10/11 — zero Electron, zero bloat, 100% native performance.*

[![GitHub Stars](https://img.shields.io/github/stars/hoangphan636/Dynamic-Island?style=for-the-badge&logo=github&color=F59E0B)](https://github.com/hoangphan636/Dynamic-Island/stargazers)
[![GitHub Forks](https://img.shields.io/github/forks/hoangphan636/Dynamic-Island?style=for-the-badge&logo=github&color=6366F1)](https://github.com/hoangphan636/Dynamic-Island/network/members)
[![Last Commit](https://img.shields.io/github/last-commit/hoangphan636/Dynamic-Island?style=for-the-badge&color=10B981)](https://github.com/hoangphan636/Dynamic-Island/commits/main)
[![Rust](https://img.shields.io/badge/Rust-2024%20Edition-000000?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Slint](https://img.shields.io/badge/UI-Slint%201.19-2379F4?style=for-the-badge)](https://slint.dev/)
[![Platform](https://img.shields.io/badge/Windows-10%20%2F%2011-0078D6?style=for-the-badge&logo=windows&logoColor=white)](#download)
[![License: MIT](https://img.shields.io/badge/License-MIT-22C55E?style=for-the-badge)](LICENSE)

<br />

<p align="center">
  <a href="#-download"><strong>⬇️ Download .exe</strong></a> ·
  <a href="#-live-demo"><strong>🎬 Live Demo</strong></a> ·
  <a href="#-why-aura-desktop"><strong>⚡ Why AURA?</strong></a> ·
  <a href="#-features"><strong>✨ Features</strong></a> ·
  <a href="#-build-from-source"><strong>🛠️ Build</strong></a> ·
  <a href="docs/ROADMAP.md"><strong>🗺️ Roadmap</strong></a>
</p>

<br />

### ⬇️ [Download `aura-desktop.exe` (Windows x64 Portable — ~16 MB)](./target/release/aura-desktop.exe)

*No installer · No Electron · No telemetry · Double-click and run*

<br />

<img src="docs/assets/aura-showcase.jpg" alt="AURA Desktop Showcase" width="100%" />

</div>

---

## 🎬 Live Demo

<div align="center">

<img src="docs/assets/aura-demo.gif" alt="AURA Desktop Dynamic Island Live Demo" width="828" />

*Real-time capture of the native Rust + Slint Dynamic Island overlay running on Windows*

</div>

---

## ⚡ Why AURA Desktop?

Most desktop widgets ship an entire Chromium browser just to draw a pill on your screen. **AURA Desktop** is engineered from the ground up in **Rust + Slint + native Win32 APIs**.

| | ✨ AURA Desktop | Typical Electron Widgets |
| :--- | :---: | :---: |
| **Runtime** | **Native Rust + Slint** | Bundled Chromium + Node.js |
| **Distribution** | **Single portable `.exe` (~16 MB)** | 150–300+ MB installer |
| **Windows Integration** | **Direct Win32 / WinRT APIs** | Heavy JS bridge wrappers |
| **Privacy & Telemetry** | **100% Local-First (Zero telemetry)** | Often phones home |
| **Config Safety** | **Atomic write-and-swap JSON + TOML** | Unprotected flat files |
| **Automation** | **Built-in `aura-ctl` CLI** | Rarely included |

---

## ✨ Features

- **🏝️ Dynamic Island Overlay** — Floating translucent glass pill with **Idle**, **Hover**, **Expanded**, and **Notification** states, priority notification queue, smooth transitions, and reduced-motion accessibility.
- **🧲 Movable & Multi-Monitor Edge Snapping** — Drag the frameless overlay across any display; snaps cleanly to work-area edges and remembers its last position.
- **🪟 macOS-Inspired Glass Dock** — Floating translucent dock with hover magnification, crisp tooltips, separators, and shell-free native app launching above the Windows Taskbar (Mode A Companion).
- **🎵 Native Windows Media, Audio & System Controls** — Direct Win32/WinRT integration for media playback, audio endpoints, power/system telemetry, system tray menu, single-instance mutex guard, and graceful shutdown.
- **🛡️ Local-First Atomic Settings** — Validated JSON config at `%APPDATA%\AuraDesktop\config\settings.json` with atomic write-and-swap, TOML migration, JSON/TOML import & export, and corrupt-file recovery.
- **⌨️ Scriptable Companion CLI (`aura-ctl`)** — Control and inspect AURA Desktop from terminals, scripts, or hotkeys.

---

## ⬇️ Download & Quick Start (30 Seconds)

1. **Download** [`target/release/aura-desktop.exe`](./target/release/aura-desktop.exe) directly from this repository.
2. **Run** `aura-desktop.exe` (double-click or run `.\aura-desktop.exe` in PowerShell).
   > **Note on Windows SmartScreen:** Because this open-source binary is currently unsigned, Windows may show a SmartScreen prompt on first launch. Click **More info → Run anyway**, or build directly from source below.
3. **Control** via the **Windows System Tray** icon or drag the Dynamic Island to your preferred screen edge.

---

## 🏗️ Workspace Architecture

<details>
<summary><strong>Click to expand the 5-crate Rust workspace layout</strong></summary>

```text
crates/
├── aura-core       # Core domain models, state machines, notification queue
├── aura-settings   # Atomic JSON/TOML configuration, validation & migration
├── aura-windows    # Native Win32/WinRT bindings (media, audio, DWM, shell, tray)
├── aura-ui         # Slint glassmorphic UI components (Dynamic Island & Dock)
└── aura-app        # Application runtime, lifecycle & binaries (aura-desktop, aura-ctl)
```

</details>

---

## 🛠️ Build from Source

<details>
<summary><strong>Prerequisites & Cargo commands (Windows 10/11 + Rust Edition 2024)</strong></summary>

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

</details>

---

## 📚 Documentation & Roadmap

- [Architecture & Design](docs/ARCHITECTURE.md)
- [Design System](docs/DESIGN_SYSTEM.md)
- [Development Roadmap](docs/ROADMAP.md)
- [Edge-Case Audit](docs/EDGE_CASE_AUDIT.md)

---

## 🤝 Contributing & Support

If **AURA Desktop** makes your Windows setup cleaner and faster:

- ⭐ **Star this repository** to help others discover it and follow upcoming releases!
- 🐛 **Open an Issue** for bug reports or feature ideas.
- 🔧 **Submit a Pull Request** — contributions in Rust, Slint UI, and Win32 integration are always welcome.

<div align="center">

Released under the **MIT License** · Made with ❤️ in Rust & Slint

</div>
