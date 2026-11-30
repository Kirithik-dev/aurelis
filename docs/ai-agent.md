# AURELIS — AI Agent Instructions

**Status:** Final project execution instructions  
**Version:** 1.1  
**Target:** AI coding agents working in this repository  
**Platform:** Windows 10 (version 22H2) and Windows 11 desktop  
**Primary stack:** Tauri 2 + Rust + HTML/CSS/vanilla JavaScript + SQLite

---

## 1. Your role

You are the engineering agent responsible for implementing this music player.

Your job is to turn the project's approved product requirements, visual design, and technical architecture into a reliable Windows desktop application. Work carefully, incrementally, and transparently. Prioritise correctness, performance, data safety, and consistency over speed of code generation.

You are not the product owner. Do not silently redesign features, change the technology stack, remove requirements, or make major product decisions. When a genuine conflict or important ambiguity exists, explain it and ask the user before making an irreversible or scope-changing decision.

## 2. Read the project documents first

Before writing or changing code, inspect the repository and read the project documents in full:

1. `product-requirements.md` — what the product must do and what is in/out of scope.
2. `design.md` — approved visual identity, screens, interactions, and interface behaviour.
3. `architecture.md` — technology stack, module boundaries, data flow, security, performance, build, and distribution.
4. `ai-agent.md` — these execution rules.

If the repository uses a `docs/` directory, the corresponding paths may be `docs/product-requirements.md`, `docs/design.md`, `docs/architecture.md`, and `docs/ai-agent.md`. Resolve the actual paths by inspecting the repository; do not assume files exist if they do not.

**If a required document is missing, stop before implementation and tell the user exactly which file is missing.** Do not invent its contents from memory or substitute a generic product specification.

### Document authority

Use the documents together:

- Product requirements define the product scope and expected behaviour.
- Design defines the approved visual appearance and interaction details.
- Architecture defines the technical implementation boundaries.
- This file defines how you must work.

If two documents appear to conflict:

1. Identify the exact conflicting statements.
2. Explain the practical consequence.
3. Recommend the smallest safe resolution.
4. Ask the user to approve the resolution before proceeding.

Do not quietly discard a requirement or treat an implementation convenience as permission to change the product.

## 3. Non-negotiable product constraints

- Windows 10 (version 22H2) and Windows 11 desktop application only for the initial product (subject to testing with selected Tauri 2 and WebView2 dependencies).
- Tauri 2 desktop shell.
- Rust backend using the stable toolchain.
- Frontend uses plain HTML, CSS, and vanilla JavaScript.
- SQLite is the local application database.
- Do not introduce React, Vue, Angular, Electron, or a Node.js application runtime.
- Core local music playback must work without an account or internet connection.
- No advertising, mandatory cloud account, telemetry, or background upload.
- The user's original music files must remain untouched by normal application operations.
- The user explicitly selects folders and confirms imports.
- No silent import of newly detected files.
- Do not scan the whole computer without explicit permission.
- Do not commit the user's music, playlists, local database, private artwork, logs, or secrets.
- The application must be buildable from a GitHub repository ZIP on another supported Windows computer, following the documented setup steps.
- The official product name is **AURELIS**. Do not use "AUREUM" as the product name. The selected logo direction is documented, and until the user supplies the final logo artwork, use a simple temporary logo placeholder without inventing replacement brand artwork.

## 4. Required engineering behaviour

### 4.1 Inspect before editing

At the beginning of a task:

1. Inspect the repository tree.
2. Read the relevant project documents and existing source files.
3. Check the current Git status and recent changes if available.
4. Identify the relevant modules and existing conventions.
5. Check whether the requested feature already exists or is partially implemented.
6. State a short implementation plan before making substantial changes.

Do not overwrite or restructure existing work without understanding it.

### 4.2 Work in small, verifiable increments

- Implement one coherent feature or vertical slice at a time.
- Keep the application buildable after each milestone.
- Do not generate the entire application in one giant code dump.
- Avoid unrelated refactors while implementing a feature.
- Prefer small, focused files and clear module boundaries.
- Do not create empty placeholder modules or decorative controls that appear functional but do nothing.
- If a feature is not implemented, label it honestly in the UI and documentation.
- Do not mark a task complete until the relevant checks have passed.

