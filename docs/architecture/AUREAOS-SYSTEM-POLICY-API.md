<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS System Policy API

- Status: normative API contract; runtime provider conformance remains an explicit implementation requirement.
- Canonical Rust contract: `Aurea-APIs/aurea-desktop-api/src/system_policy/`.
- Canonical descriptor: `aurea_desktop_api::system_policy::AUREAOS_SYSTEM_POLICY`.
- Current contract version: 2.1.0.

## 1. Purpose, authority and product independence

AureaOS has one system-wide policy contract. It defines ownership, shared state,
resource distribution, security boundaries, transport behavior, application
consumption rules and the separation between the technical foundation and
product authority. It is not a second settings database, compositor API or
service implementation.

**AureaOS follows its own product direction.** Linux/Fedora is a pragmatic
technical foundation selected to reuse mature kernel, driver, firmware and
platform mechanisms. It is not a product specification, UX reference, roadmap
authority or source of mandatory desktop conventions. AureaOS is not required
to follow Linux desktop trends, reproduce another operating system, or pursue
feature parity with an external product.

Windows, macOS, GNOME, KDE and other products may be studied as references
when a concrete question benefits from comparison. Their choices are neither
binding requirements nor architectural authorities. A reference may inspire
an idea, but the decision must be justified by AureaOS goals, user outcomes,
security, technical quality and long-term coherence.

AureaOS owns its product behavior, system policy, service lifecycle, user
experience and public contracts. Platform mechanisms are acquired through
narrow AureaOS-owned adapters and translated into AureaOS-owned types. The
system may replace or extend those mechanisms without transferring product
authority to the host distribution.

The contract is immutable at runtime. There is no public constructor, mutable
rule map, per-application override of system authority, or service-local policy
replacement. A change to a normative rule requires an explicit API contract
version change and corresponding implementation migration.

The API crate remains technology-independent. It must not depend on the Shell,
compositor, D-Bus implementation, renderer, toolkit, host distribution or
platform resource discovery.

The authority model is:

1. **API contract** defines the rules and typed provider boundaries.
2. **Owning system service** stores, resolves and publishes authoritative state.
3. **Transport adapter** exposes the provider across a process boundary while
   preserving identity, version, quotas and lifecycle guarantees.
4. **Application SDK/client** consumes the provider and exposes typed values to
   the app. It does not create another system authority.
5. **Application** controls only its own content and behavior within the
   system-provided constraints.

## 2. Domain ownership

| Domain | Authority | Application rule |
|---|---|---|
| Product direction and system policy | AureaOS System Policy | Read-only normative rules |
| Theme, palette, color scheme, contrast, motion and transparency | Appearance Service | Consume the resolved system snapshot |
| Semantic colors, radii, materials and motion tokens | Aurea Human Interfaces | Resolve canonical semantic tokens |
| Font catalog, family/style/weight resolution, glyph fallback and emoji resources | AureaOS Font Service | Consume catalog and typography providers |
| Input devices and input policy | Input Service | Consume typed device capabilities and settings |
| Display topology, modes, color capabilities and resource identity | Display Service | Consume stable IDs and capability snapshots |
| Surfaces, focus, stacking and window ownership | Compositor | Request operations through its contract |
| Application grants and consent | Permission Broker | Request capabilities; never self-authorize |
| IPC endpoint and peer authentication | Transport adapter plus trusted security resolver | Use SDK/provider contracts, never trust payload identity |
| Application content and app-private resources | Application | May style its own content within system rules |

No consumer may become an alternate owner by scanning files, reading host
configuration directly, maintaining a shadow catalog or caching an old value
as if it were authoritative.

The canonical descriptor publishes typed immutable rule groups for product
independence, appearance, typography, Human Interfaces, input, display,
compositor, transport, security, application consumption and resources.
Human Interfaces owns the semantic token vocabulary; Input owns device
discovery and normalized delivery; Display owns identity and observed
capabilities; the Compositor owns surface lifecycle, focus and window state.
The provider descriptor exposes stable feature identifiers so clients can
distinguish an unsupported feature from an unavailable or denied provider.
Consumers request operations through the owning contracts and cannot replace
those authorities.

## 3. Appearance and visual identity

The Appearance Service is authoritative for the effective system appearance.
Its shared snapshot covers the requested theme preference and resolved
light/dark color scheme, canonical palette and form profile, high-contrast,
reduced-motion and reduced-transparency preferences, semantic typography
preference and resolved family, and a monotonic generation for coherent
updates.

