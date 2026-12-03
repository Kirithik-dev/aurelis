# AURELIS

**A private, local-first music player for Windows.**

AURELIS is a desktop music player for people who keep and manage their own music collection. Your library stays on your computer: no streaming account, cloud library, or telemetry.

## Download AURELIS v1.0.0

**[Download AURELIS v1.0.0 for Windows (64-bit)](https://github.com/Kirithik-dev/aurelis/releases/latest/download/AURELIS_1.0.0_x64-setup.exe)**

The download is the Windows installer **.exe itself**. No ZIP extraction is required.

1. Download `AURELIS_1.0.0_x64-setup.exe`.
2. Double-click the installer and follow the setup.
3. Launch AURELIS from the Desktop or Start Menu shortcut.

AURELIS installs for the current Windows user and normally does not require administrator elevation.

**Platform:** Windows 10 / Windows 11, x64. Microsoft Edge WebView2 Runtime is required.

## Features

- **Local music library:** Import individual audio files or scan folders; read metadata and embedded artwork.
- **Non-destructive library management:** Removing a track from AURELIS removes its library entry, not your original music file.
- **Custom and smart playlists:** Create playlists, customize covers, reorder tracks, and use dynamic Most Played and Favorites views.
- **Audio controls:** Native Rust playback engine, 10-band equalizer, bass boost, preamp, limiter, and visualizers.
- **Keyboard controls:** Windows media keys and configurable global playback shortcuts.
- **Local-first storage:** Library, settings, artwork cache, and logs are stored on your computer.

## Your music and app data

AURELIS is designed to leave original music files untouched.

- **Remove a track:** Removes its AURELIS library record; the original audio file stays where it is.
- **Delete AURELIS Data:** Clears AURELIS-owned settings, database, cached artwork, and logs. The application remains installed. Original music files are not deleted.
- **Uninstall AURELIS:** Use **Windows Settings → Apps → Installed apps → AURELIS** or the AURELIS entry in the Start Menu. This removes the installed application; it does not delete your original music collection.

## Technology

- **Desktop/backend:** Tauri 2 and Rust
- **Frontend:** Vanilla HTML, CSS, and JavaScript ES modules
- **Database:** SQLite
- **Audio:** Symphonia, CPAL, and related Rust audio components
- **Windows installer:** NSIS, per-user installation

## Troubleshooting

- **Logs:** `%LOCALAPPDATA%\AURELIS\logs\aurelis.log`
- **WebView2:** Install the Microsoft Edge WebView2 Runtime if the application does not launch.
- **Developer environment checks:** Run `.`scripts\doctor.ps1` in PowerShell.

## Build from source (Windows)

### Prerequisites

- Windows 10/11 x64
- Visual Studio C++ Build Tools (MSVC)
- Rust stable with `rustfmt` and `clippy`
- Node.js 22 or later

### Commands

```powershell
# Run the development application
.\scripts\dev.ps1

# Run validation and build the NSIS installer
.\scripts\build.ps1
```

Build outputs:

- Application: `src-tauri\target\release\aurelis.exe`
- Installer: `src-tauri\target\release\bundle\nsis\AURELIS_1.0.0_x64-setup.exe`

### Verification

```powershell
node --experimental-vm-modules scripts/frontend-checks.mjs
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

## Project layout

```text
aurelis/
├── .github/workflows/       # Windows CI and release build
├── frontend/                # HTML, CSS, JavaScript, and assets
├── scripts/                 # PowerShell development/build scripts
└── src-tauri/               # Rust backend, Tauri configuration, icons
```

## Releases

Published versions and direct Windows installer downloads are listed on the [GitHub Releases page](https://github.com/Kirithik-dev/aurelis/releases).
