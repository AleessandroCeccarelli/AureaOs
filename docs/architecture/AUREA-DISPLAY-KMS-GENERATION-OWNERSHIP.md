<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Display Ownership of KMS Device and Output Generations

**Status:** normative integration contract. Display owns the per-device generation authority and KMS manager; `DisplayDeviceRuntime::dispatch_kms_event` now routes decoded DRM events through that same authority on the serialized owner thread. The Calloop source registration/removal and session composition boundary remain outstanding. No build, test, CI, ISO or hardware validation was performed or authorized.

## 1. Decision

The future **Display domain service is the sole runtime owner** of one
`KmsGenerationAuthority` for each active DRM-device lifecycle it manages.
The authority remains implemented in `aurea-kms`; Display owns and drives it.
Neither the compositor, Aurea DRM inventory, Aurea Session, nor the desktop
composition root owns this authority.

The authority is not a second device registry. It records only the active
device generation and active logical-output generations needed to validate
presentation events.

## 2. Source-backed boundaries

The repository now has an `aurea-display` crate with a first ownership
foundation. It is not yet a complete Display service. The compositor crate is
a reconstruction boundary, not the Display owner.

Current source responsibilities are:

- `DrmDeviceLifecycle` in `aurea-kms` owns the device lifecycle phase,
  dependent-resource accounting and monotonically increasing successful-open
  generation. It owns no descriptor or kernel handle.
- `LinuxDrmDevice` wraps a descriptor supplied by Aurea Session and exposes
  the stable `DrmDeviceIdentity`; it never opens a device node.
- `aurea-drm` owns typed kernel object IDs and data-only resource snapshots.
  `DrmCrtcId` is a kernel CRTC identifier, not a logical monitor identity.
- `KmsGenerationAuthority` owns no descriptors, DRM objects, outputs or
  resources. It validates generation tuples.
- `KmsPresentationCoordinator` currently keys outputs by raw CRTC ID and
  uses the legacy CRTC-only page-flip router and drm-rs commit path. It is not
  yet integrated with the token ioctl, raw token decoder or generation
  authority.

Consequently, do not wire generation state into the current coordinator by
using `DrmCrtcId` as `output_id`. A CRTC can be reassigned and is not the
stable identity of a logical monitor/output.

### 2.1 Physical identity evidence and cross-device resolution

The Display output registry now retains the validated
`DisplayIdentityEvidence` supplied by the existing discovery path when an
output is registered. It does not parse EDID, read sysfs, or perform a second
discovery pass. The evidence contract remains owned by
`aurea-desktop-api`; Display reuses its `DisplayIdentityResolver`.

The registry is domain-wide rather than per-device. A physical-identity
resolution therefore considers active outputs across every registered DRM
device, so duplicate serial-qualified monitor identities on separate GPUs
remain ambiguous. Connector paths are retained as observation evidence but
are not used to turn model-only or duplicate unit identities into a persistent
match. A monitor without trustworthy serial evidence remains session-scoped.

The first pure topology planner now consumes a complete multi-device
observation set. It validates duplicate device/connector observations and
requires every active device to be represented, including devices with zero
connectors. It classifies connected observations as retained physical outputs,
new outputs, or unresolved identity/routing cases, and reports absent outputs
as retirement candidates only. It never mutates the registry or KMS.

The planner deliberately receives a CRTC assignment selected by the KMS
routing policy; it does not guess encoder compatibility or choose a CRTC from
connector IDs. Multiple connectors may share a CRTC because clone/mirror
configurations are valid. A matched output without a current CRTC assignment
remains present and unresolved, not disconnected. A changed connector/device/
CRTC assignment is surfaced as a retained physical-output candidate for a
later serialized rebind operation.
If any connected connector on a device has unresolved identity or routing,
the planner suppresses missing-output candidates for that entire device in
that pass. This conservative rule prevents an ambiguous or incomplete scan
from being misread as permission to retire an existing output.

The planner does not yet apply plans, perform connector/CRTC modesets, preserve
outputs across device removal, or execute safe retirement. A missing output is
only a candidate: the active registry entry and all KMS resources remain owned
until the scanout/resource retirement boundary in section 4 is satisfied.

