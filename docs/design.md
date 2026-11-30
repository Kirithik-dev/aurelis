# AURELIS — Design System

**Status:** Consolidated design specification; ready for implementation\
**Version:** 1.2\
**Platform:** Windows 10 (version 22H2) and Windows 11 desktop\
**Product direction:** Premium, cinematic, local-first music player

## 1. Purpose and principles

This document defines the visual identity, interface structure,
component behaviour, interactions, and interface states for the Windows
desktop music player.

The product is a personal, local-first music player. It should feel
fast, deliberate, elegant, and enjoyable without resembling an
advertising-heavy streaming service.

Principles: 1. **Cinematic, not cluttered.** Use expressive artwork and
atmospheric details while keeping everyday controls clear. 2. **Premium
through restraint.** Champagne accents, thin outlines, careful spacing,
and controlled motion; avoid excessive glow and decoration. 3.
**Local-first and user-controlled.** Music stays on the user's computer.
Import, scanning, metadata changes, and notifications respect consent.
4. **Fast by default.** Avoid blocking the interface. Show cached
library content promptly and run long operations in the background where
practical. 5. **Consistent interaction.** Shared controls, icons,
states, spacing, and animation rules behave consistently. 6.
**Accessible.** Keyboard navigation, visible focus, readable contrast,
tooltips, and reduced-motion support.

## 2. Brand identity

### Personality

Minimal, elegant, premium, cinematic, calm, and confident.

### Logo direction

The selected direction is a premium emblem using metallic champagne-gold
and silver on a deep dark background, with a circular badge/ring,
simplified silver play-like motif, and gold equalizer detail. Simplify
appropriately for Windows icon sizes: 16×16, 32×32, and 256×256.

The official product name is **AURELIS**. "AUREUM" was an exploration label only and must **not** be used.

#### Selected emblem — visual specification

The selected logo direction is concept 04: a premium circular emblem
designed first as the Windows application icon. Its visual ingredients
are:

- A clean circular badge or metallic ring.
- A simplified silver play-inspired central motif.
- A restrained champagne-gold equalizer detail.
- A deep Obsidian/near-black field behind the emblem.
- A metallic champagne-gold and silver finish, with controlled highlights
  rather than bright, plastic-looking gradients.

The emblem must remain recognisable at 16×16 and 32×32 pixels. At small
sizes, remove fine engraving, tiny separators, and secondary highlights;
preserve only the outer silhouette and the central play/equalizer idea.
The 256×256 version may retain more metallic detail.

#### Logo usage rules

- Use the emblem on the app icon, loading/splash treatment, and compact
  application identity areas.
- Do not use the exploration label "AUREUM" in the logo or UI.
- Do not invent or generate replacement brand artwork during implementation.
- Keep clear space around the emblem; do not place text or controls against
  its outer ring.
- Prefer the emblem on Obsidian or another sufficiently dark surface.
- Do not recolour the emblem with unrelated accent colours.
- Avoid adding glow, bevels, or reflections that make the mark look overly
  ornamental.
- Prepare separate Windows icon outputs for 16×16, 32×32, and 256×256
  usage, with a simplified small-size variant where necessary.

**Asset status:** This document records the approved logo direction, not
the actual image file. Until the final logo artwork is supplied, use a
simple temporary logo placeholder without inventing replacement brand
artwork.

### Colour palette

  -----------------------------------------------------------------------
  Token                   Hex                     Intended use
  ----------------------- ----------------------- -----------------------
  Obsidian                `#0B0B0D`               Main background

  Deep Charcoal           `#141416`               Sidebar and primary
                                                  surfaces

  Warm Graphite           `#1D1B1A`               Cards and elevated
                                                  surfaces

  Champagne Peach         `#E8B088`               Primary accent, active
                                                  states, key actions

  Muted Bronze            `#302925`               Borders and subtle
                                                  active tints

  Warm Ivory              `#E9DDD2`               Primary text

  Soft Warm Grey          `#A99A91`               Secondary text and
                                                  metadata
  -----------------------------------------------------------------------

