<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Compositor — Module Boundaries

## Architectural rule

`AureaCompositor` is the single authoritative compositor state owner. Its source modules divide responsibilities; they do not create competing state owners, extra event loops or additional services.

## Compositor composition root

`Aurea-Platform/aurea-compositor/src/compositor.rs` owns the `AureaCompositor` state aggregate, construction and legacy compositor backend protocol trait wiring. New session behavior belongs in the narrowest module under `src/compositor/`.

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
| `tab_groups/mod.rs` | Tab-group membership and mutation coordinator. | Pointer hit testing and read-only projections. |
| `tab_groups/hit_testing.rs` | Tab and caption hit testing. | Membership mutation. |
| `tab_groups/queries.rs` | Read-only tab-group projections. | Membership mutation. |
| `state/mod.rs` | State-operation module boundary. | Owning a second window-manager state. |
| `state/visibility.rs` | Visibility coordinator. | Geometry algorithms. |
| `state/floating.rs` | Floating state transitions. | Workspace membership. |
| `state/minimize.rs` | Minimize and restore transitions. | Window lifecycle destruction. |
| `state/maximize.rs` | Maximize and restore geometry. | Tiling layout algorithms. |
| `state/stacking.rs` | Stacking order mutations. | Tab-group membership. |
| `tiling.rs` | Tiling order and mapped/active tile projections. | Tiling geometry algorithms (owned by the tiling domain). |
| `geometry.rs` | Window location, size, resize and buffer geometry updates. | Workspace membership. |
| `lifecycle.rs` | Removal of dead toplevels and tab membership pruning. | Session shutdown. |
| `queries.rs` | Read-only window and workspace projections. | State mutation. |
| `snap_groups.rs` | Snap-group membership and geometry policy. | Rendering thumbnails. |
| `motion.rs` | Window-transition scheduling and sampling integration. | GPU presentation. |

## Desktop appearance manager

`Aurea-Platform/aurea-compositor/src/desktop/manager.rs` owns one `DesktopManager` state aggregate and immutable frame snapshot creation. Its focused implementation modules are:

| Module | Responsibility |
|---|---|
| `desktop/manager/appearance.rs` | Theme and background selection. |
| `desktop/manager/wallpaper.rs` | Per-workspace wallpaper selection and workspace switching. |
| `desktop/manager/tests.rs` | Deterministic behavior tests for the manager facade. |
| `desktop/manager/stress.rs` | Repeated workspace/snapshot and appearance-state stress scenarios. |

## Pointing-device manager

`Aurea-Platform/aurea-compositor/src/input/pointing/manager.rs` owns one `PointerManager` state aggregate. Its focused implementation modules are:

| Module | Responsibility |
|---|---|
| `pointing/manager/inventory.rs` | Device connect/disconnect and preference reconciliation. |
| `pointing/manager/preferences.rs` | Touchpad/pen/gesture preferences and persistence; mouse profile calls delegate to `aurea-input::MouseManager`. |
| `pointing/manager/buttons.rs` | Compositor adapter for button mapping persistence and delegation to the `aurea-input` mouse-button service. |
| `pointing/manager/tests.rs` | Inventory, preference and device-class behavior tests. |
| `aurea-input/src/mouse.rs` | Per-mouse runtime profiles, kind validation and device cleanup. |
| `aurea-input/src/mouse_buttons.rs` | Mouse-button state, physical mapping latch and multi-device seat aggregation. |
| `aurea-input/src/mouse_scroll.rs` | Hardware-neutral wheel scaling, natural direction and high-resolution v120 preservation. |
| `aurea-input/src/mouse_acceleration.rs` | Backend-independent acceleration plan based on supported profiles and current device state. |
| `aurea-input/src/mouse_shake.rs` | Per-device shake-to-locate gesture detection from unaccelerated motion deltas. |

## Dependency and ownership constraints

1. Keep one `AureaCompositor` and one `WindowManager` as authoritative state owners.
2. A module may implement methods on its parent manager; it must not shadow or mirror manager state.
3. Use narrow `pub(super)` visibility for cross-module helpers and `pub(crate)` only for crate-internal contracts.
4. Keep DRM/KMS, GBM, EGL/GLES, libinput, Udev and libseat integration in their dedicated AureaOS platform services and adapters.
5. Keep shared technology-neutral contracts in `Aurea-APIs/aurea-desktop-api`.
6. Keep window policy separate from legacy compositor backend protocol plumbing and rendering.
7. Preserve behavior and public method signatures during structural moves.
8. Do not run builds or tests during the current structural pass; run one grouped verification after the refactor is complete and requested.

## Rendering pipeline coordinator

