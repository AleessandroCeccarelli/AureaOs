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

The current Shell source creates exactly one Arc<ClipboardService> per desktop session, attaches its history session and starts ClipboardIpcSession; the IPC session composes authenticated caller resolution and the permission-consent adapter. Shell also transfers the trusted ClipboardProvider through the still-transitional CompositorCreateInfo field. That field is not evidence that the new native Wayland runtime consumes it: a source search found no provider consumer in aurea-compositor or aurea-wayland.

The shared aurea-wayland-clipboard crate is a client-side wayland-client adapter. Aurea Terminal uses it for standard wl_data_device copy/paste. It does not implement the server-side data-device manager or selection ownership. The current native aurea-wayland core exposes only initial wl_compositor/wl_surface scaffolding and an empty-capability wl_seat; it has no server-side Clipboard protocol implementation. Therefore native app-to-app selection exchange, provider-owned offer delivery and native selection history capture are not yet connected to the new compositor runtime. Do not route ordinary app-to-app copy/paste through IPC or create a second Clipboard authority to fill this gap.

### 4.5 Notifications and OSD

The Shell currently creates one NotificationManager, starts the session D-Bus NotificationBusSession, attaches ToastSink, notification center, settings and Quick Settings controllers, and connects hardware volume/brightness keys to their backends and the shared OsdController. aurea-panel-raster contains raster builders for toast, center, Quick Settings and OSD presentation.

These are real Shell/service-side integrations, but they are not yet connected to the current native Wayland presentation runtime. The DesktopInteractionSender exposes shared controllers, while the current WaylandCoreState is protocol scaffolding and has no surface roles, scene renderer or consumer that draws their snapshots. The older notification documents describe the intended visual result (toast stack and OSD plate), not a completed current-native-compositor path. Keep notification policy in aurea-notifications, system state in its owning services, and transient presentation in Shell/Human Interfaces; compositor should own surface lifecycle, input routing and frame presentation, not duplicate those policies.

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
| Clipboard provider ↔ Shell | Implemented in Shell: one ClipboardService, history session and authenticated IPC listener are attached to ShellRuntime; Shell also passes the trusted provider through transitional CompositorCreateInfo |
| Clipboard provider ↔ native Wayland selection | Not integrated in the current native Wayland core: no server-side data-device manager/selection implementation is present; no active consumer of the legacy provider field was found in the native compositor sources |
| Application Clipboard ↔ Wayland | Shared client adapter implemented and consumed by Aurea Terminal; this proves the client side only, not server-side selection support |
| Notifications ↔ Shell service | Implemented: Shell owns NotificationManager, starts the session D-Bus endpoint, attaches ToastSink, center, settings and Quick Settings controllers |
| OSD/notification state ↔ native Wayland presentation | Not integrated in the current native Wayland runtime: controllers and panel raster builders exist, but WaylandCoreState is only protocol scaffolding and does not consume/render these snapshots |
| Capture ↔ compositor | CPU-frame publisher and one-shot screenshot path exist; session-to-publisher and user workflow are incomplete |
| Capture ↔ continuous video/audio pipeline | Incomplete; asynchronous recording readback, PipeWire audio and encoding remain |
| Media ↔ playback/application runtime | Decoder foundation exists; system playback/runtime integration remains |
| Desktop composition ↔ platform Session | Implemented for one Session owner and Calloop readiness source on the compositor worker; participant coordination is currently empty-inventory only. AURORA Runtime, Input and Display composition remain incomplete |

## 6. Legacy compositor retirement policy

The previous compositor integration contracts are transitional, not a target architecture. In particular, the Shell-side `CompositorFactory`, `CompositorCreateInfo` and `CompositorService` aggregate path must be retired only after each transported controller or receiver has been assigned to its owning service and the concrete native runtime is used by Desktop.

Do not recreate the old constructor bundle under a new name. Do not restore legacy wallpaper, window, input, renderer or display APIs as placeholders. Migrate each dependency to its actual owner and leave unsupported capabilities unavailable until implemented.