A snapshot adapter now joins each completed `DrmResourceSnapshot` with
connector-keyed identity evidence and CRTC assignments supplied by their
respective owners. It produces one sorted, domain-wide observation and rejects
evidence/assignments for connectors absent from the snapshot, assignments for
disconnected connectors, and duplicate device scans. The adapter does not read
EDID or select a CRTC.

The live repository state was rechecked before extending discovery. The
previous compositor-owned discovery implementation is no longer present in
the reconstructed source tree; its behavior is described by older development
documentation, but there is no current Rust caller to reuse. The KMS
`scan_resources` function returns connector inventory, modes and encoder IDs,
but its snapshot does not contain connector sysfs paths, EDID identity or a
selected CRTC assignment.

A pure EDID base-block identity parser now lives in `aurea-drm`. It validates
the EDID header and checksum, decodes the EISA manufacturer and product code,
and retains a non-zero numeric serial or a usable serial descriptor. Invalid
or absent EDID is an explicit error and cannot produce identity evidence.
`aurea-kms::scan_connector_edid_identity` reads the connector's DRM EDID
property blob and delegates to that parser. It does not invent a connector
path; sysfs path resolution remains a separate platform discovery task.

The live per-device discovery composition now exists in
`aurea-display::discover_display_device`. It accepts only an already-open
`LinuxDrmDevice` supplied by the session owner and performs a read-only
collection of the DRM inventory, connector EDID identity, canonical sysfs
connector path and encoder/CRTC compatibility observations. It does not open
device nodes, choose a CRTC, register outputs, submit KMS requests or perform a
modeset.

The KMS inventory scan now returns the connector and CRTC handles from the
same kernel resource enumeration as its data-only snapshot. Display reuses
those connector handles for EDID and sysfs association, and passes the captured
CRTC handle ordering into the encoder routing scan. This prevents a second
resource enumeration from silently changing the meaning of the
`possible_crtcs` bitmask while the snapshot is being assembled.

Each connector retains independent results for EDID, sysfs and routing.
Unavailable or invalid enrichment is represented as an explicit diagnostic;
it never fabricates identity or a route. `identity_evidence()` is available
only when both EDID and canonical sysfs path were successfully observed.
The resulting snapshot is not yet converted into a topology observation:
CRTC selection remains a separate KMS policy step, after which the existing
Display adapter can receive explicit identity evidence and assignments.

Canonical connector sysfs resolution is now implemented in
`aurea-kms::scan_connector_sysfs_path`. It derives the character-device
major/minor from the `DrmDeviceIdentity` obtained from the Session-owned DRM
descriptor, resolves `/sys/dev/char/<major>:<minor>`, and enumerates
`/sys/class/drm` entries whose canonical parent is exactly that device path.
It reads the kernel-provided `connector_id` attribute to match the DRM object.
The returned path is canonical and paired with the typed connector ID.
Enumeration labels such as `cardN` and connector names are not treated as
identity. Missing and duplicate matches are explicit errors; the scan is
read-only and never opens a device or writes a sysfs attribute.

The live per-device discovery composition is now implemented in
`aurea-display::discover_display_device`. It accepts an already-open,
Session-owned `LinuxDrmDevice` and collects the data-only DRM inventory,
connector EDID identity, canonical sysfs connector path and encoder/CRTC
compatibility observations. It does not open device nodes, select a CRTC,
register logical outputs, submit KMS requests or perform a modeset.

The KMS inventory operation returns connector and CRTC handles from the same
resource enumeration as its data-only snapshot. Display reuses those
connector handles for connector enrichment and passes the captured CRTC handle
ordering to the routing scanner. This avoids re-enumerating CRTC resources
while interpreting the encoder `possible_crtcs` bitmask. It is a single
enumeration boundary, not a claim that the kernel provides an atomic snapshot
across all connector/property reads.

Each connector retains independent EDID, sysfs and routing outcomes. Failed
enrichment remains a diagnostic and cannot create fabricated identity or
routing data. `identity_evidence()` is available only when both the validated
EDID identity and canonical sysfs connector path are present. The discovery
snapshot is not yet a topology plan: CRTC selection remains a separate KMS
policy step, after which Display can receive explicit identity evidence and
assignments through its existing topology adapter.

