# AURELIS — Technical Architecture

**Status:** Proposed architecture for implementation planning  
**Version:** 1.1  
**Platform:** Windows 10 (version 22H2) and Windows 11 desktop  
**Application model:** Tauri 2 + Rust backend + HTML/CSS/vanilla JavaScript frontend  
**Primary goal:** Fast, reliable, local-first music playback with a small runtime footprint

---

## 1. Architecture goals

The architecture must support the approved `design.md` while keeping the application:

1. **Fast:** quick startup, responsive search, low idle CPU usage, and no UI blocking during scans or imports.
2. **Local-first:** music files remain on the user's computer; no account or cloud service is required for core playback.
3. **Safe:** never modify or delete original music files as part of normal library operations.
4. **Portable as source:** the complete source project can be cloned from GitHub or downloaded as a ZIP, extracted, built, and run on another supported Windows computer.
5. **Modular:** playback, library, metadata, search, playlists, and UI can be developed and tested independently.
6. **Maintainable:** clear boundaries, typed data contracts, explicit errors, migrations, and automated tests.
7. **Efficient:** avoid unnecessary background services, duplicated file reads, large frontend frameworks, and premature abstractions.

## 2. Technology decisions

| Area | Selected technology | Responsibility |
|---|---|---|
| Desktop shell | Tauri 2 | Native window, application lifecycle, packaging, secure webview bridge |
| Core/backend | Rust, stable toolchain | Application logic, filesystem work, database, playback coordination |
| Frontend | HTML, CSS, vanilla JavaScript | Interface and user interaction |
| Frontend runtime | WebView2 | Render the frontend on Windows |
| Database | SQLite through `rusqlite` | Library index, playlists, settings, playback history, user overrides |
| Audio output | `cpal` | Access the Windows audio output stream |
| Audio decoding | `symphonia` | Decode supported local audio formats |
| Metadata | `lofty` | Read audio tags and embedded artwork |
| File watching | `notify` | Watch only folders explicitly selected by the user |
| Directory traversal | `walkdir` | Controlled library folder scans |
| Serialization | `serde` / `serde_json` | Typed command and event payloads |
| Logging | `tracing` | Structured diagnostic logs |
| IDs | `uuid` | Stable internal IDs for library entities |
| Errors | `thiserror` and `anyhow` | Typed domain errors and application error context |

**Dependency policy:** use stable, maintained crate releases compatible with the selected Rust toolchain. Pin the resolved dependency graph in `Cargo.lock`. Before committing to the audio crates, build a small Windows proof of concept to verify the required formats, seeking, device changes, and playback stability. Do not claim format or enhancement support until tested.

**No React, Electron, Node.js runtime, cloud backend, or mandatory online account.** The frontend is static HTML/CSS/JavaScript. Rust and Tauri build tooling are sufficient for the application build; no Node package manager is required.

## 3. High-level system

```mermaid
flowchart TB
    User[User]
    UI[HTML / CSS / Vanilla JS]
    Bridge[Tauri command and event bridge]
    App[Application services in Rust]
    Library[Library and import service]
    Search[Search service]
    Playlist[Playlist service]
    Playback[Playback coordinator]
    Audio[Audio engine]
    DB[(SQLite database)]
    FS[Local music folders]
    Watcher[Folder watcher]
    Metadata[Metadata and artwork reader]

    User --> UI
    UI <--> Bridge
    Bridge <--> App
    App --> Library
    App --> Search
    App --> Playlist
    App --> Playback
    Library <--> DB
    Search <--> DB
    Playlist <--> DB
    Playback <--> Audio
    Library --> FS
    Library --> Metadata
    Watcher --> Library
    Metadata --> FS
    Audio --> FS
```

The frontend never accesses the database or arbitrary filesystem paths directly. It requests operations through a narrow Tauri API. Rust validates requests, performs work, and returns structured results.

## 4. Repository structure

Keep the repository self-contained and suitable for GitHub's **Download ZIP** workflow.

