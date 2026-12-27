<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<!-- AureaOS — Copyright (C) 2026 Alessandro Ceccarelli -->

# Display/KMS Serialized Route Transitions

## Status

Architecture contract. This document defines the ownership and ordering
required before route-transition implementation. It does not enable KMS
submission, output publication, resource retirement or hardware presentation.

## 1. Ownership

- Display is the sole owner of logical output identity, active device/output
  generations, topology reconciliation and serialized route-transition state.
- KMS owns validated atomic requests, submission tokens, kernel event decoding,
  token correlation, framebuffer registration and scanout completion evidence.
- Aurea Session remains the authority that supplies and revokes DRM descriptors.
- The compositor/event-loop owner serializes Display and KMS state mutation.
- The transition slot owns an opaque prepared-resource package supplied by the
  concrete resource owner. The package may retain GBM allocations, framebuffer
  guards and renderer imports, but Display does not duplicate their internal
  ownership or teardown policy. DRM descriptors and Session registrations
  remain outside the transition record.

There is one in-flight topology transition per DRM device generation. A later
observation may be recorded as pending input, but it must not mutate or replace
the transition already submitted to the kernel.

## 2. Inputs and immutable plan

A transition is derived from:
- one complete, validated `DisplayTopologyInput`;
- the current Display output registry and its device/output generations;
- the active KMS route records for the same device;
- the exact device generation that owns the discovery descriptor/event stream.

The planner produces an immutable diff. Each logical output is classified as:
- `Unchanged`: physical identity, connector, encoder, CRTC, mode and clone
  membership are unchanged;
- `Add`: a newly identified output with a complete compatible route;
- `Reconfigure`: an existing logical output whose route or mode changes;
- `Remove`: an output whose absence is established by a complete observation
  with no unresolved connector that could represent it;
- `Unresolved`: identity, routing, inventory or ownership evidence is
  insufficient. Unresolved outputs are not removed or reassigned.

The planner must reject duplicate logical output targets, duplicate connector
ownership, incompatible encoder/CRTC pairs, CRTC sharing without an explicit
matching clone group and mode, and any cross-device route reference. It must
not allocate logical IDs, register outputs, issue ioctls or mutate active
registries.

A connector with unresolved identity or routing is not proof that an existing
output disappeared. Device-level incomplete discovery suppresses removal
candidates for that device.

## 3. Serialized transition state machine

The transition is owner-thread confined and advances only through these
states:

1. **Planned** — immutable input snapshots, generation tuples and route diff
   are captured. No replacement resource is yet claimed as prepared.
2. **Prepared** — a complete resource package is retained for every addition
   and reconfiguration. No active route is published and no old resource is
   released.
3. **Submitted** — the exact validated atomic request is accepted by the
   token-bearing nonblocking ioctl. The transition stores the returned
   submission token and immutable device/output generation identities.
4. **Confirmed** — the matching kernel page-flip event has been decoded and
   correlated by the exact nonzero token; CRTC, device generation, logical
   output identity and output generation all match the still-active authority.
   Confirmation is not inferred from ioctl success, a vblank, timeout, or
   event arrival for another token.
5. **Published** — Display atomically publishes the new logical route set and
   corresponding output generations after confirmation. The route registry
   must be updated as one transaction, never one output at a time in a way
   visible to another dispatch.
6. **Retiring** — superseded scanout and framebuffer resources are detached
   and destroyed only after their own KMS completion/disable boundaries and
   dependent leases have ended.
7. **Completed** — all replaced/removed route records and dependent resources
   have reached their documented retirement boundaries.

A transition may fail before submission and release only resources proven never
to have been accepted by KMS. Once submission is accepted, the transition
cannot be cancelled by deleting in-memory state. It remains pending until
matching completion, a separately confirmed scanout-disable path, or a
fail-closed unresolved state.

## 4. Atomic publication

The publication unit is the complete device route diff, including all outputs
sharing an explicit clone group. Display must not expose a partial clone group,
half-applied modeset or mixed old/new topology.

Before publication, validate the entire replacement route set against:
- unique logical output IDs and connector IDs;
- CRTC exclusivity or explicit same-group/same-mode sharing;
- stable device identity and active device generation;
- monotonic output generations;
- route-to-output and route-to-connector correspondence.

The registry update must have a no-fail commit boundary after validation, or
must use a prebuilt replacement snapshot that can be swapped as one owner-thread
operation. A post-ioctl validation error is not an acceptable normal control
flow: every possible conflict must be rejected during Prepare.

## 5. Removal and reconfiguration

A changed connector/device/CRTC assignment is a reconfiguration of the same
logical output only when physical identity resolution is unique. The old
incarnation remains owned until the new configuration is confirmed and the
old scanout is safely detached.

If a transition requires disabling the old CRTC before enabling the new one,
the plan must explicitly model both phases and retain the old route and leases
until disable completion is confirmed. It must not pretend that a single
page-flip event confirms unrelated CRTC operations.

A removed output becomes retireable only after:
- new submissions for its exact output generation are stopped;
- pending submissions are completed or scanout disable is confirmed;
- framebuffer destruction succeeds;
- renderer, GBM, Wayland buffer and other dependent leases are released;
- output generation retirement is accepted by the Display generation owner.

A disconnect observation, connector disappearance, route-map removal or
coordinator entry deletion is not a resource-release boundary.

## 6. Failure and recovery

- **Prepare failure:** leave active route and generation state unchanged.
  Release only newly prepared resources whose ownership never escaped.
- **Atomic ioctl rejection:** cancel only the exact pre-submission reservation;
  preserve active route and old scanout.
- **Accepted submission with missing/unknown event:** retain all possibly
  scanned-out resources and the transition record. Do not synthesize success.
- **Token, CRTC or generation mismatch:** do not consume the pending record or
  mutate presentation/route state.
- **Publication precondition failure after confirmed KMS completion:** enter a
  fail-closed reconciliation state and retain both old and new resource
  ownership. This condition indicates an invariant violation and must not be
  papered over by rollback assumptions.
- **Disable or framebuffer destruction failure:** retain old route/resource
  ownership as unresolved; prevent output/device retirement and reuse.

No automatic retry may submit a second modeset while the first accepted
submission remains unresolved.

## 7. Required implementation sequence

1. [KMS coordinator implemented] Replace the legacy CRTC-only coordinator path with a token-based coordinator that validates output lifecycle and generation authority before consuming a token. The coordinator still requires integration into the Display composition/event-loop owner.
2. [slot and resource container implemented] Give each DisplayDeviceRuntime
   one serialized transition slot tied to the active device generation.
   Device-scoped plans and validated prepared-resource ownership are present;
   concrete resource allocation, KMS submission and event-loop integration
   remain outstanding.
3. [implemented as a pure planner] Build the immutable global route diff from
   the validated topology input and active Display route snapshot, then
   partition it into one device-scoped plan per DisplayDeviceRuntime.
4. [ownership containers and GBM allocation primitives implemented] Retain prepared replacement resources in the transition slot, maintain a generation-scoped registry of concrete framebuffer guards, and allocate GBM backing objects through the existing per-device manager. Concrete framebuffer registration into the prepared-output aggregate and renderer allocation adapters remain outstanding.
5. Submit the canonical validated atomic request with its unique token.
6. Confirm only through the matching token event and active generation tuple.
7. Publish the entire route snapshot atomically.
8. Retire superseded scanout/framebuffer/buffer leases only at confirmed
   boundaries.
9. Integrate device hotplug, session disable/revocation and shutdown through
   the same serialized owner.

No hardware presentation is authorized until steps 1–9 are implemented and
reviewed as one complete ownership chain.

## 8. Existing implementation boundary

The repository currently contains:
- a pure multi-device topology planner and discovery-to-allocation adapter;
- an immutable `DisplayRouteTransitionPlan` that classifies unchanged, add,
  reconfigure, remove and unresolved outputs without mutating active state;
- deterministic encoder/CRTC allocation and explicit clone-group validation;
- a data-only `KmsOutputRouteRegistry` with publish-after-commit methods;
- a KMS `KmsPresentationCoordinator` keyed by logical output ID, with
  token-correlated submissions, framebuffer lifecycle prevalidation and active
  device/output generation checks;
