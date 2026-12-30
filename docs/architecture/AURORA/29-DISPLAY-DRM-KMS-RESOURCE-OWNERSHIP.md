<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Display — DRM/KMS Resource Ownership and Teardown

**Status:** source-backed architecture contract for the native Display resource
graph. It records current source ownership and target teardown constraints. It
does not define new Rust APIs or authorize implementation. No build, test, CI,
ISO or hardware validation was performed or authorized.

## 1. Purpose

Define which owner is responsible for each resource between Aurea Session,
Aurea DRM, Display, KMS, GBM, the future graphics renderer and the native
compositor.

The governing rule is:

**Display owns display behavior and the lifetime of the DRM/KMS resources it
creates. Aurea Session owns the libseat registration. AURORA Runtime owns
generic service lifecycle. The desktop composition root coordinates them
without taking over domain resource policy.**

There is no global DRM manager, shared hardware registry or compositor-owned
device lifecycle.

## 2. Current repository source facts

### 2.1 Aurea Session

Aurea Session owns:
- the single libseat Seat instance;
- original libseat Device registrations;
- the registration identity associated with each opened device.

A session device gives a consumer an owned descriptor duplicate while the
original libseat registration remains with Aurea Session. The consumer must
drop its descriptor and return the matching registration token before the
session owner closes that registration.

The current libseat callback only queues the translated event; the session
owner later dispatches it and exposes a separate `acknowledge_disable()`
operation. The missing blocker is the composition-owned coordinator that
quiesces every live participant before calling that operation. See documents
18, 20, 25 and 27.

### 2.2 Aurea DRM

The current aurea-drm crate owns data-only DRM identity and inventory:
- canonical kernel device identity derived from the Linux device number;
- discovered device metadata and primary-device selection;
- typed connector, CRTC, plane and framebuffer identifiers;
- connector status and mode observations;
- immutable resource snapshots;
- backend-neutral mode-transition state.

The registry stores discovery metadata only. It does not own descriptors,
open devices, event sources, GBM allocations, framebuffers or display policy.

A resource snapshot is an observation of one scan. It is not a persistent
kernel-handle cache and must be refreshed after device reactivation or
hardware topology changes.

### 2.3 Aurea KMS

The current aurea-kms crate contains several distinct responsibilities:

| Source module | Current responsibility |
|---|---|
| `device_lifecycle.rs` | Tracks dependent resource counts and open/pause/remove phases; owns no handles |
| `linux_device.rs` | Wraps a descriptor supplied by Aurea Session; never opens a device node |
| `linux_resources.rs` | Reads DRM objects, properties, plane formats and IN_FORMATS capabilities |
| `linux_atomic.rs` | Builds, validates and commits native atomic requests |
| `linux_events.rs` | Creates a readiness source from a duplicated DRM descriptor and decodes kernel events |
| `gbm.rs` | Owns GBM devices and their duplicated DRM descriptors |
| `linux_framebuffer.rs` | Owns DRM framebuffer registration and its backing allocation |
| `output.rs` | Tracks current, pending and retired framebuffer identities per output |
| `page_flip.rs` | Routes kernel page-flip completion to the matching output submission |
| `presentation.rs` | Coordinates atomic submission, event routing and per-output frame lifecycle |
| `transaction.rs` | Tracks mode-change confirmation and rollback progression |
| `routing.rs` | Selects compatible CRTC/plane/format combinations |

The source tree now has a native Wayland transport/runtime and an owner-thread
Calloop source registry in `aurea-compositor`. This is not a Display
presentation path: no DRM source, KMS submission or rendered frame is currently
composed into that runtime. The Display crate contains substantial domain
state and lifecycle primitives, but it is not yet a complete live service.

### 2.4 GBM and framebuffer ownership facts

The current GBM manager:
- creates a GBM device from a descriptor duplicated from the session-owned
  DRM descriptor;
- owns that duplicate through the GBM device;
- does not independently open or acquire the DRM device;
- exposes explicit remove/clear operations.

The current framebuffer guards:
- borrow the DRM device, so the DRM device must outlive the guard;
- own the registered framebuffer handle and its backing buffer;
- require scanout detachment and completion before backing allocation reuse;
- destroy the kernel framebuffer registration before returning the backing
  allocation;
- deliberately retain/leak the backing allocation if Drop cannot destroy the
  framebuffer, preferring a memory leak over unsafe reuse while scanout may
  still reference it.

The presentation coordinator stores framebuffer identities and sequencing,
not the backing allocation itself. Its caller remains responsible for keeping
each backing allocation alive until detach, completion and framebuffer
destruction are complete.

### 2.5 Missing integration

The repository now contains the live Desktop composition path for one
primary DRM device. Desktop depends on `aurea-session`, `aurea-drm-linux`,
`aurea-display` and `aurea-kms`; it opens the selected inventory candidate
through Aurea Session, derives identity from the admitted descriptor, and
rejects identity mismatches before constructing the Display owner.

`DisplayDeviceOwner` binds the session-derived descriptor, Display runtime,
GBM manager, DRM Calloop source and original Session token. Its shutdown path
retains the owner on incomplete cleanup and returns the Session token only
after DRM source removal, pending KMS recovery, retained framebuffer
retirement, GBM teardown and descriptor release.

Desktop also registers `DrmCardMonitor` through `DrmHotplugOwner` on the
same compositor Calloop loop. The readiness callback queues bounded udev
observations; the post-dispatch coordinator reconciles them against a fresh
seat inventory. A removed active device is retired through the same
`DisplayDeviceOwner::shutdown` path. A replacement is admitted only after
that teardown succeeds and its opened descriptor identity is verified again.

The remaining integration is:
- Session Disable/Enable participant coordination and scanout restoration;
- global multi-device output topology orchestration and policy;
- replacement output publication to Wayland clients;
- multi-GPU activation and per-output route allocation;
- complete GBM/EGL renderer integration and frame submission;
- end-to-end modeset, hotplug, recovery and hardware qualification.

The DRM discovery adapter remains inventory-only: it never opens nodes or
grants device access. Session admission and concrete device ownership remain
in Desktop composition, while the adapter reports discovery and hotplug
metadata only.

## 3. Target ownership graph

The ownership direction is:

```text
Desktop composition root
  |
  +-- one Aurea Session + session coordinator
  |       |
  |       +-- grants/returns session registration tokens
  |
  +-- AURORA Runtime
  |       +-- starts/stops Display as a domain service
  |
  +-- Display domain service
          |
          +-- Display manager (Display policy only)
          |
          +-- DRM inventory and identity observations
          |
          +-- KMS runtime and Linux DRM UAPI adapter
          |       +-- event readiness duplicate
          |       +-- KMS framebuffer registrations
          |       +-- GBM device and its descriptor duplicate
          |
          +-- Graphics renderer (future EGL/GLES owner)
          |
          +-- compositor scene/presentation consumer
```

