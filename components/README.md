<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Components

This directory contains reusable desktop components that do not belong to the shared API, Shell, platform-compositor or terminal groupings.

## Current crates

- **`aurea-desktop`** — desktop entry point and composition root. It assembles the Shell and compositor without taking over their internal responsibilities.
- **`aurea-human-interfaces`** — native Rust UI primitives and accessible control contracts. Canonical visual specifications and source assets live separately in `Aurea-Design/`.
- **`aurea-media`** — backend-independent still and animated image decoding service.
- **`aurea-intelligence-host`** — dedicated trusted host identity boundary for future Aurea Intelligence runtime. It is not yet a running daemon and has no enabled privileged IPC endpoint.

## Boundary rules

- Keep the desktop composition root thin: it wires components together rather than reimplementing them.
- Keep media decoding independent of the compositor renderer and Wayland presentation.
- Keep native Human Interfaces code separate from editable design masters, third-party reference assets and generated visual resources.
- Add a crate here only when its responsibility does not fit an existing ownership group and is reusable beyond one application.

All crates remain members of the root Cargo workspace.
