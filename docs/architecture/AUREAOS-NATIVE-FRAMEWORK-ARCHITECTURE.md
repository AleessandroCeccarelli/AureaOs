<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Native Framework Architecture

- Status: approved architectural direction; foundational runtime implementation is incremental and not yet complete.
- Scope: system-wide architecture and engineering rules for the AureaOS-owned framework.
- Platform baseline: Fedora Linux 45, Rust, Linux kernel, Wayland-only desktop, no X11/XWayland.
- Relationship: this document governs framework-wide boundaries. Domain documents define the detailed contracts for Input, Video, compositor, session, security and other services.

## 1. Architectural decision

AureaOS is building and will own its own native system framework. The goal is not to replace one Smithay component at a time with isolated wrappers. The goal is a coherent, modular framework whose domain services, lifecycle, resource ownership, contracts, policies and integration boundaries are designed together.

Smithay is transitional implementation infrastructure in the current compositor. It is not the framework architecture and must not define AureaOS public contracts, service state or long-term ownership. It will be removed only after every responsibility in its current path has a verified AureaOS-owned replacement.

Wayland remains a required interoperability standard for the desktop and applications. AureaOS will own its compositor and Wayland server implementation/integration. This decision does not mean rewriting the Wayland specification, Linux kernel, hardware drivers or maintained system libraries.

The framework must be designed for future domains from the beginning, while delivered incrementally. Input is the first active migration domain, not a special one-off backend.

## 1.1 Product sovereignty and replaceable distribution

The Fedora 45 baseline in this document describes the current development and Roma 1.0 deployment target; it is not a permanent product-architecture dependency. The long-term product target is a replaceable Linux distribution profile. AureaOS owns product contracts, domain state and policy, service orchestration, first-party application APIs, desktop behavior, update/recovery policy and provider selection. A distribution supplies a compatible deployment of kernel, native libraries, boot chain, package artifacts and platform services.

This does not mean AureaOS is independent of Linux kernel interfaces, hardware drivers, firmware or open standards. Those are explicit platform contracts, not Fedora-specific product dependencies. Replaceability must be demonstrated by a separately qualified deployment profile; it must not be inferred from neutral Rust types alone.

All first-party application operations and user-facing system actions must pass through the owning AureaOS domain service and its authorization boundary. External interoperability remains supported through documented standards such as Wayland and service-specific protocols. AureaOS does not need to route every kernel operation through one global daemon or replace the kernel scheduler, systemd, D-Bus or mature infrastructure merely to own product behavior.

The complete provider/domain inventory, replaceability contract and migration gates are maintained in [AureaOS Framework Ownership Map](AUREAOS-FRAMEWORK-OWNERSHIP-MAP.md), section 10.

## 2. System boundary and layers

The architecture separates platform substrate, AureaOS framework infrastructure, domain services, desktop composition and applications.

### Layer 0 — Linux platform substrate

Fedora and Linux provide the maintained mechanisms AureaOS builds upon:
- kernel, drivers, firmware, HID, evdev and device nodes;
- udev and libinput;
- libseat/logind and system session primitives;
- DRM/KMS, GBM, EGL, Mesa and GPU drivers;
- PipeWire, systemd, D-Bus, NetworkManager and other selected system services;
- filesystem, process, memory, scheduling, security and networking primitives.

AureaOS uses these through documented APIs and protocols. It does not duplicate their responsibilities or claim to own vendor drivers.

### Layer 1 — Native AureaOS platform adapters

Adapters translate external mechanisms into stable AureaOS contracts. Examples include Linux input, device discovery, session/device access, display/DRM, graphics allocation/presentation, audio/media, storage and system-service adapters.

An adapter:
- owns the mechanics of one external interface;
- translates external identifiers, events, errors and capabilities into AureaOS types;
- handles resource acquisition, release and platform-specific recovery;
- does not own domain policy or duplicate the domain manager;
- does not leak external framework types into public AureaOS APIs.

Adapters are replaceable at their boundary. Linux is the initial supported substrate; abstraction does not imply that another operating system or backend is already supported.

### Layer 2 — AureaOS framework core

The framework core supplies shared infrastructure required by multiple domains. It is not a universal manager that owns every device or feature.

