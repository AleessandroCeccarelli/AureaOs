<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Platform

This directory contains AureaOS-owned platform services and narrow adapters to maintained Linux interfaces. AURORA defines service contracts, ownership and runtime workflow.

## Current crates

- **`aurea-compositor`** — currently an empty architectural boundary. The previous implementation was removed; no running compositor is provided.
- **`aurea-input`** — hardware-neutral input identity, capabilities, lifecycle and policy.
- **`aurea-input-linux`** — Linux input event ingestion and translation.
- **`aurea-session`** — seat/session and device-access lifecycle.
- **`aurea-wayland`** — native Wayland server services and protocol resource ownership.
- **`aurea-drm`** — DRM device identity and inventory contracts.
- **`aurea-kms`** — KMS lifecycle and presentation service.
- **`aurea-windowing`** — protocol-independent window and workspace policy.
- **`aurea-runtime`** — runtime service registration and lifecycle coordination.
- **`aurea-system-status`** — system status providers and snapshots.
- **`aurea-security`**, **`aurea-storage-local`**, **`aurea-panel-preview`** — focused platform capabilities.

Crate presence is not proof of integration into a complete desktop session. Consult the root [Roadmap](../ROADMAP.md) and complete the repository inventory before assigning implementation status.

## Ownership rules

- Keep each service independently owned; do not turn this directory into a platform mega-crate.
- Keep shared, technology-neutral contracts in `Aurea-APIs/`.
- Keep Linux-specific integration in the narrow service or adapter that uses it.
- Use maintained interfaces directly where appropriate: kernel drivers, libinput, udev, libseat, DRM/KMS, GBM, EGL and Mesa.
- Keep the desktop composition root in `components/aurea-desktop`; keep Shell behavior in `Aurea-Shell/`.
- Add a crate only when it has a distinct responsibility and a clear dependency boundary.

## Compositor status

`aurea-compositor` contains only its manifest, a minimal library root and this crate's README. It has no implementation dependencies and does not expose a working Wayland compositor. Its reconstruction is blocked on the service inventory and agreed contracts described in the roadmap.

Do not copy the structure of an external compositor framework. Build only the focused AureaOS coordination and behavior required by the product, using the existing service owners.
