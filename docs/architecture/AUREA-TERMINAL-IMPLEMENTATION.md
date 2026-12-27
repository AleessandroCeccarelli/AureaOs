<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Terminal — implementation architecture

- Product target: AureaOS Roma 1.0.
- Runtime target: Fedora Linux 45, x86_64, native Wayland session only.
- Language: Rust.
- Status (18 December 2026): backend crates (core, vt, screen, completion, runtime, app) and the native Wayland adapter `aurea-terminal-wayland` are implemented and unit-tested in a development sandbox. The adapter runs a shell in a native window with themed chrome, tabs, menus, command palette, find, a preferences panel, HiDPI, links, prompt navigation, cursor styles and a long-command notification hook (see the checkpoint at the end of this document). Not done: publishing the menu to the Shell, localization of labels, persistent preferences, host-connected appearance and notification providers, and verification on a real AureaOS session or hardware. The 10 December status that used to be here is superseded; the dated checkpoints below are historical.

> **Update (27 December 2026, click to focus):** the long-command notification carries the `default` action ("Show tab", localized). Terminal now reads the service's answers (`FreedesktopNotificationProvider::events`): a click shows the tab that produced the notification, and when the presentation layer supplied an `ActivationToken` the host calls `xdg_activation_v1.activate(token, surface)` so the window takes focus (`host/activation.rs`; `notify/links.rs` keeps at most 64 notification-to-tab links and forgets them on close). Without the protocol or a token only the tab changes. The shell side (requesting the token for a click) is still pending.

> **Update (26 December 2026, find options, rename, help, tokens):** the find bar has match case, whole word and regular expression (`SearchOptions` in `aurea-terminal-screen`, `regex` crate with default features off; an invalid pattern is reported by `SearchResults::is_invalid_pattern()` and shown in the critical color), F3 / Shift+F3 and a remembered last query. New commands `RenameTab`, `ShowShortcuts` and `ShowAbout` (menu group Help) open overlays: a rename prompt (custom names live in the view, win over the OSC title, are pruned when the tab closes, and a double click on a tab opens the prompt), a scrollable shortcut reference built from the live `TerminalShortcutMap` when it opens, and an About card. Dropdown items can be `checked` (check mark; used for Read-only). Shapes and colors now come from the shared tokens: window radius from `--aurea-window-radius`, floating cards from `--aurea-panel-radius`, rows, chips and tabs from `--aurea-control-radius`, critical and text-on-accent from the semantic roles; the close button keeps the light critical red in both themes as in Windows 11. Notification toasts, the notification center and the quick-settings tiles take their radii from the same tokens, and active quick tiles use the text-on-accent color. Password feedback is drawn as white asterisks in the terminal foreground color. The resize border is 8 px with 32 px corner reach.

> **Update (26 December 2026, large copy and paste):** there is no practical line limit any more. Input the session queue cannot take yet (a paste of hundreds of thousands of lines) waits in an ordered in-memory outbox (`input_outbox.rs`) and is handed to the shell in 64 KiB chunks as it reads, together with anything typed meanwhile; `poll` keeps draining it and `pending_input_bytes()` reports what is left. The Wayland clipboard transfer cap is 256 MiB (it was 16 MiB), enough for the whole 1 000 000 line scrollback. A 200 000 line paste into `cat` is a regression test.