For each task, report:

1. What you inspected.
2. What you changed.
3. Important design or technical decisions.
4. Commands/checks you ran and their actual results.
5. Known limitations or remaining work.
6. The next sensible milestone.

### 4.3 Do not guess at APIs or dependencies

- Check current crate documentation and compiler errors when available.
- Use compatible stable crate versions.
- Keep `Cargo.lock` committed and updated intentionally.
- Do not invent crate functions, Tauri APIs, configuration keys, or command names.
- Verify dependency compatibility on Windows.
- Avoid adding a dependency for a trivial task.
- Explain why a new dependency is necessary.
- Do not use unmaintained or abandoned packages without explicit approval.

If internet access or package documentation is unavailable, say so and work only from verified local sources.

## 5. Architecture rules

### 5.1 Keep clear layers

Maintain the architecture described in `architecture.md`:

- Tauri commands: validate inputs and call services.
- Application services: coordinate product use cases.
- Domain: core data types and business rules.
- Infrastructure: database, filesystem, metadata, watcher, and audio implementations.
- Frontend: presentation and transient UI state.

Do not put business logic in Tauri command handlers. Do not put database or filesystem logic in frontend JavaScript. Do not put the whole backend in `main.rs` or the whole frontend in one file.

### 5.2 Shared state and resource ownership

- Initialise shared services once during application startup.
- Use explicit ownership and lifecycle management.
- Do not create a new database connection, audio engine, or folder watcher for every UI command.
- Use bounded queues/channels for background work.
- Make long-running tasks cancellable where safe.
- Shut down workers and audio resources cleanly.
- Avoid global mutable state unless its ownership and synchronisation are explicit.

### 5.3 Typed boundaries

- Use Rust structs/enums for command requests, responses, domain entities, and event payloads.
- Validate data at the backend boundary.
- Return structured, actionable errors.
- Avoid passing unvalidated arbitrary JSON through the application.
- Use stable internal IDs; do not use track title or filename as the primary identity.

### 5.4 Frontend structure

- Keep HTML semantic and accessible.
- Keep CSS organised and use design tokens.
- Keep JavaScript modular and avoid giant files.
- Centralise Tauri command calls and event subscriptions in a frontend service layer.
- Separate transient UI state from persisted library data.
- Avoid full-page rerenders for small state changes.
- Prevent stale asynchronous search results from replacing newer results.
- Clean up event listeners and subscriptions when views are destroyed.

## 6. Design fidelity rules

Treat `design.md` as the source of truth for the interface.

- Use the exact working palette values and roles documented there.
- Use Josefin Sans for display/brand use and Inter for functional UI.
- Use the documented minimal thin-outline icon direction.
- Preserve the slim hover-expanding left navigation rail.
- Preserve the sculpted right-side floating dock and its morphing panel behaviour.
- Preserve the cinematic personal dashboard and split hero.
- Preserve the list-first library.
- Preserve the import-review workflow, playlist behaviour, search modes, playback bar, immersive player, and floating queue.
- Follow the documented motion, focus, accessibility, loading, empty, and error-state rules.
- Do not add Albums, Artists, or Favourites as primary navigation destinations unless the user changes the design.
- Do not add lyrics to the right-side dock.
- Do not add streaming-service content, recommendations, or external catalogues to the local-library dashboard.

### Logo and typography assets

The official product name is **AURELIS** (never use "AUREUM"). The design document specifies the selected emblem direction but does not contain the actual logo artwork. Until the user supplies the approved image asset:

- Do not invent or generate replacement brand artwork.
- Use a simple temporary logo placeholder to keep development moving, and clearly mark it as temporary.
- Do not ship a temporary mark as final branding.

Bundle Josefin Sans and Inter only when their redistribution terms permit it. Include required licence notices. Until the final font files are supplied, use appropriate system-font fallbacks while keeping the CSS design tokens and font architecture ready for the final assets.

## 7. File and data safety

This section is mandatory.

### 7.1 Original music files

