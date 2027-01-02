<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AURORA Core Services and Interoperability

## Status and scope

Approved architecture direction; implementation is incremental. This document
defines the shared service boundaries required by AureaAI, AureaStore, Quaero,
Fides, Aurea-Terminal, the desktop and AureaOS sharing services. It does not
claim that planned services or transports are already implemented.

AURORA is a collection of independently owned domains, not a monolithic
daemon. A process boundary is introduced only where privilege separation,
fault isolation, lifecycle or deployment makes it useful. Rust crates and
typed in-process APIs remain appropriate inside one trust and failure domain.

## Product authority and technical foundation

AureaOS follows its own product direction. Linux/Fedora is a pragmatic technical
foundation chosen to reuse mature low-level mechanisms; it is not the product
specification, UX authority, roadmap or source of mandatory desktop conventions.
AureaOS is not required to follow Linux desktop trends or reproduce another
operating system. Windows, macOS and other desktops may be studied as references,
but their choices are never binding requirements. Product decisions are made
against AureaOS goals, user outcomes, security, technical quality and long-term
coherence. Feature parity is not a roadmap objective.

AureaOS owns product behavior, system policy, service lifecycle, user experience
and public contracts. Platform mechanisms are accessed through narrow AureaOS
adapters and translated into AureaOS-owned types. The system may replace or
extend those mechanisms without transferring product authority to the host.

## Layering and ownership

1. **Linux/Fedora foundation** supplies the kernel, drivers, firmware, Mesa,
   systemd, libinput, libseat, udev, DRM/KMS, GBM, EGL, PipeWire,
   NetworkManager and maintained system libraries.
2. **Aurea platform adapters** acquire those resources and translate their
   interfaces into AureaOS-owned types. They do not decide product policy.
3. **Aurea Core Services** provide service discovery/activation, IPC contracts,
   event delivery, identity, authorization, configuration, persistence,
   logging and lifecycle supervision.
4. **Aurea domain services** own one capability and its authoritative state.
5. **Desktop and applications** consume public contracts; they do not own
   privileged platform resources or duplicate service policy.

No application service may depend on the compositor to exist. The compositor
is a Wayland protocol endpoint and presentation component, not the system's
general service bus.

## Inter-process communication

Choose transport by boundary; do not invent a private socket for each feature.

- **D-Bus** is the default transport for system/desktop service discovery,
  activation, bounded request/reply operations and low/medium-rate signals.
  Define stable, versioned AureaOS interfaces and explicit object ownership.
- **Wayland protocols** carry surface, input-delivery and compositor/client
  interactions. They are not a replacement for system-service IPC.
- **PipeWire** carries audio/video streams and negotiated media buffers.
  Do not tunnel frame or audio payloads through D-Bus.
- **XDG Desktop Portals** provide user-mediated access to sensitive desktop
  capabilities such as file selection, screenshots, screencasts and devices.
  Portal permission is distinct from a service's own authorization decision.
- **Typed Rust APIs and bounded channels** are preferred within a process.
  Cross-process contracts must not expose Rust implementation types, raw file
  descriptors or backend handles.

Use D-Bus activation and systemd supervision where they fit the service's
privilege and lifetime. Do not force every small module into a separate
process. High-frequency input and rendering paths must remain bounded and
latency-aware; they must not pass through a global unbounded event queue.

## Core contracts and events

Every public service contract defines: stable service identity; API version;
request/query/event types; validation and error semantics; capability
discovery; cancellation; authorization requirements; ordering and generation
semantics; bounded delivery/backpressure; readiness and shutdown behavior.

Commands request changes, queries return snapshots, and events report facts
that have already happened. Events include the owning service, entity
identity/generation and monotonic ordering information where required.
Consumers treat events as invalid after the corresponding generation retires.
A snapshot/reconciliation operation is required where event loss is possible.

Keep contracts in the appropriate domain API under
`Aurea-APIs/aurea-desktop-api` or a focused public API crate. Implementations
remain in their owning service crates. Never place domain policy in a generic
IPC transport layer.

## Identity, authorization and secrets

Fides is the authoritative identity and authorization domain. Services enforce
authorization at the operation boundary, not only in UI visibility or client
code. Grants are scoped to a subject, resource, operation and lifetime;
revocation takes effect at the owner. Service-to-service calls preserve the
original principal and delegation chain.

Secrets and private keys are never placed in ordinary configuration,
application manifests, search indexes, logs or AI context. Use the platform
credential facilities through a narrow Fides-owned adapter. Audit security
decisions without recording secret material.

