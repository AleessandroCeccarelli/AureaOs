<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Wayland XDG Shell Lifecycle

**Status:** architecture contract for the first native XDG toplevel implementation. This document defines ownership, protocol sequencing and the implementation boundary. It does not claim that XDG Shell is implemented.

## 1. Purpose and scope

AureaOS implements the stable `xdg-shell` protocol in `Aurea-Platform/aurea-wayland`. The first implementation milestone covers the `xdg_wm_base`, `xdg_surface` and `xdg_toplevel` roles, including configure/acknowledge, initial mapping, unmapping and deterministic destruction.

Popup roles are a separate subsequent milestone. They must use the same XDG manager and surface-role authority, but must not be added as an incidental branch in the toplevel implementation. Subsurface support is also separate from XDG toplevel policy.

The protocol version is bounded by the exact `wayland-protocols = 0.32.13` dependency pinned in `Aurea-Platform/aurea-wayland/Cargo.toml`. The implementation must follow the generated server API and XML semantics shipped by that pinned dependency; do not silently upgrade protocol versions or advertise a version whose requests/events are not implemented. The toplevel-first development slice is not permission to publish an incomplete `xdg_wm_base`: the global must remain unpublished until every request required by the advertised baseline, including popup and positioner object handling, has a protocol-correct implementation. Popup behavior may be developed as a later slice, but global publication is gated on completeness.

## 2. Ownership boundaries

| Responsibility | Sole owner |
|---|---|
| Wayland display, clients and protocol resource lifetimes | `aurea-wayland` |
| `wl_surface` identity, role assignment and role uniqueness | Wayland surface domain |
| `xdg_wm_base` global and ping/pong | XDG Shell manager / wm_base protocol module |
| `xdg_surface` configure serials and acknowledgement | XDG surface/configure modules |
| `xdg_toplevel` protocol state and role lifecycle | XDG toplevel module |
| WindowId, map policy, workspace, stacking, geometry and authoritative focus | `aurea-windowing` |
| Mapping between live protocol resources and WindowId | Compositor-owned adapter |
| Seat keyboard focus projection | Wayland seat adapter, driven by Windowing focus snapshots |
| Cross-domain sequencing | Compositor owner thread |

No Wayland resource type may enter `aurea-windowing`. `WaylandCoreState` must not become a second window manager. The XDG manager owns protocol state only; it does not allocate WindowIds or decide placement, workspace, stacking or focus.

## 3. Resource and identity prerequisites

Before protocol resources can be correlated safely, the Wayland service needs server-assigned client lifecycle identity and stable surface identity. AureaOS now wraps the backend's opaque `ClientId` as `WaylandClientId`, and the backend's opaque `ObjectId` as `WaylandSurfaceId`. These identities are not PIDs, UIDs, client-provided strings or protocol numeric object IDs.

The backend `ObjectId` already preserves the exact client/object generation and remains distinct when protocol numeric IDs are reused. Each role record must retain the owning `WaylandClientId` and exact resource identity. Client disconnect invalidates all protocol lookups for that client before role records are discarded. Resource destruction and client disconnect must converge on idempotent cleanup paths.

A bare `wl_surface` is not a window. An XDG surface without a valid toplevel role is not eligible for Windowing registration. A popup, subsurface, unroled surface or client already disconnecting must never receive a WindowId through the toplevel adapter.

## 4. XDG manager and file responsibilities

The initial source layout is:

```text
src/xdg_shell/
  mod.rs              Public protocol-domain exports and submodule declarations
  manager.rs          XDG global publication and coordination of protocol-owned state
  wm_base/            xdg_wm_base bind, destroy, create_positioner and ping/pong request handling
    mod.rs            wm_base module boundary and scoped operations
    dispatch.rs       bind and request dispatch
    state.rs          client-scoped resource state
    ping.rs           ping serial tracking and pong correlation
    children.rs       child xdg_surface lifetime leases
  positioner/resource.rs  XdgPositioner resource data and setter request dispatch
  surface.rs          xdg_surface resource, wl_surface association and role binding
  toplevel.rs         xdg_toplevel resource and toplevel-specific protocol requests/events
  positioner/
    mod.rs            Positioner-domain exports
    state.rs          Mutable values for one live positioner
    geometry.rs       Size, anchor rectangle, offset and parent geometry values
    anchor.rs         Validated anchor and gravity enums
    adjustment.rs     Constraint-adjustment bit flags
    snapshot.rs       Immutable values consumed by popup operations
    errors.rs         Typed positioner validation failures
  configure.rs        Configure serial allocation, outstanding configure queue and ack validation
  lifecycle.rs        Explicit role/mapping lifecycle transitions and idempotent destruction
  errors.rs           Typed protocol-domain errors and conversion to protocol error codes
```