A repository search on 26 December 2026 found no remaining source references named `Smithay` or `smithay`. The current integration blocker is therefore not a live Smithay dependency: it is the incomplete connection between the new native Wayland runtime and the existing AureaOS domain services, plus transitional legacy composition contracts.

## 7. Implementation order

1. Complete the native Wayland protocol ownership and the owner-thread composition boundary without advertising unsupported capabilities.
2. Attach the single Aurea Session and coordinate Display/Input resource quiescence through the existing compositor loop.
3. Connect Input families to the native Wayland seat and protocol resources using the shared semantic contracts.
4. Complete native Wayland data-device server/selection ownership, then connect it to the existing Clipboard provider and history hooks without creating another authority.
5. Connect the existing Shell OSD/toast/center projections to native Shell surfaces and frame presentation; retain notification policy in aurea-notifications.
6. Complete Capture session-to-compositor delivery, then asynchronous recording acquisition and the Media/GStreamer pipeline.
7. Integrate all eligible service lifecycles in Desktop composition, preserving the distinct owner-thread lifecycle for Session and compositor resources.

Each step must update this matrix with source evidence. Do not claim completion based on a type, manifest dependency or architecture diagram alone.

## 8. Validation policy

This matrix is based on source and documentation inspection only. No build, test, CI, ISO or hardware validation was run as part of this inventory. Those activities remain deferred until the active integration block is complete and explicitly authorized.


## 9. Session-bound event-source integration — source audit, 26 December 2026

The next composition slice has been narrowed against the current source rather than inferred from crate names.

### Input path already available

- `LinuxInputBackend` is itself a Calloop `EventSource`; it registers its libinput FD, dispatches libinput and emits `InputEventEnvelope<LinuxInputMessage>` values.
- It records its Calloop token internally. `shutdown()` refuses to destroy libinput while that source remains registered; after unregister it destroys the context and calls the session adapter's `finish_close()`.
- `AureaSessionInputAccess` already adapts the one shared `Rc<RefCell<AureaSession>>`. It retains each `SessionDevice` token separately from the libinput-owned duplicate descriptor, removes the raw-FD lookup before any deferred close, and flushes deferred closes before admitting a new device.
- The adapter reports unresolved registrations from `finish_close()`; the session remains the final authority for unresolved libseat registrations. The adapter is already exported by `aurea-input-linux`; do not create a second Session/Input adapter.

### Display/KMS path already available

- `DisplayDeviceRuntime` is the Display owner for device identity, KMS generation authority, output registry, transition slot and framebuffer guards. Its activation explicitly assumes that the caller has acquired the descriptor through Aurea Session.
- Display's close path refuses to begin while outputs, pending flips, transitions, detached-output retirement or framebuffer guards remain. Completion is a separate operation that must happen only after the actual descriptor is closed and the old event stream is unreachable.
- `aurea-kms::create_event_source` duplicates a supplied DRM descriptor into a Calloop Generic readiness source. `receive_kernel_events` must be called only after readiness and on a nonblocking descriptor; decoded events are dispatched through `DisplayDeviceRuntime::dispatch_kms_event`.
- The DRM event-source duplicate is only for readiness. It does not replace the original SessionDevice registration or transfer DRM device ownership to KMS.

### Required owner-thread composition sequence

1. Construct one `AureaSession` on the compositor worker/Wayland event-loop owner thread and wrap it in the existing same-thread shared access used by Input.
2. Register the libseat readiness source in the compositor's single Calloop loop. Its callback performs only Session dispatch and captures the resulting transitions; participant callbacks must run after the mutable Session borrow is released.
3. Complete the Display/DRM-KMS owner first: define the Linux DRM discovery/admission adapter, acquire the selected device through the same Aurea Session, validate the opened descriptor identity, and connect the concrete DRM readiness source to Display-owned lifecycle. Only after Display's source-removal, scanout retirement, descriptor-release and partial-failure path is complete, compose Input against that same Session authority.
4. On Disable, stop new admission first. Display must retire scanout, transitions, outputs and framebuffer guards before `begin_close()`, unregister its DRM readiness source, and release all descriptor duplicates. After Display is complete, Input must unregister its source, destroy libinput and complete `LinuxInputBackend::shutdown()`.
5. Close each original SessionDevice registration through AureaSession only after every duplicate is gone. Call Display's descriptor-closed completion only after the old DRM stream is unreachable. Aggregate explicit participant outcomes; call `acknowledge_disable()` only if all required participants prove quiescence.
6. On Enable, reacquire fresh SessionDevice registrations and rebuild provider generations. Never reuse old descriptors, Calloop tokens, KMS generations or readiness state.
7. On normal shutdown, use the same reverse ownership order, unregister all domain sources, unregister the Session source, then destroy AureaSession on its owner thread.