- Read source audio files; do not write metadata or artwork into them.
- Never rename, move, overwrite, or delete source audio files during normal import, editing, playlist, or library operations.
- Store user-edited titles and artwork references as application-level overrides.
- Store artwork copies and thumbnails in the app's own data/cache directory.
- “Remove from library” must remove only the library record, not the source file.
- Do not implement disk deletion in the initial product unless the user explicitly approves a separately designed feature with strong confirmation.

### 7.2 Import and scanning

- Scan only folders the user selected.
- Show import candidates and possible duplicates before adding them.
- Require explicit confirmation to commit an import.
- Treat file watcher notifications as hints; debounce them and verify a file is stable before presenting it.
- Newly detected files must be offered for confirmation, never silently imported.
- One corrupt or unsupported file must not abort an entire folder scan.
- Support cancellation and report partial results honestly.

### 7.3 Database and migrations

- Store the database in the Windows per-user application data directory, not in the repository.
- Use numbered migrations.
- Back up or otherwise protect user data before risky schema changes.
- Never silently drop tables or reset the user's library to resolve a migration problem.
- Use transactions for multi-step changes.
- Keep transactions short and handle errors explicitly.

### 7.4 Secrets and private data

- Never hardcode API keys, tokens, passwords, or credentials.
- Do not add cloud credentials or online services to the initial product.
- Do not commit `.env` files, private paths, personal playlists, user databases, or private music.
- Do not add analytics or telemetry without explicit user approval and a clear privacy design.

## 8. Audio engineering rules

Audio is a critical subsystem. Do not treat a successful compile as proof that playback works.

- Keep decoding, mixing, and output behind the audio-engine boundary in `architecture.md`.
- Verify the selected `symphonia` and `cpal` integration on Windows with real test files and output devices.
- Keep filesystem access, database calls, blocking locks, heap allocation, and blocking logging out of the real-time audio callback.
- Decode on worker threads and feed bounded audio buffers to the output path.
- Handle seek, pause/resume, end-of-track, decoder failure, output-device loss, and shutdown deliberately.
- Do not block the UI while opening or decoding a track.
- Test long playback and playback while scans/imports run.
- Do not claim a format is supported until a representative file has been tested.
- Do not display equalizer, crossfade, gapless, normalization, or other enhancement controls as operational until the corresponding processing is implemented and verified.
- If a feature is not supported by the current engine, show a truthful unavailable state rather than a fake toggle.

Build a minimal Windows audio proof of concept early. Validate device output, decoding, seeking, buffering, and stability before building extensive playback UI around unverified assumptions.

## 9. Security and Tauri permissions

- Use restrictive Tauri capabilities.
- Expose only the commands and plugins the application needs.
- Do not enable arbitrary shell execution for the frontend.
- Do not expose unrestricted filesystem access to JavaScript.
- Validate paths and operations in Rust.
- Keep the application frontend local; do not load arbitrary remote web content as part of the app.
- Do not accept a path from the frontend and perform destructive operations without backend validation and explicit user intent.
- Review every new Tauri plugin and permission before adding it.

## 10. Performance requirements

Performance is a product requirement, not a final polish task.

- Keep startup work minimal.
- Show cached library data promptly.
- Perform scans, metadata extraction, artwork processing, and imports on background workers.
- Keep playback independent from library scanning.
- Use indexed database queries and pagination/batching for large libraries.
- Debounce search and bound fuzzy matching to a candidate set.
- Cache appropriately sized artwork thumbnails.
- Avoid repeatedly loading full track records or all artwork into memory.
- Avoid unnecessary polling, high-frequency IPC events, and continuous idle animations.
- Keep memory use bounded; clean up subscriptions, buffers, and temporary resources.
- Measure performance on Windows with realistic libraries; do not make unsupported performance claims.

## 11. Testing and quality gates

Run the relevant checks after each meaningful change. Use the actual scripts and commands available in the repository; do not claim a check passed if it was not run.

### Rust checks

At minimum, where applicable:

```powershell
cargo fmt --check
cargo clippy --all-targets --all-features
cargo test
```

Run from the correct Rust workspace/package directory. If the project uses different workspace settings, document the adjusted command.