- a token router, generation authority, raw kernel-event decoder and
  token-bearing atomic ioctl adapter;
- a generic, plan-validated prepared-resource bundle retained by the transition record;
- per-device GBM allocation primitives for implicit and explicit-modifier buffer objects, with format/usage and modifier capability checks.

The coordinator is implemented at the KMS domain boundary but is not yet
assembled into the Display composition/event-loop owner. Atomic publication,
concrete framebuffer registration from allocated GBM objects, prepared-output
assembly, renderer/Wayland lease integration and the complete event-loop path
remain outstanding. The route-transition state machine is therefore only
partially implemented and does not authorize hardware presentation.


## 10. Display-to-KMS manager ownership

Each `DisplayDeviceRuntime` owns one `KmsManager` instance for that
session-acquired DRM device. Display remains the authority for device and
logical-output generations; the KMS manager owns the per-output presentation
lifecycle and exact-token event correlation.

Output registration is coupled in this order on the serialized Display owner
thread:

1. Display registers the logical output and activates its generation.
2. Display registers that exact output ID, generation and CRTC with its
   per-device `KmsManager`.
3. If KMS admission fails, Display rolls back the logical output registration
   and its generation before returning the error.

Output retirement is allowed only after the caller has confirmed scanout is
disabled. The KMS manager first detaches its presentation state and returns
framebuffer IDs; Display then retires the logical output/generation and returns
both the output and framebuffer identities in `DisplayRetiredOutput`. The
concrete framebuffer guards remain owned by their allocation owner and must
not be dropped merely because an ID was returned.

This is the first manager integration boundary. The compositor's single owner
thread must still drive submission and kernel-event dispatch through the
manager. Atomic multi-output topology publication and concrete framebuffer
guard/Wayland lease retirement remain separate work.


Device close is additionally guarded by the per-device manager's registered
output count and pending-token count. A zero Display output count alone is not
sufficient: KMS presentation ownership and the old event stream must both be
empty before the DRM device lifecycle can enter Closing.


## 11. Immutable route-diff planner

`aurea-display/src/transition.rs` now builds a device-wide target diff from
`DisplayTopologyInput` and the current `DisplayOutputRegistry`. The plan
classifies routes as unchanged, additions, reconfigurations, removals or
unresolved observations.

The planner compares the complete active route tuple, including physical
device, connector, encoder, CRTC, mode and explicit clone-group membership.
`DisplayOutput` therefore retains this route metadata when registered through
the routed registration API. Legacy registrations without complete route
metadata cannot be silently treated as unchanged: if they must remain reserved
while unresolved, planning fails closed.

Before returning a plan, it validates target connector uniqueness, CRTC
exclusivity, clone-group consistency, duplicate serial-qualified physical
identities, route-to-observation correspondence and active device membership.
Unresolved active outputs keep their known route reservations; if their route
metadata is unavailable, the planner rejects the target plan rather than
reusing an unverified CRTC.

This is planning only. It allocates no output IDs, submits no atomic request,
publishes no route, changes no generation and releases no framebuffer or
client-buffer lease. The next implementation boundary is the per-device
in-flight transition slot and immutable prepared-resource ownership.


## 12. Per-device transition slot

`aurea-display/src/transition_slot/` now contains a small, dedicated
implementation split by responsibility:

- `identity.rs`: immutable device identity, active device generation and
  monotonically increasing per-slot sequence;
- `state.rs`: the legal transition lifecycle states, including the distinction between an admitted `Planned` record and a resource-complete `Prepared` record;
- `record.rs`: immutable route plan and identity with owner-controlled state;
- `slot.rs`: one-record admission, strict state progression, pre-submit abort,
  fail-closed unresolved retention and explicit completed-record release;
- `error.rs`: admission, identity and lifecycle errors.

Every `DisplayDeviceRuntime` owns exactly one slot for its DRM device. The
pure topology planner produces a global diff, which must be partitioned with
`DisplayRouteTransitionPlan::for_device` before admission. The slot rejects an
unscoped or wrong-device plan. Admission reads the active device generation
from Display's generation authority; callers cannot supply or substitute a
generation. A second plan is rejected while a
record is present, including after KMS submission and while unresolved. The
record remains present after `Completed` until the owner explicitly releases
it, so completion cannot accidentally permit overlapping work before cleanup.

Only an unsubmitted `Planned` or `Prepared` record can be aborted. A plan
enters the slot as `Planned`; it must not be marked `Prepared` until the
resource-preparation owner has retained every replacement resource without
mutating active resources. The resource bundle is now represented by `DisplayPreparedResources<R>`; the slot
accepts it only after exact route/identity validation and then advances to
`Prepared`. It cannot advance directly from `Planned` to `Submitted`. Once `Submitted`, the slot can advance only through
matching owner-confirmed phases, or become `Unresolved`; unresolved records
remain retained and block device close. Device close also checks that
the slot is idle.

The slot owns the opaque `DisplayPreparedResources<R>` bundle supplied by the
resource owner. The generic payload can retain concrete GBM/framebuffer/renderer
resources without introducing a self-referential borrow of the DRM device into
`DisplayDeviceRuntime`. The package must contain exactly one resource for each
addition/reconfiguration target and none for unchanged routes/removals. The
record returns ownership to the caller on pre-submit abort or completed release;
callers remain responsible for concrete teardown/promotion policy. No actual
GBM allocation, framebuffer registration, topology publication or hardware
presentation is enabled by this ownership container alone.


## 13. Prepared replacement resource ownership

`aurea-display/src/transition_resources/` contains three small modules:

- `resource.rs`: one opaque, owned resource package associated with a complete
  `DisplayTargetRoute`;
- `set.rs`: the complete resource set for one immutable transition identity;
- `error.rs`: duplicate, missing, unexpected and mismatched route errors.

`DisplayPreparedResources<R>::new` accepts ownership of the concrete resource
packages. It validates a one-to-one match against all planned additions and
reconfigurations, including device, connector, encoder, CRTC, mode and clone
group. Unchanged routes and removals must not receive replacement resources.
The type sorts entries deterministically and rejects duplicate routes.

The transition record is generic over the concrete resource package type and
retains the set. `DisplayTransitionSlot::mark_prepared` checks the exact
transition identity and revalidates the resource set against the slot's own
immutable plan before changing state from `Planned` to `Prepared`. Therefore
`mark_submitted` cannot be reached by an admitted plan that has no retained
prepared bundle.

The generic package deliberately avoids importing GBM or borrowing
`LinuxDrmDevice` into `DisplayDeviceRuntime`. KMS framebuffer guards borrow
the DRM device, so the future concrete owner must keep the DRM device alive
outside and longer than those guards. The package type can then own a domain
resource aggregate whose internal fields enforce that lifetime, while the
transition slot owns that aggregate by value.

This is an ownership boundary, not a resource allocator. No GBM buffer is
allocated and no framebuffer is registered by this module. The next step is
to define the concrete per-output prepared package at the selected Graphics /
KMS integration boundary, including the framebuffer registration identity and
pre-submit rollback behavior. The old active package remains untouched until
publication and retirement rules are implemented.


The route planner is global because a topology observation can span multiple
DRM devices. A per-device slot must never receive that global plan directly.
`DisplayRouteTransitionPlan::for_device` partitions unchanged, added,
reconfigured, removed and unresolved entries by the owning DRM identity. It
resolves removal ownership through the current output registry and fails if a
removal references an output that no longer exists. Slot admission requires
the resulting exact device scope to match its own device identity.


## 14. Concrete framebuffer guard ownership

KMS framebuffer guards now expose an explicit `try_destroy` operation. If
DRM framebuffer destruction fails, `KmsFramebufferDestroyError<G>` retains
the original guard and backing allocation so Display can keep ownership and
retry. The compatibility `destroy` convenience remains available to callers
that cannot preserve the failed guard; Display's resource path must use
`try_destroy`.

`aurea-display/src/framebuffer_registry/` maintains a strong mapping keyed by
(device identity, framebuffer ID). Every record also carries the logical
output ID and exact output generation. Registration validates that the output
is active, its generation matches, and it belongs to the owning
`DisplayDeviceRuntime`. A framebuffer ID from another device or another
output incarnation cannot alias the record.

