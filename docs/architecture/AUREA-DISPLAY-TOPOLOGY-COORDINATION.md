<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Display — Global topology coordination

**Status:** implementation boundary and ownership contract. This document does not claim that a production topology coordinator is already wired.

## 1. Purpose

Define the composition boundary that joins completed per-device discovery and KMS allocation into one global monitor topology, while preserving the existing per-device Display/KMS owners.

The global topology is not a DRM device manager. It does not open device nodes, own Session descriptors, allocate KMS routes, submit atomic requests, allocate framebuffers, or dispatch kernel events.

## 2. Ownership

### Global topology owner

Exactly one composition-owned global topology owner is responsible for:

- the single `DisplayOutputRegistry` shared across all managed DRM devices;
- resolving physical monitor identity across GPUs;
- preparing one immutable global `DisplayRouteTransitionPlan` from a complete topology input;
- deriving device-scoped plans from that immutable plan.

The first Desktop owner now exists in `composition/display/topology/manager.rs`. It owns the registry for the compositor worker lifetime and exposes narrow registry-borrow, global-plan preparation and per-device plan-scoping operations. It does not yet retain an in-flight plan revision or observation context; stale-plan orchestration remains a later integration step.

It must not own DRM descriptors, GBM devices, KMS managers, event-source registrations, mode blobs, framebuffer guards, or per-device transition slots.

### Per-device Display owner

Each admitted DRM device retains its own:

- `DisplayDeviceRuntime` and device generation authority;
- KMS manager and pending presentation state;
- per-device transition slot;
- framebuffer registry and active mode owner;
- concrete resource guards and retirement queues.

A per-device owner receives only the plan scoped to its exact `DrmDeviceIdentity`. It cannot independently reconcile physical identity against the global registry.

### Session and compositor

Session remains the sole authority for opening and closing DRM device registrations. The compositor worker remains the sole owner thread for the Calloop event loop and its source registrations. Neither responsibility moves into the topology owner.

## 3. Input and planning pipeline

The global pass consumes only complete, successful per-device results:

1. Session admits a DRM device and provides the descriptor to its per-device Display owner.
2. `discover_display_device` produces a read-only `DisplayDeviceDiscoverySnapshot`.
3. KMS routing policy produces a `DisplayDeviceKmsAllocation` for the same device identity and snapshot.
4. `DisplayTopologyInput::from_discovery_allocations` joins all completed snapshots and allocations.
5. `DisplayRouteTransitionPlan::prepare` reconciles the complete input against the one global `DisplayOutputRegistry`.
6. `for_device` derives one immutable plan per affected active device.
7. Each per-device transition slot admits its own scoped plan.

No global plan may be prepared from a partial set of active-device observations. A failed scan or allocation must not be interpreted as a disconnected monitor or a removal. `DisplayTopologyInput::from_discovery_allocations` therefore requires exactly one allocation result for every completed device snapshot, including an explicit empty allocation when that device has no routes. A missing allocation rejects the entire input before reconciliation.

## 4. Mode-selection integration prerequisite

A hardware-independent policy already exists in
`aurea-desktop-api::display::select_display_mode`. It supports manual exact
selection and automatic selection from a `DisplayDescriptor`'s supported
logical modes, and returns a refresh strategy. It is not yet the native
DRM-to-KMS selection pipeline.

The current boundaries are:

- KMS discovery converts kernel timings into `DrmDisplayMode` values and
  retains the connector's advertised list and current mode in enumeration
  order.
- `DrmDisplayMode` now optionally carries `DrmNativeModeTiming`, an owned,
  hardware-independent value containing every timing field exposed by the
  pinned `drm::control::Mode` accessors: pixel clock, active dimensions,
  sync starts/ends/totals, horizontal skew, vertical scan, driver-reported
  refresh, mode flags and mode-type flags.
- The logical desktop API `DisplayMode` still identifies a mode only by
  width, height and integer millihertz.
- The policy still does not carry a generation-bound reference to the exact
  native timing that KMS must apply.

The native timing payload is now preserved. `aurea-display` also contains
`DisplayNativeModeCatalog`, which builds the logical mode list in native
enumeration order and resolves a selected logical value only when exactly
one native record matches. It rejects records without native timing and
duplicate logical values instead of guessing. The catalog identity carries
device identity, device generation, connector identity and discovery
revision; the resolved `DisplayBoundNativeMode` retains that identity and
the snapshot-local index with the full native timing.

The KMS discovery calculation currently derives millihertz from pixel clock,
horizontal/vertical totals and INTERLACE/DBLSCAN/VSCAN factors, rounding to
the nearest millihertz. This is more precise than the obsolete audit note
about integer `vrefresh()`, but it is still a rounded representation rather
than an exact rational refresh value. See
`PROJECT-MAINTENANCE-AND-AUDIT.md` for the corrected audit boundary.

Do not place mode policy in the global identity registry, per-device event
callback, or renderer plane/modifier negotiation. Do not claim physical mode
application: the compositor output-configuration path has separately been
documented as model/protocol publication without a completed DRM/KMS modeset.

## 5. Native mode binding contract

The bridge from the existing logical selector to KMS must be snapshot-scoped,
not a second mode-selection policy.

### Required value flow

1. KMS discovery now retains each advertised mode's complete owned
   `DrmNativeModeTiming` value inside `DrmDisplayMode`, preserving the
   connector's original enumeration order. The timing payload contains all
   fields exposed by the pinned drm-rs `Mode` accessors.
2. `DisplayNativeModeCatalog` derives the logical `DisplayMode` list in
   native enumeration order and keeps each entry paired with its native
   timing. It does not reconstruct DRM timing from logical numbers.
3. `select_display_mode` continues to choose the logical mode using the
   existing manual/automatic policy.
4. `DisplayNativeModeCatalog::resolve` binds that logical result only if
   exactly one native entry matches. Duplicate logical values return an
   explicit ambiguity error; synthetic entries without native timing are
   rejected when building the catalog.
5. `DisplayBoundNativeMode` carries device identity, device generation,
   connector identity, discovery revision, snapshot-local index and complete
   native timing.
6. The KMS boundary has a dependency-neutral `DrmNativeModeSelection`
   contract in `aurea-drm`. `DisplayBoundNativeMode::kms_selection()` exports
   the exact snapshot-local index, logical dimensions/refresh, catalog identity
   and complete native timing without making KMS depend on `aurea-display`.
7. `aurea-kms::validate_native_mode_selection` checks device identity, active
   device generation, caller-supplied current discovery revision, connector
   presence/connected state, exact index membership and equality of all native
   timing plus logical values. A stale or changed selection is rejected.
8. `aurea-kms::create_validated_native_mode_blob` now performs that validation
   immediately before reconstructing `drm::control::Mode` from the exact native
   timing and creating the owned `KmsModeBlob` on the same admitted device.
   The descriptive mode name is zero-filled; all timing, refresh, flag and type
   fields are copied exactly. Blob ownership retains device identity and
   generation through the existing `KmsModeBlob` guard.
9. `DisplayDeviceRuntime::create_native_mode_blob` now exposes this operation
   through the active per-device owner. It checks the runtime is active, checks
   both the supplied DRM descriptor and discovery snapshot belong to that
   device, and supplies its own generation authority to KMS.

### Identity and lifetime rules

- A list index alone is not a persistent mode identity. It is valid only
  within the exact immutable discovery snapshot that produced it.
- A content fingerprint must include the complete native timing fields
  exposed by the pinned DRM binding, not only width/height/refresh or the
  rounded millihertz value.
- Identical duplicate records in one connector list must remain distinguishable
  by snapshot-local occurrence identity, or be rejected as ambiguous; silently
  collapsing them is forbidden.
- The native mode value is data, not a live kernel handle. The per-device KMS
  owner remains responsible for creating and owning the kernel mode blob.
- User settings may persist the logical preference, but must never persist a
  connector object ID, enumeration index, device generation or native mode
  token as a cross-session identity.
- A mode that is no longer advertised after hotplug or a fresh resource scan
  must fail resolution. Do not silently substitute the nearest timing for a
  manual request.

### Module ownership

The DRM inventory layer owns native timing identity and snapshot membership.
The display capability adapter owns logical-to-native correspondence.
The existing desktop API selector owns policy choice only.
The per-device KMS owner owns final validation and kernel mode-blob creation.
   Validation and guarded blob creation are implemented in KMS and exposed
   through `DisplayDeviceRuntime`. `DisplayPreparedKmsRouteResources::new_for_native_selection`
   now checks that the blob carries the exact same selection and that its
   connector, logical dimensions, rounded refresh and complete native timing
   match the target route. The existing generic constructor remains available
   for non-native/legacy resource paths and does not provide this provenance
   guarantee. Each completed `discover_display_device` pass now receives a non-zero, process-monotonic discovery revision stored in its immutable `DisplayDeviceDiscoverySnapshot`. `DisplayDeviceRuntime::create_native_mode_blob` reads that revision from the snapshot instead of accepting a separate integer, so KMS validates against the exact snapshot passed to the runtime. Revision exhaustion is reported rather than wrapping and reusing an identity. The complete
   mode-selection-to-atomic-request path is not yet wired.
A per-device factory, `DisplayDeviceRuntime::prepare_native_kms_route_resources`,
now composes the native path for one route: it checks that the bound logical/native
selection belongs to the supplied discovery snapshot, asks the runtime to create
the validated mode blob using that snapshot's revision, and binds the resulting
blob to the route through `new_for_native_selection`. Every failure returns the
framebuffer guard; if route binding fails after blob creation, it also returns
the blob guard. This factory is a preparation primitive only: no current Desktop
composition call site drives it yet, and it does not allocate the framebuffer
or select renderer import/lease resources.

The per-device composition owner now exposes `admit_topology_transition`. It accepts only a plan whose private device scope exactly matches that owner's `DrmDeviceIdentity`, then delegates admission to `DisplayDeviceRuntime::begin_transition`, which supplies its own active-generation authority and transition-slot serialization. Runtime-borrow conflicts, inactive-device rejection and slot errors remain typed through `DisplayTopologyAdmissionError`. This is admission only: the method does not prepare framebuffer/mode resources, submit an atomic request, confirm a page flip or publish output state. The per-device owner now exposes `prepare_native_route_resource` for one route of an admitted `Planned` transition. It verifies the owner/snapshot/route device, the bound mode's connector and discovery revision, the exact active transition identity/state, and membership of the route among that plan's additions or reconfigurations before delegating native mode-blob creation and provenance binding to the existing `DisplayDeviceRuntime::prepare_native_kms_route_resources`. The caller must supply an already allocated `DisplayPreparedKmsFramebuffer`; this boundary does not invent a renderer, plane choice or GBM allocation. Every preflight/native failure returns the framebuffer guard (and any mode blob produced after route-binding rejection) to the caller.

`install_native_transition_resources` accepts the completed `(route, DisplayPreparedKmsRouteResources)` set, reconstructs the immutable plan from the active slot, and uses `DisplayPreparedResources::new` to require exact one-to-one coverage of additions and reconfigurations. Only after that validation does it call `mark_transition_prepared`, advancing the slot from Planned to Prepared. The API intentionally separates per-route resource construction from whole-set installation: a partial set cannot mark the transition Prepared. It still does not submit an atomic request or claim that the hardware route is active. The renderer/GBM allocator that supplies framebuffer guards and the worker-level orchestration that gathers every route remain separate integration work.

The composition layer now also provides `admit_complete_device_plans`. Before mutating any slot it validates exact one-to-one coverage between the supplied active owners and scoped plans, rejecting duplicate owners/plans, missing owners and scope mismatches. It skips partitions containing only unchanged routes or unresolved observations, so a no-op device does not reserve a slot. Changed plans are admitted sequentially; if a later admission fails, earlier Planned records are aborted in reverse order through `abort_unsubmitted_transition`. The error retains the original admission failure and every rollback failure separately. This provides rollback for the pre-submit admission phase only: it is not a cross-device kernel transaction, and no plan is prepared or submitted until the caller starts later stages. If rollback itself fails, the affected slot remains owned and the error exposes that device rather than claiming global rollback succeeded.

`DisplayTopologyOwner::prepare_complete_device_plans` now composes the global plan from a complete observation batch and derives one immutable device-scoped partition for every active device captured by that batch. The returned `DisplayTopologyDevicePlans` retains the global diff and the `(DrmDeviceIdentity, scoped plan)` pairs together. This operation is still planning-only: it does not admit a transition slot, allocate framebuffer resources, create mode blobs, submit atomic requests or publish outputs. Those remain later per-device lifecycle stages.

The global topology owner transports immutable per-device plans but does not
choose modes or retain native kernel resources.

The pinned `drm = 0.14.1` public accessors have now been checked against the
crate documentation. A future fingerprint must include every field in
`DrmNativeModeTiming`; the snapshot-local occurrence identity is still
required to distinguish byte-for-byte identical duplicate entries. Do not
substitute a partial logical-mode fingerprint for that identity.

## 6. Transaction and publication boundary

Topology planning is read-only. It does not publish outputs and does not imply that a route is active.

For each device, the later transition pipeline remains:

`Planned -> Prepared -> Submitted -> Confirmed -> Published -> ResourcesCommitted -> Retiring -> Completed`

The output registry's existing batch registration and update operations remain the only publication boundary. Its revision is a stale-batch guard: it advances with checked arithmetic and reports exhaustion rather than wrapping and making an old prepared batch appear current. The published framebuffer/mode ownership transaction remains per-device and must complete before retirement. The global coordinator must not reproduce those resource-owner internals.

A multi-device topology update is not automatically one cross-device kernel transaction. The orchestrator must retain per-device outcomes and must not report global convergence while any affected device remains unresolved or has not reached its required publication boundary. Cross-device rollback semantics are a separate decision and must not be implied by the existence of a global plan.

## 7. Snapshot and stale-plan rules

- Every input set must contain one complete observation for every device considered active by the composition owner.
- Device identity is checked at every join; connector IDs are never treated as globally unique.
- Discovery snapshots and KMS allocation results must refer to the same device incarnation.
- A global plan is immutable once derived. It is not silently amended while per-device transitions are being admitted.
- A newer observation arriving while a plan is in flight is queued for a later reconciliation pass; it must not mutate the active plan.
- Physical identity ambiguity, missing EDID/path evidence, or missing CRTC assignment remains unresolved. It must not be converted into a guessed route or a removal.
- Removal is actionable only after a complete observation establishes absence and the affected device completes its own scanout disable and retirement sequence.

## 8. Modular implementation boundaries

Keep implementation split by responsibility:

- global topology owner: registry lifetime and global plan creation;
- snapshot assembly: complete per-device discovery/allocation collection;
- plan distribution: device scoping and stale-plan checks;
- per-device transition driver: preparation, submission, confirmation and publication;
- recovery/retirement: explicit resource ownership after failures.

Do not create a universal Display manager, a second device inventory, a second route allocator, or a monolithic topology file. Reuse the existing `aurea-display` contracts.

## 9. Current implementation status

The platform primitives listed in sections 3 and 4 already exist in `aurea-display`. Desktop now constructs one `DisplayTopologyOwner` at the compositor-worker boundary; that owner retains the single `DisplayOutputRegistry` independently of the primary per-device `DisplayDeviceOwner`. Its manager delegates planning to `DisplayRouteTransitionPlan::prepare` and scoping to `for_device`, rather than reimplementing reconciliation.

The worker still admits only the primary DRM device. The owner now also exposes `assemble_complete_input`, which joins discovery snapshots and KMS allocations only when the supplied active-device set matches the completed snapshots exactly. The platform adapter requires one allocation per snapshot, including an explicit empty allocation for a device with no assigned routes. Duplicate active identities, missing active snapshots and snapshots for inactive devices are rejected before planning.

Desktop now also has a per-device allocation adapter in `composition/display/topology/allocation.rs`. It accepts only `DisplayBoundNativeMode` choices already resolved from a device's exact discovery revision, checks connector membership and the complete native timing at the snapshot-local index, then builds route candidates and delegates encoder/CRTC allocation to `aurea-kms::allocate_connector_routes`. Missing policy choices for connected connectors, duplicate choices, stale revisions, wrong-device catalogs and native-timing mismatches reject the allocation. A connector whose routing enrichment is unavailable is left without a route so the topology planner can keep it explicitly unresolved.

The mode-selection adapter also preserves `DisplayModeSelection::refresh_strategy()` instead of discarding it after native-mode binding. `DisplayConnectorModeChoice` carries the selected `ActiveRefreshStrategy`, and both `PreparedTopologyObservation` and the complete global batch retain those choices alongside capability facts and KMS allocations. This records the policy decision for later transition orchestration; it does not claim that a variable-refresh hardware path has been activated or that a fixed/variable strategy has been applied by KMS.

The per-device observation now runs this projection against the same discovery snapshot before mode selection and route allocation. `PreparedTopologyObservation` carries the native discovery snapshot, KMS allocation and projected connector capability records together. The global collector retains the capability records in `DisplayTopologyObservationBatch` alongside the complete `DisplayTopologyInput`, so a later settings/policy provider can consume exactly the observations from which the route plan was assembled; it must not silently rescan or mix revisions. The batch also retains the sorted active-device identity set captured during collection. `DisplayTopologyOwner::prepare_complete_plan` derives the global plan from that exact set, preventing a caller from accidentally supplying a different or incomplete active-device list between collection and reconciliation. A current mode absent from that connector's advertised native mode list is rejected as an inconsistent snapshot.

Desktop composition now also provides `topology/capabilities.rs`, a snapshot-bound projection of connector facts. It exposes the connector/device/revision tuple, connection status, logical supported/current modes and optional EDID-plus-sysfs identity evidence. Every projected mode must retain native timing; a missing resource connector, missing native timing or invalid logical value rejects the projection. This value intentionally is not a complete `DisplayDescriptor`: runtime `DisplayId`, human connector name/type and verified effective VRR/HDR capabilities are not inferred from kernel connector numbers or marketing data. Those fields must come from their authoritative capability/output providers.

Desktop composition now provides the adjacent `mode_selection.rs` adapter. It accepts explicit per-connector `DisplayDescriptor` and management/refresh/context inputs, invokes the existing `select_display_mode`, verifies that the descriptor's supported logical modes exactly match the snapshot's native catalog, and binds the result through `DisplayNativeModeCatalog`. It also requires a nonzero device generation supplied by the owning runtime. It does not infer user settings or capabilities; those remain inputs owned by the display settings/capability providers. `DisplayDeviceOwner` now exposes `discover_topology_snapshot`, which reads only through its already Session-admitted `LinuxDrmDevice` descriptor and captures the active Display generation before discovery. `prepare_topology_observation` composes that snapshot with the explicit connector policy inputs, native-mode binding and KMS route allocation, returning the snapshot/allocation pair without mutating the global registry or starting a transition. The runtime borrow is released before kernel discovery; the descriptor remains owned by the per-device owner.

`DisplayTopologyOwner::collect_complete_input` now provides the batch collection boundary: it accepts the active per-device owners paired with explicit policy inputs, rejects duplicate owners, asks each owner for one complete snapshot/allocation pair, and only then delegates to the existing complete-input validator. A discovery or policy failure aborts the entire batch; no partial observation is returned. The per-device preparation boundary now preserves typed failure categories in `DisplayTopologyObservationError`: inactive/borrowed runtime, missing Session-derived descriptor, discovery I/O failure, snapshot identity mismatch, mode-selection failure and KMS allocation failure remain distinguishable. `DisplayTopologyCollectionError` retains that typed source instead of flattening it into a string, so the owner thread can report the actual failing stage without treating it as connector removal. The method is ready for the compositor owner thread, but the worker still has no authoritative source for per-connector descriptors/settings and continues to admit only the primary card. The owner and adapter are therefore real lifetime, provenance and input-validation boundaries, not a claim of operational multi-GPU topology. The next integration step must connect the existing policy inputs to these adapters on the serialized compositor owner thread.

No build, test, CI, ISO or hardware validation was performed or authorized.

The composition layer now has a worker-level resource installation boundary,
`install_complete_device_resources`. It accepts the admitted transition
identities and one caller-prepared complete route-resource set for each
admitted device. Before mutating any transition slot it rejects duplicate
owners, duplicate transition identities, missing owners, duplicate resource
sets and resource sets for devices that were not admitted. It then installs
each per-device set through that device's owner; the existing
`DisplayPreparedResources::new` and slot validation remain authoritative for
exact route coverage and transition identity.

If an installation fails, the coordinator attempts to abort every admitted
transition in reverse admission order, including devices whose resources have
not yet been installed and devices already moved to Prepared. The error keeps
the original installation failure and separately reports every rollback
failure. A rollback failure means that device's slot remains occupied; the
coordinator does not claim global rollback succeeded. Resource guards remain
owned by the prepared transition until a successful abort detaches the record,
after which RAII releases them. This is a pre-submit preparation boundary only:
it neither submits KMS requests nor makes hardware state atomic across devices.

The caller must supply framebuffer-backed route resources explicitly. This
coordinator does not allocate GBM buffers, select renderer planes, infer policy
or fabricate missing route resources. The worker has not yet wired this stage
to a renderer/resource provider, and no atomic submission path is implied.

The resource-batch boundary additionally validates provenance before any slot
mutation: each admitted transition identity must name the same DRM device as
its batch key, and every supplied route must belong to that resource set's
device. A malformed cross-device identity or route is rejected during the
initial validation pass rather than being discovered after an earlier device
has already entered Prepared.

The resource batch also verifies that every route owns both its scanout
framebuffer and native mode blob, and rejects duplicate CRTC or primary-plane
ownership within one device before any transition slot is mutated. This is a
deliberate fail-closed boundary: topology planning can represent clone groups
that share a CRTC, but the current prepared-resource model gives each route an
independent framebuffer guard. It is therefore not yet safe to install two
independent route resources for one cloned CRTC. Clone activation remains
unsupported until scanout ownership is modeled once per shared CRTC/clone
group, with connector-specific mode state kept separate and lifetime/retirement
semantics defined for the shared framebuffer. The batch does not silently
pretend that duplicate per-route resources constitute a valid clone.

## 10. Scanout framebuffer provider boundary

The GBM/KMS primitives required to allocate an owned scanout framebuffer already exist; the missing work is the route-scoped policy/provider bridge, not a second allocator:

- `GbmDeviceManager` owns the GBM device for the admitted DRM identity and exposes format/usage allocation plus KMS/GBM scanout compatibility intersection.
- `KmsScanoutFramebufferAllocator::allocate_owned_compatible` accepts an exact `GbmScanoutCompatibility` result and an explicit `KmsScanoutLayout`. It rejects a device mismatch, missing SCANOUT usage, and layouts absent from the compatibility result. The returned `KmsOwnedGbmScanoutFramebuffer` owns its GBM backing and a duplicate of the Session-derived DRM descriptor used for framebuffer registration.
- `DisplayPreparedKmsFramebuffer` already wraps that guard with the selected plane ID and kernel framebuffer ID. The native route preparation boundary accepts this owned wrapper and returns it on preflight or mode-binding failure.

There is an important missing contract between route allocation and scanout allocation. `DisplayDeviceKmsAllocation` and `DisplayKmsRouteObservation` currently carry connector, encoder, CRTC, mode and clone-group data, but no selected plane. KMS separately exposes plane capability discovery, `select_scanout_plane`, and GBM compatibility checks. No current owner composes those inputs into a generation/snapshot-bound per-route plane choice. Therefore a framebuffer provider must not choose the first plane, assume a primary plane, infer a CRTC index from an object ID, or select a format/modifier without an explicit policy input.

The per-device scanout-preparation adapter now exists in `components/aurea-desktop/src/composition/display/topology/scanout.rs`. It binds the active discovery/resource snapshot, exact route CRTC and resource index, a plane classified by its immutable DRM `type` property, explicit fourcc/modifier/GBM usage request, and the KMS/GBM compatibility intersection. The composited output path requires a `Primary` plane; overlay and cursor planes cannot be selected accidentally just because their formats happen to match. The same typed capability inventory can support separate overlay/cursor policies later. It calls the existing owned allocator and wraps the guard as `DisplayPreparedKmsFramebuffer`; failures retain typed causes. The per-device owner also exposes `prepare_transition_scanout_route_resource`, which checks the active generation and exact Planned transition route, then composes framebuffer allocation with native mode-blob creation. If native preparation fails, the framebuffer and any created mode blob are returned to the caller. The complete route set still has to be assembled and installed before the transition can become Prepared.

The KMS plane-capability scanner is part of `DisplayDeviceDiscoverySnapshot`. The discovery pass retains the exact `drm::control::ResourceHandles` ordering and uses it to interpret both encoder `possible_crtcs` and plane `possible_crtcs` masks. Plane handles are also retained from the same scan and their GETPLANE formats and IN_FORMATS pairs are read against those handles. No second resource enumeration is used to reinterpret the masks during this discovery pass. The kernel masks index the captured CRTC resource array; a CRTC object ID must never be substituted for its resource index. `DisplayDeviceKmsAllocation` also carries the discovery revision, and both topology reconciliation and scanout preparation reject allocations from another revision.

The renderer side remains a separate prerequisite, not something this adapter can fake. The current `WaylandCompositorService` remains a transport/event-loop foundation without a connected surface-buffer ownership, scene-rendering or physical-presentation path. The repository's graphics architecture selects AureaOS-owned EGL/OpenGL ES rendering, but a renderer-owned output-buffer/import/lease contract is not yet connected to this transition provider. Do not equate a GBM scanout allocation with a rendered frame, renderer import, client-buffer release, or completed presentation.

The next safe boundary is to assemble complete route-resource sets from authoritative provider inputs and preserve their ownership through the existing transition slot. Do not wire the compositor worker, submit atomic KMS requests, publish outputs, or claim scanout activation until the renderer buffer lifecycle and complete route-resource batch can be driven by authoritative inputs. No build, test, CI, ISO or hardware validation is implied by this implementation work.


The resource batch now performs a non-consuming route-coverage preflight for
every device before installing the first resource set. The platform contract
`DisplayPreparedResources::validate_routes` compares the exact planned
addition/reconfiguration routes with the supplied routes, rejecting missing,
unexpected, duplicate or mismatched routes without taking ownership of the
framebuffer or mode-blob guards. Each per-device owner verifies that the
transition identity is still active and Planned before invoking this check.
If any preflight fails, all admitted but unsubmitted transitions are aborted
in reverse admission order and rollback failures remain explicit. Only after
every device passes preflight does installation begin. This removes the
previous avoidable case where a later device's incomplete route set could be
discovered after an earlier device had already entered Prepared. It remains
pre-submit orchestration, not cross-device KMS atomicity.

The plane-capability discovery is now bound to the exact DRM resource scan. `DrmResourceScan` retains the plane handles captured alongside connector and CRTC handles; KMS exposes `scan_plane_capabilities_for_handles` so callers can inspect those exact handles without performing a second plane enumeration. `discover_display_device` uses that API and stores the resulting `PlaneScanoutCapabilities` in the same `DisplayDeviceDiscoverySnapshot` and discovery revision as connector, CRTC and encoder observations. A plane capability scan failure rejects the complete discovery snapshot; it is not silently downgraded to an empty capability set. A plane with no IN_FORMATS property remains represented with its GETPLANE implicit-format list and no explicit modifier pairs. This is still observation only: it does not select a plane, choose a format/modifier, allocate GBM memory, or submit KMS state.

The discovery snapshot also exposes a route-scoped, read-only view through `compatible_planes_for_crtc`. It resolves the selected CRTC's index from the snapshot's preserved kernel CRTC ordering and filters plane capabilities by that bit in `possible_crtcs_mask`. It does not interpret the CRTC object ID as a bit index, choose a plane, apply reservations, or claim GBM compatibility. The definitive plane choice remains deferred until a renderer/allocation request supplies the required format and modifier and the GBM intersection can be checked.

The snapshot exposes `crtc_resource_index` separately from `compatible_planes_for_crtc`. This preserves the kernel's CRTC resource-array index as an explicit value for the downstream GBM/KMS compatibility boundary, where plane masks must be evaluated using the index rather than the CRTC object ID. Values outside the 32-bit mask range and CRTCs absent from the snapshot are rejected. The index is observation metadata only and does not imply a plane allocation.

KMS now exposes `select_gbm_scanout_candidate` for the post-intersection selection step. It consumes only `GbmScanoutCompatibility` records produced by the KMS/GBM intersection, skips reserved and duplicate plane IDs, preserves caller-provided candidate priority, and rejects records with neither an implicit layout nor explicit modifiers. It returns the complete compatibility record rather than choosing an allocation layout: the caller still decides whether to use the implicit path or one of the exact explicit modifiers. This remains a pure selection helper; it does not allocate a buffer, register a framebuffer, bind a route transition or submit atomic state.

The compatibility result is now an opaque KMS-produced value: its device, plane, format and layout fields are private, with read-only accessors for downstream consumers. This prevents callers from fabricating a `GbmScanoutCompatibility` record that bypasses the KMS/GBM intersection. The post-intersection selector therefore accepts only values constructed by the KMS compatibility path; the owned allocator still rechecks device identity, SCANOUT usage and the requested layout before allocation.


The first route-scoped scanout preparation adapter now exists in
`components/aurea-desktop/src/composition/display/topology/scanout.rs`. Its
request requires an explicit DRM fourcc, GBM usage flags and either an
implicit layout or one exact modifier; it does not invent a renderer format or
fall back between layouts. Before allocation it verifies the active device
generation against the selected native-mode catalog, the snapshot revision,
the unique connector assignment, the selected encoder/CRTC relationship, the
advertised connector mode and the CRTC resource-array index. Plane selection
uses the snapshot's plane capabilities and caller-supplied reservations; the
selected plane is then intersected with GBM before the existing owned allocator
registers the framebuffer. The returned guard is wrapped as
`DisplayPreparedKmsFramebuffer`, and KMS errors remain typed through the
adapter. The per-device owner checks that the requested generation is still
active before starting this work.

This is deliberately only the preparation primitive. No renderer/provider
currently supplies the format, usage, modifier preference or plane reservations
through the compositor worker; the adapter is not yet invoked by the worker.
It does not create a mode blob, install a complete transition resource set,
submit atomic state, publish an output or claim scanout activation. No build,
test, CI, ISO or hardware validation was performed.


KMS route allocations now also carry the discovery revision that produced
them. The topology join rejects an allocation whose device matches but whose
revision differs from its paired discovery snapshot; the scanout adapter repeats
that check at its boundary. This closes the stale-allocation case where old
connector/encoder/CRTC assignments could otherwise happen to contain values
that still look valid in a newer snapshot.

## 11. Target scanout grouping

`aurea-display::DisplayRouteTransitionPlan::target_scanout_groups` now
projects every resolved unchanged, added and reconfigured target route into a
deterministic group keyed by `(DrmDeviceIdentity, DrmCrtcId)`. The projection
returns a typed error instead of producing a partial grouping when it finds a
duplicate connector, reserved clone-group ID zero, incompatible routes sharing
a CRTC, or one clone-group ID spanning different CRTCs/modes. Each valid group
carries its target mode and clone-group identity and retains connector-level
member records, including whether each member is unchanged, new or reconfigured.
Unchanged members are deliberately included: a provider must see the existing
member when a new connector joins a CRTC already driving a clone group.

This is a topology projection only. It does not own or share a framebuffer,
select a primary plane, create mode blobs, mutate the transition slot or make
clone activation available. Routes retained solely because their observations
are unresolved are excluded from this projection and must remain reserved by
the existing unresolved-output policy.

The current route-resource payload still owns one framebuffer guard per route.
The resource batch therefore continues to reject multiple independent
framebuffer owners for one CRTC and duplicate primary-plane ownership. The
next implementation boundary is to model one shared scanout owner per physical
group, with per-connector native mode state and an explicit lifetime/retirement
contract. Only after the publication and framebuffer registries can represent
that shared owner should the fail-closed duplicate-CRTC restriction be relaxed.


## 12. Shared CRTC scanout ownership contract

The current registry and publication transaction are still route-oriented:
`DisplayFramebufferRecord` stores one source output/generation, and
`DisplayPublishedResourceStaging` extracts one framebuffer guard and one mode
blob for every prepared route. `DisplayActiveModeOwner` is already keyed by
physical CRTC, while the framebuffer registry is keyed by device/framebuffer.
These shapes are not yet sufficient to publish a clone group as one owner with
multiple logical consumers.

The shared-owner implementation must preserve the following invariants:

1. **One physical owner.** A scanout group is identified by the exact device
   incarnation and CRTC. It owns one primary-plane assignment and one live
   framebuffer guard. No clone member may own, register or destroy a second
   guard for that same physical scanout.
2. **One group mode state.** The active mode owner is keyed by physical CRTC,
   so a clone group must commit one compatible CRTC mode blob, not one
   independently replaceable active blob per connector. Connector membership
   and connector routing remain separate metadata. A group whose members
   request incompatible modes is rejected before staging.
3. **Explicit consumers.** The framebuffer owner records the complete set of
   logical output IDs and output generations using the scanout. A single
   `source_output` field is not a sufficient ownership model for clones.
   Membership changes are committed as a complete set; they are not inferred
   from the first route that happened to allocate the buffer.
4. **No premature retirement.** Removing or reconfiguring one member removes
   only that consumer after the relevant KMS detach/commit completion. The
   framebuffer guard remains registered while any consumer still references
   the group. Destruction is allowed only after the group has no consumers and
   the presentation target confirms the scanout reference has ended.
5. **Failure retains ownership.** Failed atomic submission, detach, framebuffer
   removal or mode-blob destruction must leave the exact group owner and its
   guards recoverable. A failed operation must never drop the final guard or
   publish a partially updated consumer set.
6. **No shared-pointer substitute.** Do not solve this by cloning an
   `Arc<Mutex<...>>` around the GBM guard. The owner thread should retain one
   authoritative mutable owner; other outputs carry validated group/member
   identities, not independent destruction-capable handles.
7. **Transactional promotion.** Preflight validates group identity, mode
   compatibility, unique connectors, unique plane ownership, exact member
   generations and framebuffer uniqueness. Staging transfers each physical
   guard once and each group mode blob once. Publication updates the group
   membership and resource owners as one serialized operation with all
   capacity reserved before the first mutation.
8. **Conservative migration.** Existing single-output routes remain representable
   as groups with one member. Until the group registry, membership update,
   rollback and retirement paths are implemented, duplicate-CRTC rejection in
   both the Desktop resource batch and Display publication preflight/commit
   remains mandatory.

The implementation should be split into focused modules: group identity and
membership values, the per-device group owner/registry, publication staging,
and retirement/recovery. The existing framebuffer registry remains the sole
owner of concrete GBM/KMS framebuffer guards; a new group registry must not
create a second destruction path or duplicate the guard. The existing active
mode owner remains the sole owner of CRTC mode blobs, extended only through an
explicit group-aware transaction.

**Implementation status:** this section is a design contract, not an
implementation claim. In particular, the current publication preflight and
commit still reject duplicate CRTCs, and the current framebuffer record still
has one source-output identity. No clone scanout activation is implied.


## 13. Validated scanout-group membership value

`aurea-display::DisplayScanoutGroupMembership` now provides the first
implementation step for the shared-owner contract. It is an immutable,
resource-free membership snapshot bound to a stable
`DisplayScanoutGroupIdentity` (device identity, device generation and physical
CRTC), while retaining the `DisplayTransitionIdentity` that produced the
snapshot as transition provenance. Construction rejects a transition whose
device identity or device generation differs from the stable group identity. Each member carries a connector, logical output ID and
output generation. Construction rejects empty groups, duplicate connectors,
duplicate logical outputs, zero output generations, reserved clone-group ID
zero and multi-member groups without an explicit clone-group identity. Members
are stored in connector order, and callers can check exact output-generation
membership without acquiring or cloning a resource guard.

This is deliberately not yet a registry and does not own a framebuffer,
mode blob, plane, presentation target or retirement queue. It also does not
derive membership from `DisplayTargetScanoutGroup`: addition routes do not
yet have allocated logical output IDs at the topology-projection stage. The
publication coordinator must supply the authoritative IDs and generations
after output registration has been prepared, then commit the complete
membership snapshot with the concrete resource owners.

The existing route-oriented framebuffer record and published-resource
preflight/commit are unchanged. Duplicate CRTC protection remains mandatory;
this value alone does not authorize clone scanout or resource sharing.


## 14. Stable physical scanout-group identity

`aurea-display::DisplayScanoutGroupIdentity` now separates the lifetime of a
physical scanout group from the lifetime of an individual topology transition.
Its key is the exact `DrmDeviceIdentity`, non-zero device generation and
physical `DrmCrtcId`. The constructor rejects generation zero.

`DisplayScanoutGroupMembership` now stores this stable group identity and
retains the `DisplayTransitionIdentity` separately as provenance for the
membership snapshot. Construction rejects a transition whose device identity
or device generation does not match the group key. The CRTC accessor is
derived from the stable identity, so the membership cannot carry a second,
independently inconsistent CRTC value.

This is still a value-model correction, not a live registry. It owns no
framebuffer or mode blob, does not mutate active membership, and does not
change publication or retirement. The next registry must be scoped to one
device runtime, key entries by this stable identity, and use complete
membership replacement with explicit expected-current state. The existing
framebuffer registry remains the sole concrete framebuffer-guard owner, and
duplicate-CRTC fail-closed checks remain unchanged.


## 15. Per-device scanout-group membership registry

`aurea-display::DisplayScanoutGroupRegistry` now provides a per-device,
value-only registry keyed by `DisplayScanoutGroupIdentity`. Construction
requires a non-zero device generation. A membership from another device
incarnation is rejected before the registry is mutated.

Membership publication uses compare-and-replace semantics:

- a new physical group requires no expected prior transition;
- replacing an existing group requires the exact transition identity currently
  stored for that group;
- the incoming transition sequence must be strictly greater than the current
  sequence;
- stale expectations, missing entries, unexpected existing entries and
  cross-device memberships are explicit errors;
- capacity is reserved before inserting a new key, and replacement returns the
  previous complete snapshot to the caller.

The registry stores only validated membership values. It does not own
framebuffer guards, mode blobs, plane reservations or presentation targets.
It is not yet attached to `DisplayDeviceRuntime` and is not yet part of the
published-resource commit. That integration is intentionally deferred until
the device activation/deactivation and publication rollback paths can initialize,
retain and clear the registry without creating a partial lifecycle. No removal
operation is exposed: dropping the last member must be coordinated with
confirmed KMS detach and existing framebuffer/mode retirement owners.

Duplicate-CRTC and duplicate-plane fail-closed checks remain unchanged. The
registry does not enable clone scanout or claim hardware publication.


## 16. Device-lifecycle binding for scanout membership

`DisplayDeviceRuntime` now creates its `DisplayScanoutGroupRegistry` for the
exact generation returned by the Session-backed device lifecycle activation.
The registry is prepared before the KMS generation authority is activated; if
registry construction fails, the lifecycle open is rolled back. The runtime
exposes read-only registry inspection.

Device close is blocked while the registry contains any membership. Only after
the descriptor has actually been closed, the KMS generation is deactivated and
the lifecycle close succeeds is the empty registry discarded. A later device
activation therefore receives a fresh registry bound to its new generation.
This prevents a stale CRTC membership from crossing device incarnations.

The runtime does not expose mutable registry access. Membership publication
is coordinated with the publication commit and rollback transaction rather
than an independent setter. At this stage no membership removal path existed;
the later confirmed single-member retirement path is specified in section 21.
The duplicate-CRTC fail-closed boundary remains unchanged.
## 17. Batch membership replacement

`DisplayScanoutGroupRegistry` now exposes `replace_memberships_batch` through
`DisplayScanoutGroupMembershipReplacement`. The operation validates the complete
candidate set before mutating the registry: duplicate physical group identities,
device-incarnation mismatches, missing or unexpected current memberships, stale
expected transitions, and non-advancing transition sequences are rejected.

Capacity for all new entries is reserved before the first replacement. A successful
call returns the previous membership snapshots for groups that were replaced.
A rejected call retains the complete candidate batch in
`DisplayScanoutGroupRegistryBatchError`, allowing the caller to recover or retry
without losing the proposed values. Empty batches are valid no-op transactions.

This is an atomic value-registry operation only. It is not yet coupled to the
framebuffer/mode-blob publication transaction in `DisplayDeviceRuntime`, and it
does not retire memberships for groups that disappear from a topology. The
publication coordinator must first derive a complete old-to-new group delta,
including additions, unchanged consumers, reconfigurations and removals, and
establish detach evidence for physical groups before removal can be supported.
Until that coordinator exists, clone activation remains unavailable and the
existing duplicate-CRTC publication guard remains unchanged.

No build, test, CI, ISO or hardware validation was run for this change.
## 18. Scanout group transition diff

`DisplayScanoutGroupTransition::prepare` compares the active per-device
`DisplayScanoutGroupRegistry` with `DisplayRouteTransitionPlan::target_scanout_groups`
and produces a deterministic, value-only delta. Target groups are classified as
additions, retained groups or reconfigurations; active groups absent from the
target become retirement candidates.

The planner checks the exact device incarnation, rejects duplicate target group
identities and preserves the previous membership snapshot in every non-addition
delta. It does not allocate output IDs for additions and does not create final
membership records. Output-ID assignment and output-generation validation remain
responsibilities of the later publication coordinator.

If an unresolved connector observation matches any currently published group member,
the planner fails closed with `UnresolvedCurrentMember`; it will not misclassify that
physical group as retired or publish an incomplete consumer set.

A retirement candidate is not a detach confirmation and cannot be removed from
the registry by this planner. The physical CRTC must first have confirmed detach
evidence and its framebuffer/mode ownership must follow the existing retirement
paths. The planner does not mutate the registry or transfer any kernel resource.

No build, test, CI, ISO or hardware validation was run for this change.
## 19. Membership candidate preparation

`DisplayScanoutGroupTransition::prepare_membership_replacements_from_bindings`
converts the value-only group delta into complete
`DisplayScanoutGroupMembershipReplacement` candidates using exact
route/output/generation bindings supplied by the output-registration
transaction. The group-aware path does not reuse the route-centric
`DisplayPublishedResourcePreflight`: that preflight expects one independent
framebuffer and mode blob per route, while a physical clone group owns one
shared framebuffer and a validated mode-blob group. The binding source must
therefore be the authoritative output-registration result, and every changed
target route must have exactly one binding. Output IDs and generations are
never synthesized by the group coordinator.

Desktop now also has a published-output binder at
`topology/scanout_groups/membership.rs`. It resolves each Addition and
Reconfiguration member against the authoritative `DisplayOutput` snapshot,
matching device, connector, CRTC, encoder, mode and clone-group metadata before
passing the exact output ID and generation to the native group transition.
Unchanged members continue to resolve from the current group membership
snapshot. Missing or duplicate published matches are rejected. This prepares
membership candidates only; it does not allocate physical resources or publish
the group registry.

Additions use an expected-current value of `None`; retained and reconfigured
groups carry the exact transition identity from their previous membership.
Retirement candidates are intentionally omitted from the replacement batch and
remain present in the registry until a separate confirmed-detach retirement path
is implemented.

For target members classified as `Unchanged`, the builder now retains the exact
output ID and generation from the current membership and verifies them against
the transition plan. Additions and reconfigurations still require exact
preflight bindings. Missing or mismatched current members fail closed.

The builder itself remains value-only. The prepared registry transaction and
publication integration are described in section 20. The current preflight
still rejects duplicate CRTC routes, so this does not enable clone activation.

No build, test, CI, ISO or hardware validation was run for this change.


## 20. Coordinated scanout membership publication

`DisplayDeviceRuntime::commit_published_resources` now derives the scanout-group
delta from the immutable `DisplayTransitionRecord::plan()` and the active
per-device membership registry before staging concrete resources. It converts
the delta into complete membership candidates after publication preflight and
prepares the registry batch before extracting framebuffer or mode-blob guards.

`DisplayScanoutGroupRegistry::prepare_memberships_batch` validates the complete
candidate set and reserves both map capacity for additions and the return buffer
for previous snapshots. The resulting opaque prepared token can be consumed by
the coordinated publication commit. The commit revalidates the token against
the current registry before the first concrete-owner mutation, so an intervening
standalone registry update is rejected while all staged resources are still
retained.

After all validations and capacity reservations succeed, publication inserts
the framebuffer guards, replaces active mode blobs and commits the prepared
membership batch. The membership mutation performs no further fallible
validation or allocation. Previous membership snapshots are retained by the
commit operation for the duration of the coordinated handoff; framebuffer
guards and mode blobs remain owned by their existing dedicated registries.