The graph describes responsibility, not a prescribed process or thread
layout. `WaylandCompositorService` owns the compositor worker's single
Calloop loop, Wayland server and opaque domain-source registry. Desktop creates
the service on the worker thread and registers the Aurea Session source there.
The same registration seam is available for a future Display DRM source, but
Display, its session-derived descriptor and its teardown lifecycle are not
yet joined to it.

### 3.1 Composition root

The composition root:
- constructs the single Aurea Session and session coordinator;
- supplies the approved session-access capability to Display;
- registers Display with AURORA Runtime when its lifecycle contract is ready;
- registers Display as a live pause participant only after its complete
  teardown path exists;
- coordinates startup, rollback, Disable, Enable recovery and shutdown.

It must not open DRM nodes itself, own GBM/EGL objects, destroy framebuffers
or maintain a second Display device registry.

### 3.2 Display domain owner

Display owns:
- logical monitor identity and generations;
- connector-to-monitor association and output topology;
- display layout, transforms, scaling and selection policy;
- its DRM device consumer and descriptor duplicate;
- its KMS, GBM and graphics resources;
- output hotplug and modeset lifecycle;
- quiescence, teardown and resource-release reporting.

Display may have a domain-local manager coordinating these modules. That
manager must not become a generic device manager and must not absorb the
implementation details of every provider.

### 3.3 Aurea DRM

Aurea DRM remains responsible for canonical identity and data-only inventory.
It does not own the active Display session descriptor or the output policy.
It must not become a shared registry for Input or unrelated hardware domains.

### 3.4 KMS and Linux adapter

KMS owns frame sequencing, atomic transaction progression, page-flip matching
and scanout retirement. The Linux adapter performs DRM UAPI operations using
the descriptor supplied by Display through Aurea Session.

The KMS layer must not open the DRM node independently, create a second
libseat registration or make the compositor the owner of KMS resources.

### 3.5 GBM and Graphics

GBM owns its device object and descriptor duplicate. The future Graphics
service owns EGL display/context/surface and renderer state according to a
separate explicit resource contract.

The renderer must not outlive the GBM allocations or KMS resources it may
reference. The exact EGL/GBM destruction order must be documented from the
selected Mesa/GBM/EGL API usage before implementation; this document does not
invent a renderer lifecycle that is not present in source.

## 4. Resource dependency graph

The current source establishes these lifetime dependencies:

1. Aurea Session registration outlives every session-derived descriptor
   duplicate and is closed only after the Display consumer returns its
   registration token.
2. The primary Display DRM descriptor outlives KMS operations that borrow it.
3. The DRM descriptor outlives the DRM event-source duplicate, GBM descriptor
   duplicate and all other consumer duplicates.
4. The DRM device object outlives every framebuffer guard that borrows it.
5. A framebuffer guard owns both the kernel framebuffer registration and its
   backing allocation; neither may be reused while the kernel may scan it out.
6. A pending/current scanout framebuffer remains alive until a matching
   completion or confirmed scanout disable establishes safe retirement.
7. GBM device destruction occurs only after GBM allocations owned by that
   device have been released or their failure outcome is explicitly retained.
8. The future renderer must release all references to GBM buffers, surfaces
   and device state before those resources are destroyed.

The resource ledger in aurea-kms is accounting state only. It is not proof
that a resource was actually destroyed. A count may be released only after
the concrete owner has completed its destruction operation and knows the
outcome.

## 5. Normal output and device teardown

The target semantic sequence for one Display device is:

1. **Stop admission.** Display stops creating outputs and accepting new frame
   submissions for the device.
2. **Quiesce rendering.** Stop new scene rendering and resolve or stop
   in-flight renderer work according to the renderer's bounded contract.
3. **Stop KMS submission.** Reject new atomic commits and stop creating new
   page-flip reservations.
4. **Disable scanout.** The Linux KMS adapter performs the required
   transaction to detach active planes and disable scanout. A framebuffer
   must not be retired merely because an output was removed from a Rust map.
5. **Resolve presentation state.** Process confirmed completion events or
   use the successful scanout-disable result to establish which current and
   pending framebuffer IDs are no longer scanned out.
6. **Destroy framebuffer registrations.** Destroy each DRM framebuffer while
   the DRM device is still valid. Return its backing allocation only after
   successful framebuffer destruction.
7. **Release backing allocations.** Destroy GBM buffer objects and any
   associated allocations after no framebuffer or renderer can reference
   them. If framebuffer destruction fails, preserve the allocation according
   to the existing safety behavior and report unresolved cleanup.
8. **Destroy renderer resources.** Release EGL/GLES resources in the order
   established by the future Graphics contract; no active KMS framebuffer
   may depend on an already-destroyed allocation.
9. **Destroy GBM device.** Release GBM after its allocations and renderer
   references are gone. This also releases GBM's descriptor duplicate.
10. **Remove DRM event source.** On the compositor owner thread, remove the
    exact Calloop registration token, ensure no callback can run again, and
    drop the event-source duplicate before closing the primary device. The
    source registration must be tracked by the composition-owned lifecycle;
    merely dropping an adapter value is not proof of Calloop removal.
11. **Release the primary DRM descriptor.** Display drops its descriptor
    duplicate and all device wrappers.
12. **Return the session registration.** Display returns its SessionDevice
    token to the authoritative Aurea Session owner and records the explicit
    libseat close outcome.

The exact relative order of renderer teardown, GBM surface teardown and KMS
surface teardown must be refined when the actual Graphics implementation is
selected. The invariant is that no owner releases a resource while another
live resource may still reference it.

## 6. Disable, resume and hot-unplug

### Session Disable

Display is a session pause participant only while it owns a live
session-managed DRM device.

Its pause operation must:
- reject new Display operations and frame submissions immediately;
- stop renderer and KMS use of session-derived descriptors;
- disable scanout and resolve current/pending frame ownership;
- release GBM, framebuffer, event-source and primary descriptor resources;
- return the matching session registration;
- report Quiesced only when the consumer and registration release outcomes
  satisfy documents 18, 20 and 27.

The session coordinator, not Display, acknowledges libseat Disable. Display
must not call Seat::disable().

If any resource destruction or session close is uncertain, Display reports
Failed/uncertain and remains unavailable. It must not report graceful
quiescence because a Rust owner object was dropped.

### Enable

Display reacquires a fresh session registration through the same session
authority, verifies the DRM device identity and capabilities, rescans the
current connector/CRTC/plane inventory, creates fresh GBM/renderer resources
and publishes output availability only after its own checks succeed.

Old file descriptors, kernel object handles, framebuffer IDs, page-flip
sequences and renderer objects are not reused as though they survived the
session transition.

