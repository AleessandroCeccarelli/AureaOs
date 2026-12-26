<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Session Coordinator — Desktop Integration Boundary

**Status:** architecture contract for integrating the future Aurea Session coordinator into the reconstructed desktop. This document defines ownership and integration semantics, not Rust APIs or an implementation. No build, test, CI, ISO or hardware validation was performed or authorized.

## 1. Purpose and decision

The desktop composition root is the only owner of the authoritative Aurea Session coordinator, its single libseat-backed AureaSession instance, its event-source registration and its live participant registrations.

The coordinator is a platform-session integration mechanism. It is not:
- an AURORA Runtime service;
- a Shell subsystem;
- a replacement for the domain policies of Input, Display or Device Lighting;
- a generic event bus or universal lifecycle manager.

The composition root connects these owners without merging their responsibilities.

## 2. Current source facts and blockers

The current source on `main` establishes the following:

- `AureaSession` owns `libseat::Seat` and the registrations for devices opened through it.
- `libseat::Seat` is not `Send` or `Sync`. The current Input access adapter uses same-thread `Rc<RefCell<AureaSession>>` semantics.
- `AureaSession::create_event_source()` can create a Calloop generic readiness source from a duplicated seat FD. The owner must still dispatch the session when that source becomes readable.
- `AureaSession::dispatch()` calls `seat.dispatch(0)`, collects translated events and updates the session's active flag.
- The Disable callback in `AureaSession::open()` now performs bookkeeping only and queues `SessionEvent::Pause`. `dispatch()` marks the session inactive and blocks new opens; `AureaSession::acknowledge_disable()` performs the explicit libseat acknowledgement after the caller has quiesced participants. The composition-owned coordinator that guarantees this ordering is not implemented yet.
- The production desktop manifest does not currently depend on `aurea-session` or `aurea-runtime`; its entry point does not open Aurea Session or construct AuroraRuntime.
- The current Shell creates and owns a dedicated compositor worker. That worker creates and dispatches its compositor on its own thread. However, the current `aurea-compositor` crate is only a reconstruction boundary and exposes no active compositor event loop to host the libseat readiness source. The Shell worker therefore cannot yet be selected as the Aurea Session owner merely because it owns the future compositor thread.

These are current-source observations, not proof of a functioning native desktop composition. The premature callback acknowledgement has been removed at the Session boundary, but the coordinator and participant integration remain absent; therefore end-to-end quiescence-before-acknowledgement is not yet guaranteed.

### Event-loop integration is not yet implementable

The current production path starts a Shell-owned compositor worker, but the compositor crate has not yet restored its native server/event-loop implementation. The worker currently delegates construction and dispatch to the compositor factory; it does not expose a concrete Calloop owner or a registration point for the libseat source.

Consequently, do not add a standalone Calloop loop to `aurea-desktop`, do not move AureaSession to the Shell thread by assumption, and do not introduce a cross-thread session proxy. Those choices would establish competing or speculative event-loop ownership. The next prerequisite is the native compositor event-loop boundary, including the thread that owns dispatch and the mechanism by which composition can register owner-thread sources. Once that boundary exists, the composition root can place AureaSession and its coordinator on that same owner thread without transferring the non-Send Seat.

## 3. Ownership and dependency direction

The future dependency direction is:

```text
Aurea Desktop composition root
  |
  +-- Session coordinator
  |     +-- one AureaSession / libseat Seat
  |     +-- libseat event-source registration
  |     +-- live session participant registrations
  |
  +-- AURORA Runtime
  |     +-- domain-service registration
  |     +-- dependency-ordered start / rollback / stop
  |
  +-- platform event-loop owner
  |     +-- dispatches the session source on the Seat owner thread
  |
  +-- domain consumers
  |     +-- Input owns input policy and libinput teardown
  |     +-- Display owns DRM/KMS policy and teardown
  |     +-- a session-backed peripheral provider owns its own teardown
  |
  +-- Aurea Shell
        +-- presentation and user interaction
        +-- consumes readiness and domain-facing projections
```

The composition root owns assembly and orchestration. It does not absorb domain policy.