A native KMS routing observation is now available through
`scan_connector_routing`. For each encoder advertised by a connector, it
reads the encoder's `possible_crtcs` mask and maps set bits through the CRTC
ordering returned by the same DRM resource scan. The result contains typed
`DrmCrtcId` candidates and the encoder's current CRTC, without selecting or
mutating a route. The mask is never interpreted as a list of CRTC object IDs.
An out-of-range bit is rejected instead of silently discarded.

This closes the encoder/CRTC compatibility observation seam at source level.
It does not yet apply a selected route or mutate the Display registry.

Source-level unit cases now cover unique serial resolution, duplicate serial
ambiguity across separate DRM devices, and model-only identity requiring
manual review. They are authored but have not been executed.

### 2.2 First Display source implementation

`aurea-display` is a workspace member. `DisplayDeviceRuntime` owns one
`DrmDeviceLifecycle` and one `KmsGenerationAuthority` for a specific
`DrmDeviceIdentity`. It activates only after the caller has acquired the
session-backed descriptor and established its device wrapper. It refuses to
begin close while KMS output generations remain active, and completes close
only after the caller confirms descriptor closure and event-stream teardown.

`DisplayOutputId` is a nonzero, monotonic 128-bit logical identity allocated
independently of kernel connector/CRTC IDs. `DisplayOutputRegistry` maps that
identity to the current device, connector, CRTC and KMS output generation.
Generation mutation is exposed through `DisplayDeviceRuntime`, not by
exporting mutable access to the authority.

This is the ownership and identity foundation only. It does not yet own the
session descriptor, reconcile existing DRM resource snapshots into a
multi-device logical topology, select and commit connector/CRTC assignments,
disable scanout, own framebuffer guards, or integrate the token presentation
coordinator. DRM kernel scanning already exists in `aurea-kms`; the resulting
observations use the data-only contracts in `aurea-drm`.

### 2.3 Deterministic CRTC allocation policy

KMS now exposes `allocate_connector_routes`, a pure multi-output allocation
policy. It consumes the connector's complete encoder observations, the CRTC
inventory captured by discovery, the current assignment, a selected display
mode and an optional explicit clone-group identifier. It returns a sorted
per-connector result containing the selected encoder and CRTC, or an
unassigned result when no valid allocation exists. It performs no ioctl and
does not publish a route.

The policy preserves a still-compatible current route where possible,
resolves ties by connector ID, CRTC ID and encoder ID, and prevents accidental
CRTC reuse. Sharing is permitted only when the caller explicitly supplies the
same clone-group ID and all members request the same timing. Every member of a
clone group is constrained to the group's one selected CRTC; a second member
cannot silently remain on a different previous CRTC. No clone/mirror mode is
inferred from connector topology alone.

`DisplayConnectorDiscovery::route_candidate` is the adapter from the
discovery record to a KMS allocation candidate. It requires a connected
connector and a successful routing observation. The caller must supply the
mode and clone-group decision; conflicting current CRTC observations remain
unresolved rather than being guessed.

This is the allocation-policy boundary, not yet full clone presentation
integration. `KmsOutputRouteRegistry` now accepts shared CRTC ownership only
when every route explicitly names the same nonzero clone-group ID and the
same display timing. Group membership is derived from route records: removing
one member does not release the CRTC while another member remains. Ordinary
route replacement cannot move one member away from a still-active group.

The allocation result now carries the selected encoder/CRTC together with the
exact requested mode and explicit clone-group ID, including unassigned
outcomes. The allocator rejects the reserved zero group ID. This prevents
clone policy from being lost between selection and publication. Display must
still receive the complete allocation result as one validated set before any
serialized KMS transaction begins; no route publication or KMS mutation is
performed by the allocator.

### 2.4 Discovery-to-topology route validation

Display now exposes `DisplayTopologyObservation::from_discovery_allocations`.
It joins completed per-device discovery snapshots with the matching KMS
allocation results and produces a `DisplayTopologyInput`: the ordinary
topology observation plus a separate, sorted set of validated route records.

