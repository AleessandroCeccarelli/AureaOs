<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Desktop Composition — Module Boundaries and Manager Ownership

**Status:** source-layout contract for the desktop composition boundary. The native compositor event loop and the initial Wayland server event-source integration exist. Coordinator APIs and participant storage remain future implementation decisions. No build, test, CI, ISO or hardware validation was performed.

## 1. Purpose

The native desktop needs one explicit composition root without turning that
root into a universal service or hardware manager.

The implementation must remain modular:
- one file has one clear responsibility;
- related files live in a focused domain directory;
- each domain owns its policy, state and resource lifecycle;
- managers coordinate only the responsibilities belonging to their domain;
- the composition root constructs and connects owners but does not absorb
  their internal behavior;
- AURORA Runtime remains the manager of generic service lifecycle and
  dependency ordering.

This document defines the source-ownership shape, not a promise that these
modules already exist.

## 2. Manager ownership rule

There are three distinct levels of coordination.

### 2.1 Desktop composition manager

The composition root is the top-level assembly manager. Its responsibilities
are limited to:
- construct the one authoritative Aurea Session owner;
- construct the owner-thread session coordinator and its event-source
  integration;
- construct domain services and their platform adapters;
- register eligible domain services with AURORA Runtime;
- connect only the dependencies required by the approved ownership graph;
- coordinate startup, readiness, rollback and normal shutdown;
- retain aggregate composition-level failure information.

It does not:
- implement Display, Input, Clipboard, Shell or other domain policy;
- open DRM devices on behalf of Display;
- own libinput or its device descriptors;
- expose raw Seat or device descriptors to Shell;
- replace AURORA Runtime's service registry;
- create a global device registry, generic hardware manager or global event
  bus.

### 2.2 Session coordinator

The session coordinator is a composition-owned platform mechanism, not an
AURORA service and not a domain service. It coordinates the single
AureaSession instance on its owner thread.

Its responsibilities are limited to:
- dispatch session readiness on the selected owner thread;
- track only currently active participants that own session-managed
  resources and have a complete teardown path;
- process Disable outside the mutable session borrow used for dispatch;
- collect explicit participant outcomes;
- acknowledge Disable only after the approved quiescence conditions hold;
- allow Enable recovery attempts without declaring every domain ready;
- preserve failed or uncertain cleanup outcomes for composition reporting.

The participant interface and registration representation remain open. Owner-thread dispatch belongs to `aurea-compositor::event_loop::CompositorEventLoop<T>`; the composition root will attach AureaSession and the coordinator to that loop on the compositor worker thread.

### 2.3 Domain managers

A domain manager is local to its owning service. Examples:
- Display coordinates output identity, topology, modes, policy and its own
  DRM/KMS/graphics resource lifecycle.
- Input coordinates device-neutral input state and its own Linux input
  provider lifecycle.
- Device Lighting coordinates its own endpoint and provider lifecycle.
- AURORA Runtime coordinates service registration, dependency order,
  startup, rollback and stop.

A domain manager never closes another domain's session registration, borrows
another domain's descriptor, or becomes a global registry for unrelated
hardware.

## 3. Proposed composition source layout

The following is a responsibility map for a future composition directory.
Names are descriptive placeholders, not approved Rust API or type names.

```text
components/aurea-desktop/src/
  main.rs
  composition/
    mod.rs
    assembly/
      mod.rs
      construct_services.rs
      inject_dependencies.rs
    lifecycle/
      mod.rs
      startup.rs
      readiness.rs
      rollback.rs
      shutdown.rs
      errors.rs
    session/
      mod.rs
      owner.rs
      coordinator/
        mod.rs
        dispatch.rs
        participant_inventory.rs
        pause.rs
        enable_recovery.rs
        outcomes.rs
```

Responsibilities:

| Module | Single responsibility |
|---|---|
| `composition/mod.rs` | Narrow composition exports; no service policy |
| `assembly/construct_services.rs` | Construct concrete service instances and their adapters |
| `assembly/inject_dependencies.rs` | Connect already-defined dependencies without owning their policy |
| `lifecycle/startup.rs` | Enforce the approved startup order |
| `lifecycle/readiness.rs` | Aggregate required/optional readiness without fabricating service readiness |
| `lifecycle/rollback.rs` | Roll back only resources actually acquired and preserve the original failure |
| `lifecycle/shutdown.rs` | Coordinate reverse-dependency shutdown and owner-reported cleanup outcomes |
| `lifecycle/errors.rs` | Composition-level failure aggregation only |
| `session/owner.rs` | Own the single AureaSession instance and its owner-thread lifetime |
| `session/coordinator/dispatch.rs` | Dispatch session events and separate dispatch from participant callbacks |
| `session/coordinator/participant_inventory.rs` | Represent currently live participants only; no static service catalogue |
| `session/coordinator/pause.rs` | Coordinate Disable quiescence and explicit participant outcomes |
| `session/coordinator/enable_recovery.rs` | Coordinate fresh resource reacquisition after Enable |
| `session/coordinator/outcomes.rs` | Preserve aggregate participant and registration cleanup outcomes |

The compositor event-loop owner is `aurea-compositor::event_loop::CompositorEventLoop<T>`, backed by Calloop 0.14.5. `WaylandCompositorService` assembles this loop with `WaylandServer<WaylandCoreState>`, persistent protocol state and explicit Wayland source tokens. It now exposes `register_source`, `unregister_source` and `registered_source_count` through an opaque runtime-local identity; `source_control()` issues a cloneable owner-thread capability that callbacks can use to unregister other sources during dispatch. The raw `LoopHandle` and `RegistrationToken` remain private, and the control capability cannot cross threads. All remaining domain registrations are removed before Wayland registrations on normal exit, dispatch failure or service drop. The service is created and dispatched on the compositor worker thread. The session owner and coordinator remain composition-owned objects created on the same thread; domain adapters register their own sources through this seam, not through another loop.

## 4. Domain source ownership

The composition directory must not become the home of domain managers.
Domain services remain in their owning crates and use their own modular
subdirectories. A Display implementation may have focused modules for
identity, output inventory, topology, mode policy, DRM access, KMS
presentation, graphics allocation and lifecycle, but their final boundaries
must follow the approved Display resource graph rather than be created
speculatively in the composition crate.

Likewise, Input owns its device and event policy; its Linux adapter owns
libinput and Linux event translation. Shell owns presentation and user
interaction. None of these responsibilities move into the composition root.

A domain may expose one manager to coordinate its own modules. That manager
must remain domain-scoped and must not become a generic hardware manager.

## 5. AURORA Runtime integration

AURORA Runtime remains a separate, technology-neutral service lifecycle
manager:
- domain services implement the existing service lifecycle contract where
  appropriate;
- dependencies are declared between actual services, not inferred from
  source folder names;
- startup order, startup rollback and reverse-order stop remain Runtime-owned;
- the composition root owns the Runtime instance and invokes its lifecycle;
- AureaSession and its owner-thread coordinator are not registered as ordinary
  Runtime services;
- no generic Runtime pause/resume API is added for libseat transitions.

Composition startup and shutdown must coordinate platform resources around
Runtime without duplicating Runtime's service registry or dependency graph.

## 6. Dependency direction

The permitted direction is:

```text
Desktop process entry
        |
        v
Desktop composition root
   |             |
   |             +---- AURORA Runtime
   |
   +---- Session owner / coordinator
   |
   +---- Domain service construction and dependency injection
                 |
       +---------+----------+
       |         |          |
     Display    Input    other domains
       |         |
   Linux DRM   libinput
   / KMS       adapter
```

Rules:
- Aurea Session does not depend on domain services or AURORA Runtime.
- AURORA Runtime does not depend on libseat, Calloop, DRM, Shell or the
  compositor.
- The session coordinator does not own Display or Input policy.
- Display and Input do not depend on each other for device access.
- Shell receives domain-facing state and commands, never raw platform
  descriptors or Seat ownership.
- Platform adapters do not leak backend handles into neutral domain APIs.

## 7. Required implementation order

The following implementation sequence governs the remaining composition work:

1. [Low-level boundary implemented] Preserve the deferred Disable
   acknowledgement in Aurea Session: the libseat callback queues the
   transition, `dispatch()` marks the session inactive/pending, and
   `acknowledge_disable()` is a separate explicit operation. The coordinator
   must collect participant outcomes before calling it. Verify the selected
   libseat backend's deadline and forced-revocation semantics before defining
   bounded timing.
