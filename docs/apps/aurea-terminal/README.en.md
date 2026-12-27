# Aurea Terminal

> Native Wayland application with themed chrome, menus, command palette and find. Menu publication to the Shell and the Shell side of appearance publication are still open — see Status.

## Overview

Aurea Terminal is the native terminal application for AureaOS. It is designed to provide a modern command-line environment integrated with the desktop and consistent with the system's visual identity and engineering principles.

The goal is to combine the familiar workflows of Unix terminals with a polished, accessible and reliable graphical experience. The interface, menus and interactions are documented in [Native application](#native-application).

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
- The tab manager is a UI-independent backend component; the native window draws the tab strip on top of it (see Native application). Tab animations are not implemented.
- Up/Down history navigation: results are filtered by the initial input prefix, and the original draft is restored when moving past the newest entry. An empty prompt browses the full history.
- Explicit search within the current tab's history, newest results first and capped at 200 entries per request.
- Clipboard: selections from the visible grid and retained scrollback are extracted from the Screen model and offered as UTF-8 text through the standard Wayland data-device path; paste is requested through the same standard path and delivered to the tab that asked, using the shell's bracketed-paste mode. The Terminal is only a client of the system Clipboard: it does not implement a clipboard, history or permission policy of its own, and clipboard behavior is owned and evolved by the system service.
- Local completion uses scan limits and never executes suggestions. The engine is synchronous, so the graphical integration must call it from a worker rather than the compositor event loop.
- Native Bash/Zsh/Fish completion is not implemented yet; quoted and escaped forms are reserved for a future isolated shell adapter.

- Validated application preferences: font size (8–32 pt), scrollback (up to 100,000 rows), cursor shape and blink, copy-on-select, and confirmation before closing a session with running processes. Defaults are conservative and bounds are enforced before accepting changes.
- Shared preferences can be passed to the session manager when creating a tab: the scrollback budget is captured by the new session. Later changes apply to newly created tabs and do not silently resize the memory budget of already-running tabs.
- This module defines the preference model and validation. The preferences panel (`Ctrl+,`) edits it; preferences are saved to `$XDG_CONFIG_HOME/aureaos/terminal.conf` (`key=value`; unknown or out-of-range entries are ignored, a damaged file means defaults).

- Semantic command catalog for File, Edit, View, and Search menus, using localization keys rather than hard-coded backend labels.
- Configurable shortcut map: New Tab `Ctrl+Shift+T`, Close Tab `Ctrl+Shift+W`, Copy `Ctrl+C` (with a selection; otherwise it stays the shell interrupt) / `Ctrl+Insert` / `Ctrl+Shift+C`, Paste `Ctrl+V` / `Shift+Insert` / `Ctrl+Shift+V`, Find `Ctrl+Shift+F`, Clear Scrollback `Ctrl+Shift+K`, Next Tab `Ctrl+Tab`, Previous Tab `Ctrl+Shift+Tab`, font size `Ctrl++` / `Ctrl+-` / `Ctrl+0`, and Fullscreen `F11`.
- Chords resolve to semantic commands and do not execute UI operations directly. Conflicts are rejected without changing the previous map. Super remains reserved for the desktop, and `Ctrl+C` without Shift continues to reach the shell as an interrupt.
- The catalog and map are backend components; the window's menus, command palette and shortcuts use them. There is no shortcut customization screen yet.

- A single command dispatcher provides the semantic entry point for menus, keyboard shortcuts and the future command palette. The runtime executes tab creation/closing, cyclic tab navigation, scrollback clearing and font-size changes; typed effects are returned for window-level operations owned by the graphical frontend.
- Copy and paste commands copy the active tab selection (including selections spanning scrollback) and request paste through the standard Wayland path; pasted text reaches the PTY using bracketed paste.
- Active output search is exposed through the dispatcher and the Screen model; the window provides the find bar with match highlighting, a counter and navigation.
- Font commands update the shared preference model in 1 pt steps within the 8–32 pt bounds and the window applies them immediately. Changes are saved automatically.

- New `aurea-terminal-app` crate: toolkit-independent controller for one Terminal window. It coordinates tabs, shortcuts, preferences, render snapshots, per-tab selection and viewport, search, and the shared Clipboard bridge. It does not own rendering or the Wayland lifecycle.
- Paste requests are pinned to the tab that initiated them and delivered only if that session still exists, preventing text from being pasted into a different tab after focus changes.
- The controller exposes snapshots and state to the Wayland adapter, which owns the window and rendering.

## How to use it

1. **Tabs.** Use the round "+" button, `Ctrl+Shift+T`, or File ▸ New tab; switch by clicking a tab or with `Ctrl+Tab`; close with the × on the tab or `Ctrl+Shift+W`.
2. **Commands.** Type in the terminal area as in any Linux terminal; the shell is your configured user shell.
3. **Select and copy.** Drag with the mouse (double and triple click select a word and a line); dragging past the edge keeps scrolling, so very long selections are possible. Copy with `Ctrl+C` (it copies and clears the selection; with no selection it interrupts the command, as in Windows Terminal), `Ctrl+Insert` or `Ctrl+Shift+C`; paste with `Ctrl+V`, `Shift+Insert` or `Ctrl+Shift+V`. Right click opens a menu (Copy, Paste, Find, Clear scrollback). There is no middle-button paste, by design: AureaOS follows the Windows clipboard.
4. **Search and navigate.** `Ctrl+Shift+F` opens Find; `Ctrl+Shift+Up/Down` jumps between prompts; the wheel and the scrollbar move through the scrollback.
5. **Anything else.** `Ctrl+Shift+P` opens the command palette, `Ctrl+,` the preferences, `Ctrl`+click opens a link.

The full shortcut table is in [Native application](#native-application). Features that are not done yet are listed at the end of that section.

## Documentation layout

Each AureaOS application is documented under `docs/apps/<app-name>/`, with Italian and English versions maintained together. This directory can also contain application-specific user guides and technical notes as they become useful.

## Native application

The `aurea-terminal-wayland` crate is the native Wayland client (application id `org.aureaos.Terminal`, executable `aurea-terminal`). It is a normal unprivileged client built directly on `wayland-client` and `wayland-protocols` with xkbcommon (no client toolkit) and does not own DRM/KMS or compositor internals. It drives `aurea-terminal-app` and renders through an Aurea-owned CPU pipeline into shared-memory buffers.

### Window and visual design

- **Compositor-owned title bar.** The title bar and its three window controls stay with the compositor (server-side decorations). The application draws everything below it.
- **Client-area chrome (two rows).** A menu row (File, Edit, View, Tabs, Help and a round "new tab" button) and a tab row (Aurea Terminal icon, title, close button; the active tab has rounded top corners and an accent underline). Colors come from the Human Interfaces tokens through `TerminalPalette`; symbols are the Fluent icons shipped in `Aurea-Design`, rasterized from SVG. The proportional system font is used for the interface, a monospace font for the terminal grid.
- **Terminal area.** Dark, with inner padding and a thin scrollbar.
- **Appearance.** Light and dark palettes. The host connects `aurea-appearance-client`, which follows the XDG Settings portal (`org.freedesktop.appearance` `color-scheme`/`contrast`, the same channel GTK, Qt and Flatpak apps use) and retries until it appears. **AureaOS does not publish that portal setting yet, so the window stays light until the Shell does.**
- **HiDPI.** Integer output scale: chrome, icons, fonts, overlays and the grid are rendered at device resolution and the buffer scale is set on the surface, so the compositor does not upscale.

### Interaction

- **Menus** open as dropdowns under the menu row, show shortcut hints read from the live shortcut map, and close with Esc or an outside click.
- **Command palette** (`Ctrl+Shift+P`): fuzzy search over the semantic command catalog.
- **Find** (`Ctrl+Shift+F`): highlights every match in the output and scrollback, with a counter and next/previous navigation. Three options sit in the bar: match case (`Alt+C`), whole word (`Alt+W`) and regular expression (`Alt+R`); an invalid regular expression turns the counter into the theme's critical color. `F3` / `Shift+F3` jump to the next or previous match even with the bar closed; the last query and options are remembered.
- **Rename tab** (Tabs ▸ Rename tab, or double click on the tab): the chosen name wins over the title the program sets; an empty name restores it. Names live as long as the tab does.
- **Help.** The Help menu opens the palette, a window listing **every shortcut** (read from the live map, scrolls with Up/Down) and the **About** card. Two-state items such as Read-only show a check mark.
- **Preferences panel** (`Ctrl+,` or File ▸ Preferences): font size, cursor style, cursor blink, copy-on-select, confirmation before closing a running process, color scheme. It is keyboard driven (Up/Down, Enter to change, Shift+Enter to go back, Esc to close) and edits the shared preference model; every change is saved to `$XDG_CONFIG_HOME/aureaos/terminal.conf` (atomic write) and restored at the next start.
- **Selection and scrollback.** Selection is highlighted; dragging past the top or bottom edge scrolls, so a selection can span far more than one screen. Copy and paste use only the standard Wayland data-device path owned by the system Clipboard: the Terminal is just a client of it.
- **Password prompts.** While the shell waits for a password with echo off, one white asterisk (the terminal text color) per typed character is drawn.
- **Color schemes.** Aurea (follows the system light/dark theme and the AureaOS tokens), Campbell, Solarized Dark and Solarized Light, chosen in the preferences or cycled with View ▸ Change color scheme. A scheme replaces the canvas colors (background, text, cursor, selection and all 16 ANSI colors); the window chrome keeps following the system theme. Saved as `color_scheme=` in `terminal.conf`.
- **Cursor.** Bar, block or underline according to the preferences, blinking while the window has focus and shown as a hollow block when it does not.
- **Links.** URLs (`http`, `https`, `file`, `mailto`) in the output are underlined while `Ctrl` is held over them, and `Ctrl`+click opens them with the desktop default handler. Links declared by applications with OSC 8 (`ls --hyperlink`, `gcc`, `rg`…) cover their whole label and win over a URL written in the text; only `http`, `https`, `file` and `mailto` targets are accepted, and nothing opens without an explicit `Ctrl`+click. Because the label can differ from the target, treat an OSC 8 link like any link in a message. While a link is under the pointer with `Ctrl` held, the hand cursor is requested through `wp_cursor_shape_v1`; a compositor without that protocol keeps its own cursor (the AureaOS compositor now offers it, not yet verified on a real session).
- **Prompt navigation.** With shell integration marks (OSC 133;A), `Ctrl+Shift+Up` / `Ctrl+Shift+Down` (or View ▸ Previous/Next prompt) jump between prompts in the scrollback. Shells that do not emit the mark simply have nothing to jump to.
- **Long-command notification.** With shell marks 133;C/D, a command that ran 10 seconds or more and ended while the window or tab was not being watched is reported through the shared `NotificationProvider` contract ("Command finished", or "Command failed" with the exit status). The host connects the shared `aurea-notification-client` (standard `org.freedesktop.Notifications` on the session bus); the notice reaches the system service, which **does not display notifications yet** (presentation sink pending). See [Aurea Notification Service](../../architecture/AUREA-NOTIFICATION-SERVICE.md).

- **Language.** Menus, command palette, preferences, find/palette placeholders and the long-command notification use the shared AureaOS catalog (`TerminalText` in `aurea-human-interfaces`) in the session language (`LC_ALL`/`LC_MESSAGES`/`LANG`): Italian, English, German, French, Spanish, Portuguese; other languages fall back to English. Shortcut key names stay as they are.

### Keyboard shortcuts

| Action | Shortcut |
|---|---|
| New tab / Close tab | `Ctrl+Shift+T` / `Ctrl+Shift+W` |
| Next / previous tab | `Ctrl+Tab` / `Ctrl+Shift+Tab` |
| Copy / Paste | `Ctrl+C` (selection) or `Ctrl+Insert` / `Ctrl+V` or `Shift+Insert`; `Ctrl+Shift+C` / `Ctrl+Shift+V` also work |
| Find / next / previous | `Ctrl+Shift+F` / `F3` / `Shift+F3` |
| Command palette | `Ctrl+Shift+P` |
| Preferences | `Ctrl+,` |
| Previous / next prompt | `Ctrl+Shift+Up` / `Ctrl+Shift+Down` |
| Font size | `Ctrl++` / `Ctrl+-` / `Ctrl+0` |
| Clear scrollback | `Ctrl+Shift+K` |
| Full screen | `F11` |
| Open link | `Ctrl`+click |

`Ctrl+C` without Shift still reaches the shell as an interrupt, and `Super` stays reserved for the desktop.

### AureaOS identity in the shell

The Live image sets the host name to `aureaos` and installs `/etc/profile.d/aurea-prompt.sh`, so the interactive bash prompt reads `[user@AureaOS directory]$` instead of the base distribution's name. The same file emits the OSC 133 marks used by prompt navigation and long-command notifications. These changes live in `tools/iso/fedora/config.sh` and need a rebuilt image to take effect.

### Code layout (`aurea-terminal-wayland`)

One file, one responsibility; each folder has a manager (`mod.rs`) that wires its parts: `host/` (Wayland objects), `view/` (presentation controller), `chrome/` (menu and tab rows, canvas, icons), `overlay/` (palette, find, preferences), `dropdown/` (menus), `links/` (URL detection and opening), `notify/` (long-command notifications), `font_backend/` (terminal and UI fonts), `input/`. Geometry, theme, render plan, CPU renderer, SHM buffer policy and frame pipeline remain separate modules.

### Text engine

An Aurea-owned composition of HarfRust (shaping), Skrifa (font parsing and metrics) and Swash (glyph rasterization) is integrated behind a private `font_backend` module, so no third-party type reaches the renderer or a public API. See [Aurea Terminal Text Rendering](../../architecture/AUREA-TERMINAL-TEXT-RENDERING.md).

### Not done yet

- Publishing the application menu to the Shell (no transport exists yet; the canonical model is `ApplicationMenuBar::standard` in `aurea-desktop-api`).
- A pointer-driven settings screen.
- The Shell side of the appearance channel: a portal Settings backend publishing the session's Light/Dark choice (the Shell's appearance controller is not yet fed by the Settings theme).
- Accessibility integration, window open/close transitions by the compositor.
- Verification on a real AureaOS session and on hardware.

## Status and validation

Evidence level: **implemented in source and unit-tested; not yet integrated with the system services above, and not verified on AureaOS.** The unit tests of the touched crates were run in a headless development sandbox (including a few screenshots of the chrome under a headless Wayland compositor); CI results, the Live image, QEMU and physical hardware are separate evidence and are not claimed here. Development takes place directly on `main`.
