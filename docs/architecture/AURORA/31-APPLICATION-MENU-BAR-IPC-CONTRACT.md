<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Application Menu Bar IPC Contract

- Status: architecture contract; Wayland peer capture and process pinning implemented; D-Bus sender registry and focus bridge remain unimplemented.
- Scope: application-owned File/Edit/View/Navigate/Window/Help menu bars.
- Transport: user session D-Bus.
- Service owner: Aurea Shell session service.
- Interface: `org.aureaos.Desktop1.ApplicationMenuBar1`.
- Bus name and object path: `org.aureaos.Desktop1`, `/org/aureaos/Desktop1`.
- API version: major 1.

## 1. Ownership

1. The application owns its menu definition, command availability and command execution.
2. The Shell owns the D-Bus endpoint, authenticated sender registry, per-instance published menu snapshots, focus selection and presentation lifecycle.
3. The compositor owns authoritative surface focus and must provide the Shell with the focused surface's verified client/process identity through the existing trusted compositor-to-Shell path. A D-Bus caller must never nominate itself as focused.
4. Human Interfaces owns menu presentation and interaction semantics. It receives only the Shell-selected menu snapshot; it does not authenticate D-Bus peers or execute application commands.
5. The shared `ApplicationMenuBarController` remains the Shell-to-compositor snapshot and invocation handoff. It is not the application-facing IPC endpoint.

The Shell is the appropriate service owner because it already owns a session-bus service lifecycle in `aurea-shell::notification_bus`. The menu endpoint must be a separate interface/module and must not be coupled to the notification protocol or its fallback identity behavior.

## 2. Authentication and instance ownership

- Every method obtains the unique sender from the D-Bus message header.
- Resolve that sender with `LinuxSessionBusCallerResolver` and the existing OS-backed credential, process, session and installed-application checks.
- Never accept an `ApplicationId`, executable path, PID, UID, package identity, session ID or bus destination from the method payload as proof of identity.
- Bind the verified `AuthenticatedApplication` to the exact unique sender that made the call. Keep the sender as the routable endpoint; `ApplicationId` alone does not identify a live D-Bus connection.
- A failed or unavailable identity resolution rejects the request. There is no unverified or shared-identity fallback.
- Watch D-Bus owner loss/name-owner changes. On sender disappearance, remove its published menu and queued invocations before the endpoint can be reused.
- The focus bridge must correlate the focused compositor client to the same verified application instance. Matching only by `ApplicationId` is insufficient when two instances of one application are running. If this correlation cannot be established, do not expose that instance's menu as focused.

The authenticated resolver already verifies OS credentials and installed application identity. Do not create a parallel identity system. The adapter's additional responsibility is to preserve the unique sender association for ownership and unicast delivery.

## 3. Wire contract

The application-facing interface is distinct from `ContextMenus1`. Context menus remain under `org.aureaos.Desktop1.ContextMenus1`; this interface is exclusively for the persistent application menu bar.

| Method / signal | Input | Output / recipient |
|---|---|---|
| `SetMenuBar` | ordered array of category records; each record contains a stable category ID and ordered array of (stable command ID, enabled) | accepted revision or typed error |
| `ClearMenuBar` | none | whether an owned menu was cleared |
| `MenuCommandInvoked` unicast signal | invocation sequence/revision and stable command ID | only the unique sender that owns the focused published menu |

The service derives the owner from the message header and verified resolver result. No method accepts an application ID or target bus name.

Category IDs are fixed protocol values: `file`, `edit`, `view`, `navigate`, `window`, `help`. Command IDs are exactly the values accepted by `menu_command_from_wire_id` in `menu_wire.rs`. Unknown IDs, aliases, localized labels, Debug strings and arbitrary command strings are rejected. Enabled state is advisory presentation state; it is not an authorization grant. The application must revalidate document, focus, selection and permissions when it receives an invocation.

The wire payload contains semantic IDs and enabled flags only. Labels, localization, icons, arbitrary arguments, executable paths and action payloads are not accepted. The desktop presentation layer resolves localized labels from the canonical semantic command/category mappings.

