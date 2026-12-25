<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Native scene composition and display presentation boundary

**Status:** implementation contract for the legacy compositor backend removal. This document describes the target ownership and the verified migration blockers; it does not claim that the native renderer or presenter is implemented.

## Purpose

Remove legacy compositor backend as an architectural dependency rather than replacing its compositor and presenter with a private AureaOS clone. AureaOS owns desktop policy, scene meaning, output policy, presentation sequencing and recovery. Linux/Fedora remains the provider of kernel DRM/KMS, GBM, EGL, Mesa, libinput, libseat and udev.

## Verified coupling in the current source

The current source still couples scene meaning to legacy compositor backend renderer types:

- `render/surface_composition/elements.rs` returns `WaylandSurfaceRenderElement<R>` and calls legacy compositor backend's surface-tree renderer and popup manager.
- `drm/legacy compositor backend_output/scene.rs` converts those elements into `AureaGlesRenderElement`, a legacy compositor backend render-element enum, and composes wallpaper, desktop artwork, panels, cursor, notifications and color overlays against `GlesRenderer`.
- `drm/legacy compositor backend_output.rs` owns `DrmCompositor`, the GBM allocator/exporter integration and per-output presentation state.
- `server/rendering.rs` dispatches frames through `legacy compositor backendGlesOutputBackend`.
- `legacy compositor backendOutputRegistry` owns pending-frame and modeset lifecycle state; the current DRM event path calls it for VBlank completion.
- `aurea-kms` already contains native atomic request submission, kernel event decoding, `KmsPageFlipRouter` and `KmsOutputLifecycle`, but these are not yet the active owner of compositor frame submission.

These are source-level findings, not claims about successful runtime behavior.

The obsolete compositor-local `drm/plane_formats.rs` inventory has been removed. Plane format and modifier discovery is owned by `aurea-kms` through its direct DRM UAPI scanner (`scan_plane_formats`, `scan_plane_modifiers` and `scan_plane_capabilities`). The compositor must consume those AureaOS-owned capability records rather than reintroducing a framework-specific plane inventory.

## Target ownership

### 1. AureaOS scene description

The compositor owns a renderer-neutral, immutable scene description for each output frame. It describes only AureaOS meaning:

- ordered layers and stable surface identities;
- logical geometry, output transform and scale;
- opacity, clipping and stacking order;
- desktop, window, popup, cursor, panel, notification and overlay roles;
- references to committed Wayland buffer state, without importing a renderer-specific element type.

The scene contract must not expose legacy compositor backend types, GLES texture handles, DRM handles, framebuffer IDs or GBM objects. It must not duplicate authoritative window, popup or Wayland surface state.

### 2. Wayland buffer access and import

AureaOS's Wayland server integration owns protocol lifecycle and committed buffer references. A renderer adapter imports supported SHM and DMA-BUF buffers into the selected graphics backend. Import failures are explicit per-buffer outcomes; they must not corrupt scene order or silently substitute stale content.

Popup traversal, subsurface ordering, damage and buffer-release semantics must be implemented against the actual Wayland protocol state AureaOS owns. Do not retain legacy compositor backend's popup manager or surface-tree renderer behind renamed wrappers.

### 3. Graphics backend

The GLES/EGL backend owns context-bound resources, shader programs, texture imports, render targets and GPU synchronization. It consumes the renderer-neutral scene and emits a render target/framebuffer suitable for the selected output path.

Desktop artwork caches remain bounded and tied to the context that created their resources. Cache policy must never evict a texture or buffer still referenced by an in-flight frame. EGL and GBM remain platform technologies; AureaOS owns when and why their resources are created, selected, retained and released.

### 4. Display/KMS presentation

The AureaOS display domain owns output identity, mode policy, scanout plane selection, framebuffer registration, atomic commit sequencing, page-flip correlation, buffer retirement, rollback and hotplug recovery.

For each accepted nonblocking commit:

1. Reserve one AureaOS submission sequence for the output/CRTC.
2. Ensure the framebuffer and all referenced resources remain strongly owned.
3. Submit the validated atomic request with page-flip notification.
4. Register the accepted sequence with the per-CRTC completion router and output lifecycle as one coordinated operation. If bookkeeping cannot be completed, enter an explicit recovery path; never pretend the frame is pending or release its resources.
5. On a matching kernel page-flip event, advance the output lifecycle, retire only the previous scanout buffer, and deliver frame callbacks for that output.
6. On unknown, duplicate or stale events, preserve ownership and report a recoverable protocol/backend error. Do not complete unrelated callbacks.
7. On disable, unplug or session pause, release pending/current buffers only after scanout disable or a confirmed device-removal path.

The existing `KmsPageFlipRouter` and `KmsOutputLifecycle` are primitives, not yet proof that this end-to-end sequence is wired into the live compositor.

## Migration order and acceptance gates

1. **Scene contract:** introduce renderer-neutral scene-layer and committed-buffer references. Preserve the current stacking, popup, cursor, transition, opacity and output-coordinate behavior. No KMS changes in this step.
2. **Native Wayland surface traversal:** remove legacy compositor backend popup/surface-tree helpers and implement traversal using AureaOS-owned Wayland protocol state. Preserve SHM/DMA-BUF release and damage semantics.
3. **GLES scene consumer:** migrate wallpaper, artwork and shell overlays to a backend interface that consumes the scene contract. Keep context-bound resources in the GLES backend; do not make a new generic renderer framework.
4. **Native output submission:** connect the produced framebuffer to Aurea KMS atomic commit, submission sequencing, page-flip router and output lifecycle.
5. **Device/event ownership:** replace legacy compositor backend DRM device/notifier/surface ownership with Aurea Session descriptors, native Calloop event sources and Aurea KMS resource owners.
6. **Teardown and recovery:** prove disable, rollback, VT pause/resume, hotplug and failed-initialization retention before removing the legacy presenter.
7. **Dependency and repository audit:** remove legacy compositor backend server and client toolkit dependencies, source imports, feature wiring, tests, generated lockfile entries and active documentation references. Retain only historical records clearly labelled as such.

## Non-negotiable invariants

- No legacy compositor backend type, trait, adapter, wrapper, alias or compatibility layer in active AureaOS code.
- No X11 or Xwayland path.
- No duplicate authoritative scene, surface, output or frame state.
- No frame callback before the matching presentation completion.
- No buffer retirement before replacement scanout or confirmed disable/removal.
- No device descriptor close before dependent KMS, GBM and EGL owners are gone and Aurea Session closes its registration.
- No build, test, CI or hardware verification claim unless that exact check was run and its result recorded.
- Do not copy legacy compositor backend's generic compositor/presenter abstractions into a proprietary AureaOS framework. Implement only the domain capabilities AureaOS needs.

## Current next implementation boundary

The first code migration is the renderer-neutral scene contract, beginning at `RenderScene::render_elements`. Moving `drm/legacy compositor backend_output/scene.rs` alone is not sufficient: its input and output types are both legacy compositor backend renderer types. Until scene-layer identity, ordering, geometry and buffer references are independent, changing the DRM notifier or presenter would leave the compositor's main render path coupled to legacy compositor backend.
