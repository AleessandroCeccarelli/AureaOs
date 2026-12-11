<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Desktop Trash — Integration Architecture

## Canonical artwork

The six approved SVG masters remain the only editable sources:

- `aurea-human-interfaces/icons/source/system/trash/light/trash-{empty,half,full}.svg`
- `aurea-human-interfaces/icons/source/system/trash/dark/trash-{empty,half,full}.svg`

Do not duplicate these files in component directories or add a runtime SVG renderer.

## Fedora Live asset pipeline

`tools/assets/render-trash-icons.sh` rasterizes the approved SVG masters into tightly packed RGBA8 textures at 64, 96, 128 and 192 pixels. The Fedora KIWI `config.sh` hook runs this generator while the build-only `librsvg2-tools` and Python packages are still installed, then copies all 24 outputs to:

`/usr/share/aureaos/human-interfaces/icons/generated/trash/`

The hook verifies that every expected file exists and has exactly `size × size × 4` bytes before continuing. KIWI removes the SVG rasterizer, Python and other build-only packages from the final image. The compositor consumes only the generated RGBA8 payloads.

## Runtime ownership and rendering

- `Aurea-APIs/aurea-desktop-api/src/desktop/manager.rs` creates the non-removable `system:trash` item at logical position `(32, 32)`, which places it at the upper-left of the desktop by default.
- `Aurea-Shell/aurea-shell/src/desktop/trash_artwork.rs` embeds the six canonical SVG masters for shell-level semantic artwork selection.
- `Aurea-Platform/aurea-compositor/src/desktop/icon_assets.rs` resolves the theme, Trash contents state and output-scale-specific generated RGBA8 path.
- `Aurea-Platform/aurea-compositor/src/desktop/item_geometry.rs` converts the item position to per-output geometry and clipping.
- `Aurea-Platform/aurea-compositor/src/drm/smithay_output/artwork.rs` loads the validated RGBA8 snapshot, uploads it through the bounded desktop-artwork GLES cache and appends the resulting render element to the native scene.

The renderer reads from the explicit Human Interfaces asset root, defaulting to `/usr/share/aureaos/human-interfaces`. A development checkout can override it with `AUREA_HUMAN_INTERFACES_ROOT`.

## Filesystem service

The home Trash service lives in `components/aurea-desktop/src/trash/` and manages `~/.local/share/Trash` using freedesktop-style `.trashinfo` metadata. It supports move-to-trash, listing, restore, permanent deletion, emptying and a semantic contents snapshot. Restore refuses to overwrite an existing destination; permanent deletion is a separate explicit operation.

The desktop composition root supplies the initial visual Trash state to the compositor. The compositor does not scan the filesystem or perform file operations.

## Remaining integration work

- Connect Trash change notifications to the desktop model so the empty/half/full artwork updates immediately after file operations.
- Add confirmation and user feedback for restore, empty and permanent deletion.
- Add cross-filesystem Trash handling according to the applicable FreeDesktop behavior.
- Complete native desktop file discovery, generic file/folder/application artwork, item drag-and-drop and persistent positions. The current icon resolver deliberately returns an asset only for Trash; other item kinds are not yet drawn.
- Validate the generated artwork, first-frame presentation, scale variants and live Trash state on the Fedora Live image and physical display.

## Verification boundary

The source path and Fedora packaging hook are implemented. The AureaOS desktop was observed running on the target Lenovo on 7–8 December 2026, but the available record does not identify the exact ISO checksum/source commit or separately confirm that the Trash artwork, all scale variants and live state transitions were visually accepted. CI and image validation must confirm the generated payload is present in the final SquashFS; physical asset review remains the final visual acceptance test.