AureaAI, MCP tools, A2A agents, extensions and Store-installed applications
receive no implicit authority. Fides policy, explicit user consent where
required, least privilege and revocation apply equally to local and remote
agents.

## Product service boundaries

- **AureaAI** orchestrates approved providers and tools. Provider adapters are
  replaceable; local inference and remote inference are implementation
  choices, not separate permission systems. MCP is an adapter for exposing
  tools/resources to AI clients. A2A is reserved for communication with
  independent agents where that interoperability is genuinely needed. Neither
  protocol is the internal AureaOS service bus.
- **Quaero** owns search orchestration and indexes. Each source connector
  retains source identity and access policy. Authorization filtering happens
  before content is returned or supplied to AI; indexing must not widen access.
- **Fides** owns identity, credentials, authorization, consent, delegation and
  revocation. Other services ask Fides to evaluate authority; they do not
  maintain competing permission databases.
- **AureaStore** owns catalog metadata, package provenance, publisher identity,
  signature verification, requested capabilities and install/update lifecycle.
  Manifests are declarative and reviewable. Installed code runs with explicit
  permissions and isolation; a signature proves origin/integrity, not safety.
- **Aurea-Terminal** is an ordinary Wayland client and user of system services.
  It consumes the same Clipboard, notifications, appearance, identity and
  permission APIs as other applications; it is not a privileged service hub.
- **Aurea Clipboard** owns system selection and MIME transfer semantics.
  **Aurea Share** owns explicit file/folder sharing. **Aurea Cast** owns
  authorized screen/audio/video publication through portals and PipeWire.
  **Aurea Nearby** discovers eligible nearby peers; **Aurea Connect** manages
  an explicit transfer/session; **Aurea Sync** owns selected synchronization
  policy. These are separate domains and may share transport components.
- **Desktop services** (Input, Display, Notifications, Power, Color, Capture,
  Appearance and Storage) own their domain state and publish only the
  contracts consumers need.

## Extensions and distribution

WASM/WASI may be evaluated for untrusted, portable extensions with a narrow
host capability interface. It is not the default runtime for hardware drivers,
the compositor, core services or every application. Native processes remain
appropriate where Linux APIs, graphics, device access or performance require
them. No extension gets ambient filesystem, network, device or credential
access.

Store artifacts should carry signed manifests, publisher identity, content
hashes, declared permissions and provenance. Build provenance and SBOMs are
required inputs to release policy. Updates must be staged, verifiable and
recoverable. Atomic OS deployment (including an OSTree-based design) remains a
separate future evaluation: do not replace the current Fedora/KIWI image path
until boot, driver, writable-state, recovery and update requirements are
validated together.

## Dependency rules

- Domain services depend on public contracts, never on another service's
  private implementation.
- No circular service dependencies. Shared low-level code belongs in a
  focused contract or utility crate with no domain policy.
- Fides is the authority for grants; AI and Store cannot bypass it.
- Quaero respects source ACLs before results enter user interfaces or AI.
- Clipboard, Share, Cast, Nearby, Connect and Sync keep distinct ownership.
- Compositor and shell are consumers/providers of desktop protocols, not
  dependencies of AureaAI, Quaero, Fides, Store or Terminal.
- Fedora/Linux remains the provider of mature kernel and graphics mechanisms;
  AureaOS owns product behavior and lifecycle above them.
- API changes are versioned, documented and migrated with their consumers.

## Implementation sequence

1. Inventory existing API crates and service implementations; classify each
   item as implemented, partial or planned without creating duplicate owners.
2. Complete the Core contract foundations: service identity/versioning,
   principal and authorization context, typed errors, readiness, lifecycle,
   configuration and bounded event semantics.
3. Finish the native Aurea platform path:
   device ownership, notifier/event delivery, KMS surfaces and atomic
   presentation, GBM/EGL integration, render elements and protocol dispatch.
   No third-party compositor-framework type, dependency, wrapper, alias, compatibility adapter or
   active documentation may remain.
4. Integrate desktop services and sharing through their standard protocols.
5. Complete Fides authorization, credential handling, package provenance and
   isolation before enabling third-party extensions or agent tools.
6. Integrate Quaero and AureaAI with Fides-enforced tool/resource access.
7. Complete Store, synchronization and device-to-device collaboration.
8. Qualify hardware, recovery and update behavior before the first release ISO.

This sequence does not make the ISO a near-term gate. Native service ownership,
safe failure/recovery and documentation are the gates.
