<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Terminal

Aurea Terminal is maintained as focused Rust crates rather than one monolithic application crate.

## Crate responsibilities

- **`aurea-terminal-app`** — presentation-independent application controller.
- **`aurea-terminal-core`** — PTY and terminal-session primitives.
- **`aurea-terminal-runtime`** — runtime orchestration for terminal sessions.
- **`aurea-terminal-screen`** — renderer-independent terminal grid, cells and scrollback.
- **`aurea-terminal-vt`** — renderer-independent VT protocol adapter.
- **`aurea-terminal-completion`** — provider-based command completion.
- **`aurea-terminal-wayland`** — native Wayland presentation adapter.

## Boundary rules

- Keep terminal protocol, screen state, PTY/session handling, completion, orchestration and presentation as separate responsibilities.
- Keep Wayland-specific presentation in the Wayland adapter; do not leak Wayland objects into renderer-independent crates.
- Keep the application controller independent from a specific presentation toolkit.
- Reuse AureaOS shared APIs and Human Interfaces rather than creating private copies of system contracts or design tokens.
- Add dependencies in the narrowest crate that needs them.

The root Cargo workspace is authoritative for crate membership and dependency resolution.

## Wayland adapter layout (`aurea-terminal-wayland`)

One file, one responsibility. Each folder has a `mod.rs` manager that wires its parts.

- `host/` — Wayland objects: window, seat, keyboard, pointer, output, standard `wl_data_device` clipboard path (through the shared `aurea-wayland-clipboard` adapter), integer output scale.
- `view/` — presentation controller: geometry, painter, pointer, keys, tabs, scrollbar, overlay and dropdown input, password dots, cursor, link hover, prompt jump, appearance feed, notifications.
- `chrome/` — menu row and tab row drawn in the client area (pixel layout, scaled canvas, Fluent icons rasterized from SVG, shared floating card). When the compositor offers no server-side decoration (Weston, GNOME), Terminal draws the minimize / maximize-restore / close controls, 8 px rounded corners and a 6 px resize border itself, moves the window from empty chrome (double click maximizes) and shows resize cursors; with server-side decoration it draws none of these.
- `overlay/` — command palette (Ctrl+Shift+P), find bar (Ctrl+Shift+F) and preferences panel (Ctrl+,).
- `dropdown/` — menu dropdowns with shortcut hints read from the live shortcut map.
- `links/` — URL detection in rows and opening through the desktop default handler.
- `notify/` — long-command tracking and notification wording; publishes only through the shared `NotificationProvider` contract.
- `font_backend/` — monospace terminal fonts and the proportional system UI font (HarfRust, Skrifa, Swash).
- `input/` — keyboard, click and wheel translation.

The screen crate also parses OSC 133 shell marks (`shell_marks.rs`): prompt starts are stored on cells for prompt navigation, command start/finish become shell events delivered through the runtime poll.

## Status

Implemented and unit-tested in a development sandbox (not verified on AureaOS or hardware): shell in a native window, tabs, themed chrome, command palette, find with highlighting, dropdown menus, selection highlight, large selectable scrollback, password dots, following the system light/dark scheme when an appearance provider is injected, HiDPI integer scale, Ctrl+click links, preferences panel, cursor styles and blink, prompt navigation, long-command notification hook. The Clipboard is owned by the system; Terminal is only a client of the standard Wayland path.

Still open: publishing the menu to the Shell, localization of command labels, persistent preferences, an appearance provider and a notification provider connected by the host, hover cursor feedback, visual verification on a real AureaOS session. Details: [docs/apps/aurea-terminal](../docs/apps/aurea-terminal/README.en.md).
