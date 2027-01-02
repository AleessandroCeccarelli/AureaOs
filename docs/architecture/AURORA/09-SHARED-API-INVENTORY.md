<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AURORA Shared API Inventory

## Status

**Status:** source-backed inventory; migration proposal, not an extraction approval.

**Scope:** the current `Aurea-APIs/aurea-desktop-api` crate at the repository
tree inspected on 25 December 2026. This document records source organization
and architectural risks. It does not claim that every listed module is a
complete or stable service contract.

The recursive Git tree was complete (`truncated=false`) and contained 169
Rust source files below `Aurea-APIs/aurea-desktop-api/src/`. The crate root
currently exports the domains below. This count excludes tests, manifests,
documentation and other API crates.

## Current module inventory

| Current module or group | Contract domain | Initial ownership destination |
|---|---|---|
| `accessibility` | Accessibility preferences, state and interaction | Accessibility API |
| `ai`, `ai_runtime` | AI requests and runtime-facing contracts | AI API; privileged host identity remains outside public application contracts |
| `appearance`, `backdrop`, `icons`, `window_chrome`, `window_style` | Appearance and presentation values | Appearance / Human Interfaces APIs; separate semantic policy from drawing-oriented presentation |
| `application` | Application identity, manifests, capabilities and grants | Application API; review security-sensitive broker/guard types individually |
| `application_menu_requests`, `menus`, `menu_wire` | Application menu semantics and wire mapping | Application-menu API plus transport binding; wire representation is not a universal domain contract |
| `calendar`, `notes`, `quaero`, `time` | Personal information and search-facing contracts | Separate domain APIs only when a real owner and consumer boundary exist |
| `clipboard` | Selection, MIME types, transfer limits and provider contracts | Clipboard API; keep Wayland data-device binding separate |
| `credential_interaction`, `credentials`, `security` | Credentials, security and Shield domain values | Security / Credentials APIs; secret-bearing and privileged types require separate review |
| `desktop`, `desktop_interaction` | Dock, Launcher, panels, settings presentation and semantic desktop requests | Split by owning desktop domain; remove Shell/compositor presentation coupling from system-domain APIs |
| `display` | Display identity, modes, topology and policy | Display API |
| `emoji`, generated emoji catalog | Unicode/emoji catalog and lookup | Text/Unicode content API or focused catalog crate, based on consumer graph |
| `hardware_monitor` | Hardware observation and coordination | Device/Hardware Monitoring API; avoid turning this into a duplicate device manager |
| `input`, `keyboard` | Device-neutral input, keyboard, pointer, touch and tablet contracts | Input API; keyboard semantics belong to Input, not a second independent keyboard authority |
| `ipc` | IPC-related shared types | Reclassify each item: transport-neutral request metadata belongs in Core; transport-specific details belong in a binding |
| `language` | Locale and language selection | Localization API |
| `notifications` | Notification domain contracts | Notifications API |
| `power` | Power actions and state | Power API |
| `text_services` | Text insertion and shared text capabilities | Text API |
| `tiling`, `window_management`, `windows` | Window/workspace policy and preferences | Windowing API; separate user preferences from authoritative runtime window state |

The table is a first ownership hypothesis, not permission to move files.
Each public type must be checked for its actual producer, consumers, authority,
lifecycle, serialization and security properties before extraction.

## Findings from the current crate root and manifest

1. **The crate is not a small shared foundation.** Its root exports many
   independent domains and desktop presentation controllers. It is currently
   a transitional contract container, not the desired final API topology.
2. **Compositor runtime abstractions are in the shared API root.** The current
   `lib.rs` exports `CompositorService`, `CompositorFactory`,
   `CompositorCreateInfo` and `ShutdownSignal`. Repository search finds
   consumers in `components/aurea-desktop` and
   `Aurea-Shell/aurea-shell`. These are composition/runtime interfaces, not
   reusable domain contracts. They must be inventoried for replacement by
   AURORA composition and Wayland/compositor-owned interfaces; do not delete
   them until all consumers are migrated.
3. **The manifest has a cross-domain dependency.** `aurea-desktop-api`
   depends on `aurea-capture`. Confirm whether the dependency is required
   because capture types are re-exported/embedded or whether the contract
   direction is inverted. A domain API must not depend on another domain's
   service implementation merely to reuse its types.
4. **Presentation and domain semantics are mixed.** In particular,
   `desktop_interaction` contains panel layouts, toast motion, settings
   presentation and controls alongside semantic requests. Presentation-only
   structures belong with Human Interfaces or the presentation consumer;
   semantic commands and snapshots remain with their authoritative domain.
5. **Application security types need a separate authority review.** Capability
   declarations, permission requests, grants, authenticated caller context
   and privileged authorization are not interchangeable. Public application
   declarations must never be treated as proof of authorization.
6. **Current source layout does not establish a released SDK.** The crate
   version is `0.1.0`; documentation elsewhere correctly describes these as
   evolving internal contracts, not a stable third-party SDK.

## Foundation contract gap analysis

The target foundation described in
[Contracts and Events](03-CONTRACTS-AND-EVENTS.md) requires common semantics
for service identity, contract identity/version, runtime generation,
correlation/cancellation, typed error metadata, event metadata, capability
descriptors and readiness.

**Update — 1 January 2027:** the `aurea-desktop-api` crate now exposes
`provider_lifecycle`, which defines stable provider identity, provider
capability descriptors, contract-versioned immutable snapshots, monotonic
provider generations, invalidation hints, explicit provider states and a
client lifecycle coordinator. The `VersionedProvider` contract also defines
atomic snapshot-and-subscribe semantics and bounded/coalescible invalidation
delivery requirements. The system policy descriptor now includes typed ownership/rule groups for
Appearance, Typography, Human Interfaces, Input, Display, Compositor, shared
resources and product independence. The normative policy contract is version
2.1.0. The product-independence rules explicitly establish that Linux/Fedora
is a technical foundation rather than product authority; external operating
systems are optional research references, not roadmap or parity requirements;
and AureaOS owns its product behavior, policy and user experience.

The common IPC contract separately defines request correlation identifiers,
protocol version compatibility, timeout limits, payload limits and stable
error categories. These are complementary contracts, not a universal event
bus.

The foundation work is therefore **partially specified, not complete**.
Remaining source-backed questions include:
- whether service/process identity needs a distinct stable type beyond
  `ProviderId`, and which owner can issue or authenticate it;
- cancellation semantics for long-running operations, including ownership,
  acknowledgement, races with completion and cleanup;
- whether common event metadata is genuinely shared or remains domain-owned;
- whether error categories can be mapped consistently without erasing
  domain-specific recovery information;
- which provider implementations actually conform to the lifecycle contract.

Do not promote a domain-specific identifier or application API version into a
universal primitive without checking scope, lifetime and authority. Only
concepts with genuinely identical semantics across independent domains belong
in the foundation. Domain errors, entity IDs, state machines and capability
policies remain domain-owned.

## Known independent API and adapter crates

The live directory currently contains 21 packages: `aurea-app-window`,
`aurea-app-window-wayland`, `aurea-appearance-client`, `aurea-capture`,
`aurea-clipboard`, `aurea-color`, `aurea-desktop-api`,
`aurea-device-lighting`, `aurea-font-client`, `aurea-font-services`,
`aurea-notification-client`, `aurea-notifications`,
`aurea-permission-client`, `aurea-power-manager`, `aurea-push`,
`aurea-quicklook`, `aurea-storage`, `aurea-text-services`,
`aurea-ui-paint`, `aurea-wayland-clipboard` and `aurea-wayland-drag-drop`.

This count is a directory/manifest inventory, not a claim that all 21
packages are domain API crates: the set includes shared contracts, service
cores, application clients, protocol adapters and UI foundations. Their
manifests, exported types and consumer graphs must be reviewed before
deciding whether to preserve, split or extract each boundary.

In particular:
- `aurea-notifications` is a service core; its public contract should not be
  confused with the `org.freedesktop.Notifications` client binding.
- `aurea-wayland-clipboard` is a Wayland client/protocol adapter, not a
  replacement owner for system clipboard state.
- `aurea-capture` is a capture-domain crate and must not become a dependency
  of an unrelated general-purpose foundation.
- `aurea-power-manager` and `aurea-text-services` are implementation
  services; their public request/result contracts need a clearly identified
  domain API boundary.

## Migration order — shared API block only

1. Complete the type-level inventory of `aurea-desktop-api`: public types,
   producers, consumers, serialization, shared state and security authority.
2. Complete the manifest/dependency graph for all existing API and service
   crates, identifying implementation dependencies that leak into contracts.
3. Approve the minimum foundation API semantics; do not create speculative
   abstractions or generic buses.
4. Approve the domain API map and assign one owner to every public type.
5. Decide the fate of compositor factory/runtime contracts and presentation
   controllers with all consumers identified.
6. Approve the extraction order and compatibility/migration plan.
7. Only then create or move API crates, one coherent domain at a time, updating
   all consumers in the same controlled change.

No service implementation is changed by this inventory. No build, test, CI,
ISO creation or hardware campaign is authorized during this architecture
phase.


## Type-level dependency trace — Capture and application authorization

The `aurea-desktop-api` → `aurea-capture` dependency is not an incidental
manifest edge. The current `application` module publicly re-exports capture
request, frame, session, inbox, source-controller and error types from
`aurea_capture`. It also contains two application-security adapters:

- `AuthorizedCaptureProvider` checks the current application permission
  broker for screen, system-audio and microphone grants. It returns the
  capture core's `CapturePermissionGrant` and revalidates the exact request
  against an active `CaptureCoordinator` session.
- `BrokerCaptureBatchAuthorizer` implements the capture core's
  `CaptureBatchAuthorizer` trait and checks the caller's grants before each
  worker batch, stopping the injected source controller on denial or broker
  failure.

The source-backed dependency is therefore bidirectional in responsibility,
even though Cargo's crate graph is one-way: the Application domain owns
authenticated identity and permission grants; the Capture domain owns request,
session, frame and worker lifecycle. The two authorization adapters bridge
those domains and currently live inside the broad Application API crate.

**Decision:** do not move capture types into Application and do not make
`aurea-capture` depend on the permission broker. Preserve the existing
domain ownership. During the eventual coordinated extraction, place the
cross-domain authorization bridge in a narrowly scoped integration crate
(or an already existing service composition owner) that may depend on both
Application permission contracts and Capture contracts. The exact destination
must be selected after tracing all consumers and runtime composition points.
Do not create that crate speculatively now.

The public re-export surface also needs an explicit compatibility decision:
consumers should eventually import capture types from the Capture domain
contract directly, not through `application`. No source moves or consumer
breakage are made in this inventory phase.

## Permission client SDK — source-backed status

`Aurea-APIs/aurea-permission-client` is a workspace member with a dedicated
`client/` module and `PermissionClient` coordinator. It exposes typed
`request_capability`, `list_own_grants` and `revoke_grant` operations over
`org.aureaos.PermissionBroker1`, maps only canonical wire identifiers and
never accepts an application ID from the caller. Its default D-Bus method
timeout is 135 seconds, exceeding the Shell consent queue's 120-second
response wait. This avoids the known mismatch with zbus' much shorter default
method timeout for clients using this SDK; it does not prevent a custom client
from choosing a shorter timeout or abandoning the request. Transport error
mapping, concurrent use, service restart behaviour and wire compatibility
remain unvalidated until the post-block validation phase.

## Application permission authority — implementation and consumer trace

The current source confirms that the permission broker is more than a type
declaration, but its integration is not yet uniform across domains.

| Consumer / boundary | Current source-backed integration | Remaining boundary |
|---|---|---|
| Session-wide broker | Shell `SystemPermissionManager::start` opens `StorageGrantRepository` on `LocalStorageBackend`, creates one `PermissionBrokerService`, and attaches both the application-facing broker and a separate trusted `PermissionBrokerAdministration` handle to `ShellRuntime`. A dedicated bounded system-bus listener installs the logind `SessionRemoved` match before resolving the current verified session ID; after the verified ID is attached, the listener reconciles it against a successful authoritative `ListSessions` response after each (re)subscription. If the session is absent, it emits the same cleanup event, covering logout during a system-bus outage. Bus/query failures remain unknown and trigger reconnection rather than being treated as proof of logout. The listener uses interruptible backpressure so shutdown cannot hang on a full event queue. Shell accepts only the exact matching session event and invokes the transactional session cleanup, retrying storage failures. During ordinary Shell shutdown, a failed cleanup no longer clears the trusted session ID or administration handle before reporting the error, preserving the authority for any remaining in-process recovery path. Persistent grants are preserved. The durable repository verifies archive integrity at open, validates each record and its derived key on reads and cleanup, uses a sentinel scan limit to detect over-capacity archives, and rejects revoked records on initial insertion; session cleanup remains a single storage transaction. | Runtime behavior still requires build, unit and live logind integration validation; the broker remains hosted in the Shell process, so this is not a system-daemon guarantee if the Shell is terminated before it can process the signal. |
| Appearance D-Bus | Shell's `DesktopBusSession` injects the shared broker and `LinuxSessionBusCallerResolver` into `AppearanceInterface`; operation checks re-resolve and check current grants. | Adopt the generic provider lifecycle contract only after preserving the existing snapshot and preference mutation semantics. |
| Font Catalog D-Bus | The same `DesktopBusSession` injects the shared broker and caller resolver into `FontCatalogInterface`; each primary-face, list and open operation authenticates the unique sender, requests `FontCatalogRead`, checks the active grant and applies per-sender quotas. | FontCatalog retains its domain-specific `FontCatalogProvider`, not `VersionedProvider`; provider lifecycle envelope, owner-loss/reconnect guarantees and private-bus wire verification remain open. |
| Clipboard IPC | `aurea-clipboard` accepts the shared `PermissionBroker` and `AuthenticatedUnixCallerResolver`; `BrokerClipboardAuthorizer` checks the current grant for each protected operation, including streamed transfer chunks. Cached application sessions are keyed by PID, UID, GID and process start time, so a process credential change cannot reuse a facade authenticated under an earlier credential tuple. | Clipboard uses a Unix-socket adapter and has its own lifecycle/transfer semantics; do not assume the D-Bus lifecycle is automatically satisfied. Process exit is swept separately and active transfer cancellation remains governed by the Clipboard connection/source lifecycle. |
| Shield/ClamAV scan | `aurea-security` provides `PermissionBrokerScanAuthorizer` and checks the current `SecurityScan` grant after trusted peer resolution; the Shield IPC server obtains `ScanPeerIdentity` from the accepted socket using kernel `SO_PEERPIDFD` plus `SO_PEERCRED`, retains the pidfd for the connection lifetime and rechecks process liveness around authorization, object resolution and scan admission. | A dedicated `ShieldService::bind` composition manager now exists under `aurea-security/src/shield/service/manager.rs`. It constructs the `PermissionBrokerScanAuthorizer` from the injected trusted peer resolver and exact session-wide `PermissionBroker`, creates the bounded coordinator with the durable `ShieldAuditJournal`, requires an authoritative trigger validator, builds the registry/broker/IPC server, and attaches `SystemdShieldRuntime`. `run_until` activates ClamD, serves the private socket, shuts down active IPC connections and then drains/deactivates the scanner. However, repository search still finds no non-test caller of `ShieldService::bind` and no production service entrypoint/unit that launches this composition. The Live image explicitly does not provision or enable ClamD because the daemon deployment and end-to-end operational gates remain open. Do not treat the composition API as active production enforcement. Next: resolve the deployment boundary before writing an executable: the current session-wide `PermissionBroker` is owned by Shell, while a standalone Shield process cannot authenticate the original socket peer through the ordinary application D-Bus API. Either compose the Shield adapter inside the same trusted process as that broker, or specify and implement a separately authenticated service-to-service protocol that binds the kernel-pinned process instance, installed application provenance and active logind session to each operation-time grant check. The current Linux resolver has logind/session and process-identity components, but its production RPM/Flatpak trusted catalog backend is still an integration gate. No concrete production `ScanTriggerAuthorizer` implementation or authoritative execution-intent registry was found; do not activate PreExecution trigger paths until one exists. Only after these contracts are closed should the service executable, systemd unit, durable storage/service identity wiring, SELinux policy and Fedora runtime provisioning be added. Build, unit, kernel-matrix and live process/session teardown validation remain outstanding. **Additional transport constraint — 2 January 2027:** the application-facing `aurea-permission-client` is not a suitable Shield authorization adapter: it exposes only `RequestCapability`, `ListOwnGrants` and `RevokeGrant`, not an operation-time `has_active_grant` check. Calling `PermissionBroker1` from a separate Shield process would also authenticate the Shield D-Bus sender, not the original Unix-socket peer. Forwarding PID, UID, GID, application ID or session ID as ordinary method arguments would therefore create an untrusted identity assertion, not preserve the `SO_PEERCRED` trust chain. Do not solve this by trusting UID alone, caching a client-side grant listing, or adding a D-Bus method that accepts caller identity without a separately authenticated service-to-service protocol. The composition owner must either host the scan authorization adapter in the same trusted process as the session-wide broker and pass it the socket-derived peer credentials for independent resolution, or first define and implement a dedicated authenticated cross-process authorization contract that binds a live process instance, installed application provenance and active logind session to the broker's operation-time grant check. The current repository does not yet provide that cross-process contract. **Peer-lifetime update — 2 January 2027:** `ScanPeerIdentity::from_unix_stream` now obtains Linux `SO_PEERPIDFD` (socket option 77) from the accepted AF_UNIX connection before resolving the matching `SO_PEERCRED` tuple. The kernel-issued pidfd is retained through an `Arc<OwnedFd>` for the connection and cloned into queued scan jobs; it is not reconstructed later with `pidfd_open(PID)`. The implementation verifies the procfs UID/GID snapshot against `SO_PEERCRED`, captures process start time for stable registry/scheduler identity, and checks pidfd liveness immediately after that snapshot to reject an exit/PID-reuse race. `ensure_alive` uses nonblocking `poll` on the retained pidfd. The IPC loop checks it before processing each request and while waiting for scan completion, so an inherited socket does not keep an exited process authorized; the coordinator, permission adapter and object resolver also recheck around admission, grant resolution and descriptor lookup. If the kernel does not support `SO_PEERPIDFD`, returns an invalid descriptor, or the peer has already exited, connection authentication fails closed: there is no PID-only or post-hoc `pidfd_open` fallback. Linux 6.5+ is therefore a runtime prerequisite for this Shield transport. The numeric process-instance tuple remains the equality key so separate connections from the same live process can refer to the same process-owned registry objects; connection cleanup remains scoped to the handles created by that connection. Source integration is now present, but build, unit, kernel-version matrix and live inherited-socket/process-exit validation remain outstanding. |
| Notifications | `NotificationManager` and per-producer `ScopedNotifier` enforce producer scoping, ownership, rate limits and bounded history. The Shell D-Bus adapter resolves the actual message-header sender through `LinuxSessionBusCallerResolver::resolve_with_peer`, checks the installed manifest declaration and session broker grant before deriving the producer source; no shared unverified fallback remains. | The existing Shell consent queue is now used by the first `Notify` request to obtain the `Notifications` session grant. Replacement publishes the new record before dismissing the old one; policy suppression now returns `NotificationError::Suppressed` rather than a phantom ID. Still outstanding: durable notification history, full close/lifecycle edge-case audit, and native Wayland presentation. The dedicated `aurea-permission-client` crate now provides a synchronous application SDK for `PermissionBroker1` request/list/revoke operations; its default 135-second method timeout exceeds the Shell's 120-second consent wait. It does not expose caller identity and relies on the service to authenticate the D-Bus peer. The SDK's transport/error behaviour and real service interoperability remain unvalidated because no tests or builds have been run. |
| Window Management | `AuthorizedWindowManagementProvider` checks the current `WindowManagement` grant before delegating; `aurea-windowing` implements protocol-independent window/workspace lifecycle, focus and geometry policy. | Integration is structurally blocked, not merely unwired: the public API `WindowId` is an opaque string, while `aurea-windowing::WindowId` is a numeric identity; `WindowRecord` has no authenticated application-owner field. The compositor-owned protocol identity registry and production Wayland window adapter are explicitly not implemented (`docs/architecture/AUREA-WINDOWING.md`). Do not bridge these types with parsing or trust caller-supplied IDs. Define the authenticated owner-to-window binding at the compositor adapter boundary, then implement the typed provider and compose the permission wrapper there. |
| Capture authorization | `AuthorizedCaptureProvider` and `BrokerCaptureBatchAuthorizer` check the exact screen/audio capabilities and fail closed against broker errors; the batch authorizer rechecks before each worker batch and requests source shutdown on denial or broker failure. | These are sequential operation-time checks, not one atomic multi-capability snapshot: a revocation can race between individual checks, so the capture worker must treat each batch boundary as the authorization boundary and must not consume data after a failed check. The concrete compositor/PipeWire source controller and active worker integration remain outstanding; shutdown failure must leave the session unsafe to resume and trigger cleanup retry. |
| Display color configuration | `DesktopColorConfigurationManager` implements `DisplayColorConfigurationManager`, tracks connected displays/configurations and can persist assignments through `DisplayColorAssignmentStore`. | No authenticated cross-process adapter or generic versioned provider integration was established; assignment ownership and durable-store failure behavior must be retained in any future transport. |
| Other protected services | The common D-Bus permission gate and broker contract are available. | Every protected provider must authenticate at its receiving boundary and check the active grant at operation time; no blanket compliance claim is justified. |

The broker implementation binds itself to
`AUREAOS_SYSTEM_POLICY.capability_policy()`; its constructor does not accept a
service-local replacement policy. The Shell manager supplies the durable
repository, clock, ID generator and consent adapter. This is the correct
single-authority direction. The remaining work is not to invent another
broker, but to finish wiring each protected service to this authority and to
prove session cleanup and provider lifecycle behavior.

Do not expose a locally constructed `AuthenticatedApplication` or cache a
previous `has_active_grant` result as a reusable authorization token. The
trusted caller resolver derives identity from OS/transport metadata, and the
receiving service must re-check the grant for each protected operation.

## Runtime conformance gap — system policy and provider lifecycle

A source search on the current `main` branch found the following concrete
implementation boundary:

**Update — 2 January 2027:** the immutable `ProductIndependencePolicy` is now
part of `AUREAOS_SYSTEM_POLICY` and exported by `aurea-desktop-api`. This is a
normative contract addition, not runtime proof that every service has removed
host-distribution assumptions or inherited product behavior. Such conformance
must be established at each owning service and consumer boundary.


- `AUREAOS_SYSTEM_POLICY` is defined and exported by
  `aurea-desktop-api`. Its capability-policy accessor is consumed by the
  application permission-broker implementation. The full descriptor, including
  `ProductIndependencePolicy`, has no other runtime service consumer in the
  current source search. Product independence is therefore a normative shared
  contract; enforcement against host assumptions and inherited conventions
  still belongs at each owning service and application boundary.
- `VersionedProvider` is declared, but the repository search found no
  concrete `impl VersionedProvider` in service or adapter code.
- `ProviderLifecycleManager` is defined, but no production construction or
  consumer was found by searching for `ProviderLifecycleManager::new`.
- Input already has a domain-specific atomic `snapshot_and_subscribe`
  contract in `aurea-desktop-api::input` and an implementation in
  `aurea-input::registry`; it is not yet an implementation of the generic
  versioned provider envelope.
  The current `PointingDeviceService` captures the snapshot and registers
  the subscriber under the same registry mutex, closing the lost-event race.
  Its subscriber uses an unbounded `std::sync::mpsc::channel`, however; this
  does not satisfy the generic bounded-invalidation requirement. Do not replace
  it with a lossy bounded queue without defining event-specific coalescing,
  overflow recovery and a fresh-snapshot/resynchronization path. In particular,
  disconnect and reconnect-generation changes must not be silently erased.

Consequently, the system-policy and provider-lifecycle work is a published
contract, not system-wide runtime conformance. Do not mark the policy block
complete on the strength of declarations alone. The migration must identify
each provider owner and adapt one domain at a time, preserving its domain
snapshot/event semantics while adding provider identity, version, generation,
bounded invalidation and reconnect behavior where appropriate.

The first conformance candidates are Appearance, Font Catalog, Input, Display
and Notifications because each already has an identifiable service or
provider boundary. Before changing code, inspect the real service entry point,
consumer adapter and authorization path for each; a wrapper that only renames
an existing snapshot is not sufficient. Capture and Compositor require their
own lifecycle and ownership decisions and must not be forced into the same
shape without evidence.

**Further source audit — 2 January 2027:**
- Input's pointing-device registry has an atomic domain snapshot/subscription
  implementation, but its event delivery is unbounded and it does not yet
  implement `VersionedProvider`.
- The notification architecture explicitly separates the domain contract,
  trusted `aurea-notifications` service core, Shell session-bus transport and
  Shell-side presentation controllers. The notification manager owns producer
  scoping, policy, rate limiting, bounded history, expiry and lifecycle events;
  native Wayland surface presentation remains unintegrated. The current source
  inventory does not establish that the shared authenticated notification
  wrapper is composed at the actual receiving boundary, so the wrapper type
  alone is not evidence of broker enforcement. Keep notification ownership,
  transport authentication and surface presentation as separate checks.
