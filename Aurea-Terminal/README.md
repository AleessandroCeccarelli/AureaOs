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

One file, one responsibility. Each folder has a `mod.rs` that wires its parts.

- `host/` — Wayland objects: window, seat, keyboard, pointer, output, standard `wl_data_device` clipboard.
- `view/` — presentation controller: geometry, painter, pointer, keys, tabs, scrollbar, overlays, dropdowns, password dots.
- `chrome/` — menu row and tab row drawn in the client area (pixel layout, canvas, Fluent icons rasterized from SVG, shared floating card). The title bar and its three window controls stay compositor-owned.
- `overlay/` — command palette (Ctrl+Shift+P) and find bar (Ctrl+Shift+F).
- `dropdown/` — menu dropdowns with shortcut hints read from the live shortcut map.
- `font_backend/` — monospace terminal fonts and the proportional system UI font (HarfRust, Skrifa, Swash).
- `input/` — keyboard, click and wheel translation.

## Status

Working: shell in a native window, tabs, themed chrome, command palette, find with highlighting, dropdown menus, selection highlight, scrollback with a large selectable range, password dots for echo-off prompts, standard Wayland clipboard (owned by the system, Terminal is only a client).

Still open: following the system light/dark setting (chrome is light until the appearance service is connected), publishing the menu to the Shell, HiDPI scale, hyperlinks, preferences UI, localization of command labels, visual verification on a real AureaOS session.
