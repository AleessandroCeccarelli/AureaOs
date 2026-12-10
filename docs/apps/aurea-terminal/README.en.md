# Aurea Terminal

> Documentation in progress — AureaOS

## Overview

Aurea Terminal is the native terminal application for AureaOS. It is designed to provide a modern command-line environment integrated with the desktop and consistent with the system's visual identity and engineering principles.

The goal is to combine the familiar workflows of Unix terminals with a polished, accessible and reliable graphical experience. The application's interface and menus will be documented here once their structure and behavior are complete.

## Design principles

The architecture is modular: each component has a clear responsibility, and the terminal model is kept independent from the graphical toolkit and compositor.

- **Core and PTY session**: shell process startup and lifecycle, asynchronous I/O, and resizing.
- **VT**: incremental parsing of terminal protocol sequences.
- **Screen**: cell grid, text attributes, colors, scrollback, selection, search, and metadata.
- **Runtime**: coordination between the session, parser, and screen model.
- **Completion**: provider-based completion engine with explicit security boundaries.

## Capabilities represented in the codebase

- Launching the configured user shell with a controlled fallback.
- PTY management and bounded I/O queues to prevent unbounded memory growth.
- Non-blocking event processing with a per-poll work budget.
- Grid and PTY resizing based on terminal geometry.
- Unicode text input and logical key encoding, keeping Super reserved for desktop shortcuts.
- Paste support, including bracketed-paste mode.
- Incremental VT parsing across input chunks.
- Text attributes and colors, alternate-screen modes, and memory-bounded scrollback.
- Search across shell output and retained scrollback, with navigable matches and renderer-independent coordinates; selection and text export.
- OSC metadata for title, application name, working directory, and hyperlinks. Hyperlinks are never opened automatically.
- Bounded in-memory session history with conservative filtering of commands that appear to contain secrets.
- Local command and filesystem path completion providers.
- Per-tab history suggestions; each terminal tab owns an independent in-memory history store.
- Per-session completion preferences: inline suggestions, explicit Tab completion, and history suggestions can be enabled independently. Candidate output is capped at 64 results. The session history can also be cleared explicitly.
- Tab reordering: a tab can be moved in the tab strip without restarting its shell; the active session identity remains unchanged when its position changes.
- UI-ready tab snapshots: the backend exposes display order, stable ID, title, icon name, working directory, process exit status, and active-tab state. Text fields are owned copies, so the UI can retain them without borrowing the runtime.
- Backend tab management: every tab owns an independent runtime (PTY, parser, screen, history, and completion), a stable identifier, and selectable active state.
- Explicit limit of 16 sessions per window; creation beyond the limit is rejected without changing existing tabs.
- Controlled tab shutdown: if shutdown reports an error, the tab remains managed; closing the active tab selects the tab now at the same position, or the previous tab when the last one was closed.
- The manager polls every tab with an independent event budget: background tabs keep draining their output, and a noisy tab cannot consume another tab's budget. Errors are reported per tab without preventing subsequent tabs from being polled.
- The tab manager is a UI-independent backend component: the tab strip, controls, and animations are not yet claimed as implemented.
- Up/Down history navigation: results are filtered by the initial input prefix, and the original draft is restored when moving past the newest entry. An empty prompt browses the full history.
- Explicit search within the current tab's history, newest results first and capped at 200 entries per request.
- Native clipboard bridge: selections from the visible grid and retained scrollback can be extracted from the Screen model and published as UTF-8 MIME offers through AureaOS's shared Clipboard service; payload bytes are transferred in bounded chunks on demand.
- Paste from clipboard: the request returns an asynchronous stream; text collection is capped at 16 MiB and must run on a worker, never on the graphical event loop. The collected text is passed to `TerminalRuntime::paste`, which applies the shell's bracketed-paste mode.
- The bridge does not bypass permissions: a consent-required or denied read is returned to the frontend. The Shell UI must handle authorization; permissions are never granted implicitly.
- The bridge uses the in-process provider already shared with Shell and does not create a second clipboard, parallel history, or alternate Wayland path.
- Local completion uses scan limits and never executes suggestions. The engine is synchronous, so the graphical integration must call it from a worker rather than the compositor event loop.
- Native Bash/Zsh/Fish completion is not implemented yet; quoted and escaped forms are reserved for a future isolated shell adapter.

- Validated application preferences: font size (8–32 pt), scrollback (up to 100,000 rows), cursor shape and blink, copy-on-select, and confirmation before closing a session with running processes. Defaults are conservative and bounds are enforced before accepting changes.
- Shared preferences can be passed to the session manager when creating a tab: the scrollback budget is captured by the new session. Later changes apply to newly created tabs and do not silently resize the memory budget of already-running tabs.
- This module defines the preference model and validation, not yet the graphical settings screen or persistent storage. Those will be connected as the application interface and menus are completed.