The registry has no public guard-extraction path. Retirement accepts only the
framebuffer identities returned by a confirmed KMS scanout-detach operation.
It validates the entire retirement list before destroying the first guard.
The destruction callback must return the original guard on failure; the
registry restores it under the same key and leaves all not-yet-processed guards
owned. A missing, duplicate or wrong-generation framebuffer leaves the
registry unchanged.

The device runtime now separates output teardown into three explicit phases:

1. `disable_output_scanout` asks the KMS manager to disconnect only after the
   caller has confirmed scanout disable, then retains the exact returned
   framebuffer IDs in a detached-output record.
2. `retire_detached_output_framebuffers` invokes the concrete destruction
   callback for those exact IDs. Failed destruction preserves the guard and
   the detached record for retry.
3. `complete_output_retirement` retires the logical output generation only
   after every returned framebuffer guard has been successfully destroyed.

Device close is blocked while any framebuffer guard remains registered. This
prevents a borrowed KMS framebuffer guard from outliving its DRM device owner
or its session-backed descriptor lifecycle.

This establishes the concrete guard registry and safe destruction boundary;
it does not allocate GBM buffers, register a framebuffer from a GBM allocation,
or create renderer imports. Those adapters remain the next implementation
boundary. No build, test, CI, ISO or hardware verification is claimed.


## 15. GBM allocation and framebuffer registration boundary

The pinned `gbm = 0.18.0` API provides the required native allocation
primitives directly: `Device::create_buffer_object`,
`create_buffer_object_with_modifiers` and
`create_buffer_object_with_modifiers2`. Its default feature set includes
`drm-support`; the GBM device therefore also implements the DRM control
traits, but Display does not need to use that second control path.

The existing `GbmDeviceManager` remains the sole owner of one
`gbm::Device<OwnedFd>` per `DrmDeviceIdentity`. It is initialized from a
duplicate of the Session-supplied descriptor and must not open another DRM
node or be duplicated by Display. The allocator must consume the already
validated format/usage/modifier intersection from KMS plane capabilities; it
must not guess a format, invent a modifier fallback, or treat a successful
GBM allocation as proof that the target plane accepts the buffer.

The intended resource chain is:

1. The platform device owner retains the session-backed
   `LinuxDrmDevice` and the existing `GbmDeviceManager` for the full device
   generation.
2. KMS allocates a GBM `BufferObject` from the manager's device for that
   exact `DrmDeviceIdentity`, dimensions, format, usage and selected
   modifier policy.
3. KMS registers the allocation through
   `KmsFramebuffer::create` or `KmsPlanarFramebuffer::create`, borrowing
   the platform owner's `LinuxDrmDevice`. This keeps framebuffer ioctl
   ownership on the same session-backed DRM control boundary used by KMS.
4. The resulting framebuffer guard, including its GBM backing allocation,
   is transferred into Display's existing generation-scoped guard registry
   or the prepared-resource package. The outer platform owner must outlive
   every such guard; Rust's borrow lifetime enforces this relationship.
5. The guard is destroyed only after confirmed scanout detach and completion
   boundaries. Only then may its backing allocation be released and the
   GBM manager/device generation be removed.

The GBM crate's buffer objects retain a strong reference to their underlying
GBM device, so the allocation itself does not depend on a borrowed reference
to the manager. The framebuffer guard still borrows the DRM control device
used to register and destroy the kernel framebuffer. This is why the
`LinuxDrmDevice` and `GbmDeviceManager` belong to an outer platform owner,
not as mutually borrowing fields inside `DisplayDeviceRuntime`.

The existing `GbmDeviceManager` now exposes two allocation paths in
`aurea-kms/src/memory/gbm.rs`:

- `allocate_buffer_object` validates non-zero dimensions and GBM format/usage
  support before creating an implicit-layout buffer.
- `allocate_buffer_object_with_modifiers` validates dimensions and
  format/usage, intersects the supplied modifier candidates with GBM's
  per-format modifier-plane support, rejects an empty intersection, and uses
  the explicit-modifier allocation API.

Both paths require an already registered device identity and preserve the
caller-supplied format and usage policy. Allocation errors are reported by
`GbmDeviceManagerError`; no fallback format or implicit modifier is invented.
The APIs return GBM backing objects only: they do not register a DRM
framebuffer, mutate Display state or start presentation.

Renderer imports and the concrete prepared-output aggregate remain later,
separate steps. The platform owner must still keep the session-backed
`LinuxDrmDevice` alive longer than every framebuffer guard that borrows it.

## 16. GBM-to-framebuffer registration adapter

`aurea-kms/src/memory/scanout.rs` now provides
`KmsScanoutFramebufferAllocator`. It is a borrowing adapter over the existing
`GbmDeviceManager` and the session-backed `LinuxDrmDevice`; it owns neither
device and does not create another descriptor or GBM manager.

Construction checks that the supplied Aurea DRM identity matches the wrapped
session device. The adapter exposes two operations:

- `allocate_implicit`: allocate a GBM buffer with the caller-selected format
  and usage, then register it with DRM ADDFB2 without modifier metadata;
- `allocate_with_modifiers`: allocate from the caller-supplied modifier
  candidates, then register the resulting buffer with its actual modifier
  metadata.

Both operations return a `KmsPlanarFramebuffer` that owns the GBM
`BufferObject` and borrows the exact session-backed DRM control device used
for framebuffer registration and eventual destruction. If allocation fails,
no framebuffer exists. If registration fails, the unregistered GBM backing
object is released and no guard is returned. Once registration succeeds, the
guard must be transferred to the Display framebuffer registry or a prepared
transition package and retained until the confirmed scanout-retirement path.

The adapter does not select formats, usage flags, dimensions or modifier
candidates; those must come from the already validated output mode and KMS
plane capability intersection. It does not submit atomic requests, publish
outputs or import renderer resources.

The next boundary is the concrete prepared-output aggregate that binds the
target route, framebuffer ID and owning framebuffer guard into one resource
transferred to `DisplayPreparedResources`. That aggregate must retain the
device borrow and provide an explicit pre-submit rollback path.


## 17. Concrete prepared KMS framebuffer package

The concrete bridge between the existing KMS allocator and Display's generic
prepared-resource container is now represented by
`DisplayPreparedKmsFramebuffer` in
`aurea-display/src/transition_resources/kms_framebuffer.rs`.

The package owns exactly two related values:

- the AureaOS `DrmFramebufferId` captured from the registered kernel
  framebuffer handle;
- the `KmsOwnedGbmScanoutFramebuffer` guard returned by the owned allocation
  path. The guard owns the GBM `BufferObject` and a duplicate of the exact
  Session-admitted DRM descriptor used for ADDFB2 registration.

The kernel handle conversion uses drm-rs' documented
`From<framebuffer::Handle> for u32` implementation, then wraps that raw
kernel identifier with `DrmFramebufferId::new`. The conversion is explicit
at this boundary; Display's domain identifier remains distinct from the
backend handle type.

KMS exposes `KmsOwnedGbmScanoutFramebuffer` as an opaque public alias so
Display does not acquire a direct dependency on the GBM crate or leak
`BufferObject` through its public API. The owned guard has no borrow of
Desktop's DRM wrapper or the allocator. Its descriptor is duplicated from
the already admitted descriptor; it does not open a node or create a new
Session registration.

The package can be placed inside the existing generic
`DisplayPreparedOutputResource<DisplayPreparedKmsFramebuffer>` and
then validated/retained by `DisplayPreparedResources`. The guard's owned
descriptor removes the self-referential lifetime constraint from the Desktop
composition owner while Session remains the authority for the original
registration.

For pre-submit rollback, the resource owner consumes the package through
`into_parts`, keeps the framebuffer identity for transition accounting, and
calls the guard's `try_destroy`. A successful destroy releases the GBM
backing allocation. A failed destroy returns a `KmsFramebufferDestroyError`
that still owns the original guard; the owner must retain that guard and
must not discard it. Ordinary Drop remains only the final fail-safe path.

This step deliberately does not publish an output, insert a guard into the
active-output framebuffer registry, submit an atomic request, or claim a
scanout reference. The package remains owned by the prepared transition until
the later publication/promotion boundary. Transfer into the active framebuffer
registry must occur only after the corresponding output ID and generation
are active, because registry insertion rejects unpublished output identities.

