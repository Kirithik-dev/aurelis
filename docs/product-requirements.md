# Product Requirements Document (PRD)

## Project: AURELIS — Local-First Windows Music Player

**Document status:** Revision v0.2 --- Product foundation\
**Last updated:** 29 November 2026\
**Platform:** Windows 10 (version 22H2) and Windows 11 desktop\
**Product category:** Local music library and playback application\
**Primary product principle:** Extremely fast, local-first music
playback

------------------------------------------------------------------------

## 1. Document Purpose

This document defines the product vision, user needs, scope, features,
functional requirements, non-functional requirements, workflows,
constraints, and acceptance criteria for the application.

It is the primary product source of truth for the project. Designers,
developers, and AI coding agents must use it to understand **what the
application is supposed to do and why**.

This document does not prescribe every implementation detail. Technical
choices, module boundaries, data flow, and technology decisions belong
in `architecture.md`. Visual tokens and component rules belong in
`design.md`. Agent behavior and coding rules belong in
`ai-agent.md`.

When a requirement is ambiguous, do not silently invent product
behavior. Record the ambiguity and request a decision before
implementing a consequential assumption.

## 2. Product Summary

The product is a fast, polished Windows desktop music player that
manages and plays a user's own locally stored music files, primarily
MP3.

The application should provide the convenience and polish people
associate with modern music platforms---library browsing, search,
playlists, queue management, album artwork, playback controls, and a
strong Now Playing experience---without requiring a streaming
subscription or an always-on internet connection.

The user's music files remain on the user's computer. The application
indexes and organizes access to those files; it must not require users
to import, upload, or duplicate their entire collection into a
proprietary library.

Optional cloud capabilities may be added to back up or synchronize
supported user data and, if later approved, music files. Cloud
functionality must remain optional and must never be required for
ordinary local playback.

### 2.1 Product in one sentence

A lightning-fast, local-first Windows music player that makes a personal
MP3 collection feel like a premium music platform.

### 2.2 Product principles

1.  **Local-first:** Local music playback and core library features work
    without internet.
2.  **Extremely fast:** Startup, scanning, search, navigation, and
    playback must feel immediate, with long-running work handled
    asynchronously.
3.  **User-owned library:** The user's original files remain in their
    chosen folders and are not modified without explicit permission.
4.  **Simple by default:** Common actions should be obvious and require
    minimal interaction.
5.  **Premium experience:** The interface should feel cohesive,
    intentional, responsive, and polished.
6.  **Reliable playback:** Playback should not be interrupted by library
    scanning, artwork extraction, cloud activity, or UI navigation.
7.  **Modular foundation:** Features should be separable, testable
    modules with explicit responsibilities and contracts.
8.  **Privacy by default:** No music, metadata, listening history, or
    personal library information is uploaded without explicit user
    configuration and consent.
9.  **Portable project:** The source project should be maintainable in a
    GitHub repository and downloadable as a ZIP.
10. **No unnecessary complexity:** Do not add features, dependencies,
    background services, accounts, or infrastructure without a clear
    user benefit.

## 3. Problem Statement

Many music applications are designed around streaming services,
accounts, subscriptions, recommendations, and online availability. A
user who already has a collection of MP3 files may simply want a
dependable, attractive, fast application to play and organize those
files.

The product addresses these needs:

-   Play locally stored music without an internet connection.
-   Browse a collection without manually opening folders and files one
    by one.
-   Find a track quickly, even in a large library.
-   Create and manage playlists and a playback queue.
-   See useful track information and album artwork.
-   Keep personal music files under the user's control.
-   Optionally use cloud storage for backup or synchronization in a
    later, explicitly enabled capability.
-   Install or run the application locally without needing a hosted web
    service.

## 4. Target Users and Primary Use Cases

### 4.1 Primary user

A Windows PC user who owns or has permission to use a collection of
digital music files, especially MP3 files, and wants a fast, attractive
desktop player.

### 4.2 User needs

-   I need to point the application at my music folder and have it build
    a usable library.
-   I need to play a song with as few steps as possible.
-   I need to search by title, artist, album, or other useful metadata.
-   I need to create playlists and control the order of songs.
-   I need the application to remember my library and preferences after
    closing.
-   I need it to continue working when I am offline.
-   I need it to avoid changing or deleting my original music files.
-   I need it to remain responsive while scanning or processing a large
    collection.
-   I may want an optional way to back up or synchronize selected data
    in the future.

### 4.3 Main usage scenarios

1.  First launch: choose one or more music folders and build the
    library.
2.  Daily listening: open the app, choose a song or playlist, and play.
3.  Discovery within owned music: search by title, artist, or album
    metadata and filter the library.
4.  Personal organization: create playlists and reorder the queue.
5.  Library maintenance: rescan folders when music is added, moved, or
    removed.