### Composition blockers that remain

- Desktop currently lacks the `aurea-session` and `aurea-display` dependencies and has not constructed the native runtime composition root.
- The exact Display DRM-device opener/descriptor wrapper and its ownership handoff from SessionDevice still need to be traced through the existing DRM/Linux adapter before choosing a composition type.
- A participant coordinator type and its result storage must be derived from the concrete teardown APIs; do not introduce a generic lifecycle trait or numeric deadline until the pinned libseat/backend contract and actual participant work are verified.
- Input event normalization/routing into the native Wayland seat remains a separate prerequisite; registering libinput does not justify advertising keyboard, pointer, touch or tablet capabilities.

This audit is source inspection only. No code was changed in the domain services, and no build, test, CI, ISO or hardware validation was run.


## 10. SessionDevice to DRM descriptor bridge — implemented, 26 December 2026

The concrete descriptor path is now supported without a new adapter crate or a second device owner:

- `SessionDevice` implements `std::os::fd::AsFd`. Its existing `as_fd()` method remains available; the trait implementation only exposes a borrowed descriptor and does not transfer or duplicate ownership.
- The existing `LinuxDrmDevice<F: AsFd>` can therefore wrap the `SessionDevice` token directly. The token remains alive for the entire DRM device generation and is returned by `LinuxDrmDevice::into_descriptor()` for the final `AureaSession::close_device()` operation.
- `DrmDeviceIdentity::from_fd` derives the kernel device number from metadata on a duplicate of the already-open descriptor. The duplicate is local to identity inspection; the original session token is untouched. This lets composition validate the actual opened node rather than trusting a path that may have changed between discovery and open.
- `GbmDeviceManager::register` now accepts any borrowed `AsFd` descriptor instead of only `&OwnedFd`. It continues to create and own its own GBM descriptor duplicate, and still does not open a device node.
- The existing KMS readiness source already accepts any `AsFd`, so it can be created from the session-backed `LinuxDrmDevice` without another descriptor adapter.

The intended acquisition sequence is: resolve the discovered DRM node; open it through the one AureaSession; derive identity from the opened SessionDevice descriptor; compare it with the discovered identity; wrap the token in `LinuxDrmDevice<SessionDevice>`; activate Display only after identity agreement; then create GBM and KMS readiness consumers from borrowed views. On teardown, unregister KMS readiness, release GBM/framebuffer/rendering dependents, take the SessionDevice back out of the wrapper, and close that exact token through AureaSession. The composition owner must retain the token until all descriptor clones are gone.

This completes the descriptor type-compatibility and identity-verification seam. It does not yet create the Desktop composition root, open a real DRM device, register the KMS source, or implement participant quiescence. Those remain the next integration work. No build, test, CI, ISO or hardware validation was run.

## 11. Terminal, Clipboard, OSD and notification source reconciliation — 26 December 2026

This pass distinguishes existing implementation from the target architecture. It is source inspection only.

### Aurea Terminal

The application is split across aurea-terminal-core, vt, screen, runtime, completion, app and wayland. The native Wayland host owns the window/event queue and uses the shared aurea-wayland-clipboard client adapter. The application controller remains independent from Wayland and Clipboard policy. Remaining integration items recorded by the Terminal sources include Shell menu publication, localization/persistent settings and host-connected appearance/notification providers. The app README describes development-sandbox verification; no AureaOS live-session or hardware verification is claimed here.

### Clipboard