The manager coordinates these modules and owns only the shared registries/counters they require. It must not absorb request handlers, configure queue algorithms, role transitions or Windowing policy.

Protocol dispatch implementations may be split across these modules while implementing the required Wayland server traits for the crate's protocol state type. Avoid introducing a generic dispatch framework or wrapper modules that only forward calls.

A later popup milestone may add:

```text
src/xdg_shell/popup/
  mod.rs
  manager.rs
  grab.rs
  positioner.rs
  lifecycle.rs
```

Do not create these files until popup semantics and ownership are the active milestone.

## 5. Required protocol lifecycle

### 5.1 Positioner value contract

- A positioner is complete only after both `set_size` and `set_anchor_rect` have been received.
- `set_size` accepts only strictly positive width and height.
- `set_anchor_rect` rejects negative width or height; zero dimensions are retained because the protocol rejects negative dimensions, not zero dimensions.
- Anchor and gravity use the XDG enum values 0 through 8; unknown values are invalid input.
- Constraint adjustment accepts only the six defined bits: slide X/Y, flip X/Y and resize X/Y. The protocol's application precedence is flip, then slide, then resize; the positioner value layer stores flags but does not execute placement.
- Defaults are no anchor, no gravity, no adjustment and zero offset.
- `set_reactive`, `set_parent_size` and `set_parent_configure` are version-3 requests. Their version gate belongs in request dispatch, not in the value object.
- A consumed positioner produces an immutable snapshot. Subsequent requests or destruction of the source resource cannot change that snapshot.
- Parent geometry hints are protocol inputs only; output work areas, monitor selection and final popup geometry remain outside this module.

### 5.2 Global and client liveness

1. Publish one `xdg_wm_base` global only after all required baseline requests and resource lifetimes are implemented; advertise the highest version fully implemented by AureaOS.
2. A client bind creates a client-scoped `xdg_wm_base` resource.
3. `ping` creates a tracked serial and sends the ping event; `pong` must match a valid outstanding ping according to the protocol rules.
4. Destroying the client-bound `xdg_wm_base` resource releases only that resource's protocol state. It must not destroy live role resources that have their own protocol lifetime.
5. Client disconnect reconciles every role and pending configure belonging to that client through one deterministic teardown path.

### 5.3 Role assignment

1. `get_xdg_surface` associates one `xdg_surface` with one live `wl_surface`.
2. The underlying `wl_surface` must not already have an incompatible role.
3. A surface can have only one role assignment for its lifetime, subject to the exact protocol-defined destruction/reassignment rules.
4. `get_toplevel` assigns the toplevel role exactly once to that `xdg_surface`.
5. Invalid object ownership, duplicate role assignment and invalid destruction order must produce the protocol-defined error, not a silent no-op.
6. Role assignment and role-resource destruction are distinct transitions; destroying one protocol object must not erase unrelated client or surface state.

### 5.4 Initial configure and mapping

The initial mapping handshake must preserve the stable xdg-shell ordering:

1. Client creates `wl_surface`, `xdg_surface` and `xdg_toplevel`.
2. Client commits the initial surface state without attaching a buffer.
3. Server sends the role-specific `xdg_toplevel.configure` event(s), followed by `xdg_surface.configure` with a server-issued serial.
4. Client acknowledges a serial that the server actually issued for that `xdg_surface`.
5. Client attaches a buffer and commits the surface.
6. Only after the acknowledged initial configure and a valid buffer commit may the toplevel become mapped and eligible for Windowing registration.

The exact request/event preconditions must be checked against the pinned XML. A `wl_surface.commit` by itself is never sufficient evidence that a toplevel is ready for registration.

### 5.5 Configure serial discipline