6.  Offline use: use all local playback and local-library features
    without network access.
7.  Optional cloud use (future/subject to approval): back up or
    synchronize selected user data without making cloud access
    mandatory.

## 5. Product Scope

### 5.1 In scope for the core product

-   Windows desktop application.
-   Local music folder selection and management.
-   Local music library indexing.
-   MP3 playback as the initial required audio format.
-   Reading available audio metadata and embedded artwork.
-   Library browsing.
-   Search and filtering.
-   Playback controls.
-   Playback queue.
-   Playlists.
-   Recently played history.
-   Persistent user settings and library state.
-   Rescanning and handling missing or moved files.
-   Attractive Now Playing experience.
-   Keyboard shortcuts for common playback actions.
-   Clear loading, empty, error, and unavailable-file states.
-   GitHub-hostable source project that can be downloaded as a ZIP and
    run locally by following documented setup instructions.

### 5.2 Potential later scope (not automatically approved)

These capabilities may be considered after the core application is
stable:

-   Optional cloud backup of playlists, settings, and listening data.
-   Optional cloud backup or synchronization of music files.
-   Remote access to a user's own music library.
-   Lyrics display and synchronized lyrics.
-   Audio equalizer and user presets.
-   Crossfade and gapless playback.
-   Audio visualizers.
-   Mini-player or always-on-top mode.
-   Global media-key integration.
-   Additional audio formats such as FLAC, WAV, AAC, and OGG.
-   Multiple user profiles.
-   Mobile companion application.
-   Multi-device library synchronization.
-   Smart playlists and advanced library rules.

Each proposed feature must be reviewed for product value, performance
impact, privacy implications, licensing, and maintenance cost before
inclusion.

### 5.3 Explicitly out of scope for the initial product

-   Becoming a public music streaming service.
-   Hosting or distributing commercial music.
-   Providing a catalogue of copyrighted songs.
-   Scraping music from streaming platforms or video sites.
-   Requiring a paid subscription.
-   Requiring a user account for local playback.
-   Requiring an internet connection for core features.
-   Building a social network, public profiles, follows, comments, or
    sharing feed.
-   Recommending or downloading music from unauthorized sources.
-   Uploading a user's library automatically.
-   Modifying, moving, renaming, transcoding, or deleting original files
    without explicit user action and clear confirmation.
-   A browser-based product as the primary experience.
-   macOS or Linux support in the initial release.

## 6. Platform and Product Constraints

### 6.1 Platform

-   The initial supported platform is Windows 10 (version 22H2) and
    Windows 11 desktop, subject to testing with the selected Tauri 2 and
    WebView2 dependencies.
-   The product must not be designed as a website that happens to run in
    a browser.
-   The app should behave like a desktop application, including normal
    window behavior, local filesystem access through approved
    application permissions, and persistent local data.
-   Any platform-specific limitations discovered during testing must be
    documented clearly.

### 6.2 Distribution

-   The source code will be maintained in a GitHub repository.
-   A user should be able to download the repository as a ZIP, extract
    it, follow the README, and run/build the application locally.
-   The repository must not contain the user's music collection, private
    credentials, cloud tokens, API keys, or personal database.
-   The README must clearly state prerequisites, setup steps, run
    commands, build commands, and troubleshooting steps.
-   A future release may provide a packaged Windows installer or
    portable build. This is a distribution decision, not a requirement
    to bundle music files.

### 6.3 Technology decisions

The exact application framework, programming languages, audio engine,
database, and packaging tools are intentionally not fixed by this PRD.
They must be evaluated and documented in `architecture.md`.

Technology selection must prioritize:

-   Fast startup and low idle resource usage.
-   Reliable audio playback.
-   Efficient filesystem scanning and metadata extraction.
-   Responsive search and browsing for large libraries.
-   Safe Windows filesystem access.
-   Maintainability and modularity.
-   Local execution and straightforward GitHub ZIP setup.
-   Minimal dependency and operational overhead.

## 7. Core Product Experience

### 7.1 First launch

On first launch, the application should introduce itself briefly and
guide the user to select a music folder.

Expected behavior:

1.  Display a clear welcome/empty-library screen.
2.  Offer an obvious action to select a music folder or individual audio
    files.
3.  Explain what folder access is used for.
4.  Allow the user to select one or more folders, if supported by the
    implementation.
5.  Scan the selected folders to discover candidate audio files and
    extract embedded metadata and artwork without freezing the interface.
6.  Detect potential duplicates and present an **Import Review**
    interface allowing title and artwork overrides (stored as app-level
    overrides without modifying original files).
7.  Add only user-confirmed tracks to the library.
8.  Persist the selected folder paths and library index.
9.  Present a useful empty or error state if no supported files are
    found.