- The session broker exposes session-end cleanup, but the real logind/systemd
  session lifecycle signal is still not connected. Session grant expiry must
  therefore not be described as fully integrated at runtime.
- Display's ICC catalog is implemented by
  `aurea-color::IccProfileCatalog`, which implements both the read-only
  `IccProfileProvider` and the separate mutating `IccProfileManager` contract.
  Its `subscribe` method sends an initial snapshot and registers the subscriber
  under the catalog mutex, so the initial state/change boundary is atomic.
  Subsequent updates send complete snapshots through unbounded
  `mpsc::channel` queues; this is not the generic bounded/coalesced invalidation
  contract and can retain unbounded queued catalog copies for a slow consumer.
  The implementation has no `VersionedProvider` generation envelope, and this
  audit has not established a complete cross-process authenticated service
  path for it. In addition, `IccProfileCatalog::open` deliberately starts
  with an empty in-memory descriptor catalog: it does not restore metadata
  from existing content-addressed profile files because a trusted manifest
  persistence layer is not yet implemented. Thus stored profile bytes alone
  do not make previously imported profiles discoverable after restart. Preserve
  the separation between read-only catalog observation and mutation authority
  when addressing lifecycle/backpressure and durable catalog recovery.

## Compositor composition contract — live consumer trace

The legacy compositor boundary remains actively referenced and must not be
removed as a cleanup-only change:

- `Aurea-Shell/aurea-shell/src/app.rs` creates the Dock, Display, Input,
  application-menu, text-insertion and Clipboard controllers/channels, packs
  them into `CompositorCreateInfo`, and transfers the bundle to the worker
  entry closure.
- `components/aurea-desktop/src/composition/worker_entry.rs` currently
  accepts the bundle but does not consume individual domain fields; it keeps
  the aggregate alive while it constructs and runs the native runtime.
- `aurea-compositor::service::WaylandCompositorFactory` stores the bundle in
  `NativeCompositorService::_dependencies` to prevent premature receiver and
  provider disconnection. Its current Wayland runtime does not thereby
  implement Dock, Input, Clipboard, Display policy, application-menu or text
  insertion consumers.
- `CompositorWorkerContext` has already been narrowed to lifecycle
  synchronization and deliberately carries no domain controllers or
  constructor options. Its `ShutdownSignal` reference is explicitly a
  compatibility path.

This confirms that `CompositorCreateInfo` is currently a lifetime-retention
aggregate, not a working integration API for the fields it contains. The
existing field ownership matrix above remains the migration checklist. For
each field, the owning service must first receive a real contract and
composition path, and the old Shell-to-compositor transfer must be removed
only after the consumer is live and the producer/teardown lifecycle is
verified. Do not silently drop fields, keep dummy receivers, or replace the
bundle with a second generic constructor object.

## IPC cancellation and correlation gap — source-backed

The current `ipc` module provides:
- an opaque non-zero `IpcRequestId` for correlation;
- protocol major/minor compatibility;
- bounded call timeouts, in-flight and queued call counts, and request,
  response and signal payload sizes;
- stable error categories, including `TimedOut` and `Cancelled`.

It does **not** define a cancellation request/acknowledgement protocol,
cancellation ownership, cancellation-token lifetime, races between completion
and cancellation, idempotency, or cleanup guarantees for partially completed
operations. `IpcErrorCode::Cancelled` is an outcome category only; it is not
a cancellation mechanism. The provider lifecycle manager similarly tracks
availability and snapshot freshness, not per-operation cancellation.

Do not add a generic cancellation token to the foundation until the operation
model is specified. The next design decision must distinguish:
1. cancellation of a client wait from cancellation of server-side work;
2. authenticated request ownership and whether only the originating peer may
   cancel;
3. the race in which completion and cancellation arrive concurrently;
4. idempotent cancellation and the result returned for already-finished work;
5. cleanup deadlines and resource release when cancellation is acknowledged;
6. operations that are non-cancellable after an irreversible commit point.

Long-running domain operations may require different cancellation semantics.
The shared foundation should define only the minimal common envelope and
ownership rules after those domain lifecycles have been compared.

## API crate manifest dependency review

The current `Aurea-APIs` directory contains 20 Cargo packages. The package inventory was reconciled against the live `main` directory on 1 January 2027; static inspection of their manifests shows the following direct dependency edges:

| Package | Relevant direct dependencies | Boundary observation |
|---|---|---|
| `aurea-app-window` | `xkeysym` | Application-facing window model; confirm key-symbol dependency is semantic input vocabulary rather than a platform/backend leak. |
| `aurea-app-window-wayland` | `aurea-app-window`, `wayland-client`, `wayland-protocols`, `calloop`, `xkbcommon`, `xkeysym`, `memmap2`, `libc` | Native client backend; Wayland, event-loop and OS descriptor dependencies are appropriate only within this adapter. |
| `aurea-appearance-client` | `aurea-desktop-api`, `zbus` | Client/transport adapter; confirm the public appearance contract is domain-owned and portal-specific details stay in this adapter. |
| `aurea-device-lighting` | none | Hardware-neutral peripheral-lighting contract package; implementation and device transport must remain in owning services/adapters. |
| `aurea-font-client` | `aurea-desktop-api`, `aurea-font-services`, `libc`, `zbus` | Client adapter; dependency on the Font Service crate may couple client contracts to service implementation types and needs type-level review. |
| `aurea-quicklook` | `aurea-conspectus-core`, `aurea-conspectus-office` | Cross-domain preview contract/implementation dependency; verify whether Quick Look consumes public file-inspection contracts or private Conspectus implementation types. |
| `aurea-ui-paint` | `aurea-font-services`, `aurea-font-client`, `aurea-desktop-api`, `harfrust`, `skrifa`, `swash`, `unicode-segmentation` | Shared renderer-independent paint/text service; font shaping dependencies are expected, but service/client/API coupling and resource ownership need review. |
| `aurea-wayland-drag-drop` | `aurea-desktop-api`, `wayland-client`, `libc` | Wayland protocol adapter; protocol details must remain outside neutral drag/drop contracts. |
| `aurea-capture` | none | Capture core is currently dependency-light. |
| `aurea-clipboard` | `aurea-desktop-api`, `aurea-storage`, `nix` | Service implementation depends on the broad contract crate and storage abstractions; inspect whether OS socket details are correctly confined to its transport adapter. |
| `aurea-color` | `aurea-desktop-api`, `lcms2`, `sha2` | Domain implementation includes color-management mechanism dependencies; public ICC/profile value contracts need clear ownership. |
| `aurea-desktop-api` | `unicode-segmentation`, `aurea-capture`, `serde`, `zeroize` | The dependency on the capture crate is the clearest potential contract-direction inversion and requires type-level tracing. |
| `aurea-font-services` | none | Renderer-independent service package is currently dependency-light. |
| `aurea-notification-client` | `aurea-desktop-api`, `zbus` | Freedesktop notification client/transport binding. Besides publish/dismiss it can deliver `ActionInvoked` and `NotificationClosed` for the notifications it published (`events()`, on its own bus connection; signals about other applications' notifications are dropped). |
| `aurea-notifications` | `aurea-desktop-api` | Notification domain implementation depends on the transitional contract container. |
| `aurea-power-manager` | `aurea-desktop-api`, `zbus` | Power implementation and D-Bus adapter are currently in one package boundary; inspect whether separation is justified by lifecycle/security rather than split mechanically. |
| `aurea-push` | `serde_json`, `ureq` (optional, feature `ntfy`, on by default) | Registrations, endpoints, manager and the `PushTransport` contract need neither dependency; the ntfy event parser and HTTP stream transport sit behind the `ntfy` feature, so the policy core builds without any network or JSON dependency. Moving the provider into its own crate remains open. |
| `aurea-storage` | none | Backend-neutral storage contracts are dependency-light. |
| `aurea-text-services` | `aurea-desktop-api` | Text service depends on the transitional contract container. |
| `aurea-wayland-clipboard` | `aurea-desktop-api`, `wayland-client`, `libc` | Wayland protocol adapter; protocol/client details must remain outside the neutral Clipboard domain contract. |

This table is a direct-manifest snapshot, not a complete transitive dependency
graph and not a judgement that every dependency is wrong. In particular,
external transport or system-library dependencies can be legitimate inside
an adapter or service implementation. The review question is whether they
leak into public contracts or create a reverse dependency on an implementation.

### Immediate conclusions

- The transitional `aurea-desktop-api` is a dependency hub for several
  service and adapter crates. Domain extraction must therefore update
  consumers as a coordinated migration, not merely move source files.
- `aurea-capture` is dependency-free but is referenced by the shared contract
  crate. Trace the exact types before deciding whether capture contracts
  should move into a dedicated capture API package or whether the existing
  crate already is that public contract.
- Clipboard, Notifications, Power and Text already have identifiable
  implementation packages. Their contracts should be separated from their
  providers/transports only where the current source proves a real boundary.
- No package should be split solely because its manifest has an external
  dependency. A provider adapter may legitimately depend on D-Bus, Wayland,
  libinput or a platform library while its public domain API remains neutral.

The next remaining work in this block is type-level consumer tracing for the
foundation candidates and the compositor/runtime contracts, followed by a
reviewed domain ownership matrix. No package extraction is authorized yet.


## Type-level consumer trace — composition and capture (25 December 2026)

This section records a source-level trace of the public types and direct
consumers. It is an architectural inventory only; no source code was moved
or changed.

### 1. Legacy compositor composition contracts

The following declarations are defined at the root of
`aurea-desktop-api/src/lib.rs`:

| Type | Current responsibility | Direct source consumers found | Disposition |
|---|---|---|---|
| `CompositorFactory` | Creates a compositor service from a large dependency bundle | `Aurea-Shell/aurea-shell/src/app.rs`, `app/compositor_worker.rs`, `components/aurea-desktop/src/compositor_factory.rs` | Retire after Shell startup is migrated to AURORA service composition; not a domain API |
| `CompositorCreateInfo` | Transfers Shell-owned controllers and receivers into compositor construction | Same three paths; constructed in `app.rs`, consumed by worker/factory | Remove as a unit after each dependency is assigned to its owning service |
| `CompositorService` | Runs compositor loop | `components/aurea-desktop/src/compositor_factory.rs`; worker invokes `run` | Replace with explicit Wayland/compositor service lifecycle; the legacy trusted input-method hook has been retired |
| `ShutdownSignal` | Shared atomic boolean used by the compositor worker | `Aurea-Shell/aurea-shell/src/app.rs` and `app/compositor_worker.rs` | Do not preserve merely because it sits beside compositor traits; define shutdown/cancellation semantics in AURORA runtime only if shared by multiple services |

**Important coupling detail:** `CompositorCreateInfo` is not a neutral
service-registration object. It bundles Dock, application menu, display
color, desktop interaction, input settings receivers, tiling, text insertion
and Clipboard provider values. Those values have distinct owners and
lifecycles. Replacing the struct with a differently named mega-struct would
preserve the same architectural defect.

**Migration order:** first identify the owner and lifecycle of every field;
then wire each owning service through AURORA composition; migrate Shell
startup and readiness; migrate the trusted input-method capability transfer;
only then remove the four legacy root declarations and their imports.
No deletion is authorized by this inventory alone.

### 2. Capture dependency: exact reason and boundary

The dependency in `aurea-desktop-api/Cargo.toml` is currently used directly
by `aurea-desktop-api/src/application/mod.rs`, which publicly re-exports
capture-domain types from `aurea_capture`. It is also used by two local
application adapters:

- `application/capture_guard.rs` imports capture request, coordinator,
  permission grant, session and source-controller types to implement an
  authorized capture provider.
- `application/capture_worker_authorizer.rs` imports capture request,
  session and worker authorization types to adapt the application permission
  broker to the capture worker authorization contract.

The dependency is therefore not an accidental unused manifest entry. It
exists because the application API currently exposes and adapts capture
domain contracts.

**Ownership decision:** capture session, frame, source and worker contracts
belong to the Capture domain. Application permission policy belongs to the
Application/Security domain. The current direct dependency is explainable
for the two adapter modules, but the broad public re-export from
`application/mod.rs` makes the Application API appear to own Capture types
and spreads the dependency to its consumers.

**Target boundary:** keep `aurea-capture` as the owner of capture-domain
types. Keep the permission-broker adapter at a deliberate integration
boundary (a focused application-capture integration crate or an explicitly
named adapter module, chosen after tracing its consumers). Avoid re-exporting
all capture types as if they were native Application API types. Do not remove
the dependency until these adapters and their downstream consumers have been
migrated.

The public Capture exports observed in `application/mod.rs` are:
`AudioCaptureMode`, `CaptureFrame`, `CaptureFrameInbox`,
`CaptureFrameSubmitError`, `CaptureInboxError`, `CaptureKind`,
`CapturePixelFormat`, `CaptureRequest`, `CaptureSessionId`,
`CaptureSourceController`, `CaptureSourceError`, `CaptureTarget`,
`CaptureTimestamp` and `DisplayId`. This list describes the current
re-export surface, not a recommendation to move all of these types into
Application API.

### 3. AURORA runtime foundation: what is present and what remains unproven

The runtime crate root currently exports `AuroraRuntime`, `RuntimeError`,
`ServiceId`, `ServiceLifecycle`, `ServiceRegistration` and
`ServiceState`. Its manifest has no external dependencies.

The inspected `RuntimeError` variants cover invalid/duplicate service IDs,
empty registration, missing required dependencies, dependency cycles,
startup failure with rollback failures, shutdown failures and invalid
lifecycle transitions. This is a useful runtime-owned lifecycle error
surface; it is not evidence of a complete universal error metadata model.

The current public runtime exports do not, by themselves, establish:
- a versioned identity for each service contract;
- runtime-generation identity for stale-handle rejection;
- cross-service request correlation and cancellation;
- common event sequence/source metadata;
- capability descriptors and authorization semantics;
- a readiness contract that distinguishes registered, initialized,
  operational and degraded states.

These remain design gaps to inspect against the actual runtime implementation
and service consumers before adding foundation types. Do not add generic
wrappers for these concepts until their cross-service semantics and ownership
are demonstrated.

### 4. Ownership matrix and next extraction sequence

| Concern | Authoritative owner | Integration boundary | Do not place in |
|---|---|---|---|
| Service registration, dependency ordering, lifecycle and rollback | AURORA Runtime | Service registration/composition root | Desktop domain API |
| Wayland server lifecycle and compositor execution | Wayland/Compositor service | Runtime-managed service interface | Generic desktop API root |
| Dock, display color, tiling, text insertion and input settings | Their respective domain services | Explicit service contracts/events | One compositor creation bundle |
| Trusted input-method connection | Retired compatibility path; future endpoint requires an approved consumer | None in current production source | General-purpose compositor factory API |
| Capture session, frames, source and worker contracts | Capture domain | Capture source adapter | Application API re-export surface |
| Capture authorization and user consent | Application/Security domain | Capture authorization adapter | Capture core |
| Common cancellation/readiness/correlation primitives | AURORA foundation, only if semantics are genuinely shared | Runtime and service contracts | Any single domain by default |

Recommended next sequence:
1. Trace every `CompositorCreateInfo` field to its producer, consumer and
   owning service; produce a field-by-field migration map.
2. Trace the public Capture re-exports to all consumers, then isolate the
   Application permission adapter without moving Capture ownership.
3. Inspect the complete AURORA runtime implementation and its registrations
   before specifying service identity, readiness, generation and cancellation.
4. Only after those maps are reviewed, propose the smallest API extraction
   sequence. Keep all changes on `main`.

**Validation policy:** this work was performed by reading source and searching
repository references. No build, test, CI, ISO or hardware validation was
run, in accordance with the active migration restriction.


## Field-by-field trace — legacy CompositorCreateInfo (25 December 2026)

### Evidence boundary

The struct is declared in
`Aurea-APIs/aurea-desktop-api/src/lib.rs` and instantiated in
`Aurea-Shell/aurea-shell/src/app.rs`. The old compositor implementation
was deliberately deleted earlier. Consequently, this trace can identify
the Shell producer, concrete contract type and intended owning domain, but
cannot claim to have re-identified the deleted compositor's internal field
consumers. Any such consumer mapping must be recovered from surviving
service contracts and rebuilt explicitly; it must not be guessed.

### Field ownership matrix

| Field | Shell-side producer / current type | Target owner | Migration note |
|---|---|---|---|
| `application_menus` | `interaction_sender.application_menu_controller()`; `ShellRuntime::attach_application_menu_controller()` stores the controller and `publish_application_menu()` can publish a request | Application Menu domain / Human Interfaces presentation; application remains command owner | Source search found no caller of `publish_application_menu()` and no native compositor consumer. `ApplicationMenuBarRequest` is constructed only in tests. The selected desktop IPC is the D-Bus session bus, but the existing `org.aureaos.Desktop1.ContextMenus1` interface is specifically for contextual menus and is not a menu-bar transport. The application API architecture still records authenticated runtime identity resolution and D-Bus service adapters as unimplemented; the Terminal guide likewise says no menu transport exists. Do not route this through Wayland or reuse `ContextMenus1`. Identity foundation audit: reuse `aurea-security::LinuxSessionBusCallerResolver`, already composed from the session-bus credential provider, pidfd-backed process identity, logind session ownership and the protected installed-application catalog. Its output is `AuthenticatedApplication` (application ID, session ID and declared capabilities), but it does not itself retain the unique D-Bus sender as a routable application-instance endpoint. The menu service must read the sender only from the incoming message header, resolve it with this resolver, and bind the resulting authenticated identity to that exact unique sender for publication ownership and unicast invocation delivery; disconnect/name-owner loss must invalidate that binding and pending invocations. Do not reuse the notification bus's shared-unverified fallback for menu publication: identity failure must reject the request. Remaining prerequisites: separately specified bounded menu-bar publish/clear and invocation-delivery contract; Shell producer; native scene/presentation consumer. Keep the transitional field intact until a real end-to-end path exists. |
| `display_color` | `DisplayColorController::new()`; `DisplayColorController` | Display / Color services, with explicit split of display policy and color management | Shell currently shares a clone with its runtime and transfers the value. Define service ownership and event direction before removing the shared controller. |
| `dock_presentation` | `DockPresentationController::new()` | Dock service | Dock presentation state is not a compositor dependency. The compositor may later consume semantic surface/window requests, not own Dock policy. |
| `dock_windows` | `DockWindowsController::default()` | Dock service / Window Management integration | Separate Dock's view of windows from authoritative window lifecycle and focus state. |
| `dock_previews` | `DockPreviewController::default()` | Dock service / Window preview capability | Preview production may require compositor capture, but preview policy and Dock UI remain Dock-owned. Define a narrow authorized preview source contract. |
| `dock_system_status` | `DockSystemStatusController::default()` | System Status service, consumed by Dock | Status collection must have one system-status owner; Dock receives snapshots/events. |
| `dock_favorites` | `DockFavoritesController::default()` | Dock service / application catalog integration | Favorite ordering and persistence belong to Dock/application integration, not compositor lifecycle. |
| `applications` | `DesktopApplicationsController::default()` | Application Catalog / Launcher and Dock integration | Application discovery and launch authority must remain in the application domain. |
| `interactions` | `desktop_interaction_channel()`; `DesktopInteractionSender` | Split by semantic domain; presentation adapter owned by Shell/Human Interfaces | This sender is a broad mixed channel. Do not move it wholesale into another mega-service. Trace each request/event separately. |
| `touchpad_settings` | `touchpad_settings_channel()`; receiver of `TouchpadSettingsCommand` | Input service — Touchpad | Settings commands belong to the AureaOS input service and its device-neutral policy. |
| `touchpad_gesture_profiles` | `touchpad_gesture_profile_channel()`; receiver of `TouchpadGestureProfileCommand` | Input service — Gesture Profiles | Keep profile selection/policy with Input; backend adapters translate to hardware capabilities. |
| `pointer_settings` | `pointer_settings_channel()`; receiver of `PointerSettingsCommand` | Input service — Pointer | Pointer preferences and normalization belong to Input, not compositor startup. |
| `pen_settings` | `pen_settings_channel()`; receiver of `PenSettingsCommand` | Input service — Tablet/Pen | Pen identity, pressure and mapping remain Input-owned; display mapping is an explicit dependency. |
| `touchscreen` | `touchscreen_channel()`; receiver of `TouchscreenCommand` | Input service — Touchscreen | Touch device policy and calibration belong to Input; output topology is consumed through Display contracts. |
| `desktop_pointer_behavior` | `desktop_pointer_behavior_channel()`; receiver of `DesktopPointerBehaviorCommand` | Input service, with Shell/Desktop policy as a consumer | Separate user-facing behavior policy from low-level pointer event processing. |
| `tiling_settings` | `TilingSettingsController::default()` | Window Management / Tiling service | Tiling policy belongs with window management. Compositor receives resulting layout/window operations, not the settings controller. |
| `text_insertion` | `text_insertion_channel()`; `TextInsertionReceiver` | Text Input service / Input Method integration | Text insertion and input-method protocol lifecycle require an explicit service boundary and trusted client capability. |
| `clipboard` | `clipboard_services::attach(...)`; `Arc<dyn ClipboardProvider>` | Clipboard service | Clipboard remains the sole owner of clipboard state. Wayland data-device is a protocol adapter; do not pass a generic Clipboard provider into compositor construction as a catch-all dependency. |

### Structural findings

1. **The bundle mixes control planes and data planes.** Settings commands,
   state controllers, application catalog operations, display policy,
   protocol capabilities and a Clipboard provider are transferred through
   one constructor. These have different trust, lifetime and event semantics.
2. **The Shell currently creates many domain controllers.** This does not
   prove Shell should own their authoritative state. The composition root
   may construct services, but ownership must move to the service that
   enforces each domain's invariants.
3. **Some fields are integration views, not independent services.** Dock
   windows/previews/system status and application catalog values should be
   narrowed to explicit read models or commands. Avoid creating a separate
   daemon for every struct.
4. **Input settings are fragmented by device category in the constructor.**
   The target Input service may expose focused subcontracts, but must retain
   one AureaOS-owned authority for device identity, layout and normalized
   input semantics.
5. **The Clipboard field is especially misplaced.** A compositor should
   participate in Wayland data-device protocol handling, while the
   Clipboard service owns selection state and policy. The protocol adapter
   must not create a second clipboard authority.
6. **Trusted input-method connection is outside this struct.** It is handed
   off separately by `CompositorService` and the Shell worker. It needs a
   dedicated, authenticated service capability path, not a field added to a
   replacement mega-struct.

### Target composition shape (conceptual, not a code proposal)

The AURORA composition root should register and connect focused services
through explicit contracts:

- Input owns input devices, settings and normalized events.
- Display owns outputs/topology; Color owns color profiles and transforms,
  with a defined Display integration contract.
- Window Management owns window/workspace/focus/tiling policy.
- Wayland/Compositor owns protocol server lifecycle, surface integration and
  compositor execution; it consumes only the contracts required to realize
  those domain decisions.
- Dock, Application Catalog, Clipboard and Text/Input Method retain their
  domain ownership and communicate through semantic commands, snapshots,
  events or narrow capabilities.
- Shell/Human Interfaces presents state and collects user intent; it is not
  the authoritative owner of every system service it constructs today.

This is not a request to create all listed services as daemons. A service may
be an in-process AURORA component if that is the correct lifecycle and
security boundary.

### Migration sequence derived from the trace

1. Split `desktop_interaction` by semantic owner, preserving only a
   presentation-facing adapter for Shell/Human Interfaces.
2. Establish Input service ownership for the six input-related command
   receivers and define how device backends subscribe to policy changes.
3. Establish Display and Color contracts, then remove the shared
   `DisplayColorController` from compositor construction.
4. Move Dock, application catalog, system-status and tiling state behind
   their domain contracts; expose only the minimum window/surface operations
   needed by the Wayland service.
5. Define Text/Input Method capability handoff and Clipboard protocol
   integration as separate, explicit contracts.
6. Replace Shell's compositor worker with AURORA service registration,
   dependency ordering, readiness and reverse-order shutdown.
7. Delete `CompositorCreateInfo`, `CompositorFactory`,
   `CompositorService` and the obsolete worker only after no source consumer
   remains.

No source implementation was changed by this analysis. The matrix is a
reviewable ownership proposal, not an instruction to instantiate 19 services
or to mechanically move 19 fields.


## Current Cargo API package inventory — 1 January 2027

Direct manifests and the workspace root currently identify **20 packages under
`Aurea-APIs`**. This supersedes the historical 13-package snapshot above.
The inventory below is a package-boundary review, not a declaration that all
contracts are final or production-ready.

| Package | Current role inferred from manifest | Direct internal dependency / boundary concern |
|---|---|---|
| `aurea-appearance-client` | Appearance client and XDG Settings portal adapter | Depends on `aurea-desktop-api`; portal transport remains adapter-owned. |
| `aurea-capture` | Capture session contracts and coordination core | Dependency-light; exact types re-exported by `aurea-desktop-api` must be traced. |
| `aurea-color` | ICC inspection and color-management service | Depends on broad desktop API; verify ICC domain types are not coupled to Shell presentation. |
| `aurea-desktop-api` | Transitional shared desktop contract crate | Depends on `aurea-capture`; root still exposes compositor composition abstractions. |
| `aurea-device-lighting` | Hardware-neutral peripheral lighting contracts | Dependency-light; provider and transport ownership need separate mapping. |
| `aurea-clipboard` | In-process clipboard service core | Depends on desktop API and storage; IPC/socket boundary must remain separate from domain contract. |
| `aurea-quicklook` | Quick Look file preview contract/integration | Depends on Conspectus core and office packages; confirm whether it is an API or a consumer-facing feature facade. |
| `aurea-app-window` | Application window model | Neutral core; verify it does not duplicate compositor-owned runtime state. |
| `aurea-app-window-wayland` | Native Wayland application-window adapter | Depends on app-window and Wayland client stack; transport-specific details are correctly isolated here in principle. |
| `aurea-ui-paint` | Shared software painting and shaped text | Depends on font service/client and desktop API; verify rendering contracts versus service authority. |
| `aurea-notification-client` | Freedesktop notification client adapter | Depends on desktop API and zbus; keep foreign protocol mapping outside notification policy. |
| `aurea-notifications` | Notification service core | Depends on desktop API; trace provider contracts and authorization at the service boundary. |
| `aurea-push` | UnifiedPush registration/distributor core and optional ntfy transport | No desktop API dependency; transport feature is currently enabled by default. |
| `aurea-wayland-clipboard` | Wayland data-device client adapter | Depends on desktop API and Wayland client; must not become clipboard authority. |
| `aurea-wayland-drag-drop` | Wayland drag-and-drop client adapter | Depends on desktop API and Wayland client; distinguish protocol adapter types from semantic DnD contracts. |
| `aurea-storage` | Backend-neutral persistence contracts | Dependency-light; service-specific schemas and authorization remain outside generic storage. |
| `aurea-text-services` | Renderer-independent text/emoji/typography service | Depends on desktop API and font services; verify it consumes canonical text and font contracts without duplicating catalog authority. |
| `aurea-font-services` | Font catalog and fallback service core | Dependency-light; canonical system resource authority. |
| `aurea-font-client` | Application client for FontCatalog1 | Depends on desktop API, font services and zbus; verify the IPC contract and resource-handle lifetime. |
| `aurea-power-manager` | Power management service core and D-Bus adapter | Depends on desktop API and zbus; inspect whether core/transport separation is needed for ownership and testability. |

### Immediate source-backed boundary issues

- `aurea-desktop-api` is still a transitional multi-domain crate; its root
  exposes 30+ domain modules and legacy compositor composition types.
- `aurea-desktop-api` depends on `aurea-capture` and re-exports capture
  types. This is a real contract dependency, not yet proven to be an
  inversion; the producer/consumer trace must determine whether the
  capture-domain crate is already the canonical API or is partly an
  implementation package.
- `aurea-ui-paint` directly depends on both `aurea-font-services` and
  `aurea-font-client`. The ownership of local shaping resources versus
  remote catalog authority must be explicit; no second global catalog may
  emerge in the renderer.
- `aurea-text-services` depends on font services. The direction is plausible
  for text fallback, but its API must not take over font resource ownership.
- `aurea-quicklook` depends on Conspectus implementation crates. This may be
  appropriate for a feature facade, but it should not be advertised as a
  foundational cross-domain API without an explicit consumer/owner trace.
- The manifest alone cannot establish whether the zbus/Wayland dependencies
  are properly isolated; public type exports and call paths still require
  source-level inspection.

## Current API block checkpoint — 1 January 2027

The provider lifecycle and system policy contracts have advanced since the
25 December source inventory. This checkpoint does not retroactively mark the
whole API block complete.

The following work remains mandatory before API closure:

1. Re-inventory every current `Aurea-APIs` Cargo package and compare its
   manifest, exported public surface and consumers. The 13-package manifest
   snapshot above is historical and must not be used as the current package
   count.
2. Trace every public type in the transitional
   `aurea-desktop-api` crate to its producer, consumers, authority, transport
   representation and lifecycle. The 25 December source count and module
   list are historical.
3. Resolve the legacy root-level `CompositorService`,
   `CompositorFactory`, `CompositorCreateInfo` and `ShutdownSignal`
   composition boundary without replacing it with another dependency bundle.
4. Trace the `aurea-capture` dependency and decide the correct ownership of
   capture request/result types without introducing a reverse dependency.
5. Define cancellation and completion semantics only where actual cross-domain
   consumers require the same contract; retain domain-specific event/error
   semantics where they differ.
6. Connect the canonical policy and provider lifecycle to each owning service
   adapter, including operation-time authorization and bounded subscriptions.
7. Reconcile each crate README and architecture document with the actual
   implementation; remove duplicated or contradictory status statements.
8. Keep tests/builds outside this refactoring block as requested. API closure
   requires a source-level audit and an explicit later conformance campaign,
   not an unsupported claim of runtime validation.

No Fonts/Emoji implementation work is authorized until this API block is
explicitly closed.


## Notifications authorization and producer binding — source-backed

The notification transport now composes the existing identity and permission
authorities at the actual D-Bus method boundary:

- `NotificationsInterface` passes the incoming message header to its caller
  resolver; caller identity is never accepted from the request payload.
- `PlatformCallerResolver` resolves the unique sender through
  `LinuxSessionBusCallerResolver::resolve_with_peer`, retains the pidfd-backed
  caller context, checks that the installed manifest declares
  `ApplicationCapability::Notifications`, and verifies that the process is
  alive before and after broker work.
- The resolver requests a session-scoped `Notifications` grant through the
  session-wide `PermissionBroker`. The existing Shell consent adapter handles
  the first request; a grant is not inferred from transport success.
- Only after a current active grant is confirmed does the adapter derive
  `NotificationSource` from the authenticated application ID. The manager
  continues to enforce producer ownership, rate limits and policy.
- Both `Notify` and `CloseNotification` pass through this authorization
  boundary. Production startup fails closed if trusted identity sources or
  the shared broker are unavailable; the former shared unverified identity
  fallback is removed. The fixed resolver in the private-bus test is an
  explicit test seam only.

Replacement ordering was also corrected: the new notification is published
before the old one is dismissed. If publishing fails or policy suppresses it,
the old record remains. Suppression now returns `NotificationError::Suppressed`
instead of returning an identifier for a record that was never stored.
The old freedesktop numeric identifier is retained only if dismissal of the
old record succeeds; otherwise the new notification receives a fresh ID.

This closes the previously documented missing authorization composition for
the Shell notification transport, but does not make the entire notification
product complete. The general-purpose `org.aureaos.PermissionBroker1`
D-Bus interface and application SDK request/list/revoke client are still
missing. Native Wayland presentation, durable history and end-to-end
lifecycle validation remain outstanding. No test or build has been run for
these source changes, in accordance with the current block-development rule.

## Provider lifecycle conformance — Input registry trace

A direct source search on 1 January 2027 finds the shared
`VersionedProvider` trait and `ProviderLifecycleManager` definition, but no
production `impl VersionedProvider` and no production construction/use of
`ProviderLifecycleManager`. The common lifecycle layer is therefore a
contract and client-side state machine, not yet a runtime-wide provider
implementation framework.

Input already has its own domain contract:
`InputDeviceProvider::snapshot_and_subscribe`. The
`PointingDeviceService` implementation captures the device inventory and
registers the event sender while holding the same registry mutex used for
mutations. This correctly closes the snapshot/subscribe lost-event race and
must be preserved; replacing it with separate `devices()` and `subscribe()`
calls would regress correctness.

However, this Input implementation is not equivalent to the shared lifecycle
contract:

- it returns an unversioned `Vec<InputDeviceDescriptor>` and domain events,
  not a `ProviderSnapshot` with provider identity, contract version and
  monotonic provider generation;
- it uses an unbounded standard-library MPSC channel and has no active
  subscription cap or `ResourceLimit` result;
- the trait returns an empty snapshot and a receiver if the registry mutex is
  poisoned, which does not distinguish an unavailable provider from a valid
  empty device inventory;
- its subscriber list is cleaned when a publication observes a closed
  receiver, but there is no explicit subscription lifecycle or capacity
  policy.

These are concrete differences, not proof that the Input domain is unsafe in
its current in-process use. The correct migration is to retain Input's
atomic snapshot/event semantics and device-specific event types, then add a
bounded/versioned adapter at the provider boundary. The adapter must define
what happens on lock poisoning, subscription exhaustion, generation overflow,
reconnect and authorization changes. Do not force backend device-instance
generations to become provider generations: they describe different scopes
(device connection versus provider snapshot revision).

Before implementing the adapter, inspect the other Input inventory owners
(keyboard and pointing services) and the actual consumer subscriptions so the
provider boundary covers the authoritative combined inventory rather than
only `PointingDeviceService`. No shared lifecycle implementation should be
claimed complete until that owner and consumer graph is established.


## Input ownership matrix — keyboard versus pointing inventory

The complete source trace reveals an important ownership split that must be
resolved before adding a versioned provider adapter:

- `aurea-input-linux::discovery::describe` can produce descriptors for
  keyboard-only devices, pointing devices and composite devices. It records
  keyboard capability in the generic descriptor and distinguishes
  `InputDeviceKind::Keyboard` and `Composite`.
- `aurea-input::PointingDeviceService` explicitly accepts only Mouse,
  Touchpad, Tablet, TabletPad and Touchscreen. Its own registry tests confirm
  that a Keyboard descriptor is rejected. Therefore this service is not the
  authoritative inventory for all discovered input hardware.
- `aurea-input` has a separate `keyboard` module, but its current public
  responsibilities are logical seat key ownership, keyboard identification
  and keyboard layout selection. `KeyboardSeatManager` tracks pressed-key
  ownership by `DeviceInstanceId`; it is not a physical keyboard discovery
  registry and does not expose `KeyboardDeviceProfile` snapshots/events.
- The API already defines `KeyboardDeviceProfile` (form factor, connection,
  geometry and positively observed features), but the inspected Input service
  exports do not show a production owner that associates these profiles with
  discovered keyboard descriptors or publishes their lifecycle.

This means the existing `InputDeviceProvider` name currently overstates the
scope of its only production implementation: it is a pointing-device
inventory. The Linux discovery layer recognizes keyboards, but the inspected
registry drops keyboard-only descriptors and composite devices. Keyboard
logical seat state is managed elsewhere, with no demonstrated bridge from
physical discovery to the public keyboard profile contract.

Do not simply broaden `PointingDeviceService::connect` to accept keyboards.
That would mix a pointing-specific manager with keyboard profile enrichment,
seat ownership and composite-device semantics. The next implementation design
must establish one authoritative physical-device inventory owner (or an
explicit parent coordinator with dedicated keyboard and pointing registries),
then define how composite devices are represented without duplicating one
physical device or losing per-capability ownership. The existing pointing
service may remain a focused sub-manager.

The inventory must preserve the existing generation-aware device identity,
strict event sequencing and atomic snapshot/subscription guarantees. It must
also define profile enrichment timing: a device may be discovered before its
keyboard feature profile is known, so profile updates need a domain event and
must not be misrepresented as a disconnect/reconnect. Provider generation
must remain distinct from per-device connection generation.

No production consumer should treat a keyboard layout preference as physical
device discovery or infer features from vendor/product names. Until the
physical owner and consumer graph are identified, the shared VersionedProvider
adapter is intentionally deferred for Input; adding it now would version an
incomplete inventory.

## Input composition trace — Linux discovery, inventory and compositor worker

**Update — 1 January 2027:** a further source trace follows the Input
contracts from native libinput discovery into the current desktop composition.
This is an architecture finding, not an implementation change.

### Native discovery and descriptor classification

`aurea-input-linux::discovery::describe` classifies libinput devices as
Keyboard, Composite, Tablet, TabletPad, Touchpad, Touchscreen or Mouse.
For a composite device it retains the keyboard capability together with the
pointer/touch/tablet capabilities in one descriptor. The discovery layer
therefore already recognizes physical keyboard and composite hardware; the
missing piece is not classification.

The same module exposes stable runtime input-node IDs and a separate
privacy-preserving persistent keyboard identity derived from hardware vendor,
product and physical path. These identities have different purposes and must
not be collapsed: the runtime ID identifies a currently observed input node,
while the persistent identity is intended for restoring a keyboard profile.

### Inventory owner and backend boundary

`aurea-input::registry::PointingDeviceService` is explicitly documented as
the hardware-neutral inventory for mouse, touchpad, touchscreen and tablet
devices. Its admission predicate rejects Keyboard and Composite. Its
`InputDeviceProvider` implementation is the only production implementation
found by the repository search; other implementations found are test doubles.

The production source search did not find a construction of
`PointingDeviceService::new` outside its own unit tests, nor a production
consumer wiring this provider into the desktop composition. This means the
domain-specific provider contract and its registry implementation exist, but
the current repository evidence does not establish a live settings/service
composition for that provider.

The Linux crate exports discovery, ingress, device registry, backend and
keyboard processing components. Its keyboard path includes
`LinuxKeyboardEventProcessor`, `LinuxKeyboardSeatRouter` and the logical
`KeyboardSeatManager`. The processor tracks active device generations from
ordered ingress messages and translates key transitions through one seat XKB
state. This is a working keyboard event-processing layer, but it is not a
public physical-device inventory: it does not publish keyboard descriptors,
profile-enrichment updates or a provider snapshot/event stream.

### Current desktop worker composition

The inspected `components/aurea-desktop/src/composition/worker_entry.rs`
receives `CompositorCreateInfo` and retains it as `_dependencies`, then
creates the native Wayland runtime and proceeds with Session and Display
ownership. The inspected worker body does not consume an Input controller,
start `LinuxInputBackend`, or attach an Input device inventory/event source.
The current compositor worker therefore does not prove that the discovered
Linux keyboard or pointing devices are connected to the native Wayland seat.

This finding is consistent with the separate trusted-input endpoint
documentation: the native Wayland seat advertises no pointer, keyboard or
touch capability until the corresponding Input event path, resource lifecycle
and focus delivery are connected. A logical keyboard seat manager alone is
not sufficient evidence of a usable Wayland keyboard capability.

### Architectural decision

Do not widen `PointingDeviceService` to accept Keyboard or Composite. That
would change its domain responsibility and still would not solve the missing
production composition.

The next design must establish one authoritative physical Input inventory
and one composition owner for it. It must explicitly define:
- how the Linux discovery/backend publishes additions, removals and capability
  changes into the authoritative inventory;
- how keyboard, pointing and composite devices are represented without
  duplicating a physical device or losing its individual capabilities;
- how profile enrichment (including keyboard geometry and persistent profile
  identity) updates an existing descriptor without faking disconnect/reconnect;
- how per-device connection generations remain distinct from provider snapshot
  generations and from event sequence numbers;
- how atomic snapshot-and-subscribe, bounded/coalescible notifications,
  subscriber lifetime, poisoned-state errors and reconnect snapshots work;
- how the compositor worker owns the Input source, dispatches events to the
  Wayland seat and tears the source down before Session/runtime teardown;
- how trusted settings consumers obtain the provider without becoming a
  second inventory owner.

No generic `VersionedProvider` adapter should be added until this domain
owner and its live consumers are established. The existing Input-specific
atomic snapshot/event semantics must be preserved and then mapped deliberately
to provider generations and bounded invalidations. Do not treat an empty
snapshot caused by a poisoned lock as a valid empty hardware inventory.

**Status:** Input API and Linux backend contain meaningful domain primitives,
but authoritative all-device inventory and end-to-end compositor composition
remain unproven in the current source. Input is not ready to be declared
runtime-conformant or complete.

## Input-to-Wayland delivery trace — protocol adapter and missing event consumer

**Update — 1 January 2027:** the Input-to-seat boundary has now been checked
against the native Wayland seat API, Linux ingress and compositor source
registry. This is a source-backed integration assessment; no runtime code is
changed here.

### What the Wayland seat already owns

The native `aurea-wayland/src/seat/` module is a protocol delivery boundary,
not an Input policy owner. Its `WaylandCoreState` methods provide:
- keymap publication and keyboard repeat configuration;
- capability publication, refusing keyboard capability until a keymap exists;
- keyboard and pointer focus transitions;
- keyboard key/modifier delivery;
- pointer motion, button and axis delivery.

The seat dispatch layer binds client resources and rejects requests for
capabilities that are not currently advertised. The seat API therefore has
useful delivery primitives and conservative capability gating. It does not
perform hardware discovery, physical-device lifecycle, focus hit testing or
Input policy.

The seat architecture document explicitly records that nothing currently
calls these delivery methods. The methods' existence and protocol-level tests
do not establish a live connection to the Linux Input backend.

### What the Linux backend emits

`LinuxInputBackend` is a Calloop `EventSource`. It dispatches libinput and
emits generation- and sequence-bearing
`InputEventEnvelope<LinuxInputMessage>` values. Its shutdown contract
requires Calloop unregistration before libinput is destroyed; only then does
it finish the Session adapter's device-close accounting.

`LinuxInputIngress` distinguishes DeviceAdded, DeviceRemoved and normalized
input samples. It captures the device connection generation and event sequence
before delivery, preserving order and rejecting samples without an active
generation. The native device handle remains in the lifecycle message so the
consumer can describe and retire it in order.

The normalizer already maps keyboard keys, relative pointer motion, pointer
buttons and scroll, touch, supported gestures, tablet-tool and tablet-pad
events into device-neutral Input payloads. Its own documentation still lists
absolute pointer motion and switch events as requiring contracts/lineage work.
Do not infer that every hardware event family is fully routed merely because
the descriptor can advertise a broad device kind.

### The missing adapter is not another seat or event loop

The required translation path is:

1. The single compositor owner thread registers `LinuxInputBackend` in the
   existing Wayland/Calloop source registry.
2. The source callback forwards ordered envelopes to one Input consumer owned
   by the Input domain/composition boundary.
3. That consumer processes DeviceAdded/DeviceRemoved in order, owns live
   `input::Device` handles through `LinuxInputDeviceRegistry`, creates and
   retires descriptors in the authoritative physical inventory, and routes
   normalized samples through the correct keyboard, pointer, touch, gesture
   and tablet state machines.
4. A narrow Wayland adapter translates semantic seat-ready events and state
   into `WaylandCoreState` seat calls. It does not retain libinput handles or
   become a second Input inventory.
5. The composition owner unregisters the Input source before calling backend
   shutdown, completes Input device/session descriptor cleanup, and only then
   proceeds with Session/runtime teardown.

This is an ownership sequence, not approval to add a generic event bus. The
existing Calloop source registry is the transport integration point; the Input
domain retains event semantics and the Wayland seat retains protocol resources.

### Focus and coordinate ownership still need an explicit live consumer

The seat API accepts a focused `WaylandSurfaceId` and pointer coordinates
already transformed into the focused surface's coordinate space. It does not
compute hit testing or choose the focused surface. The compositor/windowing
integration must supply that result from the authoritative scene and focus
owner. Raw libinput deltas cannot be forwarded as surface-local coordinates
without the missing pointer-position/output-transform/hit-test path.

Keyboard events similarly require the active seat keymap and modifier state
from the Input keyboard processor. The keymap must be published before the
seat advertises keyboard capability. Capability publication must be derived
from successfully registered and usable event paths, not merely from a
discovered descriptor.

Touch is a separate explicit gap: the current Wayland seat rejects
`get_touch`, and the documented seat implementation does not advertise touch.
Input touch normalization does not create Wayland touch resources or delivery.

### Architectural decision and completion gate

Do not wire libinput directly into `WaylandCoreState`, and do not let the
protocol seat own device discovery or Input state. The missing unit is a
composition-owned, owner-thread Input consumer plus a narrow semantic
Wayland seat adapter, built on the existing source registry and existing
domain contracts.

Before this boundary can be considered complete, the design must prove:
- one owner for ordered Input consumption and all physical device handles;
- generation/sequence validation through the final dispatch point;
- device descriptor and profile publication with atomic inventory lifecycle;
- keyboard keymap/modifier/repeat delivery before capability advertisement;
- pointer coordinate transformation, hit testing, focus and button/axis delivery;
- touch and tablet capability policy matching actually implemented protocol
  resources (unsupported capabilities remain unavailable);
- focus clearing and synthetic release behavior on device removal, client
  destruction, suspend and Session Disable;
- Calloop source removal, backend shutdown, Session registration closure and
  partial-failure recovery in the required ownership order.

**Status:** the Linux provider and Wayland seat each expose substantial
primitives, but there is no production event consumer connecting them in the
current desktop worker. Input-to-Wayland remains an integration blocker; the
API block cannot yet be declared complete.



## Input focus and coordinate ownership — compositor router source trace

**Update — 1 January 2027:** the compositor source contains a more complete
Input-to-seat routing layer than the earlier seat-only trace established. The
previous statement that focus hit testing and pointer coordinate ownership
were wholly absent is too broad and is corrected here. The implementation
exists inside `aurea-compositor`; this does not establish that the Linux
backend is connected to it in production.

### Existing compositor ownership

- `InputRouter` owns the global pointer position and modifier tracker. It
  accepts neutral `InputEvent` values and a `WindowBridge` plus a `SeatPort`.
- `PointerPosition` tracks compositor-global coordinates across the logical
  rectangles published from enabled Wayland outputs. `publish_displays`
  converts each output through `aurea_wayland::logical_rect` and updates the
  router's allowed pointer areas after output publication succeeds. Negative
  output origins and gaps are represented; when the pointer falls in a gap,
  the current policy clamps it to the nearest display edge.
- `window_at` reads the WindowingService snapshot in stacking order, ignores
  minimized windows, and maps the global point to window-local coordinates.
  It resolves the associated Wayland surface through `WindowBridge`.
- `InputRouter` sets pointer focus and sends surface-local pointer motion,
  performs trusted click-to-focus, synchronizes keyboard focus from the
  WindowingService focused window, and forwards button, axis, key and modifier
  events through `SeatPort`. The WaylandCoreState implementation of that port
  is the protocol delivery adapter.
- The router is owned by `WaylandCompositorService`; `handle_input` is the
  runtime entry point. The runtime therefore has a concrete owner and a
  callable route from normalized InputEvent to seat delivery.

### Coordinate and focus limits still visible in source

The current hit test subtracts the window geometry origin directly and treats
the resulting values as surface-local coordinates. The inspected path does
not demonstrate translation through a client-side subsurface tree, a
decoration/content inset, or any separate surface-origin transform. The
surface-tree snapshot API exists, but this router's hit-test path does not
consume it. Before extending the contract, the scene/window geometry invariant
must be checked against the actual mapped root-surface origin and any
server-side decorations; do not assume the window rectangle and root surface
coordinate space are interchangeable in every window state.

Output rectangles are already converted to logical compositor coordinates by
the Wayland output adapter. The pointer router uses those rectangles directly;
it does not independently apply output scale or transform a second time. This
avoids an obvious duplicate scaling step, but the source trace does not yet
prove every output rotation, fractional scale, mixed-scale boundary and
surface-local conversion end to end. Preserve the existing single conversion
owner and verify those cases in the later conformance campaign.

Keyboard focus has a concrete owner: WindowingService's focused WindowId is
mapped to a WaylandSurfaceId by WindowBridge and sent through
`set_keyboard_focus`. The runtime documentation requires synchronization
after map/close and other focus-changing operations. The source search in this
pass did not establish that every lifecycle mutation invokes that
synchronization hook; this must be traced at each map, unmap, destroy,
workspace switch and activation transition.

### Actual integration boundary and completion status

The compositor router is not the missing Input backend consumer. It is the
downstream consumer for already-normalized `InputEvent` values. The remaining
production gap is upstream: the repository's `AUREA-INPUT-BRIDGE.md` still
states that `aurea-input-linux` is not connected to `handle_input`, and the
desktop worker trace does not show registration of LinuxInputBackend or
delivery of its envelopes to this runtime entry point.

The next source-level trace must therefore focus on:
- who owns and registers the LinuxInputBackend EventSource on the compositor
  Calloop thread;
- how ordered InputEventEnvelope values are validated and converted into the
  InputEvent passed to handle_input, without dropping generation/sequence
  checks or device-removal releases;
- where the runtime publishes the initial keyboard keymap and seat
  capabilities, and how capability state follows successful backend lifecycle;
- whether every WindowingService focus/lifecycle transition calls
  sync_keyboard_focus;
- whether root-surface, subsurface and decoration geometry match the
  window-local to surface-local conversion currently used by hit testing;
- how output rotation, fractional scale and mixed-output transitions are
  validated without duplicating logical-coordinate transforms.

**Status:** pointer position, output-area ownership, window hit testing,
click-to-focus and keyboard-focus mapping are implemented in the compositor
router. They are not yet proven end-to-end with live Linux hardware because
the Linux backend-to-runtime event consumer remains unconnected. The API block
must not be declared complete on the strength of the router alone.



## Linux Input event-consumer and seat-capability composition — source trace

**Update — 1 January 2027:** the upstream native event lifecycle and the
desktop worker were compared directly. This pass confirms that the
compositor-side router is callable, but the production composition still
does not construct or register the Linux Input backend.

### What the native backend guarantees

`LinuxInputBackend` is a Calloop `EventSource` whose event type is
`InputEventEnvelope<LinuxInputMessage>`. Its ingress assigns a backend
instance identity, a per-device connection generation and ordered event
sequence before dispatch. DeviceAdded is emitted after activating its
generation; DeviceRemoved is emitted before retiring that generation; stale
samples without an active generation are rejected.

The source owns the libinput context and Session handle. Its shutdown refuses
to proceed while its Calloop token remains registered. After unregistration,
it drops libinput and asks the Session adapter to account for all close
callbacks. A failed close accounting result is not successful quiescence.
These lifecycle rules must be preserved by the future owner-thread
composition.

### Keyboard processor is a separate semantic stage

`LinuxKeyboardEventProcessor` consumes ordered Linux envelopes serially.
It tracks active device generations, delegates physical key ownership to the
shared `KeyboardSeatManager`, updates one seat XKB state, and produces
semantic `InputEventEnvelope<KeyboardEvent>` values. On DeviceRemoved it
retires the device through the keyboard router and generates final-owner key
releases. It also has explicit suspend/resume and guarded keymap replacement
semantics.

This processor is not the compositor event callback: it handles keyboard
messages and returns semantic keyboard envelopes to its caller. Non-keyboard
payloads are deliberately left for other consumers. The caller must therefore
coordinate one ordered stream across keyboard, pointer, touch, gesture and
tablet processing, while preserving the original device lineage and ensuring
that removal cleanup is not skipped.

The keyboard aggregate contract independently confirms that this processor
and the keyboard layout runtime have no production composition owner yet.
Do not collapse the native source, keyboard processor, device inventory and
Wayland router into one manager; their ownership and sequencing are distinct.

### Desktop worker and seat initialization findings

The current `components/aurea-desktop/src/composition/worker_entry.rs`
creates the Wayland runtime, registers Session and Display owners, installs
the DRM hotplug source, and runs the owner-thread dispatch/teardown loop.
The inspected worker does not construct `LinuxInputBackend`,
`LinuxKeyboardEventProcessor`, or an authoritative Input inventory, and
does not register an Input source. Its retained `CompositorCreateInfo`
does not supply a live Input event consumer.

A repository-wide source search for production calls to
`set_keyboard_keymap` and `set_seat_capabilities` found only the Wayland
seat implementation, its documentation and tests. No production composition
currently initializes the keymap or advertises pointer/keyboard
capabilities. The seat's guard correctly refuses keyboard capability without
a keymap, but the existence of that guard is not a production initialization
path.

### Required composition contract — no implementation guessed

The next implementation must identify a single owner-thread composition
boundary that:
1. creates the Session-backed LinuxInputBackend only after Session is ready;
2. registers the source on the compositor's existing Calloop registry;
3. consumes envelopes serially, preserving backend/device generations and
   event sequence through every domain processor;
4. routes keyboard messages through the keyboard processor and its shared
   KeyboardSeatManager, and routes non-keyboard messages through their
   authoritative Input managers;
5. translates semantic events into the existing compositor
   `handle_input`/seat path without feeding keyboard events twice or
   bypassing XKB state;
6. initializes and publishes the selected keymap before advertising keyboard
   capability, and advertises pointer capability only when its event path is
   active; unsupported touch/tablet capabilities remain unavailable;
7. on device removal, suspend, Session Disable and shutdown, clears focus and
   reconciles held buttons/keys before source removal and backend shutdown;
8. unregisters the Input source before backend shutdown, then completes
   Session device-close accounting before Session itself is closed.

The exact semantic handoff type and owner must be derived from the existing
Input/Keyboard contracts and the worker's lifecycle. Do not invent a generic
event bus, a second device-generation counter, or a new aggregate facade to
paper over the missing production owner.

**Status:** native ingress ordering, keyboard release reconciliation, backend
shutdown constraints, and compositor routing primitives exist. The production
worker still has no Input backend registration or event consumer, and no
production seat keymap/capability initialization was found. Input-to-Wayland
is therefore not runtime-conformant; the shared API block remains open.



## Session/Input shared authority and teardown seam — owner trace

**Update — 1 January 2027:** the Session owner and the concrete libinput
adapter were inspected to determine whether the missing Input composition can
reuse the existing authoritative seat without opening a second Session.

### Confirmed ownership and adapter behavior

- Desktop creates one `AureaSession` in `SessionOwner::register`, wraps it
  in `Rc<RefCell<AureaSession>>`, and registers its readiness source on the
  compositor's existing Calloop loop.
- `SessionOwner` keeps the shared Session reference private. It exposes
  device open/close operations, seat name, queued transitions and explicit
  close/unregister operations, but no current API to construct an Input
  adapter from the same shared Session.
- `AureaSessionInputAccess` already implements the correct Linux Input
  session adapter. It opens devices through the supplied shared
  `Rc<RefCell<AureaSession>>`, retains each `SessionDevice` token while
  libinput owns its duplicated descriptor, and returns that token to the same
  Session on close. It defers a close if the Session is temporarily borrowed
  and flushes deferred closes before admitting another device.
- `LinuxInputBackend::shutdown` requires Calloop unregistration first,
  destroys libinput, then calls `finish_close`. The adapter reports failure
  if registrations remain or deferred closes cannot be completed.

This is a sound existing ownership path. Input must use the exact Session
instance already owned by Desktop; it must not call `AureaSession::open()`
again, create a second libseat session, or keep a separate device-token
registry.

### Concrete missing seam

The two sides are individually implemented but are not yet composed:
`SessionOwner` owns the private `Rc<RefCell<AureaSession>>`, while
`AureaSessionInputAccess::new` requires that exact shared reference. No
production call constructs the adapter from SessionOwner, and the worker
still does not construct or register `LinuxInputBackend`.

The next API should be a narrow Session-owned participation boundary that
creates or lends the Input adapter while retaining Session ownership. It must
not expose the raw `Rc<RefCell<AureaSession>>` publicly as a general escape
hatch. The boundary needs explicit rules for:
- creation only after Session is open and the selected seat is known;
- one adapter instance bound to that Session and one Input backend lifecycle;
- Session Disable/Enable transitions and how Input stops admission, quiesces
  held keys/buttons, closes devices and resumes only after revalidation;
- source unregistration before libinput destruction and descriptor return;
- deferred close handling and diagnostics when a callback cannot borrow
  Session;
- partial initialization rollback and shutdown failure retention;
- final Session close only after every Input and Display participant has
  released its registrations.

### Transition coordination remains a separate requirement

SessionOwner collects Session events in the Calloop callback and exposes
them through a post-dispatch queue. The worker currently handles Display
teardown and Session source cleanup, but the reviewed composition does not
register Input as a Session participant. The documented worker contract also
states that Disable acknowledgement is immediate only while the participant
inventory is empty. That behavior cannot be reused once Input opens evdev
devices.

Do not treat the presence of the Session event queue as proof that Input is
paused or its devices have been released. The Input participant must have an
explicit acknowledgement/teardown state, and Session must not acknowledge
Disable while Input retains active descriptors or event delivery.

**Status:** the repository already has a Session-backed libinput adapter and
explicit shutdown checks. The missing work is a narrow, production-owned
bridge from SessionOwner to that adapter, followed by ordered Input source
registration, transition participation and teardown. No second Session or
generic bus is justified. API block remains open.


## Session participant coordinator and backend pause protocol — current source trace

**Update — 1 January 2027:** the current participant coordinator implementation
and the worker entry were compared with the Session backend contract. This
supersedes any assumption that the only missing piece is a simple worker
post-dispatch hook.

### What is implemented

- `SessionParticipantRegistry` provides stable participant IDs and
  generation-scoped keys, tracks Active/Quiescing/Quiesced/Reactivating/
  Blocked states, rejects stale reports, supports explicit blocked recovery,
  and removes a participant only after its owner reports Quiesced.
- `SessionParticipant` is an owner-thread contract. Domain owners retain
  their resources; the coordinator requests quiescence/reactivation and
  validates the exact generation-matched outcome.
- `SessionParticipantCoordinator` matches registry entries to exactly one
  owner, rejects missing/duplicate/mismatched owners, and aggregates
  quiesce/reactivation failures. A failed operation becomes Blocked rather
  than being counted as successful.
- `collect_session_events` deliberately only dispatches libseat and returns
  transitions after releasing the mutable Session borrow. It does not
  acknowledge Pause.
- `AureaSession` tracks `disable_pending`; `acknowledge_disable()` rejects
  calls when no Disable is pending and delegates acknowledgement to its
  backend.

These are useful, typed primitives and correctly keep device resources with
their domain owners. They are not yet a live worker coordinator.

### Runtime composition gap

The current `run_native_compositor` registers the Session source and
constructs Display owners, but does not:
- call `SessionOwner::take_pending_transitions()`;
- create a `SessionParticipantRegistry` or
  `SessionParticipantCoordinator` in the worker;
- register the live Display owner(s) or an Input owner as participants;
- invoke quiesce/reactivate operations or report their results;
- acknowledge a pending Disable after validated participant completion.

The post-dispatch hook currently reconciles DRM hotplug only. Therefore
neither Pause nor Activate is currently coordinated by this worker. The
presence of participant registry/coordinator code must not be reported as
runtime Session pause/resume support.

### Critical backend protocol constraint

The Live profile uses libseat's logind backend. The existing backend callback
delivers a generic Pause transition through the event channel. In the
reviewed libseat 0.9.3 logind behavior, the backend calls
`PauseDeviceComplete` synchronously after the Disable listener callback
returns. AureaOS receives the generic transition later, after dispatch.
Consequently, a worker-side post-dispatch quiesce followed by
`acknowledge_disable()` is too late to gate logind's device-specific
graceful-pause completion. The current public event abstraction also loses
the original pause cause and major/minor device identity.

This is not fixed by implementing the worker hook or adding an arbitrary
delay. Nor may AureaOS add a second independent logind controller beside
libseat: the Session authority must remain singular.

The backend contract therefore remains a prerequisite to production
participant wiring. It must preserve device-specific pause identity and
cause, expose the required completion point, and model replacement
descriptors on ResumeDevice. The existing SessionDevice identity is stable
for a logical registration but has no descriptor generation or replacement
operation; Input and Display cannot safely assume old duplicates remain
valid after resume.

### API completion gates

1. Choose and document one backend authority behind AureaSession that can
   satisfy the deployed logind pause/resume protocol; do not run parallel
   libseat and logind controllers.
2. Define typed per-device pause/resume events, stable registration identity,
   descriptor generation, replacement validation and failure retention.
3. Expose a narrow SessionOwner-owned way to construct the Input adapter from
   the same Session instance; do not expose the raw shared Session cell as a
   general public escape hatch.
4. Implement concrete Display and Input participant owners against the
   generation-scoped coordinator contract, including bounded quiescence,
   descriptor release, reactivation and partial-failure recovery.
5. Connect the worker only after the backend handshake can genuinely wait
   for the required device owners. Never acknowledge Disable based solely on
   post-dispatch observations or an empty participant list once device
   registrations exist.

**Status:** participant data structures and coordinator operations exist,
but the worker does not consume Session transitions and the current logind
backend cannot provide the required device-specific graceful-pause gate.
Session/Input runtime integration remains blocked on the single-authority
backend contract. API block remains open. No source code, tests or builds
were changed or run for this trace.


## aurea-session private backend seam — source and dependency audit

**Update — 1 January 2027:** inspected the actual private backend module,
the Session core and the package manifest before deciding how a future
AureaOS-owned logind backend should fit.

### Existing isolation boundary

The current structure is already separated:

- `session/backend/mod.rs` privately declares `libseat` and re-exports
  `LibseatBackend` and `LibseatDevice) only to the parent Session module.
- `session/backend/libseat.rs` owns the native `Seat`, translates native
  Enable/Disable callbacks to the generic Aurea `Activate`/`Pause`
  events, owns event-FD creation and dispatch, delegates device open/close,
  and wraps native device handles in `LibseatDevice`.
- `session.rs` owns AureaOS active/disable-pending state, the device
  registration table, stable registration IDs and unresolved close-failure
  records. It calls the concrete `LibseatBackend` directly.
- The public crate exports `AureaSession`, `SessionDevice`,
  `SessionDeviceId`, `SessionEvent` and typed errors; libseat types do
  not cross the public API boundary.

This is a useful encapsulation boundary, but it is not a pluggable backend
contract. There is no backend trait, backend-neutral device registration
handle, typed per-device pause/resume event, runtime backend selector or
descriptor replacement API. The only backend is still libseat.

### Dependency finding

`aurea-session/Cargo.toml` directly pins `libseat = 0.2.4`,
`rustix = 1.1) with `fs), and `calloop = 0.14.5). The source-backed
call-site audit confirms:
- libseat is the current seat and device authority;
- rustix enforces descriptor access/flag policy at the Aurea Session
  boundary;
