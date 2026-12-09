<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Terminal — implementation architecture

- Product target: AureaOS Roma 1.0.
- Runtime target: AureaOS Roma, Linux x86_64, native Wayland session only.
- Language: Rust.
- Status: implementation plan; the application and its runtime are not yet implemented.

## Product commitment

Aurea Terminal is a release application, not a throwaway prototype. The Live ISO is its first real operating environment and test bench. It must start the shell available to the Live session without requiring an extra account-creation workflow. The terminal must not assume that network access, a remote service, ChatGPT, or a graphical diagnostics center exists.

Aurea Terminal is a normal Linux terminal. It does not implement a private command language and does not replace the configured shell. Standard programs run as ordinary child processes attached to a PTY. The terminal UI itself is not a root process and must not invent an administrative identity for the Live image.

## Architectural boundaries

The application is split into small components with one responsibility each:

1. **PTY/session backend** — allocate the PTY, spawn the configured login shell, own the child process, resize the terminal, forward input, report exit status, and terminate/reap children during tab/window shutdown.
2. **VT protocol adapter (`aurea-terminal-vt`)** — use the upstream `vte` state-machine parser and translate callbacks into Aurea-owned, renderer-independent actions. Keep the third-party parser behind this adapter.
3. **Terminal emulator core** — interpret VT/ANSI actions and maintain terminal state: grid, cursor, attributes, modes, scroll regions, alternate screen, hyperlinks and selection anchors. The parser is not the emulator and must not be mistaken for a complete terminal implementation.
4. **Output pipeline** — read PTY output away from the UI/event loop, apply bounded backpressure, decode UTF-8 incrementally, feed the emulator, and publish batches of state changes.
5. **Input pipeline** — encode keyboard/paste events according to active terminal modes and write to the PTY without blocking UI. The core exposes a renderer-independent xterm keyboard encoder; the Wayland frontend supplies text-input events and key actions.
6. **History and selection** — keep per-session scrollback, stable selection coordinates and complete copy/export semantics. There is no arbitrary line-count limit on copy. Memory/disk resource policies must be explicit, observable and must never silently truncate a requested export.
7. **Wayland application shell** — own native Wayland window lifecycle, tabs, menus, keyboard focus and accessibility integration. It must not own PTY processes or parse terminal streams.
8. **Presentation layer** — Aurea Human Interfaces tokens, typography, theme, Fluent iconography, scaling and reduced-motion behavior.

No PTY reads, process waits, parser work on unbounded output, clipboard transfer or disk export may block the graphical event loop.

## Initial dependency evaluation

The following crates are approved as implementation candidates, subject to AureaOS Linux CI, license/dependency audit and API review before they become pinned workspace dependencies:

- **portable-pty 0.9.0 (MIT):** candidate for the PTY abstraction and process spawn/lifecycle. It is an upstream component of WezTerm. It provides PTY allocation, child spawning, master reader/writer handles and terminal sizing. Keep it behind a private Aurea Terminal adapter so the application does not expose third-party types.
- **vte 0.15.0 (Apache-2.0 OR MIT):** selected VT state-machine parser, isolated behind `aurea-terminal-vt`. It delegates semantics to an Aurea-owned performer. It is not a terminal emulator, screen model, renderer or complete feature implementation.
- **Smithay Client Toolkit 0.21.x (MIT):** candidate Wayland client plumbing on top of wayland-client, including globals, xdg toplevel windows, keyboard keymap integration and DPI-aware surfaces. It is not a complete widget toolkit and does not provide AureaOS visual components. Its maturity and compatibility must be assessed before adoption.

These candidates are deliberately separated: PTY/process lifecycle, VT parsing and Wayland presentation are independent concerns. No toolkit or renderer is selected by this document. Do not introduce GTK, Qt, GNOME/KDE/Xfce UI frameworks, X11/XWayland, Vulkan or a second desktop stack.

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

## Process and resource model

- PTY creation and child spawning happen in a session worker, never in the UI event callback.
- PTY output is read on a dedicated worker or non-blocking event source and delivered in bounded chunks.
- Backpressure must be explicit. A child producing output faster than the UI can render must not cause unbounded memory growth.
- The emulator state has a single owner or an explicitly synchronized ownership model. Avoid sharing mutable grid internals between UI and reader threads.
- Resize and input writes are bounded commands; errors and child exit are delivered as typed events.
- Closing a tab sends a controlled termination sequence, waits for a bounded grace period, then escalates to process-group termination where appropriate and reaps the child. No orphaned shell processes.
- Each tab's history is independent. Export states exactly which retained range is included.

## Delivery sequence

1. Establish `aurea-terminal-core` and `aurea-terminal-vt` as separate crates with private OS/parser adapters.
2. Implement PTY lifecycle, configured-shell resolution, resize, input/output workers, cancellation and child reaping.
3. Translate the upstream VTE parser callbacks into stable Aurea-owned actions with bounded input batches.
4. Provide a renderer-independent keyboard encoder for application cursor mode, xterm modifiers, function keys, control keys and bracketed paste.
5. Implement the independent `aurea-terminal-screen` grid, cell, color, cursor and scrollback model; keep Unicode width/grapheme handling separate from rendering.
6. Implement complete VT action semantics in the screen performer, including alternate screen, DEC modes, scrolling regions and terminal replies.
7. Implement selection, clipboard source transfer and complete export semantics.
8. Select and prototype the native Wayland application presentation stack against Aurea Human Interfaces and accessibility requirements.
9. Implement tabs/windows and connect them to independent core sessions.
10. Integrate the application into the AureaOS KIWI image and validate on the Live ISO.
11. Add Aurea Diagnostics integration only after the terminal works as a standalone Linux terminal.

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
