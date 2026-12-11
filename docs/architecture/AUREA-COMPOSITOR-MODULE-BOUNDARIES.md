<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Compositor — Module Boundaries

## Architectural rule

`AureaCompositor` is the single authoritative compositor state owner. Its source modules divide responsibilities; they do not create competing state owners, extra event loops or additional services.

## Compositor composition root

`Aurea-Platform/aurea-compositor/src/compositor.rs` owns the `AureaCompositor` state aggregate, construction and Smithay protocol trait wiring. New session behavior belongs in the narrowest module under `src/compositor/`.

| Module | Owns | Must not own |
|---|---|---|
| `compositor/protocol_resources.rs` | Trusted input-method authorization, clipboard client registration, SHM and DMA-BUF lifecycle access. | Clipboard storage or GPU allocation policy. |
| `compositor/desktop_services.rs` | Desktop manager projections, Trash state publication and animated-media lifecycle. | Shell session policy or application implementations. |
| `compositor/workspace_transitions.rs` | Workspace OSD and transition progression. | Workspace window membership or tiling algorithms. |
| `compositor/windows.rs` | Window/popup manager access and frame callback coordination. | Window manager's internal data model. |
| `compositor/cursor.rs` | Cursor warmup, locate scaling and animation state. | Pointer device discovery or cursor-theme file parsing. |
| `compositor/pointing_devices.rs` | Pointing device registration, removal and absolute-pointer output mapping. | Touchscreen calibration. |
| `compositor/touchscreen_management.rs` | Touchscreen capability synchronization, output mapping and calibration. | Generic pointer policy. |
| `compositor/interaction.rs` | Gesture profile and interaction engine access. | Input protocol dispatch. |
| `compositor/output_membership.rs` | Surface/output membership reconciliation and cleanup. | DRM connector discovery or output configuration. |

## Window manager

`Aurea-Platform/aurea-compositor/src/window_manager/mod.rs` owns one `WindowManager` state aggregate, its stable constants and construction. Its focused implementation modules are:

| Module | Owns |
|---|---|
| `workspace.rs` | Active workspace and moving windows between workspaces. | Workspace layout policy. |
| `tab_groups.rs` | Tab-group membership, activation and hit-testing of tab/caption targets. | Global stacking policy. |
| `state.rs` | Floating, minimized, maximized, restore and stacking state transitions. | Geometry calculations. |
| `tiling.rs` | Tiling order and mapped/active tile projections. | Tiling geometry algorithms (owned by the tiling domain). |
| `geometry.rs` | Window location, size, resize and buffer geometry updates. | Workspace membership. |
| `lifecycle.rs` | Removal of dead toplevels and tab membership pruning. | Session shutdown. |
| `queries.rs` | Read-only window and workspace projections. | State mutation. |

## Dependency and ownership constraints

1. Keep one `AureaCompositor` and one `WindowManager` as authoritative state owners.
2. A module may implement methods on its parent manager; it must not shadow or mirror manager state.
3. Use narrow `pub(super)` visibility for cross-module helpers and `pub(crate)` only for crate-internal contracts.
4. Keep DRM/KMS, GBM, EGL/GLES, libinput, Udev and libseat integration in their existing platform adapter modules.
5. Keep shared technology-neutral contracts in `Aurea-APIs/aurea-desktop-api`.
6. Keep window policy separate from Smithay protocol plumbing and rendering.
7. Preserve behavior and public method signatures during structural moves.
8. Do not run builds or tests during the current structural pass; run one grouped verification after the refactor is complete and requested.

## DRM presenter registry

`Aurea-Platform/aurea-compositor/src/drm/output_registry/mod.rs` owns the one authoritative `SmithayOutputRegistry`, including presenter instances and the staged modeset transaction state. Its focused implementation modules are:

| Module | Responsibility |
|---|---|
| `drm/output_registry/pending_frames.rs` | Pending frame deadline and cursor-work queries. |
| `drm/output_registry/mode_transaction.rs` | Atomic multi-output modeset staging, finalization and rollback. |
| `drm/output_registry/crtc_routing.rs` | CRTC ownership and VBlank-to-output routing. |
| `drm/output_registry/invalidation.rs` | Transaction invalidation and recovery when a device/output disappears or changes. |
| `drm/output_registry/lifecycle.rs` | Presenter removal, device teardown, disable and clear. |

Do not duplicate the presenter map or staged-transaction flags in another manager. The registry modules are implementation facets of one owner.

## Render scene and surface composition

`Aurea-Platform/aurea-compositor/src/render.rs` remains the render-scene composition root: it owns the immutable `RenderScene` snapshot, its presentation state and the builder/accessor API. Surface-tree traversal and renderer-facing extraction live in `render/surface_composition.rs`.

| Module | Responsibility |
|---|---|
| `render/surface_composition.rs` | Wayland surface-tree hit testing, Smithay render-element generation, surface identity collection, SHM/DMA-BUF snapshots and authoritative cross-buffer stacking order. |
| `render/surface_tree.rs` | Surface-tree traversal and per-surface snapshot collection. |
| `render/shm_buffer.rs` | Validated SHM buffer snapshots and bounded image operations. |
| `render/shm_surface.rs` | SHM surface buffer access and lifecycle. |
| `render/dmabuf_layout.rs` | DMA-BUF plane/layout validation and normalization. |
| `render/geometry.rs` | Output-independent render geometry calculations. |
| `render/cursor.rs` | Named cursor placement geometry. |
| `render/text.rs` | Render-time text shaping and raster preparation. |

The scene snapshot remains the single source of truth for a frame. The extraction module may read it, but must not create another scene owner or reorder SHM and DMA-BUF surfaces independently.

## GPU inventory and selection

`Aurea-Platform/aurea-compositor/src/gpu.rs` owns the single `GpuManager` inventory and device lifecycle state. Discovery metadata is collected separately; policy selection is implemented in `gpu/selection.rs`.

| Module | Responsibility |
|---|---|
| `gpu/discovery.rs` | Read-only GPU discovery and selection metadata collection. |
| `gpu/selection.rs` | Primary GPU policy, explicit render preference and runtime-ready render-device candidate selection. |

The GPU manager does not open DRM devices, create EGL contexts or own output presenters. A selected candidate is not considered render-capable until the caller confirms that its live GLES backend is initialized. Each output remains presented by its owning DRM device.