```text
aurelis/
├── README.md
├── LICENSE
├── .gitignore
├── .gitattributes
├── rust-toolchain.toml
├── docs/
│   ├── product-requirements.md
│   ├── design.md
│   ├── architecture.md
│   └── ai-agent.md
├── frontend/
│   ├── index.html
│   ├── styles/
│   │   ├── tokens.css
│   │   ├── base.css
│   │   ├── layout.css
│   │   └── components/
│   ├── src/
│   │   ├── app.js
│   │   ├── router.js
│   │   ├── state/
│   │   ├── services/
│   │   ├── components/
│   │   └── views/
│   └── assets/
│       ├── icons/
│       ├── fonts/
│       └── logo/
├── src-tauri/
│   ├── Cargo.toml
│   ├── Cargo.lock
│   ├── build.rs
│   ├── tauri.conf.json
│   ├── capabilities/
│   ├── icons/
│   └── src/
│       ├── main.rs
│       ├── lib.rs
│       ├── app.rs
│       ├── commands/
│       ├── events/
│       ├── domain/
│       ├── services/
│       ├── database/
│       ├── library/
│       ├── metadata/
│       ├── search/
│       ├── playlists/
│       ├── playback/
│       ├── audio/
│       ├── filesystem/
│       ├── settings/
│       └── errors/
├── scripts/
│   ├── setup.ps1
│   ├── dev.ps1
│   ├── build.ps1
│   └── doctor.ps1
└── tests/
    ├── fixtures/
    └── architecture/
```

The exact module names may evolve, but the boundaries must remain. Do not place the entire backend in `main.rs` or the entire frontend in one JavaScript file.

### Repository rules

- Commit `Cargo.lock` for reproducible application builds.
- Include source code, required static assets, scripts, documentation, and test fixtures that are safe to redistribute.
- Do not commit personal music, personal playlists, database files, logs, caches, API keys, tokens, or machine-specific paths.
- Do not require Git submodules for essential application code or assets.
- Bundle fonts and logo assets only when their licences permit redistribution. Include licence notices where required.
- Use relative paths within the repository; never assume the project is located at a particular drive or username.
- Keep generated build output such as `target/` and installer output out of Git.

## 5. Backend architecture

Use a layered Rust backend. Each layer has one job and communicates through explicit types.

### 5.1 Tauri command layer

Location: `src-tauri/src/commands/`

Commands are the frontend-facing API. They should:

- Validate input and enforce limits.
- Call application services rather than contain business logic.
- Return serializable result types.
- Return actionable errors without exposing internal paths or stack traces unnecessarily.
- Avoid long-running work on the UI thread.
- Never expose unrestricted filesystem or shell access to the frontend.

Example command groups:

- `library_commands`
- `import_commands`
- `search_commands`
- `playlist_commands`
- `playback_commands`
- `queue_commands`
- `settings_commands`
- `system_commands`

### 5.2 Application services

Location: `src-tauri/src/services/`

Services coordinate use cases such as importing a folder, creating a playlist, or starting playback. They are the boundary between commands and domain modules.

Examples:

- `LibraryService`
- `ImportService`
- `SearchService`
- `PlaylistService`
- `PlaybackService`
- `SettingsService`

Services should receive dependencies through application state rather than creating new database connections, audio engines, or watchers for every request.

### 5.3 Domain layer

Location: `src-tauri/src/domain/`

Define the core data types independently of Tauri and the frontend:

- `Track`
- `Artist` and `Album` metadata where available
- `Playlist` and `PlaylistRule`
- `QueueEntry`
- `LibraryFolder`
- `PlaybackState`
- `ImportCandidate`
- `UserTrackOverride`
- `AppSettings`

Keep domain types free of UI-specific details. Use stable internal IDs rather than relying on song titles or file names as identifiers.

### 5.4 Infrastructure layer

Database, filesystem, metadata, watcher, and audio modules implement the interfaces required by services. Keep platform-specific code isolated so it can be tested and replaced without rewriting the product logic.