Retirement candidates are still omitted from replacement batches. No group is
removed merely because it disappears from the target plan; confirmed detach
and the existing concrete resource retirement paths remain mandatory. The
preflight and concrete commit still reject duplicate CRTC routes, so clone
activation remains unavailable.

No build, test, CI, ISO or hardware validation was run for this change.

## 21. Confirmed single-member scanout-group retirement

The connector-local output retirement path now retires the corresponding
`DisplayScanoutGroupMembership`, but only after the existing physical and
concrete-resource retirement sequence has completed.

Before changing the output registry, `DisplayDeviceRuntime::complete_output_retirement`
resolves the stable group identity from the active device incarnation and CRTC,
loads the exact current membership snapshot, and verifies that it contains
exactly the retiring output ID, output generation and connector. The registry
then validates exact snapshot equality. A stale, missing, mismatched or
multi-member membership is rejected before logical output generation retirement.

Only after framebuffer guards have been destroyed and the CRTC mode blob has
been retired does the existing output registry retire the output generation.
The serialized device owner then removes that exact membership snapshot from
the value-only group registry. The group registry still owns no kernel
resources; concrete framebuffer and mode-blob ownership remains exclusively
in `DisplayFramebufferRegistry` and `DisplayActiveModeOwner`.

Multi-member memberships are deliberately not removable through this
connector-local path. They require a future group-level detach transaction
that proves the physical CRTC is disabled for the complete member set and
retires its shared resources once. The existing clone-group and duplicate-CRTC
guards remain in force; this change does not enable clone presentation.

Device close remains blocked while any membership or detached retirement
record remains. No build, test, CI, ISO or hardware validation was run for
this change.

## 22. Membership preflight before physical scanout disable

Both connector-local and independent-target batch scanout-disable paths now
resolve the stable physical group identity and verify the exact active
single-member membership before submitting the blocking DRM disable request.
The member must match the selected output ID, output generation and connector.
A missing, stale or multi-member membership is rejected while scanout is still
untouched, rather than allowing a successful physical detach that cannot pass
the later membership retirement checks.

The batch path continues to require complete, distinct presentation targets;
it does not permit duplicate physical CRTC ownership. Multi-member physical
groups still require a future group-level disable proof and one shared-resource
retirement transaction. No clone presentation is enabled.

No build, test, CI, ISO or hardware validation was run for this change.

## 23. KMS shared-target teardown versus Display group retirement

KMS already models several logical outputs bound to one presentation target.
Its batch lifecycle validation requires the complete logical member set,
collects one generation per presentation target, and its detach operation
returns one `KmsDetachedPresentationTarget` per unique target. The target's
framebuffer identities are therefore returned once, not once per logical
connector. This is the correct physical ownership boundary.

Display's current `disable_outputs_scanout_batch` is intentionally narrower:
it rejects repeated presentation-target IDs and currently creates one detached
target record per selected output. Its `DisplayDetachedTargetState.members`
can represent multiple logical members, but the batch publication path does
not yet populate that shape from a shared KMS target. The existing per-output
retirement path also rejects multi-member scanout-group membership.

Consequently, KMS shared-target teardown must not be mistaken for an enabled
Display clone path. The next implementation must group selected outputs by
presentation target, validate the full scanout-group membership against the
target generation and CRTC, retain one framebuffer retirement queue and one
mode-blob retirement state per physical target, and produce per-output detach
evidence without duplicating resource ownership. Completion must retire all
logical output generations and the exact group membership as one coordinated
operation. Until that transaction exists, Display continues to reject shared
target retirement and duplicate CRTC publication.

No build, test, CI, ISO or hardware validation was run.

## 24. Complete-target logical output retirement primitive

`DisplayOutputRegistry::retire_batch` now provides a batch primitive for logical retirement after physical detach and concrete resource destruction. It accepts output ID/generation pairs, rejects duplicate or stale members, and requires every currently registered member of each selected presentation target to be included. It derives one presentation-target generation entry per unique target and validates both the complete output set and target set against `KmsGenerationAuthority` before changing either generation registry.

After successful preflight, the method retires all selected output generations, retires each unique presentation-target generation once, removes the logical outputs, and advances the Display output-registry revision once. An empty selection is a no-op.

This is a registry-level primitive only. It does not establish physical detach, destroy framebuffer guards, retire a CRTC mode blob, or remove scanout-group membership. Those operations remain the responsibility of the per-device detached-target coordinator and must be completed before this method is called. The connector-local retirement path remains unchanged, and shared-target teardown is not enabled by this primitive alone.

No build, test, CI, ISO or hardware validation was run.

## 25. Prepared scanout-group membership retirement batches

The per-device scanout-group registry now exposes an internal prepared-retirement path for exact membership snapshots. Preparation checks device incarnation, rejects duplicate physical group identities, and compares every candidate against the current registry value. Unlike connector-local retirement, this group-level primitive accepts multi-member snapshots because its caller must already hold proof that the complete physical group was detached.

The prepared token retains the exact expected snapshots and pre-reserves the result buffer. The owner can revalidate the token immediately before a coordinated commit, then remove all listed memberships without further validation or allocation. This prevents a caller from removing a stale or partial membership set and gives the future detached-target coordinator a batch boundary to pair with `DisplayOutputRegistry::retire_batch`.

This API does not itself prove physical detach or resource destruction and is not yet wired into `DisplayDeviceRuntime`'s public retirement flow. Shared-target retirement therefore remains unavailable until the group-level detach coordinator commits output generations, memberships, framebuffer ownership and CRTC mode retirement as one lifecycle operation.

No build, test, CI, ISO or hardware validation was run.

## 26. Immutable complete-target retirement preflight

A dedicated internal module now defines `DisplayDetachedTargetRetirementPlan`. Its preparation step groups the requested logical outputs by KMS presentation target and validates, without mutation, that each selection contains every currently registered member of that target. It also checks output generations, target-generation and CRTC consistency, device incarnation, and the exact scanout-group membership snapshot for each physical CRTC.

The resulting plan retains one target identity and generation, one CRTC, the complete logical output set, and the exact membership snapshot per physical target. It exposes the complete output-generation set for the later batch retirement boundary. This makes the distinction explicit between logical outputs and the physical target that owns their shared resources.

The plan is deliberately not wired into the current scanout-disable entry point yet: that entry point still rejects repeated targets and multi-member memberships. The next coordinator stage must correlate the plan with KMS's unique detached-target result set, then establish one framebuffer queue and one mode-blob retirement per physical target before committing output generations and membership removals. No clone presentation is enabled.

No build, test, CI, ISO or hardware validation was run.

The plan now also prepares an opaque membership-retirement token from the exact membership snapshots it captured. It exposes separate revalidation and commit boundaries: revalidation checks that none of the snapshots changed; commit consumes the token and removes the exact groups without performing new validation or allocation. This token is still an internal building block and is not yet connected to `complete_output_retirement`.

The output-registry batch primitive was also hardened to reject a batch in which logical outputs sharing one presentation-target identity disagree on target generation or CRTC. That prevents a malformed selection from silently overwriting one target-generation entry while assembling the batch authority inputs.

The group retirement plan now includes a KMS-result correlation boundary. After a blocking disable and KMS lifecycle detach, the caller can validate the returned `KmsDetachedPresentationTarget` set against the plan: exact target count, target identity and generation, CRTC identity, and globally unique framebuffer IDs are checked before any detached Display state is published. The method returns one framebuffer-ID list per physical target, preserving one resource queue per target rather than duplicating it for each logical output.

This correlation primitive is intentionally not yet wired into `disable_outputs_scanout_batch`; the existing path remains single-member and distinct-target only. The next integration must create one detached-target state per plan group and one detached-output identity record per logical member, then route framebuffer and mode retirement through the shared target state exactly once.

## 27. Group-aware scanout-disable publication

`disable_outputs_scanout_batch` now consumes the immutable complete-target retirement plan before submitting the physical disable. It no longer rejects repeated presentation-target identities in the input list, and it no longer requires a single-member scanout-group membership during this preflight. The plan requires every logical member of each selected physical target and validates each exact output generation and CRTC membership before KMS is called.

After KMS confirms the batch detach, its unique physical-target result set is correlated against the plan before Display publishes detached state. Display then creates exactly one `DisplayDetachedTargetState` per physical target, with the complete logical member set and one framebuffer retirement queue. A separate detached-output identity record is retained for every logical member. To avoid presenting shared framebuffer IDs as independently owned resources, the returned per-output result exposes the physical target's framebuffer ID list only on its first logical member; the remaining member results carry an empty list. Concrete framebuffer guards remain owned exclusively by `DisplayFramebufferRegistry`.

This change enables group-aware disable and detached-state publication only. Completion still needs a group-level retirement transaction that destroys the target's framebuffer guards and mode blob once, retires all logical output generations as a batch, and removes the exact scanout-group membership through its prepared token. Clone presentation remains unsupported.

## 28. Coordinated complete-target retirement

`DisplayDeviceRuntime::complete_output_retirement_batch` now provides the group-level completion boundary for the group-aware detach path. It prepares the same immutable complete-target plan against the still-active output registry and exact scanout-group snapshots, then verifies every detached logical member record and the shared target's completed framebuffer and mode-blob retirement state.

Before mutating either registry, it prepares and revalidates the opaque membership-retirement token. It then retires all selected logical output generations through `DisplayOutputRegistry::retire_batch` and consumes the prevalidated token to remove the exact physical scanout memberships. The detached logical records and one shared target record are cleared only after those commits. The API returns one retired-output result per logical member; framebuffer IDs are not repeated because their guards have already been destroyed through the single shared target queue.

The caller must destroy the framebuffer queue once per target and retire the active mode blob once per CRTC before invoking this completion method. The existing single-output completion method remains available for the established single-member path. This change does not enable clone presentation, and no build, test, CI, ISO or hardware validation was run.

## 29. Idempotent shared mode-blob retirement

The detached active-mode retirement path now checks the shared physical-target state before looking up the active CRTC mode owner. If the mode blob has already been successfully destroyed for that target, subsequent valid detach evidence from another logical member returns success without attempting a second destruction. Evidence is still checked against the exact detached output generation, target generation, CRTC and target membership before the idempotent return.

This aligns mode retirement with the existing shared framebuffer-queue behavior: one physical resource is retired once, while repeated logical-member completion calls remain safe. Failed mode-blob destruction continues to retain the pending guard and uses the existing retry path. No build or test was run.

## 30. Framebuffer retirement queue integrity

The shared-target framebuffer retirement entry point now validates the complete detached-output-to-target binding before touching the framebuffer registry: target identity and generation, CRTC, and exact logical-member generation must agree. A request from any valid member can drive the one shared target queue; subsequent calls after successful completion are idempotent.

Each framebuffer is still retired individually through `DisplayFramebufferRegistry::retire_after_scanout_detached`. That registry validates the framebuffer's target ownership before removing its guard. On destroy failure, the exact guard is restored under the same device/framebuffer/target key, while the Display queue retains that framebuffer as pending. Only after the pending queue is empty does Display mark the target framebuffer retirement complete. This preserves successful earlier retirements and makes a later call resume at the first unretired framebuffer rather than replaying completed destroys.

Connector-local disable continues to reject multi-member CRTC ownership; group-aware disable must be used for complete shared targets. The existing single-output path remains restricted to one exact membership. No tests, builds or hardware checks were run.

## 31. Pre-commit allocation boundary for group retirement

The group completion path now materializes the complete output-generation batch and reserves the final result vector before calling `DisplayOutputRegistry::retire_batch`. This keeps result construction out of the post-commit phase: after output and target generations are retired and the prepared scanout memberships are removed, the method only fills already-reserved result storage and removes detached-state entries.

`DisplayOutputRegistry::retire_batch` itself prepares its selected-output list, output-generation batch, target-generation batch and next revision before its first generation-authority mutation. It validates both generation batches before applying either retirement. The scanout-group registry token separately reserves its retired-membership result capacity during preparation and is revalidated immediately before the serialized commit. Together these boundaries reduce fallible work after the first irreversible state change and preserve one-owner serialization as the coordination guarantee.

This is not a claim of process-crash atomicity across independent in-memory owners. It is an ordered, prevalidated commit under the serialized Display device owner; no asynchronous observer or concurrent mutation may interleave the commit sequence. No build, test or hardware validation was run.


## 32. Device close is blocked by every retained scanout owner

The per-device `begin_close` gate now reports detached logical outputs and detached physical targets independently. This avoids returning a misleading zero output count if an inconsistent or partially retired state retains a physical target after its logical output records have already been cleared.

Close remains blocked while any detached output or target record exists, while active or pending-retirement mode blobs remain owned, while framebuffer guards remain registered, while scanout-group memberships remain active, while a transition slot is not idle, or while output generations or KMS output/submission ownership remain. These checks run before the DRM lifecycle enters Closing, so a rejected close does not partially advance the device lifecycle.

The caller must finish physical detach, framebuffer destruction, mode-blob retirement, logical output retirement and membership removal before closing the session-derived descriptor. No build, test, CI, ISO or hardware validation was run.

The close gate also distinguishes registered KMS outputs from pending KMS submissions, returning separate typed errors and counts. This keeps the diagnostic tied to the ownership class that actually prevents closure.

## Group-aware Desktop resource installation boundary

The Desktop composition layer now has a separate worker-level installation path,
`install_complete_device_scanout_groups`. It accepts one
`DisplayPreparedKmsScanoutTransition` per admitted DRM device and keeps this
path separate from the route-centric `install_complete_device_resources`
function.

Before mutating any transition slot, the group batch coordinator validates
owner and transition uniqueness, exact device coverage, bundle identity, and
the bundle's complete target topology against the immutable plan held by the
active Planned transition. Only after every device passes prevalidation does
the coordinator install each bundle through
`DisplayDeviceOwner::install_native_transition_scanout_groups`. If
prevalidation or installation fails, admitted transitions are aborted in
reverse order and rollback failures remain explicit in the returned error.

This is an installation boundary, not a complete production clone-mode path.
The caller that constructs each bundle must still build the group delta from
the active per-device membership registry, resolve complete output bindings,
prepare one physical framebuffer/mode-blob owner for each Addition or
Reconfiguration, and include all retained and membership-only replacements.
The Published transition must subsequently be committed through
`DisplayDeviceRuntime::commit_published_scanout_groups`. Group-level
presentation-completion and confirmed-detach retirement also remain separate
integration work.

No build, test, CI, ISO or hardware validation was performed as part of this
code change.


## Authoritative inputs required before worker activation

The group-aware resource helpers are now present, but the worker still has
no production reconciliation caller. Source inspection of
`composition/worker_entry.rs` confirms that it currently creates the
topology owner and admits the primary DRM device, then handles hotplug and
teardown. It does not collect a complete topology observation, admit a
transition, prepare scanout resources, publish logical outputs, or commit a
Published transition.

The missing inputs are not interchangeable defaults and must be supplied by
their owning domains:

- **Connector mode policy** must come from an authoritative Display settings
  or policy owner. `collect_complete_input` deliberately accepts explicit
  `DisplayConnectorModePolicy` values; the worker must not invent preferred
  modes, scaling policy, or connector choices.
- **Scanout allocation request** (format, modifier and usage) must come from
  the renderer/allocator contract that will consume the resulting buffer.
  The current `DisplayScanoutRequest` adapter requires these values explicitly
  and intentionally does not guess them.
- **Output identity and generation bindings** must come from the committed
  `DisplayOutputRegistry` publication batch and KMS generation authority.
  New `DisplayOutputId` values are allocated through a staged
  `DisplayPreparedOutputBatch`; they must not be synthesized by topology
  coordination. Existing outputs must retain their exact published identity
  and generation.
- **KMS assignments and discovery provenance** must be produced from the
  same `DisplayDeviceDiscoverySnapshot` by the allocation boundary. The
  allocation's device identity and discovery revision must match the snapshot
  used by mode selection and scanout preparation.
- **Physical group membership** must be derived from the active
  `DisplayScanoutGroupRegistry` and the prepared group transition. Every
  retained, membership-only, addition and reconfiguration member must be
  represented in the replacement set; retirement candidates remain excluded
  until confirmed detach.

`CompositorCreateInfo` is not a suitable implicit provider: it is documented
as a transitional lifetime bundle and its fields are not evidence of native
Display consumers. The worker must not be wired by repurposing that bundle or
by introducing placeholder policy/request values.

The next implementation boundary is therefore an explicit, typed input
contract between the authoritative Display settings/policy source, the
renderer allocation provider, the serialized Desktop worker, and the existing
Display publication APIs. Only after those providers exist should the worker
call, in order: collect complete observations; prepare and admit device plans;
derive group transitions and exact output bindings; prepare one physical
resource owner per Addition/Reconfiguration; install complete group bundles;
publish outputs and their KMS generations; then commit the Published group
resources. The sequence must retain reverse-order abort/recovery semantics.
This section records an integration prerequisite, not a claim that the
production worker path is active.

No build, test, CI, ISO or hardware validation was run.


## Provider ownership audit for the first worker reconciliation pass

The existing mode-selection adapter is already sufficiently strict and should
be reused rather than rewritten. `DisplayConnectorModePolicy` requires, for
each connected connector, a `DisplayDescriptor`, management mode, optional
requested logical mode, refresh policy, policy context and optional clone
group. The adapter checks exact connector coverage and verifies that the
descriptor's supported modes match the native catalog from the same discovery
snapshot before binding the selected native timing.

The repository inspection identifies two upstream provider gaps that must be
resolved before a production caller can be written:

1. **Display descriptor/settings provider.** The DRM capability projection
   intentionally does not manufacture a complete `DisplayDescriptor`: it
   cannot infer the runtime `DisplayId`, human connector name/type, or
   verified effective VRR/HDR capabilities. The mode-selection adapter also
   does not read settings. No production provider supplying these authoritative
   descriptor and policy values to the worker was found in the current
   composition path. The provider must resolve connector identity and settings
   against the current discovery snapshot and reject stale or ambiguous
   matches; connector numeric IDs alone are not stable user-facing identity.
2. **Renderer scanout allocation provider.** `DisplayScanoutRequest` requires
   an explicit pixel format, optional modifier and `KmsScanoutUsage`. The
   worker currently has no connected renderer/allocation provider supplying
   those facts. They must be negotiated with the renderer that will render
   into the buffer, not selected as a Display-side convenience default.

The already existing code provides the downstream boundaries:
`DisplayDeviceOwner::prepare_topology_observation` performs discovery,
mode binding and KMS route allocation from explicit policy; 
`DisplayTopologyOwner::collect_complete_input` produces an all-or-nothing
observation batch; `prepare_complete_device_plans` creates global and
per-device plans; `admit_complete_device_plans` reserves transition slots.
These functions currently have no production worker callsite.

Output identity publication is a separate lifecycle boundary. The
`DisplayOutputRegistry` stages IDs in `prepare_batch` and commits them with
the exact KMS output and presentation-target generations in
`commit_prepared_batch` / `publish_prepared_batch`. The group preflight
must consume the bindings resulting from that publication; it must not
allocate replacement IDs independently or publish group membership before
the corresponding output identities and generations are committed.

Accordingly, the next coding unit is not a fabricated worker loop. It is the
authoritative provider contract and its owner/lifetime integration: a
snapshot-bound connector descriptor/settings source and a renderer-owned
scanout request source, both callable on the serialized composition owner
thread. Once those concrete providers exist, the worker can orchestrate the
already implemented collection, planning, admission, group preparation,
output publication and group commit stages without inventing policy or
resource parameters.

No build, test, CI, ISO or hardware validation was run.


## Current-source reconciliation: renderer and output-policy providers

A second source audit was required because some older architecture notes
describe a GLES renderer and per-output presenters as active. Those claims do
not match the current files on `main`.

The current `aurea-compositor/src/service/runtime.rs` identifies
`WaylandCompositorService` as a transport/event-loop foundation and its
source-level documentation explicitly excludes rendering and KMS. The
historical renderer path referenced by
`docs/architecture/CAPTURE-COMPOSITOR-ADAPTER.md`
(`aurea-compositor/src/compositor/rendering.rs`) is not present at that path
on the current branch. The current service runtime exposes Wayland surface
snapshots and output publication, but these are not a renderer-owned
framebuffer allocation contract or a physical presentation provider.

Therefore the earlier phrase "renderer-owned scanout request source" must be
read as a future integration dependency, not as an existing provider that can
be connected today. No implementation may source format, modifier or usage
from stale renderer documentation or invent values to unblock Display.

The same applies to the descriptor/settings side. The current
`DisplayConnectorCapabilitySnapshot` is a faithful projection of one DRM
discovery revision, but it deliberately lacks a stable user-facing
`DisplayId`, authoritative connector naming/type and verified effective
VRR/HDR capability values. `DisplayDescriptor` construction and persisted
per-monitor policy must come from a real Display identity/settings owner.
No production owner-thread provider for that complete input was identified
in the current Desktop composition path.

The dependency order is now explicit:

1. Complete the Display-owned physical monitor identity and settings provider,
   using snapshot-bound identity evidence and rejecting ambiguous matches.
2. Establish the renderer/GBM allocation contract only when the native
   renderer owner and its actual import/presentation requirements exist.
3. Keep the existing group-aware KMS preparation and publication APIs as
   consumers of those explicit values; do not make Display guess renderer
   capabilities.
4. Connect the worker only after the two providers have concrete owners,
   lifecycle and failure semantics.

This is a source-backed correction of integration assumptions, not a change
to the existing KMS group transaction implementation. Historical documentation
that describes the removed renderer path should be reconciled in the dedicated
compositor/renderer block; it must not be used as evidence that the current
worker can allocate or present rendered frames.

No build, test, CI, ISO or hardware validation was run.


## Physical identity and public descriptor: verified ownership details

The current identity path is more complete than a generic "provider missing"
description suggests, and its limits are now explicit.

- `discover_display_device` collects EDID identity and canonical sysfs
  connector path independently for each connector. Its
  `identity_evidence()` returns a value only when both observations succeed.
- `DisplayIdentityEvidence::persistent_unit_key()` is available only when
  EDID supplies a usable unit serial. It deliberately excludes connector path
  so a monitor can move ports. Manufacturer/product-only evidence is not
  sufficient for unattended persistent settings.