The app must not silently scan unrelated parts of the computer, and must
never silently import newly detected tracks from monitored folders
without user confirmation. It should scan only folders the user selects
and any explicitly configured subfolders.

### 7.2 Returning launch

On subsequent launches:

-   Restore the previous library and user preferences.
-   Avoid a full, blocking rescan when a saved index can be reused.
-   Check for changes efficiently where feasible.
-   Make the library usable as quickly as possible.
-   If a background scan is needed, keep browsing and playback
    responsive.
-   Clearly indicate if a track is unavailable because its source file
    was moved, renamed, disconnected, or deleted.

### 7.3 Main application areas

The initial primary navigation consists of four destinations:

-   **Home:** personal dashboard with featured hero, recently added,
    your playlists, recently played, and local listening highlights.
-   **Your Library:** all indexed tracks in a list-first view (with
    grid/sort/filter options).
-   **Playlists:** user-created and local smart playlists.
-   **Recently Played:** a history of tracks played by the user.

Additional application areas:

-   **Now Playing / Immersive Player:** persistent playback bar and
    full-screen immersive view with current track, artwork, playback
    controls, and metadata.
-   **Settings:** library folders, playback preferences, appearance
    preferences, and future cloud settings.

Dedicated **Albums**, **Artists**, and **Favorites** navigation pages
are intentionally omitted in version 1; artist and album metadata
remain indexed for displaying and searching tracks. The final
navigation arrangement and visual composition are defined in
`design.md`.

## 8. Functional Requirements

Requirement priority: - **P0 --- Must have:** essential for the first
usable release. - **P1 --- Should have:** important, but can follow the
initial core if necessary. - **P2 --- Could have:** optional
enhancement. - **Future --- Not part of initial implementation without
approval.**

### 8.1 Library folder management

**FR-LIB-001 --- Select music folder (P0)**\
The user must be able to select a local folder containing music.

**FR-LIB-002 --- Persist selected folders (P0)**\
The application must remember selected folder paths across restarts.

**FR-LIB-003 --- Multiple folders (P1)**\
The product should support adding more than one music folder.

**FR-LIB-004 --- Remove a folder from the library (P0)**\
The user must be able to stop indexing a selected folder. Removing a
folder from the app must not delete the folder or its files.

**FR-LIB-005 --- Recursive scanning (P0)**\
The application should discover supported audio files inside selected
folders and their subfolders, subject to user-configurable exclusions if
those are introduced.

**FR-LIB-006 --- Supported file filtering (P0)**\
The initial required format is MP3. Unsupported files must be ignored or
reported clearly, not treated as playable tracks.

**FR-LIB-007 --- Rescan library (P0)**\
The user must be able to initiate a library rescan.

**FR-LIB-008 --- Incremental updates (P1)**\
Where technically reliable, the application should detect added,
changed, moved, and removed files without unnecessarily reprocessing the
entire library.

**FR-LIB-009 --- Safe indexing (P0)**\
Indexing must not modify original music files.

**FR-LIB-010 --- Duplicate handling (P1)**\
The app should avoid presenting the same physical file multiple times
merely because scanning overlaps through configured folders. Distinct
files with identical titles must remain distinct unless the user chooses
otherwise.

**FR-LIB-011 --- Missing files (P0)**\
If an indexed file no longer exists at its stored path, mark it
unavailable and provide a clear state. Do not silently delete playlists
or listening history that reference it.

**FR-LIB-012 --- Scan progress (P0)**\
The UI must communicate that scanning is underway and, where practical,
show progress or a useful status. Scanning must not block the UI thread.

### 8.2 Track metadata and artwork

**FR-META-001 --- Read metadata (P0)**\
Read available metadata from supported audio files, including title,
artist, album, track number, duration, and other useful tags when
present.

**FR-META-002 --- Metadata fallback (P0)**\
If metadata is absent or invalid, use a sensible fallback such as the
filename for the track title. Do not crash or hide the track because
tags are incomplete.

**FR-META-003 --- Embedded artwork (P1)**\
Where available and supported, extract or display embedded album
artwork.

**FR-META-004 --- Artwork fallback (P1)**\
When artwork is unavailable, display a consistent default artwork
treatment.

**FR-META-005 --- Preserve source metadata (P0)**\
Reading metadata must not rewrite tags or alter the original file.

**FR-META-006 --- Metadata refresh (P1)**\
A rescan should be able to update indexed metadata when the underlying
file changes.

**FR-META-007 --- Metadata quality (P1)**\
The UI should handle missing artist/album values gracefully and avoid
displaying confusing placeholders as if they were real metadata.

### 8.3 Music playback

**FR-PLAY-001 --- Play track (P0)**\
The user must be able to start playback from a track row or track detail
view.

**FR-PLAY-002 --- Pause and resume (P0)**\
The user must be able to pause and resume the current track.

