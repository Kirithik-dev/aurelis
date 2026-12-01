# AURELIS

**Private, local-first desktop music player for Windows.**

Built with **Tauri 2**, **Rust**, **SQLite**, and **vanilla HTML/CSS/JavaScript**, AURELIS is designed for listeners who own their music library and want a calm, responsive, cinema-grade desktop player with zero cloud lock-in.

---

## Key Features

- **Native Rust Audio Engine**: Gap-free local MP3/WAV decoding, 10-band equalizer, bass boost, preamp, soft limiter, and real-time waveform/spectrum visualizer.
- **Non-Destructive Library Management**: Import local folders or individual audio files with automatic metadata & embedded artwork extraction. Removing a track from AURELIS **never** deletes or modifies your original audio files on disk.
- **Custom & Smart Playlists**: Create custom playlists with custom cover artwork, drag-and-drop reordering, and dynamic *Most Played* tracking.
- **Global Keyboard Controls**: System-wide media key & custom shortcut support for Play/Pause, Next, Previous, Volume Up/Down, and Mute.
- **First-Launch & Complete Reset Lifecycle**: Personalized local listener identity, fluted-glass startup experience, and a safe *Delete AURELIS* flow that clears AURELIS-managed data and exits cleanly while preserving your music files.

---

## Windows Installation & Running

### Build from Source

**Prerequisites:**
- Windows 10 / 11 (x64) with Microsoft Edge WebView2 Runtime
- [Rust](https://rustup.rs/) (stable toolchain)
- [Node.js](https://nodejs.org/) (for `@tauri-apps/cli` bundling)

**Development Run:**
```powershell
npx @tauri-apps/cli dev
```

**Production Release & NSIS Installer Build:**
```powershell
npx @tauri-apps/cli build --bundles nsis
```
The compiled executable and NSIS installer are generated under `src-tauri/target/release/bundle/nsis/`.

---

## First-Launch, Library & Reset Lifecycle

1. **First Launch**: AURELIS detects that no listener profile exists and presents the welcome screen (*"What shall we call you?"*). Enter your name and press **Enter** or click **Begin Listening** to open your empty dashboard.
2. **Importing Music**: Open **Your Library** → **Add Music** to select local folders or audio files. AURELIS indexes metadata into `%LOCALAPPDATA%\AURELIS\data\library.db` and caches artwork in `%LOCALAPPDATA%\AURELIS\cache\artwork`.
3. **Safe Track Removal**: Removing a track from **Your Library** or **Home** deletes only the AURELIS database entry—your original audio files remain untouched.
4. **Delete AURELIS**: In **Settings → Application & Identity → Uninstall AURELIS**, clicking **Delete AURELIS** clears AURELIS-managed database tables, settings, artwork cache, and logs, then exits the application cleanly. Your original music folders and files are never touched.

---

## Automated Verification

Run the Rust formatting, lint, and unit/integration test suite:

```powershell
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```