- clipboard_services::attach creates the session's single ClipboardService, attaches its history session and starts ClipboardIpcSession.
- ClipboardIpcRuntime owns its listener worker and server lifecycle. The Shell IPC session supplies the authenticated caller resolver and permission-consent-backed permission broker.
- CompositorCreateInfo still carries Arc<dyn ClipboardProvider> as a transitional constructor field. This is a legacy composition seam, not proof of native Wayland consumption.
- aurea-wayland-clipboard is a client adapter around an already-bound wl_data_device_manager; Aurea Terminal is its verified host integration.
- The current WaylandCoreState has no wl_data_device_manager, wl_data_device, wl_data_source, wl_data_offer or selection dispatch. The current native server therefore cannot yet complete the Terminal's standard Clipboard path.
- The provider supports native-text history capture hooks, but no current native Wayland server callback was found to call record_native_text. Do not claim native selection capture is active.
- Ordinary native application selection exchange must remain standard Wayland data-device transfer. The trusted IPC/provider path remains separate and must not become a replacement selection registry.

### OSD and notifications

- Shell creates the notification manager, session-bus endpoint, toast sink, notification-center controller, notification settings controller, Quick Settings controllers and hardware-key/slider services.
- The shared interaction channel exposes OsdController and NotificationToastController to the compositor-side consumer.
- aurea-panel-raster supplies drawing primitives for OSD and panel surfaces.
- No current native Wayland core/renderer path consumes these snapshots or presents the corresponding surfaces. The documented toast/OSD appearance is therefore a product/presentation target backed by reusable controller and raster code, not an end-to-end native Wayland integration claim.
- Aurea Terminal's long-command notification hook is present, but its Wayland host currently injects a freedesktop notification provider; the Terminal's own architecture notes that the AureaOS host-connected notification provider remains open.

### Next implementation boundary

After the Session/Display/Input composition block, implement the native Wayland data-device server and selection lifecycle as a dedicated protocol area, then attach it to the existing Clipboard provider through narrow callbacks. Keep the application client adapter unchanged unless a concrete protocol gap is found. In the Shell presentation phase, create system-surface owners that consume the existing OSD/toast/center snapshots and render through the shared panel raster builders; do not move notification policy into the compositor.

No code in Terminal, Clipboard, OSD or notification services was changed in this pass. No build, test, CI, ISO or hardware validation was run.


## 12. Desktop factory to native runtime seam — source audit, 27 December 2026

A focused source inspection found that the documented owner-thread composition path has an additional unresolved source boundary:

- `components/aurea-desktop/src/compositor_factory.rs` imports `WaylandCompositorFactory` from `aurea_compositor::service` and delegates `CompositorFactory::create()` to it.
- `Aurea-Platform/aurea-compositor/src/service/mod.rs` currently declares and exports only `WaylandCompositorService` and the source-registry capability types. It does not declare or export `WaylandCompositorFactory`.
- `WaylandCompositorService::bind()` constructs the event loop, Wayland server and source registry internally. The service exposes source registration once constructed, but no current factory seam was found that lets Desktop inject owner-thread composition before the service enters its run loop.
- The shared `CompositorService` trait exposes only the trusted input-method connection handoff and `run()`; it does not expose a composition hook. Shell's worker creates the service on its dedicated thread, signals readiness, waits for the start gate and then calls `run()`.

This is a source-level integration inconsistency, not a claim about a build result. No build was run. It must be resolved before adding Session or Display dependencies to Desktop: otherwise the coordinator could be constructed outside the actual event-loop owner or the transitional factory path could be expanded instead of retired.

### Required next implementation slice

1. Reconcile the factory reference with the actual native service exports and current source ownership. Do not invent a second factory abstraction or rename the old constructor bundle.
2. Establish one concrete native runtime assembly point on the compositor worker thread, where the Wayland service, AureaSession owner and domain source registrations can be constructed in their final owner context.
3. Keep the Calloop loop and its source-control capability inside the compositor runtime. Expose only narrow owner-thread composition operations; never expose raw Calloop tokens or handles to Shell.
4. Keep Shell's worker limited to thread launch, readiness/start gates and shutdown/join. It must not acquire Session or own Display resources.
5. Only after this seam is coherent, add the modular composition-owned Session coordinator and attach the existing Input/Display adapters. Preserve the existing explicit quiescence and failure contracts.