`Aurea-Platform/aurea-compositor/src/server/rendering.rs` is the single
frame-pipeline coordinator. It owns no duplicate renderer, presenter, output
inventory or transaction state; it sequences the existing owners and delegates
each operation to a focused module.

| Module | Responsibility |
|---|---|
| `server/rendering.rs` | Ordering: retire expired outputs, resolve invalidated display transactions, then dispatch eligible frames. |
| `server/rendering/timeouts.rs` | Detect expired page flips, disable affected outputs, withdraw them from Wayland/output inventory and reconcile the remaining display inventory. |
| `server/rendering/dispatch.rs` | Select pending output frames, resolve their transitional device/renderer and invoke the shared render-scene contract. |
| `server/rendering/failures.rs` | Abort staged KMS modes and complete the pending display-configuration request on rendering preparation failure. |
| `server/rendering/legacy compositor backend_gles_backend.rs` | Transitional adapter from the render-backend contract to legacy compositor backend GLES presenter methods. It is an adapter only, not a second renderer owner. |

The decomposition preserves the current runtime behavior and makes the
remaining legacy compositor backend boundary explicit. It does **not** make the render path
native: frame selection still resolves a legacy compositor backend `DrmNode`, the GLES renderer
is still legacy compositor backend-owned, and presentation still goes through
`legacy compositor backendDrmOutput`. Future native rendering work must replace these concrete
adapters with AureaOS-owned services without turning this coordinator into a
general-purpose compositor framework.

## DRM device ownership decomposition

`Aurea-Platform/aurea-compositor/src/drm/device.rs` is the device-owner
facade. It retains the single libseat registration, canonical AureaOS device
identity and lifecycle state; focused implementation modules divide the
operations without creating a second device manager.

| Module | Responsibility |
|---|---|
| `drm/device.rs` | Stable `DrmDevice` facade and identity/path accessors. |
| `drm/device/error.rs` | Device acquisition, lifecycle and closure error vocabulary. |
| `drm/device/lifecycle.rs` | Primary-device acquisition, libseat open/close ordering and active-state query. |
| `drm/device/native.rs` | Descriptor cloning, `LinuxDrmDevice` construction and Aurea KMS resource leases. |
| `drm/device/legacy.rs` | The only device-owner module allowed to construct legacy compositor backend's DRM adapter, derive a transitional `DrmNode`, or create a legacy `DrmSurface`. |

The device facade no longer names or exposes legacy compositor backend device types. The
transitional adapter is isolated in `LegacyDrmAdapter`; native identity,
session registration, descriptor access and resource lifecycle remain
AureaOS-owned. This is an isolation step, not complete legacy compositor backend removal:
`LegacyDrmAdapter` is still opened during device acquisition because the live
output path still consumes legacy compositor backend `DrmSurface` objects. The next migration
must connect the native output owner to real modeset, framebuffer and
presentation lifetimes before that adapter can be deleted.

## DRM presenter lifecycle (transitional implementation)

`Aurea-Platform/aurea-compositor/src/drm/output_registry/mod.rs` owns the one authoritative `legacy compositor backendOutputRegistry`, including presenter instances and the staged modeset transaction state. Its focused implementation modules are:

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
| `render/surface_composition.rs` | Stable facade for surface composition. | Implementation details. |
| `render/surface_composition/hit_testing.rs` | Wayland surface-tree hit testing. | Render-element generation. |
| `render/surface_composition/elements.rs` | legacy compositor backend render-element generation. | Surface identity policy. |
| `render/surface_composition/previews.rs` | Window and Dock preview snapshots. | Scene ownership. |
| `render/surface_composition/snapshots.rs` | SHM/DMA-BUF snapshots and authoritative cross-buffer stacking order. | Output presentation.
| `render/surface_tree.rs` | Surface-tree traversal and per-surface snapshot collection. |
| `render/shm_buffer.rs` | Validated SHM buffer snapshots and bounded image operations. |
| `render/shm_surface.rs` | SHM surface buffer access and lifecycle. |
| `render/dmabuf_layout.rs` | DMA-BUF plane/layout validation and normalization. |
| `render/geometry.rs` | Output-independent render geometry calculations. |
| `render/cursor.rs` | Named cursor placement geometry. |
| `render/text.rs` | Render-time text shaping and raster preparation. |

The scene snapshot remains the single source of truth for a frame. The extraction module may read it, but must not create another scene owner or reorder SHM and DMA-BUF surfaces independently.

## Desktop artwork asset resolution

`Aurea-Platform/aurea-compositor/src/desktop/icon_assets.rs` is the composition root for approved pre-rasterized desktop artwork descriptors. It owns the stable texture key, raster-density policy and validated RGBA snapshot conversion. It does not read files or upload GPU textures.