Obsidian is the main canvas. Deep Charcoal separates navigation and
utility surfaces. Warm Graphite is for cards and elevated panels.
Champagne Peach is reserved for meaningful emphasis. Muted Bronze
provides subtle boundaries. Warm Ivory is the high-priority text colour;
Soft Warm Grey is secondary. Contrast and accessibility must be verified
during implementation.

### Typography

  -----------------------------------------------------------------------
  Role                    Typeface                Usage
  ----------------------- ----------------------- -----------------------
  Display / brand         Josefin Sans            Brand text, major
                                                  headings, featured
                                                  track titles

  UI / functional         Inter                   Navigation, buttons,
                                                  metadata, search,
                                                  controls, settings
  -----------------------------------------------------------------------

Use Josefin Sans selectively. Inter carries most functional UI text.

#### Typography hierarchy

- **Brand / display:** Josefin Sans. Reserve it for the product identity,
  major page headings, featured track titles, and selected hero moments.
- **Page and section headings:** Josefin Sans, with restrained weights;
  headings should feel editorial rather than decorative.
- **Navigation and controls:** Inter. Prioritise clarity at compact desktop
  sizes.
- **Song metadata and supporting text:** Inter in Soft Warm Grey.
- **Numbers and playback metadata:** Inter with stable alignment so
  durations, timestamps, and values do not visually jump.

Do not use Josefin Sans for dense tables, settings descriptions, long
paragraphs, or small utility labels. Do not introduce a third typeface
without a deliberate design review. Until the final Josefin Sans and
Inter font files (with verified licences) are supplied, use appropriate
system-font fallbacks while keeping the CSS design tokens and font
architecture ready for the final assets.

### Colour application rules

- Obsidian is the default application canvas, not a colour used for every
  surface.
- Deep Charcoal distinguishes navigation and persistent utility regions.
- Warm Graphite separates cards, floating panels, and elevated content.
- Champagne Peach is a purposeful action/selection colour; avoid using it
  for large background fills.
- Muted Bronze is for subtle separators, borders, and low-emphasis active
  backgrounds.
- Warm Ivory is the primary readable text colour.
- Soft Warm Grey is for secondary labels and metadata, not critical
  instructions or disabled text that must remain readable.
- Artwork-derived colours may influence the immersive player atmosphere,
  but must not replace the core interface palette or reduce contrast.

### Iconography

-   Consistent, minimal thin-outline icons with uniform stroke weight.
-   Simple geometric silhouettes legible at small sizes.
-   Inactive icons use a subdued light tone; active icons use Champagne
    Peach.
-   Avoid chunky fills and unnecessary ornamentation.

## 3. Global application layout

The desktop frame consists of: 1. Slim left navigation rail. 2. Central
content area. 3. Right-side floating control dock. 4. Persistent
full-width cinematic playback bar at the bottom.

The central content remains the visual focus.

### Left navigation sidebar

Default: slim, icon-only rail.

On hover: - Expands to reveal navigation labels. - Uses a hybrid layout:
overlays a small portion of content while the content shifts just enough
to keep important elements unobstructed. - Expands and collapses
smoothly, without sudden layout jumps. - Returns to slim state when the
pointer leaves, while handling keyboard focus sensibly.

Navigation, in order: 1. Home 2. Your Library 3. Playlists 4. Recently
Played

Albums, Artists, and Favourites are intentionally omitted. Imported
music is the user's chosen personal collection, so a separate Favourites
destination is unnecessary.

### Right-side floating dock

-   Vertically centred on the right edge.
-   Always available; collapses into a small black handle/capsule when
    inactive and expands when approached or activated.
-   Medium width: comfortable icon spacing without bulk.
-   Sculpted capsule shape inspired by the selected visual reference.
-   Three icons visible at a time; additional icons are accessible by
    scrolling.
-   Mouse-wheel scrolling over the dock moves icons vertically inside
    the stationary shell; the shell itself does not move.
-   Smooth, predictable scrolling.

Expansion uses a morph: the small handle fluidly transforms into the
full capsule; icons appear naturally; reverse morph on collapse.

Dock icons, in order: 1. Volume 2. Equalizer 3. Audio Visualizer 4.
Playback Queue 5. Audio Enhancements 6. Quick Settings