The next implementation boundary is the serialized promotion/rollback manager:
it must consume the complete prepared set, preserve all guards on partial
promotion failure, and transfer ownership only after the full output
publication preconditions are satisfied. No atomic submission or hardware
presentation is enabled by this package alone.


## 18. Atomic framebuffer guard promotion boundary

The Display framebuffer registry now exposes `insert_batch`. It accepts a
complete batch of (logical output, output generation, DRM framebuffer ID,
guard) entries and validates the whole batch before inserting any record.

Prevalidation checks, for every entry:

- the logical output already exists in the active Display output registry;
- the exact output generation matches;
- the output belongs to the expected DRM device;
- the framebuffer key is not already registered;
- no two entries in the incoming batch reuse the same device/framebuffer key.

Only after every entry passes does the registry transfer all guards into its
strong ownership map. A validation error returns every original guard to the
caller and leaves the registry unchanged. The per-device
`DisplayDeviceRuntime::register_framebuffer_guards_batch` additionally
rejects inactive devices and preserves the same all-guards-returned contract.

This is the atomic ownership-transfer primitive, not yet the complete
transition promotion manager. The caller must first establish the correct
active output IDs and generations through the confirmed publication path.
In particular, a prepared addition cannot be inserted while its output is
still unpublished, and a reconfiguration cannot be associated with the old
generation merely because its logical output ID is unchanged.

The next manager must stage the full route-to-output mapping, validate all
target output identities/generations and framebuffer IDs, and then invoke
this batch operation as one owner-thread action. It must retain the returned
guards on any rejection and must not mix old and new generations. KMS
submission, publication and retirement sequencing remain separate phases;
this primitive does not authorize hardware presentation.


## 19. Atomic KMS generation registration for new outputs

`KmsGenerationAuthority::register_outputs_batch` adds an all-or-nothing
registration primitive for a set of previously inactive logical output IDs.
It first validates that the device generation is active, that every ID is
unique within the batch and absent from the active map, and that every
per-output generation can advance without overflow. Only after the complete
batch passes validation does it update generation history and active-output
state.

The API returns the assigned generation records in input order. Empty batches
are valid no-ops. Duplicate IDs in the request, already-active IDs, inactive
devices and generation exhaustion fail before any state is changed.

This primitive is deliberately narrower than transition promotion:
- it does not allocate Display output IDs or publish DisplayOutput records;
- it does not register KMS presentation outputs or submit atomic requests;
- it does not replace an already-active logical output incarnation;
- it does not provide rollback after a later subsystem rejects publication.

In particular, a reconfiguration that must keep the old scanout alive cannot
reuse this API: the current authority permits only one active generation for
a logical output ID. The future promotion protocol must model the old and new
incarnations without prematurely retiring the old one, or use a distinct
logical incarnation with an explicit identity relationship. No caller may
work around this restriction by mutating generation maps directly.

Security properties: all caller-supplied IDs are treated as untrusted input;
duplicate and stale identities fail closed; overflow is checked; no partial
batch is visible; and no hardware handles, serial numbers or connector paths
are included in errors. The operation must remain serialized by the existing
Display/KMS owner thread.


## 20. Atomic Display output-registry publication

`DisplayOutputRegistry::register_batch` now stages logical output IDs using a
private copy of the monotonic ID allocator, then asks the owning
`KmsGenerationAuthority::register_outputs_batch` to validate and commit the
complete ID/CRTC generation set. Only after that succeeds does Display publish
the corresponding output records and commit its staged ID allocator.

The batch is explicitly scoped to one `DrmDeviceIdentity`, because each
`DisplayDeviceRuntime` owns one generation authority. A registration for a
different device is rejected. Existing connector assignments and duplicate
(device, connector) pairs within the batch are rejected before generation
state changes. Clone group zero remains invalid. Generation exhaustion and
inactive-device errors are delegated to the authority, which guarantees
all-or-nothing mutation.

The API returns output records in input order. Empty batches are valid no-ops.
No serial number, connector path or raw identity evidence is included in
failure messages.

This is atomic publication across the Display logical-output registry and its
owning KMS generation authority only. It does not register KMS presentation
outputs in `KmsManager`, submit a modeset, attach framebuffer guards or
promote prepared resources. Those are separate ownership boundaries. A caller
must not treat this operation alone as a completed display transition; the
next step is an equally atomic KMS presentation-registration boundary or a
coordinator that can prove no fallible operation remains after publication.

The batch accepts only new logical IDs. It cannot replace an active output
generation or solve reconfiguration while the old scanout is still retained.
That requires a separate incarnation model; this API must not be used as a
shortcut for reconfiguration.


## 21. Atomic KMS presentation registration boundary

`KmsPresentationCoordinator::register_outputs_batch` and its
`KmsManager` facade now accept a complete set of
(output ID, output generation, CRTC) tuples. The coordinator first checks
duplicate IDs, already-registered presentation outputs, active generation
existence, exact generation equality and exact CRTC equality. Only after the
whole batch passes does it insert the presentation lifecycle records.

The non-mutating `validate_outputs_batch` method exposes the same preflight
checks without changing KMS presentation state. Both operations are confined
to the serialized owner thread. Empty batches are valid no-ops; no initial
framebuffer is assumed or fabricated.

This closes the KMS-local partial-registration gap, but it does not yet make
the cross-owner Display + generation-authority + KMS operation atomic. Display
currently allocates logical IDs and commits generation records inside its
registry operation, so KMS preflight cannot safely be performed against the
future IDs until Display exposes a staged registration transaction. Do not
call the two batch APIs sequentially and describe the result as one atomic
cross-service commit. The next integration step must stage IDs and generation
tuples first, preflight KMS against that exact staged batch, and then perform
a no-fail serialized commit across the three owners, or introduce a rollback
record that retains every prior state.


## 22. Staged Display output registration

`DisplayOutputRegistry::prepare_batch` now validates the complete connector
set and allocates logical output IDs against a private allocator copy. It
returns an unpublished `DisplayPreparedOutputBatch`; preparation does not
mutate the registry, consume public IDs or register KMS generations.

`commit_prepared_batch` accepts that staged value only while the registry
revision still matches the revision captured during preparation. It then
uses the generation authority's atomic batch registration and publishes the
prepared output records. A stale prepared batch is rejected before generation
state changes. Successful registration and retirement advance the registry
revision, invalidating outstanding preparations.

This is the Display-side staging primitive, not yet the complete
three-owner transaction. The caller must still preflight KMS presentation
ownership before committing generations, then register KMS and publish Display
in a coordinated owner-thread operation. Until that orchestration exists,
callers must not treat separate Display and KMS batch calls as one atomic
operation.


## 23. Coordinated registration across Display and KMS owners

`DisplayDeviceRuntime::register_outputs_batch` is the serialized orchestration
entry point for new outputs on one active DRM device. It prepares logical IDs
in Display without publishing them, checks the prepared registry revision,
and asks KMS to preflight the exact staged (ID, CRTC) identities before any
generation state changes.

The runtime then commits the generation batch, derives the exact generation
tuples returned by the authority, registers those tuples in KMS presentation,
and publishes the prepared Display records last. Thus no output becomes
visible in the shared Display registry before both generation authority and
KMS presentation own its matching incarnation.

KMS presentation registration validates the whole tuple batch before
inserting any record. If that registration rejects the batch, the runtime
retires the just-created generation records; the staged Display allocator and
registry remain unchanged. If final Display publication rejects a stale or
inconsistent prepared batch, KMS exposes a guarded rollback that removes only
the just-created outputs while they have no pending token, current framebuffer
or disconnected lifecycle; generation records are then retired. Rollback
failures are surfaced explicitly and are never silently ignored.

This transaction is confined to the serialized Display owner thread. It
registers logical output and presentation ownership only; it does not enable
hardware scanout, allocate framebuffers, submit atomic requests or publish a
new display mode. Those operations remain later lifecycle stages.


## 24. Discovery/topology to transactional output registration

`DisplayTopologyInput::registrations_for_device` converts only the `new_outputs` selected by a reconciled topology plan into unpublished `DisplayOutputRegistration` values for one DRM device. Each result must be backed by the exact connector observation retained in the topology input, including physical identity evidence, and by exactly one validated KMS route. The route's CRTC must match the observation's assigned CRTC; encoder, mode and clone-group metadata are copied from the validated route rather than inferred or reconstructed by the caller.

