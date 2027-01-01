<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Compositor — Reconstruction Boundary

**Status:** active reconstruction contract. The former compositor implementation was removed on 25 December 2026. Native event-loop ownership, Wayland transport and controlled domain-source registration are now present as AureaOS-owned Rust modules.

## Current state

`Aurea-Platform/aurea-compositor` owns `CompositorEventLoop<T>`, the owner-thread Calloop dispatch loop. `Aurea-Platform/aurea-wayland` owns `WaylandServer<State>`, the native Wayland `Display` and listening socket, including descriptor access, client acceptance, protocol dispatch and client flushing. `aurea-compositor::wayland::WaylandEventSources` registers duplicated listener and display descriptors on the compositor loop, accepts queued clients, dispatches requests and flushes outgoing events on the owner thread. `aurea-compositor::service::WaylandCompositorService` assembles that server, its persistent `WaylandCoreState`, the single `CompositorEventLoop` and the registration tokens.

The service now also owns a focused source registry for non-Wayland domain sources. A domain adapter passes its concrete Calloop `EventSource` and callback to `WaylandCompositorService::register_source`; it receives a runtime-local opaque `CompositorSourceId`, not a raw `LoopHandle` or Calloop token. The service can issue a cloneable `CompositorSourceControl` capability for owner-thread callbacks; this narrow capability allows one callback to unregister another domain source during dispatch, but cannot be transferred across threads. On normal shutdown, dispatch failure or service drop, the registry closes first and removes every remaining domain source; the service then removes the Wayland listener/display registrations. Further registrations are rejected after the registry closes. The adapter remains responsible for the lifetime and teardown of its domain-owned resources; removal of a Calloop registration is not proof that a domain device or descriptor has completed its own close protocol.

The source registry preserves the callback return semantics of the concrete Calloop `EventSource`. For Calloop's `Generic` source, callback errors are returned through the source's `Result<PostAction, E>` and therefore through event-loop dispatch. No raw loop handle is exposed as a cross-thread capability, and no second loop is created.

This remains a native compositor runtime foundation, not yet a production desktop compositor. `aurea-wayland::WaylandCoreState` implements client-bound surfaces and regions, committed surface snapshots with buffer attachment/offset/damage values, opaque/input region operation snapshots, role and subsurface protocol state, synchronized subtree commit release, active subsurface topology snapshots, SHM pool/buffer accounting and pixel reads, and frame callback submission/cancellation/completion bookkeeping.

`WaylandCompositorService` exposes read-only committed-surface and active-surface-tree snapshots to its owner thread. The surface-tree view contains the active parent, bottom-to-top children and committed parent-relative child positions; pending topology and stacking changes remain hidden until their protocol commit boundary. These are protocol snapshots, not renderer imports or resource-use leases. The compositor also has a renderer-neutral scene model and publishes mapped toplevel roots plus their active subsurface trees, using Windowing snapshots and exact committed Wayland generations. Popup and Shell scene production remain open.

Still missing are popup/Shell scene production, DMA-BUF/EGL/GLES import and accelerated composition, frame scheduling tied to real presentation, and integration of rendered frames with the existing Display/KMS owners. A bounded CPU renderer now composes copied SHM frames for a physical-size target. It is an initial/reference path, not a connected display backend. The desktop worker supplies explicit Wayland buffer-use budgets; the renderer-input adapter acquires a generation-matched lease and can copy supported SHM pixels while it is held. The compositor must consume Display/KMS output and presentation services rather than duplicate their state or lifecycle. Windowing and input have narrow runtime bridges, while hardware Input event ingestion is not yet connected to the Wayland seat in the desktop worker.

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

This table records authoritative ownership boundaries; the current-state section distinguishes implemented transport foundations from integration still to be completed.

## Reconstruction principles

1. Preserve the existing service ownership contracts while integrating their event sources into the compositor-owned loop.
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

The first scene modules are now present under `Aurea-Platform/aurea-compositor/src/scene/`. The remaining module map and ownership sequence are in [Compositor Foundation and Module Map](AUREA-COMPOSITOR-FOUNDATION.md). Further modules must follow real ownership and consumers, not copy another project's source tree.

See [AureaOS Roadmap](../../ROADMAP.md) for phase order and acceptance conditions.