Lyrics are excluded.

**Inactive state:** thin-outline icon in a subdued light tone.\
**Hover state:** icon gently brightens and scales slightly; subtle
champagne circular glow appears behind it; tooltip displays the icon
name.\
**Active state:** Champagne Peach icon, thin champagne outline ring, and
restrained glow.

Selecting an icon morphs the dock itself into its dedicated panel. The
panel retains the dock's visual identity. A small back control at the
bottom returns to the six-icon menu, morphing back into the dock.

## 4. Dock panel specifications

The visual design for all six dock panels is approved. Core playback must
be completed and verified first; **Equalizer**, **Audio Visualizer**, and
**Audio Enhancements** (normalization, crossfade, gapless) are
implemented only after their technical feasibility is demonstrated in
Windows audio testing. Never show a control as functional when its
backend is unavailable.

### Volume

-   Master volume slider.
-   Mute/unmute.
-   Audio output device selector where supported by the platform and
    audio backend.
-   Clear indication of selected output.
-   If a device disappears, show a recoverable notification and offer
    another available output.

### Equalizer

-   Frequency-band controls.
-   Built-in presets.
-   User-created custom profiles.
-   Reset-to-default action.
-   If equalization is unavailable for a playback path, explain the
    limitation rather than showing a nonfunctional control.

### Audio Visualizer

Selected style: **ambient particles**. - Enable/disable. - Intensity and
sensitivity controls. - Leave room for future visualizer styles, but do
not display unsupported styles as available. - Particles react to
frequency and intensity: gentle in quiet passages, more energetic in
intense passages. - Champagne Peach and Warm Ivory tones. - Adaptive
placement: particles spread across the immersive background but become
more concentrated around the artwork. Keep artwork legible and the
effect subtle.

### Playback Queue

Open as a compact floating panel, not a side panel, dedicated page, or
bottom drawer.

Include: - Currently playing and upcoming tracks. - Small artwork,
title, and duration. - Drag-and-drop reordering. - Remove individual
tracks. - Multi-select and bulk removal where practical. - Clear
queue. - Save current queue as a playlist. - Clear visual distinction
for the currently playing track.

Support both **Play Next** (insert immediately after current track) and
**Add to Queue** (append to end). Queue remains available while
navigating.

### Audio Enhancements

Offer available processing options such as loudness normalization,
crossfade, and gapless playback. Only expose features actually supported
by the playback engine and file path. Explain unavailable features
clearly, show enabled/disabled state, and never imply processing is
active when it is not.

### Quick Settings

Fast access to: - Theme and appearance. - Startup behaviour. - Library
scanning preferences. - Notification preferences. - Playback defaults.

Expose common toggles and link to the relevant full Settings section for
advanced configuration.

## 5. Home dashboard

### Direction

A **cinematic personal dashboard** using only content from the user's
own library. Do not imply externally curated or streamed content.

### Featured hero

Split layout: - Large square album artwork on the left. - Song title and
metadata on the right. - Prominent Champagne Peach play action. - Subtle
dynamic lighting.

Dynamic behaviour: - While music is playing, show the current song. -
When idle, show a featured selection from the user's own library. - Use
smooth artwork and background transitions.

### Dashboard sections

Use a hybrid arrangement:

**Horizontal artwork-card rows** - Recently Added - Your Playlists

**Compact vertical song lists** - Recently Played - Popular in Your
Library

"Popular in Your Library" is based on local listening activity, not
external popularity rankings.

### Customization

Users can drag and drop sections to rearrange them, hide unwanted
sections, restore hidden sections, and retain their preferred
arrangement between sessions. Provide a sensible default ordering for
first launch.

## 6. Your Library

### Default view

Open in **list view** by default. Each compact row shows: - Small album
artwork on the left. - Song title and relevant metadata. - Duration on
the right.

Other views remain available.

### Customization

Support list and grid views, sorting by title/date added/duration and
other available file or metadata fields, filters, Recently Added, and
Recently Played. Keep the default experience simple.

### Song interaction

-   Single-click selects a song.
-   Hover reveals a small play button.
-   Clicking that button plays the song.
-   Double-click plays immediately and continues through the library in
    its current sort order.