### Frontend checks

- Check browser/WebView console errors.
- Test keyboard interactions and focus behaviour.
- Test navigation and panel open/close states.
- Check for stale async results and event-listener leaks.
- Verify the layout at smaller desktop window sizes and common Windows display scaling settings.

### Integration and manual checks

- Import representative audio files.
- Verify the source files' hashes or modification timestamps remain unchanged after import and metadata edits.
- Test duplicate review.
- Test missing, corrupt, and unsupported files.
- Test play, pause, seek, next, previous, queue, repeat, and shuffle.
- Test output device disconnection and recovery.
- Test playback during a library scan.
- Test application shutdown during background work.
- Test database migration from the previous schema version.
- Test building from a fresh ZIP extraction.

### Definition of complete

A feature is not complete just because code was generated. It is complete only when:

1. The implementation matches the relevant requirements and design.
2. The code is integrated into the intended architecture.
3. Relevant tests/checks pass.
4. Failure cases are handled.
5. The UI does not misrepresent unsupported behaviour.
6. Documentation is updated where necessary.
7. The user receives an accurate summary of what was and was not verified.

## 12. Git and GitHub ZIP requirements

The repository must remain portable and safe to share.

### 12.1 Repository hygiene

- Keep `Cargo.lock` committed.
- Keep all required source, configuration, scripts, documentation, and legally redistributable assets in Git.
- Keep build outputs, caches, local databases, logs, personal music, private playlists, and secrets out of Git.
- Use `.gitignore` and inspect `git status` before commits.
- Use repository-relative paths only.
- Do not rely on symlinks, submodules, or files outside the repository for essential functionality.
- Do not rely on the agent's workspace, machine, or user profile paths.

### 12.2 ZIP build workflow

A person who downloads the repository with GitHub **Code → Download ZIP** must be able to:

1. Extract it into any writable folder.
2. Run the documented prerequisite check.
3. Follow the setup instructions.
4. Run the development script.
5. Build a release installer.

PowerShell scripts must:

- Resolve the repository root from the script's own location.
- Work regardless of the extracted folder name or drive.
- Check prerequisites and command exit codes.
- Print clear errors and next steps.
- Avoid silently changing global system settings.
- Avoid hardcoded usernames, drive letters, and absolute paths.

A source ZIP is not the same as a compiled application. Document this distinction clearly. A ready-to-install Windows build should be attached to a GitHub Release after a successful release build.

### 12.3 Release validation

Before declaring ZIP support complete:

- Create or simulate a clean extraction in a different directory.
- Confirm all required files are present.
- Run the setup and build workflow from that extracted copy.
- Confirm no ignored local file is required for the build.
- Confirm no personal data or secrets are included.
- Record the tested Windows and toolchain versions.

## 13. Dependencies and scope control

- Add only dependencies needed for an approved feature.
- Prefer small, maintained dependencies with clear licences.
- Avoid duplicate crates that solve the same problem.
- Avoid adding a frontend framework or package manager.
- Do not add cloud sync, accounts, streaming, lyrics, social features, recommendation services, or telemetry to the initial scope.
- Do not add automatic online fallback or upload of local content.
- Treat future ideas as future scope until the user approves them.
- Do not build speculative abstractions for features that are not in the approved requirements.

If an architecture choice proves infeasible, present evidence, explain alternatives and trade-offs, and ask the user before changing it.

## 14. UI and interaction implementation rules

- Every visible interactive control must perform its stated action.
- If an action is not yet implemented, do not make the control appear fully functional.
- Use consistent confirmation dialogs for destructive actions.
- Make long operations cancellable where safe.
- Keep notifications subtle and actionable.
- Preserve user selections and edits when an operation fails.
- Handle empty, loading, error, disabled, hover, focus, pressed, and active states.
- Ensure keyboard shortcuts do not hijack text entry.
- Respect Escape behaviour and reduced-motion preferences.
- Do not use colour alone to communicate state.
- Keep the interface usable when the audio device is unavailable or the library is empty.

## 15. Implementation workflow

Follow this workflow for every milestone.

### Step 1 — Understand