## 6. Frontend architecture

Use a small, modular vanilla JavaScript application.

### 6.1 Frontend responsibilities

- Render pages, panels, lists, menus, and player controls.
- Maintain transient UI state such as open panels, selected rows, current view, and drag state.
- Call typed wrapper functions for Tauri commands.
- Subscribe to backend events and update the interface.
- Never implement database access, audio decoding, or library scanning in the browser.

### 6.2 Suggested frontend modules

| Module | Responsibility |
|---|---|
| `app.js` | Bootstrap application and global error handling |
| `router.js` | Switch between Home, Library, Playlists, Recently Played, and Settings |
| `services/tauri.js` | Centralised command invocation and event subscription |
| `state/` | Shared UI state and selectors |
| `components/` | Reusable controls, rows, cards, dialogs, dock, playback bar |
| `views/` | Page-level rendering and event wiring |
| `styles/tokens.css` | Approved design tokens from `design.md` |

Keep the UI state separate from persisted application data. The database is the source of truth for the library and playlists; the frontend holds only the state needed to render the current session.

### 6.3 Frontend performance

- Render large library lists in batches or with virtual scrolling when necessary.
- Debounce search input and cancel or ignore stale search results.
- Do not reload the entire library after every small change; update only affected views.
- Keep artwork thumbnails cached and request appropriately sized images.
- Avoid expensive DOM rebuilds during playback progress updates.
- Update the progress display at a sensible visual rate; do not send a backend event for every audio sample.
- Use CSS transitions sparingly and honour reduced-motion preferences.

## 7. Tauri bridge and security

### 7.1 Command contract

All frontend/backend communication uses named Tauri commands with serializable request and response types.

Example contract (illustrative):

```text
library_list_tracks
  request: { query?, sort?, limit?, offset? }
  response: { tracks: TrackSummary[], total: number }

playback_play_track
  request: { track_id: UUID }
  response: PlaybackState

import_preview_paths
  request: { paths: string[] }
  response: { candidates: ImportCandidate[] }

import_confirm
  request: { candidate_ids: UUID[] }
  response: { imported_count: number, skipped_count: number }
```

These are API design examples, not a requirement to expose raw filesystem operations to arbitrary frontend input. Validate paths and permissions in Rust.

### 7.2 Events

Use events for asynchronous changes that the frontend needs to display:

- `playback://state-changed`
- `playback://position`
- `library://scan-progress`
- `library://scan-completed`
- `import://progress`
- `import://review-required`
- `queue://changed`
- `system://audio-device-changed`

Events should carry compact payloads. Do not emit high-frequency events unnecessarily. Playback position can be polled at a modest interval or emitted at a UI-friendly rate.

### 7.3 Tauri permissions

- Use a restrictive Tauri capability configuration.
- Grant only the APIs required by the application.
- Keep the frontend local; do not load remote webpages as application UI.
- Do not enable shell, arbitrary command execution, or unrestricted filesystem access for the frontend.
- Validate every command argument in Rust.
- Do not store credentials because core playback does not require them.
- Keep any future cloud integration disabled until the user explicitly enables and configures it.

## 8. Database design

Use SQLite as the durable index and application state store. Store the database under the Windows per-user application data directory, not in the Git repository.

Suggested location:

```text
%LOCALAPPDATA%\AURELIS\data\library.db
%LOCALAPPDATA%\AURELIS\cache\artwork\
%LOCALAPPDATA%\AURELIS\logs\
```

### 8.1 Initial tables