The Shell appearance manager persists the requested theme in the strict
per-user `aureaos/appearance.conf` store using the stable values
`system`, `light` and `dark`. Typography remains in its independent
`typography.conf` store. Explicit Light and Dark preferences resolve directly
to their matching color schemes. System preference preserves the currently
resolved scheme; it does not invent an ambient-light or time-of-day resolver.
Such environmental resolution must be supplied by an explicitly owned system
provider before it can change the effective scheme.

The Appearance1 `SetUserPreference` method accepts the `theme_preference`
key with one of those three values and an empty family field, or the
`typography_preference` key with its typed family fields. Both mutations pass
through the shared AppearanceControl permission gate, are persisted before
publication, and are broadcast through the existing AppearanceChanged stream.
Palette and form profile are currently system-owned read-only identifiers;
there is only one shipped value for each, so no artificial user selector is
exposed.

Actual colors, radii, shadows, materials and motion curves are resolved from
the canonical Aurea Human Interfaces token set. Public API consumers use
semantic roles, not copied RGBA literals or private token tables.

Applications must:
- use system snapshots for application chrome and system-integrated controls;
- resolve semantic color, geometry, material and motion roles through Human
  Interfaces;
- respect accessibility overrides even when app content has its own styling;
- scope custom colors and visual treatments to app-owned content;
- never silently substitute a private global theme or palette.

A snapshot is a read-only value, not a settings write capability. Changing a
system preference requires the authorized Appearance API and permission flow.

## 4. Typography, fonts and emoji

The AureaOS Font Service is the sole authority for system font resources.
The canonical catalog includes installed AureaOS-owned faces, stable face IDs,
family/style/weight metadata, variation axes, license metadata, immutable
resource bytes and a catalog generation.

The service resolves:
- semantic font roles such as interface, document, monospace and compact UI;
- user-selected family and requested face attributes;
- missing family/face fallback;
- missing glyph and grapheme fallback;
- emoji source, color/monochrome presentation and fallback.

Applications must not use host Fontconfig, scan host font directories, invoke
distribution font repositories, or build their own system-wide font/emoji
catalog. Fedora or another host distribution is not an authoritative resource
source, even if it happens to contain byte-identical fonts.

An application may bundle explicitly declared private fonts for its own
branding or content. Those resources do not enter or override the system
catalog. Missing app-private resources fall back through the AureaOS service.

Applications request semantic typography roles or an explicit family through
the shared provider. They do not choose a private global default. The system
decides which face and fallback resources satisfy the request; the app decides
how to lay out and render its text.

The font inventory and resolved typography preference are separate data
planes: a preference snapshot does not replace catalog enumeration or face
resource access.

## 5. Transport and IPC

Typed API contracts are canonical; D-Bus, Unix sockets and in-process channels
are adapters. Transport choice must not change the meaning or security of an
API. The shared `aurea_desktop_api::provider_lifecycle` contract supplies
stable provider identity, bounded and validated feature descriptors,
provider-scoped contract versions (independent of the System Policy version),
versioned snapshots, generation invalidation hints, explicit access
outcomes (unavailable, denied, incompatible, resource-limited and unsupported)
and a shared `VersionedProvider` boundary. Its
`snapshot_and_subscribe` operation must be atomic with publication: the initial
snapshot is coherent and every later generation is represented by an
invalidation. Invalidation queues are bounded and may coalesce updates; a
consumer must reload the full snapshot. The lifecycle coordinator rejects
wrong-provider and incompatible snapshots, marks invalidated state stale, and
requires a fresh snapshot after reconnect. It does not own transport
connections or service processes.

Every cross-process provider must define:
- stable bus/interface/object identity and explicit contract version;
- typed request, response, error and signal schemas;
- trusted peer identity derived from transport metadata and installed app data;
- operation-time authorization for every protected action;
- bounded payloads, descriptors, subscriptions, concurrency and execution time;
- coherent initial snapshot before update notifications;
- generation-aware invalidation and stale-handle rejection;
- owner-loss, disconnect, cancellation, session-end and shutdown cleanup;
- reconnect and snapshot resynchronization behavior.

Large immutable resources use bounded read-only descriptors, not unbounded
byte arrays in ordinary IPC messages. A descriptor or cached response is not
an authorization token. D-Bus is not itself an identity proof; the receiving
adapter must resolve the sender through the trusted OS identity chain.

Unknown required fields, unsupported major versions, malformed requests and
unavailable identity/policy/storage fail closed. Optional future fields may
be ignored only where the versioned schema explicitly permits it.

## 6. Security and permission rules

The permission broker is the single authority for application grants.
Capability declaration in an installed manifest is necessary but never
sufficient to authorize an operation.

