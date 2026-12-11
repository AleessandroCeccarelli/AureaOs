<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Asset Tooling

This directory contains build-time utilities for validating and generating selected AureaOS visual resources. It does not own the editable artwork; canonical source files live under `Aurea-Design/`.

## Responsibilities

- **Cursor pipeline:** `validate_cursors.py`, `build_cursor_theme.py` and the focused cursor parsing/rasterization modules validate the cursor manifest and produce Xcursor themes from the canonical SVG masters.
- **Artwork renderers:** the `render-*.sh` scripts create selected runtime-ready assets for the Launcher, Terminal, context menus, locale flags, settings symbols, Trash and window chrome.
- **Image conversion:** `png_to_rgba.py` converts supported source artwork into compact RGBA payloads used by the desktop.
- **Shared cursor helpers:** `cursor_manifest.py`, `cursor_svg.py`, `cursor_rasterizer.py` and `xcursor_config.py` keep parsing, SVG inspection, rasterization and Xcursor configuration separate from the command-line entry points.

## Source and output ownership

- Editable source masters, third-party notices and design decisions belong in `Aurea-Design/`.
- Generated assets belong in the matching `generated/` directory under `Aurea-Design/`.
- Runtime installation paths are declared by the relevant Fedora image configuration; generators must not install directly into the host system.
- Never edit a generated file as if it were a source master.
- Preserve upstream filenames, licenses and provenance for third-party artwork.

## Execution rules

1. Run tools from the repository root unless a script explicitly documents another working-directory contract.
2. Resolve paths from the script location or an explicit repository root; do not rely on incidental current-directory state.
3. Keep output paths explicit and do not overwrite source masters.
4. Keep build-host rendering dependencies out of the target image unless the runtime actually needs them.
5. Keep each renderer focused on one asset family; do not create a universal script with unrelated modes.

The root `tools/README.md` defines the broader tooling layout. Individual asset collection READMEs remain authoritative for their formats, provenance and packaging details.
