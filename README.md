# AURELIS

A premium, local-first Windows desktop music player built with **Tauri 2**, **Rust**, **HTML**, **CSS**, and **vanilla JavaScript**.

> **Current status:** Milestone 0 — Repository & Tauri Foundation (minimal startup shell; library, database, and audio playback are not yet implemented).

## Prerequisites (Windows 10 22H2 / Windows 11)

- **Rust stable toolchain** with the `x86_64-pc-windows-msvc` target (`https://rustup.rs`)
- **Microsoft C++ Build Tools** (Visual Studio 2022+ with *Desktop development with C++* and Windows SDK)
- **Microsoft Edge WebView2 Runtime** (preinstalled on Windows 11 and most Windows 10 22H2 systems)
- **Optional:** `cargo-tauri` (`cargo install tauri-cli --version "^2.0"`) for building Windows installers

No Node.js or npm runtime is required.

## Quick Start (Git Clone or GitHub ZIP)

1. Extract the repository (or clone it) into any writable folder.
2. Check prerequisites:
   ```powershell
   .\scripts\doctor.ps1
   ```
3. If needed, install/verify the MSVC Rust target:
   ```powershell
   .\scripts\setup.ps1
   ```
4. Run the application in development mode:
   ```powershell
   .\scripts\dev.ps1
   ```
5. Run formatting, linting, tests, and a release build:
   ```powershell
   .\scripts\build.ps1
   ```

> **Note:** Downloading the repository ZIP from GitHub provides source code, not a prebuilt installer. Prebuilt Windows installers will be published via GitHub Releases in a later milestone.

## Documentation

- [Product Requirements](docs/product-requirements.md)
- [Design System](docs/design.md)
- [Technical Architecture](docs/architecture.md)
- [AI Agent Instructions](docs/ai-agent.md)