### Hot-unplug

Hot-unplug is a Display device/output transition, not automatically a
session-wide Disable. Display stops work for the affected device/output,
invalidates its domain generation, disables or confirms scanout as required,
and releases only resources owned by that device/output.

A removed path is not a persistent device identity. Reappearance must be
rediscovered and validated. If hot-unplug races with Disable or shutdown, the
composition owner serializes the session transition while Display retains
ownership of its own resource teardown.

## 7. Modular source responsibility map

When the Display implementation boundary is approved, keep its source
responsibilities separate. Candidate module responsibilities are:

| Module responsibility | Owns |
|---|---|
| Display identity | Stable logical monitor/output identity and generations |
| Display inventory | Mapping of current observations to logical outputs |
| Display topology | Multi-monitor relationships and layout |
| Display policy | Selection, scaling, transforms and user configuration |
| DRM session adapter | Display's session-derived DRM descriptor and registration token |
| DRM inventory adapter | Refreshes data-only connector/CRTC/plane observations |
| KMS device adapter | Atomic requests, properties and kernel event decoding |
| KMS output lifecycle | Current/pending/retired scanout state |
| KMS mode transaction | Mode staging, confirmation and rollback |
| GBM resource owner | GBM device and allocation lifetime |
| Framebuffer owner | DRM framebuffer registration and backing-buffer lifetime |
| Graphics renderer | EGL/GLES device, context, surface and render-resource lifetime |
| Display manager | Coordinates the Display-owned modules and publishes Display-domain state |

These are responsibility boundaries, not instructions to create one file per
row immediately. Split a module into smaller files when it contains more than
one independently owned behavior. Do not put these modules under the
composition root or move unrelated domains into Display.

## 8. Failure and partial cleanup

The owner must distinguish:
- scanout disable succeeded or failed;
- page-flip completion received or unresolved;
- framebuffer destroy succeeded or failed;
- backing allocation released or deliberately retained;
- GBM teardown succeeded or failed;
- renderer teardown succeeded or failed;
- event-source removal completed or remains active;
- primary descriptor released;
- Aurea Session registration close succeeded, failed or is uncertain.

A dropped manager, empty map, zero resource count or Drop fallback is not
proof that every kernel and userspace resource was released.

If one output fails teardown, attempt independent safe cleanup for other
outputs, retain per-resource outcomes and do not claim the entire Display
device is Quiesced while any required session-bound resource remains in use
or uncertain. The detailed registration-close semantics remain governed by
document 27.

## 9. Decisions still open

Before implementation, resolve:
1. the concrete Display API/service owner and its relationship to the
   transitional display contracts in aurea-desktop-api;
2. the session-access capability supplied by composition without exposing
   raw Seat ownership or creating a second session;
3. the complete EGL/GBM/KMS surface ownership graph for the selected renderer;
4. the exact event-loop owner and DRM event-source removal boundary;
5. the per-output partial-failure report and how it contributes to the
   Display participant's Quiesced/Failed result;
6. how the existing generic KMS resource ledger relates to concrete Display
   resource owners without treating counters as proof of destruction.

Do not create a global DRM manager, a shared hardware registry or a generic
resource supervisor to avoid deciding these domain boundaries.

## 10. Related contracts

- [Desktop Composition — Module Boundaries and Manager Ownership](28-DESKTOP-COMPOSITION-MODULE-BOUNDARIES.md)
- [Aurea Session — Domain Device Access and Resource Ownership](26-SESSION-DOMAIN-DEVICE-ACCESS-OWNERSHIP.md)
- [Aurea Session — Device Release, Revocation and Partial-Failure Contract](27-SESSION-DEVICE-RELEASE-REVOCATION-FAILURE.md)
- [Session Coordinator — Dispatch and Failure Policy](20-SESSION-COORDINATOR-DISPATCH-AND-FAILURE-POLICY.md)
- [Session Coordinator — Desktop Integration Boundary](25-SESSION-COORDINATOR-DESKTOP-INTEGRATION.md)
- [Implementation Roadmap](07-IMPLEMENTATION-ROADMAP.md)

No implementation API, source-code change, build, test, CI, ISO or hardware
validation is authorized by this contract.


## Presentation event identity

KMS asynchronous completion must use the exact opaque kernel-echoed atomic `user_data` token, cross-checked against device and output generations. The current CRTC-only router is an incomplete intermediate implementation. See [KMS Presentation Event Identity](../AUREA-KMS-PRESENTATION-EVENT-IDENTITY.md).

## 9. KMS generation ownership

The normative Display ownership and activation/retirement boundary for device and logical-output generations is defined in [Display Ownership of KMS Device and Output Generations](../AUREA-DISPLAY-KMS-GENERATION-OWNERSHIP.md).


## 11. Current event-source integration checkpoint — 26 December 2026

The implementation now has three separate, source-backed pieces:

- `aurea-kms::create_event_source` creates the readiness source from a cloned
  descriptor; `receive_kernel_events` reads and decodes one complete bounded
  batch, rejecting malformed batches before returning any event.
- `DisplayDeviceRuntime::dispatch_kms_event` rejects calls outside the Active
  state and forwards each decoded event through its own `KmsManager` together
  with its own `KmsGenerationAuthority`.
- `CompositorEventLoop<T>` owns the single Calloop loop, and the Wayland adapter
  demonstrates explicit registration tokens and explicit `unregister`.

These pieces are not yet composed. `components/aurea-desktop` does not depend
on `aurea-session`, `aurea-display` or `aurea-runtime`; Shell does not depend on
Session or Display; and `aurea-compositor` does not depend on Display/KMS. The
composition root therefore cannot currently construct one Session, acquire a
DRM SessionDevice, create the Display runtime and register its source on the
same owner thread. `DisplayDeviceRuntime::begin_close` has no event-source
registration state and cannot prove that the duplicate has been removed.

Do not add a detached Calloop adapter or a boolean-only source flag to work
around this missing ownership graph. The next prerequisite is the composition
root and Session coordinator boundary, including the Display participant's
quiescence result and explicit source removal before `AureaSession::close_device`.
Only after that boundary exists should the DRM source adapter be implemented.

## 12. Source-backed Calloop registration boundary — 27 December 2026

The compositor runtime now exposes a narrow owner-thread source capability:

- `WaylandCompositorService::register_source` registers a domain-owned
  `calloop::EventSource` on the compositor's existing loop.
- `CompositorSourceControl::unregister_source` removes one exact registration
  by its opaque `CompositorSourceId`.
- `SourceRegistry::close` closes admission and removes every remaining
  registration during compositor-loop shutdown.