- Configure serials are server-issued, scoped to the target `xdg_surface`, and tracked until acknowledged or superseded according to the protocol.
- An acknowledgement must refer to a serial actually sent to that same live `xdg_surface`.
- Unknown, future, stale or cross-surface serials must not mutate configure state.
- Acknowledgement processing must preserve protocol ordering and discard only the configure records the XML says are superseded.
- Serial allocation must avoid treating wraparound as a valid reuse while an old serial remains outstanding.
- Toplevel configure state (size, states and bounds where supported) must be captured as an immutable configure snapshot before it is sent.
- A configure acknowledgement is protocol state, not permission to change Windowing geometry by itself.

### 5.6 Mapping, unmapping and destruction

- Mapping is emitted once when the initial configure handshake is complete and the surface commits a valid attached buffer.
- Unmapping follows the protocol-defined null-buffer commit and role lifecycle semantics. It removes Windowing visibility/focus through the compositor adapter but does not automatically destroy the XDG role.
- A later remap must follow the protocol's configure/acknowledge rules; do not reuse an old configure acknowledgement as a new mapping authorization.
- Toplevel destruction, xdg_surface destruction, wl_surface destruction and client disconnect are separate observations that may arrive in different orders. Cleanup must be idempotent and preserve enough state to reconcile the remaining objects.
- Destroying or unmapping a role must not release renderer/KMS buffer-use leases. Surface and buffer lifetime remain governed by the separate surface ownership contract.

## 6. Windowing adapter contract

The compositor-owned adapter is the only bridge between protocol role lifecycle and `aurea-windowing`.

- It registers a WindowId only after the supported toplevel reaches the documented initial mapping boundary.
- It stores the exact client, `wl_surface`, `xdg_surface` and `xdg_toplevel` identities plus a monotonic adapter lifecycle generation.
- It calls Windowing lifecycle operations for map, unmap and removal; it does not duplicate Windowing's state.
- It removes Windowing visibility and focus before deleting the last protocol-to-window correlation record.
- It resolves the authoritative `WindowFocusSnapshot` from Windowing and projects it to the live Wayland seat resource. It never chooses a fallback focused surface independently.
- It rejects stale callbacks by checking client/resource liveness and the captured lifecycle/focus generation on the compositor owner thread.

The adapter must not be placed inside `aurea-wayland` or `aurea-windowing`.

## 7. Error and failure policy

Protocol violations use the error code and object scope defined by the pinned XDG XML. Internal failures use typed errors and must not be disguised as successful protocol transitions.

If a Windowing registration or removal fails, preserve the adapter correlation record and report an explicit reconciliation failure; do not erase the only mapping needed to retry cleanup. If a client disconnects during a transition, invalidate protocol lookup immediately and complete Windowing removal through the same idempotent lifecycle path.

A stale configure acknowledgement, duplicate destruction, delayed callback or repeated disconnect observation must never mutate a newer surface/role generation.

## 8. Implementation sequence

1. Inventory the exact `xdg-shell.xml` shipped by `wayland-protocols 0.32.13`: requests, events, since-version annotations, error enums and object destruction rules.
2. Add server-assigned client lifecycle identity and stable surface identity/role slot to the existing Wayland resource ownership model.
3. Define typed XDG role, configure and lifecycle state values without implementing request dispatch yet.
4. Add the `xdg_shell/` module structure and manager ownership boundary.
5. Implement `xdg_positioner` value validation and immutable snapshot behavior, without popup placement policy.
6. Implement the `xdg_positioner` Wayland resource dispatch and destructor lifetime.
7. Connect `xdg_wm_base.create_positioner` to the resource initializer and client-owned resource lifecycle.
8. Implement tracked ping/pong and child-resource accounting for `xdg_wm_base`; keep global publication disabled while required baseline requests remain incomplete.
9. Implement `xdg_surface` association, role uniqueness and configure serial handling.
10. Implement `xdg_toplevel` role requests and initial configure handshake.
11. Implement map/unmap/destroy/disconnect transitions.
12. Implement popup role lifecycle as a separate milestone; only after the complete advertised baseline is supported may the global be published.
13. Add the compositor-owned Windowing identity adapter and focus projection.

Do not add buffer import, renderer integration, KMS presentation or direct scanout as part of XDG Shell. Do not advertise keyboard/pointer capabilities until the corresponding input event paths exist.

## 9. Current source status

The initial transport identity layer is present:

- `client_access/identity.rs` defines opaque `WaylandClientId` using the backend `ClientId`.
- `client_access/public_client.rs` receives backend disconnect callbacks.
- `client_access/lifecycle.rs` queues disconnect identities for serialized reconciliation on the compositor owner thread.
- `WaylandServer::drain_disconnected_clients` exposes those events without allowing backend callbacks to mutate compositor policy state.
- `core/surface.rs` defines `WaylandSurfaceId` from the backend `ObjectId` and stores the owning `WaylandClientId` in `SurfaceObjectData`.
- `core/surface/role.rs` defines explicit role categories; `SurfaceObjectData::assign_role` enforces one-time assignment and never silently clears or replaces an existing role.
- `xdg_shell/role.rs`, `lifecycle.rs` and `configure.rs` define the initial pure state primitives: XDG toplevel/popup role, initial map/unmap lifecycle, and per-surface configure serial acknowledgement ordering. They are not yet connected to protocol dispatch.
- `xdg_shell/positioner/` defines typed size/rectangle/offset values, anchor and gravity decoding, the six protocol adjustment flags, typed validation errors, mutable positioner state and immutable snapshots. `positioner/resource.rs` attaches this state to a client-created `XdgPositioner` and dispatches its setters, reporting invalid input through the protocol error.
- `serials.rs` provides one display-wide `ServerSerialAllocator`, owned by `WaylandCoreState`, so protocol domains draw event serials from the same sequence. `xdg_shell/wm_base/` contains client-scoped `WmBaseObjectData`, ping serial correlation, child-surface lifetime leases and request dispatch. Ping tracking records a serial allocated by the core display state; `pong` consumes only a matching outstanding ping. `create_positioner` initializes a `PositionerObjectData` through `DataInit`; `destroy` reports `defunct_surfaces` while child `xdg_surface` leases remain. `get_xdg_surface` validates the requesting client, claims a single live association on the target `wl_surface`, captures its backend `ObjectId`, and initializes an `XdgSurfaceObjectData` holding the child lease.
- `xdg_shell/surface.rs` owns the `xdg_surface` resource data, same-client `wl_surface` association, stable surface identity and shared lifecycle state. `get_toplevel` assigns the `XdgToplevel` role exactly once to both the XDG lifecycle and the underlying `wl_surface`, then initializes a separate role resource and a role-owned commit hook. `core/surface.rs` tracks pending `wl_surface.attach` buffer presence and reports the committed buffer transition to that hook. The hook advances the initial no-buffer commit and mapped-to-unmapped null-buffer transition in the shared XDG lifecycle, applies pending toplevel size hints at the commit boundary, and resets all toplevel role attributes when a mapped surface is unmapped. The toplevel destructor transitions the shared lifecycle to `RoleDestroyed`; only then may `xdg_surface.destroy` complete. An unroled destroyed `xdg_surface` releases its association and child lease. Initial configure emission and `ack_configure` dispatch are now connected for the toplevel path. The role-owned surface commit hook emits `xdg_toplevel.configure` followed by `xdg_surface.configure`, records an immutable configure snapshot under a display-wide serial, and the `xdg_surface` request dispatcher validates acknowledgements against that surface's queue. The latest acknowledged snapshot is retained until the next surface commit. Configure policy beyond the initial zero-size/empty-state handshake, popup creation and Windowing mapping integration remain incomplete. The XDG global is not created or published.
- Surface and region user data use `Arc<Mutex<...>>`, matching the thread-safe user-data contract required by wayland-server.