| Table | Purpose |
|---|---|
| `tracks` | Track ID, source path, duration, file size, timestamps, technical metadata |
| `track_metadata` | Read metadata such as title, artist, album, track number, codec |
| `track_overrides` | User-edited title, artist, album, artwork reference |
| `artwork_cache` | Content hash, cached file path, dimensions, creation timestamp |
| `library_folders` | Folders explicitly selected for scanning or monitoring |
| `playlists` | Playlist identity, name, artwork mode, creation/update times |
| `playlist_tracks` | Ordered playlist membership |
| `smart_playlist_rules` | Local smart-playlist criteria (field, operator, value, sort, limit) |
| `playback_history` | Playback events and last-played information |
| `play_counts` | Aggregated play counts and related statistics |
| `playback_state` | Persisted last active track ID, position_ms, volume, muted, shuffle/repeat modes |
| `queue_entries` | Optional persisted queue ordering and source context |
| `dashboard_layout` | Home dashboard section ordering and visibility preferences |
| `eq_profiles` | Custom equalizer profiles and band gains (staged with Equalizer DSP) |
| `app_settings` | Versioned settings stored as typed or validated values |
| `schema_migrations` | Applied database migration versions |

Note: No `favorites` table is required for version 1. Use foreign keys and indexes for common lookup paths. Add indexes for track title, artist, album, source path, playlist membership/order, and playback history as query patterns justify.

### 8.2 Database operating rules

- Enable foreign-key enforcement.
- Use WAL mode where appropriate for responsive concurrent reads and writes.
- Keep transactions short.
- Use prepared statements.
- Perform schema changes through numbered migrations.
- Never store the audio file itself in SQLite.
- Store artwork as files in the app's cache/data directory; store references and metadata in SQLite.
- Make imports idempotent where possible.
- Handle database upgrades without silently discarding the user's library.

The database is a library index, not the owner of the user's music. If the database is rebuilt, the original audio files remain untouched and can be rescanned.

## 9. Music library and import pipeline

### 9.1 Import flow

```mermaid
flowchart TD
    A[User selects files or folder] --> B[Validate paths and file types]
    B --> C[Read basic file information]
    C --> D[Read tags and embedded artwork]
    D --> E[Build import candidates]
    E --> F[Check possible duplicates]
    F --> G[Show review screen]
    G --> H{User confirms?}
    H -- No --> I[Discard candidates]
    H -- Yes --> J[Store library records and artwork cache]
    J --> K[Refresh affected views]
```

The user must review and confirm the import before tracks are added to the library.

### 9.2 File safety

- Read original files; do not write tags or artwork back to them.
- Never move or rename source files during import.
- Never delete a source file when removing a track from the library.
- Store title/artwork edits as app-level overrides.
- Distinguish “Remove from library” from any future “Delete file from disk” action. The latter should not be implemented in the initial release.
- Handle inaccessible, missing, corrupt, and unsupported files as individual import outcomes; one bad file must not abort an entire folder import.

### 9.3 Scanning

- Scan only folders selected by the user.
- Use a background worker with cancellation support.
- Avoid reading full audio contents just to list files; use file metadata and tags first.
- Reuse file size, modification time, and known identifiers to avoid unnecessary repeated metadata reads.
- Re-read metadata when the file changes or the user requests a rescan.
- Report progress in batches rather than one UI event per file.

### 9.4 Folder watching

Use `notify` only for user-selected monitored folders. File watcher events can arrive in bursts or out of order, so:

1. Debounce event bursts.
2. Confirm the file is stable and readable before processing.
3. Treat events as scan hints, not proof that a file is ready.
4. Show newly detected music to the user for confirmation.
5. Do not silently add files.

## 10. Audio architecture

Audio is the most technically sensitive subsystem. Keep it isolated behind a stable Rust interface so the decoder or output implementation can be changed without affecting the UI or library.

### 10.1 Audio engine boundary

Suggested modules:

```text
playback/
├── controller.rs       # User commands and playback state machine
├── queue.rs            # Queue ordering and Play Next / Add to Queue
├── session.rs          # Current session and track transitions
└── events.rs           # Playback state events

audio/
├── engine.rs           # Public audio engine interface
├── decoder.rs          # Symphonia decoding adapter
├── output.rs           # CPAL output stream adapter
├── mixer.rs            # Mixing, volume, channel conversion
├── processing.rs       # Optional DSP/equalizer processing
└── device.rs           # Output device discovery and recovery
```

### 10.2 Threading model