- `DisplayIdentityResolver::resolve` matches manufacturer, product and serial
  against all currently registered outputs. Exactly one match is accepted;
  duplicate unit evidence is ambiguous, and missing serial requires review.
  The resolver does not silently fall back to connector path or model name.
- `DisplayOutputRegistry` owns the logical `DisplayOutputId` allocator.
  IDs are nonzero monotonic 128-bit values, independent of DRM connector and
  CRTC numbers. `prepare_batch` stages IDs without mutating public state;
  `commit_prepared_batch` registers KMS output and presentation-target
  generations, then `publish_prepared_batch` installs the output records.
  This is a runtime identity/publication boundary, not a persistent settings
  database.

The topology planner already uses that resolver. It retains a uniquely matched
physical output, classifies an unmatched serial-qualified monitor as a new
output, and leaves ambiguous/model-only/missing identity unresolved. Missing
outputs are only proposed when the complete active-device observation has no
unresolved connector for that device. The later route transition planner
consumes the retained/new classification; it does not allocate IDs itself.

The remaining public descriptor gap is narrower and concrete. The shared
`DisplayDescriptor` requires a runtime `DisplayId`, human-readable name,
connector type, connection state, modes and effective capabilities. Current
discovery supplies connection state, native mode facts and EDID identity
evidence, but does not yet provide an authoritative user-facing connector
name/type or effective driver-verified VRR/HDR profile. No production
`DisplayDescriptor` constructor/provider or persistent per-monitor settings
owner was found in the current composition path. The EDID sink declarations
must remain distinct from effective link/driver capability claims.

Do not use the sysfs basename, a DRM object number, a CRTC, or an EDID model
string as a substitute for a stable public display identity or a verified
connector type. The next implementation boundary is therefore a Display-owned
identity/settings adapter that consumes the existing registry and discovery
evidence, plus a separate capability enrichment input for effective VRR/HDR.
It must preserve the resolver's ambiguity and manual-review outcomes instead
of manufacturing a descriptor for unresolved hardware.

No source implementation was changed by this audit. No build, test, CI, ISO
or hardware validation was run.



## DRM connector metadata and Settings ownership: current-source audit

The provider gap can now be split into three concrete source-level boundaries.

### Connector metadata is observed but discarded at the inventory boundary

`aurea-kms::resources::discovery::scan_resources_with_connector_handles`
already calls `get_connector(handle, false)` for every connector and receives
the native connector information. It currently projects only connector object
ID, connection status, encoders, advertised modes and current mode into
`DrmConnectorResources`. The hardware-independent `aurea-drm` resource
contract has no connector interface/type or interface-instance fields, and
`DisplayConnectorDiscovery` consequently carries no typed connector metadata.

This is a narrower gap than missing kernel discovery: the kernel connector
query is already performed, but its connector interface metadata is not
retained across the DRM inventory boundary. The next implementation should
preserve the native connector interface type and its instance number as
snapshot-scoped metadata, with an explicit unknown/unsupported representation.
It must not turn a connector instance number into a persistent monitor ID or
assume that a sysfs class-entry basename is a stable identity. Human-facing
naming policy belongs in the Display descriptor projection, not in KMS.

### Property inspection exists, but effective capability enrichment is not wired

`aurea-kms::scan_object_properties` reads each DRM object's property catalog
and returns data-only descriptors containing property name, current value,
mutability and atomic support. The current Display discovery snapshot does
not include connector, CRTC and plane property catalogs as one revision-bound
capability observation, and no source-backed projection currently converts
those properties into an effective VRR/HDR profile.

A connector property such as a VRR or HDR-related declaration is not by itself
proof that the complete active pipeline can use that feature. Effective
capability must be derived from the relevant connector, CRTC, plane, driver
and link constraints, tied to the same device generation and discovery
revision. Sink EDID declarations remain separate from effective pipeline
support. Until that full validation exists, the public descriptor must keep
these fields unknown rather than infer support from one property.

### Settings navigation exists; display policy persistence does not

The Shell has a `DisplayVideo` Settings category and registers the
`display-video` module as `InProgress`. The inspected
`SystemSettings` and `SettingsModuleRegistry` own navigation and readiness
metadata; their source explicitly says the registry does not apply hardware
settings or own service operations. These are not a persistent per-monitor
policy store or an authoritative provider for connector management mode,
requested mode, refresh strategy, clone policy, VRR/HDR preference or
restoration behavior.

The shared API already defines `DisplayConfiguration`,
`DisplayOutputConfiguration`, `DisplayManagerSnapshot` and the
`DisplayManager` service trait. This is a contract, not a connected provider:
the repository search found no concrete `DisplayManager` implementation.
The current configuration can express a global management mode, per-display
requested mode and refresh policy, plus layout. It does not yet carry the
runtime policy context, clone-group assignment, or a revisioned mapping from
the persistent physical-unit key to the current DRM connector observation.
The existing Desktop `DisplayConnectorModePolicy` requires exactly those
connector-scoped inputs, including a complete `DisplayDescriptor`.

The current capability projection is intentionally insufficient to fabricate
that descriptor. It preserves snapshot-bound modes and sink-declared EDID
facts, but leaves stable `DisplayId`, human-facing connector identity and
effective VRR/HDR capabilities to their authoritative providers. The output
registry can associate a published connector with a `DisplayId`, but newly
discovered connectors do not have that published identity yet. Therefore a
direct adapter from `DisplayManagerSnapshot` to
`DisplayConnectorModePolicy` would be incomplete for first publication and
unsafe for restoration; it must not join by DRM numeric IDs, connector labels
or vector position.

The persistent physical-unit key already defined by
`DisplayIdentityEvidence` is serial-qualified and excludes connector path,
so it can anchor a future per-monitor settings record. Restoration must still
reject duplicate unit keys and preserve the resolver's `Ambiguous` and
`NeedsReview` outcomes. Runtime `DisplayId`, DRM connector/CRTC IDs,
discovery revisions and native mode indices must not be persisted as
cross-session monitor identity.

### Resulting implementation order

1. Preserve connector interface type and instance metadata in the
   snapshot-scoped `aurea-drm` inventory contract, then carry it through
   `DisplayConnectorDiscovery`.
2. Add a revision- and generation-bound property observation/enrichment
   boundary; keep sink-advertised and effective pipeline capabilities
   distinct, and leave unsupported/unknown values explicit.
3. Define the Display-owned persistent settings record and owner around the
   serial-qualified physical-unit key, including ambiguity/manual-review
   handling and atomic preference updates.
4. Only then construct authoritative `DisplayDescriptor` and
   `DisplayConnectorModePolicy` inputs for the existing native mode
   selection pipeline.

The current worker must remain unconnected until these inputs have concrete
owners and lifecycle semantics. This audit does not claim that Display
settings, effective VRR/HDR negotiation or physical modesetting are active.

No source implementation was changed by this audit. No build, test, CI, ISO
or hardware validation was run.



## Connector interface metadata: implementation status

The first connector-inventory prerequisite is now implemented.

- `aurea-drm::DrmConnectorInterface` is the hardware-independent connector
  interface enum. It preserves the known DRM connector categories and has
  explicit `Unknown` and `Other` cases so an unrecognized future kernel
  interface is not silently relabeled as a known physical connector.
- `DrmConnectorResources` now owns both that interface category and the
  kernel-reported interface instance number. The instance number is exposed
  only as snapshot metadata; it is not a persistent monitor identity.
- `aurea-kms` maps the pinned drm-rs 0.14.1 connector interface enum into
  the neutral Aurea contract while the connector info from the same
  resource enumeration is still available.
- `DisplayConnectorDiscovery` carries the interface category and instance
  number alongside the connector-local discovery evidence.

This closes the earlier loss of connector type/instance information between
the kernel query and Display discovery. It does not yet create a human-facing
connector label, a persistent output identity, a complete `DisplayDescriptor`,
or effective VRR/HDR capability verification. Those remain separate owners
and must not be inferred from the interface instance number.

The resource constructor call sites in the DRM and Display topology snapshot
fixtures were updated to supply explicit connector metadata. No tests or
builds were run, as requested; the fixtures are source updates only and remain
unverified by execution.



## DRM property observation: reuse and provenance boundary

The next property-observation step has been audited against the current
`main` sources. The repository already has two related mechanisms,
but neither is yet the correct Display capability input:

- `scan_object_properties` reads one connector, CRTC or plane property
  catalog and returns data-only descriptors: property ID/name, current value,
  mutability and atomic support. It does not retain property handles.
- `scan_physical_scanout_state` collects connector, CRTC and plane
  property catalogs and derives the current `CRTC_ID`, `MODE_ID`,
  `ACTIVE` and `FB_ID` values. It is intentionally an
  all-or-nothing physical scanout observation used by the scanout-disable
  path. It performs its own resource and plane enumeration and accepts a
  device generation, but it does not carry the Display discovery revision.

`discover_display_device` already retains the exact connector,
CRTC and plane handles from its resource enumeration and uses the captured
resource ordering for plane compatibility. The property path must preserve
that same provenance rather than independently enumerating objects and then
joining by numeric DRM IDs. Numeric IDs are only meaningful within the
current device incarnation.

### Required implementation boundary

The next code unit should introduce a reusable, data-only property-catalog
snapshot collector in `aurea-kms` that accepts the already captured
resource and plane handles. It should return typed connector, CRTC and plane
records, each carrying its object ID and complete property descriptors. It
must not own or retain drm-rs property handles, mutate properties, or silently
treat a failed object query as an empty catalog.

`aurea-display` should then attach this observation to the exact
`DisplayDeviceDiscoverySnapshot` and its non-zero discovery revision.
The join must validate exact object coverage and reject duplicate or missing
objects. Device identity and the active device generation must remain explicit
at the boundary where the snapshot is consumed; a discovery revision alone
does not replace the KMS generation authority.

The existing physical scanout-state path should remain semantically distinct:
its required state properties and all-or-nothing detach-plan guarantees must
not be weakened merely to make it serve as a generic capability catalog.
Where practical, both paths may reuse the same per-object property reader,
but they must keep their different completeness and lifecycle contracts.

### Capability interpretation remains a later layer

Preserving properties is observation, not capability approval. Property
names, enum values, ranges and immutable/mutable flags must be interpreted
through typed, driver-aware rules. Connector declarations, sink EDID data,
CRTC/plane support and link constraints must remain distinguishable. In
particular, the presence of a VRR or HDR-related connector property must not
be promoted to effective pipeline support without validating the complete
active path and the relevant value semantics.

No property is to be interpreted as enabled merely because it exists.
Unknown property names and enum values must remain preserved as raw
observations and must not be assigned guessed semantics.

This is an audit and implementation contract only. No source code was
changed in this step. No build, test, CI, ISO or hardware validation was run.



## DRM property catalogs: implementation status

The reusable property-catalog collector is now implemented and connected to
the Display discovery pass.

- `aurea-kms::scan_resource_property_catalogs` accepts the exact
  `ResourceHandles` and plane-handle slice retained by
  `scan_resources_with_connector_handles`. It does not enumerate
  resources again.
- It collects complete data-only property descriptors for every captured
  connector, CRTC and plane. Duplicate object IDs within each object class
  are rejected; any object/property query failure aborts the complete
  catalog result instead of becoming an empty catalog.
- The result owns no drm-rs object or property handles. It preserves the
  existing descriptor values, including property ID, name, current value,
  mutability and atomic support.
- `DisplayDeviceDiscoverySnapshot` now owns the resulting
  `DrmResourcePropertyCatalogs` alongside its inventory and plane
  capability records. Since the collector consumes the same captured handles
  inside that discovery pass, the catalog is contained by the exact
  non-zero discovery revision assigned to the completed snapshot.
- `scan_physical_scanout_state` remains unchanged and keeps its
  separate all-or-nothing physical-state/detach-plan contract.

This is property preservation only. No driver-aware interpretation of
property enums/ranges has been added, and no VRR/HDR effective capability is
claimed. Device generation remains an independent KMS authority and must
still be checked when a consumer acts on a discovery snapshot.

No build, test, CI, ISO or hardware validation was performed.

## Typed DRM property metadata: implementation status

The snapshot-scoped property catalog now preserves the property value type exposed by the pinned `drm` API, in addition to the raw current value, property ID/name, mutability and atomic capability.

The data-only `DrmPropertyValueType` representation retains:
- boolean properties;
- unsigned and signed range bounds;
- enum numeric values and their kernel-provided names;
- bitmask, blob and object-reference categories;
- specific CRTC, connector, encoder, framebuffer, plane and property references;
- unknown types without assigning guessed semantics.

Enum names and property names remain raw kernel observations. They are not treated as stable identifiers or as proof that a feature is operational. In particular, a property being present, mutable or atomic does not establish effective VRR/HDR support or safe enablement.

The current `drm` 0.14.1 public `ValueType::Bitmask` representation does not expose named bit entries, so AureaOS preserves the bitmask category and current raw value without fabricating a bit-name catalog. If named bit entries become necessary, they require a separately verified lower-level metadata source.

This change does not interpret policy, write properties, retain DRM handles, or alter the single-discovery-pass provenance. Effective capability evaluation remains a later layer that must combine connector, CRTC, plane, driver and link evidence with the applicable policy.

## Typed DRM property observation helpers

AureaOS now provides a small KMS interpretation boundary over the raw snapshot catalog:
- exact-name and snapshot-local-ID lookup reject missing or duplicate matches;
- boolean decoding accepts only the declared DRM boolean type and raw values 0 or 1;
- enum lookup returns a label only when the current numeric value maps to exactly one advertised entry; the checked form rejects undeclared and duplicate numeric entries;
- unsigned- and signed-range validation reject current values outside the driver's declared bounds; signed decoding rejects raw values that cannot be represented as `i64` rather than reinterpreting them.

The helpers retain the original descriptor and do not write properties or retain kernel handles. They intentionally do not map arbitrary property names to product features. A property named `VRR_ENABLED`, for example, is only an observation on one DRM object; it is not proof of end-to-end VRR availability. HDR similarly requires separate sink, connector, CRTC, plane, color-pipeline, link and policy evidence.

Named bitmask bit decoding and feature-level capability aggregation remain separate follow-up work. No effective VRR/HDR result is produced by this layer.

## Capability aggregation source audit: remaining prerequisites

The current source has two distinct data paths that must not be conflated:

1. `aurea-drm::parse_edid_identity` validates the EDID base-block header and checksum, then extracts manufacturer, product code and a usable serial. It does not parse EDID/DisplayID timing extensions, adaptive-sync ranges, HDR static metadata, chromaticities or bits-per-color declarations. The resulting `EdidIdentity` is identity evidence only.
2. The KMS property catalog preserves connector, CRTC and plane property descriptors from the captured resource handles. It does not currently bind property observations to a validated active connector-to-CRTC-to-plane scanout path, nor does it provide the GPU/link training and color-pipeline state required to claim effective capabilities.

The public desktop API already distinguishes sink HDR declarations from effective HDR support and represents unknown values explicitly. Its HDR resolver requires independently verified link capabilities before producing an automatic or manual effective result. That conservative boundary must remain authoritative; a raw DRM property must not be passed as a substitute for verified link evidence.

The next implementation prerequisites are therefore:
- a separate EDID/DisplayID capability parser with extension checksums, bounded block traversal and explicit partial/invalid diagnostics; it must not expand the identity parser's responsibility; (the EDID base/CTA portion is now implemented; DisplayID payload decoding remains outstanding);
- a generation-bound active pipeline observation that joins connector, CRTC and selected plane identities from one discovery/topology generation;
- explicit driver/link/color-pipeline evidence providers for the active output path;
- a capability aggregator that produces unknown/unverified states whenever any required evidence is absent, stale, conflicting or ambiguous.

Until those providers exist, no production `DisplayCapabilities` value should be synthesized from the current identity or property catalog alone. In particular, VRR and HDR remain unverified. This audit deliberately does not introduce guessed property-name tables or claim that a connector property proves active-link support.


## EDID capability declarations: parser and discovery integration

A separate pure parser now handles monitor-declared EDID capability metadata without
changing the identity parser.

- `aurea-drm::parse_edid_capabilities` validates the EDID 1.x base-block header
  and checksum, requires the complete declared extension set to be present, and
  bounds traversal to the byte-sized EDID extension count.
- The base block contributes physical dimensions, the EDID 1.4 bits-per-color
  declaration when present, and the four encoded chromaticity coordinate pairs.
  Missing/undefined bit depth and zero physical dimensions remain unknown.
- Valid CTA extensions are traversed using their declared data-block collection
  boundary. The parser recognizes the HDR Static Metadata extended data block
  (extended tag 0x06), preserving EOTF flags, static metadata descriptor flags
  and optional non-zero luminance preference codes.
- Extension checksums are validated independently. Invalid checksums, malformed
  CTA data blocks, unsupported CTA revisions and unknown extension tags are
  explicit diagnostics; they do not erase valid declarations from other blocks.
- DisplayID extension blocks are checksum-validated and retained in the valid
  extension index list, but their revision-specific payloads are not yet decoded.
  Their current diagnostic makes this limitation explicit; no DisplayID feature
  declaration is inferred.
- `aurea-kms::scan_connector_edid_capabilities` reads the connector EDID blob
  and delegates to the new parser. `DisplayConnectorDiscovery` now carries
  `edid_capabilities` separately from `edid` identity evidence.

These are sink declarations only. They are not passed into the public effective
`DisplayCapabilities` as proof of HDR, VRR, color depth or link support. The
existing link-verification and active-pipeline requirements remain in force.
DisplayID payload decoding, Adaptive-Sync/VRR declaration parsing, and
generation-bound driver/link/color-pipeline aggregation remain outstanding.

No build, test, CI, ISO or hardware validation was run.



## Active plane capability correlation

The physical scanout topology resolver now joins each active plane binding
with the plane capability record collected from the same discovery handle set.
The join is keyed by the exact DRM plane object ID and requires complete,
unique capability coverage for every plane in the resource inventory. Missing,
duplicate and unexpected capability records fail closed.

Each observed route retains, for every plane currently bound to its CRTC, the
kernel plane role plus the advertised legacy pixel formats and exact
format/modifier pairs. The role remains explicit, including unknown future
values; it is not guessed from the plane's current framebuffer. The
format/modifier lists are normalized deterministically.

These records distinguish the plane's current use from the capabilities it
advertises. They do not prove that the current framebuffer was allocated with
one of those formats, that the renderer can import it, or that a proposed
render target is compatible. The current framebuffer identity remains a
separate observation; no framebuffer format is inferred from its numeric ID.
The evidence is therefore suitable for subsequent pipeline correlation, but
not for approving an allocation or modeset by itself.

Newly allocated owned GBM scanout framebuffers now retain allocation metadata
at the KMS registration boundary: requested dimensions and pixel format plus
the modifier reported by the allocated GBM buffer (with the explicit Invalid
sentinel retained for the implicit-layout path). The metadata lives inside
the same owned framebuffer guard as the GBM backing allocation and DRM
framebuffer registration, and Display exposes it only through that guard.

This is allocation provenance for framebuffers created by AureaOS through the
owned allocator. It is not a global lookup for arbitrary framebuffer IDs
observed from the kernel, and it does not identify buffers created by another
process or a previous owner. A later correlation manager must match the exact
active FB_ID to a live, device- and generation-scoped owner record; absent,
duplicate, stale or foreign ownership must remain unknown/fail-closed. No
active framebuffer metadata is inferred from FB_ID alone.

The existing Display framebuffer guard registry now records the active DRM
device generation alongside each exact (device identity, framebuffer ID) key.
Direct and batch registration capture the runtime's active generation;
published route and physical clone-group commits bind the generation from
their immutable transition identity. Retirement preserves that provenance
when a failed destruction restores the original guard.

A generation-aware lookup returns an owned record only when its recorded
device generation matches the caller's active generation. A missing key
remains unknown, and a record retained from an older generation is rejected
rather than reinterpreted. This lookup is read-only and does not change guard
ownership or retirement state. Allocation metadata remains reachable only
through the retained concrete GBM guard; external framebuffer IDs never gain
fabricated metadata.


## Physical scanout topology correlation

Aurea KMS now has a dedicated `resources/scanout_topology` manager that
correlates one captured scanout-state snapshot with the matching DRM resource
inventory. The resolver requires the expected device identity and active
device generation supplied by the owner; it rejects mismatches, duplicate or
unexpected objects, incomplete object-state coverage, dangling connector/plane
CRTC references, inactive referenced CRTCs, partial plane bindings, invalid
CRTC active values and active CRTCs without a mode blob.

The result separates connectors with no current CRTC binding from observed
connector-to-CRTC routes. Each route retains its mode-blob identity and the
planes currently bound to that CRTC. Clone members referencing one CRTC each
receive the same observed active-plane set; no plane ownership is consumed by
the first connector in the group.

This is strictly a physical-state correlation result. It does not choose a
primary plane, prove that the renderer can import or render into a format,
establish link training, certify HDR/VRR, or grant a reservation. It also does
not turn sequential DRM property reads into an atomic kernel snapshot. Any
consumer must retain the source generation and revalidate at the relevant
transition boundary. The discovery snapshot now carries both the raw scanout
observation and this derived correlation result independently, so a failed
correlation cannot be mistaken for an empty topology.

No tests, builds, CI, ISO or hardware validation were run.

## Captured-handle physical scanout observation

The read-only discovery pass now also attempts to capture connector, CRTC and
plane scanout properties using the exact `ResourceHandles` and plane handles
already obtained for that pass. It does not enumerate a second resource set
for this observation. The resulting `DrmScanoutStateSnapshot` carries the
active Display device generation supplied by `DisplayDeviceOwner`.

A scanout-property read failure is retained as an explicit result on the
discovery snapshot; it does not erase otherwise valid connector, mode, plane
or property-catalog inventory. Consumers must not treat a failed scanout
observation as an inactive output or as permission to guess a route.

This closes the handle-set mismatch between ordinary discovery and the
physical scanout read. It does **not** make the sequence of DRM ioctls an
atomic kernel snapshot: property values can change between reads, and the
kernel can change state immediately afterward. The snapshot is observation,
not reservation or commit proof. Any future effective pipeline aggregator
must validate connector-to-CRTC-to-plane membership, active CRTC/mode state,
device generation and the applicable transition boundary before using these
facts. TEST_ONLY and commit-time kernel validation remain necessary for
mutations. No renderer, link-training or color-pipeline capability is inferred
from this observation.

## Connector evidence projection: discovery to topology policy boundary