This remains protocol groundwork, not a publishable XDG Shell implementation. `get_xdg_surface` now creates a client-owned resource with a stable `WaylandSurfaceId` and a lease tied to the originating `wm_base`; duplicate associations and cross-client surface references are rejected. The `wl_surface` protocol state tracks whether an `xdg_surface` association is active. `ConfigureQueue` is now wrapped by a per-resource `XdgConfigureManager`. The initial toplevel commit sends the role configure event before the terminal `xdg_surface.configure` event, using `WaylandCoreState::next_protocol_serial`; the serial and immutable size/state snapshot are recorded before emission. `ack_configure` consumes the selected serial and every earlier outstanding serial, rejects unknown/stale/repeated acknowledgements with `invalid_serial`, and retains the latest acknowledged snapshot until the next `wl_surface.commit`. The XDG ping tracker also accepts externally allocated display serials rather than maintaining a private counter. The role-owned surface commit hook now observes committed buffer presence, advances the initial no-buffer lifecycle phase and recognizes null-buffer unmapping; initial configure emission and acknowledgement are connected for the toplevel handshake; later compositor-driven state/size configure policy is still pending. Positioner setter requests are dispatched, and `xdg_wm_base.create_positioner` initializes that resource. `wm_base` now tracks server-issued ping serials per bound resource and consumes matching pongs; unknown or duplicate pongs leave state unchanged. A child-surface lease increments the originating `wm_base` child count and decrements it exactly once when dropped; destroying that `wm_base` while the count is nonzero posts `defunct_surfaces`. `XdgSurfaceObjectData` retains the child lease and stable surface identity. `get_toplevel` assigns the role and creates an `XdgToplevelObjectData` sharing the lifecycle state; destroying the role transitions to `RoleDestroyed`, after which `xdg_surface.destroy` is accepted. An unroled surface association is released when its XDG resource drops. The remaining toplevel metadata/interactive requests and configure/commit handshake are not implemented yet. Ping scheduling has no caller yet, and no XDG global is published. Positioner snapshots preserve the exact values at consumption time. There is not yet an XDG resource registry, client-wide object reconciliation, or compositor Windowing adapter.

### Window geometry state

The `xdg_surface.set_window_geometry` request is represented by the dedicated `xdg_shell/window_geometry/` domain:

- `rectangle.rs` stores surface-local coordinates and positive dimensions; x/y may be negative.
- `state.rs` defines protocol validation failures, including an empty effective intersection.
- `bounds.rs` accepts the combined committed bounds supplied by the surface-tree owner and computes an overflow-safe rectangle intersection.
- `effective.rs` represents the visible bounds after protocol clamping.
- `manager.rs` owns independent pending and current snapshots for one `xdg_surface`.
- Request dispatch rejects non-positive width or height with `xdg_surface.invalid_size` and rejects requests before role assignment with `not_constructed`.
- A pending explicit geometry is promoted only at the corresponding `wl_surface.commit`; it is clamped against the combined bounds of the root surface and associated subsurfaces.
- Once explicit geometry is committed, its effective rectangle is retained until another `set_window_geometry` request is committed. A newly attached subsurface alone does not recalculate it.
- If the client has never set geometry, the effective rectangle follows the full committed surface-tree bounds dynamically on each commit.
- The surface-tree bounds provider is not implemented yet: the current Wayland surface scaffold has no subsurface relationship/state manager. Therefore the geometry resolver is a typed protocol-domain primitive and is not yet connected to a live surface-tree snapshot or compositor Windowing adapter.

The XDG global remains unpublished. This is not a complete effective-geometry integration.

## 10. Validation boundary

No build, test, CI, ISO creation or hardware verification is authorized during this architecture reconstruction phase. First complete the ownership, identity, configure and lifecycle contracts; validation is a later jointly planned phase.

## 11. Related contracts

- [Wayland Surface Lifecycle and Buffer Ownership](AUREA-WAYLAND-SURFACE-LIFECYCLE-AND-BUFFER-OWNERSHIP.md)
- [Wayland Window Identity and Focus Adapter](AUREA-WAYLAND-WINDOW-IDENTITY-AND-FOCUS-ADAPTER.md)
- [AureaOS Windowing Service](AUREA-WINDOWING.md)
- [Wayland Surface to KMS Handoff](AUREA-WAYLAND-SURFACE-TO-KMS-HANDOFF.md)


### Native surface-tree foundation

The first native surface-tree state layer is organized under `core/surface_tree/`:

- `position.rs` stores parent-relative integer coordinates; negative positions are valid.
- `mode.rs` distinguishes the client-requested synchronized and desynchronized modes. Effective synchronization is resolved recursively through ancestors, not inferred from the local flag alone.
- `stacking.rs` represents pending `place_above` and `place_below` operations relative to the parent or a sibling.
- `relation.rs` stores one child-to-parent relation, current/pending position, requested mode, pending stacking operation and whether a synchronized surface commit is cached.
- `errors.rs` defines typed failures for unknown surfaces, cross-client relationships, duplicate parentage, cycles and invalid stacking references.
- `manager.rs` owns the identity-indexed tree, validates same-client parent/child relations, rejects cycles, stages position and stacking changes, applies those changes at the parent commit boundary, and reports synchronized cached child commits in tree order.