- Calloop integrates the backend event descriptor into the owner-thread
  event loop.

The repository-wide dependency audit notes zbus 5.19.0 is already used by
other platform adapters, but it is not a direct dependency of
`aurea-session` and no logind backend implementation exists there.
Its presence elsewhere is not proof that the Session crate can safely
reuse an existing logind connection or controller. The Session crate must
own the complete authority path behind its own private boundary.

### Backend contract decision — no premature trait

Do not add a generic `SessionBackend` trait just to make the current
`LibseatBackend` look replaceable. The two backends have materially
different lifecycle semantics: generic seat Activate/Pause is not enough
to represent logind's device-specific pause cause, completion handshake,
major/minor identity and replacement descriptor on resume.

Before defining the internal contract, specify the complete operations and
failure semantics as one coherent unit:
- acquire/release exclusive session control and expose verified seat/session
  identity;
- expose a pollable readiness source and ordered typed backend events;
- admit a device and retain an opaque backend registration handle;
- distinguish graceful pause, forced revocation and device disappearance;
- hold the graceful completion obligation until the exact consumer reports
  safe quiescence;
- deliver and validate a replacement descriptor on resume, with a separate
  descriptor generation while preserving logical registration identity;
- close/release registrations with explicit unresolved state and no false
  success after partial failure.

Only after these semantics are specified should the private backend module
gain a narrow internal interface and a second implementation. The public
AureaSession API should remain backend-neutral and should not expose D-Bus
connections, logind object paths, native registration handles or raw Seat
ownership.

### Migration boundary

The existing dependency decision is source-backed: replace libseat for the
Live logind path, but not yet. Keep the current implementation until the
single-authority replacement contract is complete and a controlled migration
can preserve rollback, device access and teardown. Do not run libseat and a
new logind controller concurrently. Do not change dependencies or code in
this audit pass.

**Status:** private backend encapsulation is present; backend abstraction and
the required logind device lifecycle are absent. The next design task is the
private backend protocol, not worker wiring and not a speculative public API.
The API block remains open. No source code, tests or builds were changed or
run for this trace.

## Native logind replacement protocol — design constraints

**Decision carried forward:** the repository dependency audit records
`libseat` as **REPLACE, but not yet**. The target is one AureaOS-owned
Session backend using the deployed systemd-logind session interface. This is
not permission to run a second logind controller beside libseat. The current
`libseat` implementation remains the sole authority until the replacement
is complete and a controlled migration is ready.

This design is based on the systemd `org.freedesktop.login1.Session`
interface, specifically `TakeControl`, `ReleaseControl`, `TakeDevice`,
`ReleaseDevice`, `PauseDeviceComplete`, `PauseDevice` and
`ResumeDevice`. Reference:
https://www.freedesktop.org/software/systemd/man/latest/org.freedesktop.login1.html

### Authority and controller lifetime

- Resolve and verify the intended logind session and its object path before
  acquiring control. Session identity must come from the trusted session
  context, not an application payload or an unverified environment string.
- One private D-Bus connection owns `TakeControl`, all device registrations,
  pause completions and release operations for that AureaSession instance.
  Do not split these operations across connections or owners.
- Treat `TakeControl` as exclusive acquisition. A competing controller is
  an acquisition failure; do not use forced takeover as normal recovery.
- `ReleaseControl` is terminal for the controller lifetime and also releases
  all device registrations. Connection loss has the same implicit release
  effect, but it is an authority-loss failure, not evidence that consumers
  completed orderly teardown.
- Do not release control while any consumer, descriptor duplicate, pending
  pause obligation or unresolved device registration remains.

### Device registration identity

- Admit only character devices after validating their device number and
  expected identity. `TakeDevice(major, minor)` is the authoritative
  acquisition; do not substitute a direct `open(path)` as the authorization
  result.
- Keep a stable AureaOS logical registration ID bound to the exact
  major/minor pair and owning Session instance.
- Track descriptor generation independently from logical registration ID.
  A ResumeDevice replacement increments the descriptor generation; it does
  not create a new logical device identity.
- Reject duplicate acquisition for a still-live major/minor registration.
  A removed device may later reappear with the same major/minor values, but
  it must be admitted as a new registration generation, never silently
  revived from stale state.
- Validate every received/replacement descriptor against the expected
  character-device identity and required descriptor policy before publishing
  it to consumers. A failed validation leaves the registration unavailable
  and records an explicit failure; it must not fall back to the old FD.

### Per-device pause and resume state machine

Each registration has its own lifecycle; the session-wide `Active` property
is observational metadata, not the authority for whether an individual
device is usable.

1. **Active(generation N).** The current descriptor generation is admitted
   and may be used by its registered consumers.
2. **PauseDevice("pause").** Match the exact major/minor registration and
   enter `GracefulPausePending`. Stop new work, quiesce every consumer of
   that registration, and release all consumer-owned duplicates. Only after
   positive quiescence may the Session owner send
   `PauseDeviceComplete(major, minor)` on the same controller connection.
   Until then, retain the completion obligation and report pending state.
3. **PauseDevice("force").** Logind has already revoked the device. Mark the
   current descriptor generation unusable immediately and notify consumers
   to abandon it. This is not a graceful acknowledgement path; do not pretend
   that consumers quiesced before revocation.
4. **PauseDevice("gone").** Mark the registration removed and invalidate its
   descriptor. No `ReleaseDevice` call is required for this signal. Retire
   the logical registration after consumers have been detached; a later
   device with the same major/minor pair requires fresh admission.
5. **ResumeDevice(major, minor, new_fd).** Accept only for a known registration
   in a resumable state. Validate the new descriptor, allocate the next
   descriptor generation, and publish a replacement operation to every
   consumer. Consumers must stop using and close their old duplicates; the
   old descriptor is never assumed to refer to the same kernel open-file
   description. The registration returns to Active only when replacement
   ownership is explicit and valid.
6. **Unknown, duplicate or out-of-order event.** Do not guess which device
   generation it refers to, silently coalesce it, or restore availability.
   Preserve the registration as unavailable, record a typed protocol fault
   and enter the documented recovery path.

The systemd contract states that `PauseDevice("pause")` requires
`PauseDeviceComplete`; forced notifications are completed by logind itself
(or after its internal timeout), and `gone` requires no ReleaseDevice.
ResumeDevice supplies a new FD, which the controller should switch to and
close the old one. PauseDevice is delivered before the session Active
property change; ResumeDevice is delivered before the corresponding Active
change, and a device may remain paused while the session is Active. Therefore
no implementation may infer per-device readiness from Active alone.

### Session owner and consumer coordination

- The Session backend owns the D-Bus connection, session object path,
  controller state, device registration handles and authoritative
  descriptors.
- The Session domain publishes only AureaOS-owned typed events and stable
  registration tokens. D-Bus connection objects, object paths, raw major/minor
  values and backend handles remain private implementation details.
- Input, Display/KMS and any other device consumer must be registered against
  the exact logical registration and descriptor generation it uses.
- Graceful pause completion is a Session-owner operation gated by positive
  acknowledgements from every consumer of that device. A post-dispatch
  observation, empty global participant list or session Active transition is
  not sufficient.
- A force/gone event invalidates access first; consumer cleanup then reports
  whether resources were safely retired. Failure remains explicit and blocks
  re-admission or orderly teardown as appropriate.
- Session teardown is ordered: stop admission, quiesce consumers, release
  their duplicates, release each device registration, then release exclusive
  control and close the connection. Preserve unresolved ownership on every
  failure; never report successful release because a connection was dropped.

### Migration gate

The current public API is not yet sufficient: `SessionEvent` contains only
session-wide `Pause` and `Activate`, while `SessionDevice` exposes one
immutable descriptor and has no descriptor-generation/replacement contract.
The next implementation design must therefore first settle the private
backend event/operation protocol and then evolve the narrow Session-domain
contract for per-device lifecycle and replacement. Do not expose logind
transport types in the public API and do not add a generic backend trait before
the semantics above are fixed.

No implementation, dependency removal, build, test, CI, ISO or hardware
validation was performed by this design update.


## Session identity, logind authority and connection-loss audit

**Scope:** source-backed audit of the existing identity resolver and the
current Desktop Session owner. This extends the native logind replacement
design above; it does not introduce a public API or authorize parallel
controllers.

### Existing trusted session identity resolver

`aurea-security/src/linux/logind_session.rs` contains
`LogindUnixPeerSessionProvider`, a trusted system-bus adapter used to resolve
a Unix socket peer to a local login session:

- It creates a system-bus connection inside the trusted Shield service.
- It resolves the peer process using logind `Manager.GetSessionByPID`.
- It reads the logind-owned session `Id`, `User`, `Active`, `Remote` and
  `Class` properties.
- It accepts only a non-empty bounded session ID for an active, local session
  of class `user`, whose UID matches the kernel peer credentials.
- It brackets the logind query with process-instance checks (PID start time,
  UID and GID) to reject observed PID reuse.

This is a useful existing trust pattern: session identity is obtained from
logind and cross-checked against kernel-derived process credentials, rather
than accepted from an IPC payload. It is **not** a Session controller:
the provider resolves a peer's session for authorization and does not call
`TakeControl`, `TakeDevice`, `PauseDeviceComplete` or
`ReleaseControl`. Its connection is owned by Shield and must not be borrowed
or repurposed as the future `AureaSession` controller connection.

### Current Session identity and startup path

The current `aurea-session` backend is still libseat-based:

- `LibseatBackend::open()` opens `Seat`, records only `seat.name()`, and
  dispatches the initial seat state.
- The public `AureaSession` exposes that seat name and session-wide
  Activate/Pause transitions. It does not expose a trusted logind session ID
  or a logind session object path.
- `SessionOwner::register()` calls `AureaSession::open()`, creates its
  readiness source and registers it on the existing compositor Calloop loop.
  Errors are returned to the caller; this path does not contain a retry or
  reconnect controller.
- The current Desktop composition source is still not the complete production
  session composition described by the target protocol. The existing
  owner-thread source registration must be preserved during migration.

Consequently, `seat.name()` must not be treated as a logind session ID, and
the existing `LogindUnixPeerSessionProvider` must not be treated as proof
that the Desktop process owns the session it intends to control. The target
Session backend needs a trusted, composition-provided session context or a
private resolver with an explicit provenance contract. Environment variables
such as `XDG_SESSION_ID` may be hints for lookup, but are not authority by
themselves.

### Connection loss and authority-loss requirements

The current libseat adapter exposes dispatch errors as `SessionError`, but
the inspected source does not define a recovery state machine for backend
connection loss, seat-daemon restart, logind restart, or loss of exclusive
controller authority. The future backend must not silently reconnect and
resume using stale device registrations.

Required behavior for the native backend:

1. Treat loss of the controller D-Bus connection or confirmed loss of
   exclusive control as immediate authority loss. Mark all descriptors from
   that controller generation unavailable; do not admit new device work.
2. Preserve logical registration IDs and diagnostics as unresolved state,
   but invalidate every descriptor generation tied to the lost connection.
   A dropped connection is not evidence that consumers quiesced or that
   orderly release completed.
3. Do not automatically replay `TakeDevice` or republish descriptors after
   reconnect. Reacquire the trusted session identity, acquire exclusive
   control, re-enumerate/revalidate device identities and create fresh
   registration/descriptor generations through an explicit recovery
   transaction.
4. If the intended logind session no longer exists, is no longer the
   intended session, or fails trust checks, fail closed. Do not fall back to
   another active session, another user's session, or direct device-node
   opens.
5. Keep connection lifecycle, session authority lifecycle and per-device
   pause/resume lifecycle distinct. A healthy D-Bus connection does not prove
   that a device is active; a session Active property does not prove that an
   individual device is usable.
6. Make recovery an owner-thread operation coordinated with every affected
   consumer. No second controller, hidden background reconnect loop or
   speculative generic retry trait is permitted.

### Decisions still required before implementation

- Define how the Desktop composition obtains the intended logind session
  identity and validates that it belongs to the current trusted login
  context. The source audit does not yet identify a production session-ID
  handoff into `AureaSession`.
- Define how the controller connection reports terminal disconnect and
  authority-loss events through the Session owner's existing event loop.
- Define whether recovery is supported in-process or whether authority loss
  requires terminating and restarting the desktop session. Choose only after
  specifying consumer quiescence, stale-FD invalidation and user-visible
  failure semantics.
- Define bounded retry/backoff only for operations proven safe to retry.
  `TakeControl` conflicts and uncertain device-release outcomes are not
  generic transient errors.
