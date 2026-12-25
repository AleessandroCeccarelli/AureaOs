<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Compositor — Reconstruction Boundary

**Status:** target architecture guide. The former compositor implementation was removed on 25 December 2026. This document does not describe current source modules.

## Current state

`Aurea-Platform/aurea-compositor` is an empty crate boundary with no implementation dependencies. It does not provide a Wayland server runtime, window manager integration, scene renderer or display presenter.

The compositor will be reconstructed only after the repository inventory and service ownership review described in the root roadmap.

## Target responsibility

The compositor is a focused coordinator. It must not become the owner of policy or duplicated state that belongs to dedicated AureaOS services.

| Domain | Authoritative owner |
|---|---|
| Wayland display, clients, resources and protocol lifecycle | `aurea-wayland` |
| Session, seat access and device lifecycle | `aurea-session` |
| Hardware-neutral input identity, capabilities and policy | `aurea-input` |
| Linux input event ingestion | `aurea-input-linux` |
| DRM device identity and inventory | `aurea-drm` |
| Atomic modeset, presentation completion and recovery | `aurea-kms` |
| Window and workspace policy | `aurea-windowing` |
| Shell, Dock, Launcher, panels and desktop interaction | `aurea-shell` |
| Shared technology-neutral contracts | `aurea-desktop-api` |

This table records intended ownership boundaries, not a claim that the complete production integration already exists.

## Reconstruction principles

1. Inventory existing service APIs and consumers before writing compositor code.
2. Define one owner for every state object and resource lifecycle.
3. Keep Wayland protocol resources separate from window policy and rendering.
4. Keep renderer-neutral scene meaning separate from GPU and KMS handles.
5. Keep Linux-specific types inside their owning platform adapters.
6. Use standard Wayland protocols and public Linux interfaces.
7. Keep modules small and responsibility-focused; avoid catch-all managers and generic frameworks.
8. Do not introduce C++ or language bridges.
9. Do not add X11 or Xwayland.
10. Do not run builds, tests, CI or hardware verification during the reconstruction phase.

## Required future modules

The exact module tree is intentionally undecided until the inventory is complete. At minimum, the design must account for protocol/client lifecycle, surface state, focus and window coordination, scene description, frame scheduling, shell integration and orderly shutdown. These responsibilities must be split according to real ownership and consumers, not copied from another project's source tree.

See [AureaOS Roadmap](../../ROADMAP.md) for phase order and acceptance conditions.