This is sufficient infrastructure for explicit registration removal; it is
not yet a Display lifecycle integration. The current Display runtime does not
retain a `CompositorSourceId`, does not own a `CompositorSourceControl`, and
cannot report whether its DRM source has been unregistered. The desktop
composition root currently lacks dependencies on `aurea-session` and
`aurea-display`, so it cannot yet assemble the session-backed Display owner
and compositor source capability into one lifecycle.

The eventual integration must preserve these separate conditions:

1. Stop Display admission and reject new KMS submissions.
2. Establish scanout disable or exact page-flip completion for every output;
   removing a Calloop source is not proof of scanout disable.
3. Remove the exact DRM source registration through the compositor's
   owner-thread capability and prevent any further callback for the retired
   device generation.
4. Resolve or retain all pending event and framebuffer ownership; do not
   infer that source removal has completed a page flip.
5. Release Display's duplicated descriptor and close its Aurea Session
   registration only after the Display resource owner confirms quiescence.

The source identifier belongs to the Display activation that registered it
and must not be reused across device generations. A registration failure,
removal failure or unresolved KMS ownership keeps Display unavailable and
prevents a successful Quiesced result. Do not add a second event loop, a
boolean-only registration flag, or a parallel source registry inside Display.

This section records the existing source capability and the missing
composition binding. It does not authorize implementation of a standalone
DRM adapter before the Session/Display participant and composition ownership
boundary exists.


## 13. Desktop Session integration and whole-project checkpoint — 27 December 2026

The current `main` source has advanced beyond the earlier checkpoints:

- `components/aurea-desktop/src/composition/worker_entry.rs` constructs
  `WaylandCompositorService` on the Shell-owned compositor worker, registers
  `SessionOwner`, dispatches the existing loop and closes Session only after
  the runtime has removed registered domain sources.
- `SessionOwner` owns one `AureaSession` behind owner-thread
  `Rc<RefCell<_>>`, registers the libseat event source through
  `WaylandCompositorService::register_source`, and performs final device
  registration cleanup after the loop returns.
- `coordinator/dispatch.rs` dispatches queued Session transitions outside
  the callback. Its Pause path acknowledges Disable immediately because no
  Display or Input participant is currently registered. This is safe only
  while the participant inventory is genuinely empty; it is not the final
  multi-domain coordinator.
- `aurea-drm-linux` performs seat-scoped, read-only DRM card discovery and
  deterministic primary-candidate selection. It does not open the node.
- `DrmDeviceIdentity::from_fd` can derive canonical identity from the
  descriptor returned by Session. The candidate identity must be compared
  with that descriptor-derived identity before constructing the KMS adapter.
- `LinuxDrmDevice<F>` wraps a Session-supplied descriptor and does not open
  device nodes. `create_event_source` creates a duplicate readiness source;
  the compositor source registry can explicitly remove its exact registration.
- `DisplayDeviceRuntime` owns Display/KMS logical lifecycle and generation
  state, but it does not own the concrete session descriptor, the Calloop
  registration token or all provider resource guards as one live device owner.

Therefore the next implementation boundary is not another discovery manager
or another event loop. It is the modular Display live-device ownership layer
and its composition seam: validated Session admission, concrete descriptor
ownership, exact DRM source registration/removal, resource retirement and an
explicit quiescence outcome returned to the Session coordinator.

Do not register Display as a Pause participant until that layer can prove
quiescence and report partial cleanup failures. Do not start Input composition
before Display reaches that boundary. No build, test, CI, ISO or hardware
validation was performed.


## 14. Session-mediated DRM candidate admission — 27 December 2026

Desktop composition now exposes a narrow device-access surface on
`SessionOwner`: `open_device` returns the Session-bound descriptor token and
`close_device` returns that token to the same authoritative Session. The
raw `AureaSession`, `Seat` and mutable session borrow remain private.

The new composition Display admission module accepts a
`DrmCardCandidate`, opens its path only through `SessionOwner`, derives
`DrmDeviceIdentity` from the opened descriptor and compares it with the
identity observed during udev discovery. Invalid, unidentifiable or changed
identity causes an explicit attempt to return the Session token. A failed
rollback is preserved in the returned error and is not reported as successful
admission.

The resulting `AdmittedDrmDevice` retains the discovery candidate, verified
identity and SessionDevice descriptor token. This is an admission boundary
only: it does not yet construct `LinuxDrmDevice`, activate
`DisplayDeviceRuntime`, create GBM resources, register a DRM Calloop source,
or claim Display readiness. It is not yet a Session pause participant.

The next step must transfer this validated token into a Display-owned live
device resource owner, while keeping exact Calloop source removal and
quiescence reporting explicit. The DRM event descriptor must also be proven
nonblocking before the read callback is integrated; the existing KMS event
reader documents that requirement but does not itself configure the descriptor.
No build, test, CI, ISO or hardware validation was performed.

## 15. DRM event descriptor nonblocking prerequisite — 27 December 2026

A source review identified a concrete integration prerequisite that must be
resolved before the DRM readiness callback is connected:

- `aurea-kms::create_event_source` duplicates the Session-derived descriptor
  and registers the duplicate for Calloop readability.
- `aurea-kms::receive_kernel_events` performs a direct read and explicitly
  requires the descriptor to be nonblocking so the compositor owner thread
  cannot stall.
- `AureaSession::open_device` currently calls `libseat::Seat::open_device`
  without an open-flags argument, then duplicates the returned descriptor.
  The public libseat 0.2.4 API documentation describes the returned descriptor
  but does not specify its `O_NONBLOCK` state.
- Duplicated descriptors refer to the same open-file description. Therefore,
  setting `O_NONBLOCK` through a duplicate is not an isolated per-consumer
  change and must not be done until its effect on all Session consumers is
  explicitly accepted.

The current repository source does not establish whether every supported
libseat backend returns DRM descriptors with `O_NONBLOCK` already set. This
must be verified against the actual supported backend implementations and
runtime contract. Do not infer the flag from Calloop readiness, and do not
silently mutate it in the KMS event-source constructor.

Before integrating the callback, choose and document one safe policy:
1. prove and enforce the required flag at the authoritative Session open
   boundary for every supported backend, documenting that it applies to all
   duplicates; or
2. redesign the event-read contract so it does not depend on changing shared
   descriptor status flags, while preserving the guarantee that the
   compositor owner thread cannot block.

Until one policy is source-backed and implemented, DRM event-source
integration remains blocked. This is a prerequisite within the Display
ownership work, not a reason to create a second descriptor-opening path or
an independent event loop. No build, test, CI, ISO or hardware validation
was performed.

### 15.1 Backend comparison

The upstream backend implementations confirm that the flag cannot be assumed
uniformly:

- The libseat `noop` backend opens device nodes with `O_NONBLOCK`.
- The logind backend receives a descriptor from `TakeDevice` and duplicates
  it with `F_DUPFD_CLOEXEC`; that duplication does not request or establish
  `O_NONBLOCK`.