- Keep the audio output callback real-time safe.
- Do not perform filesystem access, database queries, logging with blocking sinks, memory allocation, or mutex-heavy work inside the audio callback.
- Decode audio on a dedicated worker thread and feed bounded buffers to the output/mixer.
- Use bounded channels or lock-free/bounded queues between decoder, mixer, and output.
- Keep UI commands asynchronous; the UI must never wait for a decoder or device operation to finish.
- Use explicit cancellation and shutdown signals for decoder and worker threads.
- Ensure the audio callback can continue with silence or a controlled fallback if a buffer temporarily runs dry; report the condition outside the callback.

### 10.3 Playback responsibilities

The playback coordinator owns:

- Current track and playback state.
- Play, pause, stop, next, previous, and seek requests.
- Queue progression and repeat modes.
- Shuffle order and recently played avoidance.
- Track transition decisions.
- Reporting state to the frontend.

The audio engine owns decoding, sample conversion, mixing, output, and supported processing. It does not own playlists or library navigation.

### 10.4 Playback feature staging

**Initial playback milestone:**

- Play/pause/stop.
- Next/previous.
- Seek.
- Volume and mute.
- Queue progression.
- Repeat Off / Track / Queue.
- Standard shuffle.
- Recoverable missing-file and output-device errors.

**After core playback is stable:**

- Gapless playback, after decoder and buffering behaviour is verified.
- Crossfade, requiring two concurrent decode paths and a mixer.
- Equalizer and other DSP, implemented in the processing pipeline.
- Advanced shuffle that avoids recently played tracks.
- Device switching and recovery improvements.

Do not show a control as active if the underlying feature is not implemented and verified. A visual control must reflect real engine state.

### 10.5 Format support

Use Symphonia as the initial decoding candidate, but verify actual support and licensing for every format the product advertises. Test representative MP3, FLAC, WAV, AAC/M4A, Ogg Vorbis, and Opus files on Windows. Some formats or containers may require additional codecs or platform support.

Do not promise universal playback. Unsupported or corrupt files should produce clear, recoverable errors.

### 10.6 Audio visualizer data delivery

To support frequency- and intensity-reactive ambient particles without high-frequency Tauri IPC event floods:

- The audio worker thread (or a dedicated analysis ring-buffer consumer outside the real-time `cpal` callback) computes a compact, fixed-size spectrum/RMS summary (e.g., low/mid/high energy bands and overall amplitude) into a lock-free or atomic latest-frame slot.
- The backend **does not** push per-sample or high-frequency `app.emit` events.
- Instead, only when the visualizer is enabled and the window/immersive view is visible, the frontend pulls the latest compact frame via a lightweight `playback_get_visualizer_frame` command throttled to a visual cadence (e.g., `requestAnimationFrame` capped at ~20–30 Hz).
- When paused, minimized, or disabled, polling stops immediately so idle CPU usage stays near zero.

## 11. Search architecture

Search must be local and fast.

Initial strategy:

1. Query indexed metadata in SQLite.
2. Use exact and prefix matches first.
3. Add case-insensitive partial matching.
4. Add typo-tolerant fuzzy ranking in Rust for a bounded candidate set.
5. Rank exact title matches above artist/album and fuzzy matches.
6. Return compact summaries and fetch detailed records only when needed.

For larger libraries, evaluate SQLite FTS5 for indexed full-text search. Verify that the selected SQLite build includes FTS5 before depending on it. Do not load every track into frontend memory for each search.

Search requests should be debounced, bounded, cancellable or stale-result-safe, and indexed.

## 12. Playlists, queue, and playback-state persistence