2. [Runtime source-registration seam implemented; worker lifecycle core refactored]
   The Shell worker runner now accepts a runtime-independent owner-thread
   entry closure and supplies only a lifecycle context: readiness publication,
   optional trusted input-method capability handoff, the Shell start gate and
   shutdown observation. The runner owns panic containment and publishes
   Shell shutdown on every entry return path. The current call site still
   adapts the legacy factory and constructor bundle, so Desktop-owned runtime
   construction and legacy field retirement remain pending. Next, expose the
   worker entry boundary to the Desktop composition root and migrate each
   bundle field only after its owning service contract exists. Dispatch Aurea
   Session under a brief mutable borrow, release that borrow, then run
   participant callbacks; this preserves the libinput close reentrancy
   constraint. The composition coordinator itself remains unimplemented.
3. Approve participant outcome and partial-close reporting semantics using
   documents 20 and 27; do not treat a dropped token or removed map entry as
   proof of successful release.
4. Complete the concrete Display/DRM resource graph and descriptor teardown
   contract. Display, not the composition root, owns its DRM/KMS resources.
5. Complete the Wayland protocol foundation on top of the compositor-owned
   event loop: establish core compositor/surface/region objects, then implement
   buffer lifecycle and double-buffered surface commits before adding shell
   roles or presentation. Keep protocol resources at the Wayland adapter
   boundary.
6. After the runtime/factory boundary exposes safe owner-thread source
   registration, construct the single AureaSession and session coordinator
   on the compositor worker thread, then register the existing libseat
   readiness source through that same compositor loop. The Seat never
   crosses threads.
7. Implement participant registration and Disable quiescence outcomes, then
   connect Input and Display teardown through their domain-owned adapters.
8. Complete composition startup, rollback and shutdown one boundary at a time,
   keeping each manager within its domain and using AURORA Runtime only for
   generic service lifecycle.

Do not run build, test, CI, ISO or hardware campaigns during this architecture
reconstruction stage.

## 8. Related contracts

- [Desktop Composition Root and Session Ownership](17-DESKTOP-COMPOSITION-SESSION-OWNERSHIP.md)
- [Session Disable — Quiescence and Acknowledgement](18-SESSION-DISABLE-QUIESCENCE-ACKNOWLEDGEMENT.md)
- [Session Pause — Participant Inventory](19-SESSION-PAUSE-PARTICIPANT-INVENTORY.md)
- [Session Coordinator — Dispatch and Failure Policy](20-SESSION-COORDINATOR-DISPATCH-AND-FAILURE-POLICY.md)
- [Desktop Composition — Current Ownership Map](21-DESKTOP-COMPOSITION-OWNERSHIP-MAP.md)
- [Desktop Composition — Startup Sequence](22-DESKTOP-COMPOSITION-STARTUP-SEQUENCE.md)
- [Desktop Composition — Startup Failure and Rollback](23-DESKTOP-COMPOSITION-STARTUP-ROLLBACK.md)
- [Desktop Composition — Normal Shutdown](24-DESKTOP-COMPOSITION-NORMAL-SHUTDOWN.md)
- [Session Coordinator — Desktop Integration Boundary](25-SESSION-COORDINATOR-DESKTOP-INTEGRATION.md)
- [Aurea Session — Domain Device Access and Resource Ownership](26-SESSION-DOMAIN-DEVICE-ACCESS-OWNERSHIP.md)
- [Aurea Session — Device Release, Revocation and Partial-Failure Contract](27-SESSION-DEVICE-RELEASE-REVOCATION-FAILURE.md)
- [Display — DRM/KMS Resource Ownership and Teardown](29-DISPLAY-DRM-KMS-RESOURCE-OWNERSHIP.md)

No build, test, CI, ISO or hardware validation was performed.


## 9. Runtime-to-composition migration checkpoint — 26 December 2026

`WaylandCompositorService` is present in `aurea-compositor::service` and owns the single Calloop loop, Wayland server and controlled domain-source registry. The Shell worker runner has been refactored to accept a runtime-independent owner-thread entry closure. Its `CompositorWorkerContext` carries only lifecycle synchronization: readiness, start gate and shutdown observation. The unused Shell private input-method-v2 compatibility client and one-shot stream handoff have been retired. The runner contains panics around the complete entry and always publishes Shell shutdown before returning or resuming a panic.

The current Shell call site still adapts the legacy `CompositorFactory` / `CompositorService` path and passes `CompositorCreateInfo`. The Desktop factory still imports `WaylandCompositorFactory` and wallpaper types not exported by the current compositor crate. These remain source-backed integration gaps, not permission to add placeholders or another all-purpose bundle.