The shared `aurea-desktop-api` remains appropriate only for semantic contracts genuinely consumed across domains. The libseat owner, Calloop registration IDs, descriptors and concrete participant controllers are runtime capabilities and must not be placed in that technology-independent API crate.

Source inspection only. No code, build, test, CI, ISO or hardware validation was performed.


## 13. Desktop worker entry to native runtime — implemented, 27 December 2026

The Desktop/Shell factory boundary has been reconciled without introducing another factory abstraction or moving platform ownership into Shell:

- Shell now exposes `run_with_compositor_entry`, which passes the existing transitional `CompositorCreateInfo` and a lifecycle-only `CompositorWorkerContext` to a Desktop-owned entry closure.
- `CompositorWorkerContext` exposes only readiness publication, the Shell start gate and shutdown observation. Its constructor and synchronization channels remain Shell-owned.
- `components/aurea-desktop/src/composition/worker_entry.rs` constructs `WaylandCompositorService` on the existing compositor worker thread, publishes the actual socket name returned by the bound runtime, waits for Shell startup and dispatches the same runtime until shutdown.
- The stale Desktop factory adapter and references to renderer types that are not present in the native compositor crate were retired. Wallpaper preference persistence remains in its owning store; the transport-only runtime does not claim to render or consume those preferences.
- The legacy dependency bundle remains alive during runtime dispatch. Its fields will be removed only as their real domain consumers are integrated.

This completes only the Desktop-to-Shell worker/runtime ownership seam. It does not construct Aurea Session, open devices, integrate Input or Display, or provide rendering/window management. The next implementation block is the composition-owned Session source and coordinator, followed by eligible domain participants after their teardown contracts are complete.

Source changes were committed to `main` in `3a5d6e0d73b379a96984d9089ee7317a931e10b0`. No build, test, CI, ISO or hardware validation was run.


## 14. Desktop Aurea Session source integration — implemented, 27 December 2026

The current Desktop entry now:
- declares direct dependencies on `aurea-session` and Calloop;
- opens exactly one `AureaSession` on the existing compositor worker after
  Shell's start gate;
- creates the Session readiness source with
  `AureaSession::create_event_source()` and registers it through the native
  runtime's existing source registry;
- dispatches libseat events under a short same-thread `RefCell` borrow and
  handles queued transitions only after that borrow is released;
- acknowledges Pause only while the live participant inventory is empty:
  Desktop currently constructs neither Input nor Display and opens no
  SessionDevice;
- relies on `WaylandCompositorService::run_until()` to remove domain
  callbacks before closing remaining Session registrations.

This completes only the Session owner/source seam. It does not complete the
Disable participant coordinator, Enable recovery for domain services, AURORA
Runtime registration, Input integration, Display/DRM integration or device
opening. The empty-inventory acknowledgement path must be replaced with
concrete participant outcomes before a session-bound consumer is introduced.

Source inspection only. No build, test, CI, ISO or hardware validation was
performed.


## 15. Corrected Display-before-Input composition order — 27 December 2026

The source-backed composition sequence is explicitly Display/DRM-KMS before
Input. The current repository contains the Display domain state machine,
read-only discovery from an already-open `LinuxDrmDevice`, KMS event-source
creation and session-backed descriptor wrapper. It does not yet contain the
Desktop-owned Linux DRM card discovery/admission path or the live Display
source/lifecycle owner.

Therefore the next implementation slice is the narrow Linux DRM discovery
adapter and its handoff contract to Aurea Session. It must not open device
nodes itself. It must report seat-filtered card-node candidates and stable
metadata; the composition owner then opens a candidate through Aurea Session,
derives identity from the opened descriptor, validates it against discovery,
and only then constructs the Display/KMS owner.

Input remains a later participant. The existing `AureaSessionInputAccess`
and `LinuxInputBackend` are reusable, but they must not be composed ahead of
the Display boundary or used to justify skipping its descriptor and
quiescence lifecycle.

This order correction does not change domain code and does not authorize
build, test, CI, ISO or hardware validation.