-   Right-click opens a context menu with relevant song actions.

The current sort order must be respected when creating the playback
sequence from a double-click.

## 7. Music import and metadata

### Import methods

Support both: 1. Manual selection of individual audio files or folders.
2. Automatic monitoring of user-selected folders.

Do not scan the entire computer without explicit permission. Users can
add or remove monitored folders.

### New music detected

Do not silently import detected files. Detect new files, notify the
user, ask whether to add them, and proceed only after confirmation.

### Import review workflow

Before a song is stored: 1. Read embedded metadata automatically. 2.
Display an import preview. 3. Allow the user to change the song title.
4. Display existing embedded artwork, if present. 5. Allow the user to
upload/select replacement artwork. 6. Ask for import confirmation. 7.
Add the entry to the library only after confirmation.

Title and artwork changes are stored in the player's own library data.
Do not modify the original audio file's embedded metadata or artwork.

### Artwork

-   Use embedded artwork in the preview when available.
-   If missing, let the user upload an image.
-   Allow replacing existing artwork.
-   Store selected artwork separately from the original audio file.

### Audio format support

Aim for broad support, including common and less common formats where
technically practical. Actual support depends on the selected playback
engine and bundled/licensed decoders. Do not advertise a format as
supported until tested.

### Duplicate detection

Before import, detect possible duplicates and show a review list.
Compare more than title alone: use available file fingerprints,
metadata, duration, and other useful identifiers. Avoid treating
different versions, remixes, live recordings, or same-title files as
automatically identical.

For each suspected duplicate, allow: - Skip incoming file. - Import as a
separate copy. - Replace the existing library entry, with clear
confirmation and without overwriting the original audio file.

## 8. Playlists

### Creation

Support: 1. Empty playlist created manually. 2. Playlist created from
multiple selected songs. 3. Smart playlists that update based on local
rules.

Smart playlist examples: Most Played, Recently Added, Recently Played,
Never Played, Longest Tracks, and custom user-defined rules. Smart
playlists work locally without cloud services.

### Artwork

Default to an automatic collage made from the first four songs' artwork.
Allow switching to first-song artwork or custom uploaded artwork.
Automatic collage may update when playlist contents change; custom
artwork remains until replaced by the user.

### Editing

Support drag-and-drop reordering, adding/removing individual songs,
multi-select, bulk removal, and bulk movement between playlists.
Playlist operations must not modify or move original audio files.

## 9. Search

Provide three access methods using the same local search engine: 1.
**Quick Search:** keyboard-first floating search opened with `Ctrl + K`.
2. **Dashboard Search:** search bar at the top of Home that expands when
clicked. 3. **Dedicated Search Page:** full results interface with
sorting and filtering.

Search available local library data: song title, artist and album
metadata, playlist names, and other relevant indexed fields.

### Matching

Combine partial matching and smart fuzzy matching: - Exact matches rank
first. - Support partial titles and words. - Tolerate reasonable
spelling mistakes. - Handle different word ordering. - Keep results
relevant and responsive for large libraries.

Keyboard navigation is available in Quick Search.

## 10. Playback bar and immersive player

### Persistent playback bar

Use a full-width cinematic bar along the bottom.

Layout: - Left: album artwork and track details. - Centre: primary
playback controls. - Right: volume and secondary controls. - Progress
timeline with elapsed and total duration.

Use dark premium surfaces and restrained Champagne Peach highlights.

### Controls and modes

Include Previous, Play/Pause, Next, Shuffle, Repeat, and progress
seeking.

Support: - Standard shuffle. - Advanced shuffle settings, including
avoiding recently played tracks. - Repeat Off. - Repeat Track. - Repeat
Queue.

Advanced options belong in Settings.

### Immersive player

Clicking the album artwork in the playback bar opens a full-screen
immersive player with: - Large album artwork as centrepiece. - Song
title and artist. - Playback controls. - Progress timeline. - Champagne
Peach accents. - Smooth transition into and out of the view.

### Dynamic background

