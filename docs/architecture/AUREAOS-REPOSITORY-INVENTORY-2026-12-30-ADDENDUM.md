<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Repository Inventory Addendum — 30 December 2026

**Scope:** corrections to the compositor, Wayland and display status recorded
by the 25 December inventory. This is a source review after the Fedora checkout
was fast-forwarded to `origin/main` at `0886bd049`; it is not a build, runtime
or hardware audit.

The [25 December inventory](AUREAOS-REPOSITORY-INVENTORY-2026-12-25.md) is a
historical snapshot. Its statements that the compositor and Wayland crates are
empty, that the root lockfile is absent, and that desktop composition refers
only to deleted compositor APIs no longer describe the checked-out tree.

## Current compositor-relevant source

- `aurea-wayland` contains a native server and modular protocol state for
  surfaces, surface trees, SHM, xdg-shell lifecycle, seats, outputs, activation,
  frame callbacks, buffer-use accounting and the data device.
- `aurea-compositor` owns a Calloop event loop and `WaylandCompositorService`,
  with source registration plus focused input, window, output, Clipboard and
  drag-overlay bridges.
- The new `aurea-compositor::scene` modules define bounded scene geometry,
  product layers, nodes, immutable snapshots and a generation-owning manager.
  `service/scene_bridge` publishes mapped toplevel roots and committed
  subsurface descendants in bottom-to-top order. Popup/Shell production and
  renderer consumption remain absent. Wayland surface snapshots now carry
  committed buffer scale and transform; logical surface dimensions are exposed
  for supported `wl_shm` buffers.
- `aurea-windowing` remains the protocol-independent authority for window and
  workspace policy.
- `aurea-display`, `aurea-kms`, and Desktop composition contain substantial
  topology, resource-retirement and event-owner code. They still do not form a
  complete scene-render-presentation path.
- `Cargo.lock` is present in the current tree.

## Current blockers and next boundary

The compositor still needs complete surface-tree scene production, renderer
resource ownership, EGL/GLES composition, frame scheduling, and integration with
Display/KMS. Existing scene and drag-overlay snapshots are API seams, not proof
that pixels are rendered on an output. The immediate modular plan and ownership
map are in [Compositor Foundation and Module Map](AUREA-COMPOSITOR-FOUNDATION.md).

No build, tests, CI, ISO creation or hardware verification were performed for
this addendum.