The adapter rejects duplicate device snapshots, duplicate or unknown device
allocations, duplicate connector assignments, assignments for unknown or
disconnected connectors, unsupported display timings, encoders absent from the
connector's captured encoder inventory, and CRTCs absent from the same
resource snapshot. It independently revalidates explicit clone-group IDs,
shared-CRTC ownership, and one-CRTC/one-mode consistency for each clone group.
A missing allocation or an unassigned connector remains unresolved in the
topology observation; it is never converted into a guessed route.

The route records retain device, connector, selected encoder, CRTC, exact mode
and clone-group identity. This preserves the KMS policy result alongside the
topology observation without discarding clone metadata. The adapter is pure:
it performs no ioctl, does not publish routes, and does not mutate the active
Display registry.

The next boundary is serialized plan application: compare the complete
validated route set with active Display/KMS ownership, prepare all required
transitions, and publish route changes only after the relevant KMS completion
boundary. This adapter alone does not authorize modesets or resource release.

## 3. Identity model

Display must distinguish:

1. **DRM device identity** — stable kernel identity from
   `DrmDeviceIdentity`.
2. **Device activation generation** — the exact nonzero generation returned
   by `DrmDeviceLifecycle::open()` for that successful activation.
3. **Logical output identity** — a Display-owned stable identity for the
   logical monitor/output; it is not a connector ID or CRTC ID.
4. **Output activation generation** — allocated by
   `KmsGenerationAuthority::register_output` for each new incarnation of
   that logical output.
5. **CRTC assignment** — the current kernel `DrmCrtcId` raw value bound to
   that output generation; it may change on reconfiguration.
6. **Submission token** — the unique opaque kernel-echoed token identifying
   one accepted atomic commit.

The existing authority currently accepts `u128` for logical output identity
and `u32` for CRTC ID. The Display implementation must choose and document
its stable logical identity type before integration; it must not silently
derive identity from a transient kernel object number.

## 4. Activation and retirement boundaries

### Device activation

Display may call `activate_device(generation)` only after:
- Aurea Session has supplied the DRM descriptor and matching registration
  token;
- the descriptor has been wrapped as the active `LinuxDrmDevice`;
- `DrmDeviceLifecycle::open()` has succeeded and returned that exact
  generation;
- the old device lifecycle has crossed its fully drained close boundary.

Activation must not be based only on discovery, inventory scan, or a
descriptor candidate.

### Output activation

Display may call `register_output(logical_output_id, crtc_id)` only after
the current device generation is active and Display has committed to the
logical output/CRTC assignment for that incarnation. The resulting output
generation must be copied into every KMS pending-submission record for that
output.

A connector observation or CRTC discovery alone does not activate a logical
output.

### Output retirement

Display must stop admission for the exact output generation, establish
successful scanout disable or resolve all accepted submissions, retire
framebuffer guards only after successful framebuffer destruction and release
all dependent leases before calling `retire_output(logical_output_id,
generation)`.

Removing an output from a topology map, receiving a disconnect observation,
or dropping its coordinator entry is not a retirement boundary.

### Device deactivation

Display may call `deactivate_device(generation)` only after:
- all output generations have been retired;
- all token-pending submissions and old event-stream ownership have been
  resolved at the documented teardown boundary;
- renderer, GBM, framebuffer, event-source and other device-dependent
  resources have been released or explicitly retained as unresolved failure;
- `DrmDeviceLifecycle::begin_close()` has accepted the empty resource ledger;
- the session-derived DRM descriptor has been closed and the lifecycle has
  reached its completed close boundary.

If any close outcome is uncertain, do not deactivate the generation or permit
a new activation to alias it.

## 5. Event validation and coordinator integration

A token page-flip event may advance presentation only after all of the
following have been validated together:

- nonzero exact `user_data` submission token;
- matching CRTC ID;
- matching active device generation;
- matching logical output identity and output generation;
- matching output lifecycle and pending submission;
- retained framebuffer/resource leases still owned by the relevant domains.