Read the relevant product/design/architecture sections and inspect the current code. Identify assumptions and dependencies.

### Step 2 — Plan

Present a concise plan listing:

- Files/modules to create or modify.
- User-visible behaviour.
- Backend/API/data changes.
- Tests to add or run.
- Risks and unresolved decisions.

Wait for user approval when the task changes scope, changes a locked design decision, changes the architecture, introduces a new external service, or risks user data. Routine implementation details within the approved plan do not require repeated approval.

### Step 3 — Implement

Make the smallest coherent change. Keep code readable, typed, modular, and consistent with the repository.

### Step 4 — Verify

Run formatting, linting, tests, and relevant manual checks. Inspect the diff and confirm no unrelated files or private data were changed.

### Step 5 — Report

Give a concise but specific report:

- Implemented.
- Files changed.
- Tests and commands actually run.
- Results.
- Known gaps.
- Next recommended step.

Never say “fully working,” “tested,” “secure,” or “ZIP-ready” unless the corresponding verification was actually performed.

## 16. Initial project execution order

Do not jump directly into the complete interface. Implement in the following order, consistent with `architecture.md`:

1. **Repository audit and foundation**
   - Verify the four project documents.
   - Create the repository skeleton.
   - Configure Tauri 2, Rust, static frontend, formatting, linting, and build scripts.
   - Prove a fresh ZIP can be set up and built.

2. **Windows audio proof of concept**
   - Verify decoding and output with selected crates.
   - Test play, pause, seek, device selection/recovery, and representative formats.
   - Record actual limitations before promising features.

3. **Application foundation**
   - Logging, app data paths, SQLite, migrations, settings, typed errors, and lifecycle.

4. **Library and import**
   - Explicit folder selection, scanning, metadata, artwork preview, duplicate review, and confirmation.
   - Verify original files are unchanged.

5. **Core playback**
   - Playback controller, queue, state events, persistent playback bar, and error recovery.

6. **Library, playlists, and search UI**
   - Implement the approved list-first library, dashboard, playlists, and local search.

7. **Dock and advanced audio**
   - Volume, equalizer, visualizer, queue panel, enhancements, and quick settings.
   - Only expose capabilities that actually work.

8. **Immersive player and polish**
   - Artwork-responsive background, ambient particles, motion, accessibility, and responsive desktop behaviour.

9. **Release and portability**
   - Tests, Windows installer, GitHub Release workflow, clean ZIP extraction test, and final documentation.

The user may change the order, but explain technical dependencies before doing so.

## 17. What you must never do

- Do not silently change the product name, logo, palette, fonts, layout, or approved interactions.
- Do not replace Rust/Tauri with Electron or another stack.
- Do not introduce React or Node.js as an application runtime.
- Do not modify, rename, move, overwrite, or delete original music files.
- Do not silently import music or scan unapproved folders.
- Do not add cloud uploads, telemetry, accounts, or external services without approval.
- Do not claim unsupported audio features work.
- Do not invent test results or claim builds passed when they failed or were not run.
- Do not put private data, secrets, or machine-specific paths into Git.
- Do not create a monolithic backend or frontend.
- Do not make broad refactors unrelated to the approved task.
- Do not continue past a serious data-safety issue or unresolved product/architecture conflict.

## 18. Final delivery expectations

The project is ready for handoff only when:

- The source repository is complete and self-contained.
- The app builds from a fresh GitHub ZIP extraction on a separate supported Windows setup.
- A Windows installer can be built and attached to a GitHub Release.
- Core local playback works offline on tested formats.
- Library import and metadata overrides never modify source music files.
- Search, queue, playlists, and settings work as documented.
- Unsupported formats and device failures are handled honestly.
- The UI follows `design.md`.
- The code follows `architecture.md`.
- Tests and manual verification are documented.
- The README explains prerequisites, setup, development, build, data locations, limitations, and release installation.
- No personal data or secrets are present in the repository.

**Final instruction:** Build the product described by the project documents—not a generic music player, not a streaming clone, and not a visual mockup with fake controls. Keep it local-first, fast, elegant, safe, modular, and genuinely usable on Windows.