- Store manual playlist membership in `playlist_tracks` with an explicit position/order field.
- **Smart playlist rules:** Store validated local rule definitions in `smart_playlist_rules` as typed structures (`match_mode: all | any`, list of `{ field, operator, value }`, `sort_by`, `sort_dir`, and optional `limit`). Rules compile to parameterized SQLite queries against `tracks`, `track_metadata`, `track_overrides`, `play_counts`, and `playback_history` when opened or refreshed—never raw SQL from user input.
- **Queue & playback-state persistence:** The queue is session state initially (`queue_entries` enables optional persistence across restarts once core playback is stable). `playback_state` persists the last active `track_id`, `position_ms`, `volume`, `muted`, `shuffle_mode`, and `repeat_mode` on pause, track change, and clean shutdown; on launch, state is restored without auto-playing audio unless the user explicitly enables resume-on-startup.
- “Play Next” inserts immediately after the current item.
- “Add to Queue” appends to the end.
- Queue reorder and removal update the playback coordinator and emit a queue-changed event.
- Saving a queue as a playlist creates playlist records; it does not move or copy source audio files.

## 13. Artwork and caching

- Read embedded artwork during import preview or background metadata processing.
- Store artwork copies/derived thumbnails in the app's cache directory, not inside source music files.
- Use content hashes to avoid duplicate cache entries where practical.
- Generate appropriately sized thumbnails for list rows, cards, and the immersive player.
- Keep cache cleanup separate from library deletion.
- If artwork is missing or invalid, use a neutral application placeholder.
- Treat image decoding and thumbnail generation as background work.

## 14. Application state and lifecycle

Create shared application state once during startup and manage its lifetime explicitly. It may contain:

- Database pool/connection manager.
- Library and import services.
- Search and playlist services.
- Playback coordinator and audio engine.
- Folder watcher manager.
- Settings service.
- Shutdown/cancellation handles.

Startup sequence:

1. Initialise logging and resolve application data directories.
2. Open the database and apply migrations.
3. Load settings and library summary.
4. Initialise the audio subsystem.
5. Register Tauri commands and events.
6. Start watchers for previously approved folders.
7. Render the UI and load cached library data.

If audio initialisation fails, the app should still open and explain that playback is unavailable until recovery. If a folder watcher fails, the app should still open and offer a manual scan.

Shutdown sequence:

1. Stop accepting new background work.
2. Signal scan/import/watcher workers to stop.
3. Stop or finish the audio stream safely.
4. Flush database work and close resources.
5. Exit without modifying source music files.

## 15. Performance strategy

| Area | Strategy |
|---|---|
| Startup | Keep startup path short; defer nonessential scans and artwork work |
| Library | Load paginated/batched summaries, not every full track record |
| Search | Indexed database queries, debounce, bounded fuzzy matching |
| Audio | Dedicated decode worker and bounded audio buffers |
| UI | Update only affected components; avoid full-page rerenders |
| Artwork | Cache thumbnails and reuse by content hash |
| Scanning | Background workers, cancellation, batched progress events |
| Database | Short transactions, prepared statements, useful indexes |
| Idle use | Stop unnecessary polling and animations when not visible |
| Memory | Bound queues, caches, and in-memory result sets |

Performance targets must be measured on real Windows hardware and representative libraries. Initial targets for testing:

- App window becomes usable quickly without waiting for a full library scan.
- Cached library content appears before a new scan completes.
- Search remains responsive with a large local library.
- Playback continues during scanning, importing, and navigation.
- Idle CPU usage remains low when music is paused.
- Memory use does not grow continuously during long playback sessions.

These are engineering targets, not guaranteed benchmarks.

## 16. Error handling and diagnostics

Use typed domain errors and convert them into safe, user-facing command errors.

Error categories should distinguish:

- Invalid input or unsupported path.
- File not found or inaccessible.
- Unsupported/corrupt audio.
- Metadata read failure.
- Database/migration failure.
- Audio device unavailable.
- Decoder/output failure.
- Import cancellation or partial failure.
- Permission or storage failure.

Use `tracing` for structured logs. Logs should be stored under the app's local data directory and must not include audio contents, credentials, or unnecessary personal data. Provide a user-accessible way to open the log folder or copy a diagnostic report. Do not expose full local paths in public telemetry; there is no telemetry in the initial version.

## 17. Testing strategy

### Rust unit tests

