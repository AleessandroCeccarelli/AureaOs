<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AURORA Contracts and Events

## Status and authority

This document defines the target contract architecture for AureaOS services.
It is an architecture decision, not a claim that the target package layout or
all contracts are already implemented.

AURORA is the authoritative operating architecture. This document governs
shared API design; domain documents govern the detailed semantics of their
own service. Current source determines implementation status.

## Contract layers

Public contracts are organized into three layers. They are dependency
boundaries, not a requirement to create a crate for every module.

### 1. Foundation contracts

A small technology-neutral foundation contains only concepts genuinely
shared by multiple domains:

- stable service and contract identity;
- runtime entity identity primitives where semantics are identical;
- API and contract version descriptors;
- typed common error metadata, without flattening domain errors;
- request correlation and cancellation identity;
- principal/authorization context references, without secret material;
- event envelope metadata such as producer, generation and sequence;
- capability descriptors and readiness vocabulary where semantics are common.

Foundation contracts must remain small. They must not contain window, input,
display, notification, clipboard or other domain policy. A type belongs here
only when multiple independent domains need the same meaning and lifecycle.

### 2. Domain contracts

Each domain owns its public request, query, result, event, capability and
configuration types. Target package naming follows the domain, for example
`aurea-windowing-api`, `aurea-input-api` and `aurea-display-api`, backed
by a small shared foundation API.

A domain contract crate:

- describes what the service promises, not how it performs the operation;
- has no dependency on the service implementation crate;
- does not import another domain's private implementation;
- depends only on the foundation and narrowly required public contracts;
- contains no Linux, DRM, GBM, EGL, libinput, Wayland-resource, D-Bus
  connection or renderer handle types;
- defines the compatibility and lifecycle semantics of its own data.

Not every existing domain needs a new crate immediately. The current
`aurea-desktop-api` is a transitional shared-contract container. Its modules
must be inventoried and assigned to their true owners before any extraction.
Move contracts by coherent domain and real consumer boundary, not by file
count or mechanical splitting. Do not create duplicate public types during
migration.

### 3. Transport bindings

A transport binding maps a domain contract to a specific communication
mechanism. It is not the domain contract itself.

- In-process consumers use typed Rust interfaces and bounded channels.
- D-Bus bindings expose versioned system/desktop service interfaces where
  discovery, activation and request/reply semantics fit.
- Wayland protocol bindings own client-facing surface and input interactions.
- PipeWire carries negotiated audio/video streams and media buffers.
- Portal interfaces mediate user-authorized desktop capabilities.
- Other transports require a documented need and an explicit architecture
  decision.

A transport binding may define serialization and wire compatibility, but it
must not become the owner of domain state or policy. Changing a transport
must not require redesigning the domain model.

## Dependency direction

The permitted direction is:

```text
Application / Shell / Coordinator
              |
              v
       Domain API contract
              |
              v
       Foundation API

Domain service implementation ---> its own domain API
Platform adapter ----------------> owning service / narrow provider API
Transport binding ---------------> domain API + transport implementation

Forbidden:
Domain API ---> domain implementation
Domain service A ---> private implementation of service B
Two domain services ---> each other
Platform handle ---> shared public contract
```

A service may consume another service's public contract when a real
dependency exists. It must not reach through that contract to private state.
Circular service dependencies are rejected at architecture review, not
hidden behind a global manager.

## Contract shape

A public domain contract defines, as applicable:

1. **Identity** — the scope, stability, authority and lifetime of every ID.
2. **Commands** — requested state changes, with explicit preconditions.
3. **Queries** — read-only snapshots and reconciliation operations.
4. **Events** — facts that have already happened, emitted by the sole owner.
5. **Results** — typed success values and domain-specific failure details.
6. **Capabilities** — supported operations and relevant limits, not guesses.
7. **Lifecycle** — readiness, unavailability, cancellation and shutdown behavior.
8. **Authorization** — required authority and the principal on whose behalf
   the operation is performed.
9. **Ordering** — sequence/generation scope and stale-message behavior.
10. **Compatibility** — evolution rules for source and wire consumers.

Commands, queries and events are distinct. Do not use a generic command enum
or universal message envelope to route every operation through one global bus.
Use a shared envelope only for metadata that truly has the same semantics.

## Identity and generations

Different identity domains must remain distinct:

- physical hardware identity;
- a service's runtime instance identity;
- a domain entity identity (such as a window or notification);
- a protocol-resource identity;
- an application/publisher identity;
- a persistent user-facing identity.

Never substitute one for another merely because their current representation
is an integer or string.

Runtime identities are not persistent identifiers. When a device, client,
service instance or resource is removed and recreated, a new generation
invalidates messages from the previous lifetime. IDs must not be reused while
stale events or references can still be observed.

Persistent identifiers require an explicit stability scope, privacy review
and migration policy. Do not expose hardware serials as public identity by
default.

## Event delivery and reconciliation

Every event stream documents:

- its authoritative producer;
- entity identity and generation;
- ordering scope and sequence behavior;
- whether delivery is best-effort or requires acknowledgement;
- queue bounds, overflow and backpressure behavior;
- cancellation and subscriber teardown;
- how a consumer obtains a fresh snapshot after disconnect or event loss.