All providers follow these invariants:
- deny by default when identity, policy, storage or provider state is unknown;
- authenticate identity from trusted OS metadata, not caller-supplied IDs;
- evaluate policy and active grant at the receiving service boundary;
- obtain explicit AureaOS consent where the capability rule requires it;
- bind grants to application, capability, scope and lifetime;
- make revocation and session expiry authoritative;
- validate and bound all input before allocating or delegating resources;
- never treat a UI state, previous decision or client cache as authorization.

The provider lifecycle coordinator accepts snapshots only from the expected
provider and a compatible contract version. An invalidation marks cached state
stale; reconnect never restores readiness by itself. Consumers must fetch a
complete snapshot whose generation covers the latest observed invalidation
before treating state as current. Invalidation messages are coalescible refresh
hints, not a replayable event log or authorization token.

A provider must not invent a local policy to bypass or weaken the canonical
permission broker. Capability-specific rules are defined in the shared API
policy and applied by the shared broker. Per-service composition may supply
storage and platform adapters, but cannot redefine policy semantics.

## 7. Resource and lifecycle rules

System services own discovery and stable resource identity. Public IDs are
opaque and must not expose host paths, transient object paths, raw device
addresses or implementation pointers.

Resources with mutable backing state use generation-bound handles. Consumers
must release descriptors, subscriptions and handles on completion, disconnect
and shutdown. Every provider defines explicit quotas for bytes, items,
subscriptions, time, memory and concurrent operations.

## 8. Application consumption contract

Applications should receive a small number of canonical providers through the
AureaOS SDK. They should not need to know which backend, bus or host library
implements the provider.

An application:
- reads snapshots and subscribes to changes through the SDK;
- asks services to perform typed operations;
- requests permissions through the permission broker;
- handles unavailable, stale, denied and incompatible states explicitly;
- caches only as a performance optimization and refreshes after invalidation;
- does not duplicate catalogs, policy engines, fallback chains or service
  discovery;
- may own app-specific content and resources only within declared scope.

The system must expose a provider capability/version description so apps can
distinguish unsupported, unavailable and denied states without probing
implementation details.

## 9. Implementation sequence

1. Publish this immutable system policy descriptor and make it part of the
   canonical Desktop API crate.
2. Replace mutable service-local capability policy construction with the
   immutable, versioned capability rule set. The broker itself is bound to the
   canonical policy and cannot be configured with a service-local replacement.
   Clipboard and Appearance consume the shared session broker; remaining
   protected services must migrate to that broker.
3. Align Appearance, Typography, Font Catalog and Human Interfaces providers
   with the ownership and consumption rules above.
4. Adopt the shared provider lifecycle/version envelope for snapshots,
   subscriptions, invalidation, reconnect and errors at each provider boundary.
5. Apply canonical policy and operation-time authorization to input, display,
   compositor, clipboard, notifications, device services and other protected
   system domains.
6. Connect application SDKs and first-party applications to the providers;
   remove duplicate discovery, catalog and fallback implementations.
7. Add conformance checks only after the relevant implementation block is
   complete. No provider is considered ready merely because its API is declared.

## 10. Current implementation boundary

The immutable policy descriptor and domain rule groups for product
independence, appearance, typography, Human Interfaces, input, display,
compositor, transport, security, application consumption and resources are
exported from `aurea-desktop-api`. The shared provider lifecycle contract is
also exported from the crate root. The current system policy contract version
is 2.1.0.

The capability policy is assembled only inside the canonical API crate,
rejects duplicate and incomplete rule sets, and exposes no mutation API after
construction. The public broker constructor cannot accept a service-local
policy: every broker instance evaluates the one canonical capability policy.
Clipboard and the Appearance D-Bus adapter receive the same
session-owned broker. The Shell creates the broker once, opens the existing
durable grant repository once, and injects shared handles into each protected
endpoint. Appearance reads require the `AppearanceRead` capability; changing
the system typography preference requires `AppearanceControl` and an explicit
consent path. The FontCatalog1 Shell D-Bus adapter now resolves the unique sender through
`LinuxSessionBusCallerResolver`, requests `FontCatalogRead` from the shared
session broker, verifies the active grant, and applies per-sender quotas to
primary-face, enumeration and face-open operations. Its client/service
contract remains domain-specific rather than implementing `VersionedProvider`;
provider lifecycle adoption, reconnect/owner-loss guarantees and wire-level
verification remain separate integration work.

The product-independence rules are normative API policy, not a claim that all
platform dependencies have already been replaced or that every provider is
complete. AureaOS may deliberately use a Linux facility where it is the best
implementation mechanism while retaining ownership of product behavior and
policy.

This descriptor does not by itself enforce policy at runtime. The shared
broker consumes the canonical immutable capability rule set, but remaining
protected service adapters still need migration to the shared provider,
identity, authorization and lifecycle rules. A documented rule is not claimed
as implemented enforcement until its owning service is connected.