- Define startup rollback when session identity resolution succeeds but
  exclusive control acquisition or initial device admission fails.

**Current conclusion:** the identity/authentication primitive exists in
`aurea-security`, while the Session controller identity handoff and
connection-loss/recovery protocol are not implemented in `aurea-session`
or Desktop composition. Keep `libseat` as the sole active controller until
these contracts and the full migration are ready. No code, tests, builds, CI
or ISO work was performed for this audit.


### Desktop PAM context and resolver consumer boundary

A follow-up repository search found the deployment-side session setup:

- `tools/iso/systemd/aurea-desktop.service` starts the dedicated
  `aurea-live-session` launcher as user `aurea`, sets
  `PAMName=aurea-desktop`, attaches the service to `tty1`, and configures
  `XDG_SESSION_TYPE`, `XDG_SESSION_CLASS`, desktop identifiers, seat and
  VT metadata. It also sets `LIBSEAT_BACKEND=logind` for the current libseat
  backend.
- The inspected `components/aurea-desktop/src/main.rs` does not read a
  session ID or pass a verified logind session context into the compositor
  composition. It invokes the Shell/compositor entry path.
- Search results show `LogindUnixPeerSessionProvider` is used by Shell
  caller-resolution adapters for clipboard, notifications and font-catalog
  IPC. Those are peer-authentication consumers, not the Session controller.
- No repository search result establishes a production handoff from the
  PAM-created Desktop login session to `AureaSession`.

The service's `XDG_SEAT=seat0`, `XDG_VTNR=1` and
`XDG_SESSION_CLASS=user` are deployment metadata. They are not a verified
logind session ID and must not be used as a substitute for
`GetSessionByPID`/trusted session-object resolution. The configured
`PAMName` establishes the intended PAM/logind integration at deployment
level, but the inspected Rust composition does not yet consume its resulting
session identity.

**Boundary decision:** do not make `aurea-session` depend on Shell's peer
authentication resolver or accept a session ID copied from an environment
variable. The composition root must obtain a trusted session context for its
own process and pass it through a narrow private construction boundary, or
Session must own a private resolver that verifies the process and logind
session itself. The chosen design must prove the session belongs to the
current process, user and intended seat/VT, and must bind that identity to the
same connection that acquires exclusive control. This decision remains open;
no new API or dependency is approved by this audit.


### Decision: Session resolves and binds its own controller identity

The deployment trace establishes that systemd starts
`aurea-live-session` under the dedicated PAM service and that the launcher
starts `aurea-desktop` as its child without changing the login session.
`pam_systemd` registers the service session with logind. The desktop process
therefore has a logind association that can be resolved from its own PID.

**Chosen target boundary:** the future native `aurea-session` backend should
resolve and verify the logind session for its own process. Desktop composition
must not pass a caller-selected session ID, and Session must not depend on
Shell's IPC caller resolver.

The backend acquisition transaction is:

1. Create one private system-bus connection owned by the Session backend.
2. Resolve the current process identity from kernel process metadata, pin or
   otherwise guard the process instance against PID reuse, and obtain its
   effective UID/GID.
3. On that same private connection, call logind
   `Manager.GetSessionByPID(current_pid)`; read the returned session object's
   `Id`, `User`, `Active`, `Remote`, `Class`, `Seat` and `VTNr`
   properties.
4. Require the logind user UID to match the current process effective UID;
   require a local, active `user` session; validate the session ID and
   object path; and verify the expected seat/VT policy. The configured
   `XDG_SEAT` and `XDG_VTNR` may be compared as deployment expectations,
   but are not the source of authority. The implementation must not infer
   session identity from `seat0` or `tty1` alone.
5. Recheck that the process instance is still the same after the logind
   lookup. A PID reuse, process exit, UID mismatch, missing property or
   ambiguous session is a startup failure.
6. Call `TakeControl` for the verified session object on that same
   connection. Treat an already-owned/competing controller result as a hard
   acquisition failure; do not request force takeover.
7. Only after successful exclusive acquisition publish the Session as ready
   and permit device admission. Keep the connection, verified session object
   path and controller generation private inside the Session backend.

This deliberately avoids using `LogindUnixPeerSessionProvider` as a
controller bootstrap dependency. That provider is designed for authenticating
other Unix peers, owns a different connection inside Security/Shell, and
returns only a session ID string. Reusing it would separate session lookup
from the connection that must own `TakeControl` and would add an unnecessary
Session-to-Security dependency.

### Startup and teardown invariants

- No public `SessionContext` constructor accepting a session ID or object
  path from an application, Shell payload or environment variable.
- No `AureaSession` ready state before identity verification and
  `TakeControl` success.
- If any step after connection creation fails, close the private connection;
  if control was acquired, attempt `ReleaseControl` only after all acquired
  resources have been rolled back. Preserve and report uncertain rollback.
- The backend connection remains on the Session owner thread and is the sole
  connection for `TakeControl`, `TakeDevice`, pause completions,
  `ReleaseDevice` and `ReleaseControl`.
- A controller-generation identity is distinct from the stable logical
  Session instance and from each device descriptor generation. Any new
  controller acquisition creates a new controller generation.
- The initial implementation should not provide transparent in-process
  reconnection. On authority loss it marks all device descriptors unavailable,
  stops admission, coordinates consumer teardown and fails the desktop
  session visibly. A later recovery design may reconsider in-process
  reacquisition only after the consumer protocol can prove complete quiescence
  and fresh descriptor publication.

### Remaining specification before implementation

The following details must be pinned against the deployed systemd-logind
contract before coding:

- Exact property types and validation for `Seat` and `VTNr`, including
  whether the intended deployment permits a missing/zero VT number.
- How to validate that the logind session object path returned by
  `GetSessionByPID` remains the same session through acquisition, and how
  session removal/identity changes are observed on the controller connection.
- Process-instance pinning implementation and whether the existing
  Security process-identity code can be reused without creating a
  dependency cycle or widening the Session API.
- Exact zbus connection-disconnect/error reporting integration with the
  existing Calloop owner thread.
- Precise rollback behavior if `TakeControl` succeeds but subsequent
  initialization or initial device admission fails.

**Decision status:** the ownership direction is now selected; the exact
logind property validation, event/disconnect mechanics and rollback protocol
remain open. This is a design decision only. No Rust source, dependencies,
tests, builds, CI, ISO or hardware behavior were changed or validated.


### Logind controller acquisition, rollback and event semantics

This section refines the selected Session-owned identity boundary using the
published `org.freedesktop.login1` D-Bus contract and the systemd implementation.

#### Caller-bound session lookup

Use `Manager.GetSessionByPID(0)` on the exact private system-bus connection
that will later call `TakeControl(false)`. In systemd-logind, PID zero is a
special case: the manager resolves the session from the D-Bus caller's
credentials. This avoids passing a numeric PID through the method argument
and binds lookup to the connection's authenticated sender.

The connection must be created inside the Desktop process that owns the
Session backend; it must not be handed in from Shell, Shield or an IPC peer.
After lookup, validate the returned session object properties:

- `Id`: non-empty, bounded and free of control characters.
- `User`: tuple `(uid, user object path)`; UID must equal the D-Bus
  connection's effective UID / current process effective UID.
- `Seat`: tuple `(seat id, seat object path)`; validate the expected
  deployment seat and a valid object path.
- `VTNr`: unsigned integer; compare against the deployment's expected VT
  policy. A missing/zero VT is not silently accepted for the current
  physical-console Live profile.
- `Active`: must be true at initial admission.
- `Remote`: must be false.
- `Class`: must be `user`.
- `Type`: must be `wayland` for the native desktop profile.

The `Seat` and `User` property tuple shapes are part of the logind D-Bus
interface. Environment values remain expectations for deployment validation,
not identity evidence. Because `GetSessionByPID(0)` derives identity from
the D-Bus caller, a connection created by another process or a generic
privileged broker would identify that other caller instead; such a
connection is forbidden for this design.

#### Exclusive acquisition and partial-start rollback

The acquisition state machine is:

1. `Disconnected`: no controller connection exists.
2. `ConnectedUnverified`: private system-bus connection exists, but no
   session identity is trusted and no device admission is allowed.
3. `SessionVerified`: caller-bound lookup and all property checks succeeded.
4. `ControlAcquiring`: invoke `TakeControl(false)`; never pass force=true.
5. `ControllerOwned`: the method returned success on this exact connection.
6. `Ready`: all required Session event subscriptions/readiness integration
   are installed and initial service prerequisites succeeded; device admission
   may now begin.
7. `Closing`: admission is stopped and device/consumer teardown is in
   progress.
8. `Closed`: control release or connection closure has completed with
   sufficiently known outcome.
9. `AuthorityLost` / `ReleaseUncertain`: the connection or release result
   is uncertain; no new device admission is permitted.

A failure before `TakeControl` success closes the private connection and
returns startup failure. A failure after `TakeControl` success must stop
admission, unwind every resource acquired by this startup attempt in reverse
dependency order, and then call `ReleaseControl` on the same connection.
If the explicit release call fails or its reply is lost, close that connection
as the protocol's implicit release mechanism and retain an
`ReleaseUncertain` diagnostic until connection closure is observed. Never
report a confirmed explicit release when only connection teardown was
observed. If connection closure itself cannot be established, keep the
authority state unresolved and fail closed; do not start a second controller.

The current logind contract says that `ReleaseControl` releases devices
acquired through `TakeDevice`, and that closing the D-Bus connection also
implicitly releases control and those device registrations. This makes
connection closure the final protocol cleanup boundary, but does not prove
that AureaOS consumers safely quiesced or that their duplicated descriptors
and GPU resources were retired. Consumer teardown evidence remains a
separate prerequisite and diagnostic record.

#### Pause/resume event interpretation

- `PauseDevice("pause")`: graceful synchronous pause request. Stop new work
  for the exact device, quiesce every consumer, then send
  `PauseDeviceComplete(major, minor)` on the same controller connection.
  Do not acknowledge before consumer quiescence.
- `PauseDevice("force")`: logind has already forced the pause; treat it as
  notification/evidence, not as a request to repeat graceful completion.
- `PauseDevice("gone")`: device has disappeared; do not call
  `ReleaseDevice` for that vanished registration. Retire the exact
  registration and admit a replacement only as a fresh device generation.
- `ResumeDevice(major, minor, fd)`: validate it against the outstanding
  registration and expected device identity; switch consumers to the newly
  supplied descriptor and close the previous descriptor only after the
  replacement transaction commits. The new descriptor is not assumed to be
  the same kernel open-file description as the old one.
- Session `Active` changes are supplementary state. They must not be used
  to synthesize missing per-device resume events or to declare a device ready.

A signal for an unknown major/minor, a duplicate or out-of-order transition,
an invalid replacement descriptor, or an event for an obsolete controller
generation is a protocol fault: stop admission and retain the evidence. Do not
guess which registration the event intended.

#### Event-loop and connection monitoring

The private D-Bus connection must have one owner on the Session event-loop
thread. Method replies and signals must be serialized with the Session state
machine. The implementation must integrate D-Bus readiness/disconnect
reporting into the existing Calloop owner rather than spawn a second
uncoordinated event loop or reconnect task. A terminal connection error
transitions immediately to `AuthorityLost`, invalidates descriptor
generations and schedules owner-thread consumer teardown. A reconnect creates
no authority by itself.

**Implementation gate:** before code, pin the exact zbus APIs for owning the
connection, receiving logind signals, integrating readiness with Calloop and
detecting terminal closure; define bounded signal-queue overflow behavior;
and specify how the session object's removal/identity change is observed.
The architecture is selected, but no Rust implementation is authorized by
this document alone.


### zbus and Calloop integration gate — source-backed

The current manifests and adapters establish the following facts:

- `aurea-session/Cargo.toml` depends on `libseat = 0.2.4`,
  `rustix` and `calloop = 0.14.5`; it does not depend on zbus.
- The workspace lockfile already contains zbus 5.19.0, used by other
  platform/service crates. Workspace availability does not make zbus a
  dependency of Session and does not establish an event-loop integration.
- The current private `LibseatBackend` exposes a pollable borrowed FD which
  is duplicated into a Calloop `Generic<OwnedFd>` source. Its callback calls
  `Seat::dispatch(0)` and translates callbacks into queued generic events.
- Existing zbus blocking adapters perform synchronous method calls. They are
  not a valid implementation pattern inside a latency-sensitive compositor
  Calloop callback.

**Decision:** do not call blocking zbus proxies from the compositor event
callback. The future backend must have one explicit owner for the D-Bus
connection and its protocol state, and integrate its readiness and signal
delivery with the existing Session/Calloop owner thread. A helper thread or
async executor is not automatically prohibited, but it must not become a
second Session authority or mutate Session/device state independently; any
cross-thread work must return typed, ordered results to the owner thread.

Before selecting the concrete zbus integration, verify the pinned zbus 5.19
APIs for: owning connection lifetime; signal subscription and ordering;
connection terminal-error detection; integration of socket/executor readiness
with Calloop 0.14.5; and clean cancellation/teardown. Do not assume the
blocking connection's raw socket is a stable public integration contract,
and do not add a custom polling loop around undocumented internals.

### Signal backpressure and acknowledgement safety

The logind protocol's device signals are not ordinary coalescible
notifications. A bounded event path must preserve the order and identity of
every `PauseDevice` and `ResumeDevice` signal for each controller
generation.

- Never silently drop, coalesce or reorder device lifecycle signals.
- Queue capacity and overload behavior must be explicit and bounded.
- If the owner cannot accept a signal without losing protocol state, enter
  `AuthorityLost`/protocol-fault handling, stop new device admission and
  retain diagnostics. Do not acknowledge graceful pause from a partial event
  history.
- A graceful `pause` request that cannot be safely processed must not be
  falsely marked complete. logind may force the pause after its deadline;
  AureaOS must treat that as forced revocation and invalidate the descriptor
  generation.
- `force` and `gone` remain distinct event kinds and must never be merged
  into the graceful acknowledgement path.
- Method replies must be correlated with the exact pending operation and
  controller generation. A late reply after authority loss cannot restore
  readiness or validate a stale descriptor.

### Startup rollback conclusion

If `TakeControl(false)` succeeds but event subscription, Calloop source
registration or required Session initialization fails, startup must not
publish `Ready`. It must stop admission, unwind successfully acquired
resources in reverse order, attempt `ReleaseControl` on the same connection,
and then close that connection. If either the method result or connection
closure is uncertain, preserve an unresolved authority diagnostic and fail
the desktop startup. Never create a replacement controller while the old
connection's authority outcome is unknown.

**Status:** protocol-level rollback and backpressure policy are now specified.
The exact zbus/Calloop adapter remains a source/API verification task before
implementation. No source code or dependency was changed; no build, test,
CI, ISO or hardware validation was performed.


### Concrete zbus 5.19 / Calloop 0.14.5 integration decision

The exact pinned crate documentation and current workspace manifests were
checked. This resolves the earlier uncertainty about using zbus directly as
a Calloop file-descriptor source.

#### Verified crate facts

- The workspace currently resolves zbus 5.19.0. Its existing adapters
  explicitly enable `async-io` and `blocking-api`; zbus 5.19.0's default
  feature set also enables `async-io`.
- zbus 5.19.0 is asynchronous-first. Its documented default async-io runtime
  uses its own executor/driver machinery; the connection is not documented
  as a Calloop `AsFd` event source.
- `MessageStream` is a Stream and must be polled continuously. Its end
  indicates connection closure after queued messages are drained; documented
  causes include local close, remote peer disappearance, socket I/O error or
  the runtime stopping the task that reads the connection.
- zbus maintains bounded incoming queues (default capacity 64); the
  connection documentation warns that if they fill, message reception stops
  until capacity becomes available.
- Calloop 0.14.5 supports callback event sources, FD-backed `Generic`
  sources, custom `EventSource` implementations and an optional futures
  executor feature. Its `Generic` source monitors an object that implements
  `AsFd`; this does not establish that a zbus `Connection` itself exposes a
  stable pollable descriptor.
- The current AureaSession manifest has no zbus dependency. Other workspace
  crates use zbus with `async-io` and `blocking-api`. The current power
  adapter explicitly warns that synchronous D-Bus calls must run on a worker,
  not on a compositor/Calloop thread.

#### Selected integration shape

Use a **private Session logind I/O worker** for the zbus connection, with the
existing Session owner thread remaining the sole authority for Session state,
device registrations, descriptor generations and participant coordination.

This is not a second Session controller: there is exactly one logind
connection and one backend instance. The worker owns that connection and
serializes every logind method call and signal stream. The Session owner
thread owns the state machine and makes all decisions about device admission,
pause completion eligibility, resume publication and teardown.

The boundary is a pair of bounded, typed command/event channels:

- Session owner → I/O worker: startup/lookup/acquire, device operations,
  `PauseDeviceComplete`, release and close commands. Each command carries a
  controller generation and operation ID.
- I/O worker → Session owner: verified startup result, typed device signals,
  correlated method results, terminal stream/connection failure and worker
  termination. Each event carries the controller generation; device events
  also carry major/minor and per-device sequence/registration identity.

The I/O worker must continuously poll the relevant zbus signal streams and
must not wait synchronously for Session owner work. A graceful pause therefore
works as a two-stage protocol: worker delivers the typed request; Session owner
quiesces the exact device and participants; only after the owner authorizes
completion does it enqueue `PauseDeviceComplete`; worker sends it on the same
connection and returns the correlated result. The Session owner must not block
waiting for that result inside a Calloop callback.

The channels must wake Calloop immediately (for example through a supported
Calloop channel source or an owned eventfd-backed source), not depend on a
periodic polling interval. The concrete wake mechanism must be selected only
after its bounded-queue, closure and wake-coalescing behavior is verified
against the exact Calloop API. Wake notifications may coalesce; protocol
events may not.

#### Backpressure, stream lifetime and fail-closed behavior

- Keep zbus signal streams continuously polled. Do not pause stream polling
  while waiting for Session owner decisions.
- Bound each application-level queue and define its capacity from a documented
  maximum number of outstanding device registrations and in-flight control
  operations.
- If the worker cannot enqueue a protocol event, it must atomically mark the
  controller generation failed, stop accepting new commands, close the
  connection and publish a terminal failure through a reserved out-of-band
  failure/wakeup path. It must not continue as if the missing event never
  occurred.
- A terminal `MessageStream` end or connection error invalidates the entire
  controller generation. A clean stream end is still authority loss unless
  the owner initiated and confirmed shutdown.
- On generation failure, late command results are ignored for state mutation
  and retained only as diagnostics. They cannot restore Ready or make a
  stale descriptor current.
- The worker must not block forever on a full result queue during shutdown.
  Shutdown uses an out-of-band cancellation/stop signal and joins only after
  the worker reports its terminal state; a timeout is diagnostic, not proof
  of connection closure or release.
- The worker must not perform consumer teardown. It reports events; the
  Session owner coordinates Input/Display consumers and controls whether
  graceful completion is authorized.

#### Explicitly rejected approaches

1. **Blocking zbus in Calloop callbacks:** rejected; it can stall compositor
   dispatch and miss logind's pause deadline.
2. **Polling a guessed/raw zbus socket FD:** rejected; no supported stable
   public `AsFd` contract was established for `Connection`.
3. **Two independent logind connections/controllers:** rejected; breaks
   exclusive controller and device-registration ownership.
4. **An unbounded MPSC event queue:** rejected; lifecycle signals and shutdown
   work must have a finite resource bound.
5. **A worker that mutates Session or Display directly:** rejected; breaks
   owner-thread resource and state invariants.
6. **A periodic timer as the only worker wakeup:** rejected; adds avoidable
   pause latency and weakens event delivery guarantees.

#### Remaining implementation gate

Before code, verify the exact zbus 5.19.0 APIs for:
- creating a system-bus connection on the dedicated worker runtime;
- installing filtered streams for Session `PauseDevice`, `ResumeDevice`,
  Session `PropertiesChanged` and controller/bus lifecycle signals;
- obtaining and validating received Unix FDs from `ResumeDevice`;
- setting explicit stream queue capacities and handling stream termination;
- correlating method calls with command IDs and bounded timeouts;
- closing the connection and awaiting worker termination without deadlock.

Also inspect Calloop 0.14.5's exact channel/eventfd source behavior before
choosing the wake transport. The integration shape is selected; exact API
calls and Rust modules are not yet authorized.

**Status:** source-backed architecture decision, not an implementation.
No dependency or Rust source was changed. No build, test, formatting, CI, ISO
or hardware validation was performed.


### Re-evaluation: Calloop futures executor before a dedicated I/O worker

**Correction to the previous integration proposal:** a dedicated Session I/O
thread is no longer the default choice. Exact crate documentation shows a
potentially simpler design that must be evaluated first.

Calloop 0.14.5 exposes an optional `calloop::futures` executor event source
behind its `executor` feature. Its executor polls scheduled futures as part
of the Calloop loop and returns their completed outputs to a Calloop callback.
The documentation explicitly notes that futures need their own wake
mechanism; `LoopHandle::adapt_io` or another supported wake source can
provide it.

zbus 5.19.0 provides async `Connection`, `MessageStream` and
`MessageStream::for_match_rule`. A message stream must be polled
continuously; it ends after connection closure and queued messages are
drained. Its filtered queue capacity can be set explicitly, and equal match
rules on one connection share the same underlying queue. The workspace's
existing zbus feature selection includes `async-io`, which can drive
connection I/O without requiring Session to own a separate blocking worker.

#### Preferred candidate to prototype after design closure

1. Keep the single logind `Connection` owned by the Session backend on the
   Session/Calloop owner thread.
2. Enable Calloop's `executor` feature for the Session integration only if
   the exact API and lifecycle requirements are met.
3. Schedule non-blocking zbus method futures and signal-stream polling tasks
   on that executor. Never call blocking proxies or wait synchronously in a
   Calloop callback.
4. Let the Session owner process completed typed results in executor callbacks;
   the async tasks must not mutate Display/Input or independently publish
   device state.
5. Keep each critical signal stream continuously polled, with an explicit
   finite queue capacity. Do not share a broad unfiltered stream between
   independent consumers unless its ordering and queue ownership are proven.
6. Treat stream termination, connection error and executor destruction as
   controller-generation failure. A future completing after generation
   invalidation is diagnostic only and cannot restore authority.
7. Keep pause completion as a two-stage async operation: owner-thread
   quiescence decision first, then a scheduled D-Bus method future, then a
   correlated result callback. No blocking wait is permitted.

The zbus default async-io runtime may still use its own internal I/O driver
and helper machinery. That is not a second Session controller: it must never
own Session state or device resources. The distinction is between internal
socket/runtime machinery and the single application-level authority.

#### Important queue correction

Do not claim that `MessageStream::for_match_rule(..., Some(N))` alone
provides a lossless overload policy. It bounds the stream's message queue,
but the documentation does not make queue exhaustion an application-level
typed overflow event. Likewise, Calloop's asynchronous channel is not
bounded; its synchronous channel is bounded but a blocking send from an async
task would be unsafe for event-loop latency.

Therefore the final design must establish one of these mechanisms without
blocking the owner loop:
- a non-blocking bounded admission queue with an explicit overflow signal
  that cannot itself be lost; or
- a single continuously-polled stream task that hands each event directly
  to a Calloop executor completion callback, with at most one outstanding
  delivery and a proven scheduling/wakeup path.

Do not silently treat zbus queue backpressure as a successful delivery
guarantee. If zbus's incoming queue stops polling because its configured
capacity is full, the owner must still have a proven way to resume polling
without losing the logind event history or missing the graceful-pause
deadline. If that cannot be demonstrated, retain the dedicated I/O worker
candidate and design an explicit bounded nonblocking handoff.

#### Required API verification before implementation

Inspect the exact Calloop 0.14.5 source/API for:
- `futures::executor`, `Executor`, `Scheduler`, task scheduling and
  completion callback semantics;
- executor destruction and what happens to pending futures;
- `LoopHandle::adapt_io` and its interaction with the chosen zbus runtime;
- whether a future can safely return an owned zbus connection/stream between
  sequential tasks without interrupting continuous polling.

Inspect the exact zbus 5.19.0 source/API for:
- filtered signal streams for `PauseDevice`, `ResumeDevice`,
  `PropertiesChanged` and controller/bus lifecycle signals;
- typed signal argument decoding and Unix FD extraction for `ResumeDevice`;
- `Connection::closed()` / `is_closed()` availability and semantics in
  5.19.0;
- method-call timeout and cancellation behavior;
- stream queue sharing, saturation and error semantics;
- asynchronous cleanup of match rules and connection closure.

**Decision status:** the previous worker-thread proposal is downgraded to a
fallback. The preferred candidate is one Session-owned zbus connection with
Calloop-scheduled async operations. No code or dependency has been changed.
No build, test, formatting, CI, ISO or hardware validation was performed.


### Version correction and logind ResumeDevice FD decoding

A fresh direct read of the repository's current `Cargo.lock` corrects a
version stated in the previous review: the workspace resolves **zbus 5.19.3**,
not 5.19.0. Its transitive `zvariant` version is **5.15.3**. The previous
section's 5.19.0 API references are therefore background for the 5.19 line,
not the exact locked dependency. Implementation review must use 5.19.3 source
and documentation, and must not change the lockfile as a side effect of this
architecture work.

