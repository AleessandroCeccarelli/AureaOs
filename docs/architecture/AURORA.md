<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AURORA — AureaOS Operating Architecture

**AURORA** means **AureaOS Unified Runtime & Orchestration Architecture**.

AURORA is the operating model of the AureaOS platform: how the system is
assembled, started, supervised, connected to hardware, and exposed to the
desktop and applications. It is not one daemon, one manager, or one giant
framework. It is a set of independently owned services governed by shared
contracts and a predictable runtime workflow.

- **Status:** approved architectural direction; implementation is incremental.
- **Scope:** system-wide runtime, services, APIs, adapters, lifecycle and
  engineering rules.
- **Current platform baseline:** Fedora Linux 45, x86_64, Rust and a
  Wayland-only desktop.
- **Authority:** domain documents define detailed behavior; source code and
  tests define what is implemented today.

## The idea in one sentence

**AURORA turns platform capabilities into AureaOS-owned services, coordinates
those services through explicit contracts, and makes their functionality
available consistently to the desktop and applications.**

## How AURORA works

AURORA is organized into six cooperating layers:

1. **Platform foundation** — kernel, drivers, firmware, graphics stack,
   device discovery, system services and established Linux interfaces.
2. **Platform adapters** — small boundary components that acquire external
   resources and translate hardware/platform events into AureaOS types.
3. **AURORA runtime** — registers domain services, resolves service
   dependencies, starts and stops services, and reports service lifecycle
   outcomes. The desktop composition root retains ownership of the platform
   session, its event source and owner-thread coordination.
4. **AURORA domain services** — own system capabilities, state, policies,
   validation and lifecycle for their domain.
5. **Public AureaOS APIs** — expose stable, documented contracts to other
   services, the Shell and authorized applications.
6. **Desktop and applications** — present the experience and request system
   capabilities through the appropriate contracts.

These are dependency boundaries, not necessarily separate processes. A
service may run in-process where appropriate. A process boundary is introduced
only when isolation, privilege, reliability or deployment requirements justify
it.

## The operating workflow

1. Platform bootstrap establishes the minimum system environment.
2. AURORA composition registers services and their dependencies.
3. Required adapters acquire platform resources and report capabilities.
4. Domain services initialize state and publish readiness.
5. The runtime exposes only services whose prerequisites are satisfied.
6. Events and requests travel through typed contracts to the owning service.
7. The service validates identity, authority, state and capability before acting.
8. Results and state changes are published to subscribers.
9. Shutdown stops new work, cancels tasks and stops domain services in reverse
   dependency order. The desktop composition root then releases platform
   session and event-loop resources after their consumers have quiesced.

A service is not ready merely because its constructor returned. Readiness means
its required dependencies and resources are available and it can honor its
public contract.

## Service ownership

AURORA follows one rule: **one domain, one authoritative owner**.

A service owns its domain state and policy. Other components may request an
operation or subscribe to state changes, but must not maintain competing copies
of that authority.

Examples:
- **AURORA Input** — keyboard, pointer, touch, tablet, device identity,
  capabilities, settings and input policy.
- **AURORA Display** — output identity, geometry, transforms, topology and
  display policy.
- **AURORA Clipboard** — system selection ownership and data-transfer behavior.
- **AURORA Notifications** — notification identity, policy, expiry and history.
- **AURORA Power** — authorized power actions and power policy.
- **AURORA Text** — shared text capabilities and insertion services.
- **AURORA Color** — color profiles and color-management policy.
- **AURORA Capture** — capture requests, sessions and frame-delivery contracts.

See [Service Catalog](AURORA/02-SERVICE-CATALOG.md).

## APIs are the product boundary

The public API is not an afterthought or a wrapper added to make current code
compile. It defines service identity, operations, events, errors, capabilities
and lifecycle semantics.

The current `Aurea-APIs/aurea-desktop-api` is the transitional home
for many evolving desktop contracts, not the final universal API package.
The target is a small shared foundation plus focused domain API packages,
with implementations in their owning service crates and platform-specific
code in adapters. A consumer should use a service without importing its
private implementation or knowing which hardware provider supplies it.

The existing contracts and their real consumers must be inventoried and
assigned to one authoritative owner before extraction. No mechanical crate
split or duplicate API definitions are permitted.

See [Contracts and Events](AURORA/03-CONTRACTS-AND-EVENTS.md) and the
[source-backed Shared API Inventory](AURORA/09-SHARED-API-INVENTORY.md).

## Modular engineering rules

