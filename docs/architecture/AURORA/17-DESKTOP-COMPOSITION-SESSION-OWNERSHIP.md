<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AURORA Desktop Composition Root and Session Ownership

**Status:** architecture decision based on current `main` source inspection.
This document defines the ownership boundary required before the native
desktop services can be composed. It does not claim that the compositor or
service composition is implemented. No build, test, CI, ISO or hardware
validation was performed or authorized.

## 1. Current repository reality

The former compositor presentation implementation was removed and the
compositor crate has since been reconstructed into an owner-thread Calloop
boundary, Wayland server adapter and service factory. `CompositorEventLoop<T>`
is created and dispatched on the compositor worker thread. This is a real
owner-thread substrate, but it does not yet compose Aurea Session, Display or
DRM/KMS event sources.

The desktop entry point constructs a `DesktopCompositorFactory` and invokes
the Shell startup function. The factory creates the compositor service on the
worker thread. This establishes where future composition must be attached; it
does not mean that platform session or Display composition is already present.

The current Shell has its own `ShellRuntime`, `DesktopSession`, compositor
worker handshake and shutdown coordination. These are Shell
presentation/session mechanisms; they are not the AURORA system-service
composition.

The `aurea-runtime` crate is independent and technology-neutral. It is not
currently a dependency of the desktop or Shell composition manifests, and
the reviewed production source does not construct an `AuroraRuntime` or
register `ServiceRegistration` values.

## 2. Ownership decision

The reconstructed desktop must have one explicit composition root. It is
responsible for constructing the platform session, service instances,
adapters, dependency graph and event-loop integration.

The ownership graph is:

```text
Aurea Desktop composition root
  |
  +-- Aurea Session (one authoritative seat instance)
  |     +-- seat activation and pause acknowledgement
  |     +-- device open/close registrations
  |
  +-- AURORA Runtime
  |     +-- service registration and dependency order
  |     +-- start / rollback / stop
  |
  +-- platform event-loop owner
  |     +-- session event dispatch
  |     +-- service-specific platform readiness
  |
  +-- domain services
  |     +-- Device Lighting
  |     +-- Input
  |     +-- Display / KMS
  |     +-- other services as their contracts are ready
  |
  +-- Aurea Shell
        +-- desktop presentation and user interactions
        +-- consumes domain-service projections and commands
```

This is an ownership boundary, not a prescribed thread layout or a claim
that every service already exists in this graph. The compositor reconstruction
must establish the actual event-loop owner before concrete constructors and
threads are selected.

The composition root owns construction and dependency injection. It must not
absorb the internal policies of Device Lighting, Input, Display or other
domain services.

## 3. Aurea Session is a platform resource, not a UI session

There are two distinct concepts in current source:

- `aurea_session::AureaSession`: owns one libseat seat and the device
  registrations opened through it.
- `aurea_shell::session::DesktopSession`: tracks Shell UI lifecycle states
  such as Starting, Active, Locked, Stopping and Stopped.

The Shell `DesktopSession` must not become the owner or proxy for libseat.
Locking the desktop UI is not equivalent to losing the seat. A lock request
must not trigger libseat disable, and a libseat pause must not be represented
as a user-requested lock.

**Decision:** one `AureaSession` is constructed by the desktop composition
root and remains owned by the platform event-loop context that dispatches
libseat and services session-bound device consumers. No Shell, Input,
Device Lighting or Display service may open a second seat.

## 4. Thread and event-loop constraints

The current Rust libseat `Seat` type is not `Send` or `Sync`. The current
Input adapter deliberately wraps the same session in
`Rc<RefCell<AureaSession>>` and documents that it is local to the compositor
event-loop thread.

Consequences:

- Do not move `AureaSession` into an `Arc<Mutex<_>>` or a generic
  cross-thread runtime service merely to satisfy `ServiceLifecycle: Send +
  Sync`.
- Do not put the libseat owner behind a Shell thread or compositor thread
  boundary without first defining a safe owner-thread command/event model.
- The owner thread must dispatch the libseat FD alongside the other
  platform sources without blocking the desktop loop.
- Session-bound adapters must use the same session authority and preserve
  the session registration until their consumers release the duplicated FD.
