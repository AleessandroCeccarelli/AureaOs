<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Wayland Surface Lifecycle and Buffer Ownership

**Status:** normative architecture contract for the native Wayland surface domain. This document defines ownership and state-transition requirements. It does not claim that the current protocol scaffold implements them. No renderer, buffer importer or production presentation path is authorized by this document alone.

## 1. Purpose and safety boundary

A Wayland surface is a protocol-controlled source of image content and surface-local state. It is not a window, a GPU texture, a DRM framebuffer or a monitor plane.

A surface commit is a transaction boundary. The compositor must never observe a partially applied combination of a new buffer, old geometry, new damage and stale scale/transform state.

The implementation must preserve these invariants:

1. A commit applies one coherent snapshot of all pending double-buffered surface state.
2. Every buffer remains alive while any protocol, CPU, GPU, renderer or KMS owner may still access it.
3. A client buffer is released only after all compositor-side reads and scanout use covered by that buffer use have completed.
4. A later commit does not, by itself, make an earlier buffer safe to release.
5. A page-flip completion is meaningful only for the exact output submission and resources it completes.
6. Surface destruction does not invalidate in-flight references held by renderer or presentation work.
7. No resource is retired because an entry was removed from a Rust map, a counter reached zero without a verified destruction, or a Drop implementation ran.
8. An error, disconnect, output removal or session transition must preserve unresolved ownership rather than release memory speculatively.

## 2. Authoritative ownership

| Resource or state | Owner |
|---|---|
| Wayland client and protocol object lifetime | `aurea-wayland` |
| Surface identity and protocol pending/current state | `aurea-wayland` |
| Surface role and role-specific protocol relationship | Wayland protocol domain, with explicit Windowing integration |
| Window identity, workspace, placement and layout policy | `aurea-windowing` |
| Imported client-buffer representation and CPU/GPU access lifetime | Renderer/graphics resource owner |
| GPU execution and read-completion synchronization | Renderer/graphics resource owner |
| DRM framebuffer registration and scanout allocation lifetime | KMS/Display resource owner, according to the established KMS contract |
| Atomic output submission, page-flip matching and scanout retirement | `aurea-kms` |
| Output topology, monitor identity and output generation | Display domain |
| Cross-domain orchestration | Compositor and desktop composition root, without taking resource ownership |

A protocol resource reference is not an ownership transfer of the backing allocation. Each domain must hold an explicit strong reference or lease for the period in which it can access the resource.

## 3. Surface state model

Each surface has two distinct protocol-state sets:

- **Pending state:** requests received since the last commit and not yet applied.
- **Current state:** the last committed state snapshot visible to consumers.

The pending state must represent all double-buffered state required by the supported protocol version, including at minimum:

- buffer attachment or explicit detach;
- surface-local attach offset where defined by the advertised protocol version;
- surface damage and buffer damage as distinct coordinate-space data;
- opaque region;
- input region;
- buffer scale;
- buffer transform;
- frame callback registrations;
- protocol extensions only when their semantics and lifecycle are implemented.

A request that changes double-buffered state updates only pending state. A successful `wl_surface.commit` atomically promotes the complete pending snapshot to current state and establishes a new committed-surface generation.

The implementation must not mutate current state field-by-field while applying a commit. Construct and validate the next snapshot first, then publish it as one transition. If validation or resource acquisition fails, preserve the previous current snapshot and follow the protocol-defined error behavior; never publish a partially updated snapshot.

State which the protocol defines as double-buffered must not be accidentally applied immediately. Requests defined as immediate must not be delayed until commit. The implementation must follow the exact protocol XML semantics for the negotiated interface version.

### Initial commit-value primitives

The surface domain now has a dedicated `core/surface/commit/` module, split by responsibility:

- `attachment.rs` represents the pending buffer delta as unchanged, attach-a-specific-`wl_buffer`, or explicit detach. The three cases are distinct.
- `offset.rs` represents the surface-local buffer offset and its pending update independently from buffer attachment requests.
- `scale.rs` validates positive buffer scale values and supplies the protocol default of one.
- `transform.rs` maps the eight standard `wl_output.transform` values and reports whether they swap axes.
- `damage.rs` stores damage rectangles with an explicit coordinate-space tag (`Surface` or `Buffer`) and keeps the original signed protocol values without premature clipping or transformation.
- `snapshot.rs` represents one immutable committed generation, retains a strong Wayland protocol-resource reference to its attached `wl_buffer`, and carries the committed buffer offset, scale, transform and damage list. It exposes logical dimensions for supported SHM buffers.
- `transaction.rs` builds a next snapshot from the current snapshot, one captured buffer delta, pending offset/scale/transform and captured damage without mutating the current snapshot. Generation advancement is checked for overflow.
- `mod.rs` keeps the commit value types behind the surface domain boundary.

The per-surface manager is connected to `wl_surface.attach`, `wl_surface.offset`, `wl_surface.set_buffer_scale`, `wl_surface.set_buffer_transform`, `wl_surface.damage`, `wl_surface.damage_buffer` and `wl_surface.commit`. Attach requests stage a strong `WlBuffer` resource reference; null attachment stages an explicit detach; offset, scale and transform requests stage separate double-buffered values. Scale defaults to one and must be positive; transform defaults to normal and accepts the `wl_output.transform` values. At commit, supported `wl_shm` buffers must have dimensions divisible by the selected scale after transform orientation is applied, or the surface receives `invalid_size` and the snapshot is not published. For `wl_surface` versions below 5, legacy attach coordinates are captured as the pending offset when a non-null buffer is attached. For version 5 and newer, non-zero legacy attach coordinates raise `invalid_offset`; the dedicated `wl_surface.offset` request is used instead. Surface-coordinate and buffer-coordinate damage are accumulated independently and retained with their coordinate-space tags in the committed snapshot. Repeated damage requests remain a collection of rectangles; clipping, merging and conversion are deferred until the commit-time geometry, scale and transform are available. Synchronized cached commits accumulate their damage until the final cached snapshot is released, while a new independently applicable commit starts a fresh damage set. A commit builds the next immutable snapshot with attachment, offset, scale, transform and damage state, and advances either current state or the synchronized-cached snapshot according to the effective subsurface synchronization decision.

This remains a deliberately narrow transaction slice. Opaque/input regions, scale, transform and frame callback bookkeeping are captured; presentation feedback and other extensions are not yet implemented. Damage is captured but is not yet transformed, clipped, consumed by a renderer or published downstream. Surface logical size is available for supported `wl_shm` buffers; a general imported-buffer geometry path is still future work. The surface-tree manager returns cached descendant identities and the core commit registry now promotes their corresponding `SurfaceCommitManager` snapshots at the parent boundary. An active `set_desync` transition checks the entire child subtree, including not-yet-activated pending relations, so it also flushes cached descendants when the child itself has no cached commit. Core release coordination recursively applies each released child's parent state, activates its pending subsurfaces at that child's applied commit boundary, and continues through further generations. The traversal respects nested desynchronized boundaries: an ancestor commit releases only descendants whose effective synchronization includes that ancestor. If an ancestor remains synchronized, the child subtree stays cached until the outer synchronization boundary is released. The compositor now has an owner-thread adapter that captures an exact scene node and committed snapshot with a renderer-use lease, then completes that lease explicitly. The software renderer copies supported SHM pixels and composes owned copies, but there is no GPU import or physical presentation path. Backing-storage ownership, imported-image lifetime, release notification and KMS scanout ownership remain separate future work. The old boolean cache marker remains transitional bookkeeping and is not the authoritative content snapshot.

## 4. Buffer attachment and lifetime

### 4.1 Distinct lifetimes

The implementation must distinguish:

1. **Protocol object lifetime:** the client-visible `wl_buffer` resource.
2. **Backing storage lifetime:** SHM pool/storage, DMA-BUF allocation or other backing object.
3. **Imported representation lifetime:** renderer-side image, texture, import object or equivalent.
4. **Presentation lifetime:** framebuffer/plane use by KMS, including pending and active scanout.