The snapshot-bound capability projection now carries the connector evidence
that was previously present in discovery but dropped before the topology
observation batch:

- the typed DRM connector interface category is preserved as snapshot-local
  metadata; it is not converted into a persistent output identity or a
  fabricated human-facing connector label;
- parsed EDID capability declarations are carried as an explicit
  `Result<EdidCapabilities, String>`, independently of EDID identity
  evidence. An invalid or unavailable capability parse therefore remains
  diagnosable without discarding otherwise valid identity or mode evidence;
- the existing native mode projection, current-mode validation and
  snapshot-bound logical-to-native catalog remain unchanged.

This closes the evidence-loss boundary between
`DisplayDeviceDiscoverySnapshot` and
`DisplayConnectorCapabilitySnapshot`. The global
`DisplayTopologyObservationBatch` already aggregates these capability
snapshots alongside mode choices, so downstream composition can consume
connector category, sink declarations, identity evidence and native mode
choices from the same discovery revision.

This does not create an effective `DisplayDescriptor` by guessing missing
fields. EDID declarations are not effective HDR/VRR/link capabilities; the
interface category is not a user-facing connector name; and connector
instance numbers, DRM IDs and discovery revisions are not persistent monitor
keys. A concrete provider must still own the user-facing descriptor and
per-monitor settings policy, while the active pipeline/link provider must
supply independently verified effective capabilities.

The existing physical identity path remains authoritative:
`DisplayIdentityEvidence` is produced from EDID identity plus canonical
sysfs connector path, and the global output registry resolves serial-qualified
physical units while preserving ambiguous and review-required outcomes.
No second identity resolver or parallel mode-selection policy is introduced.

No build, test, CI, ISO or hardware validation was run.

## Global USB Type-C and Thunderbolt transport observation

The KMS device layer now exposes read-only observations of
`/sys/class/typec` and `/sys/bus/thunderbolt/devices`. These are global
kernel bus topologies, not per-DRM-card connector properties. The desktop
`DisplayTopologyOwner` therefore collects each topology once per complete
worker-wide observation batch and retains the two results separately from
per-device DRM discovery. Each pair of bus scans receives a monotonic
transport-observation revision. This revision is a capture token for joining
and invalidating observations; it does not claim that the independent sysfs
reads and per-device DRM scans were an atomic kernel snapshot.

Each topology reports whether its sysfs root was available independently of
the number of entries found. Type-C and Thunderbolt entries now also retain
bounded nested-directory observations (maximum depth 8 and 512 nested entries
per root entry), including relative hierarchy, raw symlink target, canonical
target and direct file attributes. This allows partner/cable/plug alternate
mode and Thunderbolt router/port metadata to be observed without assuming a
fixed directory layout or following links outside the entry's canonical
subtree. The traversal is read-only and cycle-bounded; it is evidence capture,
not protocol interpretation or DRM correlation. Nested enumeration failures
are retained as path-scoped `SysfsNestedScanDiagnostic` records, including
root canonicalization, directory-open and individual directory-entry errors;
they are never silently discarded. An unavailable root must not be
interpreted as an available bus with zero devices. Attribute absence remains
an explicit `Ok(None)`; attribute access failures remain diagnostics. Canonical sysfs
paths, raw sysfs symlink targets, their resolved parent paths and kernel
entry names are observation evidence only, not persistent physical-port
identities. Raw link targets are retained as unclassified kernel evidence;
they are not automatically interpreted as Type-C partner, cable, router or
DRM-connector relationships. A resolved entry with
no parent is represented as an absent parent, never as an empty-path sentinel;
a failed canonicalization remains an explicit error. Parent-path equality
alone is not accepted as a transport-to-DRM correlation.

A conservative hierarchy graph is now derived from each complete pair of
successful global scans and attached to the same transport observation
revision. Its node locators are scoped to that revision and identify a root
entry by its sorted snapshot index plus an optional nested relative path.
Edges assert only direct directory containment within the captured Type-C or
Thunderbolt tree. Root-to-root parent edges are emitted for both Type-C and
Thunderbolt entries only when the canonical parent path exactly matches one
unique canonical path in the same captured bus inventory. Ambiguous parent
matches are left unresolved. These edges describe the observed sysfs device
hierarchy; they do not assign router/device semantics, establish a tunnel,
or prove a display route. A parent edge is emitted only when that parent was
itself observed, so a truncated or partially unreadable subtree cannot
create a dangling verified edge. Nested scan diagnostics are copied into the graph
with their domain, root-entry index and relative path. The graph now emits conservative Type-C semantic role candidates from
the kernel sysfs ABI. A port is identified by its `port_type` attribute;
a cable by `plug_type`; and a partner by partner identity attributes only
when its canonical sysfs parent is an observed port. A plug is identified
by its alternate-mode count only when its canonical parent is an observed
cable. These root-to-root relationships use the kernel device hierarchy,
not directory-name parsing. Alternate Mode devices are identified by SVID
on their own device directory, and each `modeN` child group is retained as
a separate activation observation using its `active` attribute. Missing or
unreadable activation remains unknown; malformed values are retained as
invalid rather than converted to active or inactive. An SVID identifies a
registered Alternate Mode device but does not prove that the mode is entered
or that a video path is usable. The scanner still does not connect these
observations to DRM.

Thunderbolt observations now retain per-node authorization state and
directional link data. For each attribute, the observation distinguishes
successful values, an absent attribute and a read failure: failed reads are
preserved as per-field diagnostics rather than silently converted to
absence. Authorization is emitted only when the attribute was part of the
captured observation. A read failure produces an unknown authorization
state with its error retained; it cannot be interpreted as unauthorized.
The `authorized` attribute is interpreted only as Thunderbolt device
authorization (the kernel documents it in relation to PCIe device
availability/tunneling); it is not treated as proof that DisplayPort
tunneling is present, absent or blocked. Directional RX/TX speed and lane
counts are retained independently, including independent read errors,
because the kernel reports speed per lane; AureaOS must not present either
value as aggregate bandwidth without a separate checked calculation and
link context. Connected-device
identity is classified only when both `device_name` and `vendor_name` are
observed. USB4 port candidates require the `usb4_portX` sysfs entry together
with one or more of its documented `connector`, `link` or `offline`
attributes. USB4 port `link` values are now captured as a typed, per-port
observation: `usb4`, `tbt`, and `none` remain distinct, while missing,
unreadable and unrecognized values remain unknown or invalid with their
raw evidence/error preserved. This reports the kernel's current USB4 port
link mode only. It is not a negotiated bandwidth record and does not prove
a DisplayPort tunnel, a particular display stream, or a DRM connector route.

These observations do not yet establish a router-to-port graph,
a DP tunnel, or a route to a DRM connector.

The optional `usb4_portX/connector` entry is a kernel-provided symlink,
not a text capability attribute. The scanner preserves its raw link target
and separately resolves its canonical target; it does not attempt to read
the symlink as a regular text file. When that target exactly matches the
canonical path of an entry in the same Type-C observation, the transport
graph emits a `ThunderboltUsb4PortTypecConnector` relation with
`KernelSysfsConnectorSymlink` provenance. This is an explicit kernel
relationship, not a name-based join. Ambiguous canonical targets do not produce an edge: the graph records an ambiguity diagnostic instead. A successfully resolved connector symlink whose target is not present in the captured Type-C inventory is retained as an unresolved-join diagnostic, and canonicalization failures are recorded separately. Type-C root-to-root parent joins use the same unique-match rule; they never select the first of multiple matching entries. The relation is absent when the
symlink is unavailable, unreadable, unresolved or unmatched; that absence
does not mean the physical connector is absent. Root `usb4_portX` entries
are classified using their own `link`/`offline` evidence, while nested
entries retain their relative-path scope. This join identifies the Type-C
connector associated with a USB4 port only; it does not prove that a
DisplayPort tunnel is active or associate any DRM connector.

USB4 port operational state is captured separately from the port's
`link` mode. The typed `offline` observation distinguishes online, offline,
unknown/read-failed and invalid values. An offline port is not treated as an
absent connector, and an online port does not prove that a display tunnel is
present or active.

For nested `domainX` entries, the graph also captures the kernel `security`
attribute as a domain-scoped policy observation (`none`, `user`, `secure`,
`dponly`, `usbonly`, `nopcie`, unknown or invalid). The observation retains
the raw value and any read error. Domain security is not copied onto individual
devices: in particular, an authorization value of zero is not evidence that a
DisplayPort path is unavailable. A security policy that permits or configures
DisplayPort tunnelling still does not prove that a particular tunnel is active
or connected to a DRM output; that requires separate route evidence.

For Type-C DisplayPort Alternate Mode, the graph now reads the driver's
nested `displayport` ABI directory and preserves three independent reports:
the active `configuration` (USB/source/sink, with the full supported-choice
list), HPD state, pin-assignment choices and active assignment, and the
lifetime IRQ_HPD event counter. Pin assignment is parsed using the same
bracketed-active convention as configuration. The IRQ counter is retained as
an unsigned count only when parsing succeeds, while its raw value and any
read error remain available. The configuration parser recognizes
the kernel ABI's bracketed active choice; missing, malformed and failed reads
remain distinct. A configuration of `USB` is not treated as an exited
Alternate Mode: mode activation remains a separate Type-C `active` observation.
HPD and pin assignment are supporting link evidence, not proof of a DRM output
association or of a successfully trained end-to-end video link.

Thunderbolt router candidates are now classified conservatively when
an `usb4_portX` entry has exactly one observed canonical parent among the
Thunderbolt bus entries. The router candidate points to that parent entry and
carries `Usb4PortChildHierarchy` provenance. The graph also emits the
typed `ThunderboltRouterUsb4Port` edge, while retaining the generic canonical
parent edge. When both endpoints of a canonical parent edge are independently
classified router candidates, the graph additionally emits
`ThunderboltRouterChildRouter`; this permits multi-hop router chains without
promoting an ordinary connected device to a router. Multiple matching parents
remain diagnostics and produce neither a router classification nor a typed
router-to-port edge. This establishes
only the router-to-port containment exposed by the kernel device hierarchy. It does
not infer whether the router is the host router or a device router, whether
the port is upstream or downstream, whether a cable/link is active, or
whether any DisplayPort tunnel exists. Port link mode and operational state
remain separate observations, and tunnel/route claims still require their
own explicit evidence.

The per-connector DRM sysfs resolver also preserves the optional kernel
`typec_connector` symlink exposed by DRM connector devices. Its raw target
and canonical target are retained independently from the DRM connector's own
canonical path. The kernel creates this relationship only when platform
firmware can describe the physical connector mapping; its absence is therefore
unresolved evidence, not proof that the output is not Type-C. For a uniquely matched DRM-to-Type-C connector, the same batch also
extends the join through graph relations of kind
`ThunderboltUsb4PortTypecConnector`. The resulting DRM-to-USB4 observation
retains every matching USB4 port entry index rather than assuming a one-to-one
mapping. Its states distinguish a matched USB4 relation, no observed USB4
relation, an unavailable transport graph, and a non-unique DRM-to-Type-C join.
The USB4 indices are scoped to the same transport observation revision.
The KMS graph layer also exposes a pure two-observation relation diff.
It resolves observation-scoped entry indices to canonical sysfs paths before
comparison, so directory enumeration reorderings do not appear as hotplug.
Added and removed nodes and same-domain hierarchy edges are reported
separately for Type-C and Thunderbolt. Node identities use canonical sysfs
paths and are scoped by transport domain; they are not user-facing persistent
hardware identities. If either scan root is unavailable, or if root/nested
canonicalization, nested enumeration, or the bounded nested traversal
limits are incomplete, that domain is marked non-comparable and no mass
removal/addition is fabricated. Depth/entry-limit truncation is surfaced as a
path-scoped diagnostic rather than silently presenting a partial hierarchy as
complete. Node inventory
comparison is also kept separate from relation comparison: if graph-level
ambiguity or diagnostics exist for a domain, node additions/removals can still
be reported from complete scans, but relation additions/removals are withheld
and `relations_comparable` is false. Cross-domain
DRM-to-Type-C joins are intentionally excluded from this KMS-level diff and
remain owned by the Display topology coordinator. This is a relation delta,
not yet a policy decision to reconfigure a display route.

A KMS `TransportTopologyTracker` now owns the accepted previous Type-C and
Thunderbolt captures and their graph. Its first observation establishes a
baseline; later observations produce a node/relation delta and replace the
baseline only after accepting a strictly newer revision. Repeated or
out-of-order revisions are rejected without rolling back the accepted state.
The tracker can be reset when its owning monitor is deliberately restarted.
It remains a read-only lifecycle tracker: it does not schedule DRM work, alter
routes, or own device resources.

The composition-owned `DisplayTopologyOwner` now retains one tracker for its
worker lifetime and feeds it the same global Type-C/Thunderbolt graph captured
for each complete Display observation batch. The resulting optional lifecycle
update is carried inside `DisplayTransportTopologyObservation`, alongside the
exact scan revision and raw scan results. A failed scan does not advance the
tracker or fabricate a delta; the next successful graph is compared with the
last successfully accepted graph. Tracker revision rejection is preserved as
a typed collection failure rather than silently discarding stale state.

`DisplayTopologyObservationBatch` exposes read-only accessors for a compared
transport delta and for Thunderbolt node/relation comparability. A baseline
returns no delta; unavailable scans likewise return no delta. Callers must
check node and relation comparability independently. These accessors expose
observed changes only: they do not authorize connector disable, output
retirement, route replacement or DRM atomic commits. Those decisions remain
inside the existing Display transition and per-device resource lifecycle.

The Thunderbolt scanner captures each `usb4_portX/connector` symlink as a
separate raw target and canonical target, preserving read and resolution
failures independently; the graph joins only a uniquely resolved target to
one entry in the same Type-C inventory. A missing connector symlink is not
converted into a guessed relation. No observed USB4 relation does not prove
that the physical connector lacks USB4 or Thunderbolt; it means only that this
kernel observation did not expose the required connector symlink relation. This remains topology evidence and
does not establish an active DisplayPort tunnel or a trained video link.

The global topology batch now compares this canonical target against its
single Type-C inventory revision and records a per-DRM-connector join outcome:
matched, unmatched, ambiguous, symlink unavailable/read-failed, target
resolution failed, DRM sysfs unavailable or Type-C inventory unavailable.
Matching Type-C entry indices remain scoped to that transport revision; no
persistent identity is derived from them. Multiple matches are retained as
ambiguity rather than selecting one entry.
This capture is
not yet a published cross-subsystem join: the topology owner must correlate
the canonical target against the same transport observation revision, retain
missing/ambiguous/stale outcomes, and allow multiple DRM outputs to reference
one physical transport where kernel evidence supports it.

This integration deliberately does not correlate a Type-C port or Thunderbolt
router with a DRM connector. It does not infer DisplayPort Alt Mode from a
generic DRM USB interface, infer an active alternate mode from SVID/mode
presence alone, or infer that a Thunderbolt router carries a display. The
next correlation layer must be based on explicit kernel topology relationships
and preserve unresolved/ambiguous joins. Dock topologies must allow one
physical transport path to fan out to multiple DRM connectors; a one-to-one
port/connector mapping is not valid as a general model.

The observation is currently diagnostic input carried by the global batch.
It does not change `DisplayConnector` classification, publish USB-C outputs,
enable a display transport, or claim end-to-end USB-C/Thunderbolt video
support. Snapshot freshness and invalidation on hotplug/dock reconfiguration
must be enforced before any future correlation is consumed by mode selection
or scanout planning.


## Forward-compatible display technology coverage

AureaOS targets a technology-independent Display architecture. Linux DRM/KMS,
sysfs and the available kernel drivers are hardware access mechanisms; they
must not define the limits of the public capability model or freeze the
supported technology generation. New standards must be addable without
replacing the output identity, topology, mode-selection or scanout ownership
model.

### Transport and connector families

The discovery and capability model must keep physical connector, transport,
video protocol, negotiated link and sink as separate facts. At minimum, the
implementation roadmap covers:

- Native DisplayPort, including DisplayPort 1.x and 2.x, UHBR10,
  UHBR13.5 and UHBR20, DP40/DP54/DP80/DP80LL cable classes, MST and
  multi-display topology.
- DisplayPort over USB Type-C Alt Mode, including lane assignment,
  orientation, pin assignment, partner and cable evidence, and coexistence
  with USB data and Power Delivery.
- USB4 and USB4 Version 2.0, including tunneled DisplayPort and PCIe,
  dynamic bandwidth allocation, asymmetric high-bandwidth operation where
  negotiated, routers, retimers, docks and multi-hop topology.
- Thunderbolt 3, 4 and 5, including backward compatibility, tunneled
  DisplayPort, PCIe, router chains, certified cable/link properties,
  Bandwidth Boost and multi-display docks. Thunderbolt 5's published
  80 Gbps symmetric mode and up-to-120 Gbps video-oriented Bandwidth Boost
  must be represented as distinct negotiated link states, not as a fixed
  property of every Type-C receptacle.
- HDMI 1.x, 2.0, 2.1 and 2.2, including TMDS/FRL link modes, negotiated
  bandwidth, cable capability, audio return/eARC where relevant to the
  display device model, and HDMI-specific gaming and latency features.
- Embedded DisplayPort generations and panel-side capabilities, including
  Panel Replay and panel power-saving behavior.
- Legacy DVI, VGA and other interfaces as compatibility transports, without
  allowing them to constrain the newer protocol model.

A Type-C receptacle is not itself a video protocol. USB-C video may use
DisplayPort Alt Mode, USB4 tunneling, Thunderbolt tunneling or a conversion
device. Discovery must identify the actual route and preserve uncertainty;
connector shape or generic DRM interface values are not sufficient evidence.

### Link, image and presentation capabilities

The capability model must be extensible and distinguish advertised,
implemented, negotiated, active and policy-permitted states. The target
coverage includes:

- Link training, lane count, per-lane rate, coding efficiency, link
  generations, retimers, signal integrity and cable certification.
- Display Stream Compression (DSC), Forward Error Correction, chroma
  subsampling, RGB/YCbCr, 4:4:4/4:2:2/4:2:0, bits per component and
  colorimetry, with bandwidth calculations based on the complete timing.
- Adaptive-Sync / VESA AdaptiveSync, AMD FreeSync, NVIDIA G-SYNC-compatible
  paths where independently verified, HDMI VRR, low-framerate compensation
  and panel self-refresh/replay. Branding must not substitute for the
  underlying negotiated capability.
- HDR10, HDR10+, HLG, scRGB, HDR metadata transport, BT.2020, PQ and
  luminance metadata; future HDR encodings must not require redesigning
  the transport model.
- Color pipeline and output formats, including 8/10/12/16-bit paths where
  supported, wide-gamut color, color-space conversion, transfer functions,
  degamma/gamma, CTM and per-plane color processing.
- High refresh rates, ultra-high resolutions, multi-stream/multi-monitor
  operation, clone groups, tiled displays and exact rational refresh timing.
- HDCP and other content-protection states as separately negotiated
  security capabilities, never inferred from connector type.
- Audio carried by display links, with its capabilities and lifecycle kept
  distinct from video scanout.

### Evidence and capability states

Every capability must retain its source and scope: GPU/engine, connector,
transport, cable, retimer, dock/router, link, sink, CRTC, plane, color
pipeline or active composition. The resolver must distinguish at least:
unknown, advertised, supported-by-component, negotiated, active, blocked,
unsupported, stale, conflicting and failed-to-observe. A capability is
effective only when every required element of the active end-to-end path
supports it and the relevant policy allows it.

Bandwidth and mode selection must account for the actual negotiated link,
lane allocation, encoding overhead, DSC state, chroma format, bit depth,
HDR metadata and concurrent tunneled traffic. A headline standard maximum
must never be copied into a device capability record. USB4/Thunderbolt
bandwidth is shared and dynamic; a dock's display outputs may fan out from
one transport and compete for the same upstream resources.

### Implementation sequence and compatibility boundary

1. Preserve raw transport topology and DRM connector evidence, with a
   worker-wide observation identity and hotplug invalidation boundary.
2. Build typed Type-C, USB4 and Thunderbolt relationship discovery, including
   ports, partners, cables, alternate modes, routers, ports and retimers.
   Keep unresolved and ambiguous joins explicit.
3. Add a protocol-neutral negotiated-link record and transport-specific
   detail records. Do not overload DisplayConnector with protocol versions.
4. Expand EDID/CTA and DisplayID parsing with bounded extension traversal,
   checksums and explicit partial/unsupported diagnostics.
5. Add GPU/display-engine, encoder, connector, CRTC, plane and color-pipeline
   capability providers with generation-bound provenance.
6. Implement link training and bandwidth negotiation through the appropriate
   hardware/firmware interfaces, retaining safe rollback and recovery paths.
7. Feed only verified active-path capabilities into the existing native mode
   catalog and automatic/manual policy. Select the best mutually supported
   mode without fabricating support or silently degrading image quality.
8. Add group-aware multi-output planning, dock hotplug/reconfiguration and
   resource retirement before enabling advanced clone/MST topologies.
9. Add compatibility adapters for older hardware and drivers. Missing newer
   support must degrade explicitly and safely; it must not prevent the
   compositor from using valid older modes.

This roadmap is a target architecture, not a claim that every protocol is
already implemented or available on every GPU, monitor, cable or dock.
AureaOS can own the policy, discovery contracts, orchestration, validation,
fallback and user experience, but physical link features still require
compatible hardware, firmware and a functioning low-level access path.
No kernel version or connector marketing label alone proves end-to-end
support. No test, build, CI, ISO or hardware validation is implied by this
document.


### DRM-to-Type-C-to-USB4 correlation cardinality

The composition join preserves the cardinality of each correlation stage.
A DRM connector is considered joined to Type-C only when its canonical
kernel symlink target matches exactly one entry in the same Type-C scan.
The extension from that unique Type-C entry to USB4 likewise counts the
matching `ThunderboltUsb4PortTypecConnector` relations: zero matches is
`NoObservedUsb4PortRelation`, one is `Matched`, and more than one is
`AmbiguousUsb4PortRelation`. The latter retains all matching snapshot-local
entry indices for diagnosis; it must never be reduced to the first match.