The manager stores child stacking order from bottom to top. A newly attached child is appended as the top-most child. Relative restacking is staged and only applied with the parent's state. Position and stacking are independent from the child's buffer commit mode.

The protocol semantics driving this model are important:

- Every subsurface starts synchronized.
- A synchronized child commit is cached until its parent state is applied.
- A desynchronized child applies its own surface commit, unless an ancestor is effectively synchronized; that inheritance is recursive.
- Position and z-order changes remain parent-commit synchronized regardless of the child content mode.
- Changing sync/desync mode takes effect immediately.
- Subsurfaces do not receive keyboard focus; destroying a parent unmaps its descendants.

This is a state-model foundation only. It is not yet connected to `wl_subcompositor`/`wl_subsurface` request dispatch, the live `wl_surface.commit` path, destruction callbacks, or a committed surface-size provider. Consequently it does not yet produce `SurfaceTreeBounds`, and XDG effective window geometry remains unconnected to live tree bounds. The XDG global remains unpublished.


#### Surface identity registration

The native surface-tree manager is now owned by `WaylandCoreState`. Every successful `wl_compositor.create_surface` registers the newly initialized resource using its backend `WaylandSurfaceId` and server-assigned `WaylandClientId`. This establishes the identity registry needed for later `wl_subcompositor.get_subsurface` validation without using client-provided numeric object IDs.

Registration currently happens at resource creation. Removal on `wl_surface.destroy` and client disconnect is not yet connected; until those reconciliation paths exist, this registry must not be treated as a complete live-resource registry. The `wl_subcompositor` global is not published.


#### Surface-tree cleanup and disconnect reconciliation

The surface-tree manager now exposes three distinct cleanup operations:

- `remove_subsurface` removes the parent relationship and sibling-stack entry while retaining the child `wl_surface` identity.
- `remove_surface` removes one surface identity, removes its relation to its own parent, and detaches direct children from the destroyed parent.
- `remove_client` removes all surface identities owned by one disconnected client. Because cross-client parentage is rejected at relationship creation, this also removes all relationships belonging to that client.

The `wl_surface.destroy` dispatch now calls `remove_surface` using the backend `WaylandSurfaceId`. `WaylandCoreState::reconcile_client_disconnect` provides the owner-thread cleanup entry point after the server disconnect queue has been drained. Both paths are idempotent.

Important boundary: this is protocol-state reconciliation, not yet full subsurface resource dispatch. The child surface remains a distinct protocol resource when its parent is destroyed; the relationship is detached. Role-slot semantics still prohibit reusing that same `wl_surface` for an unrelated role. The implementation does not yet track mapped visibility or buffer-use leases, and it does not claim to perform renderer/KMS cleanup. Those belong to their separate lifecycle owners. The `wl_subcompositor` global remains unpublished.


#### Native subcompositor dispatch groundwork

The protocol resource module now exists at `core/subcompositor.rs`:

- `SubcompositorObjectData` owns the client-bound `wl_subcompositor` resource boundary.
- `SubsurfaceObjectData` retains the exact child and parent backend surface identities.
- `GlobalDispatch<WlSubcompositor>` initializes bound resources.
- `Dispatch<WlSubcompositor>` handles `get_subsurface` with same-client checks, role checks, duplicate-parent/cycle validation and protocol error mapping.
- `Dispatch<WlSubsurface>` handles role destruction, position staging, sibling/parent stacking requests and sync/desync mode changes.
- Protocol errors are scoped to `wl_subcompositor.bad_surface`, `wl_subcompositor.bad_parent` and `wl_subsurface.bad_surface`.

The module is registered in `core/mod.rs`, but the global is deliberately not created in `WaylandCoreState::initialize`. This is intentional: the current manager still attaches a new relationship immediately, whereas the protocol requires the relationship itself to become effective on the parent's next commit. Publishing the global before that commit-boundary behavior and the full inert-resource/destruction semantics are implemented would expose incorrect protocol behavior.

This dispatch is therefore groundwork only, not a publishable `wl_subcompositor`. Position and stacking are staged, but parent-commit application of the newly-created relationship, surface commit caching/application, inert `wl_subsurface` behavior after either endpoint dies, and complete client teardown of role resources remain open.

#### Transactional subsurface relationship activation