The coordinator may invoke a participant's narrow lifecycle boundary, but it does not decide how Input releases libinput, how Display quiesces DRM/KMS, or how a peripheral provider tears down its protocol. Those operations remain owned by the relevant domain.

Dependency direction must remain one-way:
- the coordinator must not depend on Shell;
- Aurea Session must not depend on Input, Display, Shell or AURORA Runtime;
- domain services may depend on a narrow session-access boundary supplied by composition, but must not create another seat;
- Shell consumes service/presentation state and sends user-level requests through its own contracts; it never owns or proxies the raw Seat.

## 4. Owner-thread and event-loop integration

The Seat, AureaSession, and operations that borrow or mutate that session remain on one owner thread. The event loop that dispatches the libseat FD must execute on that same thread.

The final event-loop topology is intentionally unresolved because the compositor is being reconstructed. The current Shell compositor worker must not be assumed to be the permanent owner. The owner may be a future desktop composition loop or another explicitly selected platform loop, but that decision must follow the reconstructed compositor and service threading model.

The required integration semantics are:

1. Establish the owner-thread event loop and coordinator context.
2. Open exactly one AureaSession on that owner thread.
3. Register its libseat FD readiness source with that same event loop.
4. Dispatch the session only in response to source readiness (and perform any required initial dispatch during controlled startup).
5. Keep dispatch non-blocking with respect to unrelated desktop work; do not poll or spin.
6. Process a pending Disable transition before admitting another normal session-bound work batch.
7. Remove the readiness source before destroying the session, on the owner thread.

The event source is only a readiness notification. It does not transfer ownership of the Seat or make the Seat thread-safe. Any duplicated descriptor used by the event-loop source must have a clearly owned lifetime and must not be confused with a session device registration.

No event-loop framework, thread topology, channel, callback type or Rust API is selected by this contract.

## 5. Disable transition integration

The coordinator must implement the semantic sequence defined by documents 18 and 20:

1. The owner event loop reports the libseat source readable.
2. The owner dispatches libseat while holding only the brief session borrow required for dispatch.
3. The libseat callback performs bounded bookkeeping only: mark Disable pending and prevent new session device opens. It must not invoke domain participants or acknowledge Disable prematurely.
4. Dispatch returns and the mutable session borrow is released.
5. The coordinator invokes the currently registered required participants on the owner thread.
6. Each participant stops admission and device I/O, releases duplicated descriptors and closes the session registrations it owns; it returns an explicit Quiesced or Failed result.
7. Only when every required participant reports Quiesced does the coordinator reacquire the session and acknowledge Disable.
8. The coordinator publishes the completed transition to composition clients only after the acknowledgement succeeds.

Participant callbacks must run outside the mutable `RefCell` borrow used for dispatch. This avoids reentrant borrowing when a libinput close path needs to access the same AureaSession.

The coordinator must not wait for work that requires the same blocked owner loop. Participant work is bounded against one verified deadline; a timeout is Failed, not success. If quiescence cannot be proven, fail closed as specified in document 20. Do not claim a graceful pause.

`AureaSession` now separates callback notification from acknowledgement: the callback queues Pause, and `acknowledge_disable()` is called explicitly after dispatch returns. The coordinator still must enforce participant outcomes before calling it. The selected libseat version/backend deadline and forced-revocation behavior must be verified before choosing bounded participant timing.

## 6. Enable and participant recovery

After Enable is dispatched on the owner thread, the coordinator may allow participants to attempt reacquisition. Each participant:
- obtains new access through the same AureaSession authority;
- reopens its own required devices;
- verifies identity, capabilities and operational state;
- publishes its own availability only after verification.

Old duplicated descriptors and old resource generations are never reused. The coordinator does not publish every service as ready from one Enable event.

A participant that cannot recover remains unavailable. A session in Failed state is not automatically reset by Enable; controlled recovery must reconstruct the affected owner state as required by document 20.

## 7. Participant registration boundary

The composition root/coordinator registers only actual consumers that currently own libseat-managed resources and have a complete teardown path.