All entry indices remain scoped to the transport observation revision.
Neither a unique DRM-to-Type-C join nor a unique Type-C-to-USB4 join proves
that a DisplayPort tunnel is active, that a Thunderbolt/USB4 path is carrying
the display stream, or that a DRM connector should be disabled or reconfigured.
The current worker still does not call `collect_complete_input`; this
correlation remains an observation boundary until authoritative Display
settings/policy inputs and worker orchestration are connected. No DRM action
may be inferred from these joins alone.

The current `composition/worker_entry.rs` owns Session admission, DRM hotplug
reconciliation and serialized teardown/recovery. It does not yet own a
post-dispatch Display topology reconciliation pass. In particular, it does not
collect a complete set of per-device discovery snapshots and KMS allocations,
select modes from an authoritative settings policy, prepare/admit a global
transition, or publish a reconciled output batch. The topology APIs and group
resource coordinators therefore remain deliberately uncalled from the worker.
The next integration must first establish the settings-to-policy input and the
worker-owned reconciliation cadence; it must not invent default mode policy or
treat a hotplug event as sufficient evidence for a complete topology snapshot.


The composition-level DRM/Type-C/USB4 join now also retains the nested
DisplayPort Alt Mode observation-node locators associated with its uniquely
matched Type-C entry. It gathers the nodes represented by configuration, HPD,
pin-assignment and IRQ_HPD observations, deduplicates them, and keeps their
transport revision scope. This is a locator bridge to the already captured
evidence, not a synthesized DisplayPort status: missing attributes remain
missing, read errors remain in the graph observations, and multiple USB4
matches remain ambiguous. HPD assertion, an active Alt Mode configuration,
or a pin assignment still cannot independently prove a trained tunnel or
identify the DRM scanout route.

### Composition topology module ownership

The composition topology implementation is split by responsibility under
`components/aurea-desktop/src/composition/display/topology/`. The
`manager.rs` module owns the global output registry and immutable global /
per-device planning boundary. The `batch.rs` module owns the complete
worker-wide observation batch and the typed errors for validating and
collecting it. Transport scan lifecycle is owned by
`transport/manager.rs`, the transport observation value by
`transport/observation.rs`, and DRM-to-Type-C-to-USB4 correlation by
`transport/correlation.rs`. These boundaries keep observation data and
collection failures out of the global registry/planning manager; they do not
change runtime orchestration or imply that the worker consumes the batch.

The admission module is also the single owner of rollback for admitted,
unsubmitted per-device topology transitions. Resource installation paths
reuse that operation rather than maintaining independent rollback loops.
Both ordinary route-resource installation and group-aware scanout installation
prevalidate the complete device batch before mutating transition slots, and
preserve rollback failures as part of their typed error results. This shared
rollback operation does not submit KMS work.

## Mandatory module-first implementation rule

Every new AureaOS functionality, regardless of subsystem or size, starts
with a dedicated directory and an explicit manager/coordinator boundary.
Implementation files are then added incrementally inside that directory,
each with one responsibility, and wired through the manager. New functionality
must not be introduced as an isolated function in an unrelated existing file
or as an expanding block inside a monolithic manager. The manager owns
coordination and public/internal module wiring; focused files own their
individual implementation responsibilities. This is a mandatory project-wide
architecture rule, not an optional refactoring preference.

### Complete batch failure rollback boundary

Both route-resource and group-scanout installation now use one outer failure
boundary around the complete operation. Every error returned by structural
validation, exact-plan prevalidation, or per-device installation is wrapped
with the result of one reverse-order rollback attempt over the full admitted
transition list. Rollback failures remain attached to the original typed
batch error rather than being discarded or replacing its cause. The inner
installation routines do not perform a second rollback, preventing duplicate
abort attempts on the same transition. This preserves the distinction between
resource preparation/ownership recovery and KMS submission: these batch
installers still do not submit a DRM atomic request and do not claim a
cross-device atomic commit.

### Physical scanout-group coordination boundary

The Desktop composition layer now has a dedicated
`topology/scanout_groups/` module tree. Its `manager.rs` coordinates
value-only physical group transition planning and exact membership binding;
`transition.rs` delegates the group delta derivation to the native Display
transition model; and `membership.rs` binds target memberships through the
native publication preflight. The coordinator does not invent output IDs or
generations and does not allocate or transfer framebuffer/mode-blob ownership.

This is an architectural seam, not a completed runtime migration. The worker
has not yet been switched to prepare and install group-aware resources, and
the coordinator is not evidence that clone presentation is operational.
Physical resource preparation, publication, presentation completion and
confirmed-detach retirement must still be connected through the existing
per-device Display runtime in their serialized order. Until that integration
is complete, the route-centric path remains the active composition path and
clone support remains unavailable end to end.


### Durable physical-monitor preference owner

The Display domain now has a dedicated `preferences/` folder and
`DisplayPreferencesManager`, backed by the shared `aurea-storage` contract.
The manager owns a versioned per-monitor record keyed only by
`DisplayIdentityEvidence::persistent_unit_key()`: manufacturer, product code
and serial-qualified unit identity. Connector paths, `DisplayId`, DRM object
IDs, discovery revisions and native mode indices are not serialized.

The first record schema covers enabled state, logical position, fractional
scale, an optional explicit mode expressed as width/height/refresh millihertz,
and refresh policy. Record decoding is bounded and rejects unknown versions,
invalid values and malformed identities. Writes and removals commit through
Aurea Storage before the in-memory snapshot is changed.

This is the durable per-monitor storage foundation, not a complete Settings
provider or automatic restore pipeline. Duplicate live physical keys must
still be rejected by the existing identity resolver before applying a record.
Global primary-display/layout ordering, clone-group persistence, HDR policy,
and the adapter from the public `DisplayConfiguration` contract remain
unimplemented; transient IDs are deliberately not used as substitutes.


The preferences folder now also contains a dedicated `resolution/` manager.
It resolves saved serial-qualified physical-unit keys against one supplied
current-output identity snapshot and returns explicit `Matched`, `Missing`
or `Ambiguous` outcomes. Duplicate keys are counted across the complete
supplied list, including outputs on different DRM devices. Outputs without
serial-qualified EDID identity are not candidates for unattended restoration.

The resolver is pure planning: it does not apply modes, enable outputs, change
layout, or mutate the live output registry. Its caller must provide a complete
current identity observation before using a `Matched` result. The storage
loader also fails closed when the bounded prefix scan reaches its record cap,
because the Storage scan contract has no continuation token and a full page
cannot prove that the loaded preference inventory is complete.


### Persistent global layout and clone membership

The preference owner now stores global layout metadata in a separate versioned
record, committed independently and atomically as one Storage transaction.
The record contains the primary monitor's stable physical-unit key and clone
groups whose members are canonical, sorted physical-unit keys. It does not
persist runtime `DisplayId`, numeric clone-group IDs, CRTC identities,
connector paths or device-generation values.

Per-monitor position, enabled state, fractional scale, mode and refresh policy
remain in their existing individual records; the global record deliberately
does not duplicate those fields. Clone groups reject fewer than two members,
duplicate members, non-canonical membership order and overlapping membership
between groups. The codec also applies explicit bounds to group count,
members per group, key length and total record size.

This adds durable representation only. It does not restore a clone group or
apply a primary/layout configuration. A future restore coordinator must first
resolve every referenced physical key against a complete current identity
snapshot and refuse automatic application when any member is missing or
ambiguous. Settings provider wiring and runtime clone presentation remain
separate unfinished integration work.


### Persistent layout resolution and referential integrity

The preferences resolution tree now has a separate layout resolver. It resolves
the saved primary monitor and every member of every saved clone group against
one supplied current identity inventory. Each physical key yields an explicit
Matched, Missing or Ambiguous result; a clone group is Complete only when all
members match uniquely. The resolver is planning-only and never applies a
configuration.

Persistent layout references are checked against the saved monitor preference
inventory when the archive is opened or a layout is replaced. Removing a
monitor preference also removes a primary reference and any clone group that
contains that monitor in the same Storage write transaction. This prevents
dangling references from making the archive fail on its next open.

Clone membership bounds follow the current shared product policy of at most
four active outputs. This is a persistence bound, not a claim that four-output
clone groups are supported by the runtime. Missing or ambiguous identities
still block unattended restoration, and the Settings adapter / runtime apply
pipeline remain unconnected.


The layout resolver also consults each referenced monitor's saved enabled state.
A physically matched but intentionally disabled monitor is reported as
Disabled, not Matched; a clone group containing such a member remains
Incomplete. This keeps identity resolution separate from the decision to
reactivate an output and prevents a saved clone relation from implicitly
turning a disabled monitor back on.


### Capability-checked preference application planning

A dedicated `preferences/application_plan/` coordinator now translates durable
monitor preferences into a candidate `DisplayConfiguration` without applying
it. The planner requires a unique serial-qualified identity for every
connected descriptor, rejects duplicate runtime IDs and refuses to proceed
when a connected output has no saved preference. Explicit modes must exactly
match the descriptor's currently advertised supported-mode list. Scale values
are validated through the public DisplayScale constructor; fixed refresh
requires an explicit mode, and PreferVariable requires verified runtime VRR
capability rather than sink marketing declarations.

The candidate is validated against the public DisplayConfiguration invariants
before it is returned. The planner does not mutate Display state, submit KMS
requests, persist changes or call a DisplayManager implementation. It also
returns CloneRestoreNotRepresentable when persistent clone groups are present:
the current public DisplayConfiguration / DisplayLayout contract has no
physical clone-group field, so silently dropping or partially restoring those
relations would be unsafe. This is a deliberate boundary until clone-group
application is exposed as a transactional Display API.

This is a preparation layer only. Concrete Storage backend injection, Settings
provider wiring, runtime DisplayManager implementation and actual application
remain separate integration work. No tests, builds, CI, ISO or hardware
validation are implied.


### Prepared-plan inventory freshness

A prepared preference application plan now retains a canonical, order-independent
copy of the exact source inventory used to derive it: runtime display IDs,
connection state, advertised mode lists, verified capability values and
physical identity evidence. Before a caller may hand its candidate configuration
to the Display service, it must obtain a fresh complete inventory and call
`validate_current_inventory`. Any difference returns the typed
`StaleInventory` outcome and requires preparation to start again.

This check deliberately compares the complete supplied inventory, including
disconnected descriptors, rather than only the outputs selected for activation.
That prevents a plan from surviving a hotplug, identity change, mode-list
change or capability change unnoticed. Ordering differences alone do not make
a plan stale.

The check is a pre-application guard, not a lock held across the later service
call. The eventual DisplayManager integration must still serialize inventory
reconciliation and configuration application under one owner so a hotplug
cannot race between freshness validation and commit. The current public
`apply_configuration` contract accepts a configuration value rather than a
prepared plan, so this serialization boundary remains to be implemented with
the runtime coordinator. No application or KMS submission is performed by
the planner.


### Serialized preference application boundary

The preference application path now has a dedicated
`DisplayPreferenceApplicationCoordinator`. It performs the final exact
identity/capability inventory comparison against the prepared plan and then
hands the candidate configuration to a new required
`DisplayManager::apply_configuration_if_inventory_matches` operation.

The new service contract requires the implementation to compare the complete
expected descriptor inventory and apply the configuration while holding the
same serialized topology/configuration boundary. A separate snapshot followed
by the existing apply call is explicitly insufficient because it leaves a
hotplug race. Inventory mismatch returns `DisplayManagerError::StaleInventory`
and must leave the active configuration unchanged. The expected descriptor set
includes connection state, supported modes and verified capabilities.

The coordinator distinguishes stale-plan errors from service-side rejection
through `DisplayPreferenceCommitError`. It does not own hardware, acquire
device locks, submit KMS work or implement rollback itself; those operations
belong to the authoritative Display service implementation. No concrete
DisplayManager implementation currently exists in the repository, so the new
contract and coordinator establish the required seam but do not make Settings
restore operational. The runtime implementation must provide the atomic
recheck-and-apply guarantee before this path can be used.



### Runtime Display service ownership and thread boundary

The current source confirms that the authoritative runtime state is split by
responsibility and must remain so:

- `DisplayTopologyOwner` is the compositor-composition-wide owner of the
  logical `DisplayOutputRegistry` and transport topology. It does not own DRM
  descriptors, Session tokens, GBM/KMS managers, event sources or transition
  slots.
- Each `DisplayDeviceOwner` owns one Session-admitted DRM device and its
  `DisplayDeviceRuntime`. The runtime is held through `Rc<RefCell<_>>` and
  is accessed on the serialized compositor owner thread.
- `DisplayDeviceRuntime` remains the per-device authority for KMS generation,
  transition-slot and device-lifecycle state. A new settings service must not
  introduce a parallel generation or scanout owner.
- `DisplayTopologyOwner::collect_complete_input`,
  `prepare_complete_device_plans`, `admit_complete_device_plans` and the
  resource/group installation coordinators are preparation and transaction
  stages, not a production worker reconciliation path. The current worker
  still admits only the primary DRM card and does not call these complete
  multi-device stages.

The public `DisplayManager` trait is `Send + Sync`, while the compositor
runtime owners are intentionally thread-affine and use `Rc<RefCell<_>>`.
The trait must therefore not be implemented directly by a
`DisplayDeviceOwner`, `DisplayTopologyOwner`, or an object that exposes
their mutable runtime state across threads.

The intended boundary is a thread-safe service facade that owns only command
and reply channels plus subscription state. It submits a validated
configuration request to the compositor owner thread. That thread remains the
sole executor of inventory reconciliation, plan admission, KMS preparation,
submission, commit/rollback and publication. The facade returns the result
and forwards resulting Display events; it never receives DRM descriptors or
KMS resource ownership. The inventory comparison required by
`apply_configuration_if_inventory_matches` must occur on that same owner
thread immediately before the serialized transaction, not in the facade before
sending the command.

This is an ownership decision, not an implementation claim. The worker command
protocol, request/reply lifecycle, cancellation and shutdown behavior,
configuration transaction stages, and event publication still need to be
implemented. In particular, a request must not be reported as applied merely
because it was enqueued, and shutdown or a disconnected worker must resolve
pending requests with an explicit failure. Until those pieces and the complete
worker reconciliation path exist, the public DisplayManager contract remains
unimplemented and Settings application remains unavailable.



### Display command bridge: owner-thread integration decision

A source audit of the current Shell worker protocol adds an important constraint.
`CompositorWorkerContext` intentionally exposes lifecycle synchronization
(readiness, start gate, shutdown and teardown reporting) only. It must not
become a carrier for Display controllers, service managers or hardware
capabilities. The existing Shell recovery channel is also unsuitable for
ordinary Display configuration traffic: its commands are typed specifically
for teardown recovery and are processed only after the normal worker dispatch
has stopped.

The Display bridge must therefore be owned by Desktop composition and
registered as a normal domain source through the existing
`WaylandCompositorService::register_source` boundary. The intended flow is:

1. A thread-safe Display facade accepts a typed request and returns a request
   identity plus a reply receiver/future. Enqueueing is not success.
2. A bounded owner-thread source drains requests during the existing Calloop
   dispatch. It never blocks the event loop waiting for a Shell/UI caller.
3. The handler validates request identity, complete inventory revision and
   configuration against the current owner-thread state.
4. Only the owner thread invokes the existing topology and per-device
   transition/resource coordinators. DRM descriptors, Session tokens, KMS
   managers and resource guards never cross the channel.
5. The reply is sent only after the transaction has reached a defined terminal
   outcome. A failed apply reports the original failure and rollback outcome;
   it must not report success when only a command was queued.
6. On source removal or worker shutdown, every accepted but unfinished request
   receives an explicit worker-unavailable/cancelled result. A dropped reply
   receiver must not interrupt a transaction already in progress.
7. Display events are published only after the corresponding committed state
   change. Subscriber disconnection is isolated from transaction success.

The command channel must be bounded and apply backpressure rather than permit
unbounded memory growth. Request IDs must be monotonic within one bridge
instance, reject exhaustion, and prevent replies from being confused across
worker restarts. A bridge generation/instance identity must be included in
request correlation. The event stream needs bounded subscriber queues and an
explicit lag/resynchronization outcome; silently dropping a configuration
event would leave Settings with a stale view.

This bridge is not yet implementable as a complete `DisplayManager` because
two prerequisites are still absent in the current production path:

- The worker currently owns only the primary DRM card and has no authoritative
  provider that projects every connector into a complete
  `DisplayDescriptor` plus physical identity and settings policy. The existing
  capability snapshot is not a substitute: unpublished connectors do not yet
  have a runtime `DisplayId`, and the worker does not call the complete
  topology observation/planning/admission/resource pipeline.
- The current Display topology transition stages expose preparation, admission
  and resource installation boundaries, but the worker does not yet execute
  the complete ordered transaction through KMS submission, completion,
  publication and rollback for a global configuration request.

Accordingly, do not add a channel-only facade and call it a service, and do
not add a blocking `recv` to the compositor loop. The next code unit must
first establish the authoritative descriptor/identity/policy projection from
the existing Display registry and discovery evidence, including the first
publication path for newly discovered connectors. Only after that projection
has a concrete owner and revision contract should the command source and
`DisplayManager` facade be implemented together with the actual transaction
executor. This preserves the API's atomic inventory guard and avoids a hollow
service that can accept requests but cannot safely apply them.



### Published connector descriptor projection

The Desktop Display topology now has a focused
`topology/descriptor_projection.rs` adapter. It converts capability evidence
into public `DisplayDescriptor` values only when the exact connector already
has a committed `DisplayOutputRegistry` entry. It verifies the runtime ID,
device/connector pair and output generation against that registry before
publishing the descriptor projection.

The result deliberately has two partitions:

- Published descriptors paired with the physical identity evidence retained
  by the authoritative output registry. Settings resolution therefore uses
  the identity that was committed with the output, not a second EDID read or
  an unverified connector-path guess.
- Unpublished connector observations carrying device, connector, discovery
  revision, status and optional identity evidence. These remain discovery
  data and receive no provisional `DisplayId`.

The descriptor uses the exact discovery mode list and current mode. EDID
sink declarations remain in the sink-capability fields; effective VRR and HDR
remain unknown until a separate active-pipeline provider verifies them. The
connector display name uses the canonical sysfs connector label when present
and otherwise a neutral generic label; the numeric DRM connector ID is not
presented as a user-facing name.

This closes one narrow projection gap but does not yet create a complete
settings provider. The worker does not call the complete multi-device
observation pipeline, does not publish newly discovered connectors through
the full transaction, and does not provide authoritative per-connector
management/refresh/clone policy. The projection is therefore an available
composition adapter, not an active runtime inventory or a concrete
`DisplayManager`. It must be invoked only with a capability batch and
registry from the same serialized owner-thread observation boundary.


### Composition-owned entry point for new output publication

`DisplayDeviceOwner::publish_topology_outputs` now provides the Desktop
composition boundary for the already-existing
`DisplayDeviceRuntime::register_topology_outputs_batch` transaction. It
borrows the per-device runtime on the owner thread and delegates the exact
global topology input/plan pair to the native Display registration path.
That path validates route ownership, prepares the output batch, registers
output and presentation-target generations, registers KMS presentation
bindings, and publishes logical output records only after those steps
succeed; failures roll back unpresented KMS/generation registrations.

This wrapper is deliberately per-device and does not claim an atomic
multi-device publication transaction. The caller must retain the global
topology mutation window while publishing each device partition and must
not interleave a second discovery/reconciliation between plan preparation and
publication. A future complete worker integration still needs a defined
cross-device failure/recovery policy before it can call this method in a
multi-device loop. It also does not modeset, allocate framebuffers, install
scanout-group resources or activate scanout.


### Canonical route-plan to output-publication handoff

The publication entry point now consumes the same
`DisplayRouteTransitionPlan` produced by the global topology owner, rather
than requiring a separate `DisplayTopologyPlan` reconciliation. This removes
a split planning path: additions are converted into registrations only after
their connector identity, assigned CRTC, encoder, mode and clone-group data
are checked against the exact `DisplayTopologyInput` used for route planning.

`DisplayDeviceRuntime::register_transition_additions_batch` and
`DisplayDeviceOwner::publish_topology_additions` deliberately publish only
the additions partition. Reconfigurations and removals are not translated
into fresh registrations: they still require their dedicated transition,
confirmed scanout detach and resource-retirement protocols. A device-scoped
plan is rejected when sent to a different device owner.

This closes the earlier API mismatch between the global route planner and
the per-device publication entry point. It does not yet solve cross-device
commit recovery: publication remains a sequence of per-device transactions,
and if a later device fails after an earlier device has committed, the caller
must preserve the partial-commit evidence and perform a fresh complete
reconciliation. It must not pretend that the already-published outputs can be
rolled back by deleting registry entries.


### Complete-plan additions publication coordinator

A dedicated `topology/publication/` area now owns the composition-level
publication coordinator and its outcome types. The coordinator accepts the
complete global plan with its exact per-device partitions, the matching
complete topology input, the active device owners and one exclusive mutable
borrow of the shared output registry.

Before the first mutation it verifies one-to-one owner/plan coverage, rejects
duplicate owners and plans, and validates every device scope. It then
publishes only non-empty additions partitions in the deterministic order
captured by the complete plan. Each partition still delegates to that device's
existing Display/KMS transaction.

If a later device rejects publication, the error preserves the failed device,
the original failure and every earlier device's successfully published output
records. Those earlier commits are not rolled back by deleting registry
entries: KMS and generation authorities on those devices have already
committed their own records. The caller must stop the current batch, retain
the returned partial-commit evidence and perform a fresh complete
multi-device observation/reconciliation before any retry or compensation.

This coordinator is an explicit ordered partial-commit boundary, not a
cross-GPU atomic transaction and not yet a worker callsite. It does not
prepare or submit reconfiguration/removal transitions, modeset, allocate
framebuffers, or activate scanout. It also does not provide process-crash
durability for in-memory topology state.


Before the first per-device registration transaction, the publication
coordinator now preflights the topology-to-registration conversion for every
non-empty additions partition using the exact immutable input/plan pair.
Connector observation, physical identity, assigned CRTC and unique KMS route
mismatches are therefore rejected before any GPU publishes output identities.
This preflight does not reserve runtime slots or make device transactions
atomic: runtime-borrow failures, generation changes and per-device commit
failures can still occur during the ordered commit phase, and the partial
commit evidence remains mandatory.