- Semantic command catalog for File, Edit, View, and Search menus, using localization keys rather than hard-coded backend labels.
- Configurable shortcut map: New Tab `Ctrl+Shift+T`, Close Tab `Ctrl+Shift+W`, Copy `Ctrl+Shift+C`, Paste `Ctrl+Shift+V`, Find `Ctrl+Shift+F`, Clear Scrollback `Ctrl+Shift+K`, Next Tab `Ctrl+Tab`, Previous Tab `Ctrl+Shift+Tab`, font size `Ctrl++` / `Ctrl+-` / `Ctrl+0`, and Fullscreen `F11`.
- Chords resolve to semantic commands and do not execute UI operations directly. Conflicts are rejected without changing the previous map. Super remains reserved for the desktop, and `Ctrl+C` without Shift continues to reach the shell as an interrupt.
- The catalog and map are backend components: graphical menus are not connected yet, and there is no shortcut customization screen yet.

- A single command dispatcher provides the semantic entry point for menus, keyboard shortcuts and the future command palette. The runtime executes tab creation/closing, cyclic tab navigation, scrollback clearing and font-size changes; typed effects are returned for window-level operations owned by the graphical frontend.
- Clipboard adapters copy the active tab selection (including selections spanning scrollback), request paste as a non-blocking stream, and deliver collected text to the PTY using bracketed paste. Stream collection must stay on a worker and authorization errors are propagated.
- Active output search is exposed through the dispatcher and the Screen model. The graphical results panel, match highlighting and navigation remain frontend responsibilities.
- Font commands update the shared preference model in 1 pt steps within the 8–32 pt bounds. Persistent storage and immediate graphical application are still to be connected.

- New `aurea-terminal-app` crate: toolkit-independent controller for one Terminal window. It coordinates tabs, shortcuts, preferences, render snapshots, per-tab selection and viewport, search, and the shared Clipboard bridge. It does not own rendering or the Wayland lifecycle.
- Paste requests are pinned to the tab that initiated them. Clipboard streams are collected on a worker and delivered only if the originating session still exists, preventing clipboard text from being pasted into a different tab after focus changes.
- The controller exposes snapshots and state to the future graphical adapter. It is not yet a native window, rendered UI, or operational menu.

## How to use it

This section will be completed alongside the final application interface and menus. The user guide will provide verified steps and shortcuts for:

1. Opening and closing the terminal and managing tabs.
2. Running commands and interacting with the shell.
3. Selecting, copying, and pasting through AureaOS clipboard services.
4. Searching terminal output and navigating scrollback.
5. Completing commands and filesystem paths.
6. Preferences, appearance, behavior, and keyboard shortcuts.
7. Session and process lifecycle.

Menu items and commands will not be described as available until they are implemented in the application.

## Status and validation

Development is taking place on the `feature/aurea-terminal-development` branch. The capabilities listed here describe code present in the project components; they do not represent final end-to-end validation. Integrated verification, tests, and any required fixes will be performed once the Terminal block is complete.

## Documentation layout

Each AureaOS application is documented under `docs/apps/<app-name>/`, with Italian and English versions maintained together. This directory can also contain application-specific user guides and technical notes as they become useful.


## Native Wayland window and graphical presentation

The selected architecture is **Smithay Client Toolkit (SCTK) 0.21.1** for the native Wayland client, isolated in a dedicated `aurea-terminal-wayland` crate. SCTK is a client toolkit built on `wayland-client`: it is not the Smithay compositor and does not replace AureaOS's compositor.

The `aurea-terminal-app` controller remains toolkit-independent. The Wayland layer will own connection, xdg-toplevel window lifecycle, configure and resize handling, input, focus, frames and surface lifecycle. Rendering, typography, terminal grid, decorations, tabs, menus and settings remain AureaOS modules using Human Interfaces contracts. GTK and Qt will not be introduced.

SCTK is aligned with the Wayland generation already used by the project: `wayland-client 0.31.14` and Calloop 0.14. Its dependency will be pinned exactly to `=0.21.1` to avoid implicit upgrades. SCTK is not a renderer or a complete widget toolkit; those responsibilities remain explicitly ours. Terminal runs as a normal unprivileged Wayland client and will not access DRM/KMS, libseat or Smithay server-side APIs directly.

