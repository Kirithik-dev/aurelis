# AURELIS

**Private, local-first desktop music player for Windows.**

AURELIS is built for listeners who own their local music library and want a calm, responsive, cinema-grade desktop player with zero cloud accounts, zero telemetry, and strict protection for original audio files.

---

## Supported Platforms

- **Windows 10 / Windows 11 (x64)** with Microsoft Edge WebView2 Runtime.

---

## Current Features

- **Native Rust Audio Engine**: Gap-free local audio decoding (`symphonia` + `cpal` + `ringbuf`), 10-band equalizer, bass boost, preamp, soft limiter, and real-time waveform/spectrum visualizer.
- **Non-Destructive Library Management**: Import local folders or individual audio files with automatic metadata (`lofty`) and embedded artwork extraction. Removing a track from AURELIS removes only the database record—your original audio files remain untouched on disk.
- **Custom & Smart Playlists**: Custom playlists with custom cover artwork, drag-and-drop ordering, Favorites, Search, and dynamic *Most Played* tracking.
- **Global Keyboard Controls**: System-wide Windows media keys and configurable playback shortcuts for Play/Pause, Next, Previous, Volume Up/Down, and Mute.
- **First-Launch & Complete Reset Lifecycle**: Local listener identity onboarding stored in SQLite, fluted-glass startup screen, and an in-app **Delete AURELIS** data-reset option that clears AURELIS-owned state and exits cleanly without touching your music files.

---

## Technology Stack

- **Desktop Shell & Backend**: Tauri 2, Rust (`rusqlite` with bundled SQLite WAL mode, `cpal`, `symphonia`, `lofty`, `notify`, `windows-sys`)
- **Frontend**: Vanilla HTML, CSS, and ES-module JavaScript (no React, Electron, or Node.js runtime)
- **Windows Packaging**: NSIS per-user installer (`currentUser` mode)

---

## Installing AURELIS (NSIS Installer)

1. Obtain `AURELIS_0.1.0_x64-setup.exe` from the Windows Release Build workflow artifact or build it from source (see below).
2. Run `AURELIS_0.1.0_x64-setup.exe`. It installs in per-user mode without requiring administrator elevation.
3. Launch AURELIS from the **Desktop** or **Start Menu** shortcut.

### Ordinary Uninstallation vs. In-App "Delete AURELIS"

- **Ordinary Windows Uninstall** (Settings → Apps → Installed Apps → AURELIS): Removes the installed AURELIS program binaries and shortcuts. Your original music files are never touched.
- **In-App Delete AURELIS** (Settings → Application & Identity → Uninstall AURELIS → Delete AURELIS): Closes SQLite connections, deletes AURELIS-owned application data (`%LOCALAPPDATA%\AURELIS` database, settings, cached artwork, and logs), and exits the application while leaving the program installed and leaving all original music files untouched. On next launch, AURELIS starts as a fresh installation.

---

## Troubleshooting & Diagnostics

- **Diagnostic Logs**: Runtime logs are written to `%LOCALAPPDATA%\AURELIS\logs\aurelis.log`.
- **WebView2 Missing**: Ensure Microsoft Edge WebView2 Runtime is installed on Windows 10/11.
- **Build Errors on Windows**: Run `.\scripts\doctor.ps1` to verify Rust, MSVC build tools, and WebView2 prerequisites.

---

## Developer Setup & Build Instructions

### Prerequisites

- Windows 10 / 11 (x64) with Visual Studio C++ Build Tools (MSVC)
- [Rust](https://rustup.rs/) (`stable`, matching `rust-toolchain.toml`, with `rustfmt` and `clippy`)
- [Node.js](https://nodejs.org/) (v22+ recommended, for `@tauri-apps/cli` bundling and frontend checks)

### Development & Build Commands

```powershell
# Run Tauri development window
.\scripts\dev.ps1

# Run full validation and build the NSIS release installer
.\scripts\build.ps1
```

Build outputs:
- **Release Application Binary**: `src-tauri\target\release\aurelis.exe`
- **NSIS Installer**: `src-tauri\target\release\bundle\nsis\AURELIS_0.1.0_x64-setup.exe`

### Automated Verification Commands

```powershell
# Frontend syntax & regression checks
node --experimental-vm-modules scripts/frontend-checks.mjs

# Rust formatting, lint, and test suite
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

---

## Repository Structure

```text
aurelis/
├── .github/workflows/       # Windows CI & manual NSIS release workflows
├── frontend/                # Vanilla HTML, CSS, ES-module JS & local fonts
├── scripts/                 # PowerShell dev/build/doctor & frontend check scripts
└── src-tauri/               # Rust backend, Tauri 2 config, icons & SQLite migrations
```

---

## Known Limitations

- Windows-only distribution (`x86_64-pc-windows-msvc`).
- Physical installer execution, Desktop/Start Menu shortcut launching, and live hardware media-key verification must be performed on a Windows desktop session outside headless CI.