Adapt the immersive background to the current album artwork: - Extract
dominant colours. - Create a softly blurred or enlarged artwork
background. - Apply restrained gradients and atmospheric lighting. -
Maintain readable text and controls. - Transition smoothly when the
track changes.

The brand palette remains the interface anchor even when artwork changes
the atmosphere.

## 11. Playback queue behaviour

The queue is a floating panel. Support Play Next, Add to Queue,
drag-and-drop reordering, individual removal, multi-select and bulk
removal, Clear Queue, and Save Queue as Playlist. Clearly distinguish
the current track from upcoming tracks. The queue persists while
navigating.

## 12. Settings

Use a dedicated Settings page/window with a slim navigation menu.

  -----------------------------------------------------------------------
  Section                             Main controls
  ----------------------------------- -----------------------------------
  General                             Startup behaviour, language,
                                      general application preferences

  Appearance                          Theme, accent, typography, visual
                                      preferences

  Library & Import                    Monitored folders, scanning, import
                                      review, metadata, duplicates

  Playback                            Shuffle, repeat, queue, playback
                                      defaults

  Audio                               Output devices, equalizer,
                                      enhancements

  Notifications                       In-app alerts and Windows
                                      notification preferences

  Keyboard Shortcuts                  View and customise shortcuts

  Privacy & Storage                   Local data, artwork cache, storage
                                      management

  About                               Version, credits, application
                                      information
  -----------------------------------------------------------------------

Provide clear save/apply behaviour, reset-to-default options, and
confirmation for destructive actions.

## 13. Notifications

Use subtle, dismissible in-app notifications. Avoid intrusive pop-ups.

  Event                      Notification and action
  -------------------------- --------------------------------------------
  Import successful          Confirm songs added; offer to view library
  New music detected         Ask whether to import
  Possible duplicates        Open duplicate review
  Scan completed             Show number of files detected
  Playback error             Explain problem and offer recovery
  Missing music file         Locate, skip, or remove library entry
  Audio device unavailable   Offer another available output

Windows OS notifications are optional and disabled by default unless
enabled by the user. Preferences belong in Settings.

## 14. Loading states

-   Use skeletons for page/list loading when content is not yet
    available.
-   Show progress for scans and imports.
-   Provide cancellation for long-running operations where safe.
-   Run background scanning without blocking playback.
-   Show cached local library data promptly when available.
-   Avoid unnecessary loading animations for instant local operations.

Progress indicators should communicate what is happening and, where
possible, how much work remains.

## 15. Error states and recovery

Use plain language, identify the affected item or operation, and provide
a useful next step.

  Problem                     Recovery
  --------------------------- --------------------------------------------
  Unsupported audio format    Explain limitation and allow skipping
  Corrupted audio file        Explain problem and offer retry
  Missing file                Locate file, skip, or remove library entry
  Failed import               Retry import
  Missing artwork             Upload replacement
  Audio device disconnected   Select another available device
  Database/library issue      Explain issue and protect existing data

### Data safety rules

-   Never silently delete original music files.
-   Never overwrite original music files.
-   Do not modify embedded metadata or artwork in source files.
-   Do not silently discard user edits or import selections.
-   Preserve user work when an operation fails.
-   Confirm destructive library actions and explain what will be
    removed.
-   Distinguish removing a library entry from deleting a file on disk.

## 16. Interaction and keyboard behaviour

### Core interactions

  User action                  Behaviour
  ---------------------------- -------------------------------------------------
  Single-click song            Select song
  Hover over song              Reveal small play action
  Click row play action        Play selected song
  Double-click song            Play and continue in current library sort order
  `Ctrl + K`                   Open Quick Search
  Click playback-bar artwork   Open immersive player
  Click queue dock icon        Open floating queue
  Drag song into queue         Add song to queue
  Drag songs in playlist       Reorder playlist
  Drag dashboard sections      Rearrange dashboard
  Right-click song             Open context menu
  `Escape`                     Close topmost panel or overlay
  `Space`                      Play/Pause when focus is not in a text input

Keyboard shortcuts must not hijack typing in text fields or editable
controls.

### Motion and transitions