The logind XML contract confirms:
- `PauseDevice(u major, u minor, s type)`;
- `ResumeDevice(u major, u minor, h fd)`;
- `PauseDeviceComplete(u major, u minor)`.

The D-Bus `h` value is a handle into the message's ancillary FD list, not a
numeric descriptor value carried as ordinary payload. zvariant provides an
FD wrapper whose deserializer resolves the handle through the message FD
list; its owned variant is backed by Rust's `OwnedFd`. The future decoder
must use this typed FD path and transfer ownership exactly once into the
device replacement transaction. It must never parse the integer as a raw
process FD or reopen the device node as a substitute.

The signal subscription must be scoped to the concrete session object path
returned by caller-bound session lookup, not a `/session/self` or
`/session/auto` convenience object. The systemd documentation explicitly
states that session signals are emitted on objects referencing a specific
session ID, not those convenience paths.

**Remaining gate:** verify these zvariant FD types and conversion methods
against locked 5.15.3 source, verify the exact zbus 5.19.3 signal decoding
surface, and settle Calloop executor task lifetime/cancellation. No code,
dependency or lockfile changes were made.


### Calloop executor source audit — bounded scheduling and cancellation

A direct source inspection of Calloop 0.14.5's `sources/futures.rs` adds
constraints that materially change the integration choice.

- `Scheduler::schedule` sends runnables into an internal standard-library
  MPSC channel. That channel is not bounded by the API.
- Scheduled futures are detached immediately. The caller does not receive a
  per-task cancellation handle.
- The executor stores active task wakers/results in a slab. Dropping the
  executor wakes and drops remaining runnables, thereby destroying pending
  futures as a group rather than providing individually coordinated
  cancellation.
- Each executor event callback runs at most 1,024 runnables before yielding
  back to Calloop. Remaining work is re-pinged for a later dispatch.
- The executor itself is not I/O-aware. Futures need an independent wake
  mechanism, e.g. Calloop-adapted I/O or another runtime driver.

These are not merely performance details. They affect protocol event
backpressure, in-flight method cancellation and shutdown ordering.

#### Consequence for the proposed single-thread async design

Do not schedule one future per incoming logind signal or per device command
without a strict admission bound. The scheduler's internal task queue is
unbounded and cannot serve as the protocol's resource limit.

Do not drop the Calloop executor as a shortcut to cancel one timed-out
D-Bus operation: that destroys all active futures associated with it,
including signal listeners and unrelated control operations. A pending
`TakeControl`, `PauseDeviceComplete` or `ReleaseControl` future must have
an explicit operation state and timeout policy; dropping a Rust future is
not proof that the remote method did not execute.

A single long-lived stream future also creates a tradeoff: if it only returns
to the owner callback after receiving an event, then owner-side quiescence
inside that callback delays the next poll of the stream. This can be unsafe
when logind is waiting for `PauseDeviceComplete` and further device signals
must still be consumed. A design that hands events to the owner must continue
polling the stream independently of slow owner-side resource work.

#### Updated backend integration decision

The preferred implementation candidate returns to a **dedicated private
logind I/O worker**, but with stricter separation and a concrete bounded
handoff. The worker owns the one zbus connection and continuously polls its
signal streams. The Session owner thread remains the only owner of Session
state and all device/Display/Input lifecycle decisions.

The worker must:
- have exactly one connection and one controller generation;
- continuously poll logind device signals independently of owner callbacks;
- use bounded, non-blocking delivery to the Session owner;
- reserve an out-of-band terminal-failure path that cannot be blocked by a
  full ordinary event queue;
- stop accepting new control commands on event overflow or connection loss;
- preserve per-device signal order and never coalesce lifecycle events;
- execute `PauseDeviceComplete` only after a typed authorization from the
  Session owner, on the same connection;
- correlate every method result to controller generation and operation ID;
- never own or mutate SessionDevice, Display, KMS, GBM or Input resources.

The handoff must not block the I/O worker while it is receiving logind
signals. If the bounded owner queue is full, the worker marks the controller
generation failed, stops further admissions and closes the connection rather
than silently dropping a signal or blocking indefinitely. The reserved
failure notification must be delivered through an independent wake/failure
mechanism, not through the already-full ordinary queue.

This preserves the single-authority rule: zbus worker owns protocol I/O only;
Session owner owns state and resource lifecycle only. It also avoids putting
long-running Display/Input quiescence inside a signal-stream polling future.

#### Remaining proof obligations

Before implementation, define and source-verify:
1. the bounded queue primitive and non-blocking send semantics;
2. the independent failure/wakeup path under ordinary-queue saturation;
3. a worker stop protocol that cannot deadlock on a full result queue;
4. method cancellation/timeouts where a dropped reply does not imply a
   cancelled remote operation;
5. exact zbus 5.19.3 stream and FD decode APIs;
6. how the Session owner processes events while the compositor is shutting
   down and while Display/Input owners are blocked in teardown.

**Decision:** Calloop's futures executor remains useful for small, bounded
async work elsewhere, but is rejected as the primary logind signal pump.
The dedicated I/O worker is again the preferred candidate. No code or
dependency was changed. No build, test, formatting, CI, ISO or hardware
validation was performed.


### Final zvariant FD and signal-stream constraints

The current lockfile pins zvariant 5.15.3. The public zvariant 5.15 API
documents `OwnedFd` as a typed D-Bus FD wrapper implementing
`Deserialize`, `AsFd` and `AsRawFd`. D-Bus `h` is an index into the
out-of-band Unix FD array, resolved by the D-Bus deserializer; it is not a
raw descriptor number in the message body.

For the future logind `ResumeDevice(u, u, h)` decoder:
- decode the third argument as zvariant's owned FD wrapper, not `u32`,
  `RawFd` or an integer tuple;
- verify the deserialization occurs through zbus's D-Bus message decoder;
- retain ownership as an `OwnedFd` through the entire replacement transaction;
- validate the descriptor and registration identity before publishing it;
- close the replaced descriptor only after the consumer replacement commits;
- close the received descriptor on every rejected, stale or failed path.

The zbus MessageStream contract adds an important limitation: a filtered
stream's configured queue is shared with streams using an equal match rule
on the same connection. It is not a separate guaranteed queue for every
clone. The stream must be continuously polled; if the connection closes,
the stream ends after already queued messages are yielded. Therefore the
worker must own and poll each critical device signal stream independently
of owner-thread quiescence. It must not create multiple equal-rule clones
and assume each has independent capacity.

The configured stream capacity is a bound on buffered messages, not a
guarantee that overflow will be surfaced as a typed error to application
code. The application-level bounded handoff remains mandatory. The worker
must keep consuming the stream while the Session owner processes previously
delivered events. On handoff saturation it must fail the controller
generation and close the connection rather than block the stream poller or
continue with an incomplete device history.

**Evidence limitation:** public docs.rs pages currently resolve to the latest
zvariant 5.15.x / zbus 5.x documentation rather than exposing the exact
5.15.3 / 5.19.3 source pages through the available source viewer. The
lockfile versions are exact, and the typed FD and MessageStream contracts
are documented, but exact-version method signatures must still be confirmed
against the locked crate source before writing Rust code. Do not copy example
imports or APIs from zbus 6.x into AureaOS.

**Status:** FD ownership and stream-polling constraints are specified.
Exact locked-source API verification and bounded worker handoff design remain
open. No Rust code or dependency was changed; no build, test, formatting, CI,
ISO or hardware validation was performed.


### Bounded logind worker handoff — Calloop 0.14.5 source-verified

The bounded worker-to-Session handoff now has a concrete primitive in the
workspace's exact Calloop version (**0.14.5**): `calloop::channel::sync_channel`.

The Calloop 0.14.5 source establishes the relevant behavior:

- `sync_channel(bound)` creates a bounded FIFO channel whose receiver is a
  Calloop event source.
- `SyncSender::try_send` is non-blocking. If the queue is full, it returns
  `TrySendError::Full(value)`; it does not wait for the owner event loop.
- Crucially, the implementation pings its associated `PingSource` on both
  successful admission and the full-queue case. Therefore queue saturation
  still makes the Session event source ready. The payload queue and its
  wake-up mechanism are separate internally: the ping is not another payload
  slot that can be consumed by ordinary events.
- The ping is a readiness notification, not an event counter. Coalescing is
  acceptable because the queue carries ordered protocol payloads and the
  terminal-failure latch carries persistent failure state.

#### Selected worker-to-owner contract

Use one bounded Calloop synchronous channel for typed worker events. The
worker must call only `try_send`, never the blocking `send`.

For every received logind event or correlated method result:

1. Attach the controller generation and operation/device correlation data.
2. Attempt non-blocking `try_send`.
3. On success, the channel wakes Calloop and the owner processes the queued
   event in FIFO order.
4. On `Full`, atomically latch the first terminal failure for that
   generation, close admission to further commands, and close/retire the
   logind connection. Calloop has already been pinged by this failed
   `try_send`, so the owner can observe the terminal latch even though the
   event itself was not admitted.
5. On `Disconnected`, treat the Session owner/event source as gone and
   immediately retire the worker generation and connection.

The terminal latch is monotonic for one controller generation. It records
the first failure reason and cannot be reset to Ready by a later event or
method result. The Session callback checks the latch before applying queued
events and again while draining. Once failed, queued messages from that
generation are diagnostic only; they cannot mutate Session state, publish
descriptors or authorize `PauseDeviceComplete`. This prevents a queued
pre-failure event from restoring authority after the missing event has made
the history incomplete.

Wake notifications may coalesce. Protocol events must never be coalesced.
If the channel callback has a per-dispatch processing budget, the remaining
queued messages must keep the event source ready for another dispatch; verify
this behavior against the exact Calloop source before implementation and do
not add an unbounded drain loop to a latency-sensitive callback.

#### Owner-to-worker commands and operation admission

The reverse direction is a separate bounded command queue owned by the worker
runtime; do not reuse the Calloop event-source receiver in the worker.

- The Session owner assigns a monotonically unique operation ID within the
  controller generation and reserves an in-flight slot before enqueueing.
- Command admission is non-blocking. A full command queue returns a typed
  local Busy/Capacity result; the owner must not claim that the operation was
  sent or accepted by logind.
- Every accepted command includes generation and operation ID. Results must
  match both before they can affect owner state.
- The worker serializes controller-affecting D-Bus operations on its one
  connection. It does not infer that dropping a future or timing out locally
  cancelled a remote method.
- The command queue's exact runtime wake primitive and the locked zbus
  5.19.3 worker executor remain implementation gates; no unbounded channel or
  periodic polling substitute is approved.

#### Stop, release and join protocol

Shutdown is not an ordinary queue message: it must remain deliverable when
the command or event queue is saturated.

1. The Session owner enters Closing and rejects new device admissions and
   new public operations.
2. It sets a generation-scoped, one-way stop latch and signals the worker
   through a dedicated runtime wake/cancellation handle that does not depend
   on either bounded queue.
3. The worker stops accepting commands and classifies outstanding operations
   as completed, failed or outcome-unknown. It must not fabricate cancellation
   or successful release for an operation whose remote outcome is unknown.
4. If the connection is still authoritative, the worker performs the
   protocol-defined release on that same connection, subject to a bounded
   deadline. It then closes the connection and records the actual terminal
   outcome.
5. Worker termination is published through a reserved one-shot terminal
   result/latch and the Calloop ping path, never by blocking on the ordinary
   event queue. The owner processes that result as a state transition.
6. The thread is joined only after its terminal outcome is observed, and not
   from a latency-sensitive Calloop callback. If the shutdown deadline
   expires, report authority/release as unresolved; a timeout is not proof
   that the connection closed or logind released the controller.

If the Session event loop itself is already unavailable, the worker must
still observe the stop latch, close its connection and terminate without
waiting for an owner acknowledgement. This is a fail-closed emergency path,
not permission to report graceful device quiescence.

#### Scope and remaining gates

This resolves the **bounded event handoff and saturation wake-up design** for
Calloop 0.14.5. It does not yet resolve the worker's zbus 5.19.3 runtime,
command-channel wake implementation, exact shutdown deadline values, or
logind method outcome reconciliation. Those require exact locked-source
inspection before Rust implementation.

No Rust source, dependency or lockfile was changed. No build, test,
formatting, CI, ISO or hardware validation was performed.


### Session-to-logind worker command path — bounded duplex protocol

The reverse command path must not use a blocking `std::sync::mpsc::Receiver::recv`
inside the logind I/O worker: the worker would stop polling logind signals
while asleep. It must also not use an unbounded Calloop asynchronous channel,
or enqueue one detached Calloop future per command.

The workspace lockfile already resolves `async-channel 2.5.0`,
`async-io 2.7.0`, `futures-channel 0.3.34` and `zbus 5.19.3`.
These are currently transitive resolutions, not dependencies declared by
`aurea-session`; using one directly requires an explicit manifest decision
and must not be done as an incidental lockfile update.

#### Selected command admission shape

Use a **bounded async command mailbox** between the Session owner and the
private worker runtime. The concrete candidate is `async_channel::bounded`
with a small, explicitly documented capacity and non-blocking
`try_send` from the Session owner.

- The Session owner remains the only producer of authorized controller
  commands.
- The worker is the sole consumer and serializes controller-affecting D-Bus
  operations on its one connection.
- A full mailbox returns a typed local capacity/busy result immediately.
  The owner must not block, retry in a tight loop or report the command as
  accepted.
- Every command carries controller generation, operation ID and its
  operation-specific data. The worker rejects stale generations before
  starting work.
- The mailbox capacity and maximum in-flight operation count are separate
  limits. Initially permit at most one controller-affecting method operation
  in flight; this avoids unbounded detached tasks and simplifies ordering.
- A command that is accepted into the mailbox is not yet a successful
  logind operation. Only its correlated method result can establish success.

The worker's main future must continuously select among:
1. the next logind signal from the continuously-polled signal stream;
2. the next command from the bounded mailbox;
3. completion of the one currently admitted method operation, if any;
4. the independent stop notification.

A method operation must not be awaited to completion in a branch that
suspends signal polling. Keep its future as explicit worker state and poll it
alongside the signal stream and stop notification. While one method is
pending, either reject further method admission with Busy or retain only the
strictly bounded mailbox contents; never spawn an unbounded task per command.

This ensures that a slow `TakeControl`, `PauseDeviceComplete` or
`ReleaseControl` reply does not suspend receipt of `PauseDevice`,
`ResumeDevice` or controller-loss signals. Method timeout/drop still means
outcome unknown unless the protocol supplies authoritative confirmation.

#### Independent stop notification

Shutdown must not depend on either bounded mailbox. Give the worker a
generation-scoped one-shot stop sender/receiver pair (a one-slot async
channel or equivalent cancellation primitive) that is never shared with
ordinary commands.

The Session owner sets its local Closing/stop latch first, then signals this
one-shot path. The worker's main select observes it even if the command
mailbox is full or the event channel is saturated. Stop is monotonic and
cannot be reversed by a later command.

On stop:
- reject queued commands that have not started and return explicit
  CancelledBeforeDispatch results where the event path remains available;
- allow the current method operation only the documented bounded shutdown
  policy; if its remote outcome cannot be established, record
  OutcomeUnknown rather than claiming cancellation;
- perform protocol release only when the connection and controller authority
  are still valid;
- close the connection and publish the reserved terminal outcome without
  waiting for ordinary queue capacity.

If the Session owner disappears, dropping its stop sender is also a terminal
worker condition. The worker closes the connection and exits; it does not
wait for a replacement owner or reconnect itself.

#### Runtime ownership and thread budget

The worker is a dedicated AureaOS-owned thread whose entry runs the zbus
async control loop using the zbus 5.19.3-compatible executor path. The
workspace already uses zbus with the `async-io` feature in Shell and
security-facing crates. zbus documents that its default runtime may create
internal executor/I/O helper threads; these are transport-runtime machinery,
not additional Session or device authorities.

Do not disable zbus's internal executor unless the worker explicitly assumes
and continuously drives every required executor. Do not mix the blocking and
async connection APIs on the same connection. Keep the connection, message
streams, command receiver, pending operation and stop receiver inside the
worker thread; none of these implementation handles cross into the Session
owner or public API.

The exact `zbus::block_on` and async-channel/future-selection imports and
method signatures must be checked against the locked zbus 5.19.3 and
async-channel 2.5.0 source before coding. The design decision does not
authorize adding dependencies yet.

#### Updated status

The worker/owner protocol now has a defined duplex shape:
- bounded, non-blocking owner-to-worker command admission;
- continuously polled logind signal stream;
- at most one pending controller method operation initially;
- independent stop notification;
- generation/operation correlation and explicit unknown outcomes.

Still open before implementation: exact locked-source API verification,
precise capacities and shutdown deadlines, and reconciliation rules for
remote method outcomes after connection loss. No Rust source, dependency or
lockfile was changed. No build, test, formatting, CI, ISO or hardware
validation was performed.


### zbus 5.19.3 runtime verification — worker execution boundary

The exact version page for **zbus 5.19.3** is now available and confirms
that this is the 5.x runtime model, not the zbus 6.x `default-rt` model.

The 5.19.3 crate documentation states:

- zbus supports its async API with a runtime and, by default, uses
  `async-io` for I/O;
- zbus's runtime-agnostic path uses internal executor machinery and may
  create a helper thread per connection for internal work;
- `async-io` itself runs an I/O executor thread;
- the zbus 5.x `tokio` and `async-io` features are additive, and runtime
  selection depends on the runtime current when the connection is built;
- the blocking API is separate from the async API and has its own runtime
  driving behavior.

The workspace's existing Shell and Security manifests enable zbus 5 with
`default-features = false`, `async-io` and `blocking-api`. The current
`aurea-session` manifest does not depend on zbus. Its future worker must
declare the selected zbus feature set directly; it must not rely on another
crate's feature unification as an undocumented contract.

#### Runtime decision

Keep one dedicated AureaOS Session worker thread and run one long-lived async
worker loop on it. The loop owns the zbus connection, the critical
`MessageStream`, bounded command receiver, one pending method operation and
the stop receiver.

Do not use the blocking zbus proxy API for controller operations: blocking
calls would prevent the worker from polling logind signals while a method
reply is pending. Do not call `zbus::block_on` recursively from inside a
zbus task or from a callback running on the same connection runtime.

The zbus 5.19.3 docs confirm the runtime and feature model, but the
documentation viewer does not expose the exact 5.19.3 source signatures for
the worker entry helper and builder executor controls in the inspected
pages. Therefore the exact worker entry function and whether the default
internal executor should remain enabled are **not yet approved for code**.
The safe initial policy is to leave zbus's internal executor behavior at its
documented default rather than disabling it without taking responsibility
for continuously driving it. Its helper threads are transport-runtime
implementation details; they do not own Session state, device registrations
or resource lifetimes.

#### Bounded command mailbox verification

The lockfile resolves `async-channel 2.5.0`. Its versioned API confirms:

- `bounded(capacity)` creates a finite-capacity channel;
- `Sender::try_send` returns immediately with `Full(value)` or
  `Closed(value)`, rather than waiting;
- `Receiver::recv` is awaitable and wakes when a message arrives or the
  channel closes;
- channel closure prevents new sends but permits already queued messages to
  be received.

This matches the Session owner admission requirement. The sender handle
must remain private to the Session command adapter; do not clone it into
unrelated domains, because every additional producer weakens command
ordering and makes authorization provenance harder to audit.

The worker loop must poll the command receiver, signal stream, current
method future and stop receiver concurrently. The exact combinator macro or
function is still a direct-dependency decision: do not import
`futures_util` or `futures_lite` only because it happens to be present
transitively in Cargo.lock. Declare the smallest direct dependency only after
the exact 5.19.3 API/source review confirms it is needed.

#### Corrected thread and ownership statement

The earlier wording that implied one physical thread for all zbus machinery
was too strong. The selected architecture has one **Session protocol worker
authority**, while zbus 5.19.3's async-io/internal executor may use separate
transport helper threads. Those threads do not become independent logind
controllers and must never mutate Session state. Thread-count/resource
limits and worker shutdown must account for the library's documented helper
threads rather than pretending they do not exist.

No Rust source, dependency or lockfile was changed. No build, test,
formatting, CI, ISO or hardware validation was performed.


### Logind controller loss and method-outcome reconciliation — source-verified

The official `org.freedesktop.login1.Session` contract distinguishes controller
ownership, device ownership and the synchronous pause acknowledgement. These
must remain separate in AureaOS state.

#### Guarantees established by the logind contract

- `TakeControl(false)` requests exclusive controller ownership for the
  session's D-Bus connection. Only one connection can control a session at a
  time. If another controller exists, the non-forcing request fails; AureaOS
  must not use `force=true` to evict it.
- `ReleaseControl()` relinquishes controller ownership and releases all
  devices acquired by that controller with `TakeDevice()`.
- Closing the D-Bus connection implicitly releases controller ownership and
  all devices acquired through it. This is the authoritative fail-closed
  recovery boundary after connection loss; no second controller connection
  is needed to clean up the old connection's ownership.
- `PauseDevice("pause")` is the synchronous pause request. The controller
  must respond with `PauseDeviceComplete(major, minor)` within the limited
  time logind grants. For `force`, the device has already been paused and
  the signal is asynchronous notification. For `gone`, the device was
  unplugged; no `ReleaseDevice()` is required and the major/minor pair may
  later be assigned to a new device.
- A `ResumeDevice` signal carries a new file descriptor. The consumer must
  switch to the new descriptor and close the old one; the descriptors are
  not generally guaranteed to refer to the same underlying kernel open file
  description.

These semantics are documented by systemd's Session D-Bus interface and
its versioned logind API documentation.

#### AureaOS operation state and reconciliation

**TakeControl**

1. Enter `AcquiringController` before dispatch.
2. Only a successful method reply received on the still-current connection
   and controller generation may establish `Controlled`.
3. A definite logind error (including an existing controller) is
   `AcquisitionDenied`; do not retry with force.
4. If the connection is lost or the reply cannot be established, classify
   the method result as `OutcomeUnknown`, retire that connection/generation,
   and do not publish Session readiness.
5. Once the old connection is confirmed closed, logind's implicit-release
   rule guarantees that it no longer owns control or its acquired devices.
   A later fresh acquisition may be attempted only as a new generation
   after identity/session validation is repeated. Never infer ownership from
   a timed-out future or a stale success result.

**PauseDeviceComplete**

1. Accept this operation only for a current-generation `PauseDevice`
   event whose type is exactly `pause`, and only after the Session owner
   has confirmed the relevant device consumers are quiescent.
2. Correlate the acknowledgement to the exact major/minor registration and
   pause operation. It is not a generic session pause completion and must
   not be sent for `force` or `gone`.
3. A successful method reply confirms that logind accepted the synchronous
   acknowledgement; it does not authorize reopening the device or restore
   device availability.
4. If the call was not dispatched, report `NotDispatched`. If it was
   dispatched but its reply is lost, timed out or the connection closes,
   report `OutcomeUnknown`; do not automatically resend it on a replacement
   connection. Retire the controller generation and treat affected device
   descriptors as unavailable. Logind may independently force-complete the
   pause after its deadline.
5. For `force`, record that logind has already paused the device and ensure
   consumers are torn down; no synchronous acknowledgement is required.
   For `gone`, retire that registration without `ReleaseDevice()`; a
   later device with the same major/minor values is a new registration
   generation, not continuation of the old one.

**ReleaseControl and connection teardown**

1. Begin orderly release only after Session has stopped new admissions and
   all device consumers have completed their own teardown.
2. Prefer explicit `ReleaseControl()` on the same live controller
   connection. A confirmed successful reply yields `ReleaseConfirmed`.
3. If dispatch or reply outcome is uncertain, close/retire the connection.
   Once closure is confirmed, the logind contract guarantees implicit
   release of controller and all its `TakeDevice()` acquisitions. Record
   `ConnectionClosedImplicitRelease`, not a fabricated successful
   `ReleaseControl()` reply.
4. If the worker cannot confirm that its connection has actually closed,
   ownership cleanup remains `Unresolved`; a local timeout alone is not
   proof of closure.
5. Do not reconnect transparently or reuse old device descriptors,
   registration handles, queued events or operation IDs in a new controller
   generation.

#### Required state distinctions

The private Session implementation must distinguish at least:

- method not dispatched;
- method dispatched and confirmed successful;
- method rejected with a definite remote error;
- method dispatched but remote outcome unknown;
- controller authority lost;
- connection closure confirmed (therefore implicit logind release);
- orderly release explicitly confirmed;
- cleanup unresolved because connection closure is not confirmed.

This is deliberately not a public generic cancellation/error API. These are
Session/logind protocol states and belong to the Session implementation.
The existing generic IPC `Cancelled` category must not be used to imply
that a remote D-Bus method was cancelled or rolled back.

#### Consequences for worker and resource ownership

The dedicated logind worker remains the sole owner of its D-Bus connection
and method futures. It reports typed, generation-correlated facts to the
Session owner; it never declares Display/Input resources quiescent. The
Session owner coordinates consumers and decides whether a `pause`
acknowledgement is authorized. The worker performs the D-Bus call only after
that owner decision.