## 4. Validation and resource bounds

The adapter must validate before allocating or publishing state, then construct `ApplicationMenuBarRequest` using the resolver-derived application identity.

Reuse existing model limits; do not introduce conflicting copies:

- At least one category is required for `SetMenuBar`.
- At most the six entries in `MenuCategory::ORDER` are accepted.
- Categories must be unique and in canonical order.
- At most `MAX_APPLICATION_MENU_COMMANDS` (96) command rows are accepted across the complete menu bar.
- Each command must belong to its containing category.
- Duplicate commands are rejected.
- Command IDs must resolve through the exhaustive `menu_wire` mapping.
- Invocation delivery uses the existing `MAX_PENDING_APPLICATION_MENU_INVOCATIONS` (32) bound. A full queue rejects a new activation; it must not grow without limit.
- Menu replacement, clear, focus change, sender loss and service shutdown invalidate pending invocations from the previous published snapshot.

D-Bus message-size limits remain an additional transport-level ceiling, not a substitute for semantic validation. Because the current model has fixed category and command IDs and no free-form labels or arguments, do not invent separate string-length limits for data the protocol does not carry.

## 5. Focus, publication and invocation lifecycle

1. An application calls `SetMenuBar` or `ClearMenuBar` on its own authenticated connection.
2. The Shell authenticates the unique sender, validates the semantic payload and stores the menu under that sender's verified application/session identity.
3. The Shell selects a menu only when the compositor's trusted focus state identifies the corresponding verified application instance. Menus from background applications remain registered but are not presented.
4. When focus changes, the Shell publishes the newly selected request through `ApplicationMenuBarController`; it publishes `None` when no eligible focused application menu exists.
5. A user selection is checked against the currently published snapshot and enabled command set. The controller's existing `dispatch` behavior and queue bound remain authoritative for this handoff.
6. The Shell resolves the invocation recipient from the same owner record as the selected snapshot and emits a unicast signal to that exact unique sender. Never broadcast command activations.
7. The application receives the semantic command and independently validates current state before execution.

Any change of focused owner or menu revision invalidates stale queued activations. An invocation is a delivery hint, not a permission grant and not a request for the Shell to execute an application command.

## 6. Failure and shutdown behavior

- Authentication failure, unknown wire IDs, invalid category/command relationships and malformed payloads return explicit errors without changing the last valid menu.
- Sender disconnect removes its registration and all pending invocations addressed to it.
- A focus identity that cannot be correlated to a verified D-Bus sender produces no application menu.
- A failed unicast delivery drops that invocation; it must not be redirected to another instance.
- Service shutdown clears the registry and pending delivery state. Clients must republish after reconnecting.
- The service must not retain stale sender-to-process associations across bus reconnection or session restart.

## 7. Implementation boundaries

Keep the implementation modular, with one responsibility per file and a manager coordinating the domain. The expected Shell-side areas are:

- D-Bus interface: parse method calls and obtain the message-header sender.
- Caller authentication: adapt the existing `LinuxSessionBusCallerResolver`; no fallback.
- Sender registry: own sender-to-authenticated-application/session/menu records and disconnect cleanup.
- Focus bridge: correlate compositor focus with the verified live application instance.
- Invocation router: validate against the active revision and send unicast signals.
- Session owner/manager: register the interface and coordinate lifecycle.

Do not place D-Bus server work on the compositor owner thread. Do not make the compositor responsible for D-Bus authentication. Do not reuse the context-menu interface, notification resolver fallback, or generic permission grants for ordinary menu command delivery.

## 8. Blocking prerequisite before implementation

The repository has a verified application identity resolver and a Shell-owned session-bus service pattern, but this audit has not established a complete, authoritative mapping between a focused Wayland client instance and the unique D-Bus sender for that same process. The focus bridge must be specified against the actual compositor client-identity data before coding the registry-to-focus selection path.