`DisplayDeviceRuntime::register_topology_outputs_batch` is the per-device entry point. It derives that registration batch and delegates to the existing cross-owner transaction in `register_outputs_batch`. This preserves the single-device generation authority boundary while the shared Display output registry continues to span devices.

Missing identity evidence, missing or duplicate routes, route/observation mismatches and observations not present in the topology input fail before publication. A device with no new outputs produces an empty no-op batch. Retained outputs, unresolved connectors and missing-output retirement candidates are deliberately not converted into registrations.

This integration ends at logical output and KMS presentation registration. It performs no modeset, framebuffer allocation, atomic submission, scanout activation or retirement. Those remain distinct, later lifecycle phases.


## 25. Concrete GBM/KMS resources enter the transition slot

`DisplayPreparedResources::from_kms_framebuffers` binds already allocated and DRM-registered `DisplayPreparedKmsFramebuffer` guards to the exact addition/reconfiguration routes in one device-scoped transition plan. It reuses the existing complete-set validator: every planned route must have exactly one resource, no unplanned route is accepted, and the complete route metadata (device, connector, encoder, CRTC, mode and clone group) must match.

`DisplayDeviceRuntime::mark_transition_kms_framebuffers_prepared` is the per-device ownership-transfer boundary. It constructs the validated bundle and delegates to the transition slot's existing identity/plan validation. The slot owns the GBM allocation and registered framebuffer guard after successful admission. The allocator remains the existing KMS `KmsScanoutFramebufferAllocator`; this layer does not create a second GBM manager or expose GBM implementation details outside the KMS adapter.

This operation is preparation only. It does not submit an atomic request, attach the framebuffer to an active CRTC, publish a route, or retire the old scanout. Renderer imports/leases are still opaque future resource-package members and are not claimed to be integrated by this framebuffer-only adapter. An unsubmitted transition may be aborted through the existing transition-slot path; resource destruction remains subject to the concrete guard's explicit destruction/ownership contract.


## 26. Owned DRM descriptor in prepared framebuffer guards

`LinuxDrmDevice::try_clone_owned` duplicates only the descriptor already
supplied by Aurea Session and preserves its verified `DrmDeviceIdentity`.
It does not open a device node or create another libseat registration.

`KmsScanoutFramebufferAllocator::allocate_owned_implicit` and
`allocate_owned_with_modifiers` use that duplicate to create a
`KmsOwnedGbmScanoutFramebuffer`. The guard owns three inseparable resources:
the DRM descriptor duplicate, the kernel framebuffer registration and the GBM
backing allocation. Its explicit `try_destroy` removes the kernel framebuffer
before returning the allocation; if removal fails, the returned error retains
the entire guard, including its descriptor. Drop remains a fail-safe: if the
kernel refuses removal, the backing allocation is intentionally leaked rather
than made reusable while scanout safety is unknown.

The Display prepared-framebuffer package now stores this owned guard and has
no lifetime parameter. The existing transition slot and prepared-resource
validation remain unchanged. The older borrowing allocator and guard remain
available for scoped operations, but they are not the ownership path for
resources retained by Display transitions.

This change removes the self-referential ownership hazard; it does not yet
activate scanout, choose formats/modifiers, import renderer resources or
provide a complete output-transition executor. The original Session token
must remain active until all owned duplicates and GBM consumers have been
released.


## 27. Exact plane/GBM format and modifier compatibility

The DRM capability scan already supplies each plane's legacy GETPLANE formats
and exact IN_FORMATS pairs. `GbmDeviceManager::scanout_compatibility` now
intersects those declarations with GBM's support for the requested format and
usage flags, for the selected plane and CRTC resource index.

The operation rejects a request without GBM's SCANOUT usage flag, rejects an
invalid fourcc and rejects a plane whose possible-CRTC mask does not include
the supplied CRTC index. It reports implicit layout separately from explicit
modifiers. Explicit modifiers must be present as exact plane pairs and pass
GBM's format/modifier allocation capability query. The legacy format list is
never used to approve explicit modifiers.

The result is intentionally data-only. Display/KMS routing still owns plane
selection and reservation; the allocation caller chooses whether to use the
implicit path or one of the returned explicit modifiers. Empty explicit
support is not permission to fall back to implicit layout. No buffer is
allocated and no scanout state is submitted by this compatibility query.


## 28. Compatibility-bound owned framebuffer preparation

The KMS scanout allocator now accepts a previously computed
`GbmScanoutCompatibility` and an explicit `KmsScanoutLayout` choice.
Implicit allocation is accepted only when the compatibility result explicitly
marks the legacy layout as supported. Modifier allocation is accepted only
for a modifier in that result's exact KMS/GBM intersection. There is no
implicit fallback when an explicit choice is unavailable.

Each compatibility result carries the DRM device identity that produced it.
The allocator rejects a result from another DRM device before allocating,
preventing a plane capability snapshot from one GPU being reused against a
different GBM device. SCANOUT usage remains mandatory.

The resulting owned framebuffer retains its own duplicate of the
Session-admitted DRM descriptor and the GBM allocation. The Display prepared
framebuffer package now also retains the selected DRM plane identity alongside
the framebuffer handle and ownership guard, so later transition/atomic
preparation does not have to infer which plane was selected.

This is still preparation only: no plane reservation, atomic property write,
modeset, page-flip submission or scanout activation is performed. The caller
must create the prepared Display resource from the exact candidate/layout
pair it selected. No build, test, CI, ISO or hardware validation was run.


## 29. Prepared scanout identity at atomic request construction

The KMS atomic modeset builder now exposes a prepared-resource variant that
receives the selected `DrmPlaneId` and registered `DrmFramebufferId` alongside
the current typed DRM handles. Before producing any property writes, it
compares both kernel object IDs with the identities captured by the prepared
Display framebuffer package. A mismatch is rejected before request creation.

This makes the selected plane/framebuffer pairing explicit at the boundary
between Display preparation and KMS atomic construction. The existing generic
modeset builder remains available for lower-level callers, while transition
code should use the prepared variant whenever it consumes a
`DisplayPreparedKmsFramebuffer`.

The helper only constructs canonical property writes. It does not resolve
property catalogs, create or own a mode blob, run TEST_ONLY, submit an atomic
commit, reserve the plane, or declare the route active. Those remain separate
lifecycle steps and must retain the mode blob and framebuffer guard through
the relevant kernel completion.


## 30. Complete prepared-route validation

The prepared modeset builder now validates the complete route identity before
producing atomic writes: connector ID, CRTC ID, plane ID, framebuffer ID and
display mode must all match the immutable Display target route and prepared
framebuffer package. Each mismatch has a distinct build error. This prevents
mixing individually valid resources from different route plans or generations
at the request-construction boundary.

The check remains a pre-submission invariant only. It does not replace
generation validation at submission/event time, kernel TEST_ONLY validation,
kernel revalidation at commit, or exact token correlation on page-flip
completion. The old active route and its framebuffer remain owned until the
new route is confirmed and the retirement protocol completes.


## 31. Single-output scanout binding at KMS submission

A validated atomic request is now checked again at the presentation boundary
before any framebuffer lifecycle reservation or page-flip token registration.
The caller supplies the selected plane identity, the exact `FB_ID` property
handle resolved from that plane's current property catalog, and the framebuffer
ID retained by the prepared Display resource.

`ValidatedAtomicRequest::validate_single_scanout_binding` requires exactly
one write for that `FB_ID` property across the request and verifies that the
write targets the supplied plane and carries the supplied framebuffer ID.
This deliberately rejects requests that attempt to update multiple scanout
planes through the single-output `submit_frame` path: one page-flip token and
one output lifecycle reservation cannot represent a multi-output atomic
transition safely.

`KmsManager::submit_frame` and the presentation coordinator now require the
plane and property identity explicitly. A binding mismatch is rejected before
the output lifecycle is mutated, a token is allocated, or a kernel ioctl is
issued. Kernel `TEST_ONLY` validation and commit-time kernel revalidation
remain separate requirements; this check proves only the correspondence
between the one tracked framebuffer and the exact canonical `FB_ID` write.