| Module | Responsibility |
|---|---|
| `desktop/icon_assets/applications.rs` | Application marks and original AureaOS launcher identity artwork. |
| `desktop/icon_assets/controls.rs` | Theme-aware system symbols, Launcher power glyphs, context-menu and Colosseum artwork descriptors. |
| `desktop/icon_assets/items.rs` | Desktop-item artwork selection based on semantic item state (currently approved Trash variants). |
| `desktop/icon_asset_loader.rs` | Load orchestration and typed failures; performs no GLES work. |
| `desktop/icon_asset_loader/path.rs` | Normalized relative-path checks, canonical root confinement, descriptor dimensions and exact expected byte length. |
| `desktop/icon_asset_loader/bytes.rs` | Bounded exact-size RGBA8 reads, including detection of truncated or unexpectedly enlarged files. |

The presenter owns the per-output CPU snapshot map; the GLES cache owns uploaded textures for exactly one renderer context. Asset resolution must remain deterministic and side-effect free. No filesystem reads, image decoding or texture uploads belong in the descriptor modules.

## Renderer-local desktop artwork cache

`Aurea-Platform/aurea-compositor/src/gles/desktop_artwork.rs` is the composition root for the bounded artwork texture cache owned by one legacy compositor backend GLES renderer/EGL context. It owns the cache map and the uploaded texture record; it does not decide which asset a desktop item represents or access the filesystem.

| Module | Responsibility |
|---|---|
| `gles/desktop_artwork/upload.rs` | Validates snapshot dimensions, compares content fingerprints, enforces cache capacity and uploads RGBA8 textures. |
| `gles/desktop_artwork/render.rs` | Converts an existing texture into an output-local logical render element with validated geometry and opacity. |
| `gles/desktop_artwork/lifecycle.rs` | Retains dynamic asset revisions and explicitly clears/releases renderer-owned textures. |

The CPU snapshot map remains owned by each `legacy compositor backendDrmOutput`; the GLES cache remains owned by that output's renderer context. The asset descriptor/loader layer, CPU snapshot ownership and GPU texture lifetime are separate boundaries. Cache capacity is explicit: no implicit eviction may invalidate in-flight presentation resources.

## legacy compositor backend output artwork composition

`Aurea-Platform/aurea-compositor/src/drm/legacy compositor backend_output/artwork.rs` is now a narrow composition root. It declares the artwork presenters and the shared raster snapshot helpers; output-facing operations remain methods on the existing `legacy compositor backendDrmOutput` owner.

| Module | Responsibility |
|---|---|
| `artwork/preload.rs` | Resolves the configured Human Interfaces asset root and preloads approved static snapshots before frame presentation. |
| `artwork/desktop_items.rs` | Projects desktop-item artwork and selection treatments into the output render-element list. |
| `artwork/launcher.rs` | Presents the Launcher surface, its material, Colosseum background and power controls. |
| `artwork/dock.rs` | Presents the floating Dock plate, shadow and launcher mark. |
| `artwork/panels.rs` | Presents active system panels and their modal backdrop. |
| `artwork/desktop_overlays.rs` | Presents context menus, workspace transitions, OSD and Snap Assist overlays. |
| `artwork/snapshots.rs` | Supplies deterministic CPU-side raster snapshot builders shared by presenters. |

Preloading owns filesystem access; desktop item/panel/launcher modules own only presentation orchestration; snapshot helpers own CPU rasterization. All operations continue to use the one output-owned snapshot map and renderer-local GLES cache. The split does not create another presenter, renderer or asset manager.

## Udev DRM device lifecycle modules

The Udev device integration entry point is now a directory module,
`server/udev_events/device/`, rather than one large source file. Each file
owns one operation group:

- `lifecycle.rs`: discovery registration, opening and session-owned close.
- `surfaces.rs`: DRM surface replacement and teardown ordering.
- `notifier.rs`: Calloop DRM event-source registration and release.
- `events.rs`: kernel event dispatch and VBlank/page-flip safe points.
- `reconcile.rs`: retries deferred while KMS/display transitions are active.
- `hotplug.rs`: changed-device reconciliation and physical removal.
- `mod.rs`: narrow internal exports for the Udev coordinator.

The split preserves the existing runtime flow; it does not claim that the
underlying presenter is native yet. Event completion and surface presentation
still cross the transitional legacy compositor backend output boundary. The separate inventory
manager remains the owner of discovered paths and queued Udev changes.

## DRM surface ownership decomposition

The DRM surface module is now a directory with separate responsibilities:

- `surfaces/error.rs`: typed discovery, assignment and surface errors.
- `surfaces/model.rs`: retained output metadata and transitional handoff records.
- `surfaces/manager.rs`: per-device output/CRTC ownership registry.
- `surfaces/handoff.rs`: transfer to, and recovery from, the legacy presenter.
- `surfaces/topology.rs`: native connector/encoder discovery and compatible-CRTC assignment; creates no surfaces or presenters.
- `surfaces/initialize.rs`: orchestration of topology selection and transitional surface construction.
- `surfaces/mod.rs`: narrow public and crate-internal exports.

The surface model still contains legacy compositor backend `DrmSurface` and the handoff
adapter still calls the transitional `DrmDevice::recreate_surface`. Connector,
encoder and CRTC selection now live in `surfaces/topology.rs`, which uses the
AureaOS KMS selection policy and returns plain physical assignments without
creating surfaces or presenters. Its `topology/properties.rs` helper observes
connector `CRTC_ID` and CRTC `MODE_ID`/`ACTIVE` atomic properties by their
kernel-defined names. Property IDs are retained only as a per-open-device
capability snapshot; incomplete atomic support is reported and does not
authorize a native commit. `surfaces/initialize.rs` coordinates those
observations with the remaining legacy surface-construction boundary. Native
surface lifetime and scanout have not yet replaced legacy compositor backend.

## Udev device service decomposition

The device entry point is a directory module, not a monolithic
`device.rs`. Its focused services separate:

- discovery registration, open and close ownership (`device/lifecycle.rs`);
- surface replacement and teardown (`device/surfaces.rs`);
- Calloop notifier ownership (`device/notifier.rs`);
- kernel event dispatch (`device/events.rs`);
- deferred recovery (`device/reconcile.rs`);
- hotplug changes and physical removal (`device/hotplug.rs`).

The directory's `mod.rs` exports only the operations needed by the Udev
coordinator and server startup. These files retain the existing transitional
presenter calls; the decomposition is a responsibility boundary, not a claim
that legacy compositor backend has been removed.

## Udev device inventory manager

The compositor's Udev discovery inventory is owned by the dedicated
`server/udev_events/device_inventory/` domain. Its files have narrow
responsibilities:

- `entry.rs` represents one discovered device and its device-node path; it
  does not own an opened descriptor.
- `change_queue.rs` deduplicates devices awaiting reconciliation.
- `manager.rs` coordinates discovery registration, lookup, removal and the
  deferred-change queue.
- `mod.rs` exposes only the manager to the surrounding server.

`WaylandState` holds one `DeviceInventoryManager`, not separate discovery
and pending-change collections. Startup, hotplug, resume, renderer metadata
and device removal use that owner rather than editing collections directly.

This is an inventory/lifecycle boundary, not a replacement for the Udev
provider or the DRM presentation backend. The current manager still uses
legacy compositor backend's `DrmNode` as a transitional key because the presenter and output
lifecycle remain legacy compositor backend-backed. The next identity-boundary step is to move
that key to AureaOS `DrmDeviceIdentity` while keeping any legacy conversion
strictly at the remaining presenter edge.

## GPU inventory and selection

`Aurea-Platform/aurea-compositor/src/gpu.rs` owns the single `GpuManager` inventory and device lifecycle state. Discovery metadata is collected separately; policy selection is implemented in `gpu/selection.rs`.

| Module | Responsibility |
|---|---|
| `gpu/discovery.rs` | Read-only GPU discovery and selection metadata collection. |
| `gpu/selection.rs` | Primary GPU policy, explicit render preference and runtime-ready render-device candidate selection. |

The GPU manager does not open DRM devices, create EGL contexts or own output presenters. A selected candidate is not considered render-capable until the caller confirms that its live GLES backend is initialized. Each output remains presented by its owning DRM device.


## DRM device and session ownership

`Aurea-Platform/aurea-compositor/src/drm/device.rs` still owns the transitional legacy compositor backend DRM handle. DRM readiness and event decoding now use `aurea-kms` native Calloop sources over duplicated Aurea Session descriptors; legacy compositor backend's transferable DRM notifier is no longer retained or registered. The compatibility `DrmNode` key is derived from the `DrmDeviceIdentity` captured by AureaOS at acquisition, not queried from legacy compositor backend's device object. The wrapper no longer exposes legacy compositor backend's DRM file descriptor; native consumers must obtain a descriptor through Aurea Session and `LinuxDrmDevice`. The adapter still closes the authoritative registration through the owning session.

`drm/device_manager.rs` owns the collection of opened devices, keyed by canonical `DrmDeviceIdentity`. The opened device resolves and stores that identity once from the kernel device number at session acquisition; the manager consumes the stored identity rather than resolving the device path again. The manager does not discover devices, open descriptors, own session state or create renderers. `drm/session.rs` remains the sole owner of the native libseat session and its notifier.