These lifetimes may overlap but are not interchangeable. Destroying a protocol object must not invalidate storage or imported representations still retained by an in-flight use. Releasing a renderer import must not destroy storage still referenced by another import or KMS allocation.

### 4.2 Attachment

A pending attachment must retain a strong reference to the buffer resource and the associated backing-storage ownership needed for later import. Replacing a pending attachment before commit must release only the superseded pending reference; it must not disturb the current committed buffer or any in-flight use.

An explicit null attachment is a real detach operation. It must be represented distinctly from “no new attachment request in this commit”. The current buffer remains current until the detach is committed.

### 4.3 Per-commit buffer use

Every committed attachment that can be consumed must create an identifiable buffer-use record. The record must retain the resources it needs and track the consumers that have acquired access.

A buffer-use record must not be completed merely because:
- a newer surface commit arrived;
- the surface changed its current buffer;
- the client destroyed its `wl_buffer` object;
- the surface or client disconnected;
- a scene snapshot was replaced;
- a framebuffer ID was removed from an inventory.

The record becomes releasable only after all actual consumers have relinquished access and any required GPU or KMS completion has been observed.

### 4.4 Client release notification

The Wayland buffer-release notification is a reuse signal to the client, not a generic object-destruction notification.

For a buffer copied or sampled by the renderer, release must wait until the renderer has completed every read of that buffer. For direct scanout, release must wait until the buffer is no longer being scanned out and the matching output transition/completion establishes safe retirement. If a buffer is used by more than one output or consumer, all relevant uses must complete.

If the implementation cannot prove safe completion, it must retain the buffer-use record and report the unresolved condition. It must not send an early release merely to keep the client moving.

### 4.5 Access closure and reuse cycles

Attachment to a surface and permission to access the backing storage are separate state dimensions. A current surface snapshot may continue to retain a `WlBuffer` protocol reference after the current BufferUse has stopped permitting reads of its backing storage.

Each BufferUse must therefore have an explicit access-closure transition, distinct from surface detach/replacement:

- **Open:** new consumer leases may be acquired.
- **Closing:** no new leases may be acquired; leases already issued remain valid and must complete or be cancelled with proof.
- **Quiescent:** access is closed and no consumer lease remains. The use may contribute to resource-level release eligibility.

The access owner must close a use only when it can guarantee that no later renderer read, GPU sample or scanout acquisition will be made against that use. Completing the last currently known lease is not, by itself, sufficient while the use remains open: another consumer could still acquire access.

After access closure and quiescence, the Wayland owner may count that use as complete for the resource-level release coordinator. The surface snapshot may still retain the protocol object, but downstream consumers must not read its client-owned backing storage through that completed use. If the surface needs the same content again after release, it must obtain a new committed attachment/use cycle (including an explicit re-attachment of the same `WlBuffer` where applicable), or use an AureaOS-owned copy whose lifetime is independently managed.

Resource-level release aggregation must account for every use of the exact `WlBuffer` resource across all surfaces and consumers. It may emit one release only when every use participating in that release cycle is access-closed and quiescent. A later attachment of the same live resource starts a later cycle; event emission and new-use registration must be serialized on the Wayland owner thread. A prepared but unpublished use must reserve its place in the release accounting before snapshot publication and must roll that reservation back if publication is abandoned.

This distinction prevents a zero-lease moment from being mistaken for permanent permission to reuse storage while the compositor still considers the use open.

### Surface commit registry and synchronized release

A dedicated `SurfaceCommitRegistry` now maps each stable `WaylandSurfaceId` to the corresponding per-surface `SurfaceCommitManager`. The registry is owned by `WaylandCoreState`; the surface-tree manager remains responsible only for relationships, ordering and synchronization decisions. Each registry entry records its owning `WaylandClientId`, allowing client-disconnect reconciliation to remove the matching commit managers. Surface destruction unregisters that surface's manager. Removing a surface or destroying a subsurface relation also reconciles synchronization ancestry: cached snapshots that are no longer effectively synchronized are promoted through the commit registry, while snapshots still protected by a surviving synchronized ancestor remain cached. This reconciliation walks active and pending descendants in their established order and transfers any newly applicable frame-callback batches through the normal completion coordinator. It does not turn an immutable snapshot already returned to a consumer into a renderer or KMS resource lease.