Registration must occur after:
- the consumer has been constructed;
- session-managed resources have been acquired;
- the consumer can stop new work, quiesce I/O, release descriptor duplicates and close its registrations.

Registration is removed after teardown has completed. Do not register placeholder participants based on a service catalog, crate name or future roadmap entry.

A component that uses only sysfs or another non-libseat resource is not automatically a session participant. A mixed provider participates only for the resources whose access is managed by this AureaSession authority. The participant inventory in document 19 remains authoritative for current evidence and future conditional participation.

## 8. AURORA Runtime and Shell integration

AURORA Runtime retains its technology-neutral `ServiceLifecycle: Send + Sync` contract with `start()` and `stop()`. AureaSession must not be forced into that contract: libseat Seat is owner-thread-bound and is not Send/Sync.

The composition root coordinates the session coordinator around AURORA Runtime startup, rollback and stop. Runtime readiness means only that registered services reached their lifecycle state; it does not imply session readiness, event-loop readiness or desktop readiness.

Shell remains a presentation and interaction consumer. It must not:
- construct or own AureaSession;
- dispatch the libseat FD;
- acknowledge Disable;
- register placeholder session participants;
- become a dependency of the session coordinator.

The composition root may expose service readiness and domain-level state to Shell through an explicitly designed future boundary. The exact projection or command transport remains open until the reconstructed compositor and Shell threading model are known. Do not introduce a global bus or speculative cross-thread channel now.

## 9. Startup, rollback and normal shutdown

Startup follows the ownership constraints in documents 22 and 23:
- establish the owner loop before session-bound consumers can wait on it;
- open one AureaSession and register its source;
- dispatch initial session state;
- construct consumers against that same authority;
- register participants only after teardown is available;
- start AURORA services in dependency order;
- publish each readiness state only after its owner verifies its resources;
- start presentation after its required dependencies are ready.

On startup failure, roll back only resources actually acquired, in reverse dependency order, while preserving the session until its consumers have released their descriptors.

Normal shutdown follows document 24: stop admission and presentation, stop dependent consumers and services, release session-managed descriptors and registrations, remove the libseat source, then destroy AureaSession on its owner thread. Join workers before releasing resources they may still access. The exact ordering among reconstructed compositor, Shell, runtime and platform loop depends on the final ownership graph.

## 10. Decisions deliberately left open

This contract does not select:
- the final event-loop framework, topology or owner module;
- the coordinator's Rust type, traits, callbacks or storage representation;
- the exact Shell readiness/projection interface;
- cross-thread request channels;
- a numeric timeout before verifying the supported libseat/backend contract;
- participant ordering beyond deterministic execution and the shared deadline;
- a generic supervisor, event bus or runtime pause/resume API.

Resolve each decision only when the corresponding concrete owner and consumer are reconstructed. Do not implement speculative interfaces.

## 11. Related contracts

- [Desktop Composition — Session Ownership](17-DESKTOP-COMPOSITION-SESSION-OWNERSHIP.md)
- [Session Disable — Quiescence and Acknowledgement](18-SESSION-DISABLE-QUIESCENCE-ACKNOWLEDGEMENT.md)
- [Session Pause — Participant Inventory](19-SESSION-PAUSE-PARTICIPANT-INVENTORY.md)
- [Session Coordinator — Dispatch and Failure Policy](20-SESSION-COORDINATOR-DISPATCH-AND-FAILURE-POLICY.md)
- [Desktop Composition — Current Ownership Map](21-DESKTOP-COMPOSITION-OWNERSHIP-MAP.md)
- [Desktop Composition — Startup Sequence](22-DESKTOP-COMPOSITION-STARTUP-SEQUENCE.md)
- [Desktop Composition — Startup Failure and Rollback](23-DESKTOP-COMPOSITION-STARTUP-ROLLBACK.md)
- [Desktop Composition — Normal Shutdown](24-DESKTOP-COMPOSITION-NORMAL-SHUTDOWN.md)
- [Aurea Session — Domain Device Access and Resource Ownership](26-SESSION-DOMAIN-DEVICE-ACCESS-OWNERSHIP.md)

No code, API, test, build, CI, ISO or hardware change is authorized by this document.