- A service may use a narrow owner-thread handle or request channel if its
  implementation needs to interact from another thread; the handle must not
  expose raw seat or device descriptors to consumers.

The current `AureaSessionInputAccess` already demonstrates the intended
same-session principle for libinput. It is not yet instantiated by the
reviewed desktop entry point.

## 5. Disable acknowledgement ordering — low-level separation implemented; coordinator missing

The libseat Disable callback is not merely an informational notification.
The event must be acknowledged within the supported libseat/backend contract,
and session-bound devices must be quiesced according to the approved failure
policy. The Rust libseat binding acknowledges the transition with
`Seat::disable()`.

The current `AureaSession::open()` callback translates Disable into
`SessionEvent::Pause` and queues it. It does not call `seat.disable()` inside
the callback. `AureaSession::dispatch()` collects the queued transition,
marks the session inactive and sets `disable_pending`; the composition owner
must then quiesce participants after the mutable session borrow has ended and
call `acknowledge_disable()` explicitly. The low-level deferred-acknowledgement
boundary is therefore present in source. The composition-owned coordinator,
participant inventory, bounded deadline and failure aggregation are not.

Do not regress this separation by invoking participant callbacks while the
session is mutably borrowed for dispatch, or by acknowledging Disable before
participant outcomes are known.

### Required semantic sequence

1. libseat delivers Disable on the authoritative session owner thread.
2. The composition/session coordinator synchronously invokes the registered
   pause participants that own active session-bound device consumers.
3. Each participant stops new device I/O, invalidates access-dependent
   references, releases or quiesces its duplicated descriptors and confirms
   that it no longer uses the seat devices.
4. The coordinator confirms that all required participants have completed
   the pause boundary.
5. After participant outcomes are collected, the composition owner calls
   `AureaSession::acknowledge_disable()` outside the libseat callback and
   outside the mutable borrow used for Session dispatch.
6. The session records the acknowledged paused state and the coordinator
   publishes the completed transition.

The acknowledgement must happen within libseat's required time window. The
design must therefore use bounded, synchronous quiescence on the owner thread
or another explicitly proven mechanism. It must never block indefinitely or
wait for a callback that can only execute on the blocked owner thread.

The exact participant interface and error policy remain to be designed.
Do not make `aurea-session` depend on domain service crates. Do not let
providers call `Seat::disable()` themselves. Do not acknowledge first and
hope that consumers stop afterward.

If a participant cannot quiesce in time, the coordinator must have an
explicit fail-safe policy and diagnostics. It must not report a successful
graceful pause when device use may continue.

### Enable sequence

On Enable, existing device descriptors may have been blocked or revoked.
The owner must not blindly mark every endpoint available. Session-bound
consumers reacquire/reopen their devices through Aurea Session, revalidate
interfaces and capabilities, then publish their own service-specific
available state. Device Lighting issues new endpoint generations as defined
in its lifecycle contract.

## 6. AURORA Runtime boundary

The current generic `ServiceLifecycle` requires `Send + Sync` and exposes
synchronous `start()` and `stop()`. This is suitable for service lifecycle
objects, but not a reason to force the non-Send libseat `Seat` into the
runtime.

**Decision:** the authoritative session and its owner-thread event source are
composition-owned platform resources. AURORA Runtime owns domain-service
registration and dependency-ordered lifecycle. The composition root starts
and stops the session coordinator around the runtime according to the
explicit session contract; it does not register a second session authority as
an ordinary `ServiceLifecycle` object.

This decision avoids adding platform-specific libseat dependencies to
`aurea-runtime` and avoids weakening the generic `Send + Sync` service
contract solely for one platform resource.

The runtime must not gain generic `pause()`/`resume()` methods or a global
hardware event bus for this integration. Session transition delivery is a
narrow composition/session coordination contract. Domain services receive
only the semantic transitions relevant to their own resources.

## 7. Startup, rollback and shutdown sequence

The final implementation order is:

1. Construct the owner-thread event loop and one Aurea Session.
2. Dispatch initial libseat state and establish the active/inactive session
   state before opening session-bound devices.
3. Construct the service instances and their platform adapters using the
   authoritative session access boundary.