- Playlist ordering and smart-playlist rule validation.
- Queue insertion, removal, shuffle, and repeat logic.
- Search ranking.
- Duplicate candidate matching.
- Import state transitions.
- Settings validation.
- Database migrations and repository operations.

### Integration tests

- Import preview and confirmation using test audio fixtures.
- Metadata extraction and artwork caching.
- Database rebuild/rescan without modifying source fixtures.
- Missing and corrupt file recovery.
- Playback command/state transitions.
- Folder watcher debounce and confirmation workflow.

### Windows manual tests

- Clean install and first launch.
- Build from a fresh GitHub ZIP extraction.
- Playback of representative supported formats.
- Seek, pause/resume, next/previous, and queue behaviour.
- Output device unplug/reconnect.
- Long playback while scanning and importing.
- Small window sizes and display scaling.
- App shutdown during scan/import.
- Verify original test audio files remain unchanged.

Do not use personal music files as committed test fixtures unless redistribution rights are clear.

## 18. Build, GitHub ZIP, and distribution

The repository must be usable without access to the developer's original computer.

### 18.1 Required files in Git

- All Rust source and `Cargo.toml`.
- `Cargo.lock`.
- Tauri configuration and capability files.
- Frontend HTML, CSS, and JavaScript.
- Required icons, fonts, and approved logo assets with redistribution rights.
- PowerShell setup/build scripts.
- README and development instructions.
- Safe, redistributable test fixtures.

### 18.2 Excluded files

Use `.gitignore` for at least:

```gitignore
/target/
/src-tauri/target/
/dist/
node_modules/
.env
.env.*
!.env.example
*.db
*.db-shm
*.db-wal
*.log
/cache/
/user-data/
/music/
/playlists-private/
.DS_Store
Thumbs.db
```

Adjust entries to the final repository layout. Never commit the user's actual music collection or generated personal library database.

### 18.3 Fresh-machine setup

A new Windows user who downloads the ZIP should be able to:

1. Extract the repository to any writable folder.
2. Run `scripts\doctor.ps1` to check prerequisites.
3. Run `scripts\setup.ps1` to install/check the Rust toolchain and required Windows build components, with clear instructions and no silent system changes.
4. Run `scripts\dev.ps1` to build and launch the app.
5. Run `scripts\build.ps1` to create a release build.

The scripts must use paths relative to their own repository location, check command exit codes, and explain failures. They must not assume a specific username, drive, or pre-existing project directory.

### 18.4 Windows build prerequisites

Document the exact tested versions. A source build is expected to require:

- Windows 10 (version 22H2) or Windows 11, subject to testing with the selected Tauri 2 and WebView2 dependencies (older Windows 10 builds are unsupported/untested).
- Rust stable toolchain with the MSVC target.
- Microsoft C++ Build Tools and Windows SDK required by Tauri.
- WebView2 Runtime (normally present on current Windows installations; setup must check and explain if missing).
- Git is optional if the user downloads the ZIP directly.

Do not require Node.js or npm for this static vanilla frontend architecture.

### 18.5 ZIP source versus ready-to-run app

A GitHub **Download ZIP** contains source code; it is not automatically a compiled Windows application. The README must explain both paths:

- **Build from ZIP:** install prerequisites and run the provided PowerShell scripts.
- **Run a ready-built version:** download the signed or clearly identified Windows installer from the project's GitHub Releases page.

Publish Windows installers as GitHub Release assets after CI builds and tests them. Never tell users that extracting the source ZIP alone will run the app unless a verified portable executable is intentionally included.

### 18.6 Reproducible release build

Use GitHub Actions on a Windows runner to:

- Check formatting with `cargo fmt --check`.
- Run `cargo clippy` with warnings treated according to project policy.
- Run Rust tests.
- Build the Tauri application in release mode.
- Upload installer artifacts to a draft or published GitHub Release.

Pin action versions and avoid exposing secrets in build logs. A release should identify the commit and toolchain used.

## 19. Development milestones