The complete device-plan bundle now retains an exact clone of the
`DisplayTopologyInput` used to derive its global and device-scoped plans.
The additions publication coordinator compares the supplied input against
that retained value before validating owners or mutating the shared registry.
This prevents a caller from accidentally pairing a valid plan with a different
observation/allocation input, including when one or more device partitions
contain no additions. An empty owner/plan set remains a no-op.


The transition-admission boundary applies the same source-input binding as
publication: `admit_complete_device_plans` now requires the exact
`DisplayTopologyInput` supplied to planning and rejects a different input
before reserving any per-device transition slot. This keeps admission,
resource preparation and later publication from accidentally mixing separate
discovery/allocation snapshots. Admission remains pre-KMS and its existing
reverse-order rollback still applies only to unsubmitted transition slots.


## Registry revision freshness at transition admission

A complete topology plan now captures both its exact immutable
`DisplayTopologyInput` and the monotonic revision of the published
`DisplayOutputRegistry` used to derive the route diff. Before any per-device
transition slot is reserved, admission compares the captured revision with the
current registry revision. A mismatch is rejected as stale before the first
owner is mutated. This closes the gap where the discovery input stayed
identical while another output publication or retirement changed the logical
inventory underneath the prepared plan.

The revision is an optimistic freshness guard, not a lock or a cross-device
transaction. The owner-thread serialization boundary remains responsible for
preventing concurrent registry mutation between admission and subsequent
transition work.



### Discovery-time mode selection without provisional output identity

The desktop mode-selection path no longer requires a public
`DisplayDescriptor` for a connector that has not yet been published.
`select_display_mode_from_capabilities` accepts the supported-mode slice
from the exact native discovery catalog and a separate verified
`DisplayCapabilities` value. The existing `select_display_mode` entry point
delegates to the same policy implementation, so published and unpublished
connectors share one selection algorithm.

The Desktop adapter now binds each selection directly to
`DisplayNativeModeCatalog` created from the current device generation and
discovery revision. Its policy input carries only the explicit management,
requested-mode, refresh and workload context plus verified effective
capabilities. It does not carry a synthetic `DisplayId`, fabricate a public
descriptor, or treat EDID sink declarations as proof of effective VRR/HDR.

This removes the identity-cycle that previously blocked first-time
connectors: mode selection can happen before output registration, while the
public `DisplayId` remains allocated only by the existing output publication
transaction. It does not create the missing policy provider. The serialized
worker still needs an authoritative source for per-connector management,
requested mode, refresh policy, workload context and verified effective
pipeline capabilities. Until that source is connected, the complete
observation/planning path must not be activated with guessed defaults.



### Physical preference resolution before DisplayId publication

The Display preference resolver now has a connector-scoped entry point,
`DisplayPreferenceResolver::resolve_connectors`. It accepts the optional
physical identity evidence for each connector in one discovery snapshot and
returns results indexed to that exact input order. It does not require or
allocate a runtime `DisplayId`.

The result distinguishes four cases: one unambiguous saved match, a known
physical monitor with no saved record, duplicate/ambiguous physical identity,
and unavailable serial-qualified identity. Duplicate live identities and
duplicate saved keys fail closed as ambiguous; a connector without a usable
serial is not silently matched by connector path, DRM number or model name.

This closes the preference-resolution side of the pre-publication identity
cycle and gives the future policy provider an exact connector-index mapping.
It deliberately does not choose automatic defaults, activate disabled
monitors, infer VRR/HDR, or write settings. The worker still has no authorized
Display storage provider in its current composition contract, and
`CompositorCreateInfo` remains a transitional lifetime bundle rather than an
implicit storage dependency. Wiring persistence into the worker must wait for
the dedicated storage/composition boundary, not add another hidden dependency
to that legacy bundle.


### Explicit connector policy projection

Desktop composition now has a dedicated `topology/policy/` area with a
`DisplayPolicyProvider` and typed per-connector outcomes. The provider is a
pure projection: it receives the persisted preference snapshot, the exact
capability snapshot batch, and separately supplied effective pipeline
capabilities and workload context. All three connector-indexed inputs must
have identical lengths; the provider preserves the capability batch order and
uses the pre-publication physical identity resolver for preference matching.

The provider distinguishes ready, disabled, disconnected, needs-configuration,
identity-unavailable, ambiguous identity, incomplete clone membership,
unavailable effective capabilities/context, and invalid or unsupported
persisted mode policy. It validates scale and fixed-mode requests against the
exact connector mode list. Sink-declared EDID values are never promoted to
effective VRR/HDR capabilities. Missing live capabilities or workload context
remain explicit unavailable outcomes rather than fabricated defaults.

Persisted clone-group membership is represented only by its index in the
saved logical layout. This index is deliberately not a KMS clone-group ID:
physical clone membership can span device owners, while the current KMS route
allocator consumes device-local clone identifiers. A later clone planner must
resolve the logical group into a valid same-device scanout group or a
cross-device composition strategy before any route allocation uses it.

This provider is not yet a worker callsite and does not open storage. The
worker still has no authorized Display storage provider, and its current
observation method expects mode policies before it performs discovery. The
next integration stage must establish one discovery revision as the shared
input to capability projection, preference resolution, policy projection and
mode allocation; it must not discover twice and accidentally combine different
revisions. The existing topology planner also does not yet model a connected
but user-disabled output as a distinct desired state. Therefore the provider's
Disabled outcome must not be silently converted into connector removal or
passed through the current all-connected mode-choice path. A dedicated
disable/reconfiguration transaction is still required before disabled
preferences can be applied operationally.


### Reusable snapshot-bound observation pipeline

The per-device Display owner now exposes
`prepare_topology_observation_from_snapshot(snapshot, generation, policies)`.
It accepts the exact immutable discovery snapshot and device generation
captured by `discover_topology_snapshot`, validates that the snapshot belongs
to the owner and that its generation is still active, then performs capability
projection, mode selection and KMS route allocation without running discovery
again. A generation mismatch is reported explicitly as
`StaleDeviceGeneration`.

The existing `prepare_topology_observation(policies)` remains as a compatibility
entry point: it captures one snapshot and delegates to the snapshot-bound
pipeline. This creates the required seam for a future policy flow to resolve
physical preferences and effective capabilities against one discovery revision,
then feed the resulting mode policies back into the same snapshot. It does not
yet connect `DisplayPolicyProvider` to the worker or provide the missing
persistent-storage composition boundary.


### Explicit per-device discovery stage

Discovery is now represented by a dedicated `DisplayDeviceDiscoveryStage`
under `topology/discovery/`. The stage owns the immutable DRM discovery
snapshot, the active device generation captured with it, and the capability
projection derived from that exact snapshot. Its stateless
`DisplayDiscoveryCoordinator` performs only the projection; it does not open
devices, read settings, select modes, or allocate KMS resources.

The per-device owner exposes `discover_topology_stage()` and
`prepare_topology_observation_from_stage(stage, policies)`. This separates
the capture boundary from the policy/allocation boundary and allows a future
composition coordinator to resolve preferences against the retained capability
batch before consuming the stage. The second phase verifies device identity
and active generation, then selects modes and allocates routes from the same
snapshot. The older snapshot-based and policy-first entry points remain
compatibility paths.

The stage currently carries sink facts and discovery provenance only. It does
not manufacture effective pipeline capabilities or policy context; those
inputs must still come from their authoritative providers. The global
collection path has not yet been switched to this staged flow.


### Complete worker-wide discovery collection boundary

The discovery coordinator now exposes `collect_complete_batch(owners)`, also
reachable through `DisplayTopologyOwner::collect_discovery_batch(owners)`.
It captures exactly one `DisplayDeviceDiscoveryStage` per supplied active
owner, rejects duplicate device identities, and returns a deterministic
device-identity-ordered `DisplayTopologyDiscoveryBatch`.

This collection stage intentionally stops before preference resolution, mode
selection, and KMS allocation. Each entry retains its original snapshot,
device generation, and capability projection. The batch does not invent
effective pipeline capabilities, workload context, or missing monitor
preferences. Those must be supplied by their authoritative composition
providers before a stage is consumed by
`prepare_topology_observation_from_stage`.

The existing `collect_complete_input` path remains unchanged for compatibility
and still uses the policy-first per-device observation path. The new global
discovery boundary is therefore available, but not yet the active worker
pipeline. The next integration step must provide one coherent preferences
snapshot plus explicit effective-capability/context inputs, resolve decisions
against the complete batch, and only then prepare per-device allocations.


### Complete-batch policy resolution

A dedicated `DisplayTopologyPolicyCoordinator` now resolves one
`DisplayPreferencesSnapshot` against the complete
`DisplayTopologyDiscoveryBatch`. Its input evidence is explicitly keyed by
`(device identity, connector ID, discovery revision)`; positional alignment
alone is not trusted across devices or revisions.

Every discovered connector must have exactly one evidence entry. An entry may
explicitly carry unavailable effective capabilities or policy context as
`None`; omission, duplication, and evidence for undiscovered connectors are
structural errors. The coordinator flattens connector snapshots in the
deterministic discovery-batch order, calls the existing pure
`DisplayPolicyProvider` once for the complete set, then restores device and
revision provenance on every decision.

This is still a pure composition boundary: it does not open preference
storage, infer effective capabilities from EDID, invent workload context,
select modes, or allocate KMS resources. It also deliberately does not convert
logical persisted clone-group indices into KMS clone-group identifiers. The
next stage must define how Ready decisions become per-device executable mode
policies, and how disabled/unconfigured connectors enter a dedicated
reconfiguration path without being misrepresented as disconnected.


### Policy execution partition: Ready, Disabled and deferred

A dedicated policy execution partition now separates global policy decisions
into three non-interchangeable collections:

- `ready`: executable `DisplayConnectorModePolicy` values, bound to device
  identity and discovery revision;
- `disabled`: explicit `DisplayConnectorDisableIntent` records;
- `deferred`: all other decisions, including unconfigured/ambiguous
  identities, unavailable effective capabilities or context, invalid persisted
  values, incomplete clone groups, and Ready decisions that still reference a
  logical persisted clone-group index.

The conversion never maps a persisted clone-group index to a KMS clone-group
identifier. Such decisions remain deferred until a dedicated clone planner
produces a verified device-local KMS group identity.

A disable intent is deliberately only an intent record. It does not remove a
Display output, mark a connector disconnected, retire framebuffer resources,
or execute scanout disable. The existing per-device validated scanout-disable
transaction remains the only physical detach boundary. A later coordinator
must resolve the intent against the current output registry, validate the
complete affected output set, and invoke that transaction explicitly.

This partition does not yet replace the legacy policy-first collection path or
feed mode selection/allocation. It establishes a safe conversion boundary
without allowing Disabled or deferred connectors to accidentally enter the
all-connected mode-selection path.


### Resolving disable intents against published output generations

The policy execution boundary now has a second, read-only resolution step.
It matches each `DisplayConnectorDisableIntent` against the current
`DisplayOutputRegistry` using the exact physical pair
`(DrmDeviceIdentity, DrmConnectorId)`.

The result is partitioned by DRM device and contains only the currently
published `(DisplayOutputId, output_generation)` pairs eligible to be passed
to that device owner's existing scanout-disable preparation boundary.
Connectors with no published output are reported separately as
`already_unpublished`; they do not produce an empty or guessed KMS request.
Duplicate intents and multiple published outputs for one physical connector
are rejected.

The discovery revision remains provenance for the policy decision. It is not
compared with the Display output generation: these counters describe different
lifecycles and are not interchangeable.

This resolver is read-only. It does not call
`prepare_published_scanout_disable_batch`, submit an atomic commit, consume
detach evidence, retire framebuffers or mode blobs, or mutate the output
registry. Those operations remain owned by the per-device owner and its
validated retirement sequence. A later orchestration step must also revalidate
the registry revision and exact output generations immediately before physical
preparation/submission to close the gap between this resolution and execution.


### Device-owner execution of a resolved disable batch

A resolved per-device output set can now be executed through the exact
`DisplayDeviceOwner` that owns the matching Session-admitted DRM descriptor.
The topology owner selects only the group whose `DrmDeviceIdentity` equals
the supplied owner identity; other device groups are not touched.

The device owner performs the sequence as one orchestration boundary:

1. Validate the selected published output IDs and generations against the
   current registry and derive the affected CRTCs.
2. Capture fresh physical scanout state from the admitted descriptor.
3. Build the complete CRTC-scoped disable request and perform KMS
   `TEST_ONLY` validation.
4. Submit the validated request through the Display runtime, which rechecks
   output generations and complete physical target membership.
5. Retire the detached mode evidence and framebuffer guards, then complete
   logical output retirement through the existing batch retirement path.

The topology owner exposes this operation for one device group at a time.
An absent group is a no-op; an existing group with stale output generations
fails in the device owner's validation/runtime boundary. The disable resolver
and this execution method remain separate so callers can inspect the complete
global resolution before initiating physical work.

This is an explicit callable orchestration boundary, not yet an automatic
worker policy pipeline. The worker still needs to supply a coherent policy
batch, resolve it against the registry, and schedule each device group without
holding conflicting borrows or partially processing a global decision set.


### Registry-revision binding for disable execution

The disable-resolution batch now captures the exact
`DisplayOutputRegistry::revision()` used to resolve connector intents.
Before the topology owner asks a device owner to prepare or submit physical
scanout disable, it compares that captured revision with the current registry
revision. A mismatch rejects the entire device execution attempt before any
physical operation begins.

This closes the gap where a connector could be resolved to an output
generation, then the global logical registry could change before the
device-owner transaction starts. The device runtime still performs its own
generation and physical target-membership checks; registry revision binding
is an additional global consistency barrier, not a replacement for those
checks.

The resolution remains reusable for separate device groups only while the
registry revision is unchanged. Once one group retires outputs, the registry
revision advances and the old global resolution must not be replayed for
another device. A caller coordinating multiple devices must therefore
re-resolve the remaining intents against the new registry state between
device transactions, or use a future all-device transaction coordinator that
can preserve one atomic global decision boundary. No cross-device atomic
commit is implied by the current per-device KMS ownership model.


### Complete multi-device disable owner preflight

Before a resolved disable batch is executed, the topology coordinator can now
preflight the supplied per-device owners as a complete set. Every device group
that contains published outputs must map to exactly one supplied
`DisplayDeviceOwner`. Duplicate owner identities and missing owners are
reported before any physical scanout operation begins.

The preflight returns deterministic device-to-owner indices in the same order
as the resolved device groups. It does not execute KMS transactions, mutate the
registry, or claim cross-device atomicity. Owners for active devices that have
no outputs in this disable batch may be present and are ignored by the mapping.

This is deliberately a separate barrier from per-device execution: it prevents
a caller from discovering a missing device owner only after an earlier GPU has
already been physically detached. Per-device transactions still have their
own failure and retirement semantics, and the registry revision must be
re-resolved after any successful retirement before another group is executed.


### Multi-device disable execution report

The topology owner now exposes one batch execution boundary for a resolved
multi-device disable set. It performs the following sequence:

1. Validate the original registry revision before any physical operation.
2. Preflight the complete device-owner mapping, rejecting missing or duplicate
   owners before touching scanout.
3. Execute each device's own validated disable-and-retirement transaction.
4. Record one explicit outcome per device: completed with the number of
   retired outputs, or failed with its error text.
5. Preserve the count of connectors that were already unpublished at
   resolution time.

A failure on one device is recorded and does not erase the result of another
device. The batch is therefore intentionally **partially successful**, not
globally atomic. Callers must inspect every outcome and retain/re-resolve
failed intents against current discovery and registry state before retrying.
A successful retirement advances the registry revision, so the original
resolution must not be submitted again as a fresh batch. The batch executor
checks the captured revision once before its first physical operation, after
which it may process the already-preflighted disjoint device groups using
their exact output IDs/generations and each device runtime's physical
membership validation. A later independent invocation must resolve a fresh
batch against the current registry revision.

The report is an execution result model and callable topology-owner API; it is
not yet wired into the compositor worker's automatic preference/hotplug loop.


### Detached scanout retirement retry classification

The per-device disable path now distinguishes three outcomes:

- `Completed`: physical detach and logical/resource retirement completed.
- `Failed`: preparation or physical submission failed; the error is retained
  as a device outcome and is not silently treated as a completed detach.
- `RetirementPending`: physical detach succeeded, but one or more resource
  retirement steps remain outstanding. The exact output IDs and generations
  are carried in the report.

A dedicated retry operation consumes only `RetirementPending` entries and
calls the device owner's existing detached-retirement recovery path. It never
replays the physical scanout-disable transaction. Missing owners leave their
retirement entries pending; duplicate supplied owner identities reject the
retry before processing entries. Completed and failed outcomes are preserved
unchanged when a report is resumed.

This report is therefore also a recovery handoff: the caller must retain it
until every pending retirement has completed. It is not persisted across
process restarts and does not replace the Display runtime's retained resource
guards. The automatic worker still needs to own and resume this report as part
of its lifecycle before the preference-driven path can be considered fully
integrated.


### Resuming a consumed hotplug teardown intent

The compositor worker now retains the identity of a device whose hot-unplug
teardown has started. Consuming the original hotplug batch no longer consumes
the teardown intent itself. If scanout retirement or owner shutdown fails and
Shell requests recovery, the worker re-enters the teardown path for that same
DRM identity even when udev has delivered no second event.

The pending identity is cleared only after the matching Display owner has
completed shutdown. The existing pending scanout-retirement record remains
the phase discriminator: when present, recovery retries detached resource
retirement rather than preparing or submitting another physical disable.
After successful owner shutdown, both pending records are cleared before a
replacement primary device may be admitted.

This is conservative across remove/re-add races: an owner whose removal
triggered teardown is not silently reused merely because a later inventory
scan sees the same DRM identity. It must complete its original owner teardown
and be admitted again through Session.


### Authoritative inventory refresh after owner teardown

The inventory snapshot that detects an active device removal is no longer reused
to select a replacement after teardown. Once the old Display owner has shut
down successfully, the worker performs a new seat-scoped DRM inventory scan
before selecting the next primary candidate.

This prevents a pre-teardown observation from being treated as current
post-teardown admission evidence. The new scan is still only discovery data:
the candidate must pass the existing Session open and descriptor-identity
verification before a new Display owner can be registered.

Removal events remain conservative teardown triggers, but they no longer
suppress a candidate that is present in the authoritative post-teardown
inventory. This handles a remove/re-add race without reusing the old owner or
trusting a stale pre-teardown candidate.

### Explicit primary and secondary DRM inventory

The seat-scoped DrmCardInventory now exposes the selected primary candidate,
exact-identity candidate lookup, and an iterator/count for secondary candidates.
The primary selection remains deterministic: boot-VGA candidate first, then
the first candidate in the discovery manager's stable path order.

Primary/secondary is an inventory classification only. A secondary candidate
is not thereby opened through Session, assigned a DisplayDeviceOwner, given KMS
resources, or allowed to publish outputs. The current composition worker
continues to admit only the primary candidate. This API makes the complete
discovered set inspectable without silently expanding hardware ownership.

Multi-GPU activation still requires a separate composition-level coordinator
with explicit per-device Session admission, owner lifecycle, resource
accounting, and output-routing policy. It must not be inferred from inventory
membership.
### Seat-scoped DRM inventory reconciliation

A dedicated aurea-drm-linux inventory reconciliation manager compares two
complete snapshots for the same seat by exact DrmDeviceIdentity. Its delta
separates newly added candidates, removed candidates, and retained identities,
and reports primary identity changes independently.

This distinction matters for multi-GPU policy: an already-present secondary
GPU can become primary without being a newly discovered device. Conversely,
a newly discovered secondary candidate is not automatically admitted through
Session and does not receive a Display owner. The reconciliation layer is
read-only metadata; it never opens descriptors or mutates device ownership.

Snapshots from different seats are rejected rather than merged. Added and
removed candidates are returned in deterministic identity order, and retained
identities are sorted. Desktop owner admission and teardown remain separate
transactions that must consume this delta under the compositor worker's
serialized lifecycle boundary.
### Active per-device Display owner inventory

Desktop composition now has a dedicated ownership collection module under
composition/display/ownership/. Its manager accepts borrowed Display owners,
rejects duplicate DRM identities, requires every supplied owner to be Active,
captures each owner's exact active generation, and returns a deterministic
identity-ordered owner set.

The resulting set is a borrowed inventory only. It does not own or move
DisplayDeviceOwner values, open or close Session registrations, or create
additional KMS/GBM resources. The captured generation is tied to the
collection pass and must be revalidated by each device runtime before any
later operation.

The global discovery collection now validates this owner set before capturing
per-device discovery stages. This closes the boundary where duplicate or
non-active owners could otherwise enter a supposedly complete worker-wide
discovery batch. The current worker still retains one DisplayDeviceOwner;
multi-device admission and hotplug lifecycle orchestration are not yet wired.
### Discovery batch generation binding

Active-owner collection captures each Display runtime's exact Active generation
before global discovery begins. After all per-device discovery stages have
been captured, the topology coordinator compares every stage generation with
the generation recorded by the owner collection.

A mismatch rejects the complete discovery batch. No partial stage set is
returned for policy resolution or KMS allocation. This prevents a device
that began closing or was reactivated during collection from being treated
as the same active owner generation merely because its DRM identity stayed
unchanged.

The check is a collection-boundary consistency guard, not a replacement for
the runtime's generation validation at later operations. Each physical
operation must still validate its own exact generation and transition state.

### Explicit multi-device admission planning

The composition layer now has a dedicated `multi_device_admission` area with
an admission-plan manager, immutable plan and typed preflight errors. The
manager consumes one seat-scoped `DrmCardInventory` and an explicit list of
secondary DRM identities selected by higher-level policy.

The deterministic primary candidate is included first when present. Secondary
candidates are included only when their exact identities are requested; they
are sorted by identity for stable planning. Duplicate requests, attempts to
request the primary as a secondary, identities absent from the inventory and
seat mismatches are rejected before any Session descriptor is opened.

This is planning only. It does not open devices, create Display owners,
register event sources, activate GBM, publish outputs or claim rollback
semantics. The worker remains on its existing single-primary-owner lifecycle
until a separate execution coordinator can retain partial successes and
rollback failures without losing ownership obligations.


### Sequential multi-device admission and rollback

The admission area now separates plan preparation from execution. The
executor consumes only a prevalidated `DisplayDeviceAdmissionPlan` and uses
the existing authoritative `SessionOwner` plus compositor source control for
each candidate. It never opens a DRM node outside Session.