**FR-PLAY-003 --- Next and previous (P0)**\
The user must be able to move to the next or previous track in the
active playback context.

**FR-PLAY-004 --- Seek (P0)**\
The user must be able to seek within the current track using a progress
control.

**FR-PLAY-005 --- Volume (P0)**\
The user must be able to adjust playback volume and mute/unmute.

**FR-PLAY-006 --- Playback status (P0)**\
The UI must accurately show whether playback is playing, paused,
loading, stopped, or failed.

**FR-PLAY-007 --- Track completion (P0)**\
When a track ends, the player should continue according to the active
queue and repeat/shuffle settings.

**FR-PLAY-008 --- File unavailable during playback (P0)**\
If a file cannot be opened or becomes unavailable, show a useful error
and allow the user to continue to another track. Do not crash the
application.

**FR-PLAY-009 --- Playback continuity (P0)**\
Library scanning, metadata extraction, artwork loading, and UI
navigation must not cause avoidable audio interruptions.

**FR-PLAY-010 --- Playback state persistence (P1)**\
The app should remember useful playback context, such as the last active
track and position, where appropriate. Resume behavior must be
predictable and must not unexpectedly start audio after launch without
the user's intended setting.

**FR-PLAY-011 --- Output device behavior (P1)**\
The app should behave gracefully when Windows audio output devices
change or become unavailable.

**FR-PLAY-012 --- Format handling (P0)**\
MP3 playback is mandatory for the initial release. Additional formats
require an explicit scope decision and must be documented.

### 8.4 Playback queue

**FR-QUEUE-001 --- Add to queue (P0)**\
The user must be able to add a track to the active queue.

**FR-QUEUE-002 --- Play next (P1)**\
The user should be able to place a track immediately after the current
track.

**FR-QUEUE-003 --- View queue (P0)**\
The user must be able to inspect upcoming tracks.

**FR-QUEUE-004 --- Remove queued track (P0)**\
The user must be able to remove an item from the queue without deleting
its source file.

**FR-QUEUE-005 --- Reorder queue (P1)**\
The user should be able to reorder upcoming tracks.

**FR-QUEUE-006 --- Clear queue (P0)**\
The user must be able to clear upcoming queue items.

**FR-QUEUE-007 --- Queue integrity (P0)**\
Queue operations must not modify the underlying library or original
files.

**FR-QUEUE-008 --- Queue and playback context (P0)**\
The application must define predictable behavior when a user starts
playback from a track, album, artist, playlist, or search result. The
active playback context should be clear.

### 8.5 Playlists

**FR-PL-001 --- Create playlist (P0)**\
The user must be able to create a playlist with a name.

**FR-PL-002 --- Rename playlist (P0)**\
The user must be able to rename a playlist.

**FR-PL-003 --- Delete playlist (P0)**\
The user must be able to delete a playlist. This must never delete music
files.

**FR-PL-004 --- Add tracks (P0)**\
The user must be able to add tracks to a playlist.

**FR-PL-005 --- Remove tracks (P0)**\
The user must be able to remove tracks from a playlist without deleting
the original files.

**FR-PL-006 --- Playlist order (P0)**\
The playlist must preserve the user's track order.

**FR-PL-007 --- Empty playlists (P0)**\
An empty playlist must have a helpful empty state and an obvious way to
add music.

**FR-PL-008 --- Missing playlist tracks (P0)**\
If a source file becomes unavailable, retain the playlist entry and mark
it unavailable rather than silently removing it.

**FR-PL-009 --- Persistent playlists (P0)**\
Playlists must remain available after the application closes and
reopens.

### 8.6 Recently played history

**FR-HIST-001 --- Recently played (P1)**\
The application should record recently played tracks.

**FR-HIST-002 --- Persistent history (P1)**\
Recently played history should persist across restarts.

**FR-HIST-003 --- Clear history (P1)**\
The user should be able to clear listening history.

**FR-HIST-004 --- Privacy (P0)**\
Listening history must remain local unless the user explicitly enables a
future synchronization feature.

### 8.7 Search and browsing

**FR-SEARCH-001 --- Library search (P0)**\
The user must be able to search indexed tracks.

**FR-SEARCH-002 --- Search fields (P0)**\
Search should cover available title, artist, and album metadata. Other
fields may be added if useful.

**FR-SEARCH-003 --- Responsive results (P0)**\
Search results must update without freezing the interface.

**FR-SEARCH-004 --- Empty results (P0)**\
Show a clear no-results state and allow the user to clear or change the
query.

**FR-SEARCH-005 --- Search selection (P0)**\
The user must be able to start playback or add a result to a queue or
playlist.

**FR-BROWSE-001 --- Browse tracks (P0)**\
The user must be able to view the full indexed track collection.