The teardown order is intentional: unregister notifier sources, disable and release presenters, drop surfaces and all GBM/EGL references, then close the DRM descriptor through libseat. A manager drain transfers ownership to the session coordinator; it is not permission to close a descriptor while dependent resources remain alive.

## legacy compositor backend output presenter

The compositor output module is the per-output GLES/GBM/KMS composition root. It owns the native `DrmCompositor`, per-output artwork caches and the state required to coordinate one queued frame. It must not create another DRM device, EGL display or GBM allocator independent of the GlesBackend.

| Module | Responsibility |
|---|---|
| `drm/legacy compositor backend_output/artwork.rs` and `artwork/*` | Desktop artwork preparation and renderer-local texture caches. |
| `drm/legacy compositor backend_output/scene.rs` | Assembly of ordered render elements for the current immutable scene. |
| `drm/legacy compositor backend_output/capture.rs` | Output capture/readback boundary. |
| `drm/legacy compositor backend_output/modeset.rs` | Staged KMS mode transition decisions and rollback state. |
| `drm/legacy compositor backend_output/lifecycle.rs` | Frame submission/VBlank completion, pending-frame diagnostics, disable and buffer reset. |

The lifecycle module implements methods on the same `legacy compositor backendDrmOutput`; it does not own a second presenter state. A queued frame remains pending until legacy compositor backend confirms completion for its matching VBlank. A timeout is diagnostic only and must never release scanout ownership or trigger an unsafe rollback.


### Desktop artwork decomposition

The artwork subsystem is split by visible desktop responsibility while retaining the same `legacy compositor backendDrmOutput` caches and immutable snapshot map:

| Module | Responsibility |
|---|---|
| `drm/legacy compositor backend_output/artwork.rs` | Composition root, approved asset preload and static desktop icon presentation. |
| `drm/legacy compositor backend_output/artwork/launcher.rs` | Launcher panel, material, backdrop, Colosseum artwork and power controls. |
| `drm/legacy compositor backend_output/artwork/panels.rs` | Overview, App Exposé, system settings and power-confirmation panel presentation. |
| `drm/legacy compositor backend_output/artwork/desktop_overlays.rs` | Workspace OSD/transitions, Snap Assist thumbnails/titles, window previews and context-menu artwork. |
| `drm/legacy compositor backend_output/artwork/snapshots.rs` | CPU-side snapshot generation and stable artwork cache revisions. |
| `drm/legacy compositor backend_output/artwork/dock.rs` | Dock material and surface snapshot generation. |

These modules implement methods on the existing output presenter. They do not own independent renderer caches, asset registries or scene state. The render thread remains the only place that uploads textures to GLES.

### Shell panel raster ownership

Toast, OSD, notification-center and Quick Settings drawing is **shell presentation**, not compositor logic (see `legacy compositor backend-SERVICE-OWNERSHIP-MATRIX.md`). It lives in `components/aurea-panel-raster`, which depends only on `aurea-desktop-api` and `aurea-human-interfaces` and exposes no legacy compositor backend, renderer or compositor type.

| Piece | Owner |
|---|---|
| Builders (`toast_card_content`, `toast_clear_all`, `osd_plate`, `notification_center_content`, `quick_settings_surface`), `Canvas`, palette, `wrap`/`truncate` | `aurea-panel-raster` |
| Layout rectangles shared with hit-testing | `aurea-desktop-api::desktop_interaction::*_layout` |
| Glyph rasterization (`TextPainter` seam) | Compositor `render/text_painter.rs` today; the shared font service later. Swapping it does not touch the raster crate |
| Upload to a texture, cache keys, placement | `drm/legacy compositor backend_output/artwork/snapshots/shell_raster.rs` and the artwork presenters (transitional adapter) |

Rasters are drawn in logical units at an integer density chosen from the output scale (`output_raster_scale`, 2..=4 for toasts/OSD/center) or from the panel's physical width (`quick_tiles_layout::raster_scale`, 2..=8, Quick Settings). The density is part of every cache key. The remaining modal panels (Overview, App Exposé, Snap layouts, Emoji picker, Power confirmation, Permission consent, Run dialog: 256 x 160 reference space; System Settings: 960 x 600) are still drawn by compositor code, but at an integer density: `artwork/panel_density.rs` picks the scale that covers the panel's physical width (2..=8), and `snapshots/panel_pixels.rs` multiplies every coordinate (`fill_panel_rect`, `fill_rounded_panel_rect`, `draw_panel_text`), recovering the scale from the buffer length. Call sites keep drawing in reference units. The scale is part of every cache key. These panels should migrate to `aurea-panel-raster`'s `Canvas` when their owners move them out of the compositor.