Until that mapping is confirmed, do not implement `SetMenuBar`, invocation routing or a synthetic focus adapter. The existing `ApplicationMenuBarController` and `CompositorCreateInfo.application_menus` remain in place; do not remove or fake a consumer.

## 9. Existing Wayland peer identity primitives and remaining bridge

The source audit found that the required kernel identity primitives already exist:

- `aurea-wayland::WaylandClientId` wraps the server backend's opaque `ClientId`. It is server-assigned and valid only for the lifetime of that Wayland connection.
- `WaylandServer::dispatch_clients()` drains backend disconnect notifications and invokes `WaylandCoreState::reconcile_wayland_client_disconnect()` on the owner thread. The core removes the exact client's raw credential record and queues its identity for the compositor manager to release the corresponding process pin.
- The pinned `wayland-server = 0.31.14` API is explicitly referenced by `LinuxProcessIdentityResolver::capture_wayland_peer()`, whose contract requires PID/UID/GID from server-side `Client::get_credentials()`.
- `WaylandCoreState` now captures raw credentials at `GlobalDispatch<WlCompositor>::bind` into a bounded registry keyed by `WaylandClientId`. The compositor drains those records and `WaylandPeerIdentityManager` resolves them through `LinuxProcessIdentityResolver::resolve_wayland_peer()`, retaining a pidfd per exact connection. Exited process pins are reaped during subsequent dispatch cycles.
- `AuthenticatedUnixCallerResolver` can resolve those kernel-authenticated Unix credentials to an `AuthenticatedApplication` and session using the existing logind and installed-application providers.
- `LinuxSessionBusCallerResolver::resolve_with_peer()` resolves a unique D-Bus sender using bus-daemon credentials, a pidfd-pinned procfs identity, and the existing session/installed-application resolver. It returns `ResolvedSessionBusCaller`, which keeps the pidfd alive and exposes read-only access to the `AuthenticatedApplication` and complete `UnixPeerCredentials` tuple. The resolver re-queries the same unique sender and checks the pinned process again after attribution.
- The compatibility `resolve()` method still returns only `AuthenticatedApplication`; cross-transport identity adapters must use `resolve_with_peer()`.

This means the correlation must be based on the same live process instance, not merely on matching `ApplicationId`. The D-Bus-side result supplies the complete tuple needed for exact Wayland/D-Bus comparison. `ResolvedSessionBusCaller::matches_wayland_peer()` now compares PID, UID, GID and process start time after rechecking the pinned D-Bus process. The compositor separately rechecks its retained Wayland pidfd when producing the peer tuple. The caller must retain the D-Bus result through registration and delivery.

### Wayland credential capture boundary (source-verified)

The pinned `wayland-server = 0.31.14` API exposes
`Client::get_credentials(&DisplayHandle) -> Result<Credentials, InvalidId>`.
The returned `wayland_server::backend::Credentials` contains signed
`pid: i32` and unsigned `uid: u32` / `gid: u32`.

The first suitable protocol boundary in the current implementation is
`GlobalDispatch<WlCompositor, ()>::bind` in
`aurea-wayland/src/core/manager.rs`: it receives both `&Client` and
`&DisplayHandle`, and a client must bind this global before it can create
surfaces through `wl_compositor`. Capturing in `CreateSurface` would defer
identity collection unnecessarily.

The capture operation must be treated as fallible. A non-positive PID or
credential lookup failure must never produce an identity record. The raw
tuple should be stored in a bounded, server-assigned-client-keyed transport
record, then handed to the compositor adapter for
`LinuxProcessIdentityResolver::capture_wayland_peer()`. The Wayland crate
must not depend on `aurea-security` or `aurea-windowing`, and must not
claim that the raw tuple is authenticated application identity.

Important limitation: Wayland's credential API documents that credentials
can reflect the process which created a `socketpair()` when a compositor
forks/execs a client and passes that socket to it. In that case the tuple
does not identify the final application process. AureaOS must not compensate
with `app_id`, title, PID-only matching or another client-provided value.
The cross-transport association must fail closed unless the complete
kernel/process tuple and authenticated application/session identity can be
correlated. The normal socket connection path and any socketpair-based
launch path must be treated as distinct cases in the eventual integration.