*(Note: Dedicated Albums and Artists browsing pages are intentionally
omitted in v1; artist and album metadata remain displayed in track rows
and searchable via `FR-SEARCH-002`.)*

**FR-BROWSE-004 --- Sorting (P1)**\
The user should be able to sort useful library views by fields such as
title, artist, album, and date added, where available.

**FR-BROWSE-005 --- Stable identity (P0)**\
Tracks must be identified by stable internal records and source-file
identity, not by title alone. Two songs can have the same title.

### 8.8 User settings

**FR-SET-001 --- Persist settings (P0)**\
User preferences must persist across restarts.

**FR-SET-002 --- Library settings (P0)**\
The user must be able to view and manage configured music folders.

**FR-SET-003 --- Appearance setting (P1)**\
The application should offer a deliberate appearance preference if
multiple themes are implemented. The initial theme and exact styling are
defined in `design.md`.

**FR-SET-004 --- Playback settings (P1)**\
Playback-related preferences should be grouped in a clear settings area.

**FR-SET-005 --- Reset settings (P1)**\
If a reset option is provided, explain what will be reset and
distinguish preferences from library files and music files.

**FR-SET-006 --- No destructive ambiguity (P0)**\
Any operation that removes app data must clearly explain its effect. The
app must never imply that removing a library entry deletes the actual
music file.

### 8.9 Cloud capabilities --- optional future subsystem

Cloud storage has been discussed as a possible free or low-cost optional
capability. No provider, free-tier assumption, cloud feature set, or
cloud architecture is approved by this PRD yet.

**FR-CLOUD-001 --- Optional only (P0)**\
The core application must function without a cloud account, cloud
credentials, or network connection.

**FR-CLOUD-002 --- Explicit consent (P0)**\
No files, library metadata, playlists, history, or settings may be
uploaded unless the user explicitly enables and configures the relevant
cloud feature.

**FR-CLOUD-003 --- No secret in repository (P0)**\
Cloud credentials and tokens must never be committed to GitHub or
embedded in distributable source code.

**FR-CLOUD-004 --- Clear upload scope (P0)**\
If cloud backup is implemented, show exactly what categories of data
will be uploaded and allow the user to choose the scope.

**FR-CLOUD-005 --- Failure isolation (P0)**\
Cloud failures must not interrupt local playback or corrupt local
library data.

**FR-CLOUD-006 --- Provider abstraction (Future)**\
If cloud storage is approved, avoid coupling the core music library to a
single provider where practical. Provider-specific behavior belongs
behind a defined service boundary.

**FR-CLOUD-007 --- Cost and quota transparency (Future)**\
Show relevant storage usage, transfer limits, sync status, and possible
charges. Never describe a provider as permanently free unless that is
verified and remains accurate.

**FR-CLOUD-008 --- Conflict handling (Future)**\
If synchronization is implemented, define deterministic conflict
handling for playlists, settings, metadata, and file changes. Do not
silently overwrite user data.

**FR-CLOUD-009 --- Private by default (P0)**\
Cloud objects must not be made publicly accessible by default.

**FR-CLOUD-010 --- Cloud is not streaming by assumption (P0)**\
The existence of cloud storage does not mean the product should stream
every song from the cloud. Remote streaming is a separate product
decision requiring explicit approval.

## 9. User Experience Requirements

### 9.1 General experience

-   The application should feel immediate and stable.
-   Common actions should be reachable without navigating through
    multiple layers.
-   The current playing track and playback state should be easy to
    identify.
-   The user should not need to understand technical concepts such as
    indexing, database records, or file metadata to use the app.
-   Feedback should be clear but unobtrusive.
-   Empty, loading, error, and success states must be intentionally
    designed.
-   Destructive actions must be clearly distinguished from reversible
    actions.

### 9.2 Playback controls

The persistent playback area should make the following actions easy to
reach:

-   Previous track.
-   Play/pause.
-   Next track.
-   Current track title and artist.
-   Playback progress and seeking.
-   Volume.
-   Queue access.

The final layout, control sizes, states, and visual behavior are defined
in `design.md`.

### 9.3 Interaction consistency

-   The same action should behave consistently wherever it appears.
-   Track context actions should be predictable.
-   Double-click, single-click, and keyboard interactions must not
    conflict.
-   Focus and keyboard navigation should be supported for important
    controls.
-   Loading feedback must not block unrelated interaction.

### 9.4 Accessibility and usability

-   Text and controls must have sufficient contrast.
-   Interactive controls must have understandable labels or accessible
    names.
-   Important actions must not rely on color alone.
-   Keyboard focus must be visible.
-   Motion should be restrained and should not obstruct use.
-   Respect relevant Windows accessibility and reduced-motion
    preferences where feasible.

## 10. Performance and Reliability Requirements

Performance is a defining product requirement, not a final optimization
task. The implementation must measure performance on representative
Windows hardware and a realistically sized music library.