`Aurea-Platform/aurea-panel-preview` renders these builders to PNG (`aurea-panel-preview <dir> [raster-scale]`) for visual checks without a display.


## Architecture migration note — AureaOS-owned display backend

The detailed legacy compositor backend presenter and DRM ownership descriptions above document
the current transitional implementation, not the target architecture. They
must not be interpreted as a mandate to preserve legacy compositor backend or to reproduce its
internal abstractions in AureaOS.

The target ownership model is:

- `aurea-session`: seat lifecycle and privileged device registration.
- `aurea-drm`: stable DRM device identity and inventory semantics.
- AureaOS discovery adapter: udev observation and translation into AureaOS
  device identities.
- AureaOS display/KMS domain: output topology, modes, presentation state,
  page-flip lifecycle, recovery and policy.
- GBM/EGL adapters: platform buffer allocation and graphics-context resources,
  with explicit lifetime and capability reporting.
- `AureaCompositor`: scene, Wayland surface and desktop composition; it
  consumes display contracts rather than owning platform discovery policy.

### Verified migration state

The session service and DRM identity foundations exist. The compositor's
session wrapper routes device acquisition and release through AureaOS session
ownership. Each opened DRM device resolves its `DrmDeviceIdentity` once during
acquisition and stores it as device state; `DrmDeviceManager` indexes that
stored identity rather than independently re-reading the device path.

The following are still transitional and must be replaced: legacy compositor backend udev
discovery, `DrmNode`-keyed compositor maps, legacy compositor backend DRM device/notifier
handling, legacy compositor backend KMS surfaces and output presenters, and legacy compositor backend-backed GBM
integration. The compositor still exposes legacy compositor backend protocol trait wiring and
render-element integration in other areas; this note covers the display
migration only.

### Migration invariants

1. A pathname such as `/dev/dri/cardN` is discovery metadata, never persistent
   device identity.
2. Every device-owned runtime resource must resolve to one
   `DrmDeviceIdentity`; avoid parallel identity maps.
3. Session device registrations outlive duplicated descriptors and all
   dependent KMS, GBM and EGL resources.
4. A submitted scanout buffer remains owned until its matching presentation
   completion or a confirmed device-removal path permits release.
5. A failed disable/rollback retains resources that may still be used by the
   kernel; cleanup must not trade memory release for unsafe scanout.
6. AureaOS services must express AureaOS display behavior. Do not copy
   legacy compositor backend's generic compositor, presenter or swapchain API as a proprietary
   substitute.

The sections above that name `legacy compositor backendOutputRegistry`,
`legacy compositor backendDrmOutput` and `DrmNode` describe legacy implementation details
until their respective migrations are complete.


## Aurea DRM inventory ownership

`Aurea-Platform/aurea-drm/src/device_registry.rs` owns the discovered-device
inventory keyed by `DrmDeviceIdentity`. It stores device-node paths as metadata,
resolves kernel device numbers, validates registrations, and tracks primary
device selection. The crate has no legacy compositor backend dependency and does not open device
nodes, own file descriptors, create KMS objects or register event sources.

`Aurea-Platform/aurea-compositor/src/drm/registry.rs` is temporarily retained
as a compatibility re-export. New platform and compositor code should import
`DrmDeviceRegistry`, `DrmDeviceInfo` and `DrmDeviceRegistryError` from
`aurea_drm` directly. Runtime device ownership remains in the compositor's
transitional device manager until the descriptor/notifier migration is complete.


## Native KMS GBM ownership — migration update

`Aurea-Platform/aurea-kms/src/gbm.rs` now owns `GbmDeviceManager`. The manager is keyed only by `DrmDeviceIdentity`, duplicates descriptors supplied by the AureaOS session owner, and owns the corresponding GBM devices. It has no dependency on legacy compositor backend or compositor types.

The former `aurea-compositor/src/drm/gbm.rs` implementation has been removed. The compositor consumes the manager through the public `aurea-kms` API; it must not reintroduce a compositor-local GBM owner.

This is a completed ownership move, not yet a complete graphics migration. The current GBM lifecycle adapter still accepts transitional `DrmNode` values to locate opened devices, and EGL/GLES context creation and output rendering still depend on legacy compositor backend. The next migration must remove those remaining framework dependencies without introducing a second GBM device or EGL display.


### Native DRM discovery boundary (migration in progress)