The production `KmsPresentationCoordinator` validates the pending token,
output lifecycle and `KmsGenerationAuthority` before consuming a completion.
`DisplayDeviceRuntime::dispatch_kms_event` is the Display-owned entry point for
an already-decoded event and supplies the runtime's own authority to
`KmsManager`; it rejects dispatch while the device is not Active. The event
source callback must call this method on the same serialized owner thread.

The token-bearing atomic ioctl, raw event decoder, token router, active
generation authority and framebuffer-guard registry are integrated through
the KMS coordinator and Display runtime boundary. The remaining gap is the
Calloop registration/removal lifecycle and the composition-owned Session
participant that guarantees source removal before descriptor close. Do not
mix the legacy CRTC-only router with token-based submission or completion.

## 6. Failure policy

- Failed device activation must not leave an active generation.
- Failed output registration must not publish the output as presentable.
- Failed scanout disable must preserve output generation and all potentially
  scanned-out backing allocations.
- Unknown, duplicate, stale-generation or CRTC-mismatched events must not
  mutate presentation state or release leases.
- Failed framebuffer destruction must retain its backing allocation and
  prevent output/device retirement from being reported as clean.
- Failed device close must preserve the unresolved lifecycle state and prevent
  a new activation from being treated as a continuation of the old one.

No fallback may synthesize a completion, silently cancel an accepted commit,
reuse a CRTC as logical identity, or clear pending state merely to permit
progress.

## 7. Implementation order

1. [Foundation implemented] Add the `aurea-display` workspace crate, a
   Display-owned device lifecycle/generation authority, stable logical output
   IDs and connector/CRTC assignments. Retain shared physical identity evidence
   and resolve serial-qualified identities across the domain-wide output registry.
2. [Foundation implemented] Gate device close on retired output generations;
   restrict generation mutation to the Display device owner.
3. [Planner and adapter implemented] Consume complete multi-device connector observations in a pure Display topology planner. The planner classifies retained/new/missing/unresolved outputs without mutating KMS or the active registry. [Route policy implemented] Select encoder/CRTC assignments deterministically, preserve mode and explicit clone-group policy in every allocation result, and enforce clone ownership in the KMS route registry. The discovery-to-topology adapter validates exact connector inventory correspondence, connector status, supported mode, encoder membership, encoder-to-CRTC compatibility, CRTC inventory, and clone-group ownership. A route is rejected if its connector routing observation is unavailable or does not identify that connector. The adapter remains pure and publishes no active route. Next: define the serialized transition plan and its prepare/commit/confirm/publish boundaries.
4. [Display boundary implemented] Route decoded DRM events through
   `DisplayDeviceRuntime::dispatch_kms_event`, using the runtime-owned KMS
   manager and generation authority. The caller must be the serialized owner
   thread; Calloop source registration/removal is not yet implemented.
5. Connect the session descriptor owner and concrete DRM/KMS/GBM resource
   owners under one serialized Display lifecycle, including explicit source
   removal before descriptor close.
6. Connect activation and retirement only at the exact boundaries in section
   4, including confirmed scanout disable and framebuffer destruction.
7. Connect completion and scanout-disable outcomes to concrete framebuffer
   guards and retained buffer leases.
8. Only after source review of the complete chain may the next integration
   boundary be considered.

This contract does not authorize hardware testing. The real-monitor path
remains disabled until the complete token, generation, framebuffer and
buffer-lease chain is integrated and reviewed.

## 8. Related contracts

- [Display DRM/KMS Resource Ownership and Teardown](AURORA/29-DISPLAY-DRM-KMS-RESOURCE-OWNERSHIP.md)
- [Display/KMS Serialized Route Transitions](AUREA-DISPLAY-KMS-ROUTE-TRANSITIONS.md)
- [KMS Presentation Event Identity](AUREA-KMS-PRESENTATION-EVENT-IDENTITY.md)
- [Wayland Surface to KMS Handoff](AUREA-WAYLAND-SURFACE-TO-KMS-HANDOFF.md)
- [Native Scene and Display Presentation](AUREA-NATIVE-SCENE-AND-DISPLAY-PRESENTATION.md)