On connection loss, the worker must latch terminal authority loss before
publishing any further ordinary event. Queued messages from the dead
generation are diagnostic only. Received `ResumeDevice` FDs that have not
been committed to a current registration are closed; no stale descriptor
may cross into a replacement generation.

**Status:** the logind protocol's controller/device cleanup guarantees and
the three method reconciliation rules are now specified. Exact Rust
implementation APIs, concrete deadlines/capacities and runtime fault
injection remain open for the later implementation/validation phase. No
Rust source, manifest, dependency or lockfile was changed. No build, test,
formatting, CI, ISO or hardware validation was performed.


### Session owner state machine and backend-event fidelity — source-backed

The current `aurea-session` implementation was inspected directly in
`Aurea-Platform/aurea-session/src/session.rs`,
`session/backend/mod.rs`, `session/backend/libseat.rs` and its manifest.
This is a source audit, not a claim that the future logind backend is already
implemented.

#### Current implementation facts

- `AureaSession` directly owns `LibseatBackend`; the backend module privately
  declares only `libseat`. There is no backend trait or logind implementation.
- Session lifecycle is represented by two booleans, `active` and
  `disable_pending`, rather than an explicit lifecycle state.
- The libseat callback translates `SeatEvent::Enable` to
  `SessionEvent::Activate` and `SeatEvent::Disable` to
  `SessionEvent::Pause`. The callback forwards these through an unbounded
  standard MPSC channel; dispatch drains the channel into a vector.
- The public event therefore loses backend-specific cause and device identity.
  It cannot represent logind's distinct `pause`, `force` and `gone`
  events, nor a per-device `major/minor` registration.
- `acknowledge_disable()` calls `LibseatBackend::acknowledge_disable()`,
  which calls `Seat::disable()`. This is a libseat protocol operation; it
  must not be mechanically reused as the implementation of logind's
  per-device `PauseDeviceComplete(major, minor)`.
- Session device registrations are owned in a map. A device token is scoped
  to the session instance using an `Rc` identity; close failures are retained
  as diagnostic-only unresolved registrations. `close_all_devices()`
  attempts all closes and reports unresolved outcomes.
- The manifest currently depends on `libseat = 0.2.4`, `rustix` and
  `calloop = 0.14.5`; it does not depend on zbus.

#### Ownership decision

Keep one authoritative Session owner responsible for lifecycle state,
device-registration identity, admission policy and coordination with
Display/Input consumers. A private backend/transport worker may own its
connection, file descriptors delivered by that transport, protocol streams
and method futures. It reports typed facts to the Session owner; it never
changes Session state or closes consumer-owned duplicates on its own.

The Session owner alone decides whether a device pause is safe to acknowledge.
The worker may issue `PauseDeviceComplete` only after receiving an explicit,
current-generation owner authorization tied to the exact device registration
and pause event. The worker must reject stale or duplicate authorizations.
The owner must not wait synchronously for the worker from a Calloop callback.

Do not introduce a public `SessionBackend` trait merely to abstract libseat
and logind. The protocol semantics differ: libseat Disable is seat-wide and
acknowledged through its API; logind PauseDevice is device-scoped and has
three distinct causes. First define the backend-neutral lifecycle/event
contract and prove both mappings; only then decide whether a private trait
reduces real duplication without erasing semantics.

#### Required lifecycle model

The internal owner state must distinguish these semantic phases (the final
Rust enum names remain an implementation choice):

1. **Starting** — no device admission; backend identity and authority are
   being established.
2. **ReadyInactive** — authority is established but the session is not
   currently active; no new device access is published.
3. **ReadyActive** — authority and active-session state permit controlled
   device admission.
4. **Quiescing** — new admissions are closed; the owner is coordinating
   Display/Input and all other registered consumers for a specific pause,
   disable or shutdown cause.
5. **Paused** — the relevant resources have been quiesced and the backend's
   protocol-specific acknowledgement/transition has been completed.
6. **AuthorityLost** — no new operations or admissions; all descriptors and
   registrations from that controller generation are unavailable. This is
   terminal for that generation.
7. **Closing** — orderly teardown is in progress; no new public operations.
8. **Closed** — backend connection/seat ownership is confirmed released and
   all locally owned registrations have been resolved.
9. **FailedUnresolved** — cleanup or authority closure cannot be confirmed;
   diagnostics are retained and the service must not report clean shutdown.

These are semantic states, not a recommendation to expose every state in a
public API. A transition must carry its controller generation and, for
device-scoped work, stable registration identity plus descriptor generation.
A new controller generation never inherits old tokens, descriptors, pending
acks or queued events.

#### Event fidelity required before backend migration

The backend-neutral event contract must preserve, rather than flatten:

- seat/session activation and deactivation as session-level transitions;
- device pause cause as a closed typed set equivalent to `pause`, `force`
  and `gone` where the backend provides it;
- the exact device registration identity and backend device key;
- resume with an owned replacement descriptor and a new descriptor
  generation;
- controller/transport authority loss as a terminal generation event;
- operation correlation for acknowledgements and release outcomes.

A backend that cannot provide a field must represent that absence explicitly;
it must not fabricate a device cause or identity. In particular, libseat's
current `Enable/Disable` callback cannot be advertised as equivalent to
logind's device-level pause protocol.

#### Concrete gap and next implementation gate

The current API's `SessionEvent::Pause` and `disable_pending` cannot safely
carry the logind protocol. Before implementing the logind worker, define a
dedicated private Session event/state module with typed session transitions,
typed per-device pause causes, generation-scoped operation correlation and
explicit authority-loss handling. Keep transport-specific D-Bus types and
zbus handles private to the backend module. Preserve the existing libseat
behavior through an explicit mapping; do not silently change the meaning of
its Disable acknowledgement.

The next source trace must cover the exact Display/Input consumer teardown
acknowledgements and the current Calloop dispatch owner, so the owner can
aggregate quiescence without blocking the event loop. It must also specify
what happens when one consumer fails or times out: no pause completion,
no false quiescence, invalidate the affected generation and enter a visible
failed state.

**Status:** the current owner/backend mismatch and the lifecycle/event
requirements are documented. No Rust code, manifest, dependency or lockfile
was changed. No build, test, formatting, CI, ISO or hardware validation was
performed.


### Session quiescence — concrete Display and Input consumer trace

This update reopens the participant boundary against the current `main`
sources rather than relying on earlier inventory summaries. The relevant
implementation files are:

- `components/aurea-desktop/src/composition/worker_entry.rs`
- `components/aurea-desktop/src/composition/display/owner.rs`
- `components/aurea-desktop/src/composition/display/worker_lifecycle/manager.rs`
- `components/aurea-desktop/src/composition/session/owner.rs`
- `Aurea-Platform/aurea-input-linux/src/backend.rs`
- `Aurea-Platform/aurea-input-linux/src/session_access.rs`

#### Current production composition — exact distinction

The current Desktop worker:
- creates one `SessionOwner` and registers its readiness source on the
  compositor Calloop loop;
- discovers the seat's primary DRM candidate, admits it through that Session,
  and constructs a `DisplayDeviceOwner`;
- registers the DRM hotplug source and processes its observations in a
  post-dispatch callback;
- coordinates Display hotplug retirement and final Display teardown.

However, the current worker does **not** call
`SessionOwner::take_pending_transitions()`, create a Session participant
registry/coordinator, register the live Display owner as a Session
participant, or process Session Activate/Pause transitions. Its
post-dispatch callback is currently the DRM hotplug/reconciliation path,
not the Session lifecycle coordinator.

The current worker also does not construct `LinuxInputBackend`,
`AureaSessionInputAccess` or an authoritative Input inventory. Input is
therefore not a live participant in this Desktop worker. Do not register an
empty or placeholder Input participant.

#### Display — actual quiescence and release path

Display is a real, constructed consumer in this worker. The composition owner
retains, per admitted DRM device:
- the `DisplayDeviceRuntime` and its output/transition state;
- the primary DRM descriptor wrapper;
- the GBM manager and its descriptor duplicate;
- the original `SessionDevice` token;
- the DRM Calloop source registration;
- explicit lifecycle leases for GBM and the event notifier;
- scanout/framebuffer retirement obligations held by the topology and
  lifecycle owners.

The existing `DisplayWorkerLifecycleManager::teardown_owner` performs
important work before `DisplayDeviceOwner::shutdown`:
1. It determines the exact published outputs for the device.
2. It validates and executes the batch scanout-disable operation.
3. It records the detached-output retirement obligation before attempting
   resource retirement, so a failed retirement does not replay the irreversible
   scanout-disable operation.
4. It retires detached outputs and refuses owner shutdown while any logical
   output remains published.
5. It invokes the per-device owner shutdown and removes the owner from the
   registry only after shutdown succeeds.

The per-device `DisplayDeviceOwner::shutdown` then:
1. unregisters the DRM event source on the compositor owner thread;
2. releases the KMS event-notifier lifecycle lease;
3. recovers pending single-CRTC and multi-CRTC routes after event-stream
   teardown;
4. retries completed framebuffer retirement and lease release;
5. retries published-resource recovery and aborted prepared KMS resource
   retirement;
6. removes/destroys the GBM device and releases its lifecycle lease;
7. enters Display close only after dependent resources are gone;
8. drops the primary DRM descriptor and completes Display close;
9. returns the original `SessionDevice` token to the same Session owner.

A recoverable Display-side failure retains progress in the owner for a later
retry. A failed libseat close is different: Session consumes the underlying
handle and records an unresolved registration; the Display owner records the
token outcome as unresolved and cannot claim that the close can be retried.

This is a substantial concrete teardown path, but it does not by itself
complete Session quiescence. It currently serves hotplug and final worker
shutdown. It must be invoked as a participant operation only after the
Session transition has closed new admission, and its result must be returned
to the Session coordinator without dropping a blocked owner.

#### Input — actual shutdown and close semantics

The existing `LinuxInputBackend` is a Calloop `EventSource` around a
libinput context. It records its source token and refuses explicit shutdown
while that token remains registered.

After the Calloop source has been unregistered, `shutdown()`:
1. destroys the libinput context;
2. allows libinput's device close callbacks to run;
3. asks the retained session adapter to `finish_close()`;
4. reports failure if the adapter cannot account for every session device
   registration.

The adapter retains each original `SessionDevice` token separately from
libinput's descriptor duplicate. Deferred close tokens are not keyed again by
a raw descriptor number after that descriptor has been closed. A successful
`finish_close()` is the adapter's evidence that its close callbacks and
deferred registrations have been accounted for. A failure is not Quiesced;
Aurea Session remains the final authority for unresolved registrations.

The participant ordering must therefore be: stop Input admission/dispatch,
unregister the Input Calloop source, destroy the libinput context, complete
the adapter's close drain, and report the exact result. The composition owner
must retain the Input backend until this result is collected. Calling
`shutdown()` while the source remains registered is explicitly rejected.

Input's shutdown operation is destructive: the libinput context is taken and
dropped before `finish_close()` reports its result. If close accounting
fails, the coordinator must retain the backend/adapter diagnostic state and
Session unresolved-registration report; it must not pretend that the same
libinput context can simply be restarted. Recovery requires constructing a
fresh Input backend and reacquiring/revalidating devices after Session
authority is restored.

#### Correct participant order and owner-thread borrow boundary

The source-backed composition sequence for a Session Pause/Disable must be:

1. Session readiness callback dispatches the backend and queues typed
   transitions only. It must not invoke Display/Input teardown from inside
   the Session callback.
2. The callback returns and the mutable `RefCell<AureaSession>` borrow is
   released.
3. The post-dispatch composition coordinator drains the pending Session
   transitions and closes new session-device admission for the affected
   generation.
4. It invokes only participants that are actually registered and own
   resources from that Session generation.
5. Display stops new presentation work and completes its device-wide
   scanout detach/retirement path, then its event-source, GBM, DRM descriptor
   and Session token release path. Its owner remains retained on every
   incomplete result.
6. When Input is later composed, it stops ingress, unregisters its Calloop
   source, destroys libinput and completes `finish_close()`; it must not
   run while the Session RefCell dispatch borrow is held.
7. The coordinator aggregates explicit participant outcomes. It may invoke
   the backend-specific acknowledgement only when every required participant
   has proved the exact quiescence required by that backend.
8. Any failure or timeout leaves the affected Session generation and
   participant unavailable. No acknowledgement may be fabricated, and no
   old descriptor may be reused on reactivation.

Display and Input may have independent domain teardown internals, but both
must execute on the owner thread that owns their Calloop registrations and
the non-Send Session. Do not move their `Rc`, `RefCell`, descriptors or
resource owners to the logind I/O worker.

#### Backend distinction and design consequence

The present libseat Disable path is seat-wide and has a deferred
`acknowledge_disable()` call. The future logind backend adds device-scoped
`PauseDevice(major, minor, cause)` and `ResumeDevice(major, minor, fd)`
events. The participant coordinator may share the owner-thread sequencing
and outcome aggregation, but it must preserve the event scope and backend
acknowledgement semantics. A logind `pause` event must identify the exact
device participant(s); `force` and `gone` cannot be treated as a pending
synchronous acknowledgement.

Do not create a generic public pause/resume API in AURORA Runtime, a global
event bus, a second Session owner, or a duplicate Input/Display access
adapter. The participant coordination remains a composition-owned boundary.
The domain owners keep their teardown and recovery policy.

#### Immediate integration blockers

The next implementation design must resolve these source-backed gaps before
any Session participant code is added:

- The worker's current post-dispatch callback handles hotplug only; define
  how Session transition draining is composed into the same owner-thread
  dispatch cycle without starving hotplug or re-entering source callbacks.
- Display hotplug/final shutdown teardown is implemented, but its Session
  Pause/Enable participation and restoration are not wired.
- Input's backend/adapter shutdown path exists, but Input is not constructed
  in this worker; no participant may be registered until its complete startup,
  source registration, teardown and fresh-recovery path are composed.
- A failed Display teardown must remain retained on the worker thread. The
  current runtime source teardown and worker-return boundary must not destroy
  a still-live Display/Session owner. The Shell recovery lifecycle must remain
  able to communicate with that worker until terminal completion or an
  explicitly approved fatal policy.
- Participant completion must report more than a boolean: preserve stable
  participant identity, Session controller generation, device registration
  identity, completed release stages and unresolved diagnostic outcomes.

**Status:** Display's concrete teardown stages and Input's concrete libinput
shutdown stages are now traced against source. The live Desktop composition
still has no Session transition coordinator, Display Session participant
registration or Input participant. No Rust code, dependency or lockfile was
changed. No build, test, formatting, CI, ISO or hardware validation was
performed.


### Session participant protocol — reconcile existing scaffold with real pause semantics

This section reviews the existing Desktop coordinator implementation rather
than introducing a second framework. Current sources:

- `components/aurea-desktop/src/composition/session/coordinator/participants.rs`
- `components/aurea-desktop/src/composition/session/coordinator/participant.rs`
- `components/aurea-desktop/src/composition/session/coordinator/coordination.rs`
- `components/aurea-desktop/src/composition/session/owner.rs`
- `components/aurea-desktop/src/composition/display/owner.rs`
- `components/aurea-desktop/src/composition/display/worker_lifecycle/manager.rs`

#### Existing scaffold that should be retained

The existing code already provides useful foundations:
- stable composition-assigned participant IDs;
- participant generations that reject stale results;
- explicit Active, Quiescing, Quiesced, Reactivating and Blocked states;
- exact-key validation and duplicate/missing owner detection;
- explicit blocked-phase recovery;
- registry-only ownership, without moving domain resources into the registry;
- a separate owner-thread participant trait and aggregate coordinator.

Do not create a replacement registry, generic lifecycle framework or event bus.

#### Contract mismatch that must be resolved before adapters

The current `SessionParticipant` documentation says Quiesce must not retire
the participant's registration or destroy resources required by its resume
path. The current Display hotplug/final-shutdown operation instead performs
full retirement: it disables and retires outputs, destroys GBM/KMS dependent
resources, closes Display, drops its descriptor and returns its
`SessionDevice` registration to Aurea Session. It is correct for removal
and final shutdown, but it is not a resumable pause operation.

The registry currently treats Quiesced as a reusable participant slot and
increments its participant generation on reactivation. That generation is
only the coordinator's participant-operation generation; it is not the
Session controller generation, the physical device generation, the DRM
descriptor generation or the logind device registration identity. These
identities must remain separate.

The coordinator's current all-participant methods also assume a single
whole-inventory phase. They do not model a device-scoped pause, an independently
removed device, or a pause and removal racing for the same participant. Do not
stretch these methods to cover those semantics by adding booleans.

#### Normative distinction: pause, forced revoke, gone, resume, retire

For the selected logind device-control protocol, use the actual
`PauseDevice(major, minor, type)` event semantics:

- `pause`: logind requests synchronous graceful pause. The owner must stop
  access to that exact device and send `PauseDeviceComplete(major, minor)`
  after its dependent consumers have relinquished the device access required
  by the protocol.
- `force`: logind has already revoked access; this is an asynchronous
  observation, not a pending graceful acknowledgement. Mark the device
  unavailable and invalidate every access-dependent object. Do not send
  `PauseDeviceComplete` as though this were a `pause` request.
- `gone`: the device was unplugged. Retire that device registration and its
  participant association; do not wait for a resume or call ReleaseDevice
  merely to acknowledge disappearance.
- `ResumeDevice(major, minor, fd)`: this supplies a new descriptor. Validate
  the event against the exact registered device and current controller
  generation, then reconstruct or rebind domain resources. Do not reuse the
  previous descriptor or assume the numeric FD or underlying kernel open
  description is the same.
- `ReleaseDevice` / controller release: final retirement of the logind
  device registration, distinct from a temporary pause.

A Session-wide libseat Disable event and logind's per-device PauseDevice event
are not interchangeable. The common participant machinery may share owner
thread sequencing, but the backend adapter must preserve the scope and
acknowledgement semantics of each source.

#### Required coordinator transaction identity

Every operation must be scoped by a complete internal transaction identity
containing, at minimum:
- the current Session controller generation;
- the participant slot ID and participant-operation generation;
- the canonical physical device identity (major/minor plus the validated
  domain identity, not a raw FD number);
- the device-registration generation issued by the Session backend;
- the operation kind (graceful pause, forced revoke, disappearance, resume,
  final retirement).

A result for an older controller, participant, device registration or
operation must be rejected as stale. Do not collapse these generations into
one counter.

The registry's current `SessionParticipantKey` remains useful as the
participant-slot component, but it is not by itself sufficient to authorize a
logind device operation.

#### Owner-thread event transaction

For a graceful logind `pause`, the composition owner must perform this
sequence without awaiting the operation in the signal-polling worker:

1. The logind I/O worker decodes and validates the signal envelope and
   transfers a bounded typed event to the Session owner. It does not own
   Display/Input resources.
2. The Session owner resolves the exact device registration and snapshots
   the current participant(s) bound to that device.
3. It closes admission for new operations on that device before invoking
   domain code.
4. It asks each actual consumer of that device to stop new submissions and
   reach its domain-specific safe point. All callbacks execute on the
   owner thread, outside any mutable Session borrow.
5. The result must distinguish the consumer becoming safe, descriptor
   release, dependent-resource retirement, and unresolved cleanup. A single
   boolean is insufficient.
6. Only when the backend's required graceful-pause condition is proven does
   the Session owner issue `PauseDeviceComplete` on the same live controller
   connection and for the exact major/minor pair.
7. The coordinator records completion only after the method call is
   confirmed. A lost connection or uncertain method outcome invalidates that
   controller generation; it must not be silently retried as a second
   acknowledgement.

The worker must continue polling logind signals while this transaction is
pending. The owner-thread quiescence operation must not block the I/O worker
or its bounded event handoff. If the event queue is saturated, the controller
generation fails closed through the reserved terminal-failure path; do not
drop a pause event and continue operating.

#### Domain-specific pause versus retirement

Display needs two distinct operations, not one overloaded `shutdown()`:

- **Temporary pause:** stop new presentation work; perform the required
  scanout detach/disable and retire access-dependent KMS/GBM/framebuffer
  objects; relinquish or replace the old device descriptor according to the
  backend contract; preserve logical output configuration and stable
  composition identity where safe. The participant remains registered but
  unavailable until a new descriptor is validated and Display is reconstructed.
- **Final retirement:** additionally remove logical outputs, retire the
  device participant, release the backend device registration, and remove
  the owner from the composition registry. Used for `gone`, hot-unplug,
  explicit device removal and final Desktop shutdown.

The current Display worker lifecycle is a source-backed basis for final
retirement. It is not yet a complete temporary-pause/resume implementation.
The missing scanout and descriptor replacement semantics must be designed
against the exact KMS/GBM ownership graph before a Display participant adapter
is written.

Input likewise needs to distinguish temporary libinput suspension/recreation
from final backend shutdown. The existing `LinuxInputBackend::shutdown()`
destroys its libinput context and drains Session registrations; it is a
final teardown primitive, not proof of a resumable logind pause adapter.
The replacement Input context must use the newly supplied descriptor(s) and
must publish availability only after device identity and capabilities are
revalidated.

#### State and retry rules

- A `pause` request can complete once only. Duplicate or stale requests are
  rejected by transaction identity.
- A `force` event moves the device to unavailable/revoked; it does not enter
  the graceful-pause acknowledgement path.
- `gone` retires the device and invalidates pending pause/resume work for its
  registration generation.
- A `ResumeDevice` for a retired or mismatched registration is rejected and
  its received FD is closed.
- A failed participant stays Blocked with its exact operation phase and
  diagnostic evidence. Recovery is an explicit new transaction, not a
  generic retry of every participant.
- If a partial pause succeeds for some consumers and fails for another, the
  device remains unavailable. Successful consumers stay quiesced; do not
  reactivate them just to roll back the failure.
- If `PauseDeviceComplete` outcome is unknown, the controller generation
  becomes invalid and the device stays unavailable. Do not resend on a new
  connection because the new controller does not own the original transaction.
- Participant slot retirement is allowed only after final resource retirement
  is positively reported. A temporary pause never removes the slot.

#### Implementation gate

Before code changes:
1. Define the backend-neutral internal transaction identity and typed
   participant outcome vocabulary in the existing coordinator folder.
2. Decide whether the current registry state machine can express
   device-scoped concurrent operations without weakening its generation
   checks. If not, evolve it in place with explicit per-device operation
   records; do not add a second registry.
3. Specify Display temporary pause and fresh-descriptor reconstruction
   separately from its existing final teardown path.
4. Specify Input temporary suspension/recreation separately from
   `LinuxInputBackend::shutdown()`.
5. Only then add concrete adapters and wire the Session owner post-dispatch
   coordinator. No placeholder Input participant is permitted.

**Status:** existing participant scaffolding is retained, but its current
Quiesce/Reactivate abstraction is not yet sufficient for logind's
device-scoped pause/force/gone/resume protocol. No Rust code or dependency
was changed. No build, test, formatting, CI, ISO or hardware validation was
performed.


### Session participant registry — device binding and transaction scope

The source audit resolves the registry design question. The existing
participant slot must remain the identity of a long-lived domain owner; it
must not be repurposed as a physical device registration.

Evidence from current source:

- `SessionDeviceId` is already a public opaque registration identity,
  allocated monotonically by `AureaSession::open_device` and retained by
  each `SessionDevice` token. It is not a raw descriptor number.
- A `DisplayDeviceOwner` owns exactly one admitted DRM device and is retained
  in `DisplayDeviceOwnerRegistry` under `DrmDeviceIdentity`. Display
  therefore naturally supports one participant slot per concrete DRM owner.
- `LinuxInputBackend` owns one libinput context. Its Session adapter retains
  multiple `SessionDevice` tokens, one per device opened by libinput. Input
  therefore cannot be modelled as one participant slot per physical device
  without splitting ownership of the shared libinput context.
- The current participant registry has one state and one generation per
  participant slot, and its coordinator methods operate on the whole
  inventory. That model cannot represent independent per-device pause,
  disappearance and resume while one owner has multiple device registrations.

#### Decision: preserve owner slots; add device bindings and per-registration operations

Do not make participant identity synonymous with device identity. Evolve the
existing registry in place with three distinct layers:

1. **Participant slot** — stable identity of the actual owner-thread domain
   object (for example one Display DRM owner or the shared Input backend).
   Its lifecycle generation changes only when that owner slot is retired and
   replaced. A temporary device pause does not increment it.
2. **Session device binding** — an opaque binding between a participant slot
   and one exact `SessionDeviceId`, plus the canonical device identity
   validated by that domain. A participant may have several bindings; one
   Session registration must not be bound to two unrelated owners. Bindings
   are created only after successful Session admission and domain validation.
3. **Device operation transaction** — an independent record for one binding
   and one operation. It carries the Session controller generation, exact
   participant key, SessionDeviceId, device-registration generation,
   canonical identity and operation sequence/kind. Its state and outcome are
   independent of other registrations owned by the same participant.