The following are initial product targets, not claims about an existing
implementation. They should be validated and refined during architecture
and testing.

  -----------------------------------------------------------------------
  Area                                Initial target
  ----------------------------------- -----------------------------------
  Cold application startup            Usable main window within 2 seconds
                                      on a representative SSD-based
                                      Windows PC

  Warm startup                        Usable main window within 1 second
                                      where practical

  Cached library display              Show the previously indexed library
                                      without waiting for a full scan

  Search                              Typical local search response
                                      within 150 ms for a library of
                                      10,000 indexed tracks

  Playback initiation                 Begin playback within 500 ms for a
                                      normal locally available MP3 on
                                      representative hardware

  UI responsiveness                   No visible freeze during scanning,
                                      metadata extraction, artwork
                                      loading, or search

  Idle resource use                   Keep background CPU and memory
                                      usage low when no work is occurring

  Long-session stability              No progressive memory growth or
                                      playback degradation during
                                      extended listening

  Offline operation                   Core features remain usable without
                                      network access
  -----------------------------------------------------------------------

### 10.1 Performance rules

-   Never perform large filesystem scans on the UI thread.
-   Avoid repeatedly parsing the same metadata when a valid cached
    result exists.
-   Avoid loading every full-size artwork image into memory at once.
-   Use appropriate caching and bounded resource usage.
-   Debounce search input where needed without making search feel
    delayed.
-   Avoid unnecessary polling and background loops.
-   Do not re-render or reload the entire application for small state
    changes.
-   Avoid blocking playback on database writes, artwork extraction, or
    cloud operations.
-   Use asynchronous work and cancellation where appropriate.
-   Do not trade data integrity for a superficial benchmark improvement.
-   Measure before adding complex optimization layers.

### 10.2 Reliability

-   A malformed or partially corrupted audio file must not crash the
    app.
-   Missing folders and disconnected drives must be handled gracefully.
-   A failed scan must not destroy the last valid library index.
-   An interrupted app shutdown must not leave the database in an
    unusable state.
-   Playback errors must be recoverable.
-   Database migrations must preserve user data.
-   Cloud errors, if a cloud subsystem is later implemented, must be
    isolated from local functionality.

## 11. Data and Persistence Requirements

The application will need persistent local data for at least:

-   Configured music folder paths.
-   Indexed track records and metadata.
-   Stable references to source files.
-   Playlists and playlist ordering.
-   Recently played history, if implemented.
-   User settings.
-   Optional cached artwork or artwork references.
-   Schema/version information for safe migrations.

### 11.1 Original music files

-   The user's music files remain in their existing locations.
-   The app should reference files rather than requiring a duplicate
    managed copy.
-   The app must not rename, move, delete, overwrite, or modify the
    source audio files as part of normal indexing or playback.
-   If a future feature intentionally changes a source file, it requires
    explicit user action, a clear explanation, and appropriate
    safeguards.

### 11.2 Data integrity

-   Persist user-created playlists reliably.
-   Use stable identifiers for tracks and playlist entries.
-   Do not rely on a track title as a unique identifier.
-   Handle missing source files without destroying user-created
    organization.
-   Include a safe database migration strategy in `architecture.md`.
-   Define what happens when a selected music folder is moved or becomes
    unavailable.

### 11.3 Backup and export

A basic export/import strategy for playlists and app data is a possible
later enhancement. It is not a substitute for protecting the original
music files. Any export format should be documented and should avoid
exposing private credentials.

## 12. Security and Privacy Requirements

-   Local playback must not require account registration.
-   The app must not upload user data without explicit consent.
-   No API key, password, token, or cloud secret may be committed to the
    repository.
-   Treat filenames, metadata, embedded artwork, and other file contents
    as untrusted input.
-   Validate file paths and handle unusual filenames safely.
-   Avoid executing or interpreting content from music files as code.
-   Use least-privilege filesystem access consistent with the selected
    Windows framework.
-   Do not expose a local network server or remote control endpoint
    unless explicitly required and secured.
-   Provide clear information about any future network activity.
-   Do not collect telemetry by default. Any future telemetry requires a
    separate privacy decision and transparent user consent.

## 13. Error States and Edge Cases

The product must explicitly handle at least the following cases:

1.  No music folder has been selected.
2.  Selected folder contains no supported audio files.
3.  Folder cannot be accessed due to permissions.
4.  Selected drive is disconnected.
5.  A track was moved, renamed, or deleted outside the app.
6.  Audio file is corrupt or unsupported.
7.  Metadata is missing or malformed.
8.  Embedded artwork is absent or invalid.
9.  Two different tracks have the same title.
10. The same physical file is discovered through overlapping folder
    selections.