The native surface-tree manager now keeps newly-created `wl_subsurface` relationships in a separate pending registry. `get_subsurface` reserves the child role and records the parent/child identity, but does not insert the child into the active parent stacking tree. The relationship becomes active only when the parent surface reaches its next `wl_surface.commit`.

Requests received while the relationship is pending are retained against that pending relation: position and stacking remain parent-commit state, while sync/desync mode changes immediately. The parent commit activates pending children in the original `get_subsurface` request order, then applies pending position and stacking state. The manager keeps an explicit insertion-order list alongside its identity lookup map, so hash-map iteration cannot change initial bottom-to-top stacking. Removing a pending relation also removes its ordering entry. Duplicate pending or active parentage is rejected, and cycle checks traverse both active and pending ancestry.

The `wl_surface.commit` dispatch now invokes the surface-tree parent-state boundary. The returned synchronized-descendant identity list is currently not consumed by a real content-update cache: `has_cached_surface_commit` remains bookkeeping only. Full atomic commit snapshots, mapped visibility, endpoint-destruction inert-resource behavior and client-wide resource reconciliation remain incomplete. Therefore the `wl_subcompositor` global remains unpublished.

#### Inert subsurface resource guard

Each `wl_subsurface` dispatch now checks that its exact child/parent identity pair still exists in the active or pending relationship registry. If either endpoint cleanup removed that relation, non-destructor requests are ignored and the destructor remains accepted. This prevents stale role resources from mutating a later relationship that happens to reuse a surface-level role slot. The guard is identity-based; it does not yet provide mapped-state transitions or a buffer/content-update cache.

#### Inherited synchronization resolution

The surface-tree manager now resolves effective synchronization by walking from a child through its complete parent ancestry. A surface is effectively synchronized when its own relation is synchronized or any ancestor relation imposes synchronization; a root surface has no inherited synchronization.

The `wl_surface.commit` path distinguishes subsurface commits from root/independently applicable commits. An effectively synchronized subsurface commit is recorded as pending and does not trigger application of its descendant tree. A desynchronized subsurface commit whose ancestry does not impose synchronization may advance its own parent-owned state boundary. A parent commit applies its pending child relationships and traverses descendants in bottom-to-top tree order, releasing the current boolean cached-commit markers for effectively synchronized descendants.

The synchronized commit path now retains an immutable per-surface snapshot containing buffer attachment, offset, damage and region properties. Parent commits traverse the released subtree in bottom-to-top order and promote cached snapshots through the commit registry; desynchronization flushes a newly independent child snapshot before its descendants. The role-owned commit hook is notified when each cached snapshot becomes current. This remains protocol-state integration only: frame callbacks, buffer-release signaling, renderer/content-state consumption and mapped visibility are not yet integrated. The global remains unpublished.


#### Synchronized commit release and desynchronization flush

The owner-thread commit coordinator applies cached surface snapshots through one shared path. Applying a cached snapshot also invokes the surface's role-owned commit hook with the committed buffer transition and the display-wide serial allocator. This is required when a subsurface changes from effectively synchronized to independently applicable: the snapshot must reach both the committed surface state and the protocol role lifecycle. A subtree flush must process the child snapshot before recursively releasing cached descendants. Merely clearing the surface-tree cache marker or advancing the snapshot without notifying its role owner is insufficient.

#### Double-buffered wl_region surface properties

The core surface commit path now connects the client-owned `wl_region` resources to the two region properties on `wl_surface`:

- `set_opaque_region` and `set_input_region` copy the ordered region operations when the request is received. Later mutations or destruction of the source `wl_region` cannot change the captured value.
- The copied values remain pending until the next `wl_surface.commit`; they do not mutate the current committed snapshot early.
- A null region is represented as an explicit reset to the protocol default. An empty, non-null region remains distinct from null.
- Opaque and input region deltas are included in the same immutable surface commit snapshot as buffer attachment, offset and damage.
- Synchronized subsurface commits retain these region values in the private cached snapshot and expose them only when the parent commit releases that snapshot.
- Region resource state remains owned by the region domain. Surface commit state stores only immutable operation copies; it does not take ownership of or mutate the source region.

This connects protocol state and commit timing only. Region evaluation, clipping to committed surface bounds, hit-testing, opaque coverage optimization and renderer policy remain downstream responsibilities and are not implemented by the Wayland region manager. The `wl_subcompositor` and XDG globals remain unpublished.