- The libseat Rust `Device` wrapper exposes the descriptor through `AsFd`
  and does not document a nonblocking guarantee.

Therefore the active backend can affect the initial status flags. The KMS
reader cannot rely on the current Session API to provide a nonblocking DRM
descriptor for every supported backend.

The architectural direction is to make device status-flag policy explicit at
the Aurea Session boundary, before any consumer duplicates are handed out.
If Aurea Session establishes `O_NONBLOCK`, that is a deliberate property of
the shared open-file description and must be part of the SessionDevice
contract for every consumer of that device. The implementation must preserve
all pre-existing status flags, report configuration failure as an admission
failure, and never toggle the flag later from a KMS or Calloop duplicate.
Before applying this policy globally, the Session device classes and their
consumer expectations must be inventoried; if policies differ by device
class, the class must be explicit in the Session admission request rather
than inferred from a pathname.

This is a design direction, not yet an implemented guarantee. No runtime
backend behavior has been assumed or hardware-tested.

## 16. Distinguish descriptor status flags from provider open flags — 27 December 2026

A whole-project review of the existing Linux Input adapter found a second,
independent flag contract that must not be conflated with the DRM event
reader's nonblocking requirement.

The current source establishes:

- `LinuxInputSession::open_device(path, flags)` receives the access flags
  requested by libinput.
- `AureaSessionInputAccess::open_device(path, _flags)` currently ignores
  those requested flags and calls `AureaSession::open_device(path)`.
- `AureaSession::open_device(path)` delegates to libseat's
  `Seat::open_device`, whose current AureaOS wrapper does not accept a
  caller-supplied access-mode argument.
- The DRM event reader's `O_NONBLOCK` requirement concerns a file status
  flag on the open-file description, not the libinput open-access request.

These are not interchangeable settings. A generic Session flag parameter
must not silently combine libinput access-mode requests with DRM event
nonblocking policy.

Before changing Session's public open contract, inventory each existing
provider and its actual requirements. At minimum, keep separate:
- provider-requested access mode (currently exposed by the libinput adapter);
- descriptor status flags needed for safe event-loop reads (the DRM
  nonblocking prerequisite);
- descriptor-local flags such as close-on-exec, which have different
  semantics from open-file-description status flags.

The source review does not yet establish a correct way to honor libinput's
requested access mode through every supported libseat backend. Nor does it
establish a safe per-consumer way to change `O_NONBLOCK` on a shared open-file
description. Do not paper over either gap by ignoring a request, mutating a
duplicate in a provider adapter, or introducing a direct-open bypass.

The next design step is a provider-by-provider Session admission contract
that can either honor a requested mode at the authoritative open boundary or
reject an unsupported request explicitly. The DRM status-flag policy must
remain a separate, documented property. This section records the source
findings; it does not authorize an API change or claim either issue fixed.
No build, test, CI, ISO or hardware validation was performed.

## 17. Linux Input open-request requirements and Session enforcement boundary — 27 December 2026