- One service owns one coherent domain.
- One file has one clear responsibility.
- Managers coordinate; they do not absorb every implementation detail.
- Public contracts are technology-neutral and documented before consumers
  depend on them.
- Hardware identity, protocol identity and application identity are distinct.
- Adapters translate; they do not own product policy.
- No service depends on the desktop compositor merely to exist or be usable.
- No generic abstraction is added without a real consumer and a clear contract.
- No parallel implementation of mature kernel drivers or platform services.
- Every behavior has explicit failure, cancellation and cleanup semantics.
- Tests evolve with the contract; unverified behavior is never described as
  complete.

## Platform and backend responsibilities

AURORA is AureaOS's backend architecture: it owns orchestration and domain
logic above platform interfaces, while the platform foundation provides
maintained drivers, firmware and low-level mechanisms.

Adapters connect to those mechanisms through documented interfaces. They
translate discovery, input, display, graphics, session and other platform
events into AureaOS contracts. Domain services decide what those events mean
for the operating system.

This prevents AureaOS from becoming a thin skin over external implementation
details and prevents it from needlessly rewriting the Linux kernel or mature
hardware infrastructure.

See [Platform Adapters](AURORA/04-PLATFORM-ADAPTERS.md).

## Lifecycle, reliability and security

The runtime makes service startup order, readiness, shutdown and lifecycle
failure propagation explicit. Platform session ownership and owner-thread
resource coordination remain with the desktop composition root. Services
fail independently where possible and never publish false readiness or stale
state.

Privileged operations are authorized at the owning service boundary. A user
interface hiding a control is not a security mechanism. Resources are acquired
with explicit ownership, bounded in lifetime, and released or revoked on
disconnect and shutdown.

See [Lifecycle and Reliability](AURORA/05-LIFECYCLE-AND-RELIABILITY.md) and
[Security and Resource Ownership](AURORA/06-SECURITY-AND-RESOURCES.md).

## What AURORA is not

- Not a monolithic system daemon.
- Not a second kernel or driver stack.
- Not a universal event bus through which every operation must pass.
- Not a requirement to split every module into its own process or crate.
- Not a collection of temporary wrappers around external APIs.
- Not a claim that every planned service is already implemented.

## Implementation truth

The architecture is approved, but implementation is incremental. Existing service crates and public API modules are the starting point. The
first runtime core now exists in aurea-runtime: dependency validation,
deterministic startup order, readiness states, partial-start rollback and
reverse-order shutdown. Integration with the live desktop composition root,
health supervision and restart policy remain future work.
The source tree, tests and recorded hardware evidence remain the authority for
completion status. The display backend is undergoing an incremental native migration. AureaOS
session ownership, udev discovery, DRM identity, KMS resource inspection,
atomic request construction and page-flip primitives exist, but the live
The compositor crate is currently empty. No device, surface, presenter or GLES integration is active in that crate.
The former compositor implementation has been removed. The native
backend is not complete; see [Platform Adapters](AURORA/04-PLATFORM-ADAPTERS.md),
[Core Services and Interoperability](AURORA/08-CORE-SERVICES-AND-INTEROPERABILITY.md)
and the [Implementation Roadmap](AURORA/07-IMPLEMENTATION-ROADMAP.md).

## AURORA documents

- [Runtime Workflow](AURORA/01-RUNTIME-WORKFLOW.md)
- [Service Catalog](AURORA/02-SERVICE-CATALOG.md)
- [Contracts and Events](AURORA/03-CONTRACTS-AND-EVENTS.md)
- [Platform Adapters](AURORA/04-PLATFORM-ADAPTERS.md)
- [Lifecycle and Reliability](AURORA/05-LIFECYCLE-AND-RELIABILITY.md)
- [Security and Resource Ownership](AURORA/06-SECURITY-AND-RESOURCES.md)
- [Implementation Roadmap](AURORA/07-IMPLEMENTATION-ROADMAP.md)
- [Core Services and Interoperability](AURORA/08-CORE-SERVICES-AND-INTEROPERABILITY.md)
- [Desktop Composition — Module Boundaries and Manager Ownership](AURORA/28-DESKTOP-COMPOSITION-MODULE-BOUNDARIES.md)
- [Display — DRM/KMS Resource Ownership and Teardown](AURORA/29-DISPLAY-DRM-KMS-RESOURCE-OWNERSHIP.md)
- [GPU Platform Integration and Compatibility](AURORA/31-GPU-PLATFORM-INTEGRATION-AND-COMPATIBILITY.md)