The previous private input-method endpoint prerequisite no longer blocks composition because its unused Shell compatibility client and one-shot handoff have been retired. Desktop runtime migration remains blocked on the concrete compositor factory/runtime seam and the remaining `CompositorCreateInfo` domain dependencies. Preserve domain contracts; do not move Session or Display policy into `aurea-compositor`.


## 10. Compositor worker migration contract

The detailed source-backed seam, ownership matrix and migration sequence are specified in [Compositor Worker — Migration Boundary](26-COMPOSITOR-WORKER-MIGRATION-CONTRACT.md). The runtime source-registration seam and Shell worker lifecycle core are implemented. The private input-method handoff has been retired. The legacy `CompositorFactory` / `CompositorService` adapter and remaining `CompositorCreateInfo` fields stay transitional until their concrete domain owners and consumers are integrated.
\n## 11. Worker readiness capability after compatibility retirement — 27 December 2026\n\n`CompositorWorkerContext` now exposes readiness publication without an optional trusted input-method stream. This matches the verified usage audit: the old Shell client had no production insertion caller, and its availability projection had no production reader. The private protocol endpoint is not a prerequisite for the composition root.\n\nThe remaining work is still owner-thread composition: resolve the concrete Desktop factory/runtime seam, assign each remaining constructor-bundle dependency to its domain owner, and only then attach the Session coordinator and eligible Input/Display source participants. No second event loop or generic constructor bundle is permitted.


## 11. Composition prerequisite update — 27 December 2026

The old private input-method-v2 compatibility client was removed after a production-use audit and no longer blocks Desktop composition. Source inspection confirms the Desktop factory still references `WaylandCompositorFactory`, `WallpaperAsset` and `WallpaperFitMode`, none of which are exported or defined in the current `aurea-compositor` crate. The native `WaylandCompositorService` is a transport/runtime foundation only and must not be presented as a complete compositor with rendering, window policy, Input or Display integration.

The next implementation decision is the Desktop-to-Shell worker entry contract: the runtime must be constructed on the worker thread, its actual bound socket identity must be published before Shell startup proceeds, and no Calloop handle or domain-owned device object may cross the thread boundary. Do not guess a socket name or set process-global display state from a partially initialized service.


## 12. Desktop-owned worker entry — 27 December 2026

The Desktop process now supplies its concrete runtime entry through Shell's
`run_with_compositor_entry` boundary. Shell creates the worker context and
retains ownership of readiness/start synchronization and shutdown/join. The
Desktop entry constructs `WaylandCompositorService` on that worker, publishes
the socket identity returned by the bound server, waits for the start gate and
dispatches the same runtime. No Calloop handle, source token, Session, or
device descriptor crosses the thread boundary.

The existing `CompositorCreateInfo` remains a transitional lifetime bundle
only. Its fields are not evidence of native consumers. The Desktop factory
adapter and unsupported compositor wallpaper imports have been retired; the
wallpaper preference store remains separate and is not yet consumed by the
transport-only runtime.

The Session owner and readiness source are now composed on this worker. The
current transition coordinator handles only the explicitly empty participant
inventory: no Input/Display consumer is constructed and no SessionDevice is
opened. Do not add a session-bound consumer until its concrete quiescence,
descriptor-release and partial-failure path is registered with the coordinator.


## 13. Session owner and source module — implemented, 27 December 2026

The composition tree now contains a focused `session/` area:

- `session/owner.rs` owns one `AureaSession`, creates its Calloop readiness
  source and registers it with the existing Wayland runtime.
- `session/coordinator/dispatch.rs` owns the transition-dispatch boundary.
  It releases the mutable Session borrow before handling Pause and Activate.
- `worker_entry.rs` constructs the owner after Shell's start gate and closes
  Session registrations only after `WaylandCompositorService::run_until()`
  has removed the source callback and its duplicated readiness descriptor.

The current Pause coordinator acknowledges only with an empty live participant
inventory. This is safe only while Desktop constructs no Input or Display
consumer and opens no SessionDevice. The next coordinator expansion must
introduce concrete participant outcomes before either domain can acquire
session-managed resources. No generic participant framework or second event
loop is introduced by this slice.

Source inspection only; no build, test, CI, ISO or hardware validation.