This closes the single-output framebuffer/request identity gap. It does not
yet implement a device-wide multi-output atomic transition executor,
publication/promotion orchestration, scanout disable sequencing, or complete
old-resource retirement. No build, test, CI, ISO or hardware validation was
performed.


## 32. Multi-CRTC completion router foundation

The KMS events domain now contains a separate
`KmsMultiCrtcPageFlipRouter`. It accepts one shared submission token with a
complete per-CRTC set of output-generation records, validates the whole set
before admission, and retains the transaction until every expected CRTC has
reported its exact-token page-flip event. It rejects unexpected and repeated
CRTC events and leaves the transaction retained when an event is missing.

This primitive does not yet execute a Display transition. In particular, it
does not derive the expected CRTC set from the canonical atomic request,
reserve all output framebuffer lifecycles, submit a multi-output ioctl, or
drive the transition slot's Submitted/Confirmed/Published states. The
single-output `submit_frame` API remains unchanged and must not be used as a
multi-output substitute.

Cancellation is available only after the caller has established permanent
event-stream teardown. Returned submissions remain recovery records; the
router itself does not authorize framebuffer destruction or old-route
retirement. No tests were added or run, and no build, CI, ISO or hardware
validation was performed.

## 33. Canonical atomic write-set composition for route batches

The KMS atomic request domain now exposes `merge_atomic_property_writes` for combining the per-route write groups produced by the existing prepared modeset builder. It sorts the combined writes by object/property identity, coalesces repeated writes only when object, property and value are identical, and rejects conflicting values for the same object property. This supports explicit clone members which legitimately repeat the same shared CRTC MODE_ID/ACTIVE state without weakening the canonical request's duplicate property invariant.

The merged writes still pass through `build_atomic_request`, which retains its strict duplicate rejection and canonical representation. The merger does not infer route membership, choose CRTC event targets, or submit a commit. Callers must supply the complete route groups for one DRM device and preserve the plan's device/generation boundary.

This is a write-set composition primitive, not a multi-output executor. It does not yet reserve all framebuffer lifecycles, validate the full expected CRTC event set against before/after topology, or submit and publish a device-wide transition. No tests were added or run, and no build, CI, ISO or hardware validation was performed.

## 34. Device-scoped route impact set

`DisplayRouteTransitionPlan::affected_crtcs_for_device` now derives a sorted, unique CRTC impact set from the immutable route diff and the currently published output registry. Additions contribute their target CRTC; removals contribute the old published CRTC; reconfigurations contribute both old and target CRTCs when they belong to the requested DRM device. Multiple logical routes sharing a CRTC collapse to one kernel CRTC identity, preserving explicit clone-group semantics.

This result describes topology impact only. It is deliberately not named or documented as an expected page-flip event set: connector routing changes, CRTC state changes and kernel event eligibility are separate facts. The later atomic preparation boundary must compare actual canonical writes and the device's before/after scanout state before reserving exact event membership. Missing old output records fail the derivation rather than silently dropping a CRTC.

## 35. Clone-group lifecycle boundary for multi-CRTC presentation

The Display route planner permits multiple connector routes to share one CRTC only when they belong to the same explicit clone group and agree on the target mode. Its device-scoped CRTC impact set intentionally deduplicates those routes because the kernel event identity is the physical CRTC, not the connector.

The KMS multi-CRTC presentation batch currently admits one logical output lifecycle per physical CRTC. This is safe only for a route set in which each submitted CRTC has one lifecycle owner. It must not be populated by blindly mapping every connector in a clone group to a separate KmsFrameBatchEntry: that would create duplicate CRTC reservations, which the router correctly rejects, or encourage unsafe event fan-out.

A complete Display transition executor must first define the logical ownership model for clone groups: which output lifecycle owns the shared scanout framebuffer, how the other connector identities reference that shared presentation state, and how publication/removal of individual clone members affects the shared CRTC. Until that contract exists, clone-group transitions remain outside the supported multi-CRTC batch path. No connector may independently retire a framebuffer still scanned out by another member of the same clone group.

The route impact set remains topology information, not an event eligibility oracle. The executor must derive event membership from the exact canonical atomic write set and the relevant before/after CRTC and plane state, then correlate each expected physical CRTC with one lifecycle owner. This is a prerequisite to binding the Display transition slot and prepared framebuffer guards to the KMS batch token.


## 36. Connector identity versus presentation ownership

The clone-group boundary requires two distinct identities. A connector-backed
Display output identifies a physical monitor connection and remains the unit
of connector discovery, monitor identity evidence, route reconciliation and
user-visible output configuration. A presentation target identifies the one
scanout lifecycle associated with a physical CRTC for one active device
generation. These identities must not be aliases of one another.

For an ordinary route, one connector output maps to one presentation target.
For a clone route, every member connector maps to the same presentation
target. The target, not each connector member, owns the current scanout
framebuffer, pending submission sequence, accepted page-flip token and
retirement authority. A kernel page-flip event for the shared CRTC advances
that target exactly once; it must never be fanned out into independent
connector lifecycles.

The presentation target identity must be opaque and generation-scoped. It
must not be derived from a connector ID, a reusable CRTC number or the
user-supplied clone-group label alone. Those values are route attributes, not
proof that two resources belong to the same active device incarnation. The
target is created only after the device generation and complete route set have
been validated, and it becomes invalid when that presentation lifecycle is
fully retired.

Removing or reconfiguring one clone member does not detach shared scanout
while another member still references the target. Removing the final member
may retire the target only after the normal atomic detach, event resolution,
framebuffer registration destruction and backing-allocation release protocol
has completed. If the connector currently used as the representative member
is removed while others remain, the target identity and scanout ownership
remain unchanged; ownership must not be transferred by manufacturing a new
per-connector lifecycle.

The registry therefore needs an explicit, validated relation from connector
outputs to presentation targets, plus a reverse membership view. That
relation is committed transactionally with the topology transition. KMS
generation validation, frame-batch reservation, event routing and framebuffer
retirement must consume the presentation-target identity; connector identity
continues to serve topology and physical-monitor policy. The transition
executor must derive exactly one event-eligible target for each expected
physical CRTC from the canonical atomic write set and before/after scanout
state.

This section defines the ownership contract, not a new public API or an
implementation claim. Until the relation and target lifecycle are integrated
through Display and KMS, multi-connector clone presentation remains rejected.


## 37. Display connector-to-presentation-target registry foundation

`DisplayOutput` now carries a `KmsPresentationTargetId` and the exact active presentation-target generation independently from its connector-backed `DisplayOutputId`. The shared Display output registry allocates target identities from a separate monotonic namespace. A prepared output batch stages both allocators; publication commits them only after the output and target generation sets have been admitted.

Within one validated per-device registration batch, connector registrations assigned to the same physical CRTC receive the same staged presentation-target identity. The prepared target-generation input is deduplicated by target and carries the physical CRTC. KMS generation authority activates that complete target set atomically, rejects duplicate target identities and duplicate active CRTC ownership, and blocks device deactivation while a target remains active.

The registry exposes reverse membership lookup from a presentation target to its connector outputs. Retiring a connector retires its target generation only when it is the final registered member; removing one member does not retire a target still referenced by another. Target-generation validation precedes connector retirement, and batch publication/rollback retains exact generation identity.

This is the Display identity and registry layer only. The existing registration path still rejects clone groups with multiple members because KMS frame submission, pending-event correlation, framebuffer ownership and retirement still use connector-backed output IDs. Those paths have not yet migrated to presentation-target IDs. The new mapping must not be interpreted as enabling clone presentation or as an end-to-end KMS integration. No build, test, CI, ISO or hardware validation was performed.

## 13. Unique ownership of prepared resources

The prepared-resource containers and transition record no longer require
Clone, PartialEq or Eq on their concrete resource payload. A prepared
resource is owned by one route entry and transferred into the per-device
transition slot; it is not duplicated to satisfy a container trait bound.

This is required for kernel objects with unique destruction ownership, such
as KmsModeBlob. The KMS mode-blob guard also exposes diagnostic formatting
without implementing cloning or value equality.