The raw peer-record registry is bounded by the existing `MAX_WAYLAND_CLIENTS`, exposes no public constructor or mutable fields, and is purged on the exact `WaylandClientId` disconnect. The compositor adapter owns process pinning and identity resolution. The Shell still owns the verified association with a D-Bus unique sender.

### Required narrow security integration

Before implementing menu publication:

1. **Completed:** capture PID/UID/GID from `Client::get_credentials()` in `GlobalDispatch<WlCompositor>::bind`; reject invalid or unavailable credentials without creating a record. Never accept these values from protocol requests.
2. **Completed:** keep the bounded raw record in `aurea-wayland`, drain it to the compositor, pin the process instance with pidfd in `WaylandPeerIdentityManager`, and remove that pin on exact `WaylandClientId` disconnect or process exit. No `aurea-security` or `aurea-windowing` dependency was added to `aurea-wayland`.
3. **Completed:** `LinuxSessionBusCallerResolver::resolve_with_peer()` returns the private-field `ResolvedSessionBusCaller` result with read-only application/peer accessors and a retained pidfd. The compatibility `resolve()` remains available.
4. **Completed:** `ResolvedSessionBusCaller::matches_wayland_peer()` compares the complete PID/UID/GID/process-start-time tuple and rechecks the pinned D-Bus process. The compositor must independently obtain the tuple through its live `verified_peer_for()` path, which rechecks the Wayland pidfd.
5. **Partially completed:** the Shell `application_menu_bus::ApplicationMenuSenderRegistry` extracts the unique sender from the incoming zbus `Header`, resolves it with `resolve_with_peer()`, and retains the `ResolvedSessionBusCaller` only after exact process-tuple comparison. The registry is bounded to 256 senders and supports exact-sender removal and pidfd reaping. **Remaining:** associate that record with the exact server-assigned `WaylandClientId` through an explicit trusted compositor/Shell bridge. A sender name supplied in a method body is never acceptable.
6. **Remaining:** watch unique-name owner loss and invalidate the sender record, published menu and pending invocations immediately. The registry currently exposes exact-sender removal but does not yet subscribe to `NameOwnerChanged`. Also invalidate on Wayland disconnect, process exit, session end or identity re-resolution failure. Never transfer an association to a replacement connection.
7. **Remaining:** resolve focused `WindowId` through the compositor's existing protocol-to-window registry, then through this verified client association. The authoritative `WindowFocusSnapshot` remains owned by `aurea-windowing`; the menu service must not infer focus from D-Bus activity or application claims.

The `WaylandClientId` constructor remains crate-private. Credential capture occurs only where the server-side `Client` and `DisplayHandle` are both available, without weakening protocol/resource ownership. The D-Bus sender registry and focus bridge remain Shell-owned work; do not move D-Bus authentication onto the compositor owner thread.

### Explicit non-goals

- Do not use `xdg_toplevel.set_app_id`, title, desktop-entry ID or a client-provided token to correlate peers.
- Do not correlate by PID alone, UID alone, `ApplicationId` alone, surface object number or D-Bus well-known name.
- Do not add a generic global identity registry shared by unrelated services.
- Do not let the Shell or D-Bus service inspect arbitrary Wayland surfaces to discover focus.
- Do not introduce a second focus authority; `WindowingService::focus_snapshot()` remains authoritative.



## 10. Shell authenticated sender registry — implementation progress

The Shell now has a dedicated `application_menu_bus` module with a bounded
`ApplicationMenuSenderRegistry`. It reads the unique sender exclusively from
the incoming zbus `Header`, validates the unique-name shape, resolves it
through `LinuxSessionBusCallerResolver::resolve_with_peer()`, and registers
the record only after `ResolvedSessionBusCaller::matches_wayland_peer()`
confirms equality of PID, UID, GID and process start time. Each record
retains the D-Bus-side `ResolvedSessionBusCaller` and therefore its pidfd.
The registry provides exact-sender removal, process-pin reaping, and
operation-time process-liveness checks when retrieving the authenticated
application or peer tuple. Its capacity is bounded at 256 unique senders.