Its responsibilities are deliberately separated:
- **Runtime composition:** deterministic startup, dependency ordering, readiness, shutdown and failure propagation.
- **Service lifecycle:** common lifecycle vocabulary and supervision hooks; each service retains its own state and policy.
- **Contracts and type system:** stable identifiers, typed requests/events/results, capability descriptions and versioned boundaries.
- **Event delivery:** typed asynchronous event channels with ordering scope, bounded queues, backpressure, cancellation and subscriber lifecycle.
- **Resource ownership:** explicit acquisition, ownership transfer, scoped handles, cleanup and revocation for file descriptors, device handles, buffers and session resources.
- **Task execution:** bounded worker execution for blocking/non-real-time work; no unbounded task spawning and no blocking in input, rendering or protocol-critical paths.
- **Configuration and persistence:** shared mechanisms for validated settings, atomic updates, migration and provenance; domain services own their schemas and meaning.
- **Authorization and capability policy:** central policy/broker infrastructure where appropriate; domain services remain authoritative for validating and executing their own operations.
- **Diagnostics:** structured tracing, health/readiness, metrics and failure context without exposing sensitive payloads.
- **IPC boundary:** explicit, authenticated, versioned interfaces for components that genuinely require process isolation or multi-client access.

Each item is a focused module with a single responsibility. A core module must not become a catch-all service or absorb domain-specific state.

### Layer 3 — AureaOS domain services

Each domain owns its authoritative state, manager, policy, lifecycle and public contract. Initial and future domains include:
- Input and device interaction;
- Video, display and output management;
- session and seat coordination;
- compositor, Wayland server and surface/window lifecycle;
- rendering and presentation;
- clipboard and data transfer;
- notifications and OSD;
- color management;
- capture;
- audio/media integration;
- power, connectivity, storage, security and other system capabilities.

A domain may contain several specialized managers, but it has one clear coordinating manager at its boundary. No global manager duplicates or centrally mutates every domain's state.

### Layer 4 — Desktop composition and user experience

The desktop composition root wires the required services for a user session. The compositor owns surface/protocol routing and scene presentation; the Shell owns user-facing desktop policy and presentation; Human Interfaces owns shared UI primitives and design/accessibility rules.

Applications consume documented APIs. They do not reach into backend internals or acquire privileged device resources directly.

## 3. Ownership and manager rules

1. One authoritative owner for each state machine, device, resource and policy.
2. One coordinating manager per domain boundary; specialized managers own focused subdomains.
3. Managers coordinate collaborators; they do not become giant files or universal god objects.
4. One file has one concrete responsibility. Files and folders are named for the domain they own, not generic names such as `misc`, `common2` or `helpers`.
5. Shared infrastructure is introduced only when at least two real consumers need the same semantics.
6. No duplicate inventory, device handle, session state, profile store or event history across layers.
7. No public contract exposes Smithay, a specific renderer, libinput wrapper types, Calloop types or other implementation details.
8. No domain service reaches into another domain's private state. Interaction occurs through typed contracts or an explicitly owned adapter.
9. Resource handles are not copied as if they were plain data. Ownership, borrowing, lifetime, revocation and cleanup are explicit.
10. A domain can be disabled or unavailable without forcing unrelated domains to fail, except where a declared hard dependency requires it.

## 4. Runtime and process model

The first implementation may compose multiple services in one process when this provides a simpler and safer lifecycle. A crate boundary is not automatically a process boundary, and a process boundary is not automatically required for every service.

A service should become a separate process only when there is a concrete reason, such as:
- privilege separation or a distinct security domain;
- independent restart/failure containment;
- a real multi-client interface;
- independent lifecycle or resource ownership;
- measurable isolation, reliability or deployment benefit.

The runtime composition root owns startup ordering and shutdown coordination, not domain state. Services declare dependencies and readiness. Startup failure must unwind acquired resources in reverse dependency order. Shutdown is explicit, bounded and idempotent where possible. Optional services report degraded/unavailable state rather than preventing basic desktop operation.

Do not introduce a custom service manager, scheduler, IPC protocol or event bus merely to look like an operating system. Reuse systemd, D-Bus, kernel scheduling and maintained infrastructure when they are the correct substrate; build Aurea-owned coordination only for semantics that belong to AureaOS.

## 5. Contracts, events and compatibility

- Public APIs use AureaOS-owned types and explicit units, coordinate spaces, timestamps and identifier scope.
- Distinguish stable physical identity, runtime instance identity and session-scoped handles.
- Events describe facts that occurred; commands express requested operations; queries read authoritative state. Do not conflate them.
- Commands return typed acceptance/results and asynchronous completion where required.
- Event streams define ordering guarantees, bounded capacity, overflow policy, cancellation and subscriber teardown.
- Device/backend capability is reported from observed support. Never infer that a feature works merely because a model/profile requests it.
- Errors preserve actionable context and distinguish unsupported, unavailable, permission-denied, transient, invalid-state and hardware failures.
- Version public and IPC contracts deliberately. Additive changes are preferred; incompatible changes require explicit migration.
- Never put synchronous blocking work in the input, rendering, frame-presentation or Wayland dispatch critical path.

