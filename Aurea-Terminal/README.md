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