Candidates are processed in plan order. For each candidate, Session admission
verifies the opened descriptor identity before `DisplayDeviceOwner` is
constructed and its event source is registered. On the first failure, owners
already constructed by this pass are shut down in reverse admission order.

The returned `DisplayMultiDeviceAdmissionOutcome` preserves:
- the admission failure identity and reason, when admission stopped early;
- every owner whose rollback shutdown failed;
- each retained owner's identity and its rollback failure reason.

A retained owner is not silently discarded. The composition root must keep
the outcome alive and retry shutdown through the same compositor source
control and Session owner. A successful rollback owner is removed from the
outcome. Failures inside the individual owner registration path remain
reported by that path; Session continues to track unresolved registrations
that could not be returned.

This is sequential best-effort rollback, not cross-device atomicity. It does
not yet wire multiple owners into the worker's hotplug, dispatch, topology
publication or shutdown loops. It also does not activate output routes or
publish connectors. The current worker remains on its existing single-primary
owner path until those lifecycle consumers are updated to retain and process
the complete owner set.


A retained rollback outcome exposes an explicit retry operation. The retry
visits only owners still retained after the previous attempt, again in reverse
order; it does not re-admit candidates, recreate owners or replay setup.
Successful shutdowns leave the retained set, while failures keep their owner
and replace the diagnostic with the latest teardown result. A successful
admission has no rollback obligation; an unsuccessful admission is considered
rollback-complete only after every previously created owner has shut down.


### Worker-lifetime Display owner registry

A dedicated `ownership/registry.rs` now models the long-lived collection of
per-device `DisplayDeviceOwner` values. It retains the concrete owner rather
than copying descriptors or Session tokens into a second container. Owners
are kept in deterministic identity order, and duplicate identity insertion
returns the rejected owner intact so ownership is never silently dropped.

The registry exposes exact-identity lookup and mutable lookup for worker
coordination. Its removal operation is explicitly named `remove_closed`:
the caller may remove an owner only after its `shutdown` operation has
succeeded. A failed teardown therefore leaves the owner in the registry with
its internal retry state, including source registration, GBM and Session
close obligations.

`DisplayOwnerRegistryManager` provides the narrow retain/release boundary.
The registry is a reusable worker-lifetime ownership primitive; it is not yet
wired into `worker_entry.rs`. The current worker still uses its single-owner
slot. The next integration step must migrate hotplug, dispatch, topology and
shutdown together so there is never a period in which a retained owner is
outside the worker's recovery loop.


The registry preserves insertion/admission order internally. Identity snapshots
remain sorted for deterministic comparison, but owner storage is not sorted:
shutdown order is explicitly exposed in reverse admission order. This matters
because per-device registration may establish dependencies in sequence, and
rollback/teardown must unwind that sequence rather than derive an order from
device paths or DRM identity values. Active-owner collection remains a
separate validated, identity-sorted borrowed view.


### Reverse-order owner shutdown coordinator

The owner registry manager now exposes a shutdown coordinator that walks the
recorded admission sequence in reverse. Its contract is deliberately
post-scanout-retirement: it does not disable outputs, retire framebuffers or
mutate the global output registry. The composition caller must first complete
those device-owned operations and prove that no logical outputs remain
published for the target devices.

For each owner, a successful `DisplayDeviceOwner::shutdown` is followed by
registry removal. A failure leaves that exact owner object in the registry,
including its partially completed shutdown state, and records the latest
diagnostic. A later recovery call can retry the retained owner without
replaying already completed earlier teardown stages.

The coordinator therefore centralizes ownership release but does not yet
replace the current single-owner worker flow. Multi-device worker integration
must call this only after per-device scanout detach and retirement have been
coordinated for the complete target set.


### Explicit inventory-to-owner reconciliation

The `owner_reconciliation/` module now prepares a pure reconciliation plan
from three inputs: one complete seat-scoped DRM inventory, the exact secondary
device identities requested by policy, and the worker-lifetime owner registry.
It reuses the multi-device admission planner for validation, so duplicate
secondary identities, attempts to request the primary as a secondary, missing
candidates and seat inconsistencies retain the existing typed admission
errors.

The result separates:
- `candidates_to_admit`: desired inventory candidates that have no retained
  Display owner yet;
- `owners_to_teardown`: retained owners no longer desired or no longer
  present in the current inventory;
- `retained_owners`: exact identities that are both desired and still
  represented in inventory.

The plan is side-effect-free. It does not open Session devices, register event
sources, disable scanout, call shutdown or mutate the owner registry. The
`retained_owners` category means ownership identity is preserved; it does not
claim that the owner's internal Display state is Active. Active state must
still be validated through the existing owner collection boundary before
discovery or topology work.

This coordinator is exposed through `DisplayTopologyOwner`, but the worker
has not yet been migrated to consume it. In particular, no secondary GPU is
admitted automatically: the requested secondary identity list remains an
explicit policy input.


### Gated reconciliation admission executor

The reconciliation module now has an execution boundary for its admission
phase. It deliberately refuses to open any new Session device while the
prepared plan still contains owners that must be torn down. This makes
scanout retirement and old-owner shutdown a hard precondition rather than a
best-effort ordering convention.

When the teardown set is empty, the executor builds the existing validated
multi-device admission plan and delegates to its sequential executor. Returned
owners are transferred into the worker-lifetime registry in their original
admission order. If registry insertion rejects an identity, the concrete owner
is preserved in the execution outcome instead of being dropped. Owners left
by a failed admission rollback are likewise retained by the registry when
their identity is not already present.

The outcome distinguishes:
- teardown blockers, when admission was not started;
- owner identities successfully retained in the registry;
- the first admission failure;
- rollback failures reported by the admission executor;
- concrete owner values that could not be transferred into the registry and
  remain the caller's recovery responsibility.

The admission order preserves the primary first, followed by the explicitly
requested secondary candidates. The teardown list is built from reverse owner
admission order, not sorted DRM identity. This executor does not perform
scanout disable/retirement and does not shut down old owners. Those operations
must be completed by the composition lifecycle before invoking the admission
phase. The worker itself is not yet migrated to this coordinator.


### Ordered owner reconciliation teardown execution

The reconciliation executor now exposes a teardown phase separate from
admission. It snapshots the exact published output IDs and generations for
each obsolete owner in the plan, captures the current global output-registry
revision, and delegates physical disable plus resource retirement to the
existing multi-device topology executor.

No owner shutdown begins unless every device group reports complete output
retirement. A physical disable failure, pending detached-resource retirement,
stale registry revision, or owner preflight failure blocks the entire shutdown
phase. The report retains the classified per-device outcomes and any
top-level teardown error; no synthetic device identity is fabricated for an
error that has no attributable owner.

After all output groups complete, owner shutdown proceeds in the plan's
reverse admission order. Each owner is removed from the worker-lifetime
registry only after its own shutdown succeeds. Failed owners remain registered
for recovery. This phase does not admit replacements; callers must prepare a
fresh reconciliation against a fresh inventory and current registry before
calling the separate admission phase.

The sequence is intentionally conservative and is not cross-device atomic.
Some device groups may have completed physical retirement before another
group fails. In that case all owners remain available for retry, and the next
attempt must use a fresh output-registry snapshot rather than replaying stale
IDs or generations. The worker entry point is not yet wired to this executor.


### Pending detached-retirement recovery

A teardown outcome may contain a DisplayTopologyDisableExecutionReport. When one or more device groups report RetirementPending, the composition recovery path must retain that report together with the same owner registry. The new retry entry point consumes the previous report and delegates only to the topology retirement-retry operation.

The retry path never submits another physical disable for a group whose detach already succeeded. Groups already marked Completed remain completed; only RetirementPending groups retry resource retirement. A group previously marked Failed remains failed in that report and continues to block shutdown. It is not silently retried because its physical disable may not have committed; a new attempt requires a fresh inventory and reconciliation plan.

Owner shutdown starts only after every report entry is Completed. If any retirement remains pending or any physical group remains failed, all relevant owners stay registered and the returned outcome retains the latest report. The caller must preserve that report across recovery turns; dropping it loses the precise distinction between a completed detach and a pending retirement.

This recovery API is available to the composition layer but is not yet wired into worker_entry.rs. No process-persistent recovery journal is introduced.

### Idempotent owner-shutdown recovery across reconciliation retries

The reconciliation outcome now carries the exact identities whose owner shutdown
completed during a teardown pass. The retry entry point consumes the previous
reconciliation outcome rather than only its topology-disable report, preserving
both independent progress records: detached-resource retirement and owner
shutdown.

When a later owner shutdown fails, a subsequent retry skips identities already
recorded as successfully shut down and removed from the registry. It retries
only owners that remain registered. This avoids treating an intentionally
removed owner as a missing-owner failure and prevents replaying its shutdown
sequence. The pending topology report is still resumed through the retirement-
only path; completed physical detach groups are not submitted again.

The completion list is scoped to the exact previous outcome and must travel
with its matching plan and worker-lifetime owner registry. It is not a durable
journal and does not survive process loss. The worker is not yet connected to
this multi-device reconciliation path; this change hardens the callable
composition boundary without claiming automatic multi-GPU hotplug support.

Recovery outcomes also retain the exact ordered teardown-target identity list.
A retry must present the same target sequence as the previous outcome; a report
from a different or newly prepared plan is rejected before retirement retry or
owner shutdown. This matters because the disable report contains only devices
with published output groups, while the plan can also contain owners with no
published outputs. The explicit target list binds both cases to one teardown
operation.

The disable report is cloneable as an in-memory recovery value so a failed
retry preflight can return the unchanged report to the caller. A retry error
therefore does not silently consume the only record of already completed
physical detach operations. This remains process-local recovery state, not a
persistent journal.

### Worker-retainable reconciliation recovery coordinator

A dedicated `DisplayOwnerReconciliationRecovery` now groups one immutable
reconciliation plan with its latest execution outcome. The worker can retain
this value across dispatch/recovery iterations rather than separately storing
a plan and a report that could become mismatched.

The coordinator exposes three explicit transitions:

- `begin` performs the first teardown pass and captures its outcome.
- `retry` resumes only the same teardown, preserving the previous report and
  shutdown-completion identities.
- `admit` invokes the admission executor only after the registry confirms
  that every planned teardown target has actually been removed.

The admission barrier is therefore based on live registry membership, not on
whether the immutable plan contains teardown targets. A plan naturally keeps
its historical teardown list after those owners have closed; that list must
not permanently prevent the subsequent admission phase. If any target remains
registered, admission returns a blocked outcome and opens no new Session
device.

This coordinator is process-local and is not yet instantiated by
`worker_entry.rs`. It establishes the state-retention and phase-transition
contract before the worker migration; it does not claim that multi-device
hotplug is already active.

### Initial worker integration of the Display owner registry

`worker_entry.rs` now stores the admitted Display owner in the
worker-lifetime `DisplayDeviceOwnerRegistry` rather than a standalone
`Option<DisplayDeviceOwner>`. The existing single-primary hotplug path
resolves the active identity through the registry, performs its existing
scanout retirement and shutdown sequence, and removes the owner only after
shutdown succeeds. The compositor shutdown path follows the same rule.

This is deliberately a first integration boundary, not multi-device worker
support. The worker still admits only the inventory primary and currently
tracks one pending scanout-retirement identity and one pending device-teardown
identity. Hotplug reconciliation, dispatch of all active DRM event sources,
multi-device output retirement, and retention of a complete
`DisplayOwnerReconciliationRecovery` are not yet migrated. The registry is
now the worker's ownership container, but the worker's lifecycle policy
remains single-device until those consumers are migrated as one coherent
sequence.

### Per-device worker hotplug and shutdown recovery

The worker now uses a dedicated `worker_lifecycle/` coordinator and state
object for teardown obligations. Pending scanout retirement is keyed by exact
`DrmDeviceIdentity`; one device's detached output generations cannot replace
another device's pending batch. The physical disable is recorded as pending
before resource retirement begins, so a later retry resumes retirement only
and does not submit the KMS disable transaction again.

After each udev batch, the worker evaluates every owner currently retained in
the registry against the complete seat inventory, explicit remove events and
the monitor-overflow rescan flag. Every stale owner is marked independently
and processed in reverse admission order. A failure leaves that owner's
identity and retirement state available for the next exact Shell recovery
command; successfully closed owners are removed without disturbing other
owners' progress.

The final compositor teardown uses the same coordinator and attempts every
registered owner in reverse admission order, retaining individual failures.
The Session source is unregistered only after the Display registry is empty.
This avoids closing the authoritative seat-notification path while any
Display owner still holds a Session registration.

The worker still admits only the deterministic primary inventory candidate.
This change completes per-owner lifecycle and recovery plumbing for the
worker's registry; it does not yet activate secondary GPU admission, global
multi-device topology publication, or a persisted recovery journal. Those
remain separate policy and integration work and must not be inferred from the
presence of a registry containing multiple owners.

Primary-device changes are also treated as reconciliation events. If the
inventory selects a different primary identity while the current owner is
still present, the worker retires and shuts down the old owner before
admitting the newly selected primary. This preserves the current primary-only
admission policy without assuming that device presence alone determines
primary ownership.

The hotplug worker now consumes the pure inventory-to-owner reconciliation
plan with an explicit empty secondary request set. The plan determines which
currently retained owners are no longer the desired primary owner and which
primary candidate may be admitted after teardown. Pending worker recovery
identities remain authoritative across fresh inventory scans: a new plan
cannot erase a teardown already in progress. After successful teardown the
worker takes a new seat inventory and prepares a new plan before admitting the
replacement.


### Generation-bound connector policy and disable provenance

Connector policy evidence now carries both the active Display device generation
and the exact discovery revision that produced the connector observation.
The policy coordinator matches evidence by device and connector first, then
rejects generation or discovery-revision mismatches before invoking the policy
provider. The resulting decision preserves both provenance values through the
ready, disabled and deferred execution partitions.

Mode-selection inputs retain the same provenance and validate it against the
exact discovery stage supplied for native mode binding. A decision from an
older owner generation or an earlier connector discovery cannot select a mode
from a newer snapshot.

Disable intents are subject to the same rule. Before consulting the published
output registry, resolution captures one fresh discovery stage per affected
device and verifies the intent's generation, discovery revision and connector
membership. This prevents a stale intent from being mistaken for an already
unpublished connector. The resolution batch retains the exact per-device
discovery provenance alongside the output-registry revision.

Immediately before physical disable execution, owner preflight captures a
second fresh stage for every intent owner and compares both provenance values.
Only after those checks and the existing registry-revision check can the
device-group disable operations begin. Devices whose disable intent resolves
to no published output are still provenance-checked, but are not added to the
physical execution groups.

The owner-reconciliation teardown path supplies the same provenance record for
every teardown target, including owners with no currently published outputs.
Its execution preflight therefore cannot skip generation validation merely
because a device has no output group. These checks are synchronous and
fail-closed; they do not claim cross-device atomicity or replace the runtime's
own generation and transition-state validation during physical operations.


Discovery-batch construction also validates the stage envelope itself before
publishing a worker-wide batch: the snapshot device must equal its owner
identity, every projected connector must belong to that same device and
snapshot revision, and the projected connector set must exactly match the
native snapshot without duplicates. This prevents a malformed or partially
assembled stage from reaching preference resolution even when its outer device
identity and generation appear valid.


The policy provider validates the public preference snapshot at its composition
boundary instead of assuming every caller obtained it from the durable
preferences manager. The persistent layout must satisfy its structural
invariants, the duplicated primary reference must agree with the layout
record, and every primary/clone member must have a saved monitor record.
Persistent clone completeness additionally requires each member to resolve to
exactly one currently connected connector with an enabled saved preference;
a disconnected connector cannot make a clone group appear complete merely
because its identity and stored preference still exist.


### Effective Display policy evidence collection boundary

The policy coordinator validates and consumes one explicit
`DisplayConnectorPolicyEvidence` record for every connector in a complete
discovery batch. Each record is bound to the exact DRM device identity,
active Display owner generation, connector ID and discovery revision. Missing,
duplicate, unexpected or stale records are rejected before the pure policy
provider runs.

This is a validation boundary, not an evidence collector. The current
composition API receives the evidence slice from its caller; it does not
construct effective pipeline capabilities or workload context. The repository
must not describe this path as automatic VRR/HDR or workload-context
discovery until concrete producers are connected.

The available hardware observations have narrower meanings:

- Connector EDID data describes sink declarations. It does not establish
  effective link, GPU or active-pipeline support.
- DRM connector, CRTC and plane property catalogs are data-only snapshots of
  kernel properties. Property presence or a current property value alone does
  not prove that a complete feature path is usable.
- Plane format/modifier observations and the KMS/GBM compatibility intersection
  establish scanout allocation compatibility for an exact plane, CRTC index,
  format, modifier and usage. They do not establish HDR color-pipeline support
  or variable refresh.
- The current Display owner retains a Session-derived DRM device and GBM
  manager. It does not yet expose a complete, generation-bound renderer,
  link-training and color-pipeline evidence contract to the topology policy
  coordinator.

Accordingly, effective `DisplayCapabilities` must remain unknown unless a
future producer can verify the complete active path. VRR evidence must bind
the sink's usable range to the active connector, link, CRTC and driver
constraints. HDR evidence must bind sink declarations to the active link,
format/depth, color encoding and the GPU's usable color pipeline. Partial
observations may be retained as diagnostics, but cannot be promoted to an
effective supported state.

The policy context is a separate input from hardware capability evidence.
Its fields (frame cadence, fullscreen state, animation activity and battery
state) require explicit, privacy-preserving producers owned by the relevant
runtime services. Display must not infer them from EDID, connector properties,
application pixels or untrusted client claims. Until those producers and their
freshness/lifecycle contracts exist, the context remains unavailable rather
than being populated with synthetic defaults presented as measured facts.

The next implementation stage is therefore gated on two explicit producer
contracts, each with its own manager and single-responsibility modules:

1. A hardware pipeline evidence producer, operating against the exact active
   Display owner and discovery stage, with source-specific observations for
   link, CRTC, driver/color pipeline and sink. Its result must retain device
   generation and discovery revision and must distinguish verified, unsupported
   and unknown states.
2. A system policy-context producer that joins only authorized, current
   service observations and records their freshness. It must not depend on
   renderer internals or inspect application content.

Only after these producers exist should a composition evidence manager join
their results into the coordinator's complete per-connector evidence batch.
The join must reject mixed generations/revisions, duplicate source records,
missing required source coverage and evidence for connectors outside the exact
discovery batch. Unknown hardware support remains unknown; unavailable context
remains unavailable. No KMS allocation, modeset, route mutation or public
capability publication is part of evidence collection.

This boundary deliberately avoids introducing a placeholder provider that
returns optimistic capabilities or a default policy context. It also avoids
duplicating the coordinator's existing completeness and provenance checks.


### Physical scanout framebuffer ownership correlation

The Display framebuffer registry now has a dedicated read-only observation
manager under `framebuffer_registry/observation/`. It joins each active
plane's captured `FB_ID` and `CRTC_ID` with the exact device-generation
framebuffer registry.

The result deliberately separates two cases:

- **Owned:** a matching retained guard exists for the exact DRM device and
  active device generation. The evidence includes plane/CRTC/framebuffer IDs,
  the guard's allocation metadata (dimensions, GBM format and modifier), and
  the original presentation-target and output allocation provenance.
- **Unowned:** the kernel reports an active framebuffer ID for which this
  Display registry has no matching retained guard. The observation contains
  only plane, CRTC and framebuffer identity. It does not infer format,
  modifier, output ownership or renderer identity.

A retained record from another device generation is an error, not an unowned
fallback. Zero/zero plane bindings are ignored; partial FB/CRTC bindings,
duplicate plane observations and IDs outside the supported 32-bit DRM object
range are rejected. Multiple planes may refer to the same framebuffer ID;
the join does not assume framebuffer IDs are globally unique across planes.

The allocation metadata is valid only because it is read through the matching
owned guard. It describes the GBM allocation registered by AureaOS, not a
fresh query of arbitrary kernel framebuffer objects. Presentation-target and
output generations are reported as allocation provenance; they are not
asserted to be current without a separate live output/target registry check.

This is still a point-in-time read-only correlation. It is not a reservation,
commit proof, current renderer proof, link-training result, color-pipeline
proof, or evidence of effective HDR/VRR support. Kernel state may change after
the scan, so physical operations must retain their existing generation checks
and atomic commit-time validation.


The physical ownership observation is now exposed through the concrete
per-device `DisplayDeviceRuntime<R, KmsOwnedGbmScanoutFramebuffer>`
specialization. `observe_scanout_framebuffer_ownership` takes only the
captured DRM scanout state; the runtime supplies its own device identity,
active generation and private framebuffer registry. An inactive owner is
rejected explicitly. This prevents a caller from selecting another device's
registry or supplying a fabricated generation to the observation manager.

The method remains an explicit owner API, not an automatically scheduled
discovery action. The caller must pass a scanout state captured for the same
device incarnation; the manager validates its device and generation before
joining. Worker/compositor orchestration and a fresh-state revalidation
immediately before any physical mutation remain separate integration work.

### Discovery-stage framebuffer ownership correlation

The per-device Display owner now exposes
`observe_stage_scanout_framebuffer_ownership(stage)`. It consumes the
physical scanout state already captured in that exact
`DisplayDeviceDiscoveryStage`; it does not issue a second DRM scan. Before
joining plane bindings to retained framebuffer guards, it requires the stage
to belong to the same DRM device, requires the strict physical scanout
topology result to be valid, and rechecks that the owner's active device
generation still matches the stage. Runtime borrow conflicts, unavailable
scanout state/topology, stale generation and registry ownership errors remain
typed failures.

The returned desktop observation carries the discovery revision alongside
the Display-owned/unowned framebuffer evidence, so downstream consumers can
retain the revision that supplied the physical plane state. A matching
registry record proves that Display retains the corresponding framebuffer
guard for that device generation; an absent record remains explicitly
unowned. The evidence does not establish that the framebuffer is currently
the desired route, that its allocation output is still the active logical
output, or that renderer, link, color, HDR or VRR state is valid. It is
read-only observation, not reservation or commit proof.

The plane binding validator now reports a dedicated partial-binding error
when only one of FB_ID and CRTC_ID is zero. This avoids misclassifying a
malformed pair as a framebuffer-ID range failure.

No test, build, CI, ISO or hardware validation was performed.
