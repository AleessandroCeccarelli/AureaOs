<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Service Integration Matrix

**Status:** source-backed integration baseline — 26 December 2026. This document records existing owners, the verified connections and the missing seams. It does not claim that a partially implemented service is production-ready.

## 1. Purpose

AureaOS is composed of cooperating domain services, not one monolithic compositor. Existing valid implementations remain authoritative in their domains. Integration must connect them through narrow, typed contracts while preserving ownership, lifecycle, security and failure semantics.

The Desktop composition root constructs owners and connects approved dependencies. It does not become a universal manager. The compositor owns its single owner-thread event loop and Wayland protocol resources; it does not absorb Input, Display, Clipboard, Capture, Media or OSD policy.

## 2. Integration rules

1. **One authority per domain.** A service owns its state, policy and resource lifecycle. Adapters translate at boundaries; they do not create competing authorities.
2. **Reuse existing contracts first.** Before adding an API, inspect `aurea-desktop-api`, the domain crate and its architecture documents. Extend a contract only when a real consumer cannot be served by the existing one.
3. **Typed communication, not a universal event bus.** Use narrow request/response interfaces for commands, typed event streams for domain events, and explicit capability handles for privileged operations. Do not route all traffic through an untyped global bus.
4. **Transport follows the boundary.** In-process owner-thread calls, bounded channels and authenticated IPC are different tools. Select the least powerful transport that satisfies the real ownership and threading constraints.
5. **No raw platform handles across domains.** File descriptors, Wayland resources, Calloop tokens, renderer objects and libseat objects remain with their owning adapter. Expose opaque identities and semantic operations.
6. **Backpressure and cancellation are contracts.** Queues must be bounded; long-running operations need cancellation, explicit completion/failure and deterministic cleanup.
7. **Security labels travel with the operation.** Caller identity, permission grants, source eligibility, sensitive-content exclusions and revocation must not be lost at an adapter.
8. **No premature readiness.** A service is ready only when its required provider and lifecycle path are actually usable. A protocol global must not advertise unsupported capabilities.

## 3. Verified service owners

| Domain | Existing owner and implementation | Integration responsibility |
|---|---|---|
| Wayland transport/protocol | `Aurea-Platform/aurea-wayland`; `WaylandCompositorService` in `aurea-compositor` | Own protocol objects and dispatch; adapt domain contracts into protocol events |
| Session | `aurea-session::AureaSession` | Own the single libseat Seat and device registrations on its owner thread |
| Display / DRM / KMS | `aurea-display`, `aurea-kms`, `aurea-drm` | Own outputs, modes, generations, scanout and device lifecycle |
| Input | `aurea-input` plus `aurea-input-linux` | Own keyboard, mouse, touchpad, touchscreen, pen and tablet-pad semantics and Linux provider |
| Windowing | `aurea-windowing` | Own window identity, stacking, geometry and focus policy |
| Media | `components/aurea-media` | Own media decoding/processing primitives; future playback and GStreamer runtime adapters remain separate |
| Clipboard | `Aurea-APIs/aurea-clipboard` | Own session clipboard provider, grants, bounded transfers and history integration |
| Notifications | `Aurea-APIs/aurea-notifications` | Own notification validation, policy, history, expiry and dispatch |
| OSD | `components/aurea-panel-raster` and Shell presentation modules | Own system presentation, placement, stacking and transient visual feedback |
| Capture | `Aurea-APIs/aurea-capture` | Own capture sessions, authorization, frame queues, cancellation and downstream handoff |
| Desktop composition | `components/aurea-desktop` | Construct owners, inject narrow dependencies and coordinate startup/rollback/shutdown |
| Generic service lifecycle | `aurea-runtime::AuroraRuntime` | Order and supervise eligible `Send + Sync` services; not a replacement for owner-thread session coordination |

## 4. Existing integration seams

### 4.1 Compositor event loop

`WaylandCompositorService` owns one Calloop loop, Wayland server, protocol state and a controlled source registry. Domain adapters can register and unregister concrete event sources through opaque owner-thread IDs. The compositor must remain the only event-loop owner for protocol and session-bound platform readiness that is explicitly attached to it.

The source registry owns Calloop registration tokens only. Each domain retains ownership of its own device, descriptor, manager and teardown semantics.

### 4.2 Session and resource domains

`AureaSession` owns libseat and is `!Send` / `!Sync`. It must be constructed, dispatched and torn down on its owner thread. The existing generic AURORA lifecycle trait requires `Send + Sync` and synchronous start/stop, so it must not be used to smuggle the Seat into another thread or to replace the composition-owned session coordinator.

The composition root must connect the session event source to the compositor loop, dispatch transitions, release the mutable Session borrow, coordinate active participants, and acknowledge Disable only after their teardown outcomes are known.

### 4.3 Input to Wayland

Aurea Input owns normalized physical-device semantics. The Linux backend owns libinput/udev access. Wayland owns `wl_seat`, `wl_keyboard`, `wl_pointer`, `wl_touch` and tablet protocol resources. The compositor adapter is the only translation boundary between the Input contracts and Wayland protocol objects.