The operation registry must serialize conflicting operations for the same
binding while allowing unrelated bindings to progress independently. In
particular, pause and gone racing for one registration must resolve through
one terminal ordering; a second operation cannot overwrite or consume the
first operation's acknowledgement. A shared Input owner may receive several
device operations, but the coordinator must pass the exact affected
registration scope to the owner and must not shut down the whole libinput
context merely because one registration was paused.

#### Consequences for existing coordinator APIs

- Keep `SessionParticipantKey` as owner-slot identity. Do not overload its
  generation with Session controller, device or operation generations.
- Replace whole-inventory `quiesce_all` / `reactivate_all` as the protocol
  primitive with exact-binding transaction dispatch. A seat-wide libseat
  Disable may still deliberately construct a transaction batch covering all
  current bindings, but it must retain the backend's seat-wide acknowledgement
  semantics.
- Do not use a participant-wide `Quiesced` state to claim that all devices
  belonging to a shared owner are unavailable. Track availability and
  operation progress per binding; derive owner-level readiness only from the
  set of its bindings and domain state.
- Participant retirement remains a separate owner lifecycle operation and is
  allowed only after all bindings have reached their required terminal
  release state. A temporary pause keeps the participant slot and binding
  association available for a validated resume.
- The owner operation contract must receive a typed operation context with
  the exact binding and transaction key. Returning only `Quiesced` or
  `Reactivated` is insufficient; report distinct milestones for admission
  closure, consumer safe point, descriptor disposition, dependent-resource
  disposition, backend acknowledgement and unresolved cleanup.
- A stale controller generation, participant generation, device-registration
  generation or operation sequence must be rejected before the domain owner
  touches any resource.

#### Domain mapping

**Display:** each `DisplayDeviceOwner` maps to one participant slot and one
primary SessionDevice binding. Its existing full teardown remains the
final-retirement path. Temporary pause and reconstruction are separate
operations to be designed against the KMS/GBM/scanout ownership graph.

**Input:** one `LinuxInputBackend` participant slot may own multiple
SessionDevice bindings through its libinput session adapter. A per-device
pause must stop and account for the exact libinput device registration while
preserving unrelated devices and the shared context where libinput semantics
permit it. If the current adapter cannot expose that scoped operation, extend
the existing adapter rather than creating a second Session/Input adapter.
A whole-context shutdown remains a batch/final-teardown operation, not the
implementation of a single-device pause.

#### Implementation order

1. Define opaque binding and transaction identity types inside the existing
   composition Session coordinator.
2. Add explicit binding registration/unregistration and exact-scope lookup
   to the existing registry, preserving participant-slot generation checks.
3. Define typed per-device operation states, conflict rules and terminal
   ordering for pause/force/gone/resume/release.
4. Adapt Display first because its current owner is already per DRM device;
   do not yet claim temporary pause is implemented.
5. Adapt Input only after the current libinput adapter's per-device
   close/reopen semantics are source-traced and its shared-context behavior
   is specified.
6. Keep the existing seat-wide libseat Disable path as an explicit batch over
   all Session bindings until a different backend is actually integrated.

**Status:** the registry granularity decision is now source-backed. No Rust
code, dependency or lockfile was changed. No build, test, formatting, CI,
ISO or hardware validation was performed.


### Session device transaction state machine — conflict and ordering rules

The next source trace confirms that Input already retains the original
`SessionDevice` token for each libinput-opened descriptor, but the
composition coordinator cannot currently address that token by its stable
`SessionDeviceId`: `AureaSessionInputAccess` stores tokens in a private
map keyed by the duplicated descriptor's raw FD and does not expose a
per-registration operation handle. The raw FD is only a close-callback
correlation key; it must never become the coordinator identity. The
`SessionDeviceId` remains inside the retained token and is the identity
that must be surfaced through a narrowly scoped internal adapter contract
when Input gains per-device pause support.

The Input adapter also demonstrates why a whole-context operation is not
equivalent to a per-device pause: `LinuxInputBackend::shutdown` destroys
the complete libinput context, and `finish_close` expects all close
callbacks to have completed. That is a valid final/batch teardown path, not
a safe implementation for one device while unrelated devices remain active.

#### Canonical transaction record

Each binding operation is represented by one immutable key plus mutable
state. The key contains:

- Session controller generation;
- participant slot key (ID and owner generation);
- SessionDeviceId;
- device-registration generation (distinct from SessionDeviceId, which is
  an identity and is never reused within its Session);
- canonical physical identity validated by the domain (DRM identity for
  Display; validated input device identity for Input);
- monotonically increasing operation sequence within that binding;
- operation kind.

The operation sequence prevents an older completion from satisfying a newer
operation on the same binding. It is not a replacement for any of the other
generations. The received FD number is deliberately absent.

A binding is unique within one Session controller generation. Rebinding after
a new controller generation requires fresh Session admission and fresh domain
identity validation. A retained old SessionDevice token cannot be rebound to
a new controller.

#### Binding lifecycle

The binding state is separate from the participant owner-slot state:

| State | Meaning | Permitted next states |
|---|---|---|
| Admitted | Session registration and domain identity validated; new work permitted | PausePending, ForceRevoked, Gone, ReleasePending |
| PausePending | Exact graceful pause accepted; admission closed | Quiescing, Gone, ControllerLost |
| Quiescing | Owner is draining exact-device work and dependent resources | Quiesced, Blocked, Gone, ControllerLost |
| Quiesced | Required safe point and descriptor disposition proven | ResumePending, Gone, ReleasePending, ControllerLost |
| AckPending | Quiescence proven; exact backend acknowledgement is being issued | PauseAcknowledged, ControllerLost |
| PauseAcknowledged | Backend confirmed the one required pause acknowledgement | ResumePending, Gone, ReleasePending, ControllerLost |
| ForceRevoked | Backend has already revoked access; old access objects invalid | ResumePending, Gone, ReleasePending, ControllerLost |
| ResumePending | Fresh descriptor received and validation/reconstruction underway | Admitted, Blocked, Gone, ControllerLost |
| ReleasePending | Final release requested; no new work allowed | Retired, Blocked, ControllerLost |
| Gone | Device disappeared; registration is terminal and cannot resume | Retired |
| Blocked | Exact operation cannot be proven complete; binding stays unavailable | Explicit recovery transaction or Retired |
| Retired | Registration and binding are terminally removed | none |

This table is a coordinator protocol model, not a claim that the current
libseat backend emits all these events. The libseat Pause/Activate adapter
must use a seat-wide batch and its deferred Disable acknowledgement; it must
not manufacture per-device PausePending or ResumePending records.

#### Conflict rules

1. **One active operation per binding.** A second pause, resume or release
   cannot begin while a nonterminal operation owns that binding.
2. **Gone dominates pending work.** If physical disappearance is confirmed
   while pause/resume is pending, mark the binding Gone, invalidate the
   pending operation sequence and close any newly supplied descriptor.
   No pause acknowledgement is issued for a gone device.
3. **Force is not graceful pause.** Force invalidates the old access
   generation immediately. Any in-flight graceful operation becomes stale;
   no PauseDeviceComplete is sent for force.
4. **Resume requires a previously resumable binding.** Accept a fresh
   descriptor only for the exact controller generation and physical
   registration that was paused/revoked. A descriptor for a Gone or Retired
   binding is closed and rejected.
5. **No rollback to Active after partial pause.** If one dependent consumer
   fails after another has quiesced, the binding stays unavailable. Recovery
   continues forward from recorded milestones; it does not restart consumers
   whose resources have already been destroyed.
6. **Acknowledgement is one-shot.** Move to AckPending before calling the
   backend. Move to PauseAcknowledged only after confirmed success. If the
   method result is uncertain because the connection was lost, invalidate
   the controller generation; never retry the acknowledgement on a new
   controller.
7. **Retirement is terminal.** A SessionDevice registration is retired only
   after the exact backend close/release outcome is known. If the backend
   consumes a close handle but reports failure, record unresolved/unknown;
   do not fabricate a retry handle.
8. **Owner lifetime is independent.** A participant owner can remain Active
   while one of its bindings is Quiesced or ForceRevoked and other bindings
   remain Admitted. The owner is retired only after all of its bindings are
   terminal and its domain shutdown has completed.

#### Milestones required from domain owners

A domain result must be structured evidence, not a success boolean. The
minimum milestone vocabulary is:

- admission closed for this binding;
- new submissions stopped;
- in-flight work drained or invalidated;
- dependent resources detached/retired;
- old descriptor duplicate released;
- original SessionDevice registration returned or retained as unresolved;
- fresh descriptor validated (resume only);
- dependent resources reconstructed (resume only);
- backend acknowledgement confirmed (graceful pause only).

Each milestone is monotonic within one transaction. A later retry may add
evidence but cannot erase completed irreversible work. A result carrying an
older transaction key is discarded as stale and cannot mutate current state.

#### Input-specific implementation boundary

The current Input adapter's raw-FD map remains private implementation detail.
To support exact registration operations, the existing adapter will need an
internal registration table that retains both:
- the opaque SessionDeviceId and original SessionDevice token;
- the current libinput descriptor correlation needed for its close callback.

A per-device operation must be executed through libinput's supported
device-removal/re-addition lifecycle on the owner thread. The adapter must
prove that removing one device closes exactly its corresponding registration
without destroying unrelated devices or the shared context. If libinput's
actual event/handle semantics cannot provide that guarantee for the selected
pause event, the safe fallback is to keep the entire Input backend unavailable
for that Session batch; it is not acceptable to close unrelated devices while
reporting a per-device success.

This requires a source-level trace of libinput device removal, descriptor
close callbacks and udev re-addition before implementation. The current
`LinuxInputSession` trait is intentionally too small to express a scoped
suspend/resume operation. Do not add a generic callback or expose raw FD
numbers through the public API.

**Status:** transaction states, one-operation-per-binding conflict rules,
one-shot acknowledgement semantics and owner/binding separation are now
defined. Input's stable-token/raw-FD boundary is identified as a concrete
implementation gap. No Rust code, dependency or lockfile was changed. No
build, test, formatting, CI, ISO or hardware validation was performed.


### Permission Broker — application D-Bus adapter composition

**Update — 2 January 2027:** the Shell now registers
`org.aureaos.PermissionBroker1` on the existing
`org.aureaos.Desktop1` session-bus connection at
`/org/aureaos/Desktop1`. The adapter is a separate module under the
existing Desktop1 transport folder and receives the same session-wide
`PermissionBroker` and `LinuxSessionBusCallerResolver` instances already
used by the other Desktop1 interfaces; it does not create a second broker
or claim the privileged administration trait.

The adapter derives the unique sender from the actual message header,
resolves it through `resolve_with_peer`, checks process liveness around
broker operations, and exposes only:
- `RequestCapability`, using the canonical capability/scope wire mappings
  and the shared bounded-purpose validator;
- `ListOwnGrants`, passing only the resolver-produced authenticated
  application to the broker;
- `RevokeGrant`, parsing a canonical decimal u128 identifier and delegating
  ownership verification to the broker.

The grant identifier is explicitly documented as an opaque lookup key, not
a bearer credential. A strict decimal parser and source-level unit coverage
for canonical values, overflow and malformed input were added. Tests have
not been run.

**Application client SDK implemented — 2 January 2027:** a dedicated
`Aurea-APIs/aurea-permission-client/` crate is now a workspace member. Its
`PermissionClient` owns one reusable blocking D-Bus connection and exposes
strongly typed request/list/revoke methods. It never accepts or transmits an
application ID; the service derives identity from the authenticated peer.
The grant projection deliberately omits application ID because the service
already scopes the response to the caller. The client strictly decodes
canonical capability/scope/decision IDs, validates grant records and enforces
the 4096-record response ceiling. Its default D-Bus method timeout is 135
seconds, exceeding the Shell's 120-second consent-response window; callers
may choose another timeout explicitly.

**Boundary still open:** production deployment still depends on the trusted
installed-application catalog and OS identity chain; the adapter does not
turn an unavailable or non-authoritative identity source into authorization.
The broker remains hosted by the Shell process, not a separate system daemon.

**Consent-text trust boundary:** `CapabilityRequest::purpose` is supplied by
 the requesting application, not by the trusted installed manifest. It is
therefore untrusted explanatory text and must not be presented by the trusted
consent surface as a system-verified reason, policy statement or guaranteed
outcome. The public `PermissionConsentPresentation::purpose` field now carries
this explicit contract in its source documentation. The Shell already has typed `ApproveApplicationPermission` and
`DenyApplicationPermission` interactions and validates that the response
matches the active request ID. The shared consent snapshot is exposed through
the compositor interaction channel. However, source search found no compositor
renderer consuming `permission_consent()` and no concrete trusted visual
surface displaying the request or its actions. Therefore consent transport
and Shell response handling exist, but the end-user consent UI is not
implemented end-to-end and this capability must not be described as a usable
production prompt. When the surface is implemented, it must visibly label the
purpose as an application-declared, unverified statement. Manifest-bound
purpose declarations The Shell consent queue also timestamps every request against the broker's
120-second response deadline and removes expired entries before publishing or
advancing the visible prompt. This prevents a timed-out request from remaining
at the queue head and blocking later prompts; dropping its response sender
means a late UI action cannot authorize it. The SDK's 135-second default
transport timeout remains longer than this broker wait.

remain an open design decision rather than being silently
inferred from arbitrary app strings. The authenticated identity contract
currently carries the stable application ID and declared capabilities, but no
trusted display name; the consent surface must therefore identify the caller
by its verified application ID until the installed-application catalogs carry
a validated display name. The broker now records grant creation time after
the consent response, not before the user may spend up to 120 seconds reviewing
it.

No build, formatting, test, CI, ISO or hardware validation was performed.


### Permission Broker — logind session removal integration

**Implementation update — 2 January 2027:** `Aurea-Shell/aurea-shell/src/system_permissions/session_lifecycle/` now owns a dedicated blocking D-Bus listener for `org.freedesktop.login1.Manager.SessionRemoved`. The listener installs its match rule before `SystemPermissionManager` resolves the current session ID, closing the lookup-to-subscription race. It uses a bounded signal queue and owns a cancellation connection; dropping the manager closes the connection and joins the listener worker.

The Shell retains the manager for its complete runtime lifetime, transfers the event receiver into `ShellRuntime`, and consumes events from the normal event loop. Only an event whose session ID exactly matches the verified startup session is accepted. The trusted administration capability then removes temporary grants for that session; cleanup failures are retried, and persistent grants remain untouched by the repository operation.

**Validation status:** source integration and ownership are in place, but no build, formatting, unit test or live logind logout test has been run. Since the listener and broker are still hosted in the Shell process, this implementation does not claim cleanup after the Shell itself has already been forcibly terminated. A system-level broker would be required for that stronger guarantee.



### Permission Broker — revocation semantics and durable commit boundary

**Implementation update — 2 January 2027:** application-owned and privileged
grant revocation now use idempotent semantics. If an ownership-scoped lookup
finds the requested grant already revoked, the operation returns success;
a missing grant remains `GrantNotFound`, and the administrative path still
checks the expected capability before returning idempotent success. If a
concurrent revocation wins between lookup and mutation, the broker re-reads
the same ownership-scoped record and reconciles the result rather than
misreporting the already-completed revocation as missing.

The Storage transaction contract now explicitly requires a successful commit
on an archive configured with `Durability::Durable` to have crossed the
backend durability barrier before returning. The local backend's durable
snapshot commit already performs file synchronization, atomic replacement
and directory synchronization. The grant repository therefore no longer
performs a second `flush` after a successful durable commit. This removes
the previous ambiguous state in which a grant could be committed successfully
but the repository return an error solely because a redundant post-commit
flush failed. Explicit archive flush remains available for callers that need
to synchronize state outside a durable transaction.

**Validation status:** source changes and the contract are recorded, but no
build, formatting, unit test, CI or runtime validation has been performed.
The Permission Broker block remains open; schema migration/recovery policy
and full error-path validation still require review.



### Permission Broker — grant identity validation and atomic creation

**Implementation update — 2 January 2027:** grant metadata validation is now
centralized in `PermissionGrantRecord::has_valid_metadata` and shared by the
persistent and in-memory repositories. It rejects the reserved zero grant ID,
invalid session/persistent scope bindings, expiry values that are not later
than creation, and revocation timestamps earlier than creation. The canonical
decimal wire parser also rejects zero; deserialization remains non-authorizing
and repository validation is still mandatory.

A cross-process race was also identified in grant creation: a separate
read-before-write duplicate check did not make the absence check atomic with
the insert. Aurea Storage write transactions now expose an atomic
`insert` operation that returns false when the key already exists in the
transaction snapshot. The local backend implements it within the pending
transaction, and `StorageGrantRepository` uses it instead of a separate
archive read. A concurrent transaction based on an older snapshot is rejected
by the backend's existing stale-snapshot conflict check, preventing an
existing grant ID from being silently overwritten.

**Schema policy:** the grant archive currently uses schema version 1. An
unsupported schema is rejected and mapped to a fail-closed repository error;
there is no automatic reset, downgrade, or implicit migration. A future
migration must be an explicit, versioned operation with its own recovery and
integrity rules. No schema migration is claimed by this update.

**Validation status:** source-level changes and contracts are recorded. No
build, formatting, unit test, CI or runtime validation has been performed.



### Permission Broker — keyed lookup integrity and concurrent revocation

**Implementation update — 2 January 2027:** single-grant reads and revocations
now verify that the decoded record ID matches the ID encoded in the requested
storage key. A valid payload under a mismatched key is treated as corruption;
it cannot be returned as another grant or mutated through a forged lookup.

A second cross-process race was identified in revocation. A plain read followed
by a later unconditional write could overwrite a concurrent revocation with
stale metadata. Aurea Storage transactions now provide
`compare_and_put`: the replacement is accepted only when the transaction
snapshot still contains the exact value previously read. The local backend
implements this comparison within its transaction snapshot and the grant
repository uses it for revocation. If another process changed the record
before the transaction began, the compare fails and the broker can re-read
authoritative state to reconcile the already-revoked result. Stale transactions
that race after snapshot creation remain protected by commit conflict detection.

**Validation status:** the key-integrity and compare-and-put changes are
committed, but no build, formatting, unit test, CI or runtime validation has
been performed.

### Permission Broker — canonical application identity deserialization

**Implementation update — 2 January 2027:** `ApplicationId` no longer derives
an unchecked transparent deserializer. Serde input now passes through the same
constructor used for newly created identifiers, enforcing the canonical
lowercase ASCII, length, separator and boundary rules before an identifier can
enter a deserialized grant record. This closes a trust-boundary gap where a
JSON grant payload could construct an invalid `ApplicationId` despite the
normal constructor rejecting it. Focused acceptance/rejection unit cases were
added alongside the type.

**Validation status:** source and unit-test cases are committed; the test suite
has not been executed. No build, formatting, CI or runtime validation is
claimed.

### Permission Broker — ambiguous durable-commit recovery semantics

**Implementation update — 2 January 2027:** the local durable snapshot writer
performs file synchronization before atomic rename and directory synchronization
after rename. If the directory synchronization fails, the backend returns
`StorageError::RecoveryRequired`: the new snapshot may already be visible to
subsequent reads, but the durable-commit barrier has not been established.
The grant repository maps this to an unavailable-storage result, and the
Permission Broker does not report revocation success for that attempt.

This is intentional fail-closed behavior. A caller may retry the revocation:
if the replacement snapshot is visible, the ownership-scoped lookup observes
the revoked record and the operation is idempotently successful; if the
snapshot did not survive recovery, the grant remains active and a subsequent
revocation attempt can commit it again. A read immediately after
`RecoveryRequired` is not itself proof of crash durability and must not be
used to convert the original failed commit into success. No automatic
background retry or success inference is claimed.

**Validation status:** this records the semantics of the current writer,
repository and broker paths. No build, formatting, unit test, CI, crash-injection
or power-loss validation has been performed.

### Permission Broker — grant ID wire-contract test alignment

**Implementation update — 2 January 2027:** the permission wire test contained
an obsolete assertion that accepted the reserved zero grant ID, while the
current canonical decimal parser correctly rejects zero. The test now asserts
that zero is invalid, matching the parser and the persistent grant metadata
invariant. This is a test-contract correction only; no runtime behavior was
changed by this commit.

**Validation status:** the assertion was updated but the test suite has not
been executed. No build, formatting, CI or runtime validation is claimed.

### Permission Broker — session cleanup snapshot ordering

**Implementation update — 2 January 2027:** both application-scoped and
privileged global session-grant cleanup now begin the storage write transaction
before scanning the archive for matching session records. Previously, a grant
could be inserted after the scan but before the transaction snapshot was
created; that newer snapshot could then commit successfully without including
the newly inserted grant in the cleanup set. Starting the transaction first
makes any intervening archive mutation visible as a stale-snapshot conflict
at commit. The cleanup therefore fails rather than silently reporting success
while leaving a concurrently inserted matching session grant behind. The
repository commits both application-scoped and privileged global cleanup
transactions even when their scans find no matching records, so the backend
still checks for concurrent mutations instead of returning a false
zero-removal success. The caller can retry a conflict against a fresh snapshot.

**Validation status:** source-level ordering and backend stale-snapshot
semantics were reviewed. No build, formatting, unit test, CI or concurrent
runtime stress test has been performed.

### Permission Broker — consent queue closure on session removal

**Implementation update — 2 January 2027:** when Shell observes removal of
its verified logind session, the Shell consent controller closes admission
under a gate shared with the broker-facing adapter and cancels requests still
waiting in the controller queue. The runtime also cancels prompts already
moved into its presentation queue, clears the visible prompt and stops polling
for new consent requests. This prevents a pending or newly queued prompt from
being approved after the Shell has processed session removal.

This is a UI/request-queue lifecycle safeguard, not yet a complete atomic
barrier between a broker request that has already received approval and the
persistent grant write. That remaining race requires repository-level session
termination state coordinated atomically with grant insertion; it must not be
claimed solved by queue cancellation alone.

**Validation status:** source-level control flow reviewed. No build, test, CI,
or concurrent runtime validation has been performed.

### Permission Broker — atomic ended-session issuance barrier

**Implementation update — 2 January 2027:** grant issuance now carries the
verified session ID that initiated the request, including requests for
persistent grants. The repository checks a durable ended-session tombstone
before accepting the insertion. Session teardown writes that tombstone and
removes existing session-scoped grants in the same archive transaction. Both
operations are protected by the storage backend's transaction-snapshot conflict
check: if issuance and teardown overlap, at most one transaction can commit
against the old snapshot; a losing teardown must retry, while a losing issuance
cannot create a grant after the tombstone is committed.

Tombstones are scoped by the kernel boot ID as well as the logind session ID,
so a session identifier reused after reboot does not remain blocked by an old
boot's marker. The in-memory repository mirrors the admission barrier with a
shared lock and ended-session set. Broker requests and operation-time active
grant checks reject callers whose session has already been closed, including
when the grant they would otherwise reuse is persistent. Both active-grant
reuse paths recheck session activity after reading the grant, so a tombstone
committed during the lookup cannot leave a stale positive authorization result.
Application-facing grant listing and revocation also reject an authenticated
context whose session has ended. Grant listing rechecks session activity after
reading the records, so a concurrent teardown cannot return a stale snapshot
after the barrier has closed. Revocation remains a restrictive, idempotent
operation; a race with teardown can at worst revoke an already-existing grant,
never create or broaden authority. The privileged administration surface
remains available to trusted Shell lifecycle cleanup. The repository contract
distinguishes application-scoped cleanup from global session teardown:
`remove_session_grants` removes only one application's session grants and does
not close issuance for other applications, while the privileged
`remove_all_session_grants` operation establishes the global ended-session
barrier and removes all matching session-scoped grants atomically. Both durable
and in-memory implementations apply the same session-ID validation to
application-scoped cleanup, rejecting empty IDs, values over 128 bytes and
control characters before scanning or mutating grant records.

The durable archive has a 4 MiB total-size limit. On repository
startup, the storage adapter now scans the ended-session namespace using a
record limit derived from the archive's maximum encoded size, then removes
tombstones whose boot-ID prefix differs from the current kernel boot ID in a
single snapshot-checked durable transaction. The transaction snapshot is
captured before the namespace scan, so the deletion set is tied to the archive
state that will be validated at commit. Markers for the current boot are
preserved. If that scan or transaction fails, repository startup fails closed
rather than continuing with an uncertain cleanup state.

This reclaims markers from completed boots, but markers for every ended
session in the current boot remain necessary to reject delayed grant issuance.
A very long-running boot with an unusually large number of login sessions can
therefore still approach the 4 MiB archive limit. If the archive reaches its
limit, tombstone insertion or grant cleanup can fail; the broker must fail
closed and Shell must keep retrying cleanup rather than pretending the session
barrier was committed. Current-boot tombstone compaction is intentionally not
performed because deleting a marker while a delayed request from that session
could still reach the repository would reopen the issuance race.

This change closes the identified late-consent issuance path at the repository
boundary; it does not replace the requirement that Shell retry a failed
session-cleanup transaction. Durable tombstone retention and archive capacity
must be monitored and included in future storage lifecycle policy.

**Validation status:** source-level transaction ordering and both repository
implementations reviewed. No build, test, CI, or concurrent runtime stress
test has been performed.