-   Dock handle morphs into expanded dock.
-   Dock morphs into selected panel.
-   Sidebar expands smoothly on hover.
-   Hover effects remain subtle and consistent.
-   Artwork and dynamic backgrounds transition smoothly.
-   Avoid excessive bounce, overshoot, or distracting motion.
-   Respect reduced-motion preference.

### Accessibility

-   Maintain readable text contrast.
-   Provide visible keyboard focus.
-   Support keyboard navigation for primary controls and panels.
-   Provide tooltips for icon-only controls.
-   Do not communicate state through colour alone.
-   Give controls meaningful accessible names.
-   Keep interactive targets practical for mouse and touchpad use.

## 17. Responsive desktop behaviour

The target is Windows desktop. Prioritise desktop window sizes while
remaining usable in smaller windows: - Preserve access to core playback
controls. - Prevent sidebar and dock from obscuring essential content. -
Allow lists to scroll independently where appropriate. - Reflow
dashboard cards and sections when width is constrained. - Keep the
playback bar usable at narrower window sizes. - Avoid horizontal
overflow in settings and import-review screens.

## 18. Visual quality checklist

-   [ ] Palette matches approved working values.
-   [ ] Josefin Sans is used selectively for display text.
-   [ ] Inter is used for functional UI.
-   [ ] Icons use consistent thin outlines.
-   [ ] Sidebar expansion and hybrid content adjustment feel smooth.
-   [ ] Dock remains stationary while its icon list scrolls.
-   [ ] Dock morph and panel-return transitions are consistent.
-   [ ] Active, hover, focus, disabled, and pressed states are defined.
-   [ ] Home hero responds correctly to playback state.
-   [ ] Library opens in compact list view.
-   [ ] Import review happens before library storage.
-   [ ] Original audio files remain untouched.
-   [ ] Duplicate review avoids title-only assumptions.
-   [ ] Queue and playlist drag interactions are clear.
-   [ ] Search exact matches rank above fuzzy matches.
-   [ ] Playback bar and immersive player share consistent controls.
-   [ ] Dynamic backgrounds do not reduce readability.
-   [ ] Loading, empty, and error states are designed.
-   [ ] Keyboard navigation and reduced motion are supported.
-   [ ] No major screen has placeholder or decorative controls that do
    nothing.

## 19. Open implementation notes

The visual direction and major interaction decisions are finalized.
These details must be validated during architecture and engineering: 1.
The official product name is **AURELIS** ("AUREUM" must not be used). 2.
Final logo artwork and `Josefin Sans`/`Inter` font files still need to
be supplied; use a simple temporary logo placeholder and system-font
fallbacks until then, keeping design tokens ready. 3. Exact spacing,
sizing, breakpoints, animation durations, and contrast ratios must be
tuned in implementation. 4. Output selection, equalizer processing,
audio visualizer data delivery, crossfade, gapless playback, and format
coverage depend on the selected playback engine and tested Windows
10 (22H2) / Windows 11 capabilities. 5. The exact smart-playlist rule
builder and advanced shuffle algorithm are specified in `architecture.md`.
6. The final keyboard shortcut map must be checked for conflicts with
Windows and text-entry behaviour.

These are implementation-validation items, not unresolved
visual-direction choices.

## 20. Final design summary

The product is a premium, cinematic Windows music player built around a
local personal music library.

Defining choices: - Obsidian, charcoal, warm graphite, champagne peach,
warm ivory, and soft warm grey. - Josefin Sans display typography and
Inter functional typography. - Minimal thin-outline icons. - Slim
hover-expanding left sidebar. - Sculpted right-side floating dock with
morphing panels. - Cinematic personal dashboard with a split hero. -
Customisable hybrid dashboard sections. - Compact list-first music
library. - User-confirmed import workflow with editable title and
artwork. - Duplicate review before import. - Smart playlists and
flexible playlist artwork. - Three-mode search with fuzzy matching. -
Full-width cinematic playback bar. - Full-screen immersive player with
artwork-adaptive background and ambient particles. - Floating playback
queue. - Subtle, accessible motion and actionable interface states. -
Local-first privacy and protection of original music files.

**Design status: Visual direction and major interaction decisions
finalized. Ready for design review and technical architecture
planning.**