Build in vertical slices. Keep the application runnable at the end of every milestone.

| Milestone | Deliverable | Acceptance condition |
|---|---|---|
| 0. Foundation | Repository, Tauri shell, frontend, scripts, CI skeleton | Fresh ZIP can be built on a clean Windows setup |
| 1. App foundation | Logging, app paths, SQLite, migrations, settings | App starts, creates its own data directory, and reopens cleanly |
| 2. Library | Folder selection, scan, metadata, import review | User can import tracks without modifying originals |
| 3. Library UI | Home, Library list/grid, artwork cache | Library renders quickly and remains responsive |
| 4. Playback core | Decoder/output proof of concept, controller, player bar | Reliable play/pause/seek/next/previous on tested formats |
| 5. Queue and playlists | Queue, manual playlists, smart playlist basics | Ordering and persistence behave correctly |
| 6. Search | Indexed search and fuzzy ranking | Fast, relevant results on large test libraries |
| 7. Dock and audio controls | Volume, equalizer, visualizer, enhancements | Controls only expose verified engine capabilities |
| 8. Polish | Immersive player, motion, accessibility, error states | Design checklist passes |
| 9. Release | Windows packaging, GitHub Releases, ZIP validation | Another machine can build from ZIP or install the release |

Do not start with visual polish while the audio engine and file-safety foundation are unproven.

## 20. Architectural decisions and items to validate

### Decisions for the initial implementation

- Tauri 2 and Rust are the desktop foundation.
- Frontend is static HTML/CSS/vanilla JavaScript.
- SQLite stores library metadata and application state.
- Original music files remain in their existing locations and are never modified by normal app operations.
- Rust owns filesystem, metadata, database, search, and playback coordination.
- Audio decoding and output are isolated behind an engine interface.
- Core playback works offline.
- No mandatory cloud service, account, analytics, or telemetry.
- Source repository supports Git clone and GitHub ZIP download.

### Proofs of concept required before locking implementation details

1. **Windows audio PoC (`symphonia` + `cpal` on WASAPI):**
   - Verify MP3 decoding and playback across representative bitrates/sample rates (CBR, VBR, mono/stereo) on Windows 10 (22H2) and Windows 11.
   - Verify sample-accurate seeking, pause/resume latency, and clean end-of-track handling.
   - Verify bounded ring-buffer behavior and underrun/silence fallback without allocations or blocking in the `cpal` callback.
   - Verify Windows audio output device enumeration, hot-unplug, and default-device switch recovery.
   - Verify long-duration playback stability (no memory growth or audio drift).
2. Confirm any additional codecs/containers (FLAC, WAV, AAC/M4A, Ogg Vorbis, Opus) and document limitations before advertising support.
3. Determine whether the first release needs a custom mixer or can begin with a simpler output path.
4. Verify equalizer DSP, visualizer FFT/RMS extraction, gapless buffering, and crossfade feasibility before presenting them as supported features.
5. Verify SQLite FTS5 availability if using it for search.
6. Confirm all bundled font (`Josefin Sans`, `Inter`) and logo asset licences.

These validations must be completed with small technical prototypes before the relevant subsystem is treated as production-ready.

## 21. Definition of done

The architecture is implemented successfully when:

- The project builds from a fresh GitHub ZIP on another supported Windows computer.
- The repository contains no personal music, local database, secrets, or machine-specific paths.
- The app starts and displays cached local library data without waiting for a full scan.
- Users explicitly choose folders and confirm imports.
- Original audio files are not modified or deleted by library operations.
- Playback and scanning do not block the interface.
- Search, playlists, queue, and settings persist correctly.
- Unsupported formats and device failures are handled clearly.
- The app works without an account or internet connection for core local playback.
- A tested Windows installer can be published through GitHub Releases.

---

**Architecture status:** Proposed implementation blueprint. The Tauri/Rust/frontend/database boundaries are selected; audio crate behaviour, codec coverage, and advanced DSP features require Windows proof-of-concept testing before final commitment.