## 6. Resource and session lifecycle

Device access, file descriptors, DRM objects, libinput contexts, buffers, protocol resources and session grants must have explicit owners.

Every adapter must define:
- acquisition conditions and required authorization;
- active, paused, revoked, disconnected and failed states as applicable;
- who closes/releases each resource;
- what happens to in-flight work on pause, hotplug, cancellation or shutdown;
- how stale events and stale handles are rejected;
- what state is retained versus rediscovered after resume;
- how partial initialization is rolled back.

Session transitions are framework-wide lifecycle events, but each domain performs its own resource-specific pause/resume behavior. A central session coordinator does not reach into device internals to configure them.

## 7. Security and trust boundaries

- Least privilege by default; device and privileged operations are mediated by the appropriate platform adapter and policy owner.
- Authenticate IPC peers using operating-system identity and security policy, not caller-supplied names or embedded static secrets.
- Recheck authorization when executing a protected operation; revocation must affect active work where applicable.
- Treat hardware metadata, external device reports, application input and provider output as untrusted.
- Fail closed when identity, authorization or capability is uncertain.
- Keep secrets out of logs, diagnostics, event payloads and ordinary configuration.
- UI confirmation is not a substitute for service-side authorization.

## 8. Reliability, performance and observability

The framework must support bounded resource use and graceful degradation:
- bounded queues and worker pools;
- cancellation and backpressure for long-running work;
- explicit timeouts for external operations;
- no unbounded event history or hidden retry loops;
- deterministic teardown and recovery;
- structured logs, trace spans and service health state;
- clear distinction between service unavailable, hardware unsupported and transient failure.

Real-time-sensitive paths must remain small and predictable. Input collection, frame scheduling and protocol dispatch must not wait on disk, network, AI, indexing or unbounded application work.

## 9. Extensibility without premature abstraction

New domains follow the same architecture but do not require a speculative universal plugin system. Introduce extension points only when a real second implementation or consumer proves the need.

The framework must support future expansion in:
- additional input device families and vendor capabilities;
- multiple display/GPU devices and output topologies;
- alternate rendering/presentation implementations where explicitly supported;
- service restart and recovery;
- per-user and system-scoped services;
- permissions, audit and policy evolution;
- application-facing APIs and versioned IPC;
- accessibility and assistive input;
- diagnostics and recovery environments.

Do not promise cross-platform support, hot-swappable arbitrary backends or binary ABI stability until implemented and validated.

## 10. Migration strategy

Migration is incremental, but architecture is system-wide:
1. Establish and approve this framework-wide ownership and contract model.
2. Audit existing crates and services against it; preserve working domain logic and managers.
3. Implement the smallest shared core primitives required by the first real consumers, not a speculative framework skeleton.
4. Migrate Input as the first complete vertical slice: native Linux adapter, neutral contracts, lifecycle/resource handling, domain manager and compositor handoff.
5. Apply the same boundaries to Video and session/device resources.
6. Build AureaOS-owned compositor and Wayland server responsibilities on the established contracts.
7. Migrate remaining services as their implementation requires the shared infrastructure.
8. Remove Smithay only after all of its responsibilities have been replaced and end-to-end behavior is verified.

A vertical slice is complete only when its full path works, including error handling, teardown, recovery and integration. A collection of empty modules or type declarations is not a completed framework.

## 11. Current implementation boundary

This document describes the approved target architecture. It does not claim that a general framework runtime, service supervisor, universal resource manager, native Input backend, native Video backend or native Wayland server is already implemented.

Current source remains authoritative for implementation status. Smithay is still present in the compositor and remains a transitional dependency. Existing hardware-neutral Input managers and contracts are to be preserved and integrated into the framework rather than recreated.

## 12. Non-goals

- Rewriting the Linux kernel, drivers, firmware, libinput, udev, libseat, Mesa, EGL, GBM or DRM/KMS.
- Replacing Wayland with a proprietary application protocol.
- Building a second systemd, D-Bus, scheduler, device manager or GPU driver stack.
- One monolithic AureaOS manager or one privileged daemon containing all services.
- Premature microservices or process-per-crate architecture.
- Empty abstraction layers, speculative plugin systems or generic frameworks without real consumers.
- Removing Smithay before its current responsibilities are replaced and verified.