This is an identity registry foundation, not the completed cross-transport
association or menu service. It does not yet retain a `WaylandClientId`,
observe D-Bus `NameOwnerChanged`, select focused `WindowId`, publish menu
snapshots, or route unicast invocations. Its current registration input is
the compositor-verified peer tuple; the eventual Shell/compositor bridge must
also preserve the exact server-assigned Wayland client identity and invalidate
the record on that client's disconnect. No notification fallback is used.

The production application catalog remains a prerequisite: the existing
image-backed catalog must not be assumed to provide authoritative RPM/
AureaOS package provenance. Until the trusted catalog and service lifecycle
are composed, this registry must not be exposed as a production menu endpoint.

## 11. D-Bus sender owner-loss decoding — implementation progress

The Shell module now contains a small, strict `sender_lifecycle` decoder for
the standard `org.freedesktop.DBus.NameOwnerChanged` signal. It accepts only
signals whose sender, object path, interface and member identify the D-Bus
daemon's canonical signal, then validates the `(name, old_owner, new_owner)`
body and returns a target only when a unique name loses its owner. Acquisitions,
well-known-name changes, replacement owners, malformed bodies and unrelated
signals are ignored. The decoder does not subscribe to the bus, mutate the
registry or perform cleanup by itself.

This closes only the signal-validation primitive. A session-owned listener
with deterministic shutdown, registry invalidation and menu/invocation cleanup
remains unimplemented. Do not treat the sender lifecycle as complete until
that listener is connected to the service owner and exact sender removal is
performed before stale state can be selected or delivered.

## 12. Dedicated sender-loss listener — implementation progress

The Shell now exposes `ApplicationMenuSenderListener`, a dedicated blocking
zbus worker that subscribes to the D-Bus daemon's `NameOwnerChanged` signal
using a narrowly scoped match rule. Startup does not return until the match
rule has been installed. The worker passes messages through the strict
`lost_unique_sender` decoder and sends only exact unique-name loss events to
the owner through a channel; it does not mutate registry or menu state.

The listener uses a bounded 256-event owner-loss channel. If that queue fills,
the worker stops rather than growing memory without limit; the receiver then
becomes disconnected. The future session owner must treat unexpected receiver
disconnection as a fail-closed condition and discard the complete sender/menu/
invocation registry, since it can no longer prove that every owner-loss event
was processed. Normal shutdown is distinguished by the owner initiating `stop()`.

The listener owns a cloned connection for cancellation. `stop()` and `Drop`
close that shared connection to wake the blocking iterator, then join the
worker before returning. This keeps D-Bus signal waiting off the compositor
thread and gives the owning session a deterministic shutdown boundary.

Remaining integration: the session owner must drain the receiver, remove the
exact sender from `ApplicationMenuSenderRegistry`, clear that sender's menu
snapshot and pending invocations, and coordinate shutdown before destroying
the registry. Until that owner exists, the listener is a reusable lifecycle
component and is not a production menu endpoint.

## 13. Sender lifecycle manager — implementation progress

The Shell now has an `ApplicationMenuBusManager` that owns the sender
registry, the `ApplicationMenuSenderListener` and the shared
`ApplicationMenuBarController`. It starts the listener before exposing the
manager, authenticates registrations through the existing pinned resolver,
drains exact owner-loss events, removes the matching sender record and
publishes `None` to the shared menu controller. Publishing `None` also
invalidates the controller's pending invocation queue.

Cleanup is deliberately conservative: because the current menu snapshot
contains an `ApplicationId` rather than a verified instance endpoint, the
manager clears the active menu on any registered sender loss instead of
guessing which same-application instance owned the visible menu. Dead D-Bus
process pins are reaped through the same conservative menu invalidation.