The current native Wayland core publishes an initial `wl_seat` global with no capabilities. This is intentionally conservative: keyboard, pointer, touch or tablet capabilities must be advertised only after their event and resource lifecycle is connected. The current seat is not a substitute for the complete Input integration.

### 4.4 Clipboard

The session Clipboard provider remains owned by Shell and `aurea-clipboard`. Ordinary application-to-application selection transfer remains on the standard Wayland data-device path. Trusted provider-owned offers use the bounded Clipboard provider path. The shared client adapter in `aurea-wayland-clipboard` is a client integration, not another Clipboard authority.

### 4.5 Notifications and OSD

Aurea Notifications owns producer validation, policy, history and action dispatch. Shell and OSD own presentation. A notification request must not let an application dictate trusted urgency, impersonate another producer or bypass policy. Transient OSD feedback from Input, Display, Capture or Media should use narrow semantic presentation requests, not direct rendering calls into the OSD.

### 4.6 Capture and Media

Capture authorization and session lifecycle belong to `aurea-capture`; the compositor supplies only authorized final composed frames. The existing compositor publisher accepts owned CPU frames through a bounded inbox. The separate one-shot GLES2/EGL screenshot path is synchronous and must not be repurposed as a recording loop.

Continuous recording requires a non-blocking readback/staging design, bounded buffering, monotonic timestamps, backpressure and cancellation. GStreamer is the selected multimedia framework; actual encoder/muxer capabilities must be discovered at runtime. Audio acquisition through PipeWire remains independently authorized.

## 5. Connectivity status

| Connection | Source-backed status |
|---|---|
| Wayland server ↔ compositor Calloop | Implemented for the initial transport/core protocol scaffold |
| Domain event sources ↔ compositor Calloop | Controlled source registry implemented; domain composition is not complete |
| Session ↔ compositor owner thread | Not yet composed; owner-thread coordinator and participant teardown remain missing |
| Input core ↔ Linux provider | Partial; keyboard semantic normalization and complete device-family routing remain in migration |
| Input ↔ native Wayland seat/protocols | Not connected; current seat advertises no capabilities |
| Display/KMS ↔ compositor event loop | Domain event handling exists; composition registration and session lifecycle integration remain |
| Clipboard provider ↔ Shell | Existing Shell-owned provider and IPC integration; native Wayland selection integration remains a distinct protocol boundary |
| Notifications ↔ Shell/OSD | Notification service and Shell presentation modules exist; end-to-end OSD presentation integration must be reconciled against current source |
| Capture ↔ compositor | CPU-frame publisher and one-shot screenshot path exist; session-to-publisher and user workflow are incomplete |
| Capture ↔ continuous video/audio pipeline | Incomplete; asynchronous recording readback, PipeWire audio and encoding remain |
| Media ↔ playback/application runtime | Decoder foundation exists; system playback/runtime integration remains |
| Desktop composition ↔ all domain owners | Incomplete; current Desktop manifest does not yet depend on AURORA Runtime, Session or Display |

## 6. Legacy compositor retirement policy

The previous compositor integration contracts are transitional, not a target architecture. In particular, the Shell-side `CompositorFactory`, `CompositorCreateInfo` and `CompositorService` aggregate path must be retired only after each transported controller or receiver has been assigned to its owning service and the concrete native runtime is used by Desktop.

Do not recreate the old constructor bundle under a new name. Do not restore legacy wallpaper, window, input, renderer or display APIs as placeholders. Migrate each dependency to its actual owner and leave unsupported capabilities unavailable until implemented.

A repository search on 26 December 2026 found no remaining source references named `Smithay` or `smithay`. The current integration blocker is therefore not a live Smithay dependency: it is the incomplete connection between the new native Wayland runtime and the existing AureaOS domain services, plus transitional legacy composition contracts.

## 7. Implementation order

1. Complete the native Wayland protocol ownership and the owner-thread composition boundary without advertising unsupported capabilities.
2. Attach the single Aurea Session and coordinate Display/Input resource quiescence through the existing compositor loop.
3. Connect Input families to the native Wayland seat and protocol resources using the shared semantic contracts.
4. Reconcile Clipboard provider, native Wayland selection and Shell presentation without creating another authority.
5. Connect Notifications to OSD through semantic requests and explicit presentation acknowledgements where needed.
6. Complete Capture session-to-compositor delivery, then asynchronous recording acquisition and the Media/GStreamer pipeline.
7. Integrate all eligible service lifecycles in Desktop composition, preserving the distinct owner-thread lifecycle for Session and compositor resources.

Each step must update this matrix with source evidence. Do not claim completion based on a type, manifest dependency or architecture diagram alone.

## 8. Validation policy

This matrix is based on source and documentation inspection only. No build, test, CI, ISO or hardware validation was run as part of this inventory. Those activities remain deferred until the active integration block is complete and explicitly authorized.