The first milestone is a native window with correct configure/close/teardown handling, HiDPI geometry and non-blocking dispatch. PTY, completion and Clipboard collection continue to use bounded work or background workers. The UI will then be composed as separate modules: window chrome, tab strip, terminal surface, menus/command palette, search and settings. None of these parts will be described as complete before real integration.

For detailed boundaries, compatibility and implementation sequence, see `docs/architecture/AUREA-TERMINAL-IMPLEMENTATION.md`.

The `aurea-terminal-wayland` crate has been created and registered in the workspace, with SCTK pinned to `=0.21.1` and a dependency on the `aurea-terminal-app` controller. It is currently an architectural scaffold: the Wayland connection, window, input and renderer are not implemented yet. Cargo will refresh the lockfile during integrated verification; it will not be edited manually.


### Visual foundation and geometry

The Wayland layer now centralizes visual tokens and window geometry in separate modules. Light/dark palettes use cool neutral surfaces, a restrained blue accent and a high-contrast dark terminal canvas; semantic roles also include ANSI colors. Window materials and motion durations are shared tokens, not effects already rendered. Geometry distinguishes logical units from physical pixels, handles HiDPI scale and derives a never-zero PTY grid. The renderer must apply these contracts without blocking Wayland dispatch.


Window chrome structure is centralized in `layout.rs`: titlebar, menu row, tab strip, control dimensions, corner radii and terminal content allocation. Menu order is File, Edit, View, Tabs, Help. These are logical renderer contracts, not active graphical controls yet.


The `render_plan.rs` module bridges immutable screen snapshots to the AureaOS palette and produces a viewport-bounded draw plan: rows retain absolute coordinates, cells carry resolved colors and rendition attributes, wide/continuation cells are preserved, and the cursor is included only when visible. It does not rasterize glyphs or create Wayland buffers yet; shaping, emoji, pixel composition and presentation remain renderer responsibilities.


The `software_renderer.rs` module composes a CPU RGBA frame with a 64 MiB allocation cap, clipping, cell backgrounds, glyph alpha coverage, decorations and an outline cursor. Character rasterization is supplied through the `GlyphRasterizer` contract: no fake font has been introduced and no typography engine has been selected yet. The next step must connect AureaOS text/font services or a compatible shaping and rasterization backend, including fallback fonts and color emoji. Wayland SHM buffers, window chrome, shadows, blur, selection and search overlays are not implemented yet.


The `shm_buffer.rs` module defines shared-buffer lifecycle policy: validated dimensions and stride, a 64 MiB cap, at most three slots, generation-tagged leases and release only from the matching compositor callback. Redraw requests are coalesced while a frame callback is pending. Initial formats are ARGB8888 and XRGB8888; the adapter must explicitly convert the renderer's RGBA byte order. wl_shm/mmap creation, wl_buffer objects, attach/commit and Wayland listeners are not implemented yet.


The `encode_frame` conversion maps renderer RGBA pixels to the little-endian Wayland SHM byte order: BGRA for ARGB8888 and BGRX for XRGB8888. It validates dimensions and byte length before copying. The next integration step will use `smithay-client-toolkit::shm::slot::SlotPool`, avoiding a parallel mmap/FD allocator.


### First native Wayland window

Added `src/main.rs` as the crate executable entry point: Wayland connection, SCTK compositor/xdg-shell/SHM binding, `xdg_toplevel` creation, Aurea Terminal app-id, initial configure, first SHM buffer and commit. The first surface is deliberately a dark opaque base with a blue accent, not the finished UI. It is not yet connected to the render plan or CPU renderer; input, fonts, menus, tabs, client-side Fluent chrome and production-ready buffer reuse remain outstanding. No build or runtime execution was performed in this step.


The new `frame_pipeline.rs` connects snapshots, viewport, system/light/dark palette, render plan, CPU renderer and SHM conversion in one typed pipeline. The typography backend remains injected; no fake rasterizer was introduced. The Wayland host now retains its SCTK buffer and checks `SlotPool::canvas` before writing; if the compositor still owns it, a replacement slot is created rather than overwriting active memory. The pipeline is not yet called from `main.rs`, which still presents the static branded first frame: font-engine selection/integration and PTY-controller wiring remain next.


### Text engine selection

COSMIC Text 0.19.0 has been selected as the typography backend to integrate: advanced shaping, font fallback, bidirectional layout, and Swash rasterization with color emoji. The backend will be isolated in `font_backend.rs`. Before integration, the temporary single-glyph contract will be evolved into a row/run interface that preserves contextual shaping and full-color RGBA glyph images. The dependency has not yet been added, and the renderer is not connected to the engine. The decision and its constraints are documented in `docs/architecture/AUREA-TERMINAL-TEXT-RENDERING.md`.