Connector, encoder, resource-handle, and compatible-CRTC discovery in aurea-compositor/src/drm/surfaces/initialize.rs now uses LinuxDrmDevice from aurea-kms, wrapping only a descriptor cloned from the authoritative Aurea Session registration. These queries no longer pass through legacy compositor backend's DRM device wrapper. The final DrmSurface construction remains a legacy legacy compositor backend boundary and is explicitly not considered migrated. The next required step is replacing that surface/presenter ownership with the existing Aurea KMS output lifecycle and atomic presentation path; do not introduce a parallel legacy compositor backend-shaped abstraction.

## Aurea KMS device lifecycle service

`aurea-kms::DrmDeviceLifecycle` is the AureaOS-owned state contract for one opened DRM device. It records the device phase, a monotonically increasing open generation, and outstanding leases by resource class (`EventNotifier`, `KmsSurface`, `GbmAllocator`, `Renderer`, `Framebuffer`).

The service has no file descriptors and does not create a generic resource framework. Platform owners report acquisition and release of the concrete resources they already own. A device cannot enter its close phase while any dependent lease remains. Pausing prevents new resource acquisition; resuming reopens acquisition only after the session is active.

The service is implemented and exported by `aurea-kms`, with unit coverage for dependency-ordered teardown, pause/resume, generation changes and stale-release rejection. The transitional compositor device owner now opens this lifecycle on successful device initialization, derives its active-state answer from the AureaOS phase, and requires `begin_close`/ `closed` around session-device closure.

The DRM Calloop notifier acquires an `EventNotifier` lease only after its source is installed and releases it when the source is removed; session pause removes notifier sources and releases their leases before device-manager drain. The GBM lifecycle adapter acquires a `GbmAllocator` lease only after `GbmDeviceManager` successfully registers the descriptor-owning GBM device. If lease admission fails, it removes that GBM registration before returning. Per-device removal and session-wide teardown destroy the GBM owner before releasing the corresponding lease. The GLES lifecycle adapter now acquires a `Renderer` lease after successful `GlesBackend` construction and before publishing the renderer in runtime state; failed admission drops the just-created backend. Per-device removal and session pause drop each renderer before releasing its lease. Session pause performs this after presenters/surfaces have been disabled and before GBM/device closure. `begin_close` therefore rejects closure while a registered GBM allocator or renderer remains owned. Surface and framebuffer owners do not yet acquire/release lifecycle leases, so the resource counts still do not prove complete graphics teardown safety. Do not treat lifecycle integration as complete until those remaining real owners report their lifetimes and closure is gated by their outstanding leases.

This service is deliberately narrower than a compositor framework: it does not own surfaces, buffers, renderers, notifiers, or descriptors. It coordinates their lifetime without duplicating their ownership.


### Runtime ownership trace — physical output creation (verified on main)

The current output path has a narrower migration boundary than the native
KMS inventory might suggest:

1. `drm/surfaces/initialize.rs` obtains a descriptor clone from Aurea
   Session and uses `aurea_kms::LinuxDrmDevice` for connector, encoder and
   CRTC compatibility queries. This discovery portion is native.
2. The initializer calls the narrow `DrmDevice::create_kms_surface(...)`
   entry point. That method still delegates to the embedded
   `legacy compositor backendDrmDevice` and creates a legacy compositor backend `DrmSurface`.
   `drm/surfaces/model.rs` stores it in `ManagedDrmSurface`, alongside recovery
   metadata.
3. `DrmSurfaceManager` transfers the surface to the output initialization
   path. If presenter construction fails after consumption, recovery calls
   `DrmDevice::recreate_surface`, which still recreates a legacy compositor backend surface.
4. `drm/legacy compositor backend_output.rs` passes that surface to
   `legacy compositor backend::backend::drm::compositor::DrmCompositor::new`. The resulting
   `legacy compositor backendDrmOutput` still owns frame rendering, GBM swapchain allocation,
   framebuffer export, plane selection and KMS frame submission.
5. `server/udev_events/device/events.rs` routes page-flip/VBlank completion,
   rollback and output refresh through `legacy compositor backendOutputRegistry`. Runtime maps
   still use transitional `DrmNode` keys.

The device wrapper's lifecycle phase and canonical device identity are AureaOS-owned. Its compatibility `DrmNode` is derived from the stored Linux device number, and no legacy compositor backend descriptor accessor is exposed to native consumers. However, the wrapper still owns a `LegacyDrmAdapter` for legacy surface construction and presenter compatibility. The native KMS adapter and transitional presenter therefore coexist; this is not yet native device ownership.