The pinned Rust `input` crate exposes libinput's `open_restricted(path,
flags)` callback and documents `flags` as the `open(2)` flags supplied by
libinput. The current AureaOS adapter receives that value but ignores it.

The provider contract must be split by flag semantics rather than forwarded
as one undifferentiated integer:

- **Access mode (`O_ACCMODE`, currently expected by the Linux evdev
  provider as `O_RDWR`):** this is selected when the file is opened. The
  libseat Rust API used by AureaOS exposes `Seat::open_device(path)` without
  a caller-supplied access-mode argument. AureaOS cannot claim it honored a
  requested access mode merely because a descriptor was returned. The
  actual descriptor mode must be inspected and compared with the provider
  requirement; an incompatible descriptor must be rejected.
- **Open-file-description status (`O_NONBLOCK`):** this is not an access
  mode. It is shared by duplicates of the same open-file description. The
  Session authority may establish this before it publishes any
  `SessionDevice`, but doing so deliberately affects every consumer
  duplicate. It must preserve unrelated existing status flags and fail
  admission if the required state cannot be established.
- **Descriptor-local close-on-exec (`O_CLOEXEC` / `FD_CLOEXEC`):** this
  belongs to each descriptor, not to the shared open-file description.
  Every descriptor handed to a consumer, including each duplicate, must
  independently be close-on-exec. It must not be conflated with
  `O_NONBLOCK`.

The libinput 1.19.2 API documentation confirms that the callback receives
open(2) flags. The upstream Linux evdev implementation currently requests
`O_RDWR | O_NONBLOCK`; this corroborates the three distinct
requirements but is not treated as proof of the exact flag set emitted by
the repository's pinned libinput build in every code path.

The libseat 0.2.4 Rust API offers only path-based `open_device` and does
not accept those provider flags. The upstream logind backend obtains a
descriptor via `TakeDevice` and duplicates it with `F_DUPFD_CLOEXEC`;
this establishes close-on-exec for that duplicate but does not establish
`O_NONBLOCK` or permit selection of `O_RDWR` at that call site. The noop
backend opens with `O_RDWR | O_NOCTTY | O_NOFOLLOW | O_CLOEXEC |
O_NONBLOCK`. Backend behavior is therefore not a substitute for an
AureaOS-enforced contract.

### Required admission sequence before implementation

1. Receive an explicit provider requirement at the Session boundary; do not
   infer it from the path or node name.
2. Open through libseat and retain the original libseat registration.
3. Inspect the returned descriptor's access mode. Reject an incompatible
   mode rather than silently ignoring the provider request.
4. Establish the Session-wide status-flag policy before creating any
   consumer-visible duplicate. Preserve unrelated flags and report failure.
5. Create each consumer descriptor with close-on-exec guaranteed on that
   descriptor.
6. Only after all admission requirements succeed, publish the
   `SessionDevice` token and consumer descriptor.
7. If any step after libseat open fails, close the just-opened registration.
   If rollback fails, retain an explicit unresolved registration record;
   never discard the only ownership handle or report successful rollback.

This sequence is a target contract, not an implemented API. The exact
libinput flag values emitted by the pinned dependency and the selected
libseat backend's returned access modes still require source-level
verification before implementation. In particular, do not add a generic
`flags: i32` parameter to `AureaSession::open_device`: the provider
access-mode request, Session status policy and descriptor-local flags have
different semantics and validation rules.

No code, build, test, CI, ISO or hardware validation was performed.

## 18. Common requirements of the current DRM and Linux Input consumers — 27 December 2026

The current repository has two consumers of libseat-managed device nodes in
this path:

- Display admission opens a DRM card through `SessionOwner::open_device`
  and validates the actual descriptor identity before admitting it.
- Linux Input opens evdev nodes through `AureaSessionInputAccess`, retaining
  the `SessionDevice` registration while libinput owns a duplicate.
- Device Lighting's sysfs access is not a libseat device-node open and is
  outside this descriptor policy.

The two current libseat consumers share a compatible minimum descriptor
contract:

1. **Read/write access must be verified, not assumed.** libinput's
   `open_restricted` callback receives `open(2)` flags. The libseat 0.2.4
   Rust API does not accept those flags, so Aurea Session cannot select the
   requested access mode through its current backend-neutral API. It must
   inspect `O_ACCMODE` on the descriptor returned by libseat and reject
   incompatible access rather than pretending to honor a request.
2. **Nonblocking is required before publication.** Linux Input's provider
   requests nonblocking operation, and the DRM event reader requires it to
   prevent the compositor owner thread from blocking. Aurea Session must
   establish `O_NONBLOCK` on the original libseat descriptor before
   duplicating or publishing it. Because duplicates share the open-file
   description, this is one shared property for the current DRM and Input
   consumers, not a per-duplicate toggle.
3. **Close-on-exec is a per-descriptor invariant.** Every descriptor handed
   to a consumer must independently have close-on-exec enabled. This must
   remain true for each clone and must not be confused with the shared
   `O_NONBLOCK` status flag.

The backend comparison remains important: the noop backend explicitly opens
with `O_RDWR`, `O_CLOEXEC` and `O_NONBLOCK` (plus additional flags),
while the logind backend duplicates the descriptor returned by
`TakeDevice` with `F_DUPFD_CLOEXEC` and does not establish
`O_NONBLOCK` at that duplication step. The application must therefore
verify the actual descriptor it receives and enforce the shared status
policy itself. This is not a claim that every supported backend currently
returns the same initial flags.

### Narrow Session API direction

Do not forward libinput's raw `i32` flag mask into Aurea Session. The
provider adapter should translate it into a typed access requirement and
reject unsupported flag combinations at its boundary. Aurea Session should
receive a narrow typed requirement containing the required access mode; the
Session itself owns the shared nonblocking policy and close-on-exec
invariant.

For the current DRM and Input consumers, the required access mode is
read/write and the shared status policy is nonblocking. A future consumer
with different needs must declare those needs explicitly and be reviewed
against the shared-open-file-description constraint before admission. No
policy may be inferred from a pathname, device node name or discovery
metadata.

### Failure and rollback requirement

After libseat has granted a device, every failed validation or flag
configuration step must roll back through the matching libseat registration.
If rollback fails, Aurea Session must retain an unresolved registration
record exactly as it does for other close failures. It must not publish a
`SessionDevice`, lose the only close handle, or report successful rollback.

This is the chosen contract direction for the current consumers. The typed
API and implementation are not yet present. No build, test, CI, ISO or
hardware validation was performed.

## 19. Typed Session admission implementation — 27 December 2026

The current source now implements the narrow admission contract described
above:

- `SessionDeviceAccess::ReadWrite` is the typed access requirement. Raw
  provider flag masks are not passed into Aurea Session.
- `AureaSession::open_device(path, access)` opens only through libseat,
  inspects the actual `O_ACCMODE`, and rejects a descriptor that is not
  read/write.
- Before any consumer-visible duplicate is created, Session enables
  `O_NONBLOCK` on the libseat descriptor while preserving the other
  reported status flags, then reads the value back and verifies it.
- Session independently verifies and, if necessary, enables
  `FD_CLOEXEC` on the libseat descriptor. The owned duplicates are created
  through Rust's close-on-exec duplication APIs.
- Any validation, flag-configuration or duplication failure attempts
  rollback through the original libseat registration. If rollback fails,
  Session retains a `CloseFailed` marker instead of publishing a token or
  claiming successful cleanup.
- Desktop's SessionOwner and DRM admission now pass the typed
  `ReadWrite` requirement. The Linux Input adapter validates libinput's
  requested `O_RDWR | O_NONBLOCK` contract at its provider
  boundary before requesting the typed Session admission. Session, not
  libinput's request mask, owns the close-on-exec invariant.

The device-admission implementation lives in
`aurea-session/src/session/device_access.rs`; the core session lifecycle
remains in `session.rs`. This keeps descriptor policy separate from the
seat event lifecycle and avoids growing the central session file.

This is a source change only. No build, test, CI, ISO or hardware validation
was run. The backend-specific runtime behavior and the actual descriptor
flags granted by the active host backend remain unverified at runtime.

## 20. Ordered domain source teardown hook — 27 December 2026

The compositor runtime now exposes
`run_until_with_source_teardown(shutdown_requested, before_source_teardown)`.
On normal shutdown, the callback runs on the compositor owner thread after
the shutdown predicate becomes true and before the runtime closes its domain
source registry. It receives the existing narrow
`CompositorSourceControl` capability, allowing a domain owner to unregister
its exact `CompositorSourceId` and complete its own ordered resource teardown.

The original `run_until` remains as a compatibility entry point and delegates
to the new method with a no-op hook. If the hook returns an error, the runtime
still closes the registry and removes all remaining domain sources, then
returns the teardown error. The hook runs after both normal shutdown and
event-loop dispatch failure. When dispatch and teardown both fail, the returned
error preserves both failure descriptions; forced source cleanup still runs.

This closes an important composition gap: a Display owner can now explicitly
remove its DRM readiness source before releasing the DRM descriptor and
returning the SessionDevice token. Global registry cleanup remains a final
safety net, not a substitute for domain teardown. At this stage the owner and
DRM source were not yet assembled; their subsequent Desktop integration is
defined in section 21.

Source-only change. No build, test, CI, ISO or hardware validation was run.

## 21. Desktop primary-device event ownership

Desktop composition now performs a seat-scoped DRM inventory after registering
the authoritative Aurea Session. It selects the inventory's deterministic
primary card (boot-VGA preference, otherwise the first sorted candidate),
admits that candidate through Session, and verifies the opened descriptor
identity before constructing the Display owner. Other discovered cards remain
inventory-only; multi-GPU activation is not implied.

The Desktop `DisplayDeviceOwner` retains the verified device identity and
candidate path, the logical `DisplayDeviceRuntime`, a Session-derived DRM
descriptor duplicate, the GBM manager, the original Session token, and the
exact compositor source registration ID. The Calloop event source and GBM
each own their own descriptor duplicates. Kernel events are decoded from that nonblocking source
and forwarded to the matching Display runtime on the compositor owner thread.

Normal worker shutdown invokes the compositor teardown hook. Display removes
its exact source registration, verifies that its logical output, transition,
framebuffer and pending-presentation state permits closure, drops its DRM
descriptor duplicate, completes the Display lifecycle, and returns the
original Session token to the issuing Session owner. Session shutdown follows
only after that sequence. Dispatch failures also invoke the hook before forced
source cleanup.

This integration establishes primary-device admission and event-source
ownership only. It does not claim connector topology publication, GBM device
creation, renderer setup, framebuffer allocation, modesetting or scanout.
Those resources must be introduced with their own explicit ownership and
reverse-order teardown before they are activated.

## 22. GBM device lifetime in Desktop composition — 27 December 2026

The primary Display owner now initializes the existing
`aurea-kms::GbmDeviceManager` from the already admitted
`LinuxDrmDevice`. The manager duplicates that descriptor and creates one GBM
device under the verified `DrmDeviceIdentity`; it does not open a node or
acquire an independent Session registration. No second GBM manager or
parallel device-opening path is introduced.

The owner retains the GBM manager as a private resource. Setup rollback drops
the GBM manager before the DRM wrapper and returns the original Session token
through the issuing Session owner. Normal teardown removes the exact Calloop
source first, requires Display's existing close preconditions (including no
registered framebuffer guards or pending KMS presentation), removes the GBM
device, drops its descriptor duplicate, then drops the DRM wrapper and returns
the Session token. Session shutdown follows only after both domain sources
have been unregistered.

The worker setup path now funnels failures after Session registration through
the same compositor teardown hook. This prevents an inventory or admission
error from returning early while the Session readiness source is still
registered. Display teardown and Session-source teardown are both attempted;
the runtime's forced registry cleanup remains the fallback before Session
registration closure.

This stage establishes the GBM device owner. The separate KMS allocation
adapter now also provides an owned framebuffer path, documented in section 23.
It does not yet select formats/modifiers from a live plane capability
intersection, import renderer resources or activate scanout. No build, test,
CI, ISO or hardware validation was run.


## 23. Owned framebuffer descriptor boundary — 27 December 2026

`LinuxDrmDevice::try_clone_owned` creates a close-on-exec descriptor duplicate
from the already admitted Session-backed DRM descriptor and preserves its
verified device identity. It does not open a device node or create a new
Session registration.

The KMS memory domain exposes `KmsOwnedPlanarFramebuffer` and the concrete
`KmsOwnedGbmScanoutFramebuffer` alias. The owned scanout allocation methods
on `KmsScanoutFramebufferAllocator` allocate through the existing
`GbmDeviceManager`, duplicate the exact DRM descriptor, and register the
framebuffer through that duplicate. The resulting guard owns the descriptor,
kernel framebuffer registration and GBM backing allocation. The existing
borrowing guard remains available for scoped operations.

Display's `DisplayPreparedKmsFramebuffer` now retains the owned guard without
a Rust borrow lifetime. The existing transition slot, complete-set route
validation and framebuffer registry remain the ownership authorities; no
parallel registry or resource manager was added.

Explicit destruction retains the entire guard and descriptor on failure.
Successful destruction removes the kernel framebuffer before returning the
GBM allocation. Drop attempts the same removal; if the kernel refuses it, the
backing allocation is intentionally leaked rather than returned to a pool
while scanout safety is unknown. The primary Session registration must remain
valid until all owned descriptor duplicates, framebuffer guards and GBM
consumers have been released.

This closes the self-referential lifetime gap only. It does not authorize
modesetting, scanout submission or renderer imports, and it does not claim
that active output retirement is implemented. No build, test, CI, ISO or
hardware validation was run.


## 24. Exact KMS-plane and GBM allocation intersection — 27 December 2026

The existing `scan_plane_capabilities` remains the sole DRM inventory path
for plane format and modifier declarations. It records the GETPLANE legacy
format list separately from exact `(format, modifier)` pairs parsed from
IN_FORMATS. A missing IN_FORMATS property yields no explicit modifier
capabilities; malformed or unreadable data remains a scan error.

`GbmDeviceManager::scanout_compatibility` now evaluates one plane against the
already registered GBM device for the exact DRM identity, CRTC resource index,
pixel format and requested GBM usage. It requires the SCANOUT usage flag,
validates the pixel format as a GBM DRM fourcc, and rejects planes whose
possible-CRTC mask excludes the requested CRTC index.

The returned `GbmScanoutCompatibility` separates two distinct allocation
paths:

- implicit layout is available only when GETPLANE lists the format and GBM
  accepts the exact format/usage combination;
- explicit layouts are limited to exact IN_FORMATS pairs for that format
  which GBM also reports as allocatable through
  `format_modifier_plane_count`. Invalid and duplicate modifiers are omitted.

The caller retains policy ownership: it may choose an implicit layout only
when `implicit_supported` is true, or pass the returned explicit modifier
set to the existing modifier-aware allocator. No modifier is inferred from
the legacy GETPLANE format list, and an empty explicit set never authorizes
implicit fallback.

This is a capability-intersection primitive, not a format preference policy
or scanout activation. The caller must still choose a plane using the existing
`select_scanout_plane` CRTC/reservation rules and preserve the matching plane
identity with the compatibility result. The current stage does not allocate
buffers automatically, select display formats, submit atomic state or
activate scanout. No build, test, CI, ISO or hardware validation was run.


## 25. Ordered compatible scanout candidates

`GbmDeviceManager::scanout_candidates` enumerates compatible planes in the
caller-provided priority order. It excludes reserved plane identities,
duplicate plane identities and planes whose possible-CRTC mask excludes the
requested CRTC resource index. Each retained entry contains the exact
GBM/KMS format intersection from section 24.

The method deliberately returns candidates rather than selecting one. Plane
priority, primary/overlay role, existing route preservation and output policy
remain with the routing/composition owner. An entry is useful only when its
implicit layout is supported or its explicit modifier list is non-empty.
No buffer allocation, plane reservation, KMS property mutation or scanout
submission occurs during enumeration.


## 26. Compatibility-bound owned framebuffer preparation

The KMS scanout allocator now accepts a previously computed
`GbmScanoutCompatibility` and an explicit `KmsScanoutLayout` choice.
Implicit allocation is accepted only when the compatibility result explicitly
marks the legacy layout as supported. Modifier allocation is accepted only
for a modifier in that result's exact KMS/GBM intersection. There is no
implicit fallback when an explicit choice is unavailable.

Each compatibility result carries the DRM device identity that produced it.
The allocator rejects a result from another DRM device before allocating,
preventing a plane capability snapshot from one GPU being reused against a
different GBM device. SCANOUT usage remains mandatory.

The resulting owned framebuffer retains its own duplicate of the
Session-admitted DRM descriptor and the GBM allocation. The Display prepared
framebuffer package now also retains the selected DRM plane identity alongside
the framebuffer handle and ownership guard, so later transition/atomic
preparation does not have to infer which plane was selected.

This is still preparation only: no plane reservation, atomic property write,
modeset, page-flip submission or scanout activation is performed. The caller
must create the prepared Display resource from the exact candidate/layout
pair it selected. No build, test, CI, ISO or hardware validation was run.


## 27. Prepared scanout identity at atomic request construction

The KMS atomic modeset builder now exposes a prepared-resource variant that
receives the selected `DrmPlaneId` and registered `DrmFramebufferId` alongside
the current typed DRM handles. Before producing any property writes, it
compares both kernel object IDs with the identities captured by the prepared
Display framebuffer package. A mismatch is rejected before request creation.

This makes the selected plane/framebuffer pairing explicit at the boundary
between Display preparation and KMS atomic construction. The existing generic
modeset builder remains available for lower-level callers, while transition
code should use the prepared variant whenever it consumes a
`DisplayPreparedKmsFramebuffer`.

The helper only constructs canonical property writes. It does not resolve
property catalogs, create or own a mode blob, run TEST_ONLY, submit an atomic
commit, reserve the plane, or declare the route active. Those remain separate
lifecycle steps and must retain the mode blob and framebuffer guard through
the relevant kernel completion.


## 28. Complete prepared-route validation

The prepared modeset builder now validates the complete route identity before
producing atomic writes: connector ID, CRTC ID, plane ID, framebuffer ID and
display mode must all match the immutable Display target route and prepared
framebuffer package. Each mismatch has a distinct build error. This prevents
mixing individually valid resources from different route plans or generations
at the request-construction boundary.

The check remains a pre-submission invariant only. It does not replace
generation validation at submission/event time, kernel TEST_ONLY validation,
kernel revalidation at commit, or exact token correlation on page-flip
completion. The old active route and its framebuffer remain owned until the
new route is confirmed and the retirement protocol completes.


## 29. Single-output atomic framebuffer binding

The KMS presentation submission boundary now validates the exact canonical
atomic request against the framebuffer identity reserved in the output
lifecycle. The caller supplies the selected plane ID, the current plane's
resolved `FB_ID` property handle and the prepared framebuffer ID.

Before allocating a submission token or mutating output lifecycle state,
`ValidatedAtomicRequest` requires exactly one write for that property handle
and verifies both the target plane ID and framebuffer value. The
single-output presentation API rejects a request containing multiple writes
for that `FB_ID` property: its one output reservation and one page-flip token
cannot account for multiple plane scanout changes.

This check binds the lifecycle's pending framebuffer to the framebuffer
actually submitted in the atomic request. It does not by itself validate the
whole connector/CRTC/mode route, prove that TEST_ONLY was performed against
unchanged hardware state, or implement a multi-output atomic transition.
Kernel commit-time validation and exact page-flip token correlation remain
mandatory. No build, test, CI, ISO or hardware validation was performed.

## 30. Explicit mode-blob destruction ownership — 27 December 2026

The native `KmsModeBlob` guard now exposes `try_destroy()`, which returns a
typed `KmsModeBlobDestroyError` containing the intact guard when
`DESTROYPROPBLOB` fails. The caller can recover the guard with
`into_guard()` and retain it while the CRTC/device teardown remains
unresolved. The error type is exported through the KMS memory module and
crate API.

The caller must first establish that no active CRTC `MODE_ID` references
the blob. This API does not infer that fact from a failed or successful
framebuffer detach, and it does not automatically connect mode-blob ownership
to the Display output registry. The existing RAII Drop path remains a
best-effort fallback; owners that need an observable failure must use
`try_destroy()` and retain the returned guard.

This change closes the explicit-error ownership gap for mode blobs. It does
not yet add a Display-owned mode-blob registry or claim complete modeset
resource retirement. No build, test, CI, ISO or hardware validation was run.

The mode-blob guard is also bound to the verified `LinuxDrmDevice` identity
and the non-zero active device generation supplied at creation. Its borrowed
descriptor relationship prevents the wrapper from being dropped while the
blob guard is alive. This is identity/generation evidence for the blob owner,
not proof that a CRTC has stopped referencing it; only the relevant confirmed
modeset/disable transition permits destruction.


## 31. Mode-blob descriptor ownership boundary — 27 December 2026

`KmsModeBlob` now owns a duplicate of the verified `LinuxDrmDevice`
descriptor rather than borrowing the caller's wrapper. The duplicate is
created only from the Session-admitted descriptor through
`try_clone_owned`; the blob is then created and destroyed through that
owned descriptor. This makes the guard movable into long-lived Display
resource owners without tying their type or lifetime to an external
`LinuxDrmDevice` borrow.

The duplicate does not supersede Aurea Session's registration, device
generation authority, or coordinated teardown. The owner must retain the
Session device registration until all descriptor-derived KMS/GBM resources
have been resolved. The mode blob's identity and generation remain mandatory
admission checks.

This change solves descriptor lifetime and storage eligibility only. It
does not establish which route currently owns each active CRTC mode, prove
that a previous `MODE_ID` is no longer referenced, or implement mode-blob
promotion and retirement. A failed explicit destroy still returns the
intact guard; callers must retain it rather than dropping it or proceeding
with device teardown. No build, test, CI, ISO or hardware validation was
performed.

## 32. Hot-unplug admission and resource-retention boundary — 30 December 2026

The Desktop worker now observes seat-scoped DRM card lifecycle events through
the dedicated `aurea-drm-linux::DrmCardMonitor` and registers its duplicated
socket on the existing Calloop loop. The callback queues metadata only; the
post-dispatch owner-thread coordinator performs inventory reconciliation and
device lifecycle operations after all source callbacks have returned.

An explicit matching udev Remove event or an authoritative inventory snapshot
that no longer contains the active `DrmDeviceIdentity` initiates the existing
`DisplayDeviceOwner::shutdown` path. The path unregisters the DRM event
source, recovers pending KMS routes, retries retained framebuffer destruction
and lease release, tears down GBM, closes the DRM descriptor, completes the
Display lifecycle and returns the original Session token. If any step fails,
the exact owner remains retained and the worker enters its existing recovery
protocol. The udev event itself is never treated as proof of scanout disable.

The hotplug event queue is bounded at 1,024 entries. Overflow invalidates the
partial event batch and forces a complete inventory rescan. Since a lost
Remove/Add pair makes descriptor continuity ambiguous even if Linux reuses
the same device number, overflow also forces the active owner through safe
teardown and fresh Session admission. The worker does not activate a
replacement until the old owner has completed teardown; a new candidate is
opened through Aurea Session and its descriptor identity is compared again
before Display registration.

The current worker still activates at most one deterministic primary card.
It does not yet perform multi-GPU output allocation, global topology
reconciliation, replacement `wl_output` publication, or scanout restoration
after Session pause/resume. No build, test, CI, ISO or hardware validation was
run.