4. Register AURORA domain services and validate their dependency graph.
5. Start services in dependency order.
6. Start normal platform dispatch and Shell presentation only after required
   services have reached readiness.
7. On shutdown, stop accepting new domain work.
8. Stop AURORA services in reverse dependency order so each releases its
   session-bound resources.
9. Stop platform discovery/event sources and close remaining session device
   registrations.
10. Close Aurea Session last, after all consumers have released their
    duplicated descriptors.

If service startup fails, roll back already-started services before closing
the session. The composition root must retain ownership of the session until
rollback completes.

The existing AURORA Runtime already implements dependency ordering, startup
rollback and reverse-order stop. Its one-shot/sealed lifecycle remains
unchanged. The composition root must handle the platform session around it.

## 8. Required next architecture work

Before writing composition code:

1. Define the owner-thread session coordinator contract and bounded pause
   participant acknowledgement. See [Session Coordinator — Desktop Integration Boundary](25-SESSION-COORDINATOR-DESKTOP-INTEGRATION.md).
2. Define how the event loop dispatches the libseat FD and how the session
   owner is shut down.
3. Define the platform resource lifecycle around AURORA Runtime startup,
   rollback and stop.
4. Reconcile the current Shell startup/shutdown handshake with the future
   compositor event-loop owner; do not assume the old compositor worker
   remains the correct owner.
5. Define readiness gates: required platform resources, required services,
   optional services and valid no-device states.
6. Approve the smallest composition-root module and file boundaries.
7. Only then integrate one service at a time, beginning with the platform
   foundation needed by the compositor, Input and Display. Device Lighting
   follows when its required session/provider contracts are ready.

No service migration, new runtime API, global event bus, generic supervisor,
or implementation change is authorized by this document.

The normal-shutdown contract is documented separately in [Desktop Composition — Normal Shutdown](24-DESKTOP-COMPOSITION-NORMAL-SHUTDOWN.md); startup rollback remains covered by the preceding lifecycle section.

## 9. Explicit non-goals

- Treating Shell UI lock/unlock as libseat activation/deactivation.
- Opening a second Aurea Session in Input, Display, Device Lighting or Shell.
- Making libseat Seat cross-thread by wrapping it in a mutex.
- Putting libseat directly into the generic AURORA Runtime.
- Acknowledging Disable before required device consumers have quiesced.
- Adding generic runtime pause/resume or a global platform event bus.
- Migrating every existing service in one change.
- Starting build, test, CI, ISO or hardware qualification during architecture
  reconstruction.


## 10. libseat 0.2.4 acknowledgement evidence

The pinned dependency is `libseat = 0.2.4`. Its exact Disable callback source says the event must be acknowledged with `libseat_disable_seat` shortly after receipt; if it is not acknowledged in time, the seat provider may forcibly revoke devices. The public API documentation specifies no numeric or backend-independent deadline. `Seat::disable()` also states that devices must not be used until Enable after acknowledgement. Because backend selection may be explicit through `LIBSEAT_BACKEND` or automatic, the crate version alone is insufficient to select a safe numeric participant timeout.

This means the coordinator cannot be implemented with an invented fixed timeout or an indefinite wait. Before production participant orchestration is enabled, the supported backend set and its revocation/acknowledgement behavior must be established. A failed participant must never be reported Quiesced; the composition must enter a fail-closed state and use a separately reviewed backend-specific emergency acknowledgement policy rather than silently treating the timeout as success.


## 11. Desktop Session owner/source integration — 27 December 2026

The Desktop worker now opens one AureaSession after the Shell start gate and
registers `AureaSession::create_event_source()` through the existing
`WaylandCompositorService` Calloop source registry. The Session remains
composition-owned on the same worker as the Seat and the compositor loop.
Runtime shutdown removes the registered source before the owner closes
remaining Session registrations.

The current transition handler acknowledges Disable only while there are no
live session-bound participants: no Input or Display consumer is constructed
and no SessionDevice is opened by this composition slice. This is not the
final quiescence coordinator. The next integration must connect concrete
participant teardown outcomes before any domain opens a SessionDevice.
AURORA Runtime, Input and Display composition remain separate unfinished work.

Source inspection only; no build, test, CI, ISO or hardware validation.
