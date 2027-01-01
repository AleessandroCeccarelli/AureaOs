<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Native Scene and Display Presentation

**Status:** scene contract plus target presentation principles. The renderer-neutral scene model is now present in source; it is not evidence of a live renderer or end-to-end presentation path.

## Current repository state

The previous compositor implementation was removed on 25 December 2026. The compositor now owns a native Wayland runtime, focused service bridges and a renderer-neutral scene publisher. Its producer publishes mapped toplevel roots and active subsurface trees from Windowing and Wayland snapshots; popup traversal and renderer consumption remain open. AureaOS retains separate service crates for Wayland, DRM, KMS, Input, Session and Windowing; their complete production integration is not established.

## Ownership model

- **Wayland service:** owns display/client/protocol resources and committed surface lifecycle.
- **Windowing service:** owns protocol-independent window, workspace and layout policy.
- **Input service:** owns hardware-neutral input identity, capabilities and policy.
- **Session service:** owns seat/device access, pause/resume and resource cleanup.
- **DRM service:** owns device identity and inventory contracts.
- **KMS service:** owns atomic output submission, page-flip correlation, buffer retirement, rollback and recovery.
- **Renderer:** will own graphics contexts, imported textures, render targets and GPU synchronization.
- **Compositor:** will coordinate these services without duplicating their state.
- **Shell:** owns Dock, Launcher, panels, OSD and desktop presentation policy.

These are intended service boundaries. The next inventory must verify each current API and identify missing links before implementation begins.

## Scene contract principles

The future scene description should express AureaOS meaning only: stable surface identity, layer order, geometry, output transform, scale, opacity, clipping and presentation roles. It must not expose renderer-specific element types, EGL contexts, GPU handles, DRM handles, framebuffer IDs or GBM objects through shared APIs.

Committed Wayland buffer references and their lifetime must remain explicit. Surface traversal, subsurface ordering, popup relationships, damage and buffer-release behavior must follow the relevant Wayland protocol semantics. The detailed normative contracts are [Wayland Surface Lifecycle and Buffer Ownership](AUREA-WAYLAND-SURFACE-LIFECYCLE-AND-BUFFER-OWNERSHIP.md) and [Wayland Surface to KMS Handoff](AUREA-WAYLAND-SURFACE-TO-KMS-HANDOFF.md). No renderer or presentation implementation may bypass these contracts.

The initial source model lives in `Aurea-Platform/aurea-compositor/src/scene/`. A scene node stores an opaque surface identity, committed generation, buffer offset/scale/transform, logical bounds, optional clip, product layer, stacking order and bounded opacity. Scene snapshots never own protocol buffers, renderer objects, output state or KMS resources. `service/scene_bridge` translates mapped toplevel and active subsurface snapshots. Popup and Shell production remain open. `service/renderer_input` resolves the exact committed generation and acquires a renderer-use lease; it can copy supported `wl_shm` pixels into owned storage while the lease is held. `renderer/` composes those owned snapshots into a bounded CPU BGRA frame with clipping, scene order, opacity and buffer transforms. `WaylandCompositorService::render_software_scene()` refreshes mapped-window scene input, performs each leased SHM copy and returns the composed frame in memory. `aurea-kms::KmsFrameUploadManager` validates the frame format, dimensions and mapped stride, then copies BGRA8888 bytes into an owned GBM framebuffer; Display exposes this only through a prepared framebuffer resource. Desktop now has a small `frame_pipeline::CompositorFrameUploadManager` adapter that converts `RenderedFrame` metadata into the shared KMS frame contract. Both upload entry points require the caller to guarantee the destination is not current scanout. The adapter is not yet invoked by the worker because output target allocation and active output selection are not wired into the compositor loop. Frame scheduling, atomic submission from the composed frame, page-flip completion, retirement and compositor callback completion are still not connected end to end. DMA-BUF import and EGL/GLES acceleration remain open. Wayland commits carry buffer scale and transform; subsurface logical extents use transformed dimensions of supported `wl_shm` buffers after scale divisibility validation.

## Presentation lifecycle principles

Aurea KMS must be the single owner of output submission and completion state. The implementation must define:

1. Submission sequence reservation and output/CRTC association.
2. Strong ownership of framebuffers and referenced resources until safe retirement.
3. Atomic request submission and matching completion registration.
4. Page-flip correlation without completing unrelated or stale frames.
5. Buffer retirement only after replacement scanout or confirmed disable/removal.
6. Safe handling of modeset rollback, unplug, session pause/resume and failed initialization.
7. Deterministic teardown before device descriptors are closed.

## Implementation order

1. Inventory current Wayland, Windowing, Session, DRM and KMS APIs.
2. Keep the scene and buffer-lifetime contracts explicit as scene production is added.
3. Implement native surface traversal and scene production.
4. Implement the renderer as a consumer of the neutral scene.
5. Connect frame scheduling and owned back-buffer allocation to the validated renderer-to-GBM upload boundary.
6. Submit the uploaded framebuffer through the existing atomic path, then correlate page flips and retire resources safely.
7. Integrate compositor frame callbacks, hotplug and recovery through explicit service contracts.
8. Connect Shell surfaces and product overlays through focused compositor bridges.

Do not begin with a generic renderer framework or a monolithic compositor. Do not run builds, tests, CI, ISO creation or hardware campaigns during architecture reconstruction. See the root roadmap.