The runtime also contains an AureaOS `KmsOutputRouteRegistry` indexed by
`DrmDeviceIdentity`, and the native `aurea-kms` crate provides atomic request,
framebuffer, mode-blob, page-flip and output lifecycle primitives. Their
presence does not mean the presenter has migrated: the verified construction
and frame path above still enters legacy compositor backend. In particular, do not remove the
surface transfer/recovery code until a real native scanout owner can safely
cover initialization failure, modeset rollback, in-flight frame retention,
output removal and session pause/resume.

### Exit criteria for the legacy surface/presenter boundary

The next implementation must establish all of the following before deleting
`DrmSurface` and `DrmCompositor` references:

- A native output initialization path consumes the selected connector, CRTC,
  mode and plane capabilities and performs a tested atomic modeset.
- Native GBM/EGL rendering can produce buffers with formats/modifiers accepted
  by the selected scanout plane; no second allocator or EGL display is created
  beside the authoritative device owner.
- AureaOS owns framebuffer registration and lifetime, including explicit
  destroy failure behavior and pending/current/retired scanout references.
- A successful page flip, not queue acceptance, advances presentation state
  and releases the previous scanout buffer.
- Failed initialization, failed atomic commit, rollback, hot-unplug and
  session pause/resume retain resources until scanout is confirmed disabled or
  device removal is confirmed.
- The Wayland output is published only after the native presentation path is
  ready, and is withdrawn before device-owned resources are released.
- Focused tests cover routing conflicts, atomic transaction outcomes,
  page-flip matching, buffer retirement and teardown ordering; hardware
  verification follows when the complete path is connected.

These are service contracts for AureaOS's display requirements, not a request
for a generic replacement compositor framework. Keep each service limited to
its concrete domain and keep Fedora's kernel/DRM/Mesa interfaces as the platform
foundation.


### Native KMS primitives — runtime integration audit

A repository-wide code search of the current default branch confirms that the
following native KMS pieces are presently definitions/contracts, not an
active compositor scanout path:

- `KmsFramebuffer` and `KmsPlanarFramebuffer` are exported by
  `aurea-kms`, but their framebuffer-registration constructors have no
  runtime caller in the compositor.
- `KmsModeBlob` is exported, but its creation is not wired into the live
  output initialization path.
- `build_modeset_writes` and `commit_atomic_request` are used by the
  KMS presentation coordinator, but that coordinator itself has no live
  compositor owner in the current runtime path.
- The active output path still creates a legacy compositor backend `DrmSurface` and hands it
  to legacy compositor backend's presenter; it does not yet allocate a native scanout framebuffer
  or submit a native atomic modeset.

Consequently, do not add a `Framebuffer` or `KmsSurface` lifecycle lease to
an unrelated placeholder or to a wrapper that is not the actual resource
owner. Such a counter would report ownership that does not exist. The next
valid migration unit is a real native output owner that is wired into device
initialization and removal, owns the connector/CRTC/plane assignment, creates
and registers its scanout framebuffer, retains the mode blob and buffers
through kernel completion, and performs disable/rollback before releasing
those objects. Only then can framebuffer/surface leases be connected to the
actual owner and the legacy compositor backend presenter path be retired safely.


## Native windowing policy service

`Aurea-Platform/aurea-windowing` is the protocol-independent owner of
window identity, logical geometry, focus/stacking policy and workspace
membership. Its service is split into `geometry.rs`, `model.rs`,
`workspace.rs` and `manager.rs`; it must remain independent of Wayland
resource types, display backends and renderers.

The compositor currently constructs this service inside
`WindowingRuntimeState.native`. The adjacent
`WindowingRuntimeState.window_manager` is still the legacy protocol-bound
manager and is not the native service. Do not route new policy into that
legacy manager. The migration boundary is explicit: the Wayland adapter will
own a mapping from native `WindowId` to live protocol resources and translate
surface lifecycle/configure events into `aurea-windowing` operations. Until
that mapping and lifecycle handoff are complete, the old manager remains a
temporary runtime dependency and the migration is not complete.


### Window identity protocol adapter

The compositor's `window_protocol_registry.rs` is the protocol-side mapping
between an opaque `aurea_windowing::WindowId` and a native
`wayland_server::protocol::wl_surface::WlSurface`. The XDG toplevel creation
callback reserves the AureaOS identity and binds the live Wayland surface
there. This mapping is intentionally outside `aurea-windowing`; no
Wayland resource is stored by the native policy crate.

This is only the first lifecycle handoff. The legacy legacy compositor backend-backed
`WindowManager` still sends initial configure and owns mapping, unmapping,
geometry, focus and destruction behavior. The native identity is currently
reserved but not yet populated with authoritative committed geometry or
mapped state. The remaining cutover must route configure/commit/map/unmap/
destroy and focus transitions through the native service, then remove the
legacy manager and its legacy compositor backend-owned surface records.