This change establishes only the ownership-container contract. It does not
yet make mode blobs part of the prepared route payload, retain the previous
active mode blob, submit a modeset, or authorize destruction of a superseded
blob. The active-mode owner and the confirmed replacement/retirement boundary
remain explicit implementation work.


## 14. Owned descriptor lifetime for mode-blob resources

The KMS mode-blob guard now owns a duplicate of the exact Session-admitted
DRM descriptor instead of borrowing `LinuxDrmDevice`. Creation first clones
the already validated descriptor through `LinuxDrmDevice::try_clone_owned`
and creates the property blob through that clone. The guard therefore has a
stable, independently movable Rust lifetime and can be stored inside the
existing non-clonable prepared-resource payload or a per-device active-resource
owner without making `DisplayDeviceRuntime` borrow an external device.

This descriptor clone is only a kernel-resource lifetime mechanism. It does
not open a device node, replace Aurea Session's authoritative registration,
or authorize closing the Session device while Display/KMS resources remain.
The mode blob continues to carry the verified device identity and the caller's
non-zero device generation. A consumer must compare both against the active
transition identity before admitting the resource.

This removes the Rust lifetime obstacle; it does not yet integrate the blob
into prepared route resources, maintain the currently published mode owner,
or establish confirmed replacement/retirement. The previous active blob must
remain owned until the atomic modeset is confirmed and the kernel no longer
references its ID through any CRTC `MODE_ID`. Explicit destruction must use
`try_destroy`; on failure the returned guard must remain retained in an
unresolved owner and block device teardown. No build, test, CI, ISO or
hardware validation was performed.


## 15. Prepared KMS route resource composition

Display now has a dedicated `DisplayPreparedKmsRouteResources` payload
that owns the replacement framebuffer guard and its KMS mode-blob guard as
separate resources for one target route. It deliberately does not merge their
destruction semantics: framebuffer registration/removal and CRTC mode-blob
lifetime remain distinct kernel ownership obligations.

Construction binds the route device and the mode blob's verified device
identity and generation to the immutable `DisplayTransitionIdentity`.
A rejected binding returns both guards to the caller unchanged. The payload
is non-clonable and can be stored in the existing generic
`DisplayPreparedResources` transition container; no parallel route registry
or additional device manager is introduced.

This is preparation ownership only. The runtime has not yet gained an
active-mode owner, a promotion operation at Confirmed/Published, or a
retirement path that proves no CRTC `MODE_ID` references the old blob.
Until those are implemented, callers must not treat a prepared mode blob as
the currently active mode and must not destroy a previous blob based only on
transition state. No build, test, CI, ISO or hardware validation was performed.


## 16. Per-device active CRTC mode ownership

`DisplayDeviceRuntime` now owns one `DisplayActiveModeOwner`, keyed by
physical CRTC rather than connector or output ID. This is intentionally a
resource owner, not a second topology/route registry. Each entry retains the
mode blob and its device generation. Read-only inspection is available from
the runtime.

Promotion is accepted only for the exact transition identity while its slot
is in `Published`. The new blob must match both device identity and device
generation. Replacing an entry returns the previous active-mode owner intact;
it is not dropped or implicitly destroyed. The caller must retain that owner
until the corresponding kernel state proves the old `MODE_ID` is no longer
referenced, then call explicit blob destruction and retain the guard if that
operation fails.

A separate detach retirement operation removes an owner only after the caller
has established confirmed CRTC detach. It returns the complete owner so
explicit destruction remains observable. Device `begin_close` now refuses
to proceed while any active mode owner remains. This prevents a normal
Display teardown from silently abandoning a still-published mode blob.

This is the ownership and teardown gate, not a complete modeset executor.
Prepared route resources are not yet automatically promoted; the caller must
transfer the blob at the Published boundary. The detach API relies on its
caller to supply genuine confirmed-detach evidence from the KMS disable path;
it does not independently query kernel state. No build, test, CI, ISO or
hardware validation was performed.


## 17. Published transition mode-blob promotion path

The prepared KMS route resource now supports transferring its mode blob
independently while retaining its framebuffer guard in the prepared-resource
bundle. The transition resource set locates the exact full route identity and
rejects a second transfer. This preserves the distinct framebuffer and
mode-blob retirement obligations.

For runtimes whose transition payload is
`DisplayPreparedKmsRouteResources`, `promote_prepared_route_mode` now
connects that transfer to the per-device active-mode owner. It accepts only
the exact active transition identity in `Published`, takes the blob for the
requested route, and promotes it under that route's physical CRTC. The
previous active mode owner is returned intact. If validation fails before
transfer, no resource is removed; if owner admission fails after transfer,
the error returns the blob so it remains recoverable. The framebuffer stays
inside the transition record.

This is an explicit per-route promotion primitive, not an automatic
device-wide transaction executor. A multi-CRTC transition must promote every
affected route only after the whole atomic operation is confirmed and the
complete output snapshot is published; callers must not publish partial
state. Old mode blobs returned by promotion remain owned by the caller until
kernel state proves their IDs are no longer referenced. No build, test, CI,
ISO or hardware validation was performed.


## 18. Superseded mode-blob retirement ownership

The per-device active-mode owner now retains superseded CRTC mode blobs in a private retirement queue. Replacing a confirmed active mode no longer returns the previous guard to an arbitrary caller. The old owner remains alive under Display ownership until explicit retirement succeeds.

`retire_pending_mode_blobs` attempts explicit `KmsModeBlob::try_destroy` for queued entries. If the kernel destroy operation fails, the guard is recovered from the destroy error and restored to the same per-device queue; the returned `DisplayModeRetirementError` reports the failure and the remaining/retired counts without taking ownership away from Display. `begin_close` treats both active modes and queued retirement entries as owned resources and therefore remains fail-closed.

This queue contains only superseded modes. A currently active mode still requires a confirmed physical CRTC detach before it can leave the active owner. This change does not yet mint typed detach evidence or authorize retiring the currently active mode. No build, test, CI, ISO or hardware validation was performed.


### Amendment to sections 16–18

The active-mode owner implementation now queues superseded entries internally; promotion no longer returns the previous owner to the caller. The earlier wording in sections 16 and 17 describing a returned previous owner is superseded by section 18. The public retirement operation is `DisplayDeviceRuntime::retire_pending_mode_blobs`; failed destruction restores the guard to the owner. The active-mode map remains keyed by physical CRTC, and currently active entries still require a separately evidenced detach before removal.


## 19. Typed evidence for active CRTC mode retirement

The Display scanout-disable result now carries a non-clonable `DisplayScanoutDetachEvidence`. It is minted only after the TEST_ONLY-validated blocking DRM atomic disable succeeds and KMS accepts the matching `disconnect_after_scanout_disabled` lifecycle transition. The evidence binds DRM identity and device generation, logical output ID and generation, presentation-target ID and generation, and the physical CRTC.

`take_detached_active_mode` no longer accepts caller-supplied generation and CRTC scalars. It consumes this evidence, verifies it against the retained Display detach record and the active mode owner's device identity/generation, then removes the active CRTC mode owner. A caller cannot construct or clone the proof through the public API. If the proof is dropped, the active mode remains owned and normal device close stays blocked.

Before issuing the disable, Display now rejects any other registered output on the same physical CRTC, not only members bearing the same clone-group label. This prevents a connector-local disable from detaching scanout still shared by another output. Clone presentation remains unsupported.

The evidence authorizes removal from the active-mode map; the returned mode owner must still undergo explicit `try_destroy`. A failed destroy retains its mode-blob guard through the existing explicit error path. This change does not perform automatic destruction. No build, test, CI, ISO or hardware validation was performed.


## 20. Display-owned retirement of detached active mode blobs

The typed detach proof is now consumed by
`DisplayDeviceRuntime::retire_detached_active_mode`. The operation validates
the proof against the retained detached-output record, the active device
generation, and the active mode owner's exact DRM identity and CRTC. It then
performs `KmsModeBlob::try_destroy` inside the per-device mode owner; the
active mode guard is never transferred to an arbitrary caller.

If kernel blob destruction fails, the exact recovered guard is moved into
the existing per-device retirement queue. The detached output remains pending
and logical output-generation retirement is rejected until the queued destroy
has subsequently succeeded through `retire_pending_mode_blobs`. A successful
retry marks the corresponding detached output's mode-blob obligation complete.
The framebuffer guard destruction remains a separate obligation and must also
succeed before `complete_output_retirement` can retire the logical output.