At an independently applicable parent commit, the surface tree returns cached descendant identities in bottom-to-top traversal order. The core dispatch resolves each identity through the registry and promotes that surface's synchronized snapshot to current state. The same release operation is used by an active subsurface's `set_desync` transition when its effective synchronization becomes false. If a desynchronized relation is still pending activation, its cached snapshot remains retained until the parent commit activates the relationship and crosses the parent boundary.

The registry entry also retains the surface-owned role-hook slot. When a synchronized snapshot is promoted, the manager derives the effective buffer transition by comparing the previously current snapshot with the final cached snapshot, rather than replaying only the last attach request. The registry then invokes the role hook for that applied transition at the release boundary. This prevents a cached commit from advancing content state while silently skipping its role-specific commit effects. Intermediate synchronized commits are coalesced into the final cached snapshot, so the hook receives the net transition that actually becomes current.

This connects protocol snapshot promotion to the synchronization tree. The compositor renderer-input adapter can now publish an exact scene node and committed snapshot with a renderer-use lease, and can copy supported SHM pixels while that lease is held. It does not import a GPU image, create a KMS scanout lease or emit buffer-release notifications. The surface tree still uses a boolean marker only to identify which child managers have a cached snapshot; the snapshot itself is owned by the per-surface commit manager.

## 5. Commit transaction

A commit is processed in the following conceptual order on the Wayland owner thread:

1. Capture the complete pending surface-state delta.
2. Validate protocol state and object relationships.
3. Resolve the effective buffer attachment, including the distinction between unchanged and detached.
4. Acquire the required strong references/leases for the newly committed buffer use.
5. Build the next immutable current-state snapshot and advance the surface generation.
6. Publish the snapshot atomically.
7. Emit a committed-surface change to downstream consumers without exposing mutable protocol internals.
8. Retain the previous buffer-use records until their actual consumers complete.

This ordering is a semantic contract, not permission to block the Wayland event loop waiting for GPU or KMS completion. Asynchronous consumers report completion back to the owner thread through explicit completion records. Completion must identify the exact surface generation, buffer-use identity and consumer/submission identity it belongs to. Stale, duplicate or unrelated completion must not retire a live resource.

## 6. Damage and geometry

Damage is not a substitute for buffer lifetime tracking. The implementation must preserve the distinction between surface-coordinate damage and buffer-coordinate damage and apply the negotiated buffer scale and transform according to the protocol.

Damage must be accumulated and transformed without silently losing updates between commits. A renderer may coalesce damage only when the resulting damaged area is a superset of all changes that must be repainted.

Geometry, scale and transform used for one rendered frame must come from the same committed snapshot as its buffer. The renderer must never combine a new buffer with geometry from a different surface generation unless a separately specified protocol rule requires it.

## 7. Regions

A `wl_region` is protocol-side geometric data, not a GPU clipping object.

Region add/subtract operations must preserve protocol ordering and rectangle semantics. Invalid or empty rectangles must be handled according to the protocol contract. Opaque and input regions are surface state and become effective at the protocol-defined commit boundary.

The current region resource implementation is split into focused modules under `core/region/`:

- `rectangle.rs` defines signed surface-local rectangle values without clipping.
- `operation.rs` represents ordered add/subtract operations.
- `manager.rs` owns the mutable operation sequence for one region resource.
- `resource.rs` binds that state to the creating `WaylandClientId` and exposes immutable copies.
- `dispatch.rs` handles the `wl_region` request boundary.
- `mod.rs` defines the region domain's public and parent-visible boundary.

The compositor creates each region with the identity of its creating client. This is the ownership basis for validating region use by surfaces. The operation sequence is not yet a canonical geometric region and is not yet copied into pending/current surface snapshots. In particular, `set_opaque_region` and `set_input_region` remain the next integration step.

Protocol semantics to preserve during that integration:

- Region operations are applied in request order.
- Opaque region starts empty; a null opaque-region request selects empty.
- Input region starts infinite; a null input-region request selects infinite.
- Both surface regions are double-buffered and copied into pending surface state by the request; the source `wl_region` may then be destroyed.
- Both are expressed in surface-local coordinates; clipping to surface bounds belongs to the consumer stage, not the protocol resource.

The Wayland service owns region protocol objects and immutable committed region values. Windowing may consume semantic input/visibility information through a neutral contract; the renderer may derive clipping from committed values. Neither consumer may mutate the protocol-owned region object.

## 8. Roles, subsurfaces and destruction

A surface role is assigned according to the relevant protocol rules and cannot be treated as an arbitrary mutable window type. Role assignment, role-specific requests, role destruction and role uniqueness must be enforced at the protocol boundary.

Subsurface relationships require explicit parent/child ownership and ordering. Synchronized child state must be cached and applied at the protocol-defined parent commit boundary; desynchronized state follows its own commit behavior. A child commit must not become visible early when protocol synchronization requires it to remain cached.

Destroying a surface or disconnecting its client removes protocol reachability, but does not cancel already acquired renderer or KMS references. In-flight work retains the resources it needs until completion or a confirmed cancellation path. Destruction and resource retirement are therefore separate transitions.

## 9. Renderer and KMS hand-off

The Wayland service publishes immutable committed-surface snapshots and buffer-use leases. It does not publish EGL objects, texture IDs, GBM handles, DRM framebuffer IDs or KMS objects.

The renderer acquires a lease before accessing a committed buffer. It reports read completion only after the relevant GPU work has completed according to the selected graphics API's synchronization semantics.

If a rendered output is submitted to KMS, the Display/KMS owner retains the exact framebuffer and backing allocation through pending and active scanout. The page-flip router must correlate completion to the matching output generation and submission sequence. A buffer-use lease spanning direct scanout remains active until KMS confirms that the buffer is no longer scanned out or that scanout has been safely disabled.

Copy rendering and direct scanout therefore have different completion paths. The implementation must not use a single generic “frame done” boolean for both.

## 10. Failure, pause and recovery

- **Client disconnect:** remove protocol ownership, but retain imported/in-flight resources until consumers release them.
- **Renderer failure:** stop new acquisitions, preserve outstanding leases, and release only after renderer teardown or a documented device-loss recovery proves no further access is possible.
- **KMS submission failure:** retain current/pending scanout allocations until the output state is reconciled; failed submission is not proof that the kernel stopped using the previous framebuffer.
- **Page-flip timeout or stale event:** do not guess which buffer is active. Reconcile output state through the KMS recovery contract before retirement.
- **Hot-unplug:** invalidate the affected output generation and establish scanout detachment/removal before releasing resources that may still be referenced by that output.
- **Session Disable:** stop new work, quiesce renderer and KMS consumers, resolve or explicitly retain outstanding buffer uses, disable scanout and complete Display teardown before the session registration is returned.
- **Shutdown:** preserve unresolved resource ownership and report partial failure; do not convert uncertain cleanup into success.

## 11. Required implementation sequence

1. Complete protocol-version and request-semantics inventory from the exact Wayland protocol XML used by the workspace.
2. Define stable surface identity, generation and protocol-object destruction semantics.
3. Define pending/current state types and atomic commit publication.
4. Define buffer resource/backing-storage ownership and per-commit buffer-use leases.
5. Define renderer read-acquisition and completion contract.
6. Define KMS scanout acquisition, completion and retirement contract using the existing KMS output/page-flip implementation.
7. Define region value semantics and commit integration.
8. Define roles and synchronized/desynchronized subsurface semantics.
9. Only then implement the state machine and connect real buffer import.
10. Only after all ownership paths are implemented and reviewed, plan the agreed hardware verification phase.

No test campaign, build, ISO or hardware verification is authorized during this architecture phase.

## 12. Current implementation boundary

The native Wayland implementation is beyond the original protocol scaffold. Current source includes:

- pending/current surface commit snapshots with attachment deltas, buffer offset and separate surface/buffer damage;
- retained WlBuffer protocol-resource references in committed snapshots;
- committed opaque/input region operation values;
- role assignment and role-specific protocol lifecycle;
- active and pending subsurface relationships, synchronized commit caching, nested release coordination, committed positions and stacking order;
- immutable read-only accessors for committed surface snapshots and active subsurface topology;
- SHM pool accounting, bounded buffer geometry and pixel reads;
- frame callback registration, submission, cancellation and completion bookkeeping.

The active subsurface topology snapshot reports one surface's active parent and bottom-to-top children, including committed parent-relative child positions. Pending relationships and pending position/stacking changes remain hidden until the parent's commit boundary. Destroyed surfaces and disconnected clients are removed from protocol registries; snapshots already returned to consumers remain owned values and must not be mistaken for resource-use leases.

These capabilities are protocol-state and renderer-input foundations, not a production rendering path. The compositor has explicit renderer read-use leases and a bounded pixel-copy path for SHM, but no backing-storage import contract, imported GPU image ownership, EGL/GLES texture lifetime, direct scanout lease or connected KMS presentation path. Explicit `wl_buffer.release` safety still requires the complete consumer join. No claim of physical display readiness follows from the protocol implementation alone.

Do not reintroduce a legacy compositor framework or duplicate Display/KMS resource ownership while completing those remaining boundaries.

## 13. Related architecture contracts

- [Wayland Frame Callback and Buffer Release Contract](AUREA-WAYLAND-FRAME-CALLBACK-AND-BUFFER-RELEASE.md)
- [Wayland Surface to KMS Handoff](AUREA-WAYLAND-SURFACE-TO-KMS-HANDOFF.md)
- [Native Scene and Display Presentation](AUREA-NATIVE-SCENE-AND-DISPLAY-PRESENTATION.md)
- [Compositor Reconstruction Boundary](AUREA-COMPOSITOR-MODULE-BOUNDARIES.md)
- [Display DRM/KMS Resource Ownership and Teardown](AURORA/29-DISPLAY-DRM-KMS-RESOURCE-OWNERSHIP.md)
- [Session Coordinator Dispatch and Failure Policy](AURORA/20-SESSION-COORDINATOR-DISPATCH-AND-FAILURE-POLICY.md)

### Read-only committed snapshot access

`WaylandCoreState::committed_surface_snapshot()` now resolves one exact `WaylandSurfaceId` through the owner-thread commit registry and returns an owned clone of its current immutable `SurfaceCommitSnapshot`. `WaylandCompositorService` exposes the same narrow lookup to its composition owner. The snapshot view exposes the committed generation, retained `WlBuffer` reference, buffer offset, damage rectangles and opaque/input region operations; it does not expose the mutable per-surface commit manager or pending state.

Synchronized subsurface commits remain private: lookup returns the previous current snapshot until the parent synchronization boundary promotes the cached snapshot. Destroyed surfaces and disconnected clients are removed from the registry, so a later lookup returns `None`. The returned clone keeps the protocol `WlBuffer` resource alive, but it is not an imported image, GPU synchronization primitive or KMS reference. Consumers must not send `wl_buffer.release` or retire backing storage based solely on dropping this snapshot. The compositor renderer-input adapter can acquire and complete a renderer lease for a matching scene node; it still does not import storage or establish GPU completion itself.

### Active subsurface topology snapshots

`WaylandCoreState::surface_tree_snapshot()` and `WaylandCompositorService::surface_tree_snapshot()` now expose an owned, renderer-neutral view of one surface's active topology. The snapshot reports its active parent and children in bottom-to-top order, with each child's committed parent-relative position. Pending subsurface relationships and pending position/stacking requests are intentionally excluded until the parent commit activates them. The API does not expose mutable tree internals or make any statement about buffer import, rendering, frame scheduling or presentation. Staged relative stacking is applied transactionally at the parent commit boundary: if the referenced sibling has been destroyed in the meantime, the stale stacking request is ignored and the existing child order is preserved. This prevents a failed sibling lookup from removing the child from the active stacking list.