11. The database is missing, outdated, or requires migration.
12. The app is closed while a scan is running.
13. The user starts playback while a scan is running.
14. A cloud request fails or the network is unavailable, if cloud
    features exist.
15. The user removes a library folder that contains tracks in playlists.
16. A playlist contains tracks whose source files are unavailable.
17. The audio output device changes or disappears.
18. The user opens the app with no internet connection.
19. A file path contains Unicode characters, spaces, or unusual but
    valid characters.
20. A very large music collection causes prolonged scanning or high
    resource usage.

Every user-visible error should explain what happened in plain language
and, where possible, offer a safe next action.

## 14. Keyboard and Windows Integration

The initial release should support useful keyboard shortcuts for common
playback and navigation actions. Exact shortcut assignments must be
documented before implementation and must avoid conflicts with standard
Windows behavior.

Potential shortcuts include:

-   Play/pause.
-   Next track.
-   Previous track.
-   Volume up/down.
-   Search focus.
-   Queue visibility.
-   Navigation between major library sections.

Windows media keys, taskbar integration, notifications, and system media
controls are desirable enhancements, but their priority and
implementation are to be decided in architecture and later product
planning.

## 15. Acceptance Criteria for the Initial Usable Release

The initial release is not complete until all P0 criteria below are
demonstrated.

### 15.1 Setup and library

-   [ ] The application launches on the supported Windows environment.
-   [ ] The user can select a local music folder.
-   [ ] The application scans the selected folder and discovers MP3
    files.
-   [ ] The interface remains responsive during scanning.
-   [ ] The library remains available after restarting the application.
-   [ ] The application does not modify original music files.
-   [ ] The user can rescan and can remove a folder from the app without
    deleting its contents.

### 15.2 Playback

-   [ ] The user can play an MP3 from the library.
-   [ ] Pause and resume work.
-   [ ] Next and previous work according to the active playback context.
-   [ ] Seeking works.
-   [ ] Volume adjustment works.
-   [ ] Track completion advances correctly through the active queue.
-   [ ] An unavailable or invalid file produces a recoverable error.
-   [ ] Scanning and browsing do not cause avoidable playback
    interruption.

### 15.3 Library and organization

-   [ ] Search finds tracks by available title, artist, and album
    metadata.
-   [ ] Search remains responsive for the target test library.
-   [ ] The user can create, rename, and delete playlists.
-   [ ] The user can add and remove tracks from playlists.
-   [ ] Playlist ordering persists after restart.
-   [ ] Missing files do not silently erase playlist entries.

### 15.4 Persistence and offline behavior

-   [ ] Settings persist after restart.
-   [ ] The indexed library is restored without requiring a full
    blocking rescan.
-   [ ] The app can play local music with the internet disconnected.
-   [ ] Core local features do not depend on cloud credentials or a
    remote service.
-   [ ] A cloud failure, if optional cloud functionality is later added,
    cannot break local playback.

### 15.5 Distribution and maintainability

-   [ ] The repository can be downloaded as a ZIP.
-   [ ] The README explains prerequisites and how to run the project
    locally.
-   [ ] No user music files or private credentials are committed.
-   [ ] The project builds using the documented process.
-   [ ] The code is organized into documented modules with clear
    boundaries.
-   [ ] Automated or repeatable tests cover critical library,
    persistence, and playback behavior to the extent supported by the
    architecture.

## 16. Quality Assurance Expectations

Testing should cover both normal workflows and failure conditions.

### 16.1 Representative test libraries

Use synthetic or legally usable test audio assets. Do not commit the
user's personal music collection.

Test at least:

-   A small library (approximately 50 tracks).
-   A medium library (approximately 1,000 tracks).
-   A larger performance library (approximately 10,000 tracks).
-   Files with missing metadata.
-   Files with embedded artwork and files without artwork.
-   Duplicate titles and different versions of the same song.
-   Unicode and unusual valid filenames.
-   Missing, moved, and inaccessible files.
-   Invalid or corrupted audio samples.

### 16.2 Test categories

-   Unit tests for metadata parsing, library rules, playlist behavior,
    and state transformations.
-   Integration tests for filesystem indexing and persistence.
-   Playback tests for play/pause, seek, track transitions, and failure
    recovery.
-   UI tests for key user workflows where feasible.
-   Performance tests for startup, scanning, search, and memory
    behavior.
-   Regression tests for every fixed bug.

### 16.3 Definition of done

A feature is not complete merely because it appears in the UI. It is
complete when:

1.  Its behavior matches this PRD.
2.  It follows the design system.
3.  It fits the documented architecture and module boundaries.
4.  It handles expected errors and edge cases.
5.  Its data persists correctly when applicable.
6.  It has appropriate tests or a documented reason tests are not
    feasible.
7.  It does not introduce unacceptable performance regressions.
8.  Relevant documentation is updated.
9.  The feature has been manually verified in the Windows application.

