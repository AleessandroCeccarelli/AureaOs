<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Platform

This directory contains AureaOS-owned platform services, the desktop compositor and narrow adapters to the Linux platform. AURORA defines the service contracts, ownership and runtime workflow; platform adapters translate maintained Linux interfaces into AureaOS domain types.

## Current workspace crates

- **`aurea-compositor`** — current Wayland compositor. It still uses external compositor framework for transitional protocol, input, DRM/KMS and rendering integration; Smithay is not the target architecture.
- **`aurea-input`** — AureaOS-owned, hardware-neutral input services and managers. The Linux backend is being separated from the compositor and will use Linux/libinput interfaces directly, without a Smithay dependency.

## Ownership rules

- Keep the compositor as an independent crate. Do not turn this directory into a single platform mega-crate.
- Keep shared, technology-neutral contracts in `Aurea-APIs/`; platform-specific Linux integration belongs in dedicated AureaOS backend modules/crates.
- Smithay is transitional and must not be introduced into new AureaOS services or public contracts. Remove it completely after Input, Video, compositor and Wayland protocol responsibilities have native AureaOS implementations.
- Use upstream Linux infrastructure directly where appropriate: kernel drivers, libinput, udev, libseat, DRM/KMS, GBM, EGL and Mesa. Do not rewrite drivers, duplicate standard infrastructure, or make Smithay the owner of AureaOS behavior.
- The desktop composition root remains in `components/aurea-desktop`; session lifecycle and desktop interaction coordination remain in `Aurea-Shell/`.
- Add another crate here only when it has a distinct responsibility and a clear dependency boundary.

The directory name describes an ownership boundary, not a promise that every low-level Linux service is reimplemented by AureaOS. AureaOS owns its integration, services, lifecycle and compositor; established kernel and userspace infrastructure remains reusable beneath that boundary.

## Compositor source boundaries

`aurea-compositor/src/compositor.rs` is the compositor state/composition root: it owns the `AureaCompositor` state aggregate, constructor and protocol trait wiring. Session behavior is implemented in focused modules under `aurea-compositor/src/compositor/`.

| Module | Responsibility |
|---|---|
| `protocol_resources.rs` | Trusted input-method authorization, clipboard client lifecycle, Wayland SHM and DMA-BUF state. |
| `desktop_services.rs` | Desktop manager access, Trash projection and animated media lifecycle. |
| `workspace_transitions.rs` | Workspace OSD and transition state. |
| `windows.rs` | Window manager access, popup lifecycle and frame callback coordination. |
| `cursor.rs` | Cursor asset warmup, locate scaling and animation state. |
| `pointing_devices.rs` | Pointing-device registration and absolute-pointer output assignment. |
| `touchscreen_management.rs` | Touchscreen capability, output assignment and calibration. |
| `interaction.rs` | Gesture profile and interaction engine access. |
| `output_membership.rs` | Surface/output membership reconciliation and cleanup. |

`aurea-compositor/src/window_manager/` follows the same pattern: `mod.rs` owns the manager state and construction; focused modules cover geometry, lifecycle, motion, queries, snap groups, tiling and workspaces. `state/` separates visibility, floating, minimize, maximize and stacking operations; `tab_groups/` separates membership, hit testing and read-only queries. These remain modules of one manager, not independent services.

The desktop appearance manager and pointing-device manager follow the same ownership rule. Their implementation facets live under `desktop/manager/` and `input/pointing/manager/`; tests and deterministic stress scenarios are colocated under each manager's `tests.rs` and `stress.rs` modules.

Do not duplicate state across modules or introduce extra managers merely to shorten files. Keep one authoritative manager per domain and delegate narrowly scoped operations to its modules. Shared contracts stay in `Aurea-APIs/`; renderer and device integration stay behind their existing platform boundaries.

### DRM presenter ownership manager

`aurea-compositor/src/drm/output_registry/mod.rs` is the single `SmithayOutputRegistry` owner. Its implementation is divided into:

| Module | Responsibility |
|---|---|
| `pending_frames.rs` | Pending KMS frame deadlines and cursor work queries. |
| `mode_transaction.rs` | Multi-output modeset staging, commit and rollback. |
| `crtc_routing.rs` | CRTC ownership lookup and VBlank routing. |
| `invalidation.rs` | Marking and recovering mode batches invalidated by device/output changes. |
| `lifecycle.rs` | Presenter removal, device teardown, disable and registry clearing. |

The registry remains the sole owner of presenter instances and transaction state in the current implementation. This Smithay-backed registry is transitional: the Video migration will replace its ownership and backend mechanisms with AureaOS-native DRM/KMS services. The modules do not create independent registries or parallel KMS state.