> **Update (26 December 2026, menus):** the menus now cover what advanced Linux users expect from Ptyxis, Konsole, GNOME Terminal and WezTerm. File: new tab, new window (another process, started in the active tab's directory), duplicate tab (same working directory, read from `/proc/<pid>/cwd`), close tab, preferences, quit. Edit: copy, paste, select all (whole history), find. View: font size, previous/next prompt, scroll to top/bottom, clear scrollback, reset terminal (VT RIS on the emulator), read-only lock (blocks keyboard, paste and mouse reports, shown as a pill), full screen. Tabs: next/previous, move left/right, close other tabs, close tabs to the right. Every item is a `TerminalCommand` in the shared catalog (palette, menus and shortcuts use the same dispatcher) with localized labels in six languages; new default chords: Ctrl+Shift+N/Q/A, Shift+Home/End, Ctrl+Shift+PageUp/PageDown.

> **Update (26 December 2026):** the terminal draws its own window frame whenever the compositor does not decorate the window (no `zxdg_decoration_manager_v1`, or a `client_side` answer): Fluent minimize / maximize-restore / close controls at the right of the menu row, a transparent anti-aliased 8 px corner mask (off when maximized, fullscreen or tiled), `xdg_toplevel.move` from empty chrome (double click toggles maximize), `xdg_toplevel.resize` from a 6 px border with `wp_cursor_shape_v1` resize cursors, and `xdg_toplevel` states parsed from each configure. With a `server_side` answer none of it is drawn.

> **Update (25 December 2026):** the legacy compositor backend Client Toolkit is no longer used. Terminal's host speaks `wayland-client` and `wayland-protocols` directly (xdg-shell window with the server-side decoration request, SHM buffers recycled on `wl_buffer.release`, xkbcommon keyboard with client-side key repeat, pointer events grouped per `frame`, integer buffer scale from `preferred_buffer_scale` or the entered outputs, `wp_cursor_shape_v1`), and the Clipboard adapter uses the standard data-device objects. Every mention of SCTK below is historical and describes an integration that has been replaced.

## Product commitment

Aurea Terminal is a release application, not a throwaway prototype. The Live ISO is its first real operating environment and test bench. It must start the shell available to the Live session without requiring an extra account-creation workflow. The terminal must not assume that network access, a remote service, ChatGPT, or a graphical diagnostics center exists.

Aurea Terminal is a normal Linux terminal. It does not implement a private command language and does not replace the configured shell. Standard programs run as ordinary child processes attached to a PTY. The terminal UI itself is not a root process and must not invent an administrative identity for the Live image.

## Architectural boundaries

The application is split into small components with one responsibility each:

1. **PTY/session backend** — allocate the PTY, spawn the configured login shell, own the child process, resize the terminal, forward input, report exit status, and terminate/reap children during tab/window shutdown.
2. **Terminal emulator core** — parse VT/ANSI streams and maintain terminal state: grid, cursor, attributes, modes, scroll regions, alternate screen, hyperlinks and selection anchors. The parser is not the emulator and must not be mistaken for a complete terminal implementation.
3. **Output pipeline** — read PTY output away from the UI/event loop, apply bounded backpressure, decode UTF-8 incrementally, feed the emulator, and publish batches of state changes.
4. **Input pipeline** — encode keyboard/paste events according to active terminal modes and write to the PTY without blocking UI.
5. **History and selection** — keep per-session scrollback, stable selection coordinates and complete copy/export semantics. There is no arbitrary line-count limit on copy. Memory/disk resource policies must be explicit, observable and must never silently truncate a requested export.
6. **Wayland application shell** — own native Wayland window lifecycle, tabs, menus, keyboard focus and accessibility integration. It must not own PTY processes or parse terminal streams.
7. **Presentation layer** — Aurea Human Interfaces tokens, typography, theme, Fluent iconography, scaling and reduced-motion behavior.

No PTY reads, process waits, parser work on unbounded output, clipboard transfer or disk export may block the graphical event loop.

## Initial dependency evaluation

The following crates are approved as implementation candidates, subject to Fedora 45 CI, license/dependency audit and API review before they become pinned workspace dependencies:

- **portable-pty 0.9.0 (MIT):** candidate for the PTY abstraction and process spawn/lifecycle. It is an upstream component of WezTerm. It provides PTY allocation, child spawning, master reader/writer handles and terminal sizing. Keep it behind a private Aurea Terminal adapter so the application does not expose third-party types.
- **vte 0.15.0 (Apache-2.0 OR MIT):** candidate for parsing the VT byte stream. It implements a parser state machine and delegates semantics to an Aurea-owned performer. It is not a terminal emulator, screen model, renderer or complete feature implementation.
- **legacy compositor backend Client Toolkit 0.21.x (MIT):** candidate Wayland client plumbing on top of wayland-client, including globals, xdg toplevel windows, keyboard keymap integration and DPI-aware surfaces. It is not a complete widget toolkit and does not provide AureaOS visual components. Its maturity and compatibility must be assessed before adoption.

These candidates are deliberately separated: PTY/process lifecycle, VT parsing and Wayland presentation are independent concerns. The terminal runtime is intentionally renderer-independent. The native application shell and rendering integration remain a separate workstream. Do not introduce GTK, Qt, GNOME/KDE/Xfce UI frameworks, X11/XWayland, Vulkan or a second desktop stack.

## Terminal behavior requirements

- One independent PTY, child process, emulator state, scrollback and lifecycle per tab.
- Multiple windows and tabs; tab creation, close, reorder and rename.
- Configured login shell and inherited session environment, with a documented safe fallback if the configured shell cannot be started.
- Correct terminal resize propagation, including pixel dimensions when supported.
- UTF-8, combining characters, bidirectional text considerations, wide glyphs, color emoji and modern color sequences.
- ANSI/VT compatibility sufficient for interactive shells, editors, pagers, SSH and modern TUI applications. Feature support must be tested against a published compatibility suite; do not claim compatibility from parser compilation alone.
- 24-bit color, standard palettes, cursor styles, alternate screen, bracketed paste, application cursor/keypad modes, mouse reporting and OSC handling with a security review.
- Scrollback, search, selection, clipboard copy/paste and complete session export.
- No arbitrary line-count limit on copy. Large clipboard payloads use incremental Wayland transfer and never block the UI. Resource failures are explicit; no silent truncation.
- Keyboard-first navigation, accessible labels/focus, scalable font and light/dark theme.
- Clear process exit status, restart/new-tab behavior and reliable cleanup on window close, logout and compositor shutdown.

## Window presentation and motion

Aurea Terminal must use the shared AureaOS compositor window-transition system. The effect belongs to the Wayland toplevel presentation, never to the PTY worker or terminal process.

The visual target is restrained Windows 11-style motion: polished, quick and almost imperceptible during normal use. It must not bounce, overshoot, wobble, flash or delay interaction.

- **Open:** fade from transparent to fully visible while scaling gently from 0.985 to 1.0; target duration 180–200 ms.
- **Close:** fade out while scaling gently from 1.0 to 0.99; target duration 140–160 ms.
- **Easing:** monotonic ease-out on entry and ease-in on exit; no spring or elastic curve.
- **Origin:** keep the window's final geometry and center stable. Do not make the window chase the pointer or animate from an arbitrary screen corner.
- **Reduced motion:** honor the system accessibility preference. When enabled, skip scale and use either no transition or a very short opacity-only change.
- **Frame scheduling:** request frames only while a transition is active; stop immediately on completion, output removal or surface destruction.
- **Lifecycle safety:** closing starts PTY/process shutdown asynchronously at once. The compositor may finish the short visual exit before unmapping the surface, but the animation must never hold a worker, wait on a child process, block the event loop or delay resource release.
- **Failure fallback:** if animation state cannot be allocated or a frame is missed, show/hide the window immediately. Animation failure must never crash the compositor or leave an invisible mapped window.
- **Consistency:** use the same shared timing/easing tokens for other application windows; do not implement a terminal-only animation fork.

The current compositor already has animation scheduling for selected desktop elements, but a general toplevel enter/exit transition is not yet implemented. This specification is therefore a product requirement, not a claim that the terminal window already animates. Implement it in the compositor/window presentation layer when the native Wayland application shell is integrated.

## Process and resource model

- PTY creation and child spawning happen in a session worker, never in the UI event callback.
- PTY output is read on a dedicated worker or non-blocking event source and delivered in bounded chunks.
- Backpressure must be explicit. A child producing output faster than the UI can render must not cause unbounded memory growth.
- The emulator state has a single owner or an explicitly synchronized ownership model. Avoid sharing mutable grid internals between UI and reader threads.
- Resize and input writes are bounded commands; errors and child exit are delivered as typed events.
- Closing a tab sends a controlled termination sequence, waits for a bounded grace period, then escalates to process-group termination where appropriate and reaps the child. No orphaned shell processes.
- Each tab's history is independent. Export states exactly which retained range is included.

## Delivery sequence

1. Create a small `aurea-terminal-core` crate with private PTY and VT adapters; do not add a UI toolkit to the core.
2. Implement PTY lifecycle, configured-shell resolution, resize, input/output workers, cancellation and child reaping.
3. Implement an Aurea-owned terminal screen model and VT performer with bounded parser work and tests for split UTF-8/escape sequences.
4. Implement scrollback, selection, clipboard source transfer and complete export semantics.
5. Select and prototype the native Wayland application presentation stack against Aurea Human Interfaces and accessibility requirements.
6. Implement tabs/windows and connect them to independent core sessions.
7. Add the application to Fedora 45 KIWI image and validate on the Live ISO.
8. Add Aurea Diagnostics integration only after the terminal works as a standalone Linux terminal.

## Acceptance criteria

- The terminal starts in the Live ISO without network connectivity or a personal account setup.
- It launches the session's configured shell, not a private command interpreter.
- Multiple tabs run independent PTY sessions.
- A busy command does not freeze the window, shell or compositor.
- Child processes are reaped and PTYs are released on every shutdown path.
- Copying a large selection never silently truncates by line count; clipboard transfer is asynchronous.
- Export reports if requested history is no longer retained.
- Shells, editors, pagers, SSH and representative modern TUI programs pass the terminal compatibility suite.
- The app runs natively on Wayland and does not depend on XWayland or another desktop environment's UI framework.


## Shell-native completion boundary

The completion crate provides a shell-specific adapter boundary for Bash, Zsh and Fish. The adapter receives an explicitly selected `ShellKind` and delegates to a host-owned `ShellCompletionBackend`; it does not spawn a shell, source startup files or evaluate user configuration itself.

The host backend is a required security boundary, not an optional optimization. Before enabling a concrete backend, it must:
- use a fixed application-owned helper protocol and executable path;
- run outside the terminal UI/event loop in a disposable, resource-limited worker;
- enforce a strict wall-clock deadline, bounded input/output and cancellation;
- pass only the current completion line, cursor, working directory and required shell identity;
- avoid inheriting credentials, unrelated environment variables, PTY output or shell history;
- never execute the suggested command or mutate the live command line;
- validate the returned candidate range and reject control characters and oversized fields.

The completion adapter applies a hard candidate count and field-size policy. The concrete Bash, Zsh and Fish helper implementations are not yet shipped; until those hardened workers exist, local PATH and filesystem completion remain available and shell-native completion must be treated as unavailable. Do not mark this feature complete based only on the adapter interface.

## Completion and Aurea Intelligence integration

Completion is local-first. Explicit Tab completion and inline suggestions are separate presentation modes. Providers return structured candidates and never mutate the command line. Provider work must run on bounded background workers, never on the graphical event loop.

Local command, filesystem, shell-native and history providers must work offline. The terminal exposes a provider adapter boundary reserved for **Aurea Intelligence**. The terminal does not integrate directly with ChatGPT, Claude, Gemini, Codex or any provider SDK, and it does not manage provider accounts, credentials, quotas or subscriptions. Aurea Intelligence remains the system-owned gateway for AI capabilities and policy.

The adapter is disabled by default and may be enabled only when the Aurea Intelligence integration is implemented and authorized by the system. The terminal sends only the specific completion request context approved by that service; it never forwards PTY output, environment variables, secrets, complete command history or file contents by default. AI output is untrusted suggestion data: it is displayed for review and never executed automatically. The terminal remains fully useful with Aurea Intelligence absent or unavailable.


## Session command history

The completion crate provides a memory-only `SessionHistory` store and history completion provider. The terminal application creates one store per tab and passes clones only to components belonging to that tab. Clones share that tab's state; independently created stores remain isolated.

History is recorded only through the explicitly named `record_submitted` API, which the application must call from the user-command submission path (Enter), before forwarding the input to the PTY. Completion requests and suggested commands are never recorded. The current repository does not yet contain the terminal application/input controller, so this call-site integration remains pending; do not infer it from the store/provider implementation. Entry count and command-size limits are configurable; the store supports newest-first prefix matching, case-insensitive substring search and explicit clearing. Changing limits immediately evicts entries outside the new policy.

The first implementation does not persist history to disk. Commands containing common credential assignments, secret flags, bearer authorization values, credential-bearing URLs or `sshpass` invocations are rejected in full rather than partially redacted. This conservative heuristic cannot recognize every possible secret; callers must not pass known-sensitive commands to the history API. The terminal UI must expose a disable-history control and clear-history action when integrated. History completion replaces the complete command line, so it deliberately returns no suggestions when the cursor is not at the end of the line; shell-native completion remains responsible for mid-line editing.


## Screen selection boundary

The screen crate exposes a renderer-independent linear selection model. It stores anchor and extent as visible-grid coordinates, normalizes reverse drags during extraction, clamps coordinates after resize, emits wide graphemes once, preserves interior spaces and row breaks, and trims trailing blank cells per row. It returns plain text only; clipboard ownership, Wayland data-source lifetime, incremental transfer and UI gesture handling remain responsibilities of later application/presentation components.


## Scrollback and text export boundary

The screen model exposes oldest-first read access to retained scrollback lines and a plain-text export of retained history plus the visible grid. Export preserves row boundaries and interior spaces, emits wide graphemes once, and does not apply an extra export line cap. The export is complete only for content still retained by the configured scrollback capacity; lines already evicted are unavailable and the application must communicate that boundary. File writing, clipboard transport and asynchronous Wayland transfer remain outside the screen model.


## Terminal text search boundary

The screen model exposes a renderer-independent search over retained scrollback followed by visible rows. Search results use oldest-first combined row coordinates and inclusive cell ranges, allowing the renderer to highlight every cell covered by a match without owning search semantics. Matching is line-local, skips wide-cell continuation slots, and supports configurable case sensitivity with Unicode lowercase expansion. The first match is selected as soon as results exist; the result cursor supports next/previous navigation with wrap-around. Overlapping occurrences are preserved. The application can rebuild results on each query edit for incremental search; query UI, match highlighting, viewport scrolling and keyboard shortcuts remain presentation-layer responsibilities.

## Terminal viewport navigation boundary

The screen crate exposes a renderer-independent viewport offset measured from the live bottom. Offset zero follows new output; scrolling into history keeps a stable distance from the bottom until the user returns to zero. The viewport computes an oldest-first visible row range over retained scrollback plus visible grid rows and can reveal a search result using the same row coordinate space as search. Consumers must clamp the model after resize, clear or scrollback eviction. The model does not render rows, own mouse-wheel events, or implement keyboard shortcuts; those remain application/presentation responsibilities.

## Terminal grid resize boundary

The fixed grid validates dimensions and total cell count before mutating state. When height shrinks, rows removed from the top are appended to bounded scrollback in their original order, preserving the newest visible rows and moving cursor coordinates with the retained content. Height growth adds blank rows at the bottom. Width changes preserve the leftmost cells and clear any wide grapheme that would be cut at the new right edge; logical-line reflow is intentionally not claimed until a dedicated wrapped-line representation exists. Saved cursor coordinates are clamped with the active cursor. The same resize operation applies to the inactive alternate grid, whose zero-capacity scrollback prevents alternate-screen contents from leaking into primary history.

## Terminal pixel and cell geometry boundary

The core exposes a validated geometry value derived from the terminal content surface's physical buffer pixels and the renderer's cell advance width and line height. Whole columns and rows are calculated by floor division; partial cells at the right and bottom edges remain unused rather than overstating the PTY grid. The geometry snapshot carries both pixel and character dimensions into `TerminalSize`, whose PTY adapter applies them through `TIOCSWINSZ`. The caller must supply physical buffer dimensions after output scaling and cell metrics from the actual selected font and shaping configuration; logical UI points and glyph ink bounds must not be substituted. Geometry rejects zero values and dimensions outside the Unix PTY winsize limits before changing the session.


### Unicode graphemes and selection

The terminal screen stores one extended Unicode grapheme cluster per leading cell. Grapheme boundaries are determined incrementally with unicode-segmentation; display width is measured with unicode-width. Wide graphemes occupy a leading cell and a continuation cell. Selection normalizes endpoints that land on a continuation cell back to the leading cell, so copying a partial physical width never drops an emoji, CJK glyph, flag, or joined sequence. Clipboard transport remains a separate UI/session responsibility.


## Immutable presentation snapshots

The screen model exposes an owned, renderer-neutral snapshot of retained scrollback rows, visible rows, cell graphemes, cell attributes, wide-cell continuations and cursor coordinates. A compositor render pass can retain the snapshot without borrowing or synchronizing against the mutable emulator. This is a data boundary only; it does not claim that a terminal window, monospace font rasterizer or GPU draw path is integrated.


## Current implementation checkpoint — 10 December 2026

The 10 December checkpoint was authored on `feature/aurea-terminal-development`; this is historical metadata, not an active branch. Current work takes place directly on `main`. Recent implementation work added a per-tab runtime/session manager, stable tab snapshots and reordering, validated terminal preferences, a shared AureaOS Clipboard bridge, and a semantic command catalog with configurable shortcut bindings. The command catalog is not the same as a functioning menu: frontend dispatch and visible menu integration remain pending. Clipboard collection is asynchronous and must run on a worker; permission-required/denied results must be surfaced through Shell consent rather than bypassed. Preference models are validated but are not yet evidence of a settings screen or persistent storage.

The output-search and navigation implementation must continue to reuse the existing screen/search/viewport model rather than create a duplicate search engine. Export must state clearly that only currently retained scrollback can be exported; already-evicted output cannot be reconstructed. Search/completion and clipboard stream collection must never block the compositor event loop.

The current implementation work is being completed before the integrated test and correction pass, as agreed. Do not mark the terminal release-ready until that pass and a real application-level usage check have been completed.


## Native Wayland presentation decision — 10 December 2026

The native application window will be implemented as a separate `aurea-terminal-wayland` presentation crate. The selected integration toolkit is **legacy compositor backend Client Toolkit (SCTK) 0.21.1**, built on `wayland-client` 0.31.14. This is a client-side toolkit: it is not the legacy compositor backend compositor library and it does not replace or modify AureaOS's compositor.

### Responsibility boundaries

- `aurea-terminal-app` remains the toolkit-independent application controller. It owns tab/session orchestration, semantic command dispatch, preferences, selection, viewport and Clipboard coordination.
- `aurea-terminal-wayland` owns the native Wayland client lifecycle, xdg-toplevel/window events, configure/resize acknowledgement, input translation, frame scheduling and presentation-surface lifecycle. It adapts native events into controller operations and controller snapshots/effects into renderer input.
- AureaOS Human Interfaces owns reusable first-party visual contracts and design tokens. Terminal-specific layout and controls are implemented by AureaOS, not delegated to GTK or Qt.
- A dedicated renderer module owns glyph shaping/rasterization, cell backgrounds, decorations, cursor, selection, search highlights and damage tracking. SCTK provides Wayland client/window/surface utilities; it is not treated as a widget system or renderer.
- The compositor remains the system compositor and policy owner. The Terminal is an ordinary unprivileged Wayland client and must not access DRM/KMS, libseat, compositor internals or another client's surfaces.

### Compatibility and dependency policy

The repository currently pins `wayland-client = 0.31.14` in Shell. SCTK 0.21.1 declares `wayland-client ^0.31.14` and `calloop ^0.14.0`, matching the Wayland client generation and Calloop 0.14 line already used by the current legacy compositor backend stack. Keep the SCTK dependency exact-pinned at `=0.21.1` for reproducible integration; do not independently upgrade Wayland protocol crates in the Terminal. The SCTK default feature set includes Calloop integration and XKB support. The initial client should use the existing native Wayland session and must not add an X11 fallback.

SCTK is a practical integration choice, not a claim that it has no limitations. Its scope is protocol/client lifecycle convenience; it does not provide AureaOS visual styling, a complete application widget library, a terminal renderer, shell integration, clipboard policy, or compositor functionality. These remain explicit AureaOS responsibilities. Keep SCTK behind the presentation crate so a future toolkit change cannot contaminate the terminal controller or runtime.

### Rendering and event-loop rules

The presentation layer must acknowledge every xdg configure before attaching a buffer for the configured state, handle scale-factor and output changes, and avoid blocking the Wayland/Calloop dispatch thread. PTY polling, clipboard stream collection, filesystem completion and other potentially blocking work remain bounded or worker-driven. Resize events are converted to validated physical buffer and character-cell geometry before updating PTYs. Frame callbacks and damage are coalesced so a busy PTY cannot cause an unbounded render queue.

The first implementation should prioritize a robust native xdg-toplevel, clean close/reap ordering, input/focus correctness, HiDPI-aware geometry and a predictable buffer lifecycle. The custom AureaOS presentation then grows in separate modules: window chrome, tab strip, terminal surface, menus/command palette, find UI and settings. Window decorations and controls must follow AureaOS Fluent-inspired tokens, with restrained Windows-like open/close transitions; animation must never delay process shutdown or event dispatch.

### Explicit non-goals

- No GTK, Qt, Electron or embedded web runtime.
- No second clipboard implementation or private clipboard protocol; continue using AureaOS's shared Clipboard API and the standard Wayland data-device path.
- No direct dependency on legacy compositor backend server-side compositor APIs from the Terminal client.
- No assumption that SCTK renders widgets or terminal glyphs.
- No claim of production readiness until the native client, renderer, menus and settings are integrated and verified on the Live ISO and physical hardware.

### Implementation sequence

1. Establish the isolated Wayland presentation crate and pinned SCTK dependency.
2. Implement connection, registry/global binding, xdg-toplevel configure/close lifecycle and deterministic teardown.
3. Add a surface renderer behind a small renderer contract; begin with a reliable buffer path before optimizing.
4. Bridge keyboard, pointer, scale and resize events into `aurea-terminal-app` without moving PTY or Clipboard work onto the event loop.
5. Implement AureaOS window chrome, tab strip, terminal grid, menus, find and preferences as separate presentation modules.
6. Refresh `Cargo.lock` with Cargo and run the agreed integrated test/build/hardware verification pass only after the current implementation block is complete.


### Wayland presentation scaffold checkpoint

> **Historical** — superseded by the 18 December 2026 checkpoint at the end of this document.

The `aurea-terminal-wayland` workspace crate has now been created and registered. Its manifest pins `legacy compositor backend-client-toolkit =0.21.1` and depends on `aurea-terminal-app`; the crate root establishes the presentation boundary and stable application/window defaults. This is intentionally a scaffold only: no Wayland connection, xdg-toplevel, input dispatch, SHM buffer, renderer or executable entry point is claimed implemented yet. The next coding block is the native window lifecycle based on the SCTK 0.21.1 APIs, followed by the AureaOS renderer adapter. `Cargo.lock` has not been hand-edited; Cargo must refresh it during the agreed verification pass.


### Visual foundation and geometry checkpoint

The Wayland presentation crate now contains two independent foundations:

- `theme.rs`: semantic light/dark palettes for window chrome and terminal ANSI colors, plus shared window material and motion tokens. Light surfaces use cool Windows 11/Fluent-inspired neutrals, a restrained blue accent, translucent chrome roles and a dark high-contrast terminal canvas. Dark mode preserves the same hierarchy and accent language. System appearance can resolve to either palette.
- `geometry.rs`: logical window size, physical pixel conversion with scale-factor protection, and terminal cell-grid derivation. Transient zero scale/cell dimensions are clamped to safe non-zero values; dimensions are bounded to the PTY grid integer range.

These are presentation contracts, not a rendered UI. Alpha values, corner radius, shadow and motion durations are inputs for the future renderer/compositor surface; no blur, shadow, animation or acrylic effect is claimed active until a renderer implements them. Motion tokens are intentionally short (open 160 ms, close 120 ms, hover 110 ms, tab switch 140 ms) and must never block Wayland dispatch or process lifecycle. The reference visual direction is Windows 11 continuity with AureaOS identity, not a pixel-for-pixel clone.


### Window chrome layout checkpoint

A separate `layout.rs` now defines logical window regions and chrome metrics: a 48 px titlebar, 44 px menu row, 48 px tab strip, 40 px tab body, 28 px app icon, 46 px window-control hit widths, 36 px new-tab control and 12 px window corner radius. The terminal content allocation is derived after subtracting chrome and uses saturating arithmetic, so small/transient sizes cannot underflow. Menu group order is File, Edit, View, Tabs, Help; command semantics remain owned by the runtime dispatcher. These are logical layout contracts only; hit testing, drawing, accessibility announcements and window decorations remain to be implemented by the presentation layer.


### Renderer contract checkpoint

The Wayland crate now depends directly on `aurea-terminal-screen` and exposes `render_plan.rs`. It converts an immutable `TerminalRenderSnapshot` plus a bounded viewport into an owned `TerminalRenderPlan`: visible rows preserve absolute history coordinates, cells carry resolved foreground/background and rendition attributes, wide-cell continuation markers are retained, and the cursor is emitted only when it falls inside the visible viewport. ANSI palette roles are sourced from the selected light/dark Terminal theme. This is a CPU-side presentation plan only; it does not rasterize glyphs, blend translucent pixels, draw selection overlays, shape text, allocate Wayland buffers or submit frames. Those responsibilities belong to the renderer implementation, which must preserve grapheme clusters, emoji sequences, combining marks, bidirectional text policy and accessibility output rather than treating UTF-8 bytes as glyphs.


### Bounded software renderer checkpoint

A first CPU composition backend now lives in `software_renderer.rs`. It accepts a renderer-neutral `TerminalRenderPlan`, validated pixel/cell metrics and an injected `GlyphRasterizer`; it produces an owned straight-alpha RGBA frame suitable for a later Wayland SHM upload adapter. The frame allocation is capped at 64 MiB with checked dimension arithmetic. Cell backgrounds, alpha-composited glyph coverage, underline/strike decorations and a hollow cursor outline are composed with clipping at target bounds. Wide-cell continuation slots are skipped and complete grapheme strings are passed to the rasterizer as units.

The font backend is deliberately an interface, not a fake built-in font. No font engine or font file has been selected yet. A follow-up decision must integrate the AureaOS text/font service or a supported shaping/rasterization backend (including fallback fonts, emoji color glyphs, combining marks and shaping) behind `GlyphRasterizer`. The current renderer does not yet draw window chrome, rounded clipping, shadows, blur/acrylic, menus, selection overlays or search highlights, and it does not allocate/attach Wayland buffers. The Wayland SHM adapter must handle format/stride validation, buffer release before reuse, damage and frame callbacks without blocking the event loop.


### Wayland SHM buffer lifecycle foundation

A new `shm_buffer.rs` module defines the protocol-independent contract for the initial wl_shm presentation path. It validates non-zero dimensions, checked 4-byte stride and total allocation against the renderer's 64 MiB per-frame ceiling. The supported initial formats are wl_shm ARGB8888 and XRGB8888; the adapter must explicitly convert the renderer's RGBA byte order to the compositor-native byte order rather than relabel bytes.

The bounded pool tracks three slots and gives each submission an opaque generation lease. A slot remains busy until the matching compositor buffer-release callback arrives; stale callbacks cannot release a later reuse of the same slot. A small frame scheduler coalesces repeated damage while a frame callback is pending, avoiding unbounded redraw work. This is lifecycle policy only: actual wl_shm pool/file-descriptor creation, mmap, wl_buffer creation, attach/damage/commit, release listener wiring and xdg configure handling are not implemented in this module and remain the next native Wayland integration task.


### SHM pixel-format conversion checkpoint

`ShmBufferLayout::encode_frame` now performs the explicit byte conversion from the software renderer's RGBA frame into the little-endian wl_shm memory representation: B, G, R, A for ARGB8888 and B, G, R, 0xFF for XRGB8888. It rejects frame/layout dimension or byte-length mismatches instead of copying a partial surface. The upstream SCTK 0.21.1 examples use `shm::slot::SlotPool`, create buffers with `wl_shm::Format::Argb8888`, and write pixel channels in this byte order; the forthcoming Wayland adapter should use SCTK's SlotPool rather than introducing a parallel mmap/fd allocator. This conversion is not yet wired to an actual SlotPool or wl_surface commit.


### First native Wayland window host checkpoint

> **Historical** — superseded by the 18 December 2026 checkpoint at the end of this document.

The crate now includes an executable entry point in `src/main.rs`. It connects through `WAYLAND_DISPLAY`, binds `wl_compositor`, `xdg_wm_base` and `wl_shm` via SCTK 0.21.1, creates an `xdg_toplevel` with application id `org.aureaos.Terminal`, requests server-side decorations, sets minimum dimensions and waits for the initial configure before attaching a buffer. The first frame is a bounded, opaque dark surface with the Aurea blue top rule. It uses SCTK `SlotPool` and `wl_shm::Format::Argb8888`, damages the buffer, requests a frame callback, attaches and commits. Close requests end the event loop; resize and scale events request redraw. Errors during frame submission trigger orderly application exit rather than being silently ignored.

This milestone is intentionally a window/presentation smoke-host, not yet the terminal UI: the frame is not connected to `TerminalRenderPlan` or `SoftwareRenderer`, it has no font shaping/text, input/seat handling, menus, tabs or custom Fluent chrome. It requests server decorations for the initial protocol milestone; the future AureaOS chrome will use client-side presentation once resize/move hit-testing and accessibility are implemented. The host currently uses one newly allocated SHM buffer per draw; buffer reuse through SCTK SlotPool and release-aware frame scheduling must be completed before treating it as production-ready. No compile or runtime test has been run in this work block.


### Snapshot-to-SHM frame pipeline checkpoint

> **Historical** — superseded by the 18 December 2026 checkpoint at the end of this document.

Added `frame_pipeline.rs` to connect the existing layers without coupling the terminal runtime to Wayland: immutable `TerminalRenderSnapshot` + viewport + selected system/light/dark appearance become a `TerminalRenderPlan`, then a bounded `SoftwareFrame`, then validated Wayland SHM bytes in the selected pixel format. The glyph rasterizer remains injected so font shaping is an explicit dependency decision rather than a placeholder implementation.

The native host now retains its SCTK `Buffer` and asks `SlotPool::canvas` whether the compositor has released it before writing again. If the slot is still active, it allocates a replacement slot instead of overwriting memory currently owned by the compositor. The buffer is retained after attach/commit for a later reuse attempt. This is a safe incremental reuse strategy; a bounded rotating slot set and release-driven back-pressure remain to be implemented before production use.

The pipeline is not yet invoked by `main.rs`: the executable still presents its branded static first frame. The next required decision is the actual glyph rasterizer/font stack, followed by wiring the application controller's PTY polling/snapshot into this pipeline and feeding the resulting bytes into the reusable SCTK slot. This distinction is kept explicit to avoid claiming the shell output is already visible.


## Native application checkpoint — 18 December 2026

This checkpoint supersedes the historical Wayland checkpoints above (scaffold, first window, SHM and frame pipeline), which described a static branded first frame and an unselected text backend.

### What exists

- **Window host.** `host/` binds compositor, xdg-shell, SHM, seat and the standard `wl_data_device`; the application id is `org.aureaos.Terminal`; the compositor owns the title bar and window controls (server-side decorations). The manifest pins SCTK **`=0.20.0`** (the 10 December decision text names 0.21.1; the manifest and lockfile are authoritative). Buffers are reallocated at device size and the surface buffer scale follows the compositor's integer scale factor.
- **Presentation controller.** `view/` owns geometry, painting, pointer, keys, overlays and dropdowns on top of `aurea-terminal-app`, reading PTY output through the runtime poll.
- **Chrome.** `chrome/` draws a menu row and a tab row in the client area from Human Interfaces tokens (`TerminalPalette`), Fluent symbols and the Terminal icon from `Aurea-Design` rasterized with resvg, and a proportional UI font; the terminal grid stays monospace. All chrome geometry is logical pixels and scaled by the canvas.
- **Overlays and menus.** Command palette (fuzzy, from the semantic command catalog), find bar with highlighting, preferences panel, and menu dropdowns with shortcut hints from the live shortcut map.
- **Text.** HarfRust, Skrifa and Swash behind a private `font_backend`.
- **Terminal features.** Selection highlight; large selectable scrollback with edge-drag scrolling; password dots (PTY echo-off detection); cursor bar/block/underline with blink and a hollow unfocused form; URL detection with Ctrl+click and Ctrl-hover underline (`links/`); prompt navigation from OSC 133;A marks; long-command notifications from OSC 133;C/D (`notify/`).
- **Screen additions.** `Cell` carries a prompt-start flag; `shell_marks` parses OSC 133 into drainable shell events that the runtime exposes through `TerminalPoll`.
- **Appearance.** The view follows an injected `AppearanceProvider`; the host passes none yet, so the chrome stays light.

### Clipboard boundary

The Terminal is only a client of the Clipboard. It extracts the selection from the Screen model, publishes it and requests paste through the standard Wayland data-device path (`copy_selection_for_wayland`, `request_wayland_paste`). The host only uses the shared `aurea-wayland-clipboard` adapter for the protocol side (`host/clipboard.rs`); the Terminal has no dependency on the Clipboard service crate and must not grow clipboard logic of its own. The Clipboard is owned and evolved by the system.

### Notification boundary

The Terminal depends only on the `NotificationProvider` contract of `aurea-desktop-api`; presentation, history and Do Not Disturb belong to the system notification service ([Aurea Notification Service](AUREA-NOTIFICATION-SERVICE.md)). The view accepts an optional provider; none is connected yet.

### Shell identity

The Live image sets the host name `aureaos` and a bash prompt `[user@AureaOS dir]$` through `/etc/profile.d/aurea-prompt.sh`, which also emits the OSC 133 marks. A rebuilt image is required for these to take effect.

### Evidence and open work

Unit tests of the touched crates passed in a headless development sandbox; CI, image, QEMU and hardware evidence are separate and not claimed. Open: menu publication to the Shell (canonical model `ApplicationMenuBar::standard`), localization of command labels, persistent preferences, host-connected providers, hover cursor feedback, accessibility integration and compositor window transitions.