If the listener receiver disconnects (including bounded-queue overflow),
the manager clears the complete sender registry and active menu and marks
lifecycle tracking unhealthy. Further registrations are rejected. Explicit
`stop()` performs fail-closed invalidation before stopping and joining the
listener worker.

Important boundary: this manager is not yet attached to a production Shell
session owner or D-Bus application-menu interface. Its event-drain method
must be called by that future owner as part of its event loop. The exact
`WaylandClientId` association, authoritative package catalog, focus/window
selection, per-instance menu storage and unicast invocation router remain
open prerequisites. No synthetic consumer or focus adapter is introduced.


## 14. Compositor-to-Shell identity bridge and focus prerequisite audit

A source audit of the current windowing and compositor boundaries establishes the following:

- `aurea-windowing::WindowingService::focus_snapshot()` returns the focused `WindowId` and monotonic focus generation from one authoritative state read. This remains the only policy focus source.
- The normative Wayland/window identity adapter contract assigns protocol-to-window correlation to the compositor owner thread. Its registry must retain the exact `WaylandClientId`, exact protocol resource identities, `WindowId`, and adapter lifecycle generation. It must not duplicate window policy.
- The XDG toplevel lifecycle contract explicitly says the compositor does not allocate a `WindowId` until a supported toplevel reaches the valid initial configure/acknowledge/buffer-map boundary. A bare surface, popup, subsurface or unroled surface is not eligible.
- The current `aurea-compositor` runtime owns `WaylandCoreState`, the Wayland server and `WaylandPeerIdentityManager`, but its manifest does not yet depend on `aurea-windowing`; the runtime does not compose `WindowingService` or expose a focus snapshot.
- The current runtime's `verified_peer_for(&WaylandClientId)` returns only the verified process tuple. It does not expose a Shell-facing exact-client capability or a protocol-to-`WindowId` lookup.
- The existing XDG/window identity documents are contracts, not evidence that the XDG lifecycle, protocol-to-window registry or focus adapter is implemented in production.

### 14.1 Required bridge contract

The future bridge is a narrow, compositor-owned projection, not a shared global identity service:

1. The compositor resolves the authoritative `WindowFocusSnapshot` on its owner thread.
2. It resolves that snapshot's `WindowId` through the one protocol-to-window registry and obtains the exact live mapped toplevel's `WaylandClientId`. Missing, unmapped, disconnecting or stale records produce no focused owner.
3. It revalidates the exact Wayland process pin and emits a bounded immutable focus-owner snapshot containing an opaque per-connection identity, the complete process tuple, and the focus generation. The opaque connection identity must be minted by the trusted adapter and must not be constructible from D-Bus payload data.
4. Shell authenticates the D-Bus unique sender independently, compares the complete process tuple while retaining its D-Bus pidfd, and binds that sender record to the exact opaque connection identity. A tuple match without an unambiguous live connection association is insufficient; multiple matching Wayland connections must fail closed until the bridge can distinguish the intended application connection.
5. Shell selects the per-instance menu only when both the exact connection identity and current focus generation still match. Any focus-generation change, Wayland disconnect, process exit, D-Bus owner loss, session end or bridge-channel failure invalidates the association and pending invocations.
6. The bridge carries identity/focus facts only. It does not perform D-Bus authentication, select menus, execute commands or replace Windowing focus policy. D-Bus work remains off the compositor owner thread.

### 14.2 Implementation gate

Do not implement the application-facing `SetMenuBar` / `ClearMenuBar` endpoint or invocation router yet. The required production chain is not present: the XDG toplevel mapping boundary, compositor protocol-to-window registry, composed `WindowingService`, and trusted compositor-to-Shell exact-connection bridge must exist first. Do not add a placeholder `WindowId`, synthetic focus event, PID-only mapping, client-provided token or second focus authority to make the menu endpoint appear operational.

The production installed-application catalog with authoritative AureaOS/RPM provenance remains an independent gate. The sender registry, sender-loss listener and lifecycle manager remain foundations only and must not be described as a production menu service.

No build, tests, formatting, CI, ISO or hardware validation is claimed by this audit update.
