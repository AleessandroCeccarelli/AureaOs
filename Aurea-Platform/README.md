<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Platform

This directory contains AureaOS components that implement the native desktop platform boundary.

## Current workspace crates

- **`aurea-compositor`** — native Wayland compositor built on Smithay. It owns AureaOS compositor policy, surface lifecycle, scene composition, input integration, and the GLES2/EGL presentation adapter.

## Ownership rules

- Keep the compositor as an independent crate. Do not turn this directory into a single platform mega-crate.
- Keep shared, technology-neutral contracts in `Aurea-APIs/`; platform-specific Smithay, DRM/KMS, GBM, libinput, Udev, and libseat integration belongs in the relevant platform adapter.
- Fedora, Mesa, Smithay, and established Linux services remain responsible for their upstream infrastructure. AureaOS should add only the integration and product policy it owns.
- The desktop composition root remains in `components/aurea-desktop`; session lifecycle and desktop interaction coordination remain in `Aurea-Shell/`.
- Add another crate here only when it has a distinct responsibility and a clear dependency boundary.

The directory name describes an ownership boundary, not a promise that every low-level Linux service is reimplemented by AureaOS.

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

The registry remains the sole owner of presenter instances and transaction state. The modules do not create independent registries or parallel KMS state.