Events report committed facts, not intentions. A command result is not
silently treated as an event. Consumers maintain read-only projections and
reconcile them with the owning service after reconnect or detected sequence
gaps.

High-frequency input, frame scheduling and media data must use bounded,
latency-appropriate paths. They must not be forced through a global unbounded
event queue or a high-latency general-purpose transport.

## Errors and cancellation

Errors are classified at the owning domain boundary. Shared error metadata
may identify category, retryability and correlation, but domain-specific
causes remain typed and actionable.

Every operation that can wait, allocate, transfer data or outlive its caller
defines timeout and cancellation behavior. Cancellation must release owned
resources exactly once and must not leave a half-committed public state.
A transport disconnect is not proof that an operation did not happen; APIs
must define how callers discover the final state.

## Versioning and long-term compatibility

AureaOS distinguishes source-package compatibility from serialized wire
compatibility.

- Rust API crates use explicit package versions and deliberate semantic
  versioning once they are published to independent consumers. Internal
  workspace changes may be coordinated in one repository commit, but still
  require documented migration when semantics change.
- Cross-process interfaces have an explicit interface/version identity
  independent of Rust crate versions.
- Persistent configuration and stored records have schema versions owned by
  the service that writes them. Schema migration is explicit, bounded and
  recoverable.
- Event and request payload evolution must define how older and newer
  consumers behave. Unknown optional fields/capabilities may be ignored only
  where the contract explicitly permits it; unknown required semantics fail
  safely.
- Breaking changes require an impact inventory, migration plan, consumer
  updates and removal of obsolete paths. Do not keep indefinite compatibility
  wrappers or duplicate authorities.
- Do not promise a stable Rust ABI. The stable boundary is the documented
  source contract within its version policy and, where applicable, the
  separately versioned wire contract.

Do not add speculative version negotiation to every in-process call. Negotiate
at independently deployed or serialized boundaries where versions can
actually differ.

## Configuration and persistence contracts

A service owns the schema, validation, defaults, persistence and migration of
its durable settings. Other components request changes through its public
contract; they do not edit its files or databases.

Shared configuration infrastructure may provide atomic storage, schema
metadata and migration primitives. It must not define every service's
settings schema or make the runtime the owner of domain preferences.

Secrets, credentials, private clipboard contents and authorization grants
must not be copied into generic configuration or diagnostic envelopes.

## Security and authority

A public ID or API handle is not proof of permission. Protected operations
are authorized by the owning service at the point of use. Cross-process
requests preserve the authenticated caller/principal and any explicit
delegation context. Grants are scoped, revocable and auditable.

Contracts never carry secret values unless the operation explicitly requires
them and the security design has approved that transfer. Logs and events use
redacted metadata.

## Package and source organization target

The target organization is domain-first, with one responsibility per file:

```text
Aurea-APIs/
  aurea-core-api/
    src/
      identity/
      version/
      lifecycle/
      errors/
      events/
      capabilities/
      authorization/
  aurea-windowing-api/
    src/
      identity/
      commands/
      queries/
      events/
      geometry/
      workspace/
  aurea-input-api/
    src/
      device/
      keyboard/
      pointer/
      touch/
      tablet/
      events/
  aurea-display-api/
    src/
      identity/
      topology/
      modes/
      configuration/
      events/
  ...one focused API package per approved domain

Aurea-Platform/
  aurea-windowing/
    src/
      identity/
      lifecycle/
      focus/
      stacking/
      geometry/
      workspace/
      manager/
  ...one focused implementation per service domain
```

This is a target pattern, not an instruction to create all directories or
crates now. A folder is introduced when it contains a coherent responsibility.
A file is split when its logic has an independent reason to change, test or
own state. Managers coordinate meaningful groups of operations; they are not
created mechanically for every file. Avoid empty modules, wrapper-only
layers, catch-all managers and crate proliferation without independent
consumers or lifecycle.

## Migration policy for the current repository

1. Inventory every public type and its actual consumers.
2. Assign one authoritative domain owner to each contract.
3. Identify truly shared foundation types; keep domain-specific types out.
4. Map source dependencies and transport usage before moving any item.
5. Approve the target package boundary and migration order.
6. Extract one complete domain at a time, updating all consumers in the same
   controlled migration.
7. Remove the old definition only after all consumers use the new owner.
8. Record source compatibility, wire compatibility and persistence impact.
9. Do not run builds, tests, CI, ISO creation or hardware campaigns during
   architecture reconstruction. Validation remains a later explicitly
   authorized phase.

## Current implementation boundary

The repository currently contains a broad `aurea-desktop-api` crate with
contracts for multiple domains and separate API/adapter crates for selected
capabilities. This is the present source layout, not the desired final
organization. The target domain package map, consumer graph and migration
sequence must be agreed before extraction begins.

The direct touchscreen contract in `aurea_desktop_api::input::touchscreen`
and its implementation in `aurea_input` remain an example of the required
pattern: public domain contract, owning implementation and narrow protocol
adapter. It does not imply that every current API already follows this model.