## 17. Product Decisions and Open Questions

The following are intentionally unresolved. The AI agent must not
silently decide these on the user's behalf when they materially affect
implementation.

  -----------------------------------------------------------------------
  Decision                Current status          Required resolution
  ----------------------- ----------------------- -----------------------
  Product name and        Decided: AURELIS        Final logo artwork
  branding                                        pending; use temporary
                                                  placeholder until
                                                  supplied

  Desktop framework       Selected: Tauri 2       Documented in
                                                  `architecture.md`

  Programming languages   Selected: Rust +        Documented in
                          HTML/CSS/vanilla JS     `architecture.md`

  Audio playback engine   Candidate: `symphonia`  Verify MP3 reliability,
                          + `cpal`                seeking, and Windows
                                                  device behavior via PoC

  Local database          Selected: SQLite        Documented in
                          (`rusqlite`)            `architecture.md`

  Minimum Windows version Decided: Windows 10     Subject to testing with
                          (22H2) and Windows 11   selected Tauri 2 and
                                                  WebView2 dependencies

  Initial theme and       Finalized               Defined in `design.md`
  visual direction                                (system-font fallbacks
                                                  until font files
                                                  supplied)

  Multiple music folders  Desired, priority P1    Confirm final UX

  Additional audio        MP3 is mandatory        Decide whether to
  formats                 initially               include more formats in
                                                  v1

  Lyrics                  Future possibility      Not part of initial
                                                  release

  Equalizer               Designed in dock;       Implement only after
                          staged after core       core playback and DSP
                          playback                feasibility are verified

  Crossfade/gapless       Designed in dock;       Implement only after
  playback                staged after core       reliable basic playback
                          playback                and buffering are
                                                  verified

  Cloud provider          Not selected            Research current
                                                  pricing, limits,
                                                  regions, and terms

  Cloud backup scope      Not decided             Decide whether to back
                                                  up playlists/settings,
                                                  music files, or both

  Cross-device            Not decided             Define conflict and
  synchronization                                 identity model before
                                                  implementation

  Installer vs portable   Not decided             Choose release
  distribution                                    packaging approach

  Global media keys       Not decided             Evaluate Windows
                                                  integration and
                                                  priority
  -----------------------------------------------------------------------

## 18. Success Metrics

The product should be evaluated using observable behavior rather than
vague claims.

### 18.1 Core success measures

-   Time from launch to usable library.
-   Time from selecting a track to audible playback.
-   Search response time at defined library sizes.
-   Time and resource usage for initial and incremental scans.
-   UI responsiveness while background work is active.
-   Memory and CPU usage during idle and extended playback.
-   Playback failure rate across supported MP3 test files.
-   Data integrity across application restarts and interrupted
    operations.
-   Successful offline use of core functionality.

### 18.2 Product quality signals

-   A first-time user can select a folder and play a song without
    technical assistance.
-   A returning user can resume using the library without waiting for a
    full scan.
-   A user can create a playlist and find it after restarting.
-   A user can disconnect the internet and continue listening.
-   A user can remove a folder from the library without risking source
    files.
-   The app remains stable during long listening sessions.

## 19. Relationship to the Other Project Documents

This PRD is one of four foundational project documents.

### `product-requirements.md` --- What and why

Defines product goals, user needs, scope, features, requirements,
constraints, priorities, and acceptance criteria.

### `design.md` --- How it looks and behaves visually

Defines visual identity, colors, typography, spacing, component
specifications, interaction states, and consistent UI rules.

### `architecture.md` --- How it is structured and works technically

Defines the selected technology stack, application structure, modules,
responsibilities, interfaces, data flow, persistence, filesystem access,
playback integration, and optional cloud boundaries.

### `ai-agent.md` --- How AI coding agents must work

Defines agent responsibilities, repository rules, coding standards,
testing expectations, documentation discipline, and prohibited
shortcuts.

If these documents appear to conflict:

1.  Do not silently ignore the conflict.
2.  Identify the exact conflicting statements.
3.  Ask for clarification when the conflict affects product behavior or
    a consequential technical decision.
4.  Once a decision is approved, update the relevant documents so they
    agree.

## 20. Final Product Definition

The initial product is a **Windows-only, extremely fast, local-first
desktop music player** for a user's own MP3 collection.

Its core job is to make local music effortless: index selected folders
with user-confirmed import review, present a polished library, find
tracks quickly, play reliably, and provide useful personal organization
through playlists and queue management.

The application must be useful without an account, internet connection,
subscription, or cloud provider. Optional cloud functionality may extend
the product later, but must never compromise local playback, user
privacy, data ownership, or performance.

**The first release succeeds when a user can download the project, run
it on Windows, select a folder of MP3 files, and enjoy a fast,
dependable, polished music player---with their music remaining theirs.**