The lifecycle is therefore gated by both independent kernel resources:
confirmed CRTC detach, explicit mode-blob destruction, explicit framebuffer
guard destruction, then logical output/target generation retirement. A failed
mode-blob destroy keeps the guard under Display ownership and keeps
`begin_close` blocked. The old API that returned a detached active mode
owner to the caller has been replaced by the Display-owned retirement
operation.

This change does not add a modeset executor or enable clone presentation.
No build, test, CI, ISO or hardware validation was performed.


## 21. Exact retry state for detached mode-blob retirement

A mode-retirement error now distinguishes validation failure from a failed
kernel destruction that has actually returned and retained the original
mode-blob guard. Only the latter sets the detached output's pending-retry
state. A validation error cannot be mistaken for a queued resource and a
later empty-queue retry cannot falsely mark that output's mode blob destroyed.

When the queued destroy retry succeeds, Display may mark the corresponding
detached mode-blob obligation complete. The output remains blocked from
logical retirement until that state and its independent framebuffer
destruction state are both complete. This preserves fail-closed behavior
without treating an unrelated or empty retirement queue as proof of resource
destruction.

The API and lifecycle described in section 20 remain authoritative; section
19's earlier `take_detached_active_mode` wording is historical and has been
superseded by `retire_detached_active_mode`. No build, test, CI, ISO or
hardware validation was performed.


## 22. Concrete Display-owned GBM/KMS framebuffer retirement

The Display transition-resource domain now provides
`DisplayDeviceRuntime<R, KmsOwnedGbmScanoutFramebuffer>::retire_detached_kms_framebuffers`.
This is the concrete retirement adapter for the owned GBM/KMS guard used by
the production scanout allocation path; callers no longer need to provide an
arbitrary destruction closure for this guard type.

The adapter delegates identity, target-generation, detached-output and
framebuffer-ID validation to the existing framebuffer registry. It invokes
the guard's explicit `try_destroy` operation. On success, the DRM framebuffer
registration is removed before the returned GBM backing allocation is dropped.
On failure, the exact guard and its owned descriptor are recovered from the
KMS destroy error and reinserted into the registry under the same device and
framebuffer key. The detached output remains pending and retryable.

This adapter does not infer scanout detachment, does not submit atomic
requests, and does not close GBM or Session. The typed Display detach boundary
must already have succeeded. It also does not yet assemble the device-wide
shutdown executor or renderer/client lease retirement. No build, test, CI,
ISO or hardware validation was performed.


## 23. Desktop owner binds the concrete framebuffer guard type

The Desktop `DisplayDeviceOwner` now instantiates its runtime through the
private `DesktopDisplayRuntime` alias:
`DisplayDeviceRuntime<(), KmsOwnedGbmScanoutFramebuffer>`. The framebuffer
registry therefore has the concrete guard type used by the native GBM/KMS
scanout allocator, rather than the generic unit placeholder.

This makes the explicit
`retire_detached_kms_framebuffers` adapter available on the actual
Desktop-owned runtime and prevents a later integration from silently using a
different guard type. The transition payload remains generic and is still
`()` here; this change does not claim that prepared-route publication or
framebuffer registration is wired into the compositor owner.

The owner still requires a separate fail-closed shutdown redesign: its current
Drop path releases GBM/DRM duplicates, and the worker's current unconditional
owner drop/Session close is not an acceptable resolution for unresolved
scanout ownership. This step deliberately does not weaken those lifecycle
checks or claim that shutdown is complete. No build, test, CI, ISO or hardware
validation was performed.


## 24. Detached mode-blob retry is scoped to its physical CRTC

A failed active-mode destroy moves the exact guard into the per-device
retirement queue. The detached output record remembers that its own mode
retirement started, but that flag alone is not proof that a later queue drain
destroyed its guard.

The retry path now checks the retirement queue by the detached record's CRTC.
It marks that output's mode blob destroyed only when no retained guard for that
same physical CRTC remains. A successful drain for one CRTC can therefore no
longer mark every other detached output with a prior failed retirement as
complete. This preserves the per-output gate in
`complete_output_retirement`.

This is a narrow retry-accounting correction; it does not change the required
physical detach evidence, framebuffer retirement, or output-generation order.
No build, test, CI, ISO or hardware validation was performed.


## 25. Desktop transition slot owns the prepared KMS route bundle

The concrete Desktop runtime now uses both resource parameters explicitly:
`DisplayDeviceRuntime<DisplayPreparedKmsRouteResources,
KmsOwnedGbmScanoutFramebuffer>`.

The transition slot's resource type is the complete prepared route bundle,
which binds the route, framebuffer guard and mode blob. The framebuffer
registry independently retains the concrete owned GBM/KMS guard type used
after scanout publication. This aligns the Desktop owner with the existing
`promote_prepared_route_mode` API, whose implementation is specialized for
`DisplayPreparedKmsRouteResources`; the previous unit transition-resource
placeholder could not use that path.

This is a type/ownership connection only. It does not claim that Desktop's
compositor loop now performs topology planning, allocation, atomic commit,
publication, framebuffer registration, scanout disable or output retirement.
Those orchestration steps remain explicit work. No build, test, CI, ISO or
hardware validation was performed.


## 26. Published route framebuffer transfer into the active registry

For the concrete Desktop runtime, a prepared route bundle now supports two
independent post-publication transfers:

- the mode blob can be promoted to the per-device active CRTC mode owner;
- the framebuffer guard can be moved into the active per-device framebuffer
  registry, keyed by the published output generation and framebuffer ID.

`register_published_route_framebuffer` requires the exact active transition
identity in `Published` and verifies that the published output matches the
route's device, connector, CRTC and generation. It then takes the exact
framebuffer guard from that route's prepared bundle and registers it under
the active output. If registry insertion rejects the guard, the implementation
restores it to the same prepared route bundle; the failed path does not treat
the framebuffer as released.

This establishes the ownership handoff boundary, not the atomic commit or
publication executor. The caller must invoke it only after the output is
actually published and must still retain the transition record until all
prepared resources have been accounted for. Framebuffer retirement remains
gated by confirmed physical scanout detach.

No build, test, CI, ISO or hardware validation was performed.


## 27. Published framebuffer handoff is batch-atomic

The concrete KMS route runtime now exposes
`register_published_route_framebuffers` for the complete prepared route set.
It requires the active transition identity and `Published` state, verifies
that every requested route resolves to one unique published output and
generation on this DRM device, and confirms that every matching prepared
bundle still owns its framebuffer guard.

Only after the full preflight does it extract guards. The existing framebuffer
registry batch insertion then validates all output generations and framebuffer
keys before mutating registry state. If insertion rejects the batch, every
guard is returned and restored to its corresponding prepared route bundle;
the successful path transfers all guards together. This avoids leaving a
partially registered set merely because a later route in the same transition
was invalid.

The single-route handoff remains available for deliberately incremental
callers, but a multi-route publication should use the batch boundary. This
still does not perform KMS atomic commit or publish the outputs itself; it
owns only the post-publication resource handoff. No build, test, CI, ISO or
hardware validation was performed.


## 28. Published mode-blob promotion is batch-atomic

The per-device active-mode owner accepts a complete set of
`(route, mode_blob)` entries through one batch operation. Before replacing
any active CRTC entry, it validates the device identity, device generation
and uniqueness of every physical CRTC. Only after the complete validation
passes are the new mode owners installed and superseded blobs moved to the
retirement queue.

Display's `promote_prepared_route_modes` requires the matching transition to
be `Published`, requires the route count to match the complete prepared
resource set, and preflights every exact route and mode-blob descriptor binding
before extracting any blob. If extraction or owner validation rejects the
batch, blobs are restored to their original route bundles. The error return
retains any blob that could not be restored; it is never silently discarded.

This is an ownership handoff only. It does not submit a modeset, confirm kernel
state, or make publication atomic by itself. It may be called only after the
existing publication/confirmation boundary has been satisfied. Framebuffer
guards remain independently owned by their prepared bundles or active
framebuffer registry. No build, test, CI, ISO or hardware validation was
performed.
